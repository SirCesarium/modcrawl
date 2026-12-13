//! Parsed metadata for every supported mod and plugin loader.

use std::fmt;
use std::io::{self, Read, Seek};
use std::panic;
use std::path::Path;
use std::result::Result as StdResult;

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::Value;
use zipcrawl::ZipManager;

use crate::core::detect_mod_type::{ForgeModFormat, ModType, PluginType};
use crate::error::{Error, Result};

use super::REGISTRY;
use super::embedded;
use super::loaders::{bukkit, bungee, fabric, forge, forge_legacy, paper, quilt, velocity};

pub use crate::core::loaders::bukkit::metadata::BukkitPluginMetadata;
pub use crate::core::loaders::bungee::metadata::BungeePluginMetadata;
pub use crate::core::loaders::fabric::metadata::{
    FabricContact, FabricJarEntry, FabricModMetadata,
};
pub use crate::core::loaders::forge::metadata::{
    ModsTomlDependency, ModsTomlMetadata, ModsTomlMixin, ModsTomlMod,
};
pub use crate::core::loaders::forge_legacy::metadata::{ForgeLegacyMetadata, ForgeLegacyModEntry};
pub use crate::core::loaders::paper::metadata::{
    PaperDependencies, PaperDependencyEntry, PaperPluginMetadata,
};
pub use crate::core::loaders::quilt::metadata::{
    QuiltContact, QuiltDep, QuiltDepEntry, QuiltLoader, QuiltMetadataInfo, QuiltMinecraft,
    QuiltModMetadata, QuiltProvides, QuiltVersionSpec, QuiltVersions, StringOrList,
};
pub use crate::core::loaders::velocity::metadata::{VelocityDependency, VelocityPluginMetadata};

/// One mod or plugin identity declared by a JAR.
///
/// Forge and legacy Forge archives can declare several entries in one file, so
/// a JAR maps to a list of these rather than to a single id.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ModEntry {
    /// Declared mod or plugin identifier.
    pub id: String,
    /// Declared version, when the loader records one.
    pub version: Option<String>,
    /// Declared display name.
    pub name: Option<String>,
    /// Declared author or contributor names.
    pub authors: Vec<String>,
    /// Additional identifiers this entry satisfies.
    ///
    /// Fabric, Quilt, Bukkit, Paper, and Velocity declare aliases. Forge and
    /// legacy Forge have no equivalent field and stay empty.
    pub provides: Vec<String>,
}

/// Parsed mod/plugin metadata from a JAR file.
///
/// Serializes as a flat JSON object with a `"type"` field carrying the loader's
/// machine id, followed by the loader-specific fields at the top level.
/// For example: `{"type": "fabric", "id": "my-mod", ...}`.
///
/// `ForgeLegacy` is an exception: its inner value is a list of mod entries, so
/// it serializes as `{"type": "forge_legacy", "mods": [...]}`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ModMetadata {
    /// Fabric mod metadata from `fabric.mod.json`.
    Fabric(Box<fabric::metadata::FabricModMetadata>),
    /// Quilt mod metadata from `quilt.mod.json`.
    Quilt(Box<quilt::metadata::QuiltModMetadata>),
    /// Legacy Forge entries from `mcmod.info`.
    ForgeLegacy(forge_legacy::metadata::ForgeLegacyMetadata),
    /// Forge metadata from `META-INF/mods.toml`.
    Forge(Box<forge::metadata::ModsTomlMetadata>),
    /// `NeoForge` metadata from `META-INF/neoforge.mods.toml`.
    NeoForge(Box<forge::metadata::ModsTomlMetadata>),
    /// Bukkit or Spigot plugin metadata from `plugin.yml`.
    Bukkit(bukkit::metadata::BukkitPluginMetadata),
    /// `BungeeCord` plugin metadata from `bungee.yml`.
    Bungee(bungee::metadata::BungeePluginMetadata),
    /// Paper plugin metadata from `paper-plugin.yml`.
    Paper(paper::metadata::PaperPluginMetadata),
    /// Velocity plugin metadata from `velocity-plugin.json`.
    Velocity(velocity::metadata::VelocityPluginMetadata),
}

impl Serialize for ModMetadata {
    fn serialize<S: Serializer>(&self, serializer: S) -> StdResult<S::Ok, S::Error> {
        /// Merge a `"type"` key with the fields of a serializable struct into a
        /// single flat map.  The inner value must serialize as a JSON object.
        fn flatten_with_type<S, T>(
            type_id: &str,
            inner: &T,
            serializer: S,
        ) -> StdResult<S::Ok, S::Error>
        where
            S: Serializer,
            T: Serialize,
        {
            use serde::ser::Error as _;
            let inner_val =
                serde_json::to_value(inner).map_err(|e| S::Error::custom(e.to_string()))?;
            let obj = inner_val
                .as_object()
                .ok_or_else(|| S::Error::custom("inner metadata did not serialize as an object"))?;
            let mut map = serializer.serialize_map(Some(obj.len() + 1))?;
            map.serialize_entry("type", type_id)?;
            for (k, v) in obj {
                map.serialize_entry(k, v)?;
            }
            map.end()
        }

        let type_id = self.mod_type().id();

        match self {
            Self::Fabric(m) => flatten_with_type(type_id, m, serializer),
            Self::Quilt(m) => flatten_with_type(type_id, m, serializer),
            Self::Forge(m) | Self::NeoForge(m) => flatten_with_type(type_id, m, serializer),
            Self::Bukkit(m) => flatten_with_type(type_id, m, serializer),
            Self::Bungee(m) => flatten_with_type(type_id, m, serializer),
            Self::Paper(m) => flatten_with_type(type_id, m, serializer),
            Self::Velocity(m) => flatten_with_type(type_id, m, serializer),
            // ForgeLegacy's inner value is a Vec, not a struct, so it cannot be
            // flattened field-by-field; wrap it under a "mods" key instead.
            Self::ForgeLegacy(entries) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", type_id)?;
                map.serialize_entry("mods", entries)?;
                map.end()
            }
        }
    }
}

impl ModMetadata {
    /// Returns the mod or plugin loader type for this metadata.
    #[must_use]
    pub fn mod_type(&self) -> ModType {
        match self {
            Self::Fabric(_) => ModType::Fabric,
            Self::Quilt(_) => ModType::Quilt,
            Self::ForgeLegacy(_) => ModType::Forge(ForgeModFormat::McmodInfo),
            Self::Forge(_) => ModType::Forge(ForgeModFormat::ModsToml),
            Self::NeoForge(_) => ModType::NeoForge,
            Self::Bukkit(_) => ModType::Plugin(PluginType::Bukkit),
            Self::Bungee(_) => ModType::Plugin(PluginType::Bungee),
            Self::Paper(_) => ModType::Plugin(PluginType::Paper),
            Self::Velocity(_) => ModType::Plugin(PluginType::Velocity),
        }
    }

    /// Returns every mod or plugin identity declared by this metadata.
    ///
    /// Most loaders declare one entry. Forge's `[[mods]]` table and legacy
    /// Forge's `mcmod.info` list can declare several, so callers that resolve
    /// dependencies must consider all of them.
    #[must_use]
    pub fn entries(&self) -> Vec<ModEntry> {
        match self {
            Self::Fabric(m) => vec![ModEntry {
                id: m.id.clone(),
                version: Some(m.version.clone()),
                name: m.name.clone(),
                authors: author_values(&m.authors),
                provides: m.provides.clone(),
            }],
            Self::Quilt(m) => vec![ModEntry {
                id: m.quilt_loader.id.clone(),
                version: m.quilt_loader.version.clone(),
                name: m.quilt_loader.metadata.name.clone(),
                authors: m
                    .quilt_loader
                    .metadata
                    .contributors
                    .keys()
                    .cloned()
                    .collect(),
                provides: m
                    .quilt_loader
                    .provides
                    .iter()
                    .map(|provided| provided.id().to_owned())
                    .collect(),
            }],
            Self::ForgeLegacy(entries) => entries
                .iter()
                .map(|m| {
                    let mut authors = m.author_list.clone();
                    for author in &m.authors {
                        push_author(&mut authors, author);
                    }

                    ModEntry {
                        id: m.modid.clone(),
                        version: m.version.clone(),
                        name: m.name.clone(),
                        authors,
                        provides: Vec::new(),
                    }
                })
                .collect(),
            Self::Forge(m) | Self::NeoForge(m) => m
                .mods
                .iter()
                .map(|entry| {
                    let mut authors = author_value(entry.authors.as_ref());
                    if authors.is_empty()
                        && let Some(root) = &m.authors
                    {
                        push_author(&mut authors, root);
                    }

                    ModEntry {
                        id: entry.mod_id.clone(),
                        version: entry.version.clone(),
                        name: entry.display_name.clone(),
                        authors,
                        provides: Vec::new(),
                    }
                })
                .collect(),
            Self::Bukkit(m) => vec![plugin_entry(
                &m.name,
                &m.version,
                &m.authors,
                m.author.as_deref(),
                &m.provides,
            )],
            Self::Bungee(m) => vec![plugin_entry(
                &m.name,
                &m.version,
                &m.authors,
                m.author.as_deref(),
                &[],
            )],
            Self::Paper(m) => vec![plugin_entry(
                &m.name,
                &m.version,
                &m.authors,
                m.author.as_deref(),
                &m.provides,
            )],
            Self::Velocity(m) => vec![ModEntry {
                id: m.id.clone(),
                version: m.version.clone(),
                name: m.name.clone(),
                authors: m.authors.clone(),
                provides: m.provides.clone(),
            }],
        }
    }
}

fn plugin_entry(
    name: &str,
    version: &str,
    authors: &[String],
    author: Option<&str>,
    provides: &[String],
) -> ModEntry {
    let mut names = authors.to_vec();
    if let Some(author) = author {
        push_author(&mut names, author);
    }

    ModEntry {
        id: name.to_owned(),
        version: Some(version.to_owned()),
        name: Some(name.to_owned()),
        authors: names,
        provides: provides.to_vec(),
    }
}

fn author_values(values: &[Value]) -> Vec<String> {
    let mut authors = Vec::new();
    for value in values {
        if let Some(name) = author_value(Some(value)).into_iter().next() {
            push_author(&mut authors, &name);
        }
    }
    authors
}

fn author_value(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(name)) => vec![name.clone()],
        Some(Value::Array(values)) => {
            let mut authors = Vec::new();
            for value in values {
                if let Some(name) = value.as_str() {
                    push_author(&mut authors, name);
                }
            }
            authors
        }
        _ => Vec::new(),
    }
}

fn push_author(authors: &mut Vec<String>, name: &str) {
    if !name.is_empty() && !authors.iter().any(|known| known.eq_ignore_ascii_case(name)) {
        authors.push(name.to_owned());
    }
}

impl fmt::Display for ModMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Type:     {}", self.mod_type().label())?;

        match self {
            Self::Fabric(m) => write!(f, "{m}"),
            Self::Quilt(m) => write!(f, "{m}"),
            Self::ForgeLegacy(entries) => {
                write!(f, "{}", forge_legacy::metadata::ForgeLegacyDisplay(entries))
            }
            Self::Forge(m) | Self::NeoForge(m) => write!(f, "{m}"),
            Self::Bukkit(m) => write!(f, "{m}"),
            Self::Bungee(m) => write!(f, "{m}"),
            Self::Paper(m) => write!(f, "{m}"),
            Self::Velocity(m) => write!(f, "{m}"),
        }
    }
}

/// Read and parse metadata from a JAR file on disk.
///
/// # Errors
///
/// Returns an error if the file cannot be read, is not a valid ZIP archive,
/// the metadata file is missing, or the metadata cannot be parsed.
pub fn read_metadata(path: &Path) -> Result<ModMetadata> {
    let mut mng = ZipManager::new(path)?;
    read_metadata_impl(&mut mng)
}

/// Read and parse metadata from a ZIP archive read via a `Read` impl.
///
/// # Errors
///
/// Returns an error if the data cannot be read, is not a valid ZIP archive,
/// the metadata file is missing, or the metadata cannot be parsed.
pub fn read_metadata_reader<R: Read>(reader: &mut R) -> Result<ModMetadata> {
    let mut mng = ZipManager::from_reader(reader)?;
    read_metadata_impl(&mut mng)
}

const MAX_METADATA_SIZE: usize = 10 * 1024 * 1024;

pub(crate) fn read_metadata_string<R: Read + Seek>(
    mng: &mut ZipManager<R>,
    name: &str,
) -> Result<String> {
    let file = mng.open_file(name)?;
    let mut buffer = Vec::new();
    let read = file
        .take((MAX_METADATA_SIZE as u64) + 1)
        .read_to_end(&mut buffer)
        .map_err(Error::Io)?;
    if read > MAX_METADATA_SIZE {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("metadata file \"{name}\" exceeds maximum size limit of 10 MB"),
        )));
    }
    String::from_utf8(buffer).map_err(|e| Error::Io(io::Error::new(io::ErrorKind::InvalidData, e)))
}

pub(crate) fn read_metadata_impl<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<ModMetadata> {
    let entries = mng.entries()?;
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let mod_type = REGISTRY.detect_archive(mng)?;

    let Some(file) = REGISTRY.find_metadata_file(&mod_type, &names) else {
        return read_embedded(mng);
    };

    let raw = read_metadata_string(mng, file)?;
    let parsed = panic::catch_unwind(|| REGISTRY.read_metadata(&mod_type, &raw));
    match parsed {
        Ok(res) => res,
        Err(_) => Err(Error::UnsupportedMetadata(String::from(
            "malformed metadata caused parser panic",
        ))),
    }
}

/// Metadata of a shell jar, whose real mod sits inside an embedded one.
fn read_embedded<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<ModMetadata> {
    let Some((mod_type, raw)) = embedded::read_raw(mng)? else {
        return Err(Error::UnsupportedMetadata(mng.path_name().to_owned()));
    };

    let parsed = panic::catch_unwind(|| REGISTRY.read_metadata(&mod_type, &raw));
    match parsed {
        Ok(res) => res,
        Err(_) => Err(Error::UnsupportedMetadata(String::from(
            "malformed metadata caused parser panic",
        ))),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const PLUGIN: &str = "name: Test\nversion: '1.0'\nmain: com.example.Main\nprovides: [Alias]\n";

    #[test]
    fn plugin_provides_reach_entries() {
        let bukkit = ModMetadata::Bukkit(bukkit::metadata::parse(PLUGIN).unwrap());
        let paper = ModMetadata::Paper(paper::metadata::parse(PLUGIN).unwrap());
        let velocity = ModMetadata::Velocity(
            velocity::metadata::parse(r#"{"id":"test","provides":["Alias"]}"#).unwrap(),
        );

        for metadata in [bukkit, paper, velocity] {
            assert_eq!(metadata.entries()[0].provides, ["Alias"]);
        }
    }

    #[test]
    fn quilt_provides_reach_entries() {
        let metadata = ModMetadata::Quilt(Box::new(
            quilt::metadata::parse(
                r#"{
                    "schema_version": 1,
                    "quilt_loader": {
                        "id": "test",
                        "version": "1.0.0",
                        "provides": ["Alias", {"id": "VersionedAlias", "version": "2.0.0"}]
                    }
                }"#,
            )
            .unwrap(),
        ));

        assert_eq!(metadata.entries()[0].provides, ["Alias", "VersionedAlias"]);
    }
}
