#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(args)
        .output()
        .expect("failed to run modcrawl")
}

fn paths_of(jars: &[common::TempJar]) -> Vec<String> {
    jars.iter()
        .map(|jar| jar.path().to_str().unwrap().to_string())
        .collect()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn metadata_pages_by_jar_report() {
    let jars: Vec<_> = (0..5)
        .map(|index| common::fabric_jar(&format!("mod{index}"), "1.0.0"))
        .collect();
    let paths = paths_of(&jars);

    let mut args = vec!["metadata", "--per-page", "4"];
    args.extend(paths.iter().map(String::as_str));

    let first = run(&args);
    assert_success(&first);
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert_eq!(stdout.matches("PROJECT").count(), 4, "{stdout}");
    assert!(stdout.starts_with("[ "), "{stdout}");
    assert_eq!(
        stdout.lines().filter(|line| line.starts_with('─')).count(),
        3,
        "{stdout}"
    );
    assert!(stdout.contains("Page 1/2"), "{stdout}");
    assert!(stdout.contains("1-4 of 5 JARs"), "{stdout}");
    assert!(stdout.contains("next: --page 2"), "{stdout}");

    let mut args = vec!["metadata", "--page", "2"];
    args.extend(paths.iter().map(String::as_str));

    let second = run(&args);
    assert_success(&second);
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert_eq!(stdout.matches("PROJECT").count(), 1, "{stdout}");
    assert!(stdout.starts_with("[ "), "{stdout}");
    assert!(
        !stdout.lines().any(|line| line.starts_with('─')),
        "{stdout}"
    );
    assert!(stdout.contains("Page 2/2"), "{stdout}");
    assert!(stdout.contains("5-5 of 5 JARs"), "{stdout}");
    assert!(stdout.contains("prev: --page 1"), "{stdout}");
}

#[test]
fn dep_pages_by_jar_report() {
    let jars: Vec<_> = (0..9)
        .map(|index| common::fabric_jar(&format!("mod{index}"), "1.0.0"))
        .collect();
    let paths = paths_of(&jars);

    let mut args = vec!["dep", "--per-page", "8"];
    args.extend(paths.iter().map(String::as_str));

    let first = run(&args);
    assert_success(&first);
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert_eq!(stdout.matches("DEPENDENCIES").count(), 8, "{stdout}");
    assert!(stdout.starts_with("[ "), "{stdout}");
    assert_eq!(
        stdout.lines().filter(|line| line.starts_with('─')).count(),
        7,
        "{stdout}"
    );
    assert!(stdout.contains("Page 1/2"), "{stdout}");
    assert!(stdout.contains("1-8 of 9 JARs"), "{stdout}");
    assert!(stdout.contains("next: --page 2"), "{stdout}");

    let mut args = vec!["dep", "--page", "2"];
    args.extend(paths.iter().map(String::as_str));

    let second = run(&args);
    assert_success(&second);
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert_eq!(stdout.matches("DEPENDENCIES").count(), 1, "{stdout}");
    assert!(stdout.contains("Page 2/2"), "{stdout}");
    assert!(stdout.contains("9-9 of 9 JARs"), "{stdout}");
}

#[test]
fn mixins_page_a_long_target_list() {
    let classes: Vec<Vec<u8>> = (0..26)
        .map(|index| {
            common::mixin_class_bytes(
                &format!("com/example/mixin/Mixin{index:02}"),
                &format!("net/minecraft/Target{index:02}"),
            )
        })
        .collect();
    let names: Vec<String> = (0..26)
        .map(|index| format!("com/example/mixin/Mixin{index:02}.class"))
        .collect();
    let entries: Vec<(&str, &[u8])> = names
        .iter()
        .zip(&classes)
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    let jar = common::TempJar::from_entries(&entries);
    let path = jar.path().to_str().unwrap();

    let first = run(&["mixins", path, "--per-page", "25"]);
    assert_success(&first);
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert!(stdout.contains("Page 1/2"), "{stdout}");
    assert!(stdout.contains("1-25 of 26 mixins"), "{stdout}");
    assert!(stdout.contains("Mixin00"), "{stdout}");
    assert!(!stdout.contains("Mixin25"), "{stdout}");

    let second = run(&["mixins", path, "--page", "2"]);
    assert_success(&second);
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert!(stdout.contains("Page 2/2"), "{stdout}");
    assert!(stdout.contains("26-26 of 26 mixins"), "{stdout}");
    assert!(stdout.contains("Mixin25"), "{stdout}");
    assert!(!stdout.contains("Mixin00"), "{stdout}");
}

#[test]
fn dupes_page_a_long_class_list() {
    let names: Vec<String> = (0..26)
        .map(|index| format!("com/example/Shared{index:02}.class"))
        .collect();
    let entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), common::FAKE_CLASS_BYTES))
        .collect();
    let first = common::TempJar::from_entries(&entries);
    let second = common::TempJar::from_entries(&entries);
    let first_path = first.path().to_str().unwrap();
    let second_path = second.path().to_str().unwrap();

    let output = run(&[
        "dupes",
        "--by-class",
        "--all",
        "--per-page",
        "25",
        first_path,
        second_path,
    ]);
    assert_success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Page 1/2"), "{stdout}");
    assert!(stdout.contains("1-25 of 26 classes"), "{stdout}");
    assert!(stdout.contains("Shared00.class"), "{stdout}");
    assert!(!stdout.contains("Shared25.class"), "{stdout}");

    let output = run(&[
        "dupes",
        "--by-class",
        "--all",
        "--page",
        "2",
        first_path,
        second_path,
    ]);
    assert_success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Page 2/2"), "{stdout}");
    assert!(stdout.contains("26-26 of 26 classes"), "{stdout}");
    assert!(stdout.contains("Shared25.class"), "{stdout}");
}

#[test]
fn pipes_get_every_row_unless_paging_is_requested() {
    let class = common::demo_class_bytes();
    let names: Vec<String> = (0..25)
        .map(|index| format!("com/example/Class{index:02}.class"))
        .collect();
    let entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), class.as_slice()))
        .collect();
    let jar = common::TempJar::from_entries(&entries);
    let path = jar.path().to_str().unwrap();

    let output = run(&["classes", path]);
    assert_success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("Page "), "{stdout}");
    assert!(stdout.contains("Class24.class"), "{stdout}");

    let output = run(&["classes", path, "--per-page", "20"]);
    assert_success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Page 1/2"), "{stdout}");
    assert!(!stdout.contains("Class24.class"), "{stdout}");

    let output = run(&[
        "classes",
        path,
        "--per-page",
        "20",
        "--page",
        "2",
        "--no-paging",
    ]);
    assert_success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("Page "), "{stdout}");
    assert!(stdout.contains("Class24.class"), "{stdout}");
}

#[test]
fn mixins_shows_full_jar_paths_in_a_multi_jar_run() {
    let first_bytes = common::mixin_class_bytes("com/example/mixin/First", "net/minecraft/First");
    let second_bytes =
        common::mixin_class_bytes("com/example/mixin/Second", "net/minecraft/Second");
    let first =
        common::TempJar::from_entries(&[("com/example/mixin/First.class", first_bytes.as_slice())]);
    let second = common::TempJar::from_entries(&[(
        "com/example/mixin/Second.class",
        second_bytes.as_slice(),
    )]);
    let first_path = first.path().to_str().unwrap();
    let second_path = second.path().to_str().unwrap();

    let output = run(&["mixins", first_path, second_path]);
    assert_success(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains(first_path), "{stdout}");
    assert!(stdout.contains(second_path), "{stdout}");
}
