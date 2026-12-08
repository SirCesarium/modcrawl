//! Exercises the documented extension point: an external crate implements
//! `ModHandler`, registers it on its own `Registry`, and reads metadata.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use modcrawl::core::metadata::VelocityPluginMetadata;
use modcrawl::{ModHandler, ModMetadata, ModType, PluginType, Registry};

struct CustomHandler;

impl ModHandler for CustomHandler {
    fn mod_type(&self) -> ModType {
        ModType::Plugin(PluginType::Velocity)
    }

    fn detection_files(&self) -> &'static [&'static str] {
        &["custom.json"]
    }

    fn read_metadata(&self, _raw: &str) -> modcrawl::Result<ModMetadata> {
        Ok(ModMetadata::Velocity(VelocityPluginMetadata {
            id: String::from("custom"),
            name: None,
            version: None,
            main: None,
            authors: Vec::new(),
            description: None,
            dependencies: Vec::new(),
        }))
    }
}

#[test]
fn external_handler_can_register_and_read_metadata() {
    let mut registry = Registry::new();
    registry.register(Box::new(CustomHandler));

    assert_eq!(
        registry.detect(&["custom.json"]),
        ModType::Plugin(PluginType::Velocity)
    );
    assert_eq!(
        registry.find_metadata_file(&ModType::Plugin(PluginType::Velocity), &["custom.json"]),
        Some("custom.json")
    );

    let metadata = registry
        .read_metadata(&ModType::Plugin(PluginType::Velocity), "{}")
        .expect("custom handler must return metadata");

    assert_eq!(metadata.mod_type(), ModType::Plugin(PluginType::Velocity));
}
