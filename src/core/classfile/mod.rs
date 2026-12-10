//! Class-file inspection: class listings, constant-pool search, mixin targets,
//! and duplicate-class detection.
//!
//! The jars embedded in an archive are part of it: their classes are included
//! too, and every report points at them as `<jar>!/<entry>`.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::result::Result as StdResult;

use java_class_rs::{
    Annotation, ClassAccessFlags, ClassFile, ConstantPoolEntry, ElementValue, ParsedAttribute,
    get_entry, get_utf8, parse_classfile, parse_specialized_attribute,
};
use serde::Serialize;
use zipcrawl::ZipManager;

use crate::core::embedded::visit_embedded;
use crate::core::side::Side;
use crate::error::{Error, Result};

mod dupes;

#[cfg(feature = "cli")]
pub(crate) use dupes::ClassIndex;
pub use dupes::{
    ConflictEntry, DupEntry, find_duplicates, find_duplicates_buffers, group_conflicts,
};

/// A class file found inside a JAR, with its Java version and access flags.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ClassEntry {
    /// Archive-relative path of the `.class` entry.
    pub name: String,
    /// Java class-file version rendered for display.
    pub java_version: String,
    /// Human-readable class access flags.
    pub access_flags: Vec<String>,
}

/// Result of scanning the class files in a JAR.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ClassScan<T> {
    /// Entries collected from class files that parsed successfully.
    pub items: Vec<T>,
    /// Class files that could not be parsed and were skipped.
    pub skipped: Vec<SkippedClass>,
}

/// A class file that was skipped during a scan.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct SkippedClass {
    /// Archive-relative path of the `.class` entry.
    pub name: String,
    /// Why the class file could not be parsed.
    pub reason: String,
}

/// A constant-pool value that matched a `grep` pattern.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct GrepMatch {
    /// Class file that contains the matching constant.
    pub class_file: String,
    /// Constant-pool tag of the matching entry.
    pub pool_tag: String,
    /// Decoded constant value.
    pub value: String,
}

/// A class-level `@Mixin` annotation and the class it targets.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct MixinEntry {
    /// Class that declares the `@Mixin` annotation.
    pub mixin_class: String,
    /// Internal name of the class being mixed into.
    pub target: String,
}

impl MixinEntry {
    /// Creates an entry from the declaring class and its target.
    #[must_use]
    pub fn new(mixin_class: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            mixin_class: mixin_class.into(),
            target: target.into(),
        }
    }
}

/// A mixin target class that is mixed into by classes from more than one JAR.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct MixinOverlap {
    /// Internal name of the targeted class.
    pub target: String,
    /// Every `(jar_label, mixin_class)` pair that targets this class.
    pub mixins: Vec<OverlapEntry>,
}

/// One `(jar, mixin_class)` contributor to a [`MixinOverlap`].
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct OverlapEntry {
    /// Label of the JAR that contains the mixin class.
    pub jar: String,
    /// Internal name of the mixin class inside that JAR.
    pub mixin_class: String,
}

/// A method-level mixin injection: which injector targets which method.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct MixinInjection {
    /// Internal name of the mixin class.
    pub mixin_class: String,
    /// Internal name of the class being mixed into.
    pub target: String,
    /// Injector annotation, such as `Inject` or `Overwrite`.
    pub annotation: String,
    /// Target method name, without its descriptor.
    pub method: String,
    /// Injection point rendered from `@At`, when the annotation declares one.
    pub at: Option<String>,
}

/// One JAR's contribution to a [`MixinConflict`].
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ConflictInjection {
    /// Label of the JAR that contains the mixin class.
    pub jar: String,
    /// Internal name of the mixin class.
    pub mixin_class: String,
    /// Injector annotation, such as `Inject` or `Overwrite`.
    pub annotation: String,
    /// Injection point rendered from `@At`, when present.
    pub at: Option<String>,
}

/// Two or more JARs injecting into the same method of the same target class.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct MixinConflict {
    /// Internal name of the targeted class.
    pub target: String,
    /// Target method name shared by the injections.
    pub method: String,
    /// Every injection into that method, ordered by JAR then mixin class.
    pub injections: Vec<ConflictInjection>,
}

/// Two JARs that mix into shared targets, with the targets they share.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct MixinPairOverlap {
    /// First JAR in the pair, ordered lexicographically.
    pub jar_a: String,
    /// Second JAR in the pair.
    pub jar_b: String,
    /// Targets both JARs mix into.
    pub shared_targets: Vec<String>,
}

/// Group `(jar_label, MixinEntry)` pairs by target and return only those
/// targets that are mixed into by classes from more than one JAR.
///
/// Results are sorted by target name; within each target, contributors are
/// sorted by JAR label then by mixin class name.
#[must_use]
pub fn group_mixin_overlaps(entries: &[(String, MixinEntry)]) -> Vec<MixinOverlap> {
    let mut by_target: BTreeMap<&str, Vec<OverlapEntry>> = BTreeMap::new();

    for (jar, entry) in entries {
        by_target
            .entry(entry.target.as_str())
            .or_default()
            .push(OverlapEntry {
                jar: jar.clone(),
                mixin_class: entry.mixin_class.clone(),
            });
    }

    by_target
        .into_iter()
        .filter(|(_, mixins)| {
            let mut jars: Vec<&str> = mixins.iter().map(|e| e.jar.as_str()).collect();
            jars.sort_unstable();
            jars.dedup();
            jars.len() > 1
        })
        .map(|(target, mut mixins)| {
            mixins.sort_by(|a, b| a.jar.cmp(&b.jar).then(a.mixin_class.cmp(&b.mixin_class)));
            MixinOverlap {
                target: target.to_owned(),
                mixins,
            }
        })
        .collect()
}

/// Group overlapping targets into unordered JAR pairs.
///
/// A target mixed into by three JARs contributes to all three pairs. Pairs are
/// sorted by the number of shared targets, then by JAR label.
#[must_use]
pub fn group_mixin_pairs(overlaps: &[MixinOverlap]) -> Vec<MixinPairOverlap> {
    let mut pairs: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();

    for overlap in overlaps {
        let mut jars: Vec<&str> = overlap
            .mixins
            .iter()
            .map(|mixin| mixin.jar.as_str())
            .collect();
        jars.sort_unstable();
        jars.dedup();

        for (index, &first) in jars.iter().enumerate() {
            for &second in &jars[index + 1..] {
                pairs
                    .entry((first.to_owned(), second.to_owned()))
                    .or_default()
                    .insert(overlap.target.clone());
            }
        }
    }

    let mut pairs: Vec<MixinPairOverlap> = pairs
        .into_iter()
        .map(|((jar_a, jar_b), targets)| MixinPairOverlap {
            jar_a,
            jar_b,
            shared_targets: targets.into_iter().collect(),
        })
        .collect();

    pairs.sort_by(|a, b| {
        b.shared_targets
            .len()
            .cmp(&a.shared_targets.len())
            .then(a.jar_a.cmp(&b.jar_a))
            .then(a.jar_b.cmp(&b.jar_b))
    });

    pairs
}

/// Group method-level injections by target class and method.
///
/// Only keys touched by more than one JAR are returned. Two mixins from the
/// same JAR are not a conflict: the mod author can coordinate them.
#[must_use]
pub fn group_mixin_conflicts(entries: &[(String, MixinInjection)]) -> Vec<MixinConflict> {
    let mut by_method: BTreeMap<(String, String), Vec<ConflictInjection>> = BTreeMap::new();

    for (jar, injection) in entries {
        by_method
            .entry((injection.target.clone(), injection.method.clone()))
            .or_default()
            .push(ConflictInjection {
                jar: jar.clone(),
                mixin_class: injection.mixin_class.clone(),
                annotation: injection.annotation.clone(),
                at: injection.at.clone(),
            });
    }

    let mut conflicts: Vec<MixinConflict> = by_method
        .into_iter()
        .filter(|(_, injections)| {
            let mut jars: Vec<&str> = injections.iter().map(|entry| entry.jar.as_str()).collect();
            jars.sort_unstable();
            jars.dedup();
            jars.len() > 1
        })
        .map(|((target, method), mut injections)| {
            injections.sort_by(|a, b| {
                a.jar
                    .cmp(&b.jar)
                    .then(a.mixin_class.cmp(&b.mixin_class))
                    .then(a.annotation.cmp(&b.annotation))
            });

            MixinConflict {
                target,
                method,
                injections,
            }
        })
        .collect();

    conflicts.sort_by(|a, b| a.target.cmp(&b.target).then(a.method.cmp(&b.method)));
    conflicts
}

/// List all `.class` files in a JAR with basic metadata.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn list_classes(path: &Path) -> Result<Vec<ClassEntry>> {
    Ok(scan_classes(path)?.items)
}

/// List all `.class` files in a JAR supplied by a `Read` source.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn list_classes_reader<R: Read>(reader: &mut R) -> Result<Vec<ClassEntry>> {
    Ok(scan_classes_reader(reader)?.items)
}

/// List all `.class` files in a JAR and report the ones that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_classes(path: &Path) -> Result<ClassScan<ClassEntry>> {
    let mut manager = ZipManager::new(path)?;
    list_classes_impl(&mut manager)
}

/// List all `.class` files in a JAR supplied by a `Read` source and report the
/// ones that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_classes_reader<R: Read>(reader: &mut R) -> Result<ClassScan<ClassEntry>> {
    let mut manager = ZipManager::from_reader(reader)?;
    list_classes_impl(&mut manager)
}

fn list_classes_impl<R: Read + Seek>(manager: &mut ZipManager<R>) -> Result<ClassScan<ClassEntry>> {
    scan_jar(
        manager,
        "",
        &[],
        &mut parse_class_header,
        &mut |header, name| {
            vec![ClassEntry {
                name: name.to_string(),
                java_version: java_version_string(header.major_version, header.minor_version),
                access_flags: format_class_access_flags(header.access_flags),
            }]
        },
    )
}

/// Search the constant pool of all `.class` files in a JAR for a pattern.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn grep(path: &Path, pattern: &str) -> Result<Vec<GrepMatch>> {
    Ok(scan_grep(path, pattern)?.items)
}

/// Search the constant pool of all `.class` files in a JAR supplied by a
/// `Read` source.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn grep_reader<R: Read>(reader: &mut R, pattern: &str) -> Result<Vec<GrepMatch>> {
    Ok(scan_grep_reader(reader, pattern)?.items)
}

/// Search the constant pool of all `.class` files in a JAR and report the ones
/// that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_grep(path: &Path, pattern: &str) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::new(path)?;
    grep_impl(&mut manager, pattern, true)
}

/// Search the constant pool of every class in a JAR, parsing classes the
/// byte-level pre-filter would have skipped.
///
/// This is the complete form of [`scan_grep`], meant for callers that must
/// validate every class file such as `--strict`.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub(crate) fn scan_grep_complete(path: &Path, pattern: &str) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::new(path)?;
    grep_impl(&mut manager, pattern, false)
}

/// Search the constant pool of all `.class` files in a JAR supplied by a
/// `Read` source and report the ones that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_grep_reader<R: Read>(reader: &mut R, pattern: &str) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::from_reader(reader)?;
    grep_impl(&mut manager, pattern, true)
}

/// Reader counterpart of [`scan_grep_complete`].
///
/// # Errors
///
/// Returns an error if the archive cannot be read.
pub(crate) fn scan_grep_complete_reader<R: Read>(
    reader: &mut R,
    pattern: &str,
) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::from_reader(reader)?;
    grep_impl(&mut manager, pattern, false)
}

fn grep_impl<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    pattern: &str,
    prefilter: bool,
) -> Result<ClassScan<GrepMatch>> {
    // Refs are compared as `class.name:descriptor`, a string assembled during
    // the scan, so a pattern containing one of those separators can match
    // without appearing as raw bytes. Non-ASCII text is stored as modified
    // UTF-8, so only separator-free ASCII patterns can be pre-filtered.
    let needles: Vec<&[u8]> = if prefilter && pattern.is_ascii() && !pattern.contains(['.', ':']) {
        vec![pattern.as_bytes()]
    } else {
        Vec::new()
    };

    scan_jar(
        manager,
        "",
        &needles,
        &mut parse_full_class,
        &mut |cf, name| search_constant_pool(cf, name, pattern),
    )
}

/// Extract mixin targets from all `.class` files in a JAR.
///
/// Looks for `@Mixin` (`SpongePowered`) annotations at the class level.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn mixins(path: &Path) -> Result<Vec<MixinEntry>> {
    Ok(scan_mixins(path)?.items)
}

/// Extract mixin targets from a JAR supplied by a `Read` source.
///
/// Looks for `@Mixin` (`SpongePowered`) annotations at the class level.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn mixins_reader<R: Read>(reader: &mut R) -> Result<Vec<MixinEntry>> {
    Ok(scan_mixins_reader(reader)?.items)
}

/// Extract mixin targets from a JAR and report the class files that were
/// skipped.
///
/// Looks for `@Mixin` (`SpongePowered`) annotations at the class level.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_mixins(path: &Path) -> Result<ClassScan<MixinEntry>> {
    let mut manager = ZipManager::new(path)?;
    mixins_impl(&mut manager, true)
}

/// Extract mixin targets from every class in a JAR, parsing classes the
/// byte-level pre-filter would have skipped.
///
/// This is the complete form of [`scan_mixins`], meant for callers that must
/// validate every class file such as `--strict`.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub(crate) fn scan_mixins_complete(path: &Path) -> Result<ClassScan<MixinEntry>> {
    let mut manager = ZipManager::new(path)?;
    mixins_impl(&mut manager, false)
}

/// Extract mixin targets from a JAR supplied by a `Read` source and report the
/// class files that were skipped.
///
/// Looks for `@Mixin` (`SpongePowered`) annotations at the class level.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_mixins_reader<R: Read>(reader: &mut R) -> Result<ClassScan<MixinEntry>> {
    let mut manager = ZipManager::from_reader(reader)?;
    mixins_impl(&mut manager, true)
}

/// Reader counterpart of [`scan_mixins_complete`].
///
/// # Errors
///
/// Returns an error if the archive cannot be read.
pub(crate) fn scan_mixins_complete_reader<R: Read>(
    reader: &mut R,
) -> Result<ClassScan<MixinEntry>> {
    let mut manager = ZipManager::from_reader(reader)?;
    mixins_impl(&mut manager, false)
}

/// Extract method-level mixin injections from a JAR on disk.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_mixin_injections(path: &Path) -> Result<ClassScan<MixinInjection>> {
    let mut manager = ZipManager::new(path)?;
    mixin_injections_impl(&mut manager, true)
}

/// Extract method-level mixin injections from every class in a JAR, parsing
/// classes the byte-level pre-filter would have skipped.
///
/// This is the complete form of [`scan_mixin_injections`], meant for callers
/// that must validate every class file such as `--strict`.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub(crate) fn scan_mixin_injections_complete(path: &Path) -> Result<ClassScan<MixinInjection>> {
    let mut manager = ZipManager::new(path)?;
    mixin_injections_impl(&mut manager, false)
}

/// Extract method-level mixin injections from a JAR supplied by a `Read`
/// source.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_mixin_injections_reader<R: Read>(reader: &mut R) -> Result<ClassScan<MixinInjection>> {
    let mut manager = ZipManager::from_reader(reader)?;
    mixin_injections_impl(&mut manager, true)
}

/// Reader counterpart of [`scan_mixin_injections_complete`].
///
/// # Errors
///
/// Returns an error if the archive cannot be read.
pub(crate) fn scan_mixin_injections_complete_reader<R: Read>(
    reader: &mut R,
) -> Result<ClassScan<MixinInjection>> {
    let mut manager = ZipManager::from_reader(reader)?;
    mixin_injections_impl(&mut manager, false)
}

/// Find method-level mixin conflicts across multiple JARs on disk.
///
/// # Errors
///
/// Returns an error if any JAR cannot be read.
pub fn find_mixin_conflicts(paths: &[&Path]) -> Result<Vec<MixinConflict>> {
    let mut entries = Vec::new();

    for &path in paths {
        let label = path.to_string_lossy().into_owned();
        for injection in scan_mixin_injections(path)?.items {
            entries.push((label.clone(), injection));
        }
    }

    Ok(group_mixin_conflicts(&entries))
}

/// Find method-level mixin conflicts across in-memory JARs labeled by name.
///
/// # Errors
///
/// Returns an error if any buffer is not a valid ZIP archive.
pub fn find_mixin_conflicts_buffers(jars: &[(&str, &[u8])]) -> Result<Vec<MixinConflict>> {
    let mut entries = Vec::new();

    for &(label, bytes) in jars {
        let mut cursor = Cursor::new(bytes);
        let mut manager = ZipManager::from_reader(&mut cursor)?;

        for injection in mixin_injections_impl(&mut manager, true)?.items {
            entries.push((label.to_owned(), injection));
        }
    }

    Ok(group_mixin_conflicts(&entries))
}

/// Find overlapping mixin targets across multiple JARs on disk.
///
/// Looks for `@Mixin` targets that appear in more than one JAR.
///
/// # Errors
///
/// Returns an error if any JAR cannot be read.
pub fn find_mixin_overlaps(paths: &[&Path]) -> Result<Vec<MixinOverlap>> {
    let mut entries = Vec::new();
    for &path in paths {
        let label = path.to_string_lossy().into_owned();
        for mixin in mixins(path)? {
            entries.push((label.clone(), mixin));
        }
    }
    Ok(group_mixin_overlaps(&entries))
}

/// Find overlapping mixin targets across in-memory JARs labeled by name.
///
/// Looks for `@Mixin` targets that appear in more than one JAR.
///
/// # Errors
///
/// Returns an error if any buffer is not a valid ZIP archive.
pub fn find_mixin_overlaps_buffers(jars: &[(&str, &[u8])]) -> Result<Vec<MixinOverlap>> {
    let mut entries = Vec::new();
    for &(label, bytes) in jars {
        let mut cursor = Cursor::new(bytes);
        for mixin in mixins_reader(&mut cursor)? {
            entries.push((label.to_owned(), mixin));
        }
    }
    Ok(group_mixin_overlaps(&entries))
}

/// Annotation descriptors that identify a `@Mod` class or a dist-restricting
/// annotation on the main class. Used as fast byte-level pre-filters before
/// the class is parsed.
const MOD_NEEDLES: [&[u8]; 6] = [
    b"Lnet/neoforged/fml/common/Mod;",
    b"Lcpw/mods/fml/common/Mod;",
    b"Lnet/minecraftforge/fml/common/Mod;",
    b"Lnet/minecraftforge/api/distmarker/OnlyIn;",
    b"Lcpw/mods/fml/relauncher/SideOnly;",
    b"Lnet/minecraftforge/fml/relauncher/SideOnly;",
];

/// Scan class-level annotations in the archive and its embedded JARs to infer
/// the side the mod runs on.
///
/// Reads `@Mod(dist = …)` for `NeoForge`, `@Mod(clientSideOnly = …)` and
/// `@Mod(serverSideOnly = …)` for Forge/FML 1.x, and `@OnlyIn`/`@SideOnly`
/// on the main class as a fallback.
///
/// Returns `None` when no `@Mod`-annotated class is found.
///
/// # Errors
///
/// Returns an error if archive entries cannot be read.
pub(crate) fn scan_mod_side<R: Read + Seek>(manager: &mut ZipManager<R>) -> Result<Option<Side>> {
    let mut sides = Vec::new();
    scan_archive_mod_side(manager, &mut sides)?;

    visit_embedded(manager, |_path, nested| {
        scan_archive_mod_side(nested, &mut sides)?;
        Ok(())
    })?;

    if sides.is_empty() {
        return Ok(None);
    }

    // Any "both" or a mix of client and server means both.
    if sides.contains(&Side::Both)
        || (sides.contains(&Side::Client) && sides.contains(&Side::Server))
    {
        return Ok(Some(Side::Both));
    }

    if sides.iter().all(|s| *s == Side::Client) {
        return Ok(Some(Side::Client));
    }

    if sides.iter().all(|s| *s == Side::Server) {
        return Ok(Some(Side::Server));
    }

    Ok(Some(Side::Both))
}

/// Constant-pool prefix of a dedicated-server class reference.
const SERVER_CLASS_NEEDLE: &[u8] = b"net/minecraft/server/";

/// Whether any class at the root of the archive references a dedicated-server
/// class.
///
/// A mod whose classes never mention `net/minecraft/server/` cannot run any
/// server-side code of its own. Embedded JARs are ignored on purpose: a bundled
/// library's server references say nothing about the mod shipping it.
///
/// # Errors
///
/// Returns an error if archive entries cannot be read.
pub(crate) fn references_server_classes<R: Read + Seek>(
    manager: &mut ZipManager<R>,
) -> Result<bool> {
    for entry in manager.entries()? {
        if entry.is_dir || !is_class_entry(&entry.name) {
            continue;
        }

        let Some(bytes) = read_class_bytes(manager, &entry.name, entry.size)? else {
            continue;
        };

        if has_needle(&bytes, SERVER_CLASS_NEEDLE) {
            return Ok(true);
        }
    }

    Ok(false)
}

fn scan_archive_mod_side<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    sides: &mut Vec<Side>,
) -> Result<()> {
    let entries = manager.entries()?;
    for entry in &entries {
        if !is_class_entry(&entry.name) || entry.is_dir {
            continue;
        }

        let Some(bytes) = read_class_bytes(manager, &entry.name, entry.size)? else {
            continue;
        };

        // Skip classes that have no relevant annotation descriptor at all.
        if !has_any_needle(&bytes, &MOD_NEEDLES) {
            continue;
        }

        let Ok(cf) = parse_guarded(&mut parse_full_class, &bytes) else {
            continue;
        };

        if let Some(side) = extract_class_mod_side(&cf) {
            sides.push(side);
        }
    }

    Ok(())
}

/// Extract a side from class-level annotations on a single class file.
///
/// Returns `None` when the class has no `@Mod` annotation at all, so the
/// caller can distinguish "no information" from "explicitly both".
fn extract_class_mod_side(cf: &ClassFile) -> Option<Side> {
    let mut is_mod_class = false;
    let mut neoforge_dist: Option<Side> = None;
    let mut forge_client_only = false;
    let mut forge_server_only = false;
    let mut only_in_side: Option<Side> = None;

    for attr in &cf.attributes {
        let parsed = parse_specialized_attribute(attr, &cf.constant_pool);
        let anns = match parsed {
            ParsedAttribute::RuntimeVisibleAnnotations(ref a)
            | ParsedAttribute::RuntimeInvisibleAnnotations(ref a) => &a.annotations,
            _ => continue,
        };

        for ann in anns {
            let Some(ann_type) = resolve_utf8(&cf.constant_pool, ann.type_index) else {
                continue;
            };

            if ann_type == "Lnet/neoforged/fml/common/Mod;" {
                is_mod_class = true;
                for (name_idx, val) in &ann.element_value_pairs {
                    if resolve_utf8(&cf.constant_pool, *name_idx).as_deref() != Some("dist") {
                        continue;
                    }
                    if let ElementValue::Enum {
                        const_name_index, ..
                    } = val
                    {
                        match resolve_utf8(&cf.constant_pool, *const_name_index).as_deref() {
                            Some("CLIENT") => neoforge_dist = Some(Side::Client),
                            Some("DEDICATED_SERVER" | "SERVER") => {
                                neoforge_dist = Some(Side::Server);
                            }
                            _ => {}
                        }
                    }
                }
            } else if ann_type == "Lcpw/mods/fml/common/Mod;"
                || ann_type == "Lnet/minecraftforge/fml/common/Mod;"
            {
                is_mod_class = true;
                for (name_idx, val) in &ann.element_value_pairs {
                    let Some(param) = resolve_utf8(&cf.constant_pool, *name_idx) else {
                        continue;
                    };
                    if param == "clientSideOnly"
                        && let ElementValue::Boolean { const_value_index } = val
                        && let Some(ConstantPoolEntry::Integer(info)) =
                            get_entry(&cf.constant_pool, *const_value_index)
                        && info.value != 0
                    {
                        forge_client_only = true;
                    } else if param == "serverSideOnly"
                        && let ElementValue::Boolean { const_value_index } = val
                        && let Some(ConstantPoolEntry::Integer(info)) =
                            get_entry(&cf.constant_pool, *const_value_index)
                        && info.value != 0
                    {
                        forge_server_only = true;
                    }
                }
            } else if ann_type == "Lnet/minecraftforge/api/distmarker/OnlyIn;"
                || ann_type == "Lcpw/mods/fml/relauncher/SideOnly;"
                || ann_type == "Lnet/minecraftforge/fml/relauncher/SideOnly;"
            {
                for (name_idx, val) in &ann.element_value_pairs {
                    if resolve_utf8(&cf.constant_pool, *name_idx).as_deref() != Some("value") {
                        continue;
                    }
                    if let ElementValue::Enum {
                        const_name_index, ..
                    } = val
                    {
                        match resolve_utf8(&cf.constant_pool, *const_name_index).as_deref() {
                            Some("CLIENT") => only_in_side = Some(Side::Client),
                            Some("DEDICATED_SERVER" | "SERVER") => {
                                only_in_side = Some(Side::Server);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    if !is_mod_class {
        return None;
    }

    if let Some(dist) = neoforge_dist {
        return Some(dist);
    }

    if forge_client_only || only_in_side == Some(Side::Client) {
        return Some(Side::Client);
    }

    if forge_server_only || only_in_side == Some(Side::Server) {
        return Some(Side::Server);
    }

    Some(Side::Both)
}

fn mixins_impl<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    prefilter: bool,
) -> Result<ClassScan<MixinEntry>> {
    let needles: &[&[u8]] = if prefilter { &MIXIN_NEEDLES } else { &[] };

    scan_jar(
        manager,
        "",
        needles,
        &mut parse_full_class,
        &mut extract_mixin_targets,
    )
}

fn extract_mixin_targets(cf: &ClassFile, class_name: &str) -> Vec<MixinEntry> {
    let mixin_class = mixin_class_name(class_name);

    class_mixin_targets(cf)
        .into_iter()
        .map(|target| MixinEntry {
            mixin_class: mixin_class.clone(),
            target,
        })
        .collect()
}

/// Turn an entry label into the internal name of its class.
///
/// The entry keeps its `<jar>!/` prefix for classes from embedded JARs, but the
/// `.class` suffix belongs to the archive, not to the class name.
fn mixin_class_name(label: &str) -> String {
    label.strip_suffix(".class").unwrap_or(label).to_owned()
}

fn class_mixin_targets(cf: &ClassFile) -> Vec<String> {
    let mut targets = Vec::new();

    for attr in &cf.attributes {
        let parsed = parse_specialized_attribute(attr, &cf.constant_pool);
        let (ParsedAttribute::RuntimeVisibleAnnotations(ref anns)
        | ParsedAttribute::RuntimeInvisibleAnnotations(ref anns)) = parsed
        else {
            continue;
        };

        for ann in &anns.annotations {
            let Some(ann_type) = resolve_utf8(&cf.constant_pool, ann.type_index) else {
                continue;
            };

            if !is_mixin_annotation(&ann_type) {
                continue;
            }

            for (name_idx, value) in &ann.element_value_pairs {
                let Some(elem_name) = resolve_utf8(&cf.constant_pool, *name_idx) else {
                    continue;
                };

                if elem_name == "value" || elem_name == "targets" {
                    collect_mixin_targets(&cf.constant_pool, value, &mut targets);
                }
            }
        }
    }

    targets
}

fn collect_mixin_targets(
    cp: &[ConstantPoolEntry],
    value: &ElementValue,
    targets: &mut Vec<String>,
) {
    match value {
        ElementValue::Class { class_info_index } => {
            if let Some(target) = resolve_class_descriptor(cp, *class_info_index)
                && !targets.contains(&target)
            {
                targets.push(target);
            }
        }
        ElementValue::String { const_value_index } => {
            if let Some(target) = resolve_utf8(cp, *const_value_index)
                && !targets.contains(&target)
            {
                targets.push(target);
            }
        }
        ElementValue::Array { values } => {
            for value in values {
                collect_mixin_targets(cp, value, targets);
            }
        }
        _ => {}
    }
}

fn mixin_injections_impl<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    prefilter: bool,
) -> Result<ClassScan<MixinInjection>> {
    let needles: &[&[u8]] = if prefilter { &MIXIN_NEEDLES } else { &[] };

    scan_jar(
        manager,
        "",
        needles,
        &mut parse_full_class,
        &mut extract_mixin_injections,
    )
}

fn extract_mixin_injections(cf: &ClassFile, class_name: &str) -> Vec<MixinInjection> {
    let targets = class_mixin_targets(cf);
    if targets.is_empty() {
        return Vec::new();
    }

    let mut injections = Vec::new();
    let mixin_class = mixin_class_name(class_name);

    for method in &cf.methods {
        let Some(method_name) = resolve_utf8(&cf.constant_pool, method.name_index) else {
            continue;
        };

        for attr in &method.attributes {
            let parsed = parse_specialized_attribute(attr, &cf.constant_pool);
            let (ParsedAttribute::RuntimeVisibleAnnotations(ref anns)
            | ParsedAttribute::RuntimeInvisibleAnnotations(ref anns)) = parsed
            else {
                continue;
            };

            for ann in &anns.annotations {
                let Some(ann_type) = resolve_utf8(&cf.constant_pool, ann.type_index) else {
                    continue;
                };
                let Some(annotation) = injection_annotation(&ann_type) else {
                    continue;
                };

                let methods = if annotation == "Overwrite" {
                    vec![normalize_method(&method_name)]
                } else {
                    injection_methods(ann, &cf.constant_pool)
                };
                if methods.is_empty() {
                    continue;
                }

                let at = injection_point(ann, &cf.constant_pool);

                for target in &targets {
                    for method in &methods {
                        injections.push(MixinInjection {
                            mixin_class: mixin_class.clone(),
                            target: target.clone(),
                            annotation: annotation.to_owned(),
                            method: method.clone(),
                            at: at.clone(),
                        });
                    }
                }
            }
        }
    }

    injections
}

fn is_mixin_annotation(descriptor: &str) -> bool {
    descriptor == "Lorg/spongepowered/asm/mixin/Mixin;"
}

/// Method-level annotations that inject code into a target method.
fn injection_annotation(descriptor: &str) -> Option<&'static str> {
    match descriptor {
        "Lorg/spongepowered/asm/mixin/injection/Inject;" => Some("Inject"),
        "Lorg/spongepowered/asm/mixin/injection/Redirect;" => Some("Redirect"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyArg;" => Some("ModifyArg"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyArgs;" => Some("ModifyArgs"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyVariable;" => Some("ModifyVariable"),
        "Lorg/spongepowered/asm/mixin/injection/ModifyConstant;" => Some("ModifyConstant"),
        "Lorg/spongepowered/asm/mixin/Overwrite;" => Some("Overwrite"),
        "Lcom/llamalad7/mixinextras/injector/WrapOperation;" => Some("WrapOperation"),
        "Lcom/llamalad7/mixinextras/injector/WrapWithCondition;" => Some("WrapWithCondition"),
        "Lcom/llamalad7/mixinextras/injector/ModifyReturnValue;" => Some("ModifyReturnValue"),
        "Lcom/llamalad7/mixinextras/injector/ModifyExpressionValue;" => {
            Some("ModifyExpressionValue")
        }
        _ => None,
    }
}

/// Annotation element named `name`, resolved through the constant pool.
fn annotation_element<'a>(
    annotation: &'a Annotation,
    cp: &[ConstantPoolEntry],
    name: &str,
) -> Option<&'a ElementValue> {
    annotation
        .element_value_pairs
        .iter()
        .find(|(name_index, _)| resolve_utf8(cp, *name_index).as_deref() == Some(name))
        .map(|(_, value)| value)
}

fn injection_methods(annotation: &Annotation, cp: &[ConstantPoolEntry]) -> Vec<String> {
    let Some(value) = annotation_element(annotation, cp, "method") else {
        return Vec::new();
    };

    let mut methods = Vec::new();
    collect_method_strings(cp, value, &mut methods);
    methods.retain(|method| !method.is_empty());
    methods.sort_unstable();
    methods.dedup();
    methods
}

fn collect_method_strings(
    cp: &[ConstantPoolEntry],
    value: &ElementValue,
    methods: &mut Vec<String>,
) {
    match value {
        ElementValue::String { const_value_index } => {
            if let Some(method) = resolve_utf8(cp, *const_value_index) {
                methods.push(normalize_method(&method));
            }
        }
        ElementValue::Array { values } => {
            for value in values {
                collect_method_strings(cp, value, methods);
            }
        }
        _ => {}
    }
}

/// Drop a descriptor so `tick` and `tick(Lnet/minecraft/world/level/Level;)V`
/// compare equal across mods.
fn normalize_method(method: &str) -> String {
    method
        .split(['(', ' '])
        .next()
        .unwrap_or(method)
        .trim()
        .to_owned()
}

fn injection_point(annotation: &Annotation, cp: &[ConstantPoolEntry]) -> Option<String> {
    let value = annotation_element(annotation, cp, "at")?;
    let mut points = Vec::new();
    collect_injection_points(cp, value, &mut points);

    if points.is_empty() {
        None
    } else {
        Some(points.join(", "))
    }
}

fn collect_injection_points(
    cp: &[ConstantPoolEntry],
    value: &ElementValue,
    points: &mut Vec<String>,
) {
    match value {
        ElementValue::AnnotationType { annotation } => {
            let point = annotation_element(annotation, cp, "value").and_then(|value| {
                if let ElementValue::String { const_value_index } = value {
                    resolve_utf8(cp, *const_value_index)
                } else {
                    None
                }
            });
            let target = annotation_element(annotation, cp, "target").and_then(|value| {
                if let ElementValue::String { const_value_index } = value {
                    resolve_utf8(cp, *const_value_index)
                } else {
                    None
                }
            });

            match (point, target) {
                (Some(point), Some(target)) => points.push(format!("{point} {target}")),
                (Some(point), None) => points.push(point),
                (None, Some(target)) => points.push(target),
                (None, None) => {}
            }
        }
        ElementValue::Array { values } => {
            for value in values {
                collect_injection_points(cp, value, points);
            }
        }
        _ => {}
    }
}

fn resolve_class_descriptor(cp: &[ConstantPoolEntry], index: u16) -> Option<String> {
    let desc = resolve_utf8(cp, index)?;
    let cleaned = desc
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .unwrap_or(&desc);
    Some(cleaned.to_string())
}

fn is_class_entry(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("class"))
}

const MAX_CLASS_SIZE: usize = 32 * 1024 * 1024;

/// Annotation descriptor that starts every Sponge mixin class.
const MIXIN_NEEDLES: [&[u8]; 1] = [b"Lorg/spongepowered/asm/mixin/Mixin;"];

/// Whether `haystack` contains `needle`.
fn has_needle(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }

    let Some(last_start) = haystack.len().checked_sub(needle.len()) else {
        return false;
    };

    let mut offset = 0;
    while offset <= last_start {
        let Some(position) = haystack[offset..=last_start]
            .iter()
            .position(|byte| *byte == needle[0])
        else {
            return false;
        };

        let start = offset + position;
        if haystack[start..].starts_with(needle) {
            return true;
        }

        offset = start + 1;
    }

    false
}

/// Whether `haystack` contains at least one of `needles`.
///
/// Used as a byte-level pre-filter: a class that lacks every needle cannot
/// produce a match, so parsing it would only cost time.
fn has_any_needle(haystack: &[u8], needles: &[&[u8]]) -> bool {
    needles.iter().any(|needle| has_needle(haystack, needle))
}

/// The class header fields the `classes` listing reports.
struct ClassHeader {
    major_version: u16,
    minor_version: u16,
    access_flags: ClassAccessFlags,
}

/// Cursor over raw class bytes that fails instead of panicking on short input.
struct ClassReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ClassReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, length: usize) -> StdResult<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or_else(truncated_class)?;
        let slice = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(truncated_class)?;
        self.offset = end;

        Ok(slice)
    }

    fn u8(&mut self) -> StdResult<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> StdResult<u16, String> {
        let bytes = self.take(2)?;

        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> StdResult<u32, String> {
        let bytes = self.take(4)?;

        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

fn truncated_class() -> String {
    String::from("class file is truncated")
}

/// Skip a field or method: access flags, name and descriptor indexes, then its
/// attribute table.
fn skip_member(reader: &mut ClassReader<'_>) -> StdResult<(), String> {
    reader.take(6)?;

    skip_attributes(reader)
}

/// Skip an attribute table without decoding any attribute body.
fn skip_attributes(reader: &mut ClassReader<'_>) -> StdResult<(), String> {
    let count = reader.u16()?;

    for _ in 0..count {
        // Attribute name index, then a 4-byte body length the parser skips.
        reader.take(2)?;
        let length =
            usize::try_from(reader.u32()?).map_err(|_| String::from("attribute is too large"))?;
        reader.take(length)?;
    }

    Ok(())
}

/// Parse only the class header: versions and access flags.
///
/// The constant pool, members and attributes are walked for length only. That
/// validates the same structure `parse_classfile` does without decoding names
/// or copying attribute bodies, which is most of the cost of a full parse.
fn parse_class_header(bytes: &[u8]) -> StdResult<ClassHeader, String> {
    let mut reader = ClassReader::new(bytes);

    if reader.take(4)? != [0xca, 0xfe, 0xba, 0xbe] {
        return Err(String::from("missing 0xCAFEBABE magic number"));
    }

    let minor_version = reader.u16()?;
    let major_version = reader.u16()?;

    // Long and Double occupy two constant-pool slots.
    let pool_count = u32::from(reader.u16()?);
    let mut index = 1u32;
    while index < pool_count {
        let slots = match reader.u8()? {
            1 => {
                let length = usize::from(reader.u16()?);
                reader.take(length)?;
                1
            }
            5 | 6 => {
                reader.take(8)?;
                2
            }
            7 | 8 | 16 | 19 | 20 => {
                reader.take(2)?;
                1
            }
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => {
                reader.take(4)?;
                1
            }
            15 => {
                reader.take(3)?;
                1
            }
            other => return Err(format!("unknown constant pool tag {other}")),
        };
        index += slots;
    }

    let access_flags = ClassAccessFlags::from_bits_truncate(reader.u16()?);

    // this_class and super_class.
    reader.take(4)?;

    let interfaces = reader.u16()?;
    reader.take(usize::from(interfaces) * 2)?;

    let fields = reader.u16()?;
    for _ in 0..fields {
        skip_member(&mut reader)?;
    }

    let methods = reader.u16()?;
    for _ in 0..methods {
        skip_member(&mut reader)?;
    }

    skip_attributes(&mut reader)?;

    Ok(ClassHeader {
        major_version,
        minor_version,
        access_flags,
    })
}

fn parse_full_class(bytes: &[u8]) -> StdResult<ClassFile, String> {
    parse_classfile(bytes)
        .map(|(_, class_file)| class_file)
        .map_err(|error| error.to_string())
}

/// Run a parser, turning a panic into a skip reason instead of aborting the
/// whole archive.
fn parse_guarded<P>(
    parse: &mut impl FnMut(&[u8]) -> StdResult<P, String>,
    bytes: &[u8],
) -> StdResult<P, String> {
    match panic::catch_unwind(AssertUnwindSafe(|| parse(bytes))) {
        Ok(result) => result,
        Err(payload) => Err(format!(
            "class parser panicked: {}",
            panic_message(payload.as_ref())
        )),
    }
}

/// Read one class entry, returning `None` when it is larger than
/// [`MAX_CLASS_SIZE`].
fn read_class_bytes<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    name: &str,
    size: u64,
) -> Result<Option<Vec<u8>>> {
    let capacity = usize::try_from(size)
        .unwrap_or(MAX_CLASS_SIZE)
        .min(MAX_CLASS_SIZE);
    let mut bytes = Vec::with_capacity(capacity);

    let file = manager.open_file(name)?;
    let read = file
        .take((MAX_CLASS_SIZE as u64) + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::Io)?;

    if read > MAX_CLASS_SIZE {
        return Ok(None);
    }

    Ok(Some(bytes))
}

/// Scan every `.class` entry in `manager` and in the jars embedded in it,
/// collecting what `collect` returns for each parsed class and recording every
/// class that was skipped.
///
/// A class found in an embedded jar is labeled `<jar>!/<entry>` so it stays
/// traceable to the artifact that ships it.
fn scan_jar<R, P, T>(
    manager: &mut ZipManager<R>,
    prefix: &str,
    needles: &[&[u8]],
    parse: &mut impl FnMut(&[u8]) -> StdResult<P, String>,
    collect: &mut impl FnMut(&P, &str) -> Vec<T>,
) -> Result<ClassScan<T>>
where
    R: Read + Seek,
{
    let mut scan = scan_entries(manager, prefix, needles, parse, collect)?;

    visit_embedded(manager, |path, nested| {
        let embedded = scan_entries(
            nested,
            &format!("{prefix}{path}!/"),
            needles,
            parse,
            collect,
        )?;
        scan.items.extend(embedded.items);
        scan.skipped.extend(embedded.skipped);

        Ok(())
    })?;

    Ok(scan)
}

/// Scan the `.class` entries of a single archive level.
fn scan_entries<R, P, T>(
    manager: &mut ZipManager<R>,
    prefix: &str,
    needles: &[&[u8]],
    parse: &mut impl FnMut(&[u8]) -> StdResult<P, String>,
    collect: &mut impl FnMut(&P, &str) -> Vec<T>,
) -> Result<ClassScan<T>>
where
    R: Read + Seek,
{
    let entries = manager.entries()?;
    let mut items = Vec::new();
    let mut skipped = Vec::new();

    for entry in &entries {
        if !is_class_entry(&entry.name) || entry.is_dir {
            continue;
        }

        let label = format!("{prefix}{}", entry.name);

        let Some(bytes) = read_class_bytes(manager, &entry.name, entry.size)? else {
            skipped.push(SkippedClass {
                name: label,
                reason: format!("exceeds the maximum class size of {MAX_CLASS_SIZE} bytes"),
            });
            continue;
        };

        if !needles.is_empty() && !has_any_needle(&bytes, needles) {
            continue;
        }

        match parse_guarded(parse, &bytes) {
            Ok(parsed) => items.extend(collect(&parsed, &label)),
            Err(reason) => skipped.push(SkippedClass {
                name: label,
                reason,
            }),
        }
    }

    Ok(ClassScan { items, skipped })
}

/// Best-effort text from a caught panic payload.
fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        String::from("unknown panic")
    }
}

fn search_constant_pool(cf: &ClassFile, class_name: &str, pattern: &str) -> Vec<GrepMatch> {
    let mut results = Vec::new();

    for entry in &cf.constant_pool {
        if let ConstantPoolEntry::Utf8(utf8) = entry
            && utf8.value.contains(pattern)
        {
            results.push(GrepMatch {
                class_file: class_name.to_string(),
                pool_tag: "Utf8".to_string(),
                value: utf8.value.clone(),
            });
        }
    }

    for entry in &cf.constant_pool {
        match entry {
            ConstantPoolEntry::Class(info) => {
                if let Some(name) = resolve_utf8(&cf.constant_pool, info.name_index)
                    && name.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "Class".to_string(),
                        value: name,
                    });
                }
            }
            ConstantPoolEntry::Methodref(info) => {
                if let Some(resolved) = resolve_ref(
                    &cf.constant_pool,
                    info.class_index,
                    info.name_and_type_index,
                ) && resolved.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "MethodRef".to_string(),
                        value: resolved,
                    });
                }
            }
            ConstantPoolEntry::Fieldref(info) => {
                if let Some(resolved) = resolve_ref(
                    &cf.constant_pool,
                    info.class_index,
                    info.name_and_type_index,
                ) && resolved.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "FieldRef".to_string(),
                        value: resolved,
                    });
                }
            }
            ConstantPoolEntry::InterfaceMethodref(info) => {
                if let Some(resolved) = resolve_ref(
                    &cf.constant_pool,
                    info.class_index,
                    info.name_and_type_index,
                ) && resolved.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "InterfaceMethodRef".to_string(),
                        value: resolved,
                    });
                }
            }
            _ => {}
        }
    }

    results
}

fn resolve_utf8(cp: &[ConstantPoolEntry], index: u16) -> Option<String> {
    get_utf8(cp, index).map(String::from)
}

fn resolve_class_name(cp: &[ConstantPoolEntry], class_index: u16) -> Option<String> {
    let entry = get_entry(cp, class_index)?;
    if let ConstantPoolEntry::Class(info) = entry {
        resolve_utf8(cp, info.name_index)
    } else {
        None
    }
}

fn resolve_ref(cp: &[ConstantPoolEntry], class_index: u16, nat_index: u16) -> Option<String> {
    let class_name = resolve_class_name(cp, class_index)?;
    let nat = get_entry(cp, nat_index)?;
    if let ConstantPoolEntry::NameAndType(nat) = nat {
        let name = resolve_utf8(cp, nat.name_index)?;
        let descriptor = resolve_utf8(cp, nat.descriptor_index)?;
        Some(format!("{class_name}.{name}:{descriptor}"))
    } else {
        None
    }
}

fn java_version_string(major: u16, _minor: u16) -> String {
    match major {
        45 => "1.1".to_string(),
        46 => "1.2".to_string(),
        47 => "1.3".to_string(),
        48 => "1.4".to_string(),
        49 => "5".to_string(),
        50 => "6".to_string(),
        51 => "7".to_string(),
        52 => "8".to_string(),
        53 => "9".to_string(),
        54 => "10".to_string(),
        55 => "11".to_string(),
        56 => "12".to_string(),
        57 => "13".to_string(),
        58 => "14".to_string(),
        59 => "15".to_string(),
        60 => "16".to_string(),
        61 => "17".to_string(),
        62 => "18".to_string(),
        63 => "19".to_string(),
        64 => "20".to_string(),
        65 => "21".to_string(),
        m if m > 65 => format!("{}+", m - 44),
        m => format!("{m}"),
    }
}

fn format_class_access_flags(flags: ClassAccessFlags) -> Vec<String> {
    let mut result = Vec::new();
    if flags.contains(ClassAccessFlags::PUBLIC) {
        result.push("public".to_string());
    }
    if flags.contains(ClassAccessFlags::FINAL) {
        result.push("final".to_string());
    }
    if flags.contains(ClassAccessFlags::ABSTRACT) {
        result.push("abstract".to_string());
    }
    if flags.contains(ClassAccessFlags::INTERFACE) {
        result.push("interface".to_string());
    }
    if flags.contains(ClassAccessFlags::ANNOTATION) {
        result.push("annotation".to_string());
    }
    if flags.contains(ClassAccessFlags::ENUM) {
        result.push("enum".to_string());
    }
    if flags.contains(ClassAccessFlags::SYNTHETIC) {
        result.push("synthetic".to_string());
    }
    if flags.contains(ClassAccessFlags::MODULE) {
        result.push("module".to_string());
    }
    result
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    /// Minimal valid class file: one `Utf8` and one `Class` entry named `A`.
    const VALID_CLASS: &[u8] = &[
        0xca, 0xfe, 0xba, 0xbe, // magic
        0x00, 0x00, // minor version
        0x00, 0x34, // major version (Java 8)
        0x00, 0x03, // constant pool count
        0x01, 0x00, 0x01, b'A', // Utf8 "A"
        0x07, 0x00, 0x01, // Class #1
        0x00, 0x21, // access flags: public | super
        0x00, 0x02, // this class
        0x00, 0x00, // super class
        0x00, 0x00, // interfaces
        0x00, 0x00, // fields
        0x00, 0x00, // methods
        0x00, 0x00, // attributes
    ];

    const BROKEN_CLASS: &[u8] = b"not a class file";

    fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));

        for (name, contents) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(contents).unwrap();
        }

        zip.finish().unwrap().into_inner()
    }

    fn mixed_jar() -> Vec<u8> {
        jar(&[
            ("com/example/Valid.class", VALID_CLASS),
            ("com/example/Broken.class", BROKEN_CLASS),
        ])
    }

    #[test]
    fn scan_reports_classes_that_could_not_be_parsed() {
        let scan = scan_classes_reader(&mut Cursor::new(mixed_jar())).unwrap();

        assert_eq!(scan.items.len(), 1);
        assert_eq!(scan.items[0].name, "com/example/Valid.class");

        assert_eq!(scan.skipped.len(), 1);
        assert_eq!(scan.skipped[0].name, "com/example/Broken.class");
        assert_ne!(scan.skipped[0].reason, "");
    }

    #[test]
    fn list_classes_still_returns_only_parsed_classes() {
        let entries = list_classes_reader(&mut Cursor::new(mixed_jar())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "com/example/Valid.class");
    }

    #[test]
    fn classes_in_embedded_jars_are_labeled_with_their_jar() {
        let nested = jar(&[("com/example/Inner.class", VALID_CLASS)]);
        let outer = jar(&[
            ("com/example/Outer.class", VALID_CLASS),
            ("META-INF/jarjar/inner.jar", &nested),
        ]);

        let entries = list_classes_reader(&mut Cursor::new(outer)).unwrap();
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();

        assert_eq!(names.len(), 2);
        assert!(names.contains(&"com/example/Outer.class"));
        assert!(
            names.contains(&"META-INF/jarjar/inner.jar!/com/example/Inner.class"),
            "nested class keeps its jar as a prefix, got {names:?}"
        );
    }

    #[test]
    fn grep_and_mixins_report_the_same_skips() {
        let mut cursor = Cursor::new(mixed_jar());
        let grep = scan_grep_complete_reader(&mut cursor, "java/lang/Object").unwrap();
        assert_eq!(grep.skipped.len(), 1);

        let mut cursor = Cursor::new(mixed_jar());
        let mixins = scan_mixins_complete_reader(&mut cursor).unwrap();
        assert_eq!(mixins.skipped.len(), 1);
    }

    #[test]
    fn prefilters_skip_classes_that_cannot_match() {
        let mut cursor = Cursor::new(mixed_jar());
        let grep = scan_grep_reader(&mut cursor, "java/lang/Object").unwrap();

        // The broken entry does not contain the pattern, so it is not a
        // candidate and is not reported as a parse failure.
        assert!(grep.skipped.is_empty());

        let mut cursor = Cursor::new(mixed_jar());
        let mixins = scan_mixins_reader(&mut cursor).unwrap();
        assert!(mixins.skipped.is_empty());
    }

    #[test]
    fn grep_prefilter_keeps_matches_that_span_reference_parts() {
        let bytes = class_with_methodref();
        let jar = jar(&[("a/B.class", bytes.as_slice())]);

        // A ref is compared as `class.name:descriptor`, so these patterns only
        // exist after the scan joins the constant-pool entries.
        for pattern in ["a/B.c", "c:()V"] {
            let mut cursor = Cursor::new(jar.clone());
            let scan = scan_grep_reader(&mut cursor, pattern).unwrap();

            assert_eq!(scan.items.len(), 1, "pattern {pattern:?} should match");
            assert_eq!(scan.items[0].pool_tag, "MethodRef");
        }
    }

    #[test]
    fn group_mixin_overlaps_returns_targets_in_multiple_jars() {
        let entries = vec![
            (
                "a.jar".to_owned(),
                MixinEntry {
                    mixin_class: "MixA".to_owned(),
                    target: "net/minecraft/Foo".to_owned(),
                },
            ),
            (
                "b.jar".to_owned(),
                MixinEntry {
                    mixin_class: "MixB".to_owned(),
                    target: "net/minecraft/Foo".to_owned(),
                },
            ),
            (
                "a.jar".to_owned(),
                MixinEntry {
                    mixin_class: "MixC".to_owned(),
                    target: "net/minecraft/Bar".to_owned(),
                },
            ),
        ];

        let overlaps = group_mixin_overlaps(&entries);

        assert_eq!(overlaps.len(), 1, "only Foo is targeted by multiple JARs");
        assert_eq!(overlaps[0].target, "net/minecraft/Foo");
        assert_eq!(overlaps[0].mixins.len(), 2);
        assert_eq!(overlaps[0].mixins[0].jar, "a.jar");
        assert_eq!(overlaps[0].mixins[0].mixin_class, "MixA");
        assert_eq!(overlaps[0].mixins[1].jar, "b.jar");
        assert_eq!(overlaps[0].mixins[1].mixin_class, "MixB");
    }

    #[test]
    fn group_mixin_overlaps_ignores_single_jar_targets() {
        let entries = vec![
            (
                "a.jar".to_owned(),
                MixinEntry {
                    mixin_class: "MixA".to_owned(),
                    target: "net/minecraft/Foo".to_owned(),
                },
            ),
            (
                "a.jar".to_owned(),
                MixinEntry {
                    mixin_class: "MixB".to_owned(),
                    target: "net/minecraft/Foo".to_owned(),
                },
            ),
        ];

        // Both mixins are from the same JAR, so no overlap.
        assert!(group_mixin_overlaps(&entries).is_empty());
    }

    #[test]
    fn find_mixin_overlaps_buffers_empty() {
        assert!(find_mixin_overlaps_buffers(&[]).unwrap().is_empty());
    }

    #[test]
    fn mixin_class_name_drops_the_entry_suffix() {
        assert_eq!(mixin_class_name("a/B.class"), "a/B");
        assert_eq!(mixin_class_name("a.jar!/a/B.class"), "a.jar!/a/B");
    }

    fn overlap(target: &str, jar: &str, mixin_class: &str) -> MixinOverlap {
        MixinOverlap {
            target: target.to_owned(),
            mixins: vec![OverlapEntry {
                jar: jar.to_owned(),
                mixin_class: mixin_class.to_owned(),
            }],
        }
    }

    #[test]
    fn group_mixin_pairs_collects_shared_targets_per_jar_pair() {
        let overlaps = vec![
            MixinOverlap {
                target: "net/minecraft/Foo".to_owned(),
                mixins: vec![
                    OverlapEntry {
                        jar: "a.jar".to_owned(),
                        mixin_class: "MixA".to_owned(),
                    },
                    OverlapEntry {
                        jar: "b.jar".to_owned(),
                        mixin_class: "MixB".to_owned(),
                    },
                ],
            },
            MixinOverlap {
                target: "net/minecraft/Bar".to_owned(),
                mixins: vec![
                    OverlapEntry {
                        jar: "a.jar".to_owned(),
                        mixin_class: "MixA".to_owned(),
                    },
                    OverlapEntry {
                        jar: "b.jar".to_owned(),
                        mixin_class: "MixB".to_owned(),
                    },
                ],
            },
            overlap("net/minecraft/Baz", "a.jar", "MixA"),
        ];

        let pairs = group_mixin_pairs(&overlaps);

        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].jar_a, "a.jar");
        assert_eq!(pairs[0].jar_b, "b.jar");
        assert_eq!(
            pairs[0].shared_targets,
            ["net/minecraft/Bar", "net/minecraft/Foo"]
        );
    }

    fn injection(
        jar: &str,
        mixin_class: &str,
        annotation: &str,
        at: Option<&str>,
    ) -> (String, MixinInjection) {
        (
            jar.to_owned(),
            MixinInjection {
                mixin_class: mixin_class.to_owned(),
                target: "net/minecraft/Foo".to_owned(),
                annotation: annotation.to_owned(),
                method: "tick".to_owned(),
                at: at.map(str::to_owned),
            },
        )
    }

    #[test]
    fn group_mixin_conflicts_requires_two_jars_on_the_same_method() {
        let entries = vec![
            injection("a.jar", "MixA", "Inject", Some("HEAD")),
            injection("b.jar", "MixB", "Redirect", None),
            injection("a.jar", "MixA", "ModifyArg", None),
        ];

        let conflicts = group_mixin_conflicts(&entries);

        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].target, "net/minecraft/Foo");
        assert_eq!(conflicts[0].method, "tick");
        assert_eq!(conflicts[0].injections.len(), 3);
        assert_eq!(conflicts[0].injections[0].jar, "a.jar");
        assert_eq!(conflicts[0].injections[0].at.as_deref(), Some("HEAD"));
    }

    #[test]
    fn group_mixin_conflicts_ignores_one_jar_injecting_twice() {
        let entries = vec![
            injection("a.jar", "MixA", "Inject", Some("HEAD")),
            injection("a.jar", "MixB", "ModifyArg", None),
        ];

        assert!(group_mixin_conflicts(&entries).is_empty());
    }

    /// A `Long` occupies two constant-pool slots, so the entry after it is #3.
    fn class_with_two_slot_constant() -> Vec<u8> {
        vec![
            0xca, 0xfe, 0xba, 0xbe, // magic
            0x00, 0x00, // minor version
            0x00, 0x34, // major version (Java 8)
            0x00, 0x05, // constant pool count
            0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, // Long #1
            0x01, 0x00, 0x01, b'A', // Utf8 "A" #3
            0x07, 0x00, 0x03, // Class #4
            0x00, 0x31, // access flags: public | final | super
            0x00, 0x04, // this class
            0x00, 0x00, // super class
            0x00, 0x00, // interfaces
            0x00, 0x00, // fields
            0x00, 0x00, // methods
            0x00, 0x00, // attributes
        ]
    }

    /// Every constant-pool tag that carries a fixed-size payload.
    fn class_with_numeric_constants() -> Vec<u8> {
        vec![
            0xca, 0xfe, 0xba, 0xbe, // magic
            0x00, 0x00, // minor version
            0x00, 0x34, // major version (Java 8)
            0x00, 0x07, // constant pool count
            0x01, 0x00, 0x01, b'A', // Utf8 "A" #1
            0x03, 0x00, 0x00, 0x00, 0x2a, // Integer #2
            0x04, 0x3f, 0x80, 0x00, 0x00, // Float #3
            0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2a, // Double #4
            0x07, 0x00, 0x01, // Class #6
            0x00, 0x21, // access flags: public | super
            0x00, 0x06, // this class
            0x00, 0x00, // super class
            0x00, 0x00, // interfaces
            0x00, 0x00, // fields
            0x00, 0x00, // methods
            0x00, 0x00, // attributes
        ]
    }

    /// A method whose attribute body has to be skipped by its declared length.
    fn class_with_method_attribute() -> Vec<u8> {
        vec![
            0xca, 0xfe, 0xba, 0xbe, // magic
            0x00, 0x00, // minor version
            0x00, 0x34, // major version (Java 8)
            0x00, 0x06, // constant pool count
            0x01, 0x00, 0x01, b'A', // Utf8 "A" #1
            0x07, 0x00, 0x01, // Class #2
            0x01, 0x00, 0x01, b'm', // Utf8 "m" #3
            0x01, 0x00, 0x03, b'(', b')', b'V', // Utf8 "()V" #4
            0x01, 0x00, 0x04, b'C', b'o', b'd', b'e', // Utf8 "Code" #5
            0x00, 0x21, // access flags: public | super
            0x00, 0x02, // this class
            0x00, 0x00, // super class
            0x00, 0x00, // interfaces
            0x00, 0x00, // fields
            0x00, 0x01, // methods
            0x00, 0x01, // method access flags: public
            0x00, 0x03, // name index
            0x00, 0x04, // descriptor index
            0x00, 0x01, // attribute count
            0x00, 0x05, // "Code"
            0x00, 0x00, 0x00, 0x02, // body length
            0x00, 0x00, // body
            0x00, 0x00, // class attributes
        ]
    }

    /// A class with one `Methodref` to `a/B.c:()V`.
    fn class_with_methodref() -> Vec<u8> {
        vec![
            0xca, 0xfe, 0xba, 0xbe, // magic
            0x00, 0x00, // minor version
            0x00, 0x34, // major version (Java 8)
            0x00, 0x09, // constant pool count
            0x01, 0x00, 0x03, b'a', b'/', b'B', // Utf8 "a/B" #1
            0x07, 0x00, 0x01, // Class #2
            0x01, 0x00, 0x10, b'j', b'a', b'v', b'a', b'/', b'l', b'a', b'n', b'g', b'/', b'O',
            b'b', b'j', b'e', b'c', b't', // Utf8 "java/lang/Object" #3
            0x07, 0x00, 0x03, // Class #4
            0x01, 0x00, 0x01, b'c', // Utf8 "c" #5
            0x01, 0x00, 0x03, b'(', b')', b'V', // Utf8 "()V" #6
            0x0c, 0x00, 0x05, 0x00, 0x06, // NameAndType #7
            0x0a, 0x00, 0x02, 0x00, 0x07, // Methodref #8
            0x00, 0x21, // access flags: public | super
            0x00, 0x02, // this class
            0x00, 0x04, // super class
            0x00, 0x00, // interfaces
            0x00, 0x00, // fields
            0x00, 0x00, // methods
            0x00, 0x00, // attributes
        ]
    }

    #[test]
    fn header_parse_matches_the_full_parser() {
        let two_slot = class_with_two_slot_constant();
        let numeric = class_with_numeric_constants();
        let attributed = class_with_method_attribute();

        for bytes in [
            VALID_CLASS,
            two_slot.as_slice(),
            numeric.as_slice(),
            attributed.as_slice(),
        ] {
            let (_, full) = parse_classfile(bytes).unwrap();
            let header = parse_class_header(bytes).unwrap();

            assert_eq!(header.major_version, full.major_version);
            assert_eq!(header.minor_version, full.minor_version);
            assert_eq!(header.access_flags, full.access_flags);
        }
    }

    #[test]
    fn header_parse_rejects_truncated_and_unknown_constant_pool() {
        let truncated = &VALID_CLASS[..10];
        assert!(parse_class_header(truncated).is_err());
        assert!(parse_classfile(truncated).is_err());

        let mut bad_tag = VALID_CLASS.to_vec();
        bad_tag[10] = 0xEE;
        assert!(parse_class_header(&bad_tag).is_err());
        assert!(parse_classfile(&bad_tag).is_err());
    }

    #[test]
    fn needle_search_handles_edges() {
        assert!(has_needle(b"abcdef", b"cd"));
        assert!(has_needle(b"abc", b"abc"));
        assert!(!has_needle(b"abc", b"abcd"));
        assert!(!has_needle(b"", b"a"));
        assert!(has_needle(b"abc", b""));
        assert!(!has_needle(b"aaac", b"aab"));
        assert!(has_needle(b"aaab", b"aab"));
    }
}
