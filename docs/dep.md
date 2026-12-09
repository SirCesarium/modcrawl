---
title: "Dependencies"
seoTitle: "Minecraft mod dependency analysis"
description: "Read the dependencies a Minecraft mod or plugin declares, drop the ones bundled inside the JAR, and list embedded Jar-in-Jar archives."
topics:
  - "CLI"
  - "Dependencies"
section: "Analysis"
updated: "2026-12-09 UTC-4"
---

`dep` reads the dependencies declared by a mod or plugin, merges duplicates,
filters out dependencies that the JAR already bundles, and optionally lists the
embedded JARs themselves.

Use it to spot missing requirements, duplicate declarations and dependencies
already satisfied by a bundled JAR.

## Usage

```bash
modcrawl dep MyMod.jar
modcrawl dep mods/ --json
modcrawl dep MyMod.jar --include-jar-in-jar
```

## Options

| Option                          | Meaning                              |
| ------------------------------- | ------------------------------------ |
| `--include-jar-in-jar`, `--jij` | Include embedded JARs in the report. |

`dep` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

## Reading the output

```bash
modcrawl dep appleskin-fabric-mc1.20.1-2.5.2.jar
```

```text
MOD            KIND       VERSION
fabric-api     required   *
fabricloader   required   >=0.14.21
```

The `VERSION` column is the constraint as the metadata wrote it, or `*` when no
constraint is recorded.

The dependency kinds are:

| Kind           | Meaning                                       |
| -------------- | --------------------------------------------- |
| `required`     | The dependency must be present at runtime.    |
| `optional`     | The dependency may be present.                |
| `recommended`  | The dependency is recommended to the user.    |
| `suggested`    | The dependency is suggested but not expected. |
| `load-before`  | The dependency must load before this mod.     |
| `incompatible` | The dependency must not be present.           |
| `discouraged`  | The dependency is discouraged but allowed.    |

When `--include-jar-in-jar` is set, embedded archives get their own table:

```text
EMBEDDED JAR
META-INF/jars/fabric-api-base-0.4.30.jar
META-INF/jars/fabric-loader-0.14.21.jar
```

A JAR with no declared dependencies and no listed embedded JARs prints
`No dependencies found.` on standard error.

## How dependencies are merged

A loader can declare the same dependency more than once. `dep` keeps one entry
per name and lets the strongest kind win:

```text
required > load-before > optional > recommended > suggested > incompatible/discouraged
```

The version range comes from the entry that won.

## Bundled dependencies

Many mods ship their libraries inside `META-INF/jars/` or a similar folder. A
declared dependency is treated as bundled, and removed from the dependency
table, when an embedded JAR has:

- exactly the dependency name as its file stem, such as `fabric-api.jar`, or
- the dependency name followed by a hyphen and a digit, such as
  `fabric-api-0.92.0.jar`.

A shared prefix is not enough. An embedded `library-common-2.0.jar` does not
hide a dependency named `library`.

The filter always applies; `--include-jar-in-jar` only prints the embedded JARs.

## JSON

```bash
modcrawl dep MyMod.jar --json
```

```json
{
  "dependencies": [
    {
      "name": "fabric-api",
      "kind": "Required",
      "version_range": {
        "min": null,
        "max": null,
        "min_inclusive": true,
        "max_inclusive": false,
        "raw": "*"
      }
    },
    {
      "name": "fabricloader",
      "kind": "Required",
      "version_range": {
        "min": "0.14.21",
        "max": null,
        "min_inclusive": true,
        "max_inclusive": false,
        "raw": ">=0.14.21"
      }
    }
  ],
  "jar_in_jar": []
}
```

JSON capitalizes the kinds: `Required`, `Optional`, `Recommended`, `Suggested`,
`LoadBefore`, `Incompatible`, and `Discouraged`. The text table uses the
lowercase labels.

`jar_in_jar` is empty unless `--include-jar-in-jar` was passed. Each entry has a
`path`, such as `META-INF/jars/fabric-api-base-0.4.30.jar`.

With several JARs, the JSON is an array of reports instead of one object.

## Related

- [`metadata`](/docs/metadata): the raw dependency fields each loader declares.
- [`loader`](/docs/loader): which platform owns the JAR.
- [`filter`](/docs/filter): select JARs by their dependency relationships.
- [`graph`](/docs/graph): resolve dependencies across many JARs from Rust.
- [`dupes`](/docs/dupes): classes that collide across JARs.
