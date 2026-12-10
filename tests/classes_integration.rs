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
fn failures_are_reported_in_input_order_and_good_jars_still_render() {
    let first = common::TempJar::from_bytes(b"not a zip archive");
    let good = common::demo_class_jar();
    let last = common::TempJar::from_bytes(b"still not a zip archive");

    let output = run(&[
        "classes",
        "--json",
        path_of(&first),
        path_of(&good),
        path_of(&last),
    ]);

    assert_eq!(output.status.code(), Some(1));

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("com/example/DemoClass.class"),
        "the readable jar must still be listed: {stdout}"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first_at = stderr
        .find(path_of(&first))
        .unwrap_or_else(|| panic!("first input not reported: {stderr}"));
    let last_at = stderr
        .find(path_of(&last))
        .unwrap_or_else(|| panic!("last input not reported: {stderr}"));

    assert!(
        first_at < last_at,
        "errors are not in input order: {stderr}"
    );
}

#[test]
fn an_unreadable_embedded_jar_is_skipped() {
    let class_bytes = common::demo_class_bytes();
    let jar = common::TempJar::from_entries(&[
        ("com/example/DemoClass.class", class_bytes.as_slice()),
        ("META-INF/jarjar/broken.jar", b"not a zip archive"),
    ]);

    let output = run(&["classes", "--json", path_of(&jar)]);

    assert!(
        output.status.success(),
        "a broken embedded jar must not fail the outer scan: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let entries: Vec<Value> =
        serde_json::from_slice(&output.stdout).expect("stdout is not valid JSON");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["name"], "com/example/DemoClass.class");
}
