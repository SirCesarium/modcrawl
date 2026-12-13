//! Dependency extraction and JAR-in-JAR discovery.

pub mod types;

use std::collections::HashMap;
use std::io::{Read, Seek};
use std::panic;
use std::path::Path;

use zipcrawl::{ZipEntry, ZipManager};

use types::DepKind;

pub use types::{DepEntry, DepReport, JarInJar};

use crate::core::REGISTRY;
use crate::core::embedded;
use crate::core::metadata::read_metadata_string;
use crate::error::Result;

/// Analyze dependencies of a mod/plugin JAR.
///
/// When `include_jij` is `false`, jar-in-jar entries are still scanned
/// internally to filter bundled deps, but not included in the report.
///
/// # Errors
///
/// Returns an error if the file cannot be read or is not a valid ZIP archive.
pub fn analyze(path: &Path, include_jij: bool) -> Result<DepReport> {
    let mut mng = ZipManager::new(path)?;
    analyze_impl(&mut mng, include_jij)
}

/// Analyze dependencies from a ZIP archive read via a `Read` impl.
///
/// When `include_jij` is `false`, jar-in-jar entries are still scanned
/// internally to filter bundled deps, but not included in the report.
///
/// # Errors
///
/// Returns an error if the data cannot be read or is not a valid ZIP archive.
pub fn analyze_reader<R: Read>(reader: &mut R, include_jij: bool) -> Result<DepReport> {
    let mut mng = ZipManager::from_reader(reader)?;
    analyze_impl(&mut mng, include_jij)
}

pub(crate) fn analyze_impl<R: Read + Seek>(
    mng: &mut ZipManager<R>,
    include_jij: bool,
) -> Result<DepReport> {
    let entries = mng.entries()?;
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let mod_type = REGISTRY.detect_archive(mng)?;

    let mut dependencies = match REGISTRY.find_metadata_file(&mod_type, &names) {
        Some(file) => {
            let raw = read_metadata_string(mng, file)?;
            let deps = match panic::catch_unwind(|| REGISTRY.extract_deps(&mod_type, &raw)) {
                Ok(res) => res?,
                Err(_) => Vec::new(),
            };
            dedup_deps(deps)
        }
        None => embedded_deps(mng)?,
    };

    let jar_in_jar = find_embedded_jars(&entries);
    if !jar_in_jar.is_empty() {
        dependencies.retain(|dep| !is_bundled(&dep.name, &jar_in_jar));
    }

    Ok(DepReport {
        dependencies,
        jar_in_jar: if include_jij { jar_in_jar } else { Vec::new() },
    })
}

/// Dependencies of a shell jar, whose real mod sits inside an embedded one.
fn embedded_deps<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<Vec<DepEntry>> {
    let Some((mod_type, raw)) = embedded::read_raw(mng)? else {
        return Ok(Vec::new());
    };

    Ok(dedup_deps(REGISTRY.extract_deps(&mod_type, &raw)?))
}

/// Merge duplicate `DepEntry` values by name.
///
/// Presence kinds merge to the strongest declaration. Negative and presence
/// declarations are kept side by side, so a mod that declares an id as both
/// required and incompatible surfaces both rather than silently dropping one.
/// An ordering-only entry folds its order into the presence entry.
fn dedup_deps(raw: Vec<DepEntry>) -> Vec<DepEntry> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<DepEntry>> = HashMap::new();

    for dep in raw {
        if !groups.contains_key(&dep.name) {
            order.push(dep.name.clone());
        }
        groups.entry(dep.name.clone()).or_default().push(dep);
    }

    let mut out = Vec::new();
    for name in order {
        let Some(entries) = groups.remove(&name) else {
            continue;
        };

        let mut positive: Option<DepEntry> = None;
        let mut negative: Option<DepEntry> = None;
        let mut ordering: Option<DepEntry> = None;

        for dep in entries {
            if dep.kind.is_positive() {
                positive = match positive {
                    Some(current) if presence_rank(current.kind) >= presence_rank(dep.kind) => {
                        let mut current = current;
                        current.load_order = current.load_order.or(dep.load_order);
                        Some(current)
                    }
                    Some(current) => {
                        let mut winner = dep;
                        winner.load_order = winner.load_order.or(current.load_order);
                        Some(winner)
                    }
                    None => Some(dep),
                };
            } else if matches!(dep.kind, DepKind::Incompatible | DepKind::Discouraged) {
                negative = match negative {
                    Some(current) if negative_rank(current.kind) >= negative_rank(dep.kind) => {
                        Some(current)
                    }
                    _ => Some(dep),
                };
            } else {
                ordering = match ordering {
                    Some(current) if current.load_order.is_some() => Some(current),
                    _ => Some(dep),
                };
            }
        }

        if let Some(mut dep) = positive {
            dep.load_order = dep.load_order.or(ordering.and_then(|dep| dep.load_order));
            out.push(dep);
        } else if let Some(dep) = ordering {
            out.push(dep);
        }

        if let Some(dep) = negative {
            out.push(dep);
        }
    }

    out
}

/// Precedence among presence kinds: required beats every softer declaration.
fn presence_rank(kind: DepKind) -> u8 {
    match kind {
        DepKind::Required => 4,
        DepKind::Optional => 3,
        DepKind::Recommended => 2,
        DepKind::Suggested => 1,
        _ => 0,
    }
}

/// Precedence among negative kinds: incompatible is stronger than discouraged.
fn negative_rank(kind: DepKind) -> u8 {
    match kind {
        DepKind::Incompatible => 1,
        _ => 0,
    }
}

pub(crate) fn find_embedded_jars(entries: &[ZipEntry]) -> Vec<JarInJar> {
    entries
        .iter()
        .filter(|e| {
            !e.is_dir
                && Path::new(&e.name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        })
        .map(|e| JarInJar {
            path: e.name.clone(),
        })
        .collect()
}

fn is_bundled(name: &str, jars: &[JarInJar]) -> bool {
    let prefix = format!("{name}-");

    jars.iter().any(|j| {
        let stem = Path::new(&j.path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();

        if stem == name {
            return true;
        }

        stem.strip_prefix(&prefix)
            .is_some_and(|suffix| suffix.starts_with(|c: char| c.is_ascii_digit()))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::core::dep::types::{DepKind, LoadOrder, VersionRange};

    fn entry(name: &str, kind: DepKind) -> DepEntry {
        DepEntry::new(name, kind, VersionRange::parse(None))
    }

    fn entry_with_range(name: &str, kind: DepKind, range: &str) -> DepEntry {
        DepEntry::new(name, kind, VersionRange::parse(Some(range.to_owned())))
    }

    fn jar(path: &str) -> JarInJar {
        JarInJar {
            path: path.to_owned(),
        }
    }

    #[test]
    fn dedup_empty() {
        assert_eq!(dedup_deps(vec![]), []);
    }

    #[test]
    fn dedup_no_duplicates() {
        let deps = vec![entry("a", DepKind::Required), entry("b", DepKind::Optional)];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn dedup_higher_priority_wins() {
        let deps = vec![entry("x", DepKind::Optional), entry("x", DepKind::Required)];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].kind, DepKind::Required);
    }

    #[test]
    fn dedup_same_kind_preserves_first() {
        let deps = vec![entry("x", DepKind::Optional), entry("x", DepKind::Optional)];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].kind, DepKind::Optional);
    }

    #[test]
    fn dedup_mixed_unique_and_dupes() {
        let deps = vec![
            entry("a", DepKind::Required),
            entry("b", DepKind::Suggested),
            entry("a", DepKind::LoadOrder).with_load_order(LoadOrder::Before),
        ];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].kind, DepKind::Required);
        assert_eq!(result[0].name, "a");
        assert_eq!(result[0].load_order, Some(LoadOrder::Before));
        assert_eq!(result[1].name, "b");
    }

    #[test]
    fn dedup_keeps_positive_and_negative_declarations() {
        let deps = vec![
            entry("lib", DepKind::Required),
            entry("lib", DepKind::Incompatible),
        ];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 2);
        assert!(
            result
                .iter()
                .any(|dep| dep.kind == DepKind::Required && dep.name == "lib")
        );
        assert!(
            result
                .iter()
                .any(|dep| dep.kind == DepKind::Incompatible && dep.name == "lib")
        );
    }

    #[test]
    fn dedup_incompatible_beats_discouraged() {
        let deps = vec![
            entry("lib", DepKind::Discouraged),
            entry("lib", DepKind::Incompatible),
        ];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].kind, DepKind::Incompatible);
    }

    #[test]
    fn dedup_folds_ordering_into_an_optional_entry() {
        let deps = vec![
            entry("lib", DepKind::Optional),
            entry("lib", DepKind::LoadOrder).with_load_order(LoadOrder::After),
        ];
        let result = dedup_deps(deps);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].kind, DepKind::Optional);
        assert_eq!(result[0].load_order, Some(LoadOrder::After));
    }

    #[test]
    fn dedup_keeps_the_winning_entries_version_range() {
        let deps = vec![
            entry_with_range("lib", DepKind::Suggested, ">=1.0"),
            entry_with_range("lib", DepKind::Required, ">=2.0"),
        ];

        let result = dedup_deps(deps);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].kind, DepKind::Required);
        assert_eq!(result[0].version_range.raw, Some(">=2.0".to_owned()));
    }

    #[test]
    fn dedup_result_is_the_same_regardless_of_input_order() {
        let suggested = entry_with_range("lib", DepKind::Suggested, ">=1.0");
        let required = entry_with_range("lib", DepKind::Required, ">=2.0");

        let low_first = dedup_deps(vec![suggested.clone(), required.clone()]);
        let high_first = dedup_deps(vec![required, suggested]);

        assert_eq!(low_first[0].kind, DepKind::Required);
        assert_eq!(low_first[0].version_range.raw, Some(">=2.0".to_owned()));
        assert_eq!(high_first[0].kind, DepKind::Required);
        assert_eq!(high_first[0].version_range.raw, Some(">=2.0".to_owned()));
    }

    #[test]
    fn dedup_equal_priority_keeps_first_version_range() {
        let deps = vec![
            entry_with_range("lib", DepKind::Optional, ">=1.0"),
            entry_with_range("lib", DepKind::Optional, ">=3.0"),
        ];

        let result = dedup_deps(deps);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].kind, DepKind::Optional);
        assert_eq!(result[0].version_range.raw, Some(">=1.0".to_owned()));
    }

    fn zip_entry(name: &str, is_dir: bool) -> ZipEntry {
        ZipEntry::new(name, is_dir, 0, 0)
    }

    #[test]
    fn find_jars_empty_when_no_jars() {
        let entries = vec![zip_entry("META-INF/MANIFEST.MF", false)];
        assert_eq!(find_embedded_jars(&entries), []);
    }

    #[test]
    fn find_jars_finds_jar_files() {
        let entries = vec![
            zip_entry("META-INF/jars/foo.jar", false),
            zip_entry("META-INF/jars/bar.jar", false),
            zip_entry("fabric.mod.json", false),
        ];
        let jars = find_embedded_jars(&entries);
        assert_eq!(jars.len(), 2);
        assert_eq!(jars[0].path, "META-INF/jars/foo.jar");
        assert_eq!(jars[1].path, "META-INF/jars/bar.jar");
    }

    #[test]
    fn find_jars_case_insensitive() {
        let entries = vec![
            zip_entry("libs/foo.JAR", false),
            zip_entry("libs/bar.Jar", false),
        ];
        assert_eq!(find_embedded_jars(&entries).len(), 2);
    }

    #[test]
    fn find_jars_excludes_directories() {
        let entries = vec![zip_entry("libs/", true)];
        assert_eq!(find_embedded_jars(&entries), []);
    }

    #[test]
    fn find_jars_in_subdirectories() {
        let entries = vec![zip_entry("META-INF/jars/dep-1.0.jar", false)];
        let jars = find_embedded_jars(&entries);
        assert_eq!(jars.len(), 1);
        assert_eq!(jars[0].path, "META-INF/jars/dep-1.0.jar");
    }

    #[test]
    fn bundled_exact_stem_match() {
        assert!(is_bundled("foo", &[jar("foo.jar")]));
    }

    #[test]
    fn bundled_prefix_match() {
        assert!(is_bundled("foo", &[jar("foo-1.0.jar")]));
    }

    #[test]
    fn bundled_no_match() {
        assert!(!is_bundled("foo", &[jar("bar.jar")]));
    }

    #[test]
    fn bundled_empty_jars() {
        assert!(!is_bundled("foo", &[]));
    }

    #[test]
    fn bundled_match_in_subdir() {
        assert!(is_bundled(
            "flywheel",
            &[jar("META-INF/jars/flywheel-1.0.0.jar")]
        ));
    }

    #[test]
    fn a_shared_artifact_prefix_does_not_bundle_a_real_dependency() {
        assert!(!is_bundled("library", &[jar("library-common-2.0.jar")]));
    }

    #[test]
    fn a_multi_segment_version_stem_bundles_the_dependency() {
        assert!(is_bundled("fabric-api", &[jar("fabric-api-0.92.0.jar")]));
    }

    #[test]
    fn a_hyphenated_name_with_a_version_bundles_the_dependency() {
        assert!(is_bundled(
            "cloth-config",
            &[jar("cloth-config-16.0.0.jar")]
        ));
    }
}
