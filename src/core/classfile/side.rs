//! Class-level side detection used by `core::side`.

use std::io::{Read, Seek};

use java_class_rs::{
    ClassFile, ConstantPoolEntry, ElementValue, ParsedAttribute, get_entry,
    parse_specialized_attribute,
};
use zipcrawl::ZipManager;

use super::parse::parse_full_class;
use super::pool::resolve_utf8;
use super::scan::{has_any_needle, has_needle, is_class_entry, parse_guarded, read_class_bytes};
use crate::core::embedded::visit_embedded;
use crate::core::side::Side;
use crate::error::Result;

/// Annotation descriptors that identify a `@Mod` class or a dist-restricting
/// annotation on the main class. Used as fast byte-level pre-filters before
/// the class is parsed.
const MOD_NEEDLES: [&[u8]; 6] = [
    b"Lnet/neoforged/fml/common/Mod;",
    b"Lcpw/mods/fml/common/Mod;",
    b"Lnet/minecraftforge/fml/common/Mod;",
    b"Lnet/minecraftforge/api/distmarker/OnlyIn;",
    b"Lcpw/mods/fml/relauncher/SideOnly;",
    b"Lnet/minecraftforge/fml/relauncher/SideOnly;",
];

/// Scan class-level annotations in the archive and its embedded JARs to infer
/// the side the mod runs on.
///
/// Reads `@Mod(dist = …)` for `NeoForge`, `@Mod(clientSideOnly = …)` and
/// `@Mod(serverSideOnly = …)` for Forge/FML 1.x, and `@OnlyIn`/`@SideOnly`
/// on the main class as a fallback.
///
/// Returns `None` when no `@Mod`-annotated class is found.
///
/// # Errors
///
/// Returns an error if archive entries cannot be read.
pub(crate) fn scan_mod_side<R: Read + Seek>(manager: &mut ZipManager<R>) -> Result<Option<Side>> {
    let mut sides = Vec::new();
    scan_archive_mod_side(manager, &mut sides)?;

    visit_embedded(manager, |_path, nested| {
        scan_archive_mod_side(nested, &mut sides)?;
        Ok(false)
    })?;

    Ok(combine_mod_sides(&sides))
}

/// Scan `@Mod` annotations in the archive itself, ignoring embedded JARs.
///
/// Used when a bundled library's own `@Mod` says nothing about the hosting mod.
///
/// # Errors
///
/// Returns an error if archive entries cannot be read.
pub(crate) fn scan_root_mod_side<R: Read + Seek>(
    manager: &mut ZipManager<R>,
) -> Result<Option<Side>> {
    let mut sides = Vec::new();
    scan_archive_mod_side(manager, &mut sides)?;

    Ok(combine_mod_sides(&sides))
}

/// Combine the sides of every `@Mod` class into one.
fn combine_mod_sides(sides: &[Side]) -> Option<Side> {
    if sides.is_empty() {
        return None;
    }

    // Any "both" or a mix of client and server means both.
    if sides.contains(&Side::Both)
        || (sides.contains(&Side::Client) && sides.contains(&Side::Server))
    {
        return Some(Side::Both);
    }

    if sides.iter().all(|s| *s == Side::Client) {
        return Some(Side::Client);
    }

    if sides.iter().all(|s| *s == Side::Server) {
        return Some(Side::Server);
    }

    Some(Side::Both)
}

/// Constant-pool prefix of a dedicated-server class reference.
const SERVER_CLASS_NEEDLE: &[u8] = b"net/minecraft/server/";

/// Whether any class at the root of the archive references a dedicated-server
/// class.
///
/// A mod whose classes never mention `net/minecraft/server/` cannot run any
/// server-side code of its own. Embedded JARs are ignored on purpose: a bundled
/// library's server references say nothing about the mod shipping it.
///
/// # Errors
///
/// Returns an error if archive entries cannot be read.
pub(crate) fn references_server_classes<R: Read + Seek>(
    manager: &mut ZipManager<R>,
) -> Result<bool> {
    for entry in manager.entries()? {
        if entry.is_dir || !is_class_entry(&entry.name) {
            continue;
        }

        let Some(bytes) = read_class_bytes(manager, &entry.name, entry.size)? else {
            continue;
        };

        if has_needle(&bytes, SERVER_CLASS_NEEDLE) {
            return Ok(true);
        }
    }

    Ok(false)
}

fn scan_archive_mod_side<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    sides: &mut Vec<Side>,
) -> Result<()> {
    let entries = manager.entries()?;
    for entry in &entries {
        if !is_class_entry(&entry.name) || entry.is_dir {
            continue;
        }

        let Some(bytes) = read_class_bytes(manager, &entry.name, entry.size)? else {
            continue;
        };

        // Skip classes that have no relevant annotation descriptor at all.
        if !has_any_needle(&bytes, &MOD_NEEDLES) {
            continue;
        }

        let Ok(cf) = parse_guarded(&mut parse_full_class, &bytes) else {
            continue;
        };

        if let Some(side) = extract_class_mod_side(&cf) {
            sides.push(side);
        }
    }

    Ok(())
}

/// Whether an annotation element value names the client and/or dedicated-server
/// dist.
///
/// `NeoForge` declares `@Mod(dist = Dist.CLIENT)` as an enum array, while older
/// annotations use a bare enum, so both shapes resolve to the same flags.
fn enum_constant_sides(cf: &ClassFile, value: &ElementValue) -> (bool, bool) {
    match value {
        ElementValue::Enum {
            const_name_index, ..
        } => match resolve_utf8(&cf.constant_pool, *const_name_index).as_deref() {
            Some("CLIENT") => (true, false),
            Some("DEDICATED_SERVER" | "SERVER") => (false, true),
            _ => (false, false),
        },
        ElementValue::Array { values } => {
            values
                .iter()
                .fold((false, false), |(client, server), value| {
                    let (value_client, value_server) = enum_constant_sides(cf, value);
                    (client || value_client, server || value_server)
                })
        }
        _ => (false, false),
    }
}

/// Extract a side from class-level annotations on a single class file.
///
/// Returns `None` when the class has no `@Mod` annotation at all, so the
/// caller can distinguish "no information" from "explicitly both".
fn extract_class_mod_side(cf: &ClassFile) -> Option<Side> {
    let mut is_mod_class = false;
    let mut neoforge_dist: Option<Side> = None;
    let mut forge_client_only = false;
    let mut forge_server_only = false;
    let mut only_in_side: Option<Side> = None;

    for attr in &cf.attributes {
        let parsed = parse_specialized_attribute(attr, &cf.constant_pool);
        let anns = match parsed {
            ParsedAttribute::RuntimeVisibleAnnotations(ref a)
            | ParsedAttribute::RuntimeInvisibleAnnotations(ref a) => &a.annotations,
            _ => continue,
        };

        for ann in anns {
            let Some(ann_type) = resolve_utf8(&cf.constant_pool, ann.type_index) else {
                continue;
            };

            if ann_type == "Lnet/neoforged/fml/common/Mod;" {
                is_mod_class = true;
                for (name_idx, val) in &ann.element_value_pairs {
                    if resolve_utf8(&cf.constant_pool, *name_idx).as_deref() != Some("dist") {
                        continue;
                    }
                    let (client, server) = enum_constant_sides(cf, val);
                    match (client, server) {
                        (true, false) => neoforge_dist = Some(Side::Client),
                        (false, true) => neoforge_dist = Some(Side::Server),
                        (true, true) => neoforge_dist = Some(Side::Both),
                        (false, false) => {}
                    }
                }
            } else if ann_type == "Lcpw/mods/fml/common/Mod;"
                || ann_type == "Lnet/minecraftforge/fml/common/Mod;"
            {
                is_mod_class = true;
                for (name_idx, val) in &ann.element_value_pairs {
                    let Some(param) = resolve_utf8(&cf.constant_pool, *name_idx) else {
                        continue;
                    };
                    if param == "clientSideOnly"
                        && let ElementValue::Boolean { const_value_index } = val
                        && let Some(ConstantPoolEntry::Integer(info)) =
                            get_entry(&cf.constant_pool, *const_value_index)
                        && info.value != 0
                    {
                        forge_client_only = true;
                    } else if param == "serverSideOnly"
                        && let ElementValue::Boolean { const_value_index } = val
                        && let Some(ConstantPoolEntry::Integer(info)) =
                            get_entry(&cf.constant_pool, *const_value_index)
                        && info.value != 0
                    {
                        forge_server_only = true;
                    }
                }
            } else if ann_type == "Lnet/minecraftforge/api/distmarker/OnlyIn;"
                || ann_type == "Lcpw/mods/fml/relauncher/SideOnly;"
                || ann_type == "Lnet/minecraftforge/fml/relauncher/SideOnly;"
            {
                for (name_idx, val) in &ann.element_value_pairs {
                    if resolve_utf8(&cf.constant_pool, *name_idx).as_deref() != Some("value") {
                        continue;
                    }
                    if let ElementValue::Enum {
                        const_name_index, ..
                    } = val
                    {
                        match resolve_utf8(&cf.constant_pool, *const_name_index).as_deref() {
                            Some("CLIENT") => only_in_side = Some(Side::Client),
                            Some("DEDICATED_SERVER" | "SERVER") => {
                                only_in_side = Some(Side::Server);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    if !is_mod_class {
        return None;
    }

    if let Some(dist) = neoforge_dist {
        return Some(dist);
    }

    if forge_client_only || only_in_side == Some(Side::Client) {
        return Some(Side::Client);
    }

    if forge_server_only || only_in_side == Some(Side::Server) {
        return Some(Side::Server);
    }

    Some(Side::Both)
}
