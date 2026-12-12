#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs::File;
use std::process::Command;

use modcrawl::{Error, ModMetadata, read_metadata, read_metadata_reader};
use serde_json::Value;

#[test]
fn test_metadata_fabric() {
    let jar = common::fabric_jar("test_fabric", "2.1.0");
    let meta = read_metadata(jar.path()).expect("failed to read Fabric metadata");
    match meta {
        ModMetadata::Fabric(m) => {
            assert_eq!(m.id, "test_fabric");
            assert_eq!(m.version, "2.1.0");
            assert_eq!(m.name.as_deref(), Some("Fabric Test Mod"));
            assert_eq!(m.license.as_deref(), Some("MIT"));
        }
        other => panic!("expected ModMetadata::Fabric, got {other:?}"),
    }

    let mut file = File::open(jar.path()).expect("failed to open jar");
    let meta_reader = read_metadata_reader(&mut file).expect("failed to read from reader");
    assert!(matches!(meta_reader, ModMetadata::Fabric(_)));
}

#[test]
fn test_metadata_quilt() {
    let jar = common::quilt_jar("test_quilt", "1.5.0");
    let meta = read_metadata(jar.path()).expect("failed to read Quilt metadata");
    match meta {
        ModMetadata::Quilt(m) => {
            assert_eq!(m.quilt_loader.id, "test_quilt");
            assert_eq!(m.quilt_loader.version.as_deref(), Some("1.5.0"));
            assert_eq!(
                m.quilt_loader.metadata.name.as_deref(),
                Some("Quilt Test Mod")
            );
        }
        other => panic!("expected ModMetadata::Quilt, got {other:?}"),
    }
}

#[test]
fn test_metadata_forge() {
    let jar = common::forge_jar("test_forge", "3.0.0");
    let meta = read_metadata(jar.path()).expect("failed to read Forge metadata");
    match meta {
        ModMetadata::Forge(m) => {
            assert_eq!(m.mods.len(), 1);
            assert_eq!(m.mods[0].mod_id, "test_forge");
            assert_eq!(m.mods[0].version.as_deref(), Some("3.0.0"));
        }
        other => panic!("expected ModMetadata::Forge, got {other:?}"),
    }
}

#[test]
fn test_metadata_neoforge() {
    let jar = common::neoforge_jar("test_neoforge", "4.0.0");
    let meta = read_metadata(jar.path()).expect("failed to read NeoForge metadata");
    match meta {
        ModMetadata::NeoForge(m) => {
            assert_eq!(m.mods.len(), 1);
            assert_eq!(m.mods[0].mod_id, "test_neoforge");
            assert_eq!(m.mods[0].version.as_deref(), Some("4.0.0"));
        }
        other => panic!("expected ModMetadata::NeoForge, got {other:?}"),
    }
}

#[test]
fn test_metadata_forge_legacy() {
    let jar = common::forge_legacy_jar("test_legacy", "1.12-1.0");
    let meta = read_metadata(jar.path()).expect("failed to read Forge legacy metadata");
    match meta {
        ModMetadata::ForgeLegacy(m) => {
            assert_eq!(m.len(), 1);
            assert_eq!(m[0].modid, "test_legacy");
            assert_eq!(m[0].version.as_deref(), Some("1.12-1.0"));
        }
        other => panic!("expected ModMetadata::ForgeLegacy, got {other:?}"),
    }
}

#[test]
fn test_metadata_bukkit() {
    let jar = common::bukkit_jar("TestBukkit", "1.2.3");
    let meta = read_metadata(jar.path()).expect("failed to read Bukkit metadata");
    match meta {
        ModMetadata::Bukkit(m) => {
            assert_eq!(m.name, "TestBukkit");
            assert_eq!(m.version, "1.2.3");
        }
        other => panic!("expected ModMetadata::Bukkit, got {other:?}"),
    }
}

#[test]
fn test_metadata_paper() {
    let jar = common::paper_jar("TestPaper", "2.3.4");
    let meta = read_metadata(jar.path()).expect("failed to read Paper metadata");
    match meta {
        ModMetadata::Paper(m) => {
            assert_eq!(m.name, "TestPaper");
            assert_eq!(m.version, "2.3.4");
        }
        other => panic!("expected ModMetadata::Paper, got {other:?}"),
    }
}

#[test]
fn test_metadata_velocity() {
    let jar = common::velocity_jar("test_velocity", "0.9.0");
    let meta = read_metadata(jar.path()).expect("failed to read Velocity metadata");
    match meta {
        ModMetadata::Velocity(m) => {
            assert_eq!(m.id, "test_velocity");
            assert_eq!(m.version.as_deref(), Some("0.9.0"));
        }
        other => panic!("expected ModMetadata::Velocity, got {other:?}"),
    }
}

#[test]
fn test_metadata_bungee() {
    let jar = common::bungee_jar("TestBungee", "1.0.1");
    let meta = read_metadata(jar.path()).expect("failed to read Bungee metadata");
    match meta {
        ModMetadata::Bungee(m) => {
            assert_eq!(m.name, "TestBungee");
            assert_eq!(m.version, "1.0.1");
        }
        other => panic!("expected ModMetadata::Bungee, got {other:?}"),
    }
}

#[test]
fn test_metadata_embedded_shell() {
    let jar = common::embedded_shell_fixture();
    let meta = read_metadata(jar.path()).expect("failed to read embedded shell metadata");
    match meta {
        ModMetadata::Fabric(m) => {
            assert_eq!(m.id, "embedded_mod");
            assert_eq!(m.version, "1.2.3");
        }
        other => panic!("expected ModMetadata::Fabric from embedded shell, got {other:?}"),
    }
}

#[test]
fn test_metadata_malformed_json_error() {
    let jar = common::TempJar::from_entries(&[(
        "fabric.mod.json",
        b"{ malformed json string without closing",
    )]);
    let err = read_metadata(jar.path()).expect_err("expected error on malformed json");
    assert!(
        matches!(
            err,
            modcrawl::Error::Json(_) | modcrawl::Error::UnsupportedMetadata(_)
        ),
        "expected Json or UnsupportedMetadata error, got {err:?}"
    );
}

#[test]
fn test_metadata_malformed_toml_error() {
    let jar = common::TempJar::from_entries(&[(
        "META-INF/mods.toml",
        b"modLoader = [unclosed toml array",
    )]);
    let err = read_metadata(jar.path()).expect_err("expected error on malformed toml");
    assert!(
        matches!(
            err,
            modcrawl::Error::Toml(_) | modcrawl::Error::UnsupportedMetadata(_)
        ),
        "expected Toml or UnsupportedMetadata error, got {err:?}"
    );
}

#[test]
fn test_metadata_missing_file_error() {
    let jar = common::TempJar::from_entries(&[("unrelated.txt", b"just a text file")]);
    let err = read_metadata(jar.path()).expect_err("expected error when metadata missing");
    assert!(
        matches!(err, modcrawl::Error::UnsupportedMetadata(_)),
        "expected UnsupportedMetadata error, got {err:?}"
    );
}

/// Verify that `ModMetadata` serializes as a flat object with a `"type"` field
/// rather than the serde default of external enum tagging.
#[test]
fn test_metadata_json_is_flat() {
    // Fabric: flat object with "type": "fabric" and top-level mod fields.
    let jar = common::fabric_jar("flat_test", "1.0.0");
    let meta = read_metadata(jar.path()).expect("failed to read Fabric metadata");
    let json: Value = serde_json::to_value(&meta).expect("serialization failed");
    let obj = json.as_object().expect("expected a JSON object");
    assert_eq!(
        obj.get("type").and_then(Value::as_str),
        Some("fabric"),
        "\"type\" field must be \"fabric\", got: {json}"
    );
    assert!(
        obj.contains_key("id"),
        "\"id\" must be a top-level field, got: {json}"
    );
    assert!(
        !obj.contains_key("Fabric"),
        "must not use external enum tagging, got: {json}"
    );

    // ForgeLegacy: flat object with "type": "forge_legacy" and "mods" array.
    let jar = common::forge_legacy_jar("flat_legacy", "1.12-1.0");
    let meta = read_metadata(jar.path()).expect("failed to read ForgeLegacy metadata");
    let json: Value = serde_json::to_value(&meta).expect("serialization failed");
    let obj = json.as_object().expect("expected a JSON object");
    assert_eq!(
        obj.get("type").and_then(Value::as_str),
        Some("forge_legacy"),
        "\"type\" field must be \"forge_legacy\", got: {json}"
    );
    assert!(
        obj.get("mods").and_then(Value::as_array).is_some(),
        "\"mods\" must be a top-level array, got: {json}"
    );
    assert!(
        !obj.contains_key("ForgeLegacy"),
        "must not use external enum tagging, got: {json}"
    );
}

/// Both commands must report the same loader id for the same JAR.
#[test]
fn test_loader_id_matches_between_commands() {
    let jars = [
        common::fabric_jar("match_fabric", "1.0.0"),
        common::quilt_jar("match_quilt", "1.0.0"),
        common::forge_jar("match_forge", "1.0.0"),
        common::neoforge_jar("match_neoforge", "1.0.0"),
        common::forge_legacy_jar("match_forge_legacy", "1.12-1.0"),
        common::bukkit_jar("MatchBukkit", "1.0.0"),
        common::paper_jar("MatchPaper", "1.0.0"),
        common::velocity_jar("matchvelocity", "1.0.0"),
        common::bungee_jar("MatchBungee", "1.0.0"),
    ];

    for jar in &jars {
        let path = jar.path().to_str().unwrap();
        let loader = run_json(&["loader", "--json", path]);
        let metadata = run_json(&["metadata", "--json", path]);

        assert_eq!(
            loader.get("type"),
            metadata.get("type"),
            "loader and metadata disagree for {path}"
        );
    }
}

/// Run `modcrawl` with `args` and parse its stdout as JSON.
fn run_json(args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(args)
        .output()
        .expect("failed to run modcrawl");

    assert!(output.status.success(), "modcrawl {args:?} failed");

    serde_json::from_slice(&output.stdout).expect("output is not valid JSON")
}

#[test]
fn malformed_fabric_metadata_fails_without_panicking() {
    let cases: &[(&str, &[u8])] = &[
        ("array instead of object", b"[]"),
        (
            "depends is a string",
            br#"{"schemaVersion":1,"id":"m","version":"1.0.0","depends":"nope"}"#,
        ),
        (
            "schemaVersion is a string",
            br#"{"schemaVersion":"one","id":"m","version":"1.0.0"}"#,
        ),
    ];

    for (name, bytes) in cases {
        let jar = common::TempJar::from_entries(&[("fabric.mod.json", *bytes)]);
        let result = read_metadata(jar.path());

        assert!(
            matches!(result, Err(Error::Json(_))),
            "{name} should be a JSON error, got {result:?}"
        );
    }
}

#[test]
fn non_utf8_metadata_fails_without_panicking() {
    let jar = common::TempJar::from_entries(&[("fabric.mod.json", b"\xff\xfe\x00")]);
    let result = read_metadata(jar.path());

    assert!(
        matches!(result, Err(Error::Io(_))),
        "non-UTF-8 metadata should be an I/O error, got {result:?}"
    );
}

#[test]
fn cli_groups_fields_and_separates_several_jars() {
    let one = common::fabric_jar("one", "1.0.0");
    let two = common::fabric_jar("two", "2.0.0");
    let output = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .arg("metadata")
        .arg(one.path())
        .arg(two.path())
        .output()
        .expect("failed to run modcrawl");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout is not utf-8");

    assert_eq!(stdout.matches("PROJECT").count(), 2, "{stdout}");
    assert_eq!(stdout.matches("LINKS").count(), 2, "{stdout}");
    assert_eq!(stdout.matches("DEPENDENCIES").count(), 2, "{stdout}");
    assert!(stdout.contains("SOURCES"), "{stdout}");
    assert_eq!(stdout.matches("required").count(), 4, "{stdout}");
    assert!(!stdout.contains("(2 required)"), "{stdout}");
    assert!(stdout.contains("─"), "{stdout}");
    assert!(stdout.contains("[ "), "{stdout}");
}

#[test]
fn cli_escapes_terminal_controls_but_json_keeps_the_data() {
    let metadata = serde_json::json!({
        "schemaVersion": 1,
        "id": "escape",
        "version": "1.0.0",
        "name": "before\u{1b}[2Jafter",
        "description": "line\u{1b}[31mred"
    })
    .to_string();
    let jar = common::TempJar::from_entries(&[("fabric.mod.json", metadata.as_bytes())]);

    let human = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .arg("metadata")
        .arg(jar.path())
        .output()
        .expect("failed to run modcrawl");
    assert!(
        human.status.success(),
        "{}",
        String::from_utf8_lossy(&human.stderr)
    );
    let stdout = String::from_utf8(human.stdout).expect("stdout is not utf-8");
    assert!(!stdout.contains('\u{1b}'), "{stdout}");
    assert!(stdout.contains('\u{FFFD}'), "{stdout}");

    let json = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(["metadata", "--json"])
        .arg(jar.path())
        .output()
        .expect("failed to run modcrawl");
    assert!(json.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("stdout is not valid JSON");
    assert_eq!(value["name"], "before\u{1b}[2Jafter");
    assert_eq!(value["description"], "line\u{1b}[31mred");
}

#[test]
fn oversized_metadata_is_an_input_error_not_a_usage_error() {
    let mut state = 0x1234_5678_u64;
    let mut padding = String::with_capacity(10 * 1024 * 1024);
    for _ in 0..10 * 1024 * 1024 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        padding.push(char::from(
            b'a' + u8::try_from((state >> 33) % 26).expect("fits"),
        ));
    }
    let metadata = format!(
        r#"{{"schemaVersion":1,"id":"large","version":"1.0.0","description":"{padding}"}}"#
    );
    let jar = common::TempJar::from_entries(&[("fabric.mod.json", metadata.as_bytes())]);

    let result = read_metadata(jar.path());
    assert!(
        matches!(result, Err(Error::Io(_))),
        "oversized metadata should be an I/O error, got {result:?}"
    );

    let output = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .arg("metadata")
        .arg(jar.path())
        .output()
        .expect("failed to run modcrawl");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("exceeds maximum size"), "{stderr}");
}
