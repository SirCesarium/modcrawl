//! Exercises the documented extension point: an external crate implements
//! `ModHandler`, registers it on its own `Registry`, and reads metadata.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::any::type_name;

use modcrawl::core::metadata::VelocityPluginMetadata;
use modcrawl::{ModHandler, ModMetadata, ModType, PluginType, Registry};
use serde_json::from_str;

struct CustomHandler;

impl ModHandler for CustomHandler {
    fn mod_type(&self) -> ModType {
        ModType::Plugin(PluginType::Velocity)
    }

    fn detection_files(&self) -> &'static [&'static str] {
        &["custom.json"]
    }

    fn read_metadata(&self, raw: &str) -> modcrawl::Result<ModMetadata> {
        let metadata: VelocityPluginMetadata = from_str(raw)?;

        Ok(ModMetadata::Velocity(metadata))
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
        .read_metadata(&ModType::Plugin(PluginType::Velocity), r#"{"id":"custom"}"#)
        .expect("custom handler must return metadata");

    assert_eq!(metadata.mod_type(), ModType::Plugin(PluginType::Velocity));
}

/// The documented `modcrawl::core` paths must keep compiling, and
/// `DepKind::is_positive` is part of the public predicate set.
#[test]
fn core_paths_and_dep_predicates_are_public() {
    use modcrawl::core::dep::types::{DepKind, VersionRange};
    use modcrawl::core::loaders::register_all;
    use modcrawl::core::metadata::FabricModMetadata;

    assert!(DepKind::Required.is_positive());
    assert!(DepKind::Optional.is_positive());
    assert!(DepKind::Recommended.is_positive());
    assert!(DepKind::Suggested.is_positive());
    assert!(!DepKind::Incompatible.is_positive());
    assert!(!DepKind::Discouraged.is_positive());
    assert!(!DepKind::LoadOrder.is_positive());

    let range = VersionRange::parse(Some(String::from(">=1.0.0")));
    assert_eq!(range.min.as_deref(), Some("1.0.0"));

    // Referencing the payload is enough to prove the path is public; the
    // struct is `#[non_exhaustive]` and cannot be built outside the crate.
    let _ = type_name::<FabricModMetadata>();

    let mut registry = Registry::new();
    register_all(&mut registry);

    assert_eq!(registry.detect(&["fabric.mod.json"]), ModType::Fabric);
}
