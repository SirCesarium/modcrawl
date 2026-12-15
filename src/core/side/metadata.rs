//! Side declared by the loader metadata alone.

use serde_json::Value;

use super::Side;
use super::entrypoint::{entrypoint_has_body, entrypoint_side, entrypoint_side_from_keys};
use crate::core::loaders::fabric::metadata::FabricModMetadata;
use crate::core::loaders::forge::metadata::{ModsTomlDependency, ModsTomlMetadata};
use crate::core::loaders::quilt::metadata::QuiltModMetadata;
use crate::core::metadata::ModMetadata;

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
pub(super) fn fabric_side(m: &FabricModMetadata) -> Side {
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
pub(super) fn quilt_side(m: &QuiltModMetadata) -> Side {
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::core::loaders::{bukkit, bungee, forge_legacy, paper, velocity};
    use crate::core::side::testing::{fabric, fabric_with_environment, forge, neoforge, quilt};

    const MODS: &str = r#"
[[mods]]
modId = "example"
version = "1.0.0"
"#;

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
