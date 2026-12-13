//! Pins the JSON field names that the CLI, the WASM bindings, and the npm
//! package treat as a contract. A rename here is a breaking change.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use serde_json::Value;
use serde_json::to_value;

use modcrawl::analyze;

fn keys(value: &Value) -> Vec<&str> {
    value
        .as_object()
        .expect("expected a JSON object")
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn dep_report_shape() {
    let jar = common::fabric_jar("json_contract_dep", "1.0.0");
    let report = analyze(jar.path(), false).expect("failed to analyze the jar");
    let json = to_value(&report).expect("failed to serialize the report");

    assert_eq!(keys(&json), ["dependencies", "jar_in_jar"]);

    let deps = json["dependencies"]
        .as_array()
        .expect("dependencies must be an array");
    let minecraft = deps
        .iter()
        .find(|dep| dep["name"] == "minecraft")
        .expect("the fixture declares a minecraft dependency");

    assert_eq!(
        keys(minecraft),
        ["kind", "load_order", "name", "version_range"]
    );
    assert_eq!(minecraft["kind"], "Required");
    assert_eq!(minecraft["load_order"], Value::Null);
    assert_eq!(
        keys(&minecraft["version_range"]),
        ["max", "max_inclusive", "min", "min_inclusive", "raw"]
    );
    assert_eq!(minecraft["version_range"]["raw"], "~1.20.1");

    assert_eq!(json["jar_in_jar"], Value::Array(Vec::new()));
}

#[cfg(feature = "classfile")]
#[test]
fn class_scan_shape() {
    let jar = common::demo_class_jar();
    let scan = modcrawl::scan_classes(jar.path()).expect("failed to scan classes");
    let json = to_value(&scan).expect("failed to serialize the scan");

    assert_eq!(keys(&json), ["items", "skipped"]);
    assert_eq!(json["skipped"], Value::Array(Vec::new()));

    let item = &json["items"].as_array().unwrap()[0];
    assert_eq!(keys(item), ["access_flags", "java_version", "name"]);
}

#[cfg(feature = "classfile")]
#[test]
fn grep_match_shape() {
    let jar = common::demo_class_jar();
    let matches = modcrawl::grep(jar.path(), "Test").expect("failed to grep the jar");
    let json = to_value(&matches).expect("failed to serialize the matches");

    let first = &json.as_array().expect("matches must be an array")[0];
    assert_eq!(keys(first), ["class_file", "pool_tag", "value"]);
}

#[cfg(feature = "classfile")]
#[test]
fn mixin_overlap_shape() {
    use modcrawl::{MixinEntry, group_mixin_overlaps};

    let entries = vec![
        (
            String::from("a.jar"),
            MixinEntry::new("com/example/MixinA", "net/minecraft/world/Level"),
        ),
        (
            String::from("b.jar"),
            MixinEntry::new("com/example/MixinB", "net/minecraft/world/Level"),
        ),
    ];
    let overlaps = group_mixin_overlaps(&entries);
    let json = to_value(&overlaps).expect("failed to serialize the overlaps");

    let first = &json.as_array().expect("overlaps must be an array")[0];
    assert_eq!(keys(first), ["mixins", "target"]);

    let contributor = &first["mixins"].as_array().unwrap()[0];
    assert_eq!(keys(contributor), ["jar", "mixin_class"]);
}

#[cfg(feature = "classfile")]
#[test]
fn duplicate_shapes() {
    use modcrawl::{find_duplicates_buffers, group_conflicts};

    let first = common::build_jar(&[("com/example/A.class", common::FAKE_CLASS_BYTES)]);
    let second = common::build_jar(&[("com/example/A.class", common::FAKE_CLASS_BYTES)]);
    let dupes = find_duplicates_buffers(&[("a.jar", &first), ("b.jar", &second)])
        .expect("failed to find duplicates");

    let dupes_json = to_value(&dupes).expect("failed to serialize duplicates");
    let entry = &dupes_json.as_array().unwrap()[0];
    assert_eq!(keys(entry), ["class_name", "differs", "files"]);
    assert_eq!(entry["differs"], false);

    let conflicts = group_conflicts(&dupes);
    let conflicts_json = to_value(&conflicts).expect("failed to serialize conflicts");
    let conflict = &conflicts_json.as_array().unwrap()[0];
    assert_eq!(
        keys(conflict),
        ["classes", "differing_classes", "file_a", "file_b"]
    );
    assert_eq!(conflict["differing_classes"], 0);
}
