//! Dependency extraction from `quilt.mod.json`.

use serde_json::from_str;

use super::metadata::{QuiltModMetadata, QuiltVersions};
use crate::core::dep::types::{DepEntry, DepKind, VersionRange};
use crate::error::Result;

/// Extracts dependencies and incompatibilities from a `quilt.mod.json`
/// document.
///
/// Arrays in `depends` mean any of the listed mods, so each member becomes an
/// optional edge: the group is required, no single member is. Arrays in
/// `breaks` mean all of the listed mods and map to one incompatibility each.
/// A dependency guarded by `unless` is conditional and also becomes optional.
///
/// # Errors
///
/// Returns an error when the JSON is malformed or does not match the schema.
pub fn extract(raw: &str) -> Result<Vec<DepEntry>> {
    let meta = from_str::<QuiltModMetadata>(raw)?;
    let mut deps = Vec::new();

    for entry in &meta.quilt_loader.depends {
        for dep in entry.dependencies() {
            let optional = entry.is_group() || dep.optional() || dep.unless().is_some();
            let kind = if optional {
                DepKind::Optional
            } else {
                DepKind::Required
            };
            let version_range = VersionRange::parse_quilt(dep.versions().map(QuiltVersions::join));

            deps.push(DepEntry::new(dep.id(), kind, version_range));
        }
    }

    for entry in &meta.quilt_loader.breaks {
        for dep in entry.dependencies() {
            let version_range = VersionRange::parse_quilt(dep.versions().map(QuiltVersions::join));

            deps.push(DepEntry::new(
                dep.id(),
                DepKind::Incompatible,
                version_range,
            ));
        }
    }

    Ok(deps)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn extract_depends() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [
                    {"id": "quilt_loader", "versions": ">=0.19.1"},
                    {"id": "minecraft", "versions": [">=1.20", "<1.21"]},
                    {"id": "java", "versions": {"all": [">=17"]}},
                    "bare_dep"
                ]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 4);
        assert_eq!(deps[0].name, "quilt_loader");
        assert_eq!(deps[0].kind, DepKind::Required);
        assert_eq!(deps[0].version_range.min.as_deref(), Some("0.19.1"));
        assert_eq!(deps[1].name, "minecraft");
        assert_eq!(deps[1].kind, DepKind::Required);
        assert_eq!(deps[1].version_range.raw.as_deref(), Some(">=1.20 | <1.21"));
        assert_eq!(deps[1].version_range.min, None);
        assert_eq!(deps[1].version_range.max, None);
        assert_eq!(deps[2].name, "java");
        assert_eq!(deps[2].kind, DepKind::Required);
        assert_eq!(deps[2].version_range.min.as_deref(), Some("17"));
        assert_eq!(deps[2].version_range.max, None);
        assert_eq!(deps[3].name, "bare_dep");
        assert_eq!(deps[3].kind, DepKind::Required);
        assert_eq!(deps[3].version_range.raw, None);
    }

    #[test]
    fn extract_any_versions_are_raw_only() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [
                    {"id": "minecraft", "versions": {"any": [">=1.20", "<1.21"]}}
                ]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].version_range.raw.as_deref(), Some(">=1.20 | <1.21"));
        assert_eq!(deps[0].version_range.min, None);
        assert_eq!(deps[0].version_range.max, None);
    }

    #[test]
    fn extract_all_versions_intersect_bounds() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [
                    {"id": "minecraft", "versions": {"all": [">=1.20", "<1.21"]}}
                ]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].version_range.raw.as_deref(), Some(">=1.20 <1.21"));
        assert_eq!(deps[0].version_range.min.as_deref(), Some("1.20"));
        assert_eq!(deps[0].version_range.max.as_deref(), Some("1.21"));
        assert!(!deps[0].version_range.max_inclusive);
    }

    #[test]
    fn extract_optional() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [
                    {"id": "opt_mod", "optional": true, "versions": ">=1.0.0"}
                ]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "opt_mod");
        assert_eq!(deps[0].kind, DepKind::Optional);
        assert_eq!(deps[0].version_range.min.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn dependency_arrays_are_alternatives() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [["quilt_rendering_api", "quilt_networking_api"]]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 2);
        assert!(deps.iter().all(|dep| dep.kind == DepKind::Optional));
        assert_eq!(deps[0].name, "quilt_rendering_api");
        assert_eq!(deps[1].name, "quilt_networking_api");
    }

    #[test]
    fn unless_makes_the_dependency_optional() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [{"id": "sodium", "unless": "indium"}]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "sodium");
        assert_eq!(deps[0].kind, DepKind::Optional);
    }

    #[test]
    fn breaks_are_incompatibilities() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "breaks": [
                    {"id": "sodium", "versions": "<1.0.0"},
                    ["old_api", "older_api"]
                ]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps.len(), 3);
        assert!(deps.iter().all(|dep| dep.kind == DepKind::Incompatible));
        assert_eq!(deps[0].name, "sodium");
        assert_eq!(deps[0].version_range.max.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn bare_version_uses_quilt_caret_semantics() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [{"id": "minecraft", "versions": "1.20.1"}]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps[0].version_range.min.as_deref(), Some("1.20.1"));
        assert_eq!(deps[0].version_range.max.as_deref(), Some("2.0.0"));
    }

    #[test]
    fn exact_version_stays_exact() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0",
                "depends": [{"id": "minecraft", "versions": "=1.20.1"}]
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps[0].version_range.min.as_deref(), Some("1.20.1"));
        assert_eq!(deps[0].version_range.max.as_deref(), Some("1.20.1"));
        assert!(deps[0].version_range.max_inclusive);
    }

    #[test]
    fn extract_empty_when_no_deps() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "testmod",
                "version": "1.0.0"
            }
        }"#;
        let deps = extract(json).unwrap();
        assert_eq!(deps, []);
    }
}
