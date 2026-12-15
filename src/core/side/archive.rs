//! Evidence about the side that comes from the archive itself.

use std::io::{Read, Seek};

use zipcrawl::ZipManager;

#[cfg(feature = "classfile")]
use crate::core::classfile::{references_server_classes, scan_root_mod_side};
use crate::core::loaders::{fabric, quilt};
use crate::core::metadata::{ModMetadata, read_metadata_string};
use crate::error::Result;

use super::Side;
use super::entrypoint::{entrypoints_are_client_only, initialises_on_both_sides};
use super::metadata::{fabric_side, quilt_side};
use super::mixins::mixin_counts;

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
pub(super) fn refine_both_side<R: Read + Seek>(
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

/// Combine the detected loader's side with a dual-loader JAR's secondary one.
///
/// A definitive primary side wins. Otherwise an explicit `client`/`server`
/// from the other loader wins, and a `both` only lifts an `unknown`.
pub(super) fn merge_secondary_side(primary: Side, secondary: Option<Side>) -> Side {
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
pub(super) fn secondary_metadata_side<R: Read + Seek>(mng: &mut ZipManager<R>) -> Option<Side> {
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
