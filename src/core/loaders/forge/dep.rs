//! Dependency extraction from `mods.toml`.

use super::super::super::dep::types::{DepEntry, DepKind, LoadOrder, VersionRange};
use super::metadata::parse;
use crate::error::Result;

/// Extracts dependencies from a Forge `mods.toml` document.
///
/// # Errors
///
/// Returns an error when the TOML is malformed or does not match the schema.
pub fn extract(raw: &str) -> Result<Vec<DepEntry>> {
    let meta = parse(raw)?;
    let mut deps = Vec::new();

    for deps_vec in meta.dependencies.values() {
        for dep in deps_vec {
            let kind = forge_dep_kind(dep.dep_type.as_deref(), dep.mandatory);
            let load_order = if kind.is_positive() {
                forge_load_order(dep.ordering.as_deref())
            } else {
                None
            };

            let mut entry = DepEntry::new(
                dep.mod_id.clone(),
                kind,
                VersionRange::parse(dep.version_range.clone()),
            );
            if let Some(order) = load_order {
                entry = entry.with_load_order(order);
            }

            deps.push(entry);
        }
    }

    Ok(deps)
}

/// Maps the declared dependency type and requiredness to a presence kind.
pub(crate) fn forge_dep_kind(dep_type: Option<&str>, mandatory: Option<bool>) -> DepKind {
    let lower_type = dep_type.map(str::to_lowercase);
    match lower_type.as_deref() {
        Some("incompatible") => DepKind::Incompatible,
        Some("discouraged") => DepKind::Discouraged,
        _ => {
            if matches!(lower_type.as_deref(), Some("optional")) || mandatory == Some(false) {
                DepKind::Optional
            } else {
                DepKind::Required
            }
        }
    }
}

/// Maps a Forge `ordering` value to this mod's order relative to the dependency.
pub(crate) fn forge_load_order(ordering: Option<&str>) -> Option<LoadOrder> {
    match ordering.map(str::to_ascii_uppercase).as_deref() {
        Some("BEFORE") => Some(LoadOrder::Before),
        Some("AFTER") => Some(LoadOrder::After),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::default_trait_access)]
mod tests {
    use super::*;
    use crate::core::dep::types::{DepKind, LoadOrder};

    #[test]
    fn extract_required_and_optional() {
        let toml = r#"
[[mods]]
modId = "testmod"
version = "1.0.0"

[[dependencies.testmod]]
modId = "minecraft"
type = "required"
versionRange = ">=1.20"
mandatory = true

[[dependencies.testmod]]
modId = "optional-lib"
type = "optional"
versionRange = ">=2.0"
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 2);
        assert!(
            deps.iter()
                .any(|d| d.name == "minecraft" && d.kind == DepKind::Required)
        );
        assert!(
            deps.iter()
                .any(|d| d.name == "optional-lib" && d.kind == DepKind::Optional)
        );
    }

    #[test]
    fn extract_mandatory_false_without_type() {
        let toml = r#"
[[mods]]
modId = "testmod"

[[dependencies.testmod]]
modId = "soft-dep"
mandatory = false
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "soft-dep");
        assert_eq!(deps[0].kind, DepKind::Optional);
    }

    #[test]
    fn extract_ordering_before() {
        let toml = r#"
[[mods]]
modId = "testmod"

[[dependencies.testmod]]
modId = "other-mod"
ordering = "BEFORE"
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "other-mod");
        assert_eq!(deps[0].kind, DepKind::Required);
        assert_eq!(deps[0].load_order, Some(LoadOrder::Before));
    }

    #[test]
    fn extract_ordering_after_keeps_requiredness() {
        let toml = r#"
[[mods]]
modId = "testmod"

[[dependencies.testmod]]
modId = "other-mod"
ordering = "AFTER"
mandatory = false
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].kind, DepKind::Optional);
        assert_eq!(deps[0].load_order, Some(LoadOrder::After));
    }

    #[test]
    fn extract_incompatible() {
        let toml = r#"
[[mods]]
modId = "testmod"
version = "1.0.0"

[[dependencies.testmod]]
modId = "bad-mod"
type = "incompatible"
versionRange = "<1.0"
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "bad-mod");
        assert_eq!(deps[0].kind, DepKind::Incompatible);
        assert_eq!(deps[0].version_range.raw.as_deref(), Some("<1.0"));
    }

    #[test]
    fn extract_empty_when_no_deps() {
        let toml = r#"
[[mods]]
modId = "testmod"
version = "1.0.0"
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps, []);
    }
}
