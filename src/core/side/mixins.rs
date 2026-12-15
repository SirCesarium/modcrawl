//! Mixin configs shipped in an archive.

use std::collections::BTreeSet;
use std::io::{Read, Seek};

use serde_json::Value;
use zipcrawl::ZipManager;

use super::Side;
use crate::core::embedded::visit_embedded;
use crate::core::loaders::{fabric, forge};
use crate::core::metadata::read_metadata_string;
use crate::error::Result;

/// Mixin entries implied by the configs shipped in the artifact.
///
/// Returns the counts rather than a side so callers can tell "no mixin config"
/// from "configs that do not name a side". A `*.mixins.json` sorts its mixins
/// into `client` and `server` sections, while the `mixins` section applies to
/// both sides. Configs that cannot be read or parsed are ignored, so a broken
/// one never fails classification.
pub(super) fn mixin_counts<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<MixinCounts> {
    let mut counts = MixinCounts::default();

    for name in mixin_configs(mng)? {
        if let Ok(raw) = read_metadata_string(mng, &name) {
            counts.add(&raw);
        }
    }

    visit_embedded(mng, |_path, nested| {
        for name in mixin_configs(nested)? {
            if let Ok(raw) = read_metadata_string(nested, &name) {
                counts.add(&raw);
            }
        }

        Ok(false)
    })?;

    Ok(counts)
}

/// Names of the mixin configs at the root of one archive.
///
/// Unions the `*.mixins.json` glob with the configs the loader metadata names,
/// because some mods ship configs under other names (`mixins.<mod>.json`) or in
/// subdirectories. Reading them from the declaration is the only way to see a
/// client-only mod whose configs the glob misses.
fn mixin_configs<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<Vec<String>> {
    let mut names: BTreeSet<String> = mng
        .entries()?
        .iter()
        .filter(|entry| !entry.is_dir && is_mixin_config(&entry.name))
        .map(|entry| entry.name.clone())
        .collect();

    names.extend(declared_mixin_configs(mng)?);

    Ok(names.into_iter().collect())
}

/// Mixin config paths declared by loader metadata or the JAR manifest.
fn declared_mixin_configs<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<Vec<String>> {
    let entries = mng.entries()?;
    let present: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();

    let mut configs = Vec::new();

    if present.contains("fabric.mod.json")
        && let Ok(raw) = read_metadata_string(mng, "fabric.mod.json")
        && let Ok(metadata) = fabric::metadata::parse(&raw)
    {
        configs.extend(mixin_config_values(&metadata.mixins));
    }

    for name in ["META-INF/mods.toml", "META-INF/neoforge.mods.toml"] {
        if present.contains(name)
            && let Ok(raw) = read_metadata_string(mng, name)
            && let Ok(metadata) = forge::metadata::parse(&raw)
        {
            configs.extend(metadata.mixins.into_iter().map(|mixin| mixin.config));
        }
    }

    if present.contains("META-INF/MANIFEST.MF")
        && let Ok(raw) = read_metadata_string(mng, "META-INF/MANIFEST.MF")
    {
        configs.extend(manifest_mixin_configs(&raw));
    }

    Ok(configs)
}

/// Config paths listed in a Fabric `mixins` array, which holds strings or
/// objects with a `config` key.
fn mixin_config_values(values: &[Value]) -> Vec<String> {
    values
        .iter()
        .filter_map(|value| match value {
            Value::String(path) => Some(path.clone()),
            Value::Object(map) => map
                .get("config")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            _ => None,
        })
        .collect()
}

/// Config paths from the `MixinConfigs` manifest header.
///
/// Manifest lines wrap with a leading space, so unfold before reading the
/// comma-separated value.
fn manifest_mixin_configs(manifest: &str) -> Vec<String> {
    let unfolded = manifest.replace("\r\n ", "").replace("\n ", "");

    for line in unfolded.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };

        if key.trim().eq_ignore_ascii_case("MixinConfigs") {
            return value
                .split(',')
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(ToOwned::to_owned)
                .collect();
        }
    }

    Vec::new()
}

pub(crate) fn is_mixin_config(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".mixins.json")
}

/// Mixin entries counted across every `*.mixins.json` of an archive.
#[derive(Default)]
pub(super) struct MixinCounts {
    client: usize,
    pub(super) server: usize,
    common: usize,
}

impl MixinCounts {
    /// Whether no config contributed any mixin.
    pub(super) fn is_empty(&self) -> bool {
        self.client == 0 && self.server == 0 && self.common == 0
    }

    /// Count the `client`, `server`, and `mixins` sections of one config.
    fn add(&mut self, raw: &str) {
        let Ok(config) = serde_json::from_str::<Value>(raw) else {
            return;
        };

        self.client += section_len(&config, "client");
        self.server += section_len(&config, "server");
        self.common += section_len(&config, "mixins");
    }

    /// The sided section every counted mixin belongs to.
    pub(super) fn side(&self) -> Side {
        match (self.client, self.server, self.common) {
            (client, 0, 0) if client > 0 => Side::Client,
            (0, server, 0) if server > 0 => Side::Server,
            _ => Side::Unknown,
        }
    }
}

/// Number of mixins listed under `key`.
fn section_len(config: &Value, key: &str) -> usize {
    config
        .get(key)
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}
