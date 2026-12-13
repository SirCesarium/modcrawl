//! Pins the JSON field names that the CLI, the WASM bindings, and the npm
//! package treat as a contract. A rename here is a breaking change.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

#[cfg(feature = "cli")]
use std::process::Command;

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

#[test]
fn loader_and_side_ids() {
    use modcrawl::{ForgeModFormat, ModType, PluginType, Side};

    assert_eq!(to_value(ModType::Fabric).unwrap(), "fabric");
    assert_eq!(
        to_value(ModType::Forge(ForgeModFormat::ModsToml)).unwrap(),
        "forge"
    );
    assert_eq!(
        to_value(ModType::Forge(ForgeModFormat::McmodInfo)).unwrap(),
        "forge_legacy"
    );
    assert_eq!(
        to_value(ModType::Plugin(PluginType::Bukkit)).unwrap(),
        "bukkit"
    );
    assert_eq!(to_value(PluginType::Bukkit).unwrap(), "Bukkit/Spigot");
    assert_eq!(to_value(Side::Both).unwrap(), "both");
}

#[test]
fn side_report_shape() {
    use modcrawl::{ModType, Side, SideReport};

    let report = SideReport::new(ModType::Fabric, Side::Client);
    let json = to_value(&report).expect("failed to serialize the side report");

    assert_eq!(keys(&json), ["side"]);
    assert_eq!(json["side"], "client");
}

#[test]
fn metadata_shapes() {
    use modcrawl::read_metadata;

    let fabric = common::fabric_jar("json_contract_meta", "1.0.0");
    let json = to_value(read_metadata(fabric.path()).expect("failed to read Fabric metadata"))
        .expect("failed to serialize Fabric metadata");
    assert_eq!(
        keys(&json),
        [
            "accessWidener",
            "authors",
            "breaks",
            "conflicts",
            "contact",
            "contributors",
            "custom",
            "depends",
            "description",
            "entrypoints",
            "environment",
            "icon",
            "id",
            "jars",
            "languageAdapters",
            "license",
            "mixins",
            "name",
            "provides",
            "recommends",
            "schemaVersion",
            "suggests",
            "type",
            "version",
        ]
    );
    assert_eq!(json["type"], "fabric");
    assert_eq!(json["id"], "json_contract_meta");
    assert_eq!(json["depends"]["minecraft"], "~1.20.1");

    let quilt = common::quilt_jar("json_contract_quilt", "1.0.0");
    let json = to_value(read_metadata(quilt.path()).expect("failed to read Quilt metadata"))
        .expect("failed to serialize Quilt metadata");
    assert_eq!(
        keys(&json),
        [
            "entrypoints",
            "environment",
            "minecraft",
            "quilt_loader",
            "schema_version",
            "type",
        ]
    );
    assert_eq!(json["type"], "quilt");
    assert_eq!(json["quilt_loader"]["id"], "json_contract_quilt");

    let forge = common::forge_jar("json_contract_forge", "1.0.0");
    let json = to_value(read_metadata(forge.path()).expect("failed to read Forge metadata"))
        .expect("failed to serialize Forge metadata");
    assert_eq!(
        keys(&json),
        [
            "authors",
            "clientSideOnly",
            "credits",
            "dependencies",
            "displayURL",
            "enumExtensions",
            "issueTrackerURL",
            "license",
            "loaderVersion",
            "logoFile",
            "mixins",
            "modLoader",
            "modproperties",
            "mods",
            "showAsResourcePack",
            "type",
        ]
    );
    assert_eq!(json["type"], "forge");
    assert_eq!(json["mods"][0]["modId"], "json_contract_forge");
}

#[test]
fn mod_entry_shape() {
    use modcrawl::read_metadata;

    let jar = common::fabric_jar("json_contract_entry", "1.0.0");
    let metadata = read_metadata(jar.path()).expect("failed to read metadata");
    let entry = metadata
        .entries()
        .into_iter()
        .next()
        .expect("the fixture declares one mod");
    let json = to_value(&entry).expect("failed to serialize the entry");

    assert_eq!(
        keys(&json),
        ["authors", "id", "name", "provides", "version"]
    );
    assert_eq!(json["id"], "json_contract_entry");
    assert_eq!(json["provides"], serde_json::json!([]));
}

#[test]
fn graph_report_shape() {
    use modcrawl::GraphBuilder;

    let declaring = common::build_jar(&[(
        "fabric.mod.json",
        br#"{"schemaVersion":1,"id":"dup","version":"1.0.0","environment":"*","depends":{"missing":">=1.0.0"},"breaks":{"other":"*"}}"#,
    )]);
    let duplicate = common::build_jar(&[(
        "fabric.mod.json",
        br#"{"schemaVersion":1,"id":"dup","version":"2.0.0"}"#,
    )]);
    let target = common::build_jar(&[(
        "fabric.mod.json",
        br#"{"schemaVersion":1,"id":"other","version":"1.0.0"}"#,
    )]);

    let mut builder = GraphBuilder::new();
    builder
        .add_buffer("declaring.jar", &declaring)
        .expect("failed to add the declaring jar");
    builder
        .add_buffer("duplicate.jar", &duplicate)
        .expect("failed to add the duplicate jar");
    builder
        .add_buffer("target.jar", &target)
        .expect("failed to add the target jar");

    let report = builder.build().report();
    let json = to_value(&report).expect("failed to serialize the graph report");

    assert_eq!(
        keys(&json),
        [
            "duplicate_ids",
            "incompatibilities",
            "missing_dependencies",
            "nodes",
        ]
    );

    let node = &json["nodes"][0];
    assert_eq!(
        keys(node),
        [
            "dependencies",
            "entries",
            "features",
            "file",
            "loader",
            "mods",
            "side",
        ]
    );
    assert_eq!(node["loader"], "fabric");
    assert_eq!(node["side"], "both");

    assert_eq!(
        keys(&node["features"]),
        [
            "access_widener",
            "datapack",
            "jar_in_jar",
            "mixins",
            "native",
            "resourcepack",
            "services",
        ]
    );
    assert_eq!(
        keys(&node["mods"][0]),
        ["authors", "id", "name", "provides", "version"]
    );
    assert_eq!(
        keys(&node["dependencies"][0]),
        ["kind", "load_order", "name", "version_range"]
    );

    let missing = &json["missing_dependencies"][0];
    assert_eq!(keys(missing), ["file", "id", "version_range"]);
    assert_eq!(missing["id"], "missing");

    let duplicate_id = &json["duplicate_ids"][0];
    assert_eq!(keys(duplicate_id), ["files", "id", "loader"]);
    assert_eq!(duplicate_id["id"], "dup");
    assert_eq!(duplicate_id["loader"], "fabric");

    let incompatible = &json["incompatibilities"][0];
    assert_eq!(keys(incompatible), ["file", "id", "target"]);
    assert_eq!(incompatible["id"], "other");
}

#[cfg(feature = "classfile")]
#[test]
fn mixin_conflict_and_pair_shapes() {
    use modcrawl::{
        MixinEntry, find_mixin_conflicts_buffers, group_mixin_overlaps, group_mixin_pairs,
    };

    let target = "net/minecraft/world/Level";
    let class_a = common::mixin_injection_class_bytes("com/example/MixA", target, "tick", "HEAD");
    let class_b = common::mixin_injection_class_bytes("com/example/MixB", target, "tick", "TAIL");
    let jar_a = common::build_jar(&[("com/example/MixA.class", &class_a)]);
    let jar_b = common::build_jar(&[("com/example/MixB.class", &class_b)]);

    let conflicts = find_mixin_conflicts_buffers(&[("a.jar", &jar_a), ("b.jar", &jar_b)])
        .expect("failed to find mixin conflicts");
    let json = to_value(&conflicts).expect("failed to serialize mixin conflicts");
    let conflict = &json.as_array().unwrap()[0];
    assert_eq!(keys(conflict), ["injections", "method", "target"]);

    let injection = &conflict["injections"].as_array().unwrap()[0];
    assert_eq!(keys(injection), ["annotation", "at", "jar", "mixin_class"]);

    let overlaps = group_mixin_overlaps(&[
        (
            String::from("a.jar"),
            MixinEntry::new("com/example/MixA", target),
        ),
        (
            String::from("b.jar"),
            MixinEntry::new("com/example/MixB", target),
        ),
    ]);
    let pairs = group_mixin_pairs(&overlaps);
    let json = to_value(&pairs).expect("failed to serialize mixin pairs");
    let pair = &json.as_array().unwrap()[0];
    assert_eq!(keys(pair), ["jar_a", "jar_b", "shared_targets"]);
    assert_eq!(pair["shared_targets"], serde_json::json!([target]));
}

#[cfg(feature = "cli")]
fn path_of(jar: &common::TempJar) -> &str {
    jar.path().to_str().expect("temporary path is valid UTF-8")
}

#[cfg(feature = "cli")]
fn run_json(args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_modcrawl"))
        .args(args)
        .output()
        .expect("failed to run modcrawl");

    assert!(
        output.status.success(),
        "modcrawl {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    serde_json::from_slice(&output.stdout).expect("stdout is not valid JSON")
}

#[cfg(feature = "cli")]
#[test]
fn cli_loader_metadata_and_side_shapes() {
    let fabric = common::fabric_jar("json_cli_fabric", "1.0.0");
    let forge = common::forge_jar("json_cli_forge", "1.0.0");

    let loader = run_json(&["loader", "--json", path_of(&fabric), path_of(&forge)]);
    let entries = loader.as_array().expect("loader output is an array");
    assert_eq!(entries.len(), 2);
    assert_eq!(keys(&entries[0]), ["file", "type"]);
    assert_eq!(entries[0]["type"], "fabric");
    assert_eq!(entries[1]["type"], "forge");

    let metadata = run_json(&["metadata", "--json", path_of(&fabric), path_of(&forge)]);
    let entries = metadata.as_array().expect("metadata output is an array");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["type"], "fabric");
    assert_eq!(entries[1]["type"], "forge");

    let side = run_json(&["side", "--json", path_of(&fabric), path_of(&forge)]);
    let entries = side.as_array().expect("side output is an array");
    assert_eq!(keys(&entries[0]), ["file", "side"]);
    assert_eq!(entries[0]["side"], "both");
}

#[cfg(feature = "cli")]
#[test]
fn cli_dep_and_filter_shapes() {
    let fabric = common::fabric_jar("json_cli_filter", "1.0.0");
    let forge = common::forge_jar("json_cli_dep_forge", "1.0.0");

    let dep = run_json(&["dep", "--json", path_of(&fabric), path_of(&forge)]);
    let entries = dep.as_array().expect("dep output is an array");
    assert_eq!(keys(&entries[0]), ["dependencies", "jar_in_jar"]);

    let filter = run_json(&[
        "filter",
        "--json",
        "--id",
        "json_cli_filter",
        path_of(&fabric),
    ]);
    let entries = filter.as_array().expect("filter output is an array");
    assert_eq!(
        keys(&entries[0]),
        ["file", "ids", "matches", "side", "type"]
    );
    let reason = &entries[0]["matches"][0];
    assert_eq!(keys(reason), ["kind", "value"]);
    assert_eq!(reason["kind"], "id");
    assert_eq!(reason["value"], "json_cli_filter");
}

#[cfg(all(feature = "cli", feature = "classfile"))]
#[test]
fn cli_class_command_shapes() {
    let class_bytes = common::demo_class_bytes();
    let mixin_bytes = common::mixin_class_bytes("com/example/MixinA", "net/minecraft/world/Level");
    let jar = common::TempJar::from_entries(&[
        ("com/example/DemoClass.class", &class_bytes),
        ("com/example/MixinA.class", &mixin_bytes),
    ]);

    let classes = run_json(&["classes", "--json", path_of(&jar)]);
    let entries = classes.as_array().expect("classes output is an array");
    assert_eq!(keys(&entries[0]), ["access_flags", "java_version", "name"]);

    let grep = run_json(&["grep", "--json", "Test", path_of(&jar)]);
    let entries = grep.as_array().expect("grep output is an array");
    assert_eq!(keys(&entries[0]), ["class_file", "pool_tag", "value"]);

    let mixins = run_json(&["mixins", "--json", path_of(&jar)]);
    let entries = mixins.as_array().expect("mixins output is an array");
    assert_eq!(keys(&entries[0]), ["mixin_class", "target"]);
}

#[cfg(all(feature = "cli", feature = "classfile"))]
#[test]
fn cli_mixin_conflict_and_pair_shapes() {
    let target = "net/minecraft/world/Level";
    let class_a = common::mixin_injection_class_bytes("com/example/MixA", target, "tick", "HEAD");
    let class_b = common::mixin_injection_class_bytes("com/example/MixB", target, "tick", "TAIL");
    let jar_a = common::TempJar::from_entries(&[("com/example/MixA.class", &class_a)]);
    let jar_b = common::TempJar::from_entries(&[("com/example/MixB.class", &class_b)]);

    let conflicts = run_json(&[
        "mixins",
        "--json",
        "--conflicts",
        path_of(&jar_a),
        path_of(&jar_b),
    ]);
    let entries = conflicts.as_array().expect("conflicts output is an array");
    assert_eq!(keys(&entries[0]), ["injections", "method", "target"]);

    let pairs = run_json(&[
        "mixins",
        "--json",
        "--overlaps",
        "--pairs",
        path_of(&jar_a),
        path_of(&jar_b),
    ]);
    let entries = pairs.as_array().expect("pairs output is an array");
    assert_eq!(keys(&entries[0]), ["jar_a", "jar_b", "shared_targets"]);
}

#[cfg(all(feature = "cli", feature = "classfile"))]
#[test]
fn cli_dupes_shapes() {
    let first =
        common::TempJar::from_entries(&[("com/example/Shared.class", common::FAKE_CLASS_BYTES)]);
    let second =
        common::TempJar::from_entries(&[("com/example/Shared.class", common::FAKE_CLASS_BYTES)]);

    let pairs = run_json(&["dupes", "--json", path_of(&first), path_of(&second)]);
    let entries = pairs.as_array().expect("dupes output is an array");
    assert_eq!(
        keys(&entries[0]),
        ["classes", "differing_classes", "file_a", "file_b"]
    );

    let classes = run_json(&[
        "dupes",
        "--json",
        "--by-class",
        path_of(&first),
        path_of(&second),
    ]);
    let entries = classes
        .as_array()
        .expect("dupes --by-class output is an array");
    assert_eq!(keys(&entries[0]), ["class_name", "differs", "files"]);

    let count = run_json(&[
        "dupes",
        "--json",
        "--count",
        path_of(&first),
        path_of(&second),
    ]);
    assert_eq!(
        keys(&count),
        [
            "differing_classes",
            "total_duplicate_classes",
            "total_files_with_dupes",
        ]
    );
    assert_eq!(count["total_duplicate_classes"], 1);
}
