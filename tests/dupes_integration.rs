#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(args)
        .output()
        .expect("failed to run modcrawl")
}

fn path_of(jar: &common::TempJar) -> &str {
    jar.path().to_str().unwrap()
}

#[test]
fn corrupt_input_between_good_jars_keeps_the_good_duplicates() {
    let class_bytes = common::FAKE_CLASS_BYTES;
    let first = common::TempJar::from_entries(&[("com/example/Shared.class", class_bytes)]);
    let last = common::TempJar::from_entries(&[("com/example/Shared.class", class_bytes)]);
    let corrupt = common::TempJar::from_bytes(b"not a zip archive");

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

    let entries: Vec<Value> =
        serde_json::from_slice(&output.stdout).expect("stdout is not valid JSON");
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0]["classes"],
        serde_json::json!(["com/example/Shared.class"])
    );

    let (file_a, file_b) = if path_of(&first) <= path_of(&last) {
        (path_of(&first), path_of(&last))
    } else {
        (path_of(&last), path_of(&first))
    };

    assert_eq!(entries[0]["file_a"], file_a);
    assert_eq!(entries[0]["file_b"], file_b);
}
