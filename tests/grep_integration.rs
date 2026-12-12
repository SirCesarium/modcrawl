#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::Command;

/// Run `modcrawl grep` with `args` and return its stdout.
fn grep(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .arg("grep")
        .args(args)
        .output()
        .expect("failed to run modcrawl");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("stdout is not utf-8")
}

/// The path of the demo JAR, for as long as `jar` is alive.
fn path_of(jar: &common::TempJar) -> &str {
    jar.path().to_str().unwrap()
}

#[test]
fn each_match_is_one_row_in_a_flat_table() {
    let jar = common::demo_class_jar();
    let stdout = grep(&["Test", path_of(&jar)]);

    assert_eq!(stdout.matches("example/DemoClass.class").count(), 2);
    assert!(stdout.contains("CONSTANT POOL"));
    assert!(stdout.contains("TAG"));
    assert!(stdout.contains("VALUE"));
    assert!(stdout.contains("Utf8"));
    assert!(stdout.contains("Class"));
}

#[test]
fn limit_caps_matches_per_jar() {
    let jar = common::demo_class_jar();
    let stdout = grep(&["Test", path_of(&jar), "--limit", "1"]);

    assert_eq!(
        stdout.matches("example/DemoClass.class").count(),
        1,
        "{stdout}"
    );
    assert!(stdout.contains("1 match hidden"), "got {stdout:?}");

    let stdout = grep(&["Test", path_of(&jar), "--limit", "0"]);
    assert!(!stdout.contains("example/DemoClass.class"), "{stdout}");
    assert!(stdout.contains("2 matches hidden"), "got {stdout:?}");
}

#[test]
fn json_keeps_every_match_despite_limit() {
    let jar = common::demo_class_jar();
    let stdout = grep(&["Test", path_of(&jar), "--json", "--limit", "1"]);

    let matches: serde_json::Value =
        serde_json::from_str(&stdout).expect("output is not valid JSON");
    assert_eq!(matches.as_array().unwrap().len(), 2);
}
