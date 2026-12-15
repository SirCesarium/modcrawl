//! Side inferred from the entrypoints a Fabric or Quilt mod declares.

use std::collections::BTreeMap;

use serde_json::Value;

use super::Side;
use crate::core::metadata::ModMetadata;

/// Infer a side from Fabric-style entrypoint keys.
///
/// Returns `Side::Unknown` when the map is empty or contains only unrecognised
/// keys so the caller can proceed to the next fallback.
pub(super) fn entrypoint_side(map: &BTreeMap<String, Value>) -> Side {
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
pub(super) fn entrypoint_has_body(value: &Value) -> bool {
    match value {
        Value::Array(items) => !items.is_empty(),
        Value::Null => false,
        _ => true,
    }
}

pub(super) fn entrypoint_side_from_keys<'a>(keys: impl Iterator<Item = &'a str>) -> Side {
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

/// Entrypoint keys whose initialiser runs on both sides.
fn is_both_sides_entrypoint(key: &str) -> bool {
    matches!(
        key.strip_prefix("minecraft:").unwrap_or(key),
        "main" | "init" | "preLaunch" | "server" | "server_init" | "dedicated_server"
    )
}

/// Whether the mod declares only non-empty client entrypoints.
///
/// This is narrower than [`entrypoint_side`]: it demands a client entrypoint,
/// rejects any recognised entrypoint that runs elsewhere, and treats
/// third-party hook keys (`modmenu`, `emi`, …) as neutral, matching
/// [`entrypoint_side_from_keys`]. Metadata for other loaders never qualifies.
pub(super) fn entrypoints_are_client_only(metadata: &ModMetadata) -> bool {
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

/// Whether the mod declares an entrypoint that runs on both sides.
pub(super) fn initialises_on_both_sides(metadata: &ModMetadata) -> bool {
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
