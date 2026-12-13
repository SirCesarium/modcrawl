//! Client/server side classification for mods and plugins.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Read, Seek};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use zipcrawl::ZipManager;

#[cfg(feature = "classfile")]
use crate::core::classfile::{references_server_classes, scan_mod_side, scan_root_mod_side};
use crate::core::detect_mod_type::ModType;
use crate::core::embedded::visit_embedded;
use crate::core::identify::identify_impl;
use crate::core::loaders::fabric;
use crate::core::loaders::fabric::metadata::FabricModMetadata;
use crate::core::loaders::forge;
use crate::core::loaders::forge::metadata::{ModsTomlDependency, ModsTomlMetadata};
use crate::core::loaders::quilt;
use crate::core::loaders::quilt::metadata::QuiltModMetadata;
use crate::core::metadata::{ModMetadata, read_metadata_impl, read_metadata_string};
use crate::error::Result;

/// Where a mod or plugin is meant to run.
///
/// [`Side::Unknown`] is used when the metadata does not state a side. It is
/// different from [`Side::Both`], which is an explicit declaration that the
/// mod runs on both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Side {
    /// Runs only on the client.
    Client,
    /// Runs only on the server.
    Server,
    /// Runs on both sides.
    Both,
    /// The metadata does not state a side.
    Unknown,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Client => "client",
            Self::Server => "server",
            Self::Both => "both",
            Self::Unknown => "unknown",
        };

        f.write_str(label)
    }
}

/// Classification report containing the detected mod/plugin type and its side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SideReport {
    /// Detected mod or plugin type. Kept for Rust callers; only the side is
    /// serialized, because side output carries the side alone.
    #[serde(skip_serializing)]
    pub mod_type: ModType,
    /// Classified side.
    pub side: Side,
}

impl SideReport {
    /// Creates a report for `mod_type` and `side`.
    #[must_use]
    pub fn new(mod_type: ModType, side: Side) -> Self {
        Self { mod_type, side }
    }
}

/// Classify the side and mod type from a JAR file on disk.
///
/// # Errors
///
/// Returns an error if the file cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side_report(path: &Path) -> Result<SideReport> {
    let mut mng = ZipManager::new(path)?;
    side_report_impl(&mut mng)
}

/// Classify the side and mod type from a ZIP archive read via a `Read + Seek` impl.
///
/// # Errors
///
/// Returns an error if the data cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side_report_reader<R: Read + Seek>(reader: &mut R) -> Result<SideReport> {
    let mut mng = ZipManager::from_reader(reader)?;
    side_report_impl(&mut mng)
}

/// Classify where a mod or plugin runs from a JAR file on disk.
///
/// # Errors
///
/// Returns an error if the file cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side(path: &Path) -> Result<Side> {
    side_report(path).map(|r| r.side)
}

/// Classify where a mod or plugin runs from a ZIP archive read via a `Read + Seek` impl.
///
/// # Errors
///
/// Returns an error if the data cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side_reader<R: Read + Seek>(reader: &mut R) -> Result<Side> {
    side_report_reader(reader).map(|r| r.side)
}

fn side_report_impl<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<SideReport> {
    let mod_type = identify_impl(mng)?;
    if mod_type == ModType::Unknown {
        return Ok(SideReport {
            mod_type: ModType::Unknown,
            side: Side::Unknown,
        });
    }

    let metadata = read_metadata_impl(mng)?;
    let side = side_from_metadata(mng, &metadata)?;

    Ok(SideReport { mod_type, side })
}

/// Classify the side of already-parsed metadata against the archive that
/// carries it.
///
/// Metadata alone cannot see mixin sections or bytecode annotations, so the
/// archive is still consulted. The caller must have opened it already.
pub(crate) fn side_from_metadata<R: Read + Seek>(
    mng: &mut ZipManager<R>,
    metadata: &ModMetadata,
) -> Result<Side> {
    let side = match classify(metadata) {
        Side::Unknown => {
            // Fallback 1: mixin config sections.
            match mixin_counts(mng)?.side() {
                Side::Unknown => {
                    // Fallback 2: bytecode @Mod/@OnlyIn annotations (Forge / NeoForge).
                    #[cfg(feature = "classfile")]
                    {
                        scan_mod_side(mng)?.unwrap_or(Side::Unknown)
                    }
                    #[cfg(not(feature = "classfile"))]
                    Side::Unknown
                }
                side => side,
            }
        }
        side => side,
    };

    // A JAR may ship metadata for two loaders (e.g. `fabric.mod.json` and a
    // NeoForge `mods.toml`). `identify` picks one, so the other loader's
    // declaration is folded back in here.
    let side = merge_secondary_side(side, secondary_metadata_side(mng));
    refine_both_side(mng, metadata, side)
}

/// Narrow a `both` down to `client` when the archive proves the code is
/// client-only.
///
/// Loaders default `environment`/`side` to `both`, so client mods routinely
/// declare it without ever running server-side code. The archive must show
/// client-only code: every mixin sits in a `client` section, or no mixin config
/// is shipped and every non-empty entrypoint is client-side. Either way it must
/// also ship no `data/` payload, no entrypoint that initialises on both sides,
/// and no class referencing `net/minecraft/server/`. Any contrary evidence
/// keeps `both`, the safe direction: a mod wrongly reported as client would be
/// dropped from servers that need it.
///
/// # Errors
///
/// Returns an error if archive entries cannot be read.
fn refine_both_side<R: Read + Seek>(
    mng: &mut ZipManager<R>,
    metadata: &ModMetadata,
    side: Side,
) -> Result<Side> {
    if side != Side::Both || ships_server_data(mng)? || initialises_on_both_sides(metadata) {
        return Ok(side);
    }

    let counts = mixin_counts(mng)?;

    // NeoForge and modern Forge can restrict every `@Mod` class to the client
    // while `mods.toml` keeps the default `BOTH`. That code cannot initialise on
    // a dedicated server, so it overrides a stray server class reference. A
    // server mixin section still means the archive runs on both, but common
    // mixins do not: many client-only mods ship one that targets a shared class.
    #[cfg(feature = "classfile")]
    let annotated_client = counts.server == 0
        && matches!(metadata, ModMetadata::Forge(_) | ModMetadata::NeoForge(_))
        && scan_root_mod_side(mng)? == Some(Side::Client);
    #[cfg(not(feature = "classfile"))]
    let annotated_client = false;

    let client_evidence = counts.side() == Side::Client
        || (counts.is_empty() && entrypoints_are_client_only(metadata))
        || annotated_client;

    if !client_evidence {
        return Ok(side);
    }

    #[cfg(feature = "classfile")]
    {
        if !annotated_client && references_server_classes(mng)? {
            return Ok(side);
        }
    }

    Ok(Side::Client)
}

/// Whether the archive ships a `data/` payload (recipes, loot tables, worldgen),
/// which only a server can use.
fn ships_server_data<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<bool> {
    Ok(mng
        .entries()?
        .iter()
        .any(|entry| !entry.is_dir && entry.name.starts_with("data/")))
}

/// Whether the mod declares an entrypoint that runs on both sides.
fn initialises_on_both_sides(metadata: &ModMetadata) -> bool {
    match metadata {
        ModMetadata::Fabric(m) => m
            .entrypoints
            .iter()
            .any(|(key, value)| is_both_sides_entrypoint(key) && entrypoint_has_body(value)),
        ModMetadata::Quilt(m) => {
            let entrypoints = m
                .quilt_loader
                .entrypoints
                .as_ref()
                .or(m.entrypoints.as_ref());
            entrypoints.and_then(Value::as_object).is_some_and(|map| {
                map.iter()
                    .any(|(key, value)| is_both_sides_entrypoint(key) && entrypoint_has_body(value))
            })
        }
        _ => false,
    }
}

/// Entrypoint keys whose initialiser runs on both sides.
fn is_both_sides_entrypoint(key: &str) -> bool {
    matches!(
        key.strip_prefix("minecraft:").unwrap_or(key),
        "main" | "init" | "preLaunch" | "server" | "server_init" | "dedicated_server"
    )
}

/// Combine the detected loader's side with a dual-loader JAR's secondary one.
///
/// A definitive primary side wins. Otherwise an explicit `client`/`server`
/// from the other loader wins, and a `both` only lifts an `unknown`.
fn merge_secondary_side(primary: Side, secondary: Option<Side>) -> Side {
    if matches!(primary, Side::Client | Side::Server) {
        return primary;
    }

    match secondary {
        Some(side @ (Side::Client | Side::Server)) => side,
        Some(Side::Both) if primary == Side::Unknown => Side::Both,
        _ => primary,
    }
}

/// Side declared by a secondary `fabric.mod.json` or `quilt.mod.json` in a JAR
/// whose primary loader is another one.
///
/// An explicit `client`/`server` describes the shipped code whatever loader
/// detected the archive, so it is preferred; an explicit `both` is reported
/// too, since it still beats the detected loader's silence.
fn secondary_metadata_side<R: Read + Seek>(mng: &mut ZipManager<R>) -> Option<Side> {
    let names: Vec<String> = mng
        .entries()
        .ok()?
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.name.as_str())
        .filter(|name| matches!(*name, "fabric.mod.json" | "quilt.mod.json"))
        .map(str::to_owned)
        .collect();

    let mut both = None;
    for name in names {
        let Ok(raw) = read_metadata_string(mng, &name) else {
            continue;
        };
        let side = match name.as_str() {
            "fabric.mod.json" => fabric::metadata::parse(&raw).ok().map(|m| fabric_side(&m)),
            "quilt.mod.json" => quilt::metadata::parse(&raw).ok().map(|m| quilt_side(&m)),
            _ => continue,
        };
        match side {
            Some(side @ (Side::Client | Side::Server)) => return Some(side),
            Some(Side::Both) => both = Some(Side::Both),
            _ => {}
        }
    }

    both
}

/// Classify where `metadata` says the mod or plugin runs.
///
/// **Fabric / Quilt**: use `environment`; fall back to entrypoints when it is
/// absent (`client`-only → client, `server`-only → server, mixed → both).
/// **Forge / `NeoForge`**: respect `clientSideOnly` on the root or any `[[mods]]`
/// entry, then per-mod `side`, then dependency sides.
/// **Server plugins**: always server.
/// **Legacy Forge**: always unknown (no metadata side field; bytecode handles it).
///
/// Metadata alone cannot say more than this: `side` refines [`Side::Unknown`]
/// with the mixin configs of the artifact and narrows a default [`Side::Both`]
/// down to [`Side::Client`] when the archive is provably client-only, neither of
/// which this function can see.
#[must_use]
pub fn classify(metadata: &ModMetadata) -> Side {
    match metadata {
        ModMetadata::Fabric(m) => fabric_side(m),
        ModMetadata::Quilt(m) => quilt_side(m),
        ModMetadata::Forge(m) | ModMetadata::NeoForge(m) => forge_side(m),
        ModMetadata::Bukkit(_)
        | ModMetadata::Paper(_)
        | ModMetadata::Bungee(_)
        | ModMetadata::Velocity(_) => Side::Server,
        ModMetadata::ForgeLegacy(_) => Side::Unknown,
    }
}

/// Classify a Fabric mod: use `environment`, falling back to entrypoints.
///
/// Any recognised `environment` wins, including `*`: entrypoints only describe
/// where the initialiser runs, so a mod that ships server-side mixins but only
/// a `client` entrypoint still runs on the server. `side` narrows a `*` down to
/// `client` only when the archive itself proves it client-only.
fn fabric_side(m: &FabricModMetadata) -> Side {
    match m.environment.as_deref().map(environment_side) {
        Some(side @ (Side::Client | Side::Server | Side::Both)) => side,
        _ => entrypoint_side(&m.entrypoints),
    }
}

/// Classify a Quilt mod: check `minecraft.environment`, root `environment`,
/// `quilt_loader.environment`, then entrypoints.
///
/// As with Fabric, an explicit `*` outranks the entrypoints; only a missing or
/// unparsable environment leaves the entrypoints as the sole signal.
fn quilt_side(m: &QuiltModMetadata) -> Side {
    let env = m
        .minecraft
        .as_ref()
        .and_then(|mc| mc.environment.as_deref())
        .or(m.environment.as_deref())
        .or(m.quilt_loader.environment.as_deref());

    let env_side = env.map(environment_side);
    // Explicit client/server — trust it.
    if let Some(side @ (Side::Client | Side::Server)) = env_side {
        return side;
    }

    // quilt_loader.entrypoints or top-level entrypoints
    let eps = m
        .quilt_loader
        .entrypoints
        .as_ref()
        .or(m.entrypoints.as_ref());
    let ep_side = if let Some(Value::Object(map)) = eps {
        entrypoint_side_from_keys(
            map.iter()
                .filter(|(_, value)| entrypoint_has_body(value))
                .map(|(key, _)| key.as_str()),
        )
    } else {
        Side::Unknown
    };

    match env_side {
        Some(side @ (Side::Client | Side::Server | Side::Both)) => side,
        _ => ep_side,
    }
}

/// Infer a side from Fabric-style entrypoint keys.
///
/// Returns `Side::Unknown` when the map is empty or contains only unrecognised
/// keys so the caller can proceed to the next fallback.
fn entrypoint_side(map: &BTreeMap<String, Value>) -> Side {
    entrypoint_side_from_keys(
        map.iter()
            .filter(|(_, value)| entrypoint_has_body(value))
            .map(|(key, _)| key.as_str()),
    )
}

/// Whether an entrypoint key registers anything.
///
/// Loaders default missing lists to empty arrays, and generators emit
/// `"main": []` for a mod with no initialiser. An empty list initialises
/// nothing, so it must not imply a side.
fn entrypoint_has_body(value: &Value) -> bool {
    match value {
        Value::Array(items) => !items.is_empty(),
        Value::Null => false,
        _ => true,
    }
}

fn entrypoint_side_from_keys<'a>(keys: impl Iterator<Item = &'a str>) -> Side {
    // Only the standard Fabric/Quilt entrypoint names are treated as side
    // indicators.  Third-party plugin hooks (e.g. `modmenu`, `rei_client`,
    // `emi`, `jade`) are neutral: they don't imply the mod runs on both sides.
    let mut has_client = false;
    let mut has_server = false;
    let mut has_main = false;

    for key in keys {
        match key {
            "client" | "client_init" => has_client = true,
            "server" | "server_init" | "dedicated_server" => has_server = true,
            "main" | "init" | "preLaunch" => has_main = true,
            // Third-party plugin hooks — not a signal for either side.
            _ => {}
        }
    }

    // A "main" entrypoint runs on both sides regardless of what else is there.
    if has_main {
        return Side::Both;
    }

    match (has_client, has_server) {
        (true, false) => Side::Client,
        (false, true) => Side::Server,
        (true, true) => Side::Both,
        (false, false) => Side::Unknown,
    }
}

/// Whether the mod declares only non-empty client entrypoints.
///
/// This is narrower than [`entrypoint_side`]: it demands a client entrypoint,
/// rejects any recognised entrypoint that runs elsewhere, and treats
/// third-party hook keys (`modmenu`, `emi`, …) as neutral, matching
/// [`entrypoint_side_from_keys`]. Metadata for other loaders never qualifies.
fn entrypoints_are_client_only(metadata: &ModMetadata) -> bool {
    match metadata {
        ModMetadata::Fabric(m) => entrypoints_are_client_only_from(
            m.entrypoints
                .iter()
                .map(|(key, value)| (key.as_str(), value)),
        ),
        ModMetadata::Quilt(m) => {
            let entrypoints = m
                .quilt_loader
                .entrypoints
                .as_ref()
                .or(m.entrypoints.as_ref());
            entrypoints.and_then(Value::as_object).is_some_and(|map| {
                entrypoints_are_client_only_from(
                    map.iter().map(|(key, value)| (key.as_str(), value)),
                )
            })
        }
        _ => false,
    }
}

fn entrypoints_are_client_only_from<'a>(
    entries: impl Iterator<Item = (&'a str, &'a Value)>,
) -> bool {
    let mut has_client = false;

    for (key, value) in entries {
        if !entrypoint_has_body(value) {
            continue;
        }

        match key.strip_prefix("minecraft:").unwrap_or(key) {
            "client" | "client_init" => has_client = true,
            "main" | "init" | "preLaunch" | "server" | "server_init" | "dedicated_server" => {
                return false;
            }
            _ => {}
        }
    }

    has_client
}

/// Map a Fabric/Quilt `environment` value to a side.
fn environment_side(value: &str) -> Side {
    match value.trim().to_ascii_lowercase().as_str() {
        "client" => Side::Client,
        "server" | "dedicated_server" => Side::Server,
        "*" | "both" => Side::Both,
        _ => Side::Unknown,
    }
}

/// Classify a Forge or `NeoForge` mod.
///
/// Checks root `clientSideOnly`, then per-`[[mods]]` `clientSideOnly` and
/// `side`, then dependency sides.
fn forge_side(metadata: &ModsTomlMetadata) -> Side {
    // Root-level clientSideOnly (older Forge convention).
    if let Some(client_only) = metadata.client_side_only {
        return if client_only {
            Side::Client
        } else {
            Side::Both
        };
    }

    // Per-mod entries: clientSideOnly or side.
    for m in &metadata.mods {
        if let Some(client_only) = m.client_side_only {
            return if client_only {
                Side::Client
            } else {
                Side::Both
            };
        }
        if let Some(side) = m.side.as_deref() {
            match side.trim().to_ascii_uppercase().as_str() {
                "CLIENT" => return Side::Client,
                "SERVER" => return Side::Server,
                "BOTH" => return Side::Both,
                _ => {}
            }
        }
    }

    dependency_side(metadata)
}

/// Infer a side from the sides declared by the dependencies.
///
/// The platform dependencies — `minecraft`, `neoforge`, `forge` — decide when
/// they declare one: a mod that needs the game on a single side only runs
/// there, while optional integrations routinely pull in the other side and
/// would otherwise drown that out. Without a platform dependency, a side is
/// reported only when every declared dependency agrees; mixed or unrecognized
/// sides stay [`Side::Unknown`].
fn dependency_side(metadata: &ModsTomlMetadata) -> Side {
    let dependencies: Vec<&ModsTomlDependency> = metadata.dependencies.values().flatten().collect();

    let platform: Vec<Side> = dependencies
        .iter()
        .filter(|dep| is_platform(&dep.mod_id))
        .filter_map(|dep| declared_side(dep))
        .collect();

    if !platform.is_empty() {
        return unanimous(platform);
    }

    unanimous(dependencies.iter().filter_map(|dep| declared_side(dep)))
}

/// Dependencies that describe the platform itself rather than an integration.
const PLATFORM_DEPS: [&str; 3] = ["minecraft", "neoforge", "forge"];

/// Whether `mod_id` names one of the platform dependencies.
fn is_platform(mod_id: &str) -> bool {
    PLATFORM_DEPS
        .iter()
        .any(|id| mod_id.eq_ignore_ascii_case(id))
}

/// Map a declared dependency side, ignoring values that name no side.
fn declared_side(dependency: &ModsTomlDependency) -> Option<Side> {
    let declared = dependency.side.as_deref()?.trim().to_ascii_uppercase();

    match declared.as_str() {
        "CLIENT" => Some(Side::Client),
        "SERVER" => Some(Side::Server),
        "BOTH" => Some(Side::Both),
        _ => None,
    }
}

/// The side every entry agrees on, or [`Side::Unknown`] when they differ or
/// none declares one.
fn unanimous(sides: impl IntoIterator<Item = Side>) -> Side {
    let mut sides = sides.into_iter();

    let Some(first) = sides.next() else {
        return Side::Unknown;
    };

    if sides.all(|side| side == first) {
        first
    } else {
        Side::Unknown
    }
}

/// Mixin entries implied by the configs shipped in the artifact.
///
/// Returns the counts rather than a side so callers can tell "no mixin config"
/// from "configs that do not name a side". A `*.mixins.json` sorts its mixins
/// into `client` and `server` sections, while the `mixins` section applies to
/// both sides. Configs that cannot be read or parsed are ignored, so a broken
/// one never fails classification.
fn mixin_counts<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<MixinCounts> {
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
struct MixinCounts {
    client: usize,
    server: usize,
    common: usize,
}

impl MixinCounts {
    /// Whether no config contributed any mixin.
    fn is_empty(&self) -> bool {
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
    fn side(&self) -> Side {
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::core::loaders::forge::metadata as forge_metadata;
    use crate::core::loaders::{bukkit, bungee, fabric, forge_legacy, paper, quilt, velocity};

    fn fabric(json: &str) -> ModMetadata {
        ModMetadata::Fabric(Box::new(fabric::metadata::parse(json).unwrap()))
    }

    fn quilt(json: &str) -> ModMetadata {
        ModMetadata::Quilt(Box::new(quilt::metadata::parse(json).unwrap()))
    }

    fn forge(toml: &str) -> ModMetadata {
        ModMetadata::Forge(Box::new(forge_metadata::parse(toml).unwrap()))
    }

    fn neoforge(toml: &str) -> ModMetadata {
        ModMetadata::NeoForge(Box::new(forge_metadata::parse(toml).unwrap()))
    }

    fn fabric_with_environment(environment: Option<&str>) -> ModMetadata {
        let environment =
            environment.map_or_else(String::new, |value| format!(r#","environment":"{value}""#));

        fabric(&format!(
            r#"{{"schemaVersion":1,"id":"example","version":"1.0.0"{environment}}}"#
        ))
    }

    #[test]
    fn side_display_is_lowercase() {
        assert_eq!(Side::Client.to_string(), "client");
        assert_eq!(Side::Server.to_string(), "server");
        assert_eq!(Side::Both.to_string(), "both");
        assert_eq!(Side::Unknown.to_string(), "unknown");
    }

    #[test]
    fn fabric_environment() {
        assert_eq!(
            classify(&fabric_with_environment(Some("client"))),
            Side::Client
        );
        assert_eq!(
            classify(&fabric_with_environment(Some("server"))),
            Side::Server
        );
        assert_eq!(classify(&fabric_with_environment(Some("*"))), Side::Both);
        assert_eq!(classify(&fabric_with_environment(Some("both"))), Side::Both);
        assert_eq!(
            classify(&fabric_with_environment(Some("CLIENT"))),
            Side::Client
        );
        assert_eq!(
            classify(&fabric_with_environment(Some("weird"))),
            Side::Unknown
        );
    }

    #[test]
    fn fabric_without_environment_is_unknown() {
        assert_eq!(classify(&fabric_with_environment(None)), Side::Unknown);
    }

    #[test]
    fn fabric_entrypoints_only_decide_without_an_environment() {
        // AppleSkin's shape: `*` plus a client entrypoint, but it also ships
        // server-side mixins, so entrypoints must not narrow the declared side.
        let declared = fabric(
            r#"{"schemaVersion":1,"id":"example","version":"1.0.0","environment":"*",
                "entrypoints":{"client":["com.example.Client"],"modmenu":["com.example.Menu"]}}"#,
        );
        assert_eq!(classify(&declared), Side::Both);

        let silent = fabric(
            r#"{"schemaVersion":1,"id":"example","version":"1.0.0",
                "entrypoints":{"client":["com.example.Client"],"modmenu":["com.example.Menu"]}}"#,
        );
        assert_eq!(classify(&silent), Side::Client);
    }

    #[test]
    fn fabric_empty_entrypoints_are_ignored() {
        let empty_main = fabric(
            r#"{"schemaVersion":1,"id":"example","version":"1.0.0",
                "entrypoints":{"main":[]}}"#,
        );
        assert_eq!(classify(&empty_main), Side::Unknown);

        let client = fabric(
            r#"{"schemaVersion":1,"id":"example","version":"1.0.0",
                "entrypoints":{"main":[],"client":["com.example.Client"]}}"#,
        );
        assert_eq!(classify(&client), Side::Client);

        let server = fabric(
            r#"{"schemaVersion":1,"id":"example","version":"1.0.0",
                "entrypoints":{"main":[],"server":["com.example.Server"]}}"#,
        );
        assert_eq!(classify(&server), Side::Server);
    }

    #[test]
    fn quilt_empty_entrypoints_are_ignored() {
        let empty_main = quilt(
            r#"{
                "schema_version": 1,
                "quilt_loader": {"id": "example", "version": "1.0.0",
                    "entrypoints": {"main": []}}
            }"#,
        );
        assert_eq!(classify(&empty_main), Side::Unknown);

        let client = quilt(
            r#"{
                "schema_version": 1,
                "quilt_loader": {"id": "example", "version": "1.0.0",
                    "entrypoints": {"main": [], "client": ["com.example.Client"]}}
            }"#,
        );
        assert_eq!(classify(&client), Side::Client);
    }

    #[test]
    fn quilt_environment() {
        let client = quilt(
            r#"{
                "schema_version": 1,
                "quilt_loader": {"id": "example", "version": "1.0.0"},
                "minecraft": {"environment": "client"}
            }"#,
        );
        assert_eq!(classify(&client), Side::Client);

        let root = quilt(
            r#"{
                "schema_version": 1,
                "quilt_loader": {"id": "example", "version": "1.0.0"},
                "environment": "client"
            }"#,
        );
        assert_eq!(classify(&root), Side::Client);

        let loader = quilt(
            r#"{
                "schema_version": 1,
                "quilt_loader": {"id": "example", "version": "1.0.0", "environment": "server"}
            }"#,
        );
        assert_eq!(classify(&loader), Side::Server);

        let dedicated = quilt(
            r#"{
                "schema_version": 1,
                "quilt_loader": {"id": "example", "version": "1.0.0"},
                "minecraft": {"environment": "dedicated_server"}
            }"#,
        );
        assert_eq!(classify(&dedicated), Side::Server);

        let without = quilt(
            r#"{"schema_version": 1, "quilt_loader": {"id": "example", "version": "1.0.0"}}"#,
        );
        assert_eq!(classify(&without), Side::Unknown);
    }

    const MODS: &str = r#"
[[mods]]
modId = "example"
version = "1.0.0"
"#;

    #[test]
    fn forge_client_side_only() {
        let client = forge(&format!("clientSideOnly = true\n{MODS}"));
        assert_eq!(classify(&client), Side::Client);

        let both = forge(&format!("clientSideOnly = false\n{MODS}"));
        assert_eq!(classify(&both), Side::Both);

        let neoforge = neoforge(&format!("clientSideOnly = true\n{MODS}"));
        assert_eq!(classify(&neoforge), Side::Client);
    }

    #[test]
    fn forge_dependency_side_fallback() {
        let client = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"
side = "CLIENT"
"#
        ));
        assert_eq!(classify(&client), Side::Client);

        let server = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"
side = "SERVER"
"#
        ));
        assert_eq!(classify(&server), Side::Server);

        let both = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"
side = "BOTH"
"#
        ));
        assert_eq!(classify(&both), Side::Both);
    }

    #[test]
    fn forge_absent_or_conflicting_side_is_unknown() {
        let absent = forge(MODS);
        assert_eq!(classify(&absent), Side::Unknown);

        let mixed = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "other"
side = "CLIENT"

[[dependencies.example]]
modId = "another"
side = "SERVER"
"#
        ));
        assert_eq!(classify(&mixed), Side::Unknown);
    }

    #[test]
    fn forge_platform_dependency_decides_the_side() {
        // Create's shape: the game runs on both sides while optional
        // integrations are client-only.
        let both = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "neoforge"
side = "BOTH"

[[dependencies.example]]
modId = "minecraft"
side = "BOTH"

[[dependencies.example]]
modId = "ponder"
side = "BOTH"

[[dependencies.example]]
modId = "sodium"
side = "CLIENT"
"#
        ));
        assert_eq!(classify(&both), Side::Both);

        let client = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"
side = "CLIENT"

[[dependencies.example]]
modId = "neoforge"
side = "CLIENT"

[[dependencies.example]]
modId = "another"
side = "SERVER"
"#
        ));
        assert_eq!(classify(&client), Side::Client);

        let server = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"
side = "SERVER"

[[dependencies.example]]
modId = "another"
side = "BOTH"
"#
        ));
        assert_eq!(classify(&server), Side::Server);
    }

    #[test]
    fn forge_platform_dependencies_that_contradict_are_unknown() {
        let contradictory = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"
side = "CLIENT"

[[dependencies.example]]
modId = "forge"
side = "SERVER"
"#
        ));
        assert_eq!(classify(&contradictory), Side::Unknown);

        // A platform dependency without a side carries no information.
        let unsided = forge(&format!(
            r#"{MODS}
[[dependencies.example]]
modId = "minecraft"

[[dependencies.example]]
modId = "other"
side = "CLIENT"

[[dependencies.example]]
modId = "another"
side = "SERVER"
"#
        ));
        assert_eq!(classify(&unsided), Side::Unknown);
    }

    #[test]
    fn plugins_are_server_side() {
        let bukkit = ModMetadata::Bukkit(
            bukkit::metadata::parse("name: Example\nversion: '1.0'\nmain: example.Main\n").unwrap(),
        );
        let paper = ModMetadata::Paper(
            paper::metadata::parse("name: Example\nversion: '1.0'\nmain: example.Main\n").unwrap(),
        );
        let bungee = ModMetadata::Bungee(
            bungee::metadata::parse("name: Example\nversion: '1.0'\nmain: example.Main\n").unwrap(),
        );
        let velocity = ModMetadata::Velocity(
            velocity::metadata::parse(r#"{"id":"example","version":"1.0"}"#).unwrap(),
        );

        for metadata in [bukkit, paper, bungee, velocity] {
            assert_eq!(classify(&metadata), Side::Server);
        }
    }

    #[test]
    fn legacy_forge_is_unknown() {
        let legacy = ModMetadata::ForgeLegacy(forge_legacy::metadata::parse("[]").unwrap());
        assert_eq!(classify(&legacy), Side::Unknown);
    }
}
