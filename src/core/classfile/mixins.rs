//! Mixin targets, injections, conflicts, and overlaps.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};
use std::path::Path;

use serde::Serialize;
use zipcrawl::ZipManager;

use super::mixin_extract::{mixin_injections_impl, mixins_impl};
use super::scan::ClassScan;
use crate::error::Result;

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
#[cfg(any(feature = "cli", test))]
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
#[cfg(any(feature = "cli", test))]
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
#[cfg(any(feature = "cli", test))]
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
#[cfg(any(feature = "cli", test))]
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{
        MixinEntry, MixinInjection, MixinOverlap, OverlapEntry, find_mixin_overlaps_buffers,
        group_mixin_conflicts, group_mixin_overlaps, group_mixin_pairs,
    };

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
}
