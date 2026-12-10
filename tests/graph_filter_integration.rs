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

fn json(args: &[&str]) -> Vec<Value> {
    let output = run_ok(args);

    let value: Value = serde_json::from_slice(&output.stdout).expect("output is not valid JSON");

    value.as_array().expect("output is a JSON array").clone()
}

fn files(entries: &[Value]) -> Vec<&str> {
    entries
        .iter()
        .map(|entry| entry["file"].as_str().expect("file is a string"))
        .collect()
}

fn fabric_mod(id: &str, depends: &str, authors: &str, extra: &str) -> common::TempJar {
    let manifest = format!(
        r#"{{"schemaVersion":1,"id":"{id}","version":"1.0.0","name":"{id}","authors":{authors},"depends":{{{depends}}}{extra}}}"#
    );

    common::TempJar::from_entries(&[("fabric.mod.json", manifest.as_bytes())])
}

fn fabric_with_entries(id: &str, extra: &[(&str, &[u8])]) -> common::TempJar {
    let manifest = format!(r#"{{"schemaVersion":1,"id":"{id}","version":"1.0.0"}}"#);

    let mut entries: Vec<(&str, &[u8])> = vec![("fabric.mod.json", manifest.as_bytes())];
    entries.extend_from_slice(extra);

    common::TempJar::from_entries(&entries)
}

#[test]
fn id_and_author_filters_report_their_reason() {
    let jar = fabric_mod("alpha", "", r#"["Alice"]"#, r#","provides":["alias"]"#);

    let entries = json(&["filter", "--json", "--id", "alpha", path_of(&jar)]);
    assert_eq!(files(&entries), [path_of(&jar)]);
    assert_eq!(entries[0]["ids"], serde_json::json!(["alpha"]));
    assert_eq!(
        entries[0]["matches"],
        serde_json::json!([{"kind": "id", "value": "alpha"}])
    );

    let aliases = json(&["filter", "--json", "--id", "alias", path_of(&jar)]);
    assert!(aliases.is_empty(), "--id must not follow provides aliases");

    let authors = json(&["filter", "--json", "--author", "ali", path_of(&jar)]);
    assert_eq!(authors.len(), 1);
    assert_eq!(
        authors[0]["matches"],
        serde_json::json!([{"kind": "author", "value": "Alice"}])
    );
}

#[test]
fn entry_glob_searches_the_outer_archive() {
    let class_bytes = common::demo_class_bytes();
    let jar = fabric_with_entries(
        "glob_mod",
        &[("com/example/DemoClass.class", class_bytes.as_slice())],
    );

    let entries = json(&["filter", "--json", "--entry", "com/*", path_of(&jar)]);
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0]["matches"],
        serde_json::json!([{"kind": "entry", "value": "com/*"}])
    );

    let none = json(&[
        "filter",
        "--json",
        "--entry",
        "*.mixins.json",
        path_of(&jar),
    ]);
    assert_eq!(none.len(), 0);
}

#[test]
fn dependency_predicates_walk_the_chain() {
    let a = fabric_mod("alpha", r#""beta":"*""#, r#"["Alice"]"#, "");
    let b = fabric_mod("beta", r#""gamma":"*""#, r#"["Alice"]"#, "");
    let c = fabric_mod("gamma", "", r#"["Alice"]"#, "");

    let paths = [path_of(&a), path_of(&b), path_of(&c)];

    let direct = json(&[
        "filter",
        "--json",
        "--depends-on",
        "beta",
        paths[0],
        paths[1],
        paths[2],
    ]);
    assert_eq!(files(&direct), [paths[0]]);

    let transitive = json(&[
        "filter",
        "--json",
        "--depends-on",
        "gamma",
        "--transitive",
        paths[0],
        paths[1],
        paths[2],
    ]);
    assert_eq!(files(&transitive), [paths[0], paths[1]]);

    let dependencies = json(&[
        "filter",
        "--json",
        "--dependency-of",
        "alpha",
        "--transitive",
        paths[0],
        paths[1],
        paths[2],
    ]);
    assert_eq!(files(&dependencies), [paths[1], paths[2]]);
}

#[test]
fn orphans_include_the_target_only_when_requested() {
    let a = fabric_mod("alpha", r#""beta":"*""#, r#"["Alice"]"#, "");
    let b = fabric_mod("beta", r#""gamma":"*""#, r#"["Alice"]"#, "");
    let c = fabric_mod("gamma", "", r#"["Alice"]"#, "");

    let paths = [path_of(&a), path_of(&b), path_of(&c)];

    let orphans = json(&[
        "filter",
        "--json",
        "--orphans-of",
        "alpha",
        paths[0],
        paths[1],
        paths[2],
    ]);
    assert_eq!(files(&orphans), [paths[1], paths[2]]);

    let with_target = json(&[
        "filter",
        "--json",
        "--orphans-of",
        "alpha",
        "--include-target",
        paths[0],
        paths[1],
        paths[2],
    ]);
    assert_eq!(files(&with_target), [paths[0], paths[1], paths[2]]);
}

#[test]
fn missing_dependencies_select_the_declaring_jar() {
    let missing = fabric_mod("alpha", r#""absent":"*""#, r#"["Alice"]"#, "");
    let standalone = fabric_mod("beta", "", r#"["Alice"]"#, "");

    let entries = json(&[
        "filter",
        "--json",
        "--missing-deps",
        path_of(&missing),
        path_of(&standalone),
    ]);

    assert_eq!(files(&entries), [path_of(&missing)]);
    assert_eq!(
        entries[0]["matches"],
        serde_json::json!([{"kind": "missing_dep", "value": "absent"}])
    );
}

#[test]
fn incompatible_selects_both_sides() {
    let declaring = fabric_mod("alpha", "", r#"["Alice"]"#, r#","breaks":{"beta":"*"}"#);
    let target = fabric_mod("beta", "", r#"["Alice"]"#, "");

    let entries = json(&[
        "filter",
        "--json",
        "--incompatible",
        path_of(&declaring),
        path_of(&target),
    ]);

    assert_eq!(files(&entries), [path_of(&declaring), path_of(&target)]);
}

#[test]
fn duplicate_id_selects_every_declarer() {
    let first = fabric_mod("shared", "", r#"["Alice"]"#, "");
    let second = fabric_mod("shared", "", r#"["Bob"]"#, "");

    let entries = json(&[
        "filter",
        "--json",
        "--duplicate-id",
        path_of(&first),
        path_of(&second),
    ]);

    assert_eq!(files(&entries), [path_of(&first), path_of(&second)]);
}

#[test]
fn feature_flags_select_matching_archives() {
    let mixins = fabric_with_entries("mixins_mod", &[("test.mixins.json", b"{}")]);

    let nested = common::build_jar(&[("inner.txt", b"inner")]);
    let jij = fabric_with_entries("jij_mod", &[("META-INF/jars/inner.jar", &nested)]);

    let datapack = fabric_with_entries("datapack_mod", &[("data/test/thing.json", b"{}")]);
    let resourcepack =
        fabric_with_entries("resourcepack_mod", &[("assets/test/thing.json", b"{}")]);

    let paths = [
        path_of(&mixins),
        path_of(&jij),
        path_of(&datapack),
        path_of(&resourcepack),
    ];

    let cases = [
        ("--has-mixins", paths[0]),
        ("--has-jij", paths[1]),
        ("--has-datapack", paths[2]),
        ("--has-resourcepack", paths[3]),
    ];

    for (flag, expected) in cases {
        let entries = json(&[
            "filter", "--json", flag, paths[0], paths[1], paths[2], paths[3],
        ]);
        assert_eq!(files(&entries), [expected], "flag {flag}");
    }
}

#[test]
fn mixin_overlap_selects_jars_sharing_a_target() {
    let target = "net/minecraft/client/Minecraft";
    let class_a = common::mixin_class_bytes("com/example/MixA", target);
    let class_b = common::mixin_class_bytes("com/example/MixB", target);

    let jar_a = fabric_with_entries("mixin_a", &[("com/example/MixA.class", &class_a)]);
    let jar_b = fabric_with_entries("mixin_b", &[("com/example/MixB.class", &class_b)]);
    let alone = fabric_with_entries("mixin_c", &[]);

    let entries = json(&[
        "filter",
        "--json",
        "--mixin-overlap",
        path_of(&jar_a),
        path_of(&jar_b),
        path_of(&alone),
    ]);

    assert_eq!(files(&entries), [path_of(&jar_a), path_of(&jar_b)]);
}

#[test]
fn mixins_overlaps_pairs_groups_by_jar_pair() {
    let target = "net/minecraft/client/Minecraft";
    let class_a = common::mixin_class_bytes("com/example/MixA", target);
    let class_b = common::mixin_class_bytes("com/example/MixB", target);

    let jar_a = fabric_with_entries("pair_a", &[("com/example/MixA.class", &class_a)]);
    let jar_b = fabric_with_entries("pair_b", &[("com/example/MixB.class", &class_b)]);

    let entries = json(&[
        "mixins",
        "--json",
        "--overlaps",
        "--pairs",
        path_of(&jar_a),
        path_of(&jar_b),
    ]);

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["jar_a"], path_of(&jar_a));
    assert_eq!(entries[0]["jar_b"], path_of(&jar_b));
    assert_eq!(entries[0]["shared_targets"], serde_json::json!([target]));
}

#[test]
fn missing_input_keeps_mixin_overlap_labels_aligned() {
    let target = "net/minecraft/client/Minecraft";
    let class_a = common::mixin_class_bytes("com/example/MixA", target);
    let class_b = common::mixin_class_bytes("com/example/MixB", target);

    let first = fabric_with_entries("mixin_first", &[("com/example/MixA.class", &class_a)]);
    let last = fabric_with_entries("mixin_last", &[("com/example/MixB.class", &class_b)]);
    let missing = common::TempJar::from_bytes(b"not a zip archive");

    let output = run(&[
        "filter",
        "--json",
        "--mixin-overlap",
        path_of(&first),
        path_of(&missing),
        path_of(&last),
    ]);

    assert_eq!(output.status.code(), Some(1));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(path_of(&missing)),
        "the unreadable input must be reported: {stderr}"
    );

    let entries: Vec<Value> =
        serde_json::from_slice(&output.stdout).expect("stdout is not valid JSON");
    assert_eq!(files(&entries), [path_of(&first), path_of(&last)]);

    for entry in &entries {
        assert_eq!(
            entry["matches"],
            serde_json::json!([{"kind": "mixin_overlap", "value": target}])
        );
    }
}

#[test]
fn mixins_conflicts_reports_shared_injection_methods() {
    let target = "net/minecraft/client/Minecraft";
    let class_a = common::mixin_injection_class_bytes("com/example/MixA", target, "tick", "HEAD");
    let class_b = common::mixin_injection_class_bytes("com/example/MixB", target, "tick", "TAIL");

    let jar_a = fabric_with_entries("conflict_a", &[("com/example/MixA.class", &class_a)]);
    let jar_b = fabric_with_entries("conflict_b", &[("com/example/MixB.class", &class_b)]);

    let entries = json(&[
        "mixins",
        "--json",
        "--conflicts",
        path_of(&jar_a),
        path_of(&jar_b),
    ]);

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["target"], target);
    assert_eq!(entries[0]["method"], "tick");

    let injections = entries[0]["injections"]
        .as_array()
        .expect("injections is an array");
    assert_eq!(injections.len(), 2);
    assert_eq!(injections[0]["annotation"], "Inject");
    assert_eq!(injections[0]["at"], "HEAD");
}
