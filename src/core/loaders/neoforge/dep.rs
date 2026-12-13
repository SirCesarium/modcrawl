//! Dependency extraction from `neoforge.mods.toml`.

use super::super::super::dep::types::{DepEntry, VersionRange};
use super::super::forge::dep::{forge_dep_kind, forge_load_order};
use super::super::forge::metadata::parse;
use crate::error::Result;

/// Extracts dependencies from a `NeoForge` `mods.toml` document.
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
versionRange = ">=1.21"
mandatory = true

[[dependencies.testmod]]
modId = "opt-lib"
type = "optional"
versionRange = ">=3.0"
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 2);
        assert!(
            deps.iter()
                .any(|d| d.name == "minecraft" && d.kind == DepKind::Required)
        );
        assert!(
            deps.iter()
                .any(|d| d.name == "opt-lib" && d.kind == DepKind::Optional)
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
    fn extract_discouraged() {
        let toml = r#"
[[mods]]
modId = "testmod"

[[dependencies.testmod]]
modId = "bad-mod"
type = "discouraged"
"#;
        let deps = extract(toml).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "bad-mod");
        assert_eq!(deps[0].kind, DepKind::Discouraged);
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
