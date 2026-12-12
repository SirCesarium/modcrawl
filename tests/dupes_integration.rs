#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::{Command, Output};

use common::{FAKE_CLASS_BYTES, TempJar};
use serde_json::{Value, from_slice, json};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(args)
        .output()
        .expect("failed to run modcrawl")
}

fn path_of(jar: &TempJar) -> &str {
    jar.path().to_str().unwrap()
}

#[test]
fn corrupt_input_between_good_jars_keeps_the_good_duplicates() {
    let class_bytes = FAKE_CLASS_BYTES;
    let first = TempJar::from_entries(&[("com/example/Shared.class", class_bytes)]);
    let last = TempJar::from_entries(&[("com/example/Shared.class", class_bytes)]);
    let corrupt = TempJar::from_bytes(b"not a zip archive");

    let output = run(&[
        "dupes",
        "--json",
        path_of(&first),
        path_of(&corrupt),
        path_of(&last),
    ]);

    assert_eq!(output.status.code(), Some(1));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(path_of(&corrupt)),
        "the unreadable input must be reported: {stderr}"
    );

    let entries: Vec<Value> = from_slice(&output.stdout).expect("stdout is not valid JSON");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["classes"], json!(["com/example/Shared.class"]));

    let (file_a, file_b) = if path_of(&first) <= path_of(&last) {
        (path_of(&first), path_of(&last))
    } else {
        (path_of(&last), path_of(&first))
    };

    assert_eq!(entries[0]["file_a"], file_a);
    assert_eq!(entries[0]["file_b"], file_b);
}

fn changed_class() -> Vec<u8> {
    let mut bytes = FAKE_CLASS_BYTES.to_vec();
    bytes.push(0x7f);
    bytes
}

#[test]
fn count_separates_identical_copies() {
    let first = TempJar::from_entries(&[("com/example/Shared.class", FAKE_CLASS_BYTES)]);
    let second = TempJar::from_entries(&[("com/example/Shared.class", FAKE_CLASS_BYTES)]);

    let output = run(&["dupes", "--count", path_of(&first), path_of(&second)]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("1 duplicate class (0 with different bytes)"),
        "identical copies must not count as divergent: {stdout}"
    );
}

#[test]
fn divergent_copies_are_reported_without_all() {
    let changed = changed_class();
    let first = TempJar::from_entries(&[("com/example/Shared.class", FAKE_CLASS_BYTES)]);
    let second = TempJar::from_entries(&[("com/example/Shared.class", &changed)]);

    let output = run(&["dupes", path_of(&first), path_of(&second)]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("DUPLICATE CLASSES")
            && stdout.contains("1 shared")
            && stdout.contains("1 differ"),
        "the summary must count the divergent class: {stdout}"
    );
    assert!(stdout.contains("CONFLICT"), "{stdout}");
}

#[test]
fn identical_copies_need_all() {
    let first = TempJar::from_entries(&[("com/example/Shared.class", FAKE_CLASS_BYTES)]);
    let second = TempJar::from_entries(&[("com/example/Shared.class", FAKE_CLASS_BYTES)]);

    let output = run(&["dupes", path_of(&first), path_of(&second)]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("No divergent copies"),
        "identical copies must be hidden by default: {stderr}"
    );

    let with_all = run(&["dupes", "--all", path_of(&first), path_of(&second)]);
    assert_eq!(with_all.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&with_all.stdout);
    assert!(
        stdout.contains("IDENTICAL"),
        "--all must list identical copies: {stdout}"
    );
}

#[test]
fn json_marks_divergent_classes() {
    let changed = changed_class();
    let first = TempJar::from_entries(&[("com/example/Shared.class", FAKE_CLASS_BYTES)]);
    let second = TempJar::from_entries(&[("com/example/Shared.class", &changed)]);

    let output = run(&[
        "dupes",
        "--json",
        "--by-class",
        path_of(&first),
        path_of(&second),
    ]);

    let entries: Vec<Value> = from_slice(&output.stdout).expect("stdout is not valid JSON");
    assert_eq!(entries[0]["differs"], true);
}
