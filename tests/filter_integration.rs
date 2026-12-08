#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs::remove_file;
use std::path::Path;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(args)
        .output()
        .expect("failed to run modcrawl")
}

fn run_ok(args: &[&str]) -> Output {
    let output = run(args);

    assert!(
        output.status.success(),
        "modcrawl {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    output
}

fn path_of(jar: &common::TempJar) -> &str {
    jar.path().to_str().unwrap()
}

fn client_fabric_jar() -> common::TempJar {
    const MANIFEST: &[u8] =
        br#"{"schemaVersion":1,"id":"client_mod","version":"1.0.0","environment":"client"}"#;

    common::TempJar::from_entries(&[("fabric.mod.json", MANIFEST)])
}

#[test]
fn json_reports_loader_and_side_for_every_jar() {
    let fabric = common::fabric_jar("filter_json_fabric", "1.0.0");
    let forge = common::forge_jar("filter_json_forge", "1.0.0");

    let output = run_ok(&["filter", "--json", path_of(&fabric), path_of(&forge)]);
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("output is not valid JSON");
    let entries = value.as_array().expect("filter JSON is always an array");

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["type"], "fabric");
    assert_eq!(entries[0]["side"], "both");
    assert_eq!(entries[1]["type"], "forge");
    assert_eq!(entries[1]["side"], "both");
}

#[test]
fn loader_and_side_combine_with_and() {
    let client = client_fabric_jar();
    let both = common::fabric_jar("filter_both_fabric", "1.0.0");
    let forge = common::forge_jar("filter_forge", "1.0.0");

    let output = run_ok(&[
        "filter",
        "--json",
        "--loader",
        "fabric",
        "--side",
        "client",
        path_of(&client),
        path_of(&both),
        path_of(&forge),
    ]);
    let entries: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("output is not valid JSON");
    let entries = entries.as_array().expect("filter JSON is always an array");

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["file"], path_of(&client));
    assert_eq!(entries[0]["type"], "fabric");
    assert_eq!(entries[0]["side"], "client");
}

#[test]
fn values_within_one_flag_are_ored() {
    let fabric = client_fabric_jar();
    let forge = common::forge_jar("filter_ored_forge", "1.0.0");

    let output = run_ok(&[
        "filter",
        "--json",
        "--loader",
        "fabric",
        "--loader",
        "forge",
        path_of(&fabric),
        path_of(&forge),
    ]);
    let entries: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("output is not valid JSON");

    assert_eq!(
        entries.as_array().expect("filter JSON is an array").len(),
        2
    );
}

#[test]
fn no_match_is_not_an_error() {
    let jar = common::fabric_jar("filter_no_match", "1.0.0");

    let output = run_ok(&["filter", "--json", "--loader", "bukkit", path_of(&jar)]);
    let entries: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("output is not valid JSON");
    assert_eq!(entries, serde_json::json!([]));

    let output = run_ok(&["filter", "--paths", "--loader", "bukkit", path_of(&jar)]);
    assert_eq!(output.stdout.len(), 0);
}

#[test]
fn paths_prints_one_path_per_line() {
    let fabric = common::fabric_jar("filter_paths_a", "1.0.0");
    let forge = common::forge_jar("filter_paths_b", "1.0.0");

    let output = run_ok(&[
        "filter",
        "--paths",
        "--loader",
        "forge",
        path_of(&fabric),
        path_of(&forge),
    ]);
    let text = String::from_utf8(output.stdout).expect("stdout is utf-8");

    assert_eq!(text, format!("{}\n", path_of(&forge)));
}

#[test]
fn print0_terminates_paths_with_nul() {
    let jar = common::fabric_jar("filter_print0", "1.0.0");

    let output = run_ok(&["filter", "--print0", path_of(&jar)]);
    let mut expected = path_of(&jar).as_bytes().to_vec();
    expected.push(0);

    assert_eq!(output.stdout, expected);
}

#[cfg(unix)]
#[test]
fn exec_replaces_every_placeholder() {
    let jar = common::fabric_jar("filter_exec", "1.0.0");
    let renamed = format!("{}.disabled", path_of(&jar));

    let output = run_ok(&[
        "filter",
        "--loader",
        "fabric",
        path_of(&jar),
        "--exec",
        "mv",
        "--",
        "{}",
        "{}.disabled",
    ]);

    assert!(output.status.success());
    assert!(!jar.path().exists(), "the source path was not moved");
    assert!(
        Path::new(&renamed).exists(),
        "the destination path was not created"
    );

    remove_file(renamed).expect("failed to remove the moved jar");
}

#[test]
fn invalid_jar_fails_the_run() {
    let jar = common::TempJar::from_bytes(b"not a zip archive");

    let output = run(&["filter", "--json", path_of(&jar)]);

    assert_eq!(output.status.code(), Some(1));
    assert!(!output.stderr.is_empty(), "expected an error on stderr");
}
