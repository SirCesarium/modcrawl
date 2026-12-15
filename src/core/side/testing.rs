//! Parsers shared by the unit tests of the `side` modules.

#![allow(clippy::unwrap_used)]

use crate::core::loaders::forge::metadata as forge_metadata;
use crate::core::loaders::{fabric, quilt};
use crate::core::metadata::ModMetadata;

pub(super) fn fabric(json: &str) -> ModMetadata {
    ModMetadata::Fabric(Box::new(fabric::metadata::parse(json).unwrap()))
}

pub(super) fn quilt(json: &str) -> ModMetadata {
    ModMetadata::Quilt(Box::new(quilt::metadata::parse(json).unwrap()))
}

pub(super) fn forge(toml: &str) -> ModMetadata {
    ModMetadata::Forge(Box::new(forge_metadata::parse(toml).unwrap()))
}

pub(super) fn neoforge(toml: &str) -> ModMetadata {
    ModMetadata::NeoForge(Box::new(forge_metadata::parse(toml).unwrap()))
}

pub(super) fn fabric_with_environment(environment: Option<&str>) -> ModMetadata {
    let environment =
        environment.map_or_else(String::new, |value| format!(r#","environment":"{value}""#));

    fabric(&format!(
        r#"{{"schemaVersion":1,"id":"example","version":"1.0.0"{environment}}}"#
    ))
}
