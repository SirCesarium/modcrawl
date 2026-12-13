//! Metadata types for `quilt.mod.json`.

use std::collections::BTreeMap;
use std::fmt;
use std::slice::from_ref;

use serde::{Deserialize, Serialize};
use serde_json::{Value, from_str};

use crate::error::Result;

/// Parses a `quilt.mod.json` document.
///
/// # Errors
///
/// Returns an error when the JSON is malformed or does not match the schema.
pub fn parse(input: &str) -> Result<QuiltModMetadata> {
    Ok(from_str(input)?)
}

/// Metadata declared by a Quilt mod in `quilt.mod.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QuiltModMetadata {
    /// Quilt metadata schema version.
    #[serde(rename = "schema_version")]
    pub schema_version: Option<i64>,
    /// The `quilt_loader` block.
    pub quilt_loader: QuiltLoader,
    /// The `minecraft` block.
    #[serde(default)]
    pub minecraft: Option<QuiltMinecraft>,
    /// Declared environment (`*`, `client`, or `server`).
    #[serde(default)]
    pub environment: Option<String>,
    /// Entrypoint declarations.
    #[serde(default)]
    pub entrypoints: Option<Value>,
}

/// The `minecraft` block of a Quilt mod's metadata.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QuiltMinecraft {
    /// Where the mod runs: `client`, `server`, or `*`.
    pub environment: Option<String>,
}

/// The `quilt_loader` block of a Quilt mod's metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QuiltLoader {
    /// Mod identifier.
    pub id: String,
    /// Mod version.
    pub version: Option<String>,
    /// Maven-style group.
    pub group: Option<String>,
    /// Human-readable metadata.
    #[serde(default)]
    pub metadata: QuiltMetadataInfo,
    /// Alternative identifiers this mod provides.
    #[serde(default)]
    pub provides: Vec<QuiltProvides>,
    /// Declared dependencies.
    #[serde(default)]
    pub depends: Vec<QuiltDepEntry>,
    /// Declared incompatibilities.
    #[serde(default)]
    pub breaks: Vec<QuiltDepEntry>,
    /// Declared environment (`*`, `client`, or `server`).
    #[serde(default)]
    pub environment: Option<String>,
    /// Entrypoint declarations.
    #[serde(default)]
    pub entrypoints: Option<Value>,
}

/// An identifier a Quilt mod provides, either bare or with a version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum QuiltProvides {
    /// A bare identifier.
    Bare(String),
    /// An identifier with an optional provided version.
    Detailed {
        /// Provided identifier.
        id: String,
        /// Version the mod provides, when it differs from its own.
        version: Option<String>,
    },
}

impl QuiltProvides {
    /// Returns the provided identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Bare(id) | Self::Detailed { id, .. } => id,
        }
    }
}

/// One entry of a Quilt dependency list.
///
/// The specification allows a single dependency object or an array of them.
/// Arrays mean "any of" for `depends` and `unless`, and "all of" for `breaks`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum QuiltDepEntry {
    /// A single dependency.
    One(QuiltDep),
    /// Several dependency objects forming a group.
    Many(Vec<QuiltDep>),
}

impl QuiltDepEntry {
    /// Returns every dependency object in this entry.
    #[must_use]
    pub fn dependencies(&self) -> &[QuiltDep] {
        match self {
            Self::One(dep) => from_ref(dep),
            Self::Many(deps) => deps,
        }
    }

    /// Whether this entry groups several alternatives.
    #[must_use]
    pub fn is_group(&self) -> bool {
        matches!(self, Self::Many(_))
    }
}

/// Human-readable metadata nested under `quilt_loader.metadata`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QuiltMetadataInfo {
    /// Display name.
    pub name: Option<String>,
    /// Short description.
    pub description: Option<String>,
    /// Contributor name mapped to their role. A `BTreeMap` keeps rendered and
    /// serialized output deterministic.
    #[serde(default)]
    pub contributors: BTreeMap<String, String>,
    /// Contact links.
    pub contact: Option<QuiltContact>,
    /// License identifier or list.
    pub license: Option<StringOrList>,
    /// Archive-relative path of the mod icon.
    pub icon: Option<String>,
}

/// Contact links declared by a Quilt mod.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QuiltContact {
    /// Project homepage URL.
    pub homepage: Option<String>,
    /// Issue tracker URL.
    pub issues: Option<String>,
    /// Source repository URL.
    pub sources: Option<String>,
}

/// A `quilt.mod.json` dependency: either a bare mod id or an object with an
/// id and optional version constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum QuiltDep {
    /// A bare mod identifier with no constraints.
    Bare(String),
    /// A dependency object with an identifier and optional constraints.
    Detailed {
        /// Mod identifier.
        id: String,
        /// Accepted version constraints.
        #[serde(default, alias = "version")]
        versions: Option<QuiltVersions>,
        /// Whether the dependency is optional.
        #[serde(default)]
        optional: bool,
        /// A dependency whose presence makes this one unnecessary.
        #[serde(default)]
        unless: Option<Box<QuiltDepEntry>>,
    },
}

impl QuiltDep {
    /// Returns the dependency's mod ID.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Bare(id) | Self::Detailed { id, .. } => id,
        }
    }

    /// Returns the dependency's version constraints, if any.
    #[must_use]
    pub fn versions(&self) -> Option<&QuiltVersions> {
        match self {
            Self::Bare(_) => None,
            Self::Detailed { versions, .. } => versions.as_ref(),
        }
    }

    /// Returns whether the dependency is optional.
    #[must_use]
    pub fn optional(&self) -> bool {
        match self {
            Self::Bare(_) => false,
            Self::Detailed { optional, .. } => *optional,
        }
    }

    /// Returns the condition that makes this dependency unnecessary.
    #[must_use]
    pub fn unless(&self) -> Option<&QuiltDepEntry> {
        match self {
            Self::Bare(_) => None,
            Self::Detailed { unless, .. } => unless.as_deref(),
        }
    }
}

/// Version constraints for a Quilt dependency: a single string, a list, or the
/// object form with `any` or `all`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum QuiltVersions {
    /// A single version constraint.
    One(String),
    /// A list of acceptable version constraints. Deprecated in the Quilt
    /// specification and equivalent to `any`.
    Many(Vec<QuiltVersionSpec>),
    /// The object form where any listed constraint is acceptable.
    Any {
        /// Alternative constraints, at least one of which must hold.
        any: Vec<QuiltVersionSpec>,
    },
    /// The object form with an `all` list of constraints.
    All {
        /// Every constraint that must hold.
        all: Vec<QuiltVersionSpec>,
    },
}

/// One element of a Quilt version constraint list.
///
/// The specification allows a constraint string or a nested `any`/`all`
/// object at every level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum QuiltVersionSpec {
    /// A single version constraint string.
    Constraint(String),
    /// Another `any` group.
    Any {
        /// Alternative constraints, at least one of which must hold.
        any: Vec<QuiltVersionSpec>,
    },
    /// Another `all` group.
    All {
        /// Every constraint that must hold.
        all: Vec<QuiltVersionSpec>,
    },
}

impl QuiltVersions {
    /// Joins every version constraint into a display string.
    ///
    /// Alternatives use ` | ` so [`VersionRange`](crate::VersionRange) keeps
    /// them raw. `all` constraints use a space, forming a conjunction that the
    /// parser can turn into bounds.
    #[must_use]
    pub fn join(&self) -> String {
        match self {
            Self::One(s) => s.clone(),
            Self::Many(v) | Self::Any { any: v } => join_specs(v, " | "),
            Self::All { all } => join_specs(all, " "),
        }
    }
}

fn join_specs(specs: &[QuiltVersionSpec], separator: &str) -> String {
    specs
        .iter()
        .map(QuiltVersionSpec::join)
        .collect::<Vec<_>>()
        .join(separator)
}

impl QuiltVersionSpec {
    fn join(&self) -> String {
        match self {
            Self::Constraint(s) => s.clone(),
            Self::Any { any } => join_specs(any, " | "),
            Self::All { all } => join_specs(all, " "),
        }
    }
}

/// A plain string or a list of strings; `quilt.mod.json` accepts either for
/// `license` and dependency `versions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum StringOrList {
    /// A single string.
    One(String),
    /// A list of strings.
    Many(Vec<String>),
}

impl StringOrList {
    /// Joins every value into one display string.
    #[must_use]
    pub fn join(&self) -> String {
        match self {
            Self::One(s) => s.clone(),
            Self::Many(v) => v.join(" | "),
        }
    }
}

fn quilt_dep_string(dep: &QuiltDep) -> String {
    match dep.versions() {
        Some(versions) => format!("{} ({})", dep.id(), versions.join()),
        None => dep.id().to_owned(),
    }
}

impl fmt::Display for QuiltModMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loader = &self.quilt_loader;
        let meta = &loader.metadata;

        writeln!(f, "ID:       {}", loader.id)?;
        if let Some(n) = &meta.name {
            writeln!(f, "Name:     {n}")?;
        }
        if let Some(v) = &loader.version {
            writeln!(f, "Version:  {v}")?;
        }
        if let Some(d) = &meta.description {
            writeln!(f, "About:    {d}")?;
        }
        if let Some(l) = &meta.license {
            writeln!(f, "License:  {}", l.join())?;
        }
        if !meta.contributors.is_empty() {
            let contributors: Vec<String> = meta
                .contributors
                .iter()
                .map(|(name, role)| {
                    if role.is_empty() {
                        name.clone()
                    } else {
                        format!("{name} ({role})")
                    }
                })
                .collect();
            writeln!(f, "Contributors: {}", contributors.join(", "))?;
        }
        if let Some(c) = &meta.contact {
            if let Some(s) = &c.sources {
                writeln!(f, "Sources:  {s}")?;
            }
            if let Some(h) = &c.homepage {
                writeln!(f, "Homepage: {h}")?;
            }
        }
        if !loader.provides.is_empty() {
            let provides: Vec<&str> = loader.provides.iter().map(QuiltProvides::id).collect();
            writeln!(f, "Provides: {}", provides.join(", "))?;
        }
        if !loader.depends.is_empty() {
            let deps: Vec<String> = loader
                .depends
                .iter()
                .flat_map(QuiltDepEntry::dependencies)
                .map(quilt_dep_string)
                .collect();
            writeln!(f, "Depends:  {}", deps.join(", "))?;
        }
        if !loader.breaks.is_empty() {
            let breaks: Vec<String> = loader
                .breaks
                .iter()
                .flat_map(QuiltDepEntry::dependencies)
                .map(quilt_dep_string)
                .collect();
            writeln!(f, "Breaks:   {}", breaks.join(", "))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn dep(entry: &QuiltDepEntry) -> &QuiltDep {
        &entry.dependencies()[0]
    }

    #[test]
    fn minimal() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {"id": "example_mod", "version": "1.0.0"}
        }"#;
        let meta = parse(json).unwrap();
        assert_eq!(meta.schema_version, Some(1));
        assert_eq!(meta.quilt_loader.id, "example_mod");
        assert_eq!(meta.quilt_loader.version.as_deref(), Some("1.0.0"));
        assert_eq!(meta.quilt_loader.depends, []);
    }

    #[test]
    fn full() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "group": "com.example",
                "id": "example_mod",
                "version": "1.0.0",
                "metadata": {
                    "name": "Mod Name",
                    "description": "A short description",
                    "contributors": {"Alice": "Owner", "Bob": "Contributor"},
                    "contact": {
                        "homepage": "https://example.com/",
                        "sources": "https://github.com/example/mod"
                    },
                    "license": ["MIT", "Apache-2.0"]
                },
                "depends": [
                    {"id": "quilt_loader", "versions": ">=0.19.1"},
                    {"id": "minecraft", "versions": [">=1.20", "<1.21"]},
                    {"id": "java", "versions": {"all": [">=17"]}},
                    "bare_dep"
                ]
            }
        }"#;
        let meta = parse(json).unwrap();
        let loader = &meta.quilt_loader;
        assert_eq!(loader.group.as_deref(), Some("com.example"));
        assert_eq!(loader.metadata.name.as_deref(), Some("Mod Name"));
        assert_eq!(loader.metadata.contributors["Alice"], "Owner");
        let license = loader.metadata.license.as_ref().unwrap();
        assert_eq!(license.join(), "MIT | Apache-2.0");
        assert_eq!(loader.depends.len(), 4);
        assert_eq!(
            dep(&loader.depends[1]).versions().unwrap().join(),
            ">=1.20 | <1.21"
        );
        assert_eq!(dep(&loader.depends[2]).versions().unwrap().join(), ">=17");
        assert_eq!(dep(&loader.depends[3]).id(), "bare_dep");
        assert!(dep(&loader.depends[3]).versions().is_none());
    }

    #[test]
    fn optional_dependency() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "example_mod",
                "version": "1.0.0",
                "depends": [
                    {"id": "opt_mod", "optional": true},
                    {"id": "req_mod", "optional": false}
                ]
            }
        }"#;
        let meta = parse(json).unwrap();
        assert!(dep(&meta.quilt_loader.depends[0]).optional());
        assert!(!dep(&meta.quilt_loader.depends[1]).optional());
    }

    #[test]
    fn provides_accepts_bare_and_object_forms() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "example_mod",
                "version": "1.0.0",
                "provides": [
                    "bare_alias",
                    {"id": "versioned_alias", "version": "2.0.0"}
                ]
            }
        }"#;
        let meta = parse(json).unwrap();
        let provides = &meta.quilt_loader.provides;
        assert_eq!(provides[0].id(), "bare_alias");
        assert_eq!(provides[1].id(), "versioned_alias");
    }

    #[test]
    fn dependency_arrays_and_unless_parse() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "example_mod",
                "version": "1.0.0",
                "depends": [
                    ["first_alias", "second_alias"],
                    {"id": "conditional", "unless": "other_mod"}
                ]
            }
        }"#;
        let meta = parse(json).unwrap();
        let depends = &meta.quilt_loader.depends;
        assert_eq!(depends[0].dependencies().len(), 2);
        assert!(depends[0].is_group());
        assert_eq!(dep(&depends[1]).unless().unwrap().dependencies().len(), 1);
    }

    #[test]
    fn display_output() {
        let json = r#"{
            "schema_version": 1,
            "quilt_loader": {
                "id": "example_mod",
                "version": "1.0.0",
                "metadata": {
                    "name": "Mod Name",
                    "contributors": {"Alice": "Owner"},
                    "license": "MIT"
                },
                "depends": [{"id": "quilt_loader", "versions": ">=0.19.1"}]
            }
        }"#;
        let out = parse(json).unwrap().to_string();
        assert!(out.contains("ID:       example_mod"));
        assert!(out.contains("Name:     Mod Name"));
        assert!(out.contains("License:  MIT"));
        assert!(out.contains("Contributors: Alice (Owner)"));
        assert!(out.contains("Depends:  quilt_loader (>=0.19.1)"));
    }
}
