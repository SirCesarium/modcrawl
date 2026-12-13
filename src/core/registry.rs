//! Registry of mod and plugin handlers used for detection and parsing.

use std::io::{Read, Seek};

use zipcrawl::ZipManager;

use crate::core::dep::types::DepEntry;
use crate::core::detect_mod_type::{ForgeModFormat, ModType};
use crate::core::loaders::neoforge;
use crate::core::metadata::{ModMetadata, read_metadata_string};
use crate::error::Error;
use crate::error::Result;

/// Handler for a specific mod/plugin type.
///
/// A handler recognizes one metadata file and parses it into a
/// [`ModMetadata`] value. Register handlers on a [`Registry`]; detection and
/// metadata lookup consult them in registration order, so the first registered
/// handler that matches wins.
///
/// # Implementing outside this crate
///
/// [`ModHandler::read_metadata`] must return one of the built-in
/// [`ModMetadata`] variants. The payload structs derive `Deserialize`, so a
/// handler can parse the file it detects into the matching payload, such as
/// [`crate::core::metadata::VelocityPluginMetadata`]. A loader with a different
/// payload needs a new [`ModType`] and [`ModMetadata`] variant in this crate;
/// both enums are `#[non_exhaustive]`, so those additions are not breaking.
///
/// # Stability
///
/// New trait methods ship with a default implementation, so external
/// implementations keep compiling. Existing method signatures only change in a
/// major release.
pub trait ModHandler: Send + Sync {
    /// Returns the mod or plugin type handled by this implementation.
    fn mod_type(&self) -> ModType;

    /// Returns the metadata files that identify this mod type.
    fn detection_files(&self) -> &'static [&'static str];

    /// Returns the metadata files this handler reads.
    ///
    /// Defaults to the detection files.
    fn metadata_files(&self) -> &'static [&'static str] {
        self.detection_files()
    }

    /// Extract dependencies from the raw content of the metadata file.
    ///
    /// # Errors
    ///
    /// Returns an error if the metadata cannot be parsed.
    fn extract_deps(&self, _raw: &str) -> Result<Vec<DepEntry>> {
        Ok(Vec::new())
    }

    /// Read metadata from raw file contents.
    ///
    /// The result must be one of the built-in [`ModMetadata`] variants; custom
    /// payload types are not part of the extension point.
    ///
    /// # Errors
    ///
    /// Returns an error if the metadata cannot be parsed or does not map to a
    /// built-in payload.
    fn read_metadata(&self, raw: &str) -> Result<ModMetadata>;

    /// Returns the metadata file used to read this mod type.
    ///
    /// Defaults to the first detection file.
    fn metadata_file_path(&self) -> Option<&'static str> {
        self.detection_files().first().copied()
    }
}

/// Central registry of all known mod/plugin type handlers.
pub struct Registry {
    pub(crate) handlers: Vec<Box<dyn ModHandler>>,
}

impl Registry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            handlers: Vec::new(),
        }
    }

    /// Adds a handler to the registry.
    ///
    /// Handlers are checked in registration order by [`Registry::detect`].
    pub fn register(&mut self, handler: Box<dyn ModHandler>) {
        self.handlers.push(handler);
    }

    /// Detects the mod type from a JAR's entry names.
    ///
    /// The first registered handler whose detection file is present wins.
    /// Returns [`ModType::Unknown`] when nothing matches.
    #[must_use]
    pub fn detect(&self, entries: &[&str]) -> ModType {
        for handler in &self.handlers {
            for file in handler.detection_files() {
                if entries.contains(file) {
                    return handler.mod_type();
                }
            }
        }
        ModType::Unknown
    }

    pub(crate) fn detect_archive<R: Read + Seek>(
        &self,
        mng: &mut ZipManager<R>,
    ) -> Result<ModType> {
        let entries = mng.entries()?;
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        let mut mod_type = self.detect(&names);

        if mod_type == ModType::Forge(ForgeModFormat::ModsToml)
            && let Ok(raw) = read_metadata_string(mng, "META-INF/mods.toml")
            && neoforge::is_neoforge_mods_toml(&raw)
        {
            mod_type = ModType::NeoForge;
        }

        Ok(mod_type)
    }

    /// Returns the metadata file this handler reads for `mod_type`.
    ///
    /// The first file in [`ModHandler::metadata_files`] that is present in
    /// `entries` wins.
    #[must_use]
    pub fn find_metadata_file(&self, mod_type: &ModType, entries: &[&str]) -> Option<&'static str> {
        let handler = self.handler(mod_type)?;
        for file in handler.metadata_files() {
            if entries.contains(file) {
                return Some(*file);
            }
        }
        handler.metadata_file_path()
    }

    /// Find a handler by detection file path.
    ///
    /// Only used by tests to keep the registration order honest.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn handler_by_file(&self, file: &str) -> Option<&dyn ModHandler> {
        self.handlers
            .iter()
            .find(|h| h.detection_files().contains(&file))
            .map(Box::as_ref)
    }

    /// Returns the handler registered for `mod_type`, if any.
    #[must_use]
    pub fn handler(&self, mod_type: &ModType) -> Option<&dyn ModHandler> {
        self.handlers
            .iter()
            .find(|h| h.mod_type() == *mod_type)
            .map(Box::as_ref)
    }

    /// Returns the metadata file path for `mod_type`, if it has a handler.
    #[must_use]
    pub fn metadata_file_path(&self, mod_type: &ModType) -> Option<&'static str> {
        self.handler(mod_type)
            .and_then(ModHandler::metadata_file_path)
    }

    /// Extract dependencies for a given mod type from raw metadata content.
    ///
    /// # Errors
    ///
    /// Returns an error if the metadata cannot be parsed.
    pub fn extract_deps(&self, mod_type: &ModType, raw: &str) -> Result<Vec<DepEntry>> {
        match self.handler(mod_type) {
            Some(h) => h.extract_deps(raw),
            None => Ok(Vec::new()),
        }
    }

    /// Read metadata for a given mod type.
    ///
    /// # Errors
    ///
    /// Returns an error if the metadata format is unsupported or cannot be parsed.
    pub fn read_metadata(&self, mod_type: &ModType, raw: &str) -> Result<ModMetadata> {
        match self.handler(mod_type) {
            Some(h) => h.read_metadata(raw),
            None => Err(Error::UnsupportedMetadata(mod_type.to_string())),
        }
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::core::dep::types::{DepEntry, DepKind, VersionRange};
    use crate::core::detect_mod_type::{ForgeModFormat, PluginType};

    struct MockFabricHandler;
    impl ModHandler for MockFabricHandler {
        fn mod_type(&self) -> ModType {
            ModType::Fabric
        }
        fn detection_files(&self) -> &'static [&'static str] {
            &["fabric.mod.json"]
        }
        fn read_metadata(&self, _raw: &str) -> Result<ModMetadata> {
            Err(Error::UnsupportedMetadata("mock".to_owned()))
        }
        fn extract_deps(&self, _raw: &str) -> Result<Vec<DepEntry>> {
            Ok(vec![DepEntry::new(
                "mock-dep",
                DepKind::Required,
                VersionRange::parse(None),
            )])
        }
    }

    struct MockForgeHandler;
    impl ModHandler for MockForgeHandler {
        fn mod_type(&self) -> ModType {
            ModType::Forge(ForgeModFormat::ModsToml)
        }
        fn detection_files(&self) -> &'static [&'static str] {
            &["META-INF/mods.toml"]
        }
        fn read_metadata(&self, _raw: &str) -> Result<ModMetadata> {
            Err(Error::UnsupportedMetadata("mock".to_owned()))
        }
    }

    struct MockPaperHandler;
    impl ModHandler for MockPaperHandler {
        fn mod_type(&self) -> ModType {
            ModType::Plugin(PluginType::Paper)
        }
        fn detection_files(&self) -> &'static [&'static str] {
            &["paper-plugin.yml"]
        }
        fn read_metadata(&self, _raw: &str) -> Result<ModMetadata> {
            Err(Error::UnsupportedMetadata("mock".to_owned()))
        }
    }

    #[test]
    fn registry_detect_empty() {
        let r = Registry::new();
        assert_eq!(r.detect(&["fabric.mod.json"]), ModType::Unknown);
    }

    #[test]
    fn registry_detect_single_match() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        assert_eq!(r.detect(&["fabric.mod.json"]), ModType::Fabric);
    }

    #[test]
    fn registry_detect_first_wins() {
        let mut r = Registry::new();
        r.register(Box::new(MockPaperHandler));
        r.register(Box::new(MockForgeHandler));
        assert_eq!(
            r.detect(&["paper-plugin.yml", "META-INF/mods.toml"]),
            ModType::Plugin(PluginType::Paper)
        );
    }

    #[test]
    fn registry_detect_no_match() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        assert_eq!(r.detect(&["some-random-file.txt"]), ModType::Unknown);
    }

    #[test]
    fn registry_handler_found() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        assert!(r.handler(&ModType::Fabric).is_some());
    }

    #[test]
    fn registry_handler_not_found() {
        let r = Registry::new();
        assert!(r.handler(&ModType::Fabric).is_none());
    }

    #[test]
    fn registry_handler_by_file_found() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        assert!(r.handler_by_file("fabric.mod.json").is_some());
    }

    #[test]
    fn registry_handler_by_file_not_found() {
        let r = Registry::new();
        assert!(r.handler_by_file("fabric.mod.json").is_none());
    }

    #[test]
    fn registry_metadata_file_path_found() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        assert_eq!(
            r.metadata_file_path(&ModType::Fabric),
            Some("fabric.mod.json")
        );
    }

    #[test]
    fn registry_metadata_file_path_not_found() {
        let r = Registry::new();
        assert_eq!(r.metadata_file_path(&ModType::Fabric), None);
    }

    #[test]
    fn registry_extract_deps_found() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        let deps = r.extract_deps(&ModType::Fabric, "").unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].name, "mock-dep");
    }

    #[test]
    fn registry_extract_deps_not_found() {
        let r = Registry::new();
        let deps = r.extract_deps(&ModType::Fabric, "").unwrap();
        assert_eq!(deps, []);
    }

    #[test]
    fn registry_read_metadata_found() {
        let mut r = Registry::new();
        r.register(Box::new(MockFabricHandler));
        let result = r.read_metadata(&ModType::Fabric, "{}");
        assert!(result.is_err());
    }

    #[test]
    fn registry_read_metadata_not_found() {
        let r = Registry::new();
        let result = r.read_metadata(&ModType::Fabric, "{}");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Unsupported"));
    }
}
