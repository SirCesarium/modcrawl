//! Metadata types for `mods.toml`.

use std::collections::BTreeMap;
use std::fmt;
use std::result::Result as StdResult;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use toml::{Table, Value as TomlValue, from_str};

use crate::error::Result;

const DEP_KEY: &str = "dependencies";
const DEP_KEY_PREFIX: &str = "dependencies.";

/// Parses a Forge or `NeoForge` `mods.toml` document.
///
/// # Errors
///
/// Returns an error when the TOML is malformed or does not match the schema.
pub fn parse(input: &str) -> Result<ModsTomlMetadata> {
    let mut doc = from_str::<TomlValue>(input)?;
    fold_dotted_dep_keys(&mut doc);

    Ok(ModsTomlMetadata::deserialize(doc)?)
}

/// Re-home literal dotted root keys under `dependencies`.
///
/// TOML allows dots inside quoted keys, so `[["dependencies.modid"]]` becomes a
/// single root key named `dependencies.modid` rather than a nested table. With
/// no `dependencies` key in the document the field falls back to its default
/// and the whole section is dropped without an error.
fn fold_dotted_dep_keys(doc: &mut TomlValue) {
    let TomlValue::Table(table) = doc else {
        return;
    };

    let dotted: Vec<String> = table
        .keys()
        .filter(|key| key.starts_with(DEP_KEY_PREFIX))
        .cloned()
        .collect();

    let moved: Vec<(String, TomlValue)> = dotted
        .iter()
        .filter_map(|key| {
            let suffix = key.strip_prefix(DEP_KEY_PREFIX)?;
            table.remove(key).map(|value| (suffix.to_owned(), value))
        })
        .collect();

    if moved.is_empty() {
        return;
    }

    if let TomlValue::Table(nested) = table
        .entry(DEP_KEY.to_owned())
        .or_insert_with(|| TomlValue::Table(Table::new()))
    {
        nested.extend(moved);
    }
}

/// Read `dependencies` without letting one malformed key sink the whole entry.
///
/// TOML bare keys cannot contain `.`, so `[[dependencies.1.21-1.10]]` nests
/// instead of naming its key: the dependency arrays are still there, just
/// deeper. Collect them from wherever they landed and skip anything that is
/// not made of dependencies.
fn lenient_deps<'de, D>(
    deserializer: D,
) -> StdResult<BTreeMap<String, Vec<ModsTomlDependency>>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = TomlValue::deserialize(deserializer)?;
    let Some(table) = raw.as_table() else {
        return Ok(BTreeMap::new());
    };

    Ok(table
        .iter()
        .map(|(key, value)| (key.clone(), deps_in(value)))
        .filter(|(_, deps)| !deps.is_empty())
        .collect())
}

/// Gather every dependency array below `value`, however deeply it is nested.
fn deps_in(value: &TomlValue) -> Vec<ModsTomlDependency> {
    match value {
        TomlValue::Array(items) => items
            .iter()
            .filter_map(|item| ModsTomlDependency::deserialize(item.clone()).ok())
            .collect(),
        TomlValue::Table(table) => table.values().flat_map(deps_in).collect(),
        _ => Vec::new(),
    }
}

/// Top-level metadata declared in a Forge or `NeoForge` `mods.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ModsTomlMetadata {
    /// Loader requirement string.
    #[serde(rename = "modLoader")]
    pub mod_loader: Option<String>,
    /// Required loader version range.
    #[serde(rename = "loaderVersion")]
    pub loader_version: Option<String>,
    /// Issue tracker URL.
    #[serde(rename = "issueTrackerURL")]
    pub issue_tracker_url: Option<String>,
    /// License identifier.
    pub license: Option<String>,
    /// Mods declared by this JAR.
    #[serde(default)]
    pub mods: Vec<ModsTomlMod>,
    /// Dependencies keyed by the depending mod identifier.
    #[serde(default, deserialize_with = "lenient_deps")]
    pub dependencies: BTreeMap<String, Vec<ModsTomlDependency>>,
    /// Documentation or display URL for the mod list.
    #[serde(rename = "displayURL")]
    pub display_url: Option<String>,
    /// Archive-relative logo path.
    #[serde(rename = "logoFile")]
    pub logo_file: Option<String>,
    /// Author credits.
    pub authors: Option<String>,
    /// Additional credits text.
    pub credits: Option<String>,
    /// Whether the mod should be listed as a resource pack.
    #[serde(rename = "showAsResourcePack")]
    pub show_as_resource_pack: Option<bool>,
    /// Whether the mod is client-only.
    #[serde(rename = "clientSideOnly")]
    pub client_side_only: Option<bool>,
    /// Mixin configurations declared by the mod.
    #[serde(default)]
    pub mixins: Vec<ModsTomlMixin>,
    /// Free-form mod properties.
    #[serde(default)]
    pub modproperties: BTreeMap<String, Value>,
    /// Enum extension file.
    #[serde(rename = "enumExtensions")]
    pub enum_extensions: Option<String>,
}

/// One `[[mods]]` entry inside a `mods.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ModsTomlMod {
    /// Mod identifier.
    #[serde(rename = "modId")]
    pub mod_id: String,
    /// Mod version.
    pub version: Option<String>,
    /// Display name.
    #[serde(rename = "displayName")]
    pub display_name: Option<String>,
    /// Mod homepage or documentation URL.
    #[serde(rename = "displayURL")]
    pub display_url: Option<String>,
    /// Author names or objects.
    pub authors: Option<Value>,
    /// Short description.
    pub description: Option<String>,
    /// Archive-relative logo path.
    #[serde(rename = "logoFile")]
    pub logo_file: Option<String>,
    /// License identifier.
    pub license: Option<String>,
    /// Additional credits text.
    pub credits: Option<String>,
    /// Update manifest URL.
    #[serde(rename = "updateJSONURL")]
    pub update_jsonurl: Option<String>,
    /// Display test mode.
    #[serde(rename = "displayTest")]
    pub display_test: Option<String>,
    /// Whether the mod is client-only.
    #[serde(rename = "clientSideOnly")]
    pub client_side_only: Option<bool>,
    /// Declared side (`CLIENT`, `SERVER`, or `BOTH`).
    pub side: Option<String>,
}

/// One dependency declaration inside a `[[dependencies.<mod>]]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ModsTomlDependency {
    /// Identifier of the required mod.
    #[serde(rename = "modId")]
    pub mod_id: String,
    /// Dependency type, such as `required` or `incompatible`.
    #[serde(rename = "type")]
    pub dep_type: Option<String>,
    /// Whether the dependency is mandatory.
    pub mandatory: Option<bool>,
    /// Accepted version range.
    #[serde(rename = "versionRange")]
    pub version_range: Option<String>,
    /// Load order relative to this mod.
    pub ordering: Option<String>,
    /// Side on which the dependency applies.
    pub side: Option<String>,
}

/// A mixin configuration declared in a `mods.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ModsTomlMixin {
    /// Archive-relative path of the mixin configuration.
    pub config: String,
}

impl fmt::Display for ModsTomlMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(l) = &self.mod_loader {
            writeln!(f, "Loader:   {l}")?;
        }
        if let Some(lv) = &self.loader_version {
            writeln!(f, "LoaderV:  {lv}")?;
        }
        for mod_entry in &self.mods {
            writeln!(f, "Mod ID:   {}", mod_entry.mod_id)?;
            if let Some(n) = &mod_entry.display_name {
                writeln!(f, "Name:     {n}")?;
            }
            if let Some(d) = &mod_entry.description {
                writeln!(f, "About:    {d}")?;
            }
            if let Some(v) = &mod_entry.version {
                writeln!(f, "Version:  {v}")?;
            }
            if let Some(a) = &mod_entry.authors {
                writeln!(f, "Authors:  {a}")?;
            }
        }
        if !self.dependencies.is_empty() {
            use std::collections::{BTreeMap, HashSet};
            writeln!(f, "Dependencies:")?;
            let mut merged: BTreeMap<&str, (&str, HashSet<Option<&str>>)> = BTreeMap::new();
            for deps in self.dependencies.values() {
                for dep in deps {
                    let (vr, sides) = merged.entry(dep.mod_id.as_str()).or_insert_with(|| {
                        (dep.version_range.as_deref().unwrap_or("*"), HashSet::new())
                    });
                    sides.insert(dep.side.as_deref());
                    let new_vr = dep.version_range.as_deref().unwrap_or("*");
                    if new_vr != *vr {
                        *vr = new_vr;
                    }
                }
            }
            for (mod_id, (vr, sides)) in &merged {
                let suffix = match sides.len() {
                    1 => match sides.iter().next().and_then(|s| *s) {
                        Some("CLIENT") => " (Client)",
                        Some("SERVER") => " (Server)",
                        Some("BOTH") => " (Both)",
                        _ => "",
                    },
                    _ => "",
                };
                writeln!(f, "  - {mod_id} ({vr}){suffix}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn minimal() {
        let toml = r#"
[[mods]]
modId = "testmod"
version = "1.0.0"
"#;
        let meta = parse(toml).unwrap();
        assert_eq!(meta.mods.len(), 1);
        assert_eq!(meta.mods[0].mod_id, "testmod");
    }

    #[test]
    fn full() {
        let toml = r#"
modLoader = "javafml"
loaderVersion = "[60,)"
issueTrackerURL = "https://example.com/issues"
license = "MIT"

[[mods]]
modId = "testmod"
version = "1.0.0"
displayName = "Test Mod"
description = "A test mod"
authors = "Alice"

[[dependencies.testmod]]
modId = "minecraft"
type = "required"
versionRange = ">=1.20"
mandatory = true
"#;
        let meta = parse(toml).unwrap();
        assert_eq!(meta.mod_loader.as_deref(), Some("javafml"));
        assert_eq!(meta.loader_version.as_deref(), Some("[60,)"));
        assert_eq!(meta.license.as_deref(), Some("MIT"));
        assert_eq!(meta.mods.len(), 1);
        assert_eq!(meta.mods[0].display_name.as_deref(), Some("Test Mod"));

        let ids: Vec<&str> = meta
            .dependencies
            .values()
            .flatten()
            .map(|dep| dep.mod_id.as_str())
            .collect();
        assert_eq!(ids, ["minecraft"]);
    }

    #[test]
    fn a_dotted_dependency_key_still_yields_the_mod_and_its_deps() {
        let toml = r#"
modLoader = "javafml"
license = "GLP3"

[[mods]]
modId = "modelfix"
version = "1.21-1.10"
displayName = "Model Gap Fix"

[[dependencies.1.21-1.10]]
modId = "neoforge"
mandatory = true
versionRange = "[4,)"
side = "CLIENT"

[[dependencies.1.21-1.10]]
modId = "minecraft"
mandatory = true
versionRange = "[1.21,1.22)"
side = "CLIENT"
"#;
        let meta = parse(toml).unwrap();

        assert_eq!(meta.mods.len(), 1);
        assert_eq!(meta.mods[0].mod_id, "modelfix");
        assert_eq!(meta.mods[0].display_name.as_deref(), Some("Model Gap Fix"));

        let ids: Vec<&str> = meta
            .dependencies
            .values()
            .flatten()
            .map(|dep| dep.mod_id.as_str())
            .collect();
        assert_eq!(ids, ["neoforge", "minecraft"]);
    }

    #[test]
    fn a_quoted_dependency_key_with_a_dot_still_yields_the_deps() {
        let toml = r#"
modLoader = "javafml"
license = "LGPL-3.0-or-later"

[[mods]]
modId = "yacl"
version = "3.8.2"

[["dependencies.yacl"]]
modId = "neoforge"
mandatory = true
versionRange = "[1,)"

[["dependencies.yacl"]]
modId = "minecraft"
mandatory = true
versionRange = "[1.21,1.21.1]"
"#;
        let meta = parse(toml).unwrap();

        assert_eq!(meta.mods.len(), 1);
        assert_eq!(meta.mods[0].mod_id, "yacl");

        let ids: Vec<&str> = meta
            .dependencies
            .values()
            .flatten()
            .map(|dep| dep.mod_id.as_str())
            .collect();
        assert_eq!(ids, ["neoforge", "minecraft"]);
    }

    #[test]
    fn a_quoted_dotted_key_unrelated_to_dependencies_is_left_alone() {
        let toml = r#"
modLoader = "javafml"

[[mods]]
modId = "testmod"

[["accessTransformers"]]
file = "META-INF/accesstransformer.cfg"

[["dependencies.testmod"]]
modId = "minecraft"
"#;
        let meta = parse(toml).unwrap();

        assert_eq!(meta.dependencies.len(), 1);
        let ids: Vec<&str> = meta
            .dependencies
            .values()
            .flatten()
            .map(|dep| dep.mod_id.as_str())
            .collect();
        assert_eq!(ids, ["minecraft"]);
    }

    #[test]
    fn part_of_a_dependency_section_that_is_not_a_dependency_is_skipped() {
        let toml = r#"
[[mods]]
modId = "testmod"

[[dependencies.testmod]]
modId = "minecraft"

[[dependencies.testmod]]
mandatory = true
versionRange = "[1.21,1.22)"
"#;
        let meta = parse(toml).unwrap();
        let ids: Vec<&str> = meta
            .dependencies
            .values()
            .flatten()
            .map(|dep| dep.mod_id.as_str())
            .collect();
        assert_eq!(ids, ["minecraft"]);
    }

    #[test]
    fn display_output() {
        let toml = r#"
[[mods]]
modId = "testmod"
version = "1.0.0"
displayName = "Test Mod"
"#;
        let meta = parse(toml).unwrap();
        let out = meta.to_string();
        assert!(out.contains("Mod ID:   testmod"));
        assert!(out.contains("Name:     Test Mod"));
        assert!(out.contains("Version:  1.0.0"));
    }
}
