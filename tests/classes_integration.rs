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

/// A JAR with `count` valid classes named `com/example/Class00.class` onward.
fn classes_jar(count: usize) -> common::TempJar {
    let class = common::demo_class_bytes();
    let names: Vec<String> = (0..count)
        .map(|index| format!("com/example/Class{index:02}.class"))
        .collect();
    let entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), class.as_slice()))
        .collect();

    common::TempJar::from_entries(&entries)
}

#[test]
fn pagination_splits_a_long_class_list() {
    let jar = classes_jar(21);

    let first = run(&["classes", path_of(&jar), "--per-page", "20"]);
    assert!(first.status.success());
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert!(stdout.contains("Page 1/2"), "{stdout}");
    assert!(stdout.contains("1-20 of 21 classes"), "{stdout}");
    assert!(stdout.contains("com/example/Class00.class"), "{stdout}");
    assert!(!stdout.contains("com/example/Class20.class"), "{stdout}");
    assert!(stdout.contains("next: --page 2"), "{stdout}");

    let second = run(&["classes", path_of(&jar), "--page", "2"]);
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert!(stdout.contains("Page 2/2"), "{stdout}");
    assert!(stdout.contains("21-21 of 21 classes"), "{stdout}");
    assert!(stdout.contains("com/example/Class20.class"), "{stdout}");
    assert!(!stdout.contains("com/example/Class00.class"), "{stdout}");
    assert!(stdout.contains("prev: --page 1"), "{stdout}");
}

#[test]
fn a_rule_separates_jar_blocks_but_never_starts_the_output() {
    let first = classes_jar(2);
    let second = classes_jar(2);

    let output = run(&["classes", path_of(&first), path_of(&second)]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.starts_with("[ "), "{stdout}");
    assert_eq!(
        stdout.lines().filter(|line| line.starts_with('─')).count(),
        1,
        "{stdout}"
    );

    let output = run(&[
        "classes",
        path_of(&first),
        path_of(&second),
        "--per-page",
        "2",
        "--page",
        "2",
    ]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.starts_with("[ "), "{stdout}");
    assert!(
        !stdout.lines().any(|line| line.starts_with('─')),
        "a page that starts a block needs no leading rule: {stdout}"
    );
}

#[test]
fn an_empty_jar_says_no_classes_were_found() {
    let jar = common::TempJar::from_entries(&[]);

    let output = run(&["classes", path_of(&jar)]);
    assert!(output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("No classes found."), "{stderr}");
}

#[test]
fn no_paging_prints_the_whole_list() {
    let jar = classes_jar(21);
    let output = run(&["classes", path_of(&jar), "--no-paging"]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(!stdout.contains("Page "), "{stdout}");
    assert!(stdout.contains("com/example/Class00.class"), "{stdout}");
    assert!(stdout.contains("com/example/Class20.class"), "{stdout}");
}

#[test]
fn match_filters_text_and_json_by_class_path() {
    let jar = classes_jar(21);

    let text = run(&["classes", path_of(&jar), "--match", "Class1"]);
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("10 of 21"), "{stdout}");
    assert!(stdout.contains("com/example/Class10.class"), "{stdout}");
    assert!(!stdout.contains("com/example/Class00.class"), "{stdout}");
    assert!(!stdout.contains("Page "), "{stdout}");

    let json = run(&[
        "classes",
        "--json",
        path_of(&jar),
        "--match",
        "Class1",
        "--match",
        "Class02",
    ]);
    let entries: Vec<Value> =
        serde_json::from_slice(&json.stdout).expect("stdout is not valid JSON");
    assert_eq!(entries.len(), 11);
    assert!(
        entries.iter().all(|entry| {
            let name = entry["name"].as_str().unwrap_or_default();
            name.contains("Class1") || name.contains("Class02")
        }),
        "{entries:?}"
    );
}

#[test]
fn a_filter_that_matches_nothing_reports_it_without_failing() {
    let jar = classes_jar(2);
    let output = run(&["classes", path_of(&jar), "--match", "DoesNotExist"]);

    assert!(output.status.success());
    assert_eq!(output.stdout, Vec::<u8>::new());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("No classes match the filter."), "{stderr}");
}
