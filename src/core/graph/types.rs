//! Values produced by the dependency graph.

use std::path::Path;

use serde::Serialize;

use crate::core::dep::types::{DepEntry, VersionRange};
use crate::core::detect_mod_type::ModType;
use crate::core::metadata::{ModEntry, ModMetadata};
use crate::core::side::Side;

/// Archive-level features that do not require parsing class files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[allow(clippy::struct_excessive_bools)]
#[non_exhaustive]
pub struct JarFeatures {
    /// The archive ships a `*.mixins.json` configuration.
    pub mixins: bool,
    /// The archive contains another `.jar` entry.
    pub jar_in_jar: bool,
    /// The archive contains a `data/` payload.
    pub datapack: bool,
    /// The archive contains an `assets/` payload.
    pub resourcepack: bool,
    /// The archive ships or declares an access widener.
    pub access_widener: bool,
    /// The archive declares `META-INF/services` providers.
    pub services: bool,
    /// The archive ships a native library (`.so`, `.dll`, or `.dylib`).
    pub native: bool,
}

impl JarFeatures {
    /// Derive the archive-level features from its file entries.
    pub(crate) fn from_entries<'a>(
        names: impl IntoIterator<Item = &'a str>,
        metadata: Option<&ModMetadata>,
    ) -> Self {
        let mut features = Self::default();

        for name in names {
            let lower = name.to_ascii_lowercase();

            features.mixins |= lower.ends_with(".mixins.json");
            features.jar_in_jar |= has_extension(&lower, "jar");
            features.datapack |= name.starts_with("data/");
            features.resourcepack |= name.starts_with("assets/");
            features.access_widener |= has_extension(&lower, "accesswidener");
            features.services |= name.starts_with("META-INF/services/");
            features.native |= has_extension(&lower, "so")
                || has_extension(&lower, "dll")
                || has_extension(&lower, "dylib");
        }

        if let Some(ModMetadata::Fabric(fabric)) = metadata {
            features.access_widener |= fabric.access_widener.is_some();
        }

        features
    }
}

fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
}

/// One JAR and every mod or plugin identity it declares.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ModNode {
    /// Path or label that identifies the JAR.
    pub file: String,
    /// Detected loader or plugin platform.
    pub loader: ModType,
    /// Classified side.
    pub side: Side,
    /// Every mod or plugin declared by the JAR.
    pub mods: Vec<ModEntry>,
    /// Dependencies declared by the JAR, after deduplication.
    pub dependencies: Vec<DepEntry>,
    /// Archive features detected without reading class files.
    pub features: JarFeatures,
    /// Outer archive entries, present only when the builder was asked for them.
    pub entries: Vec<String>,
}

/// A required dependency that no node in the graph provides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct MissingDep {
    /// JAR that declares the dependency.
    pub file: String,
    /// Dependency identifier that is absent.
    pub id: String,
    /// Version constraint declared by the dependent, if any.
    pub version_range: VersionRange,
}

/// A mod id declared by more than one JAR of the same loader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct DuplicateId {
    /// Identifier declared more than once.
    pub id: String,
    /// Loader machine id shared by the declaring JARs.
    pub loader: String,
    /// JARs that declare the identifier.
    pub files: Vec<String>,
}

/// A declared incompatibility whose target is present in the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct IncompatiblePair {
    /// JAR that declares the incompatibility.
    pub file: String,
    /// JAR that provides the incompatible id.
    pub target: String,
    /// Identifier that must not be present.
    pub id: String,
}

/// Serializable snapshot of a dependency graph and its findings.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct GraphReport {
    /// Every analyzed JAR.
    pub nodes: Vec<ModNode>,
    /// Required dependencies absent from the graph.
    pub missing_dependencies: Vec<MissingDep>,
    /// Identifiers declared by more than one JAR of the same loader.
    pub duplicate_ids: Vec<DuplicateId>,
    /// Declared incompatibilities whose target is present.
    pub incompatibilities: Vec<IncompatiblePair>,
}
