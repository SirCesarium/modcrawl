---
title: "Dependencies"
seoTitle: "Minecraft mod dependency analysis"
description: "Read the dependencies a Minecraft mod or plugin declares, drop the ones bundled inside the JAR, and list embedded Jar-in-Jar archives."
topics:
  - "CLI"
  - "Dependencies"
section: "Analysis"
updated: "2026-12-12 UTC-4"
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

| Option                          | Meaning                                        |
| ------------------------------- | ---------------------------------------------- |
| `--include-jar-in-jar`, `--jij` | Include embedded JARs in the report.           |
| `--page <N>`                    | Print one page of JAR reports, starting at 1.  |
| `--per-page <N>`                | JAR reports per page; defaults to 8.           |
| `--no-paging`                   | Print every JAR report without pagination.     |

`dep` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

In a terminal, long runs are paged by whole JAR reports, 8 per page by default;
a pipe gets every report unless `--page` or `--per-page` is passed. A page never
splits one JAR's report.

## Reading the output

```bash
modcrawl dep appleskin-fabric-mc1.20.1-2.5.2.jar
```

```text
DEPENDENCIES  2 required

KIND        MOD           VERSION
required    fabric-api    *
required    fabricloader  >=0.14.21
```

The summary line counts the dependencies by kind. `KIND` is the first column so
`grep '^incompatible'` only matches dependency rows, never a mod name.

The `VERSION` column is the constraint as the metadata wrote it, or `*` when no
constraint is recorded.

The dependency kinds are:

| Kind           | Meaning                                       |
| -------------- | --------------------------------------------- |
| `required`     | The dependency must be present at runtime.    |
| `optional`     | The dependency may be present.                |
| `recommended`  | The dependency is recommended to the user.    |
| `suggested`    | The dependency is suggested but not expected. |
| `load-order`   | The entry only declares order; presence is not required. |
| `incompatible` | The dependency must not be present.           |
| `discouraged`  | The dependency is discouraged but allowed.    |

Load order is a separate axis from presence. When any entry declares it, the
table gains a `LOAD` column with `before` or `after`: the value describes when
*this* mod loads relative to the dependency. A required dependency can also
declare an order, and it still counts as required.

When `--include-jar-in-jar` is set, embedded archives get their own table:

```text
EMBEDDED JAR
META-INF/jars/fabric-api-base-0.4.30.jar
META-INF/jars/fabric-loader-0.14.21.jar
```

A JAR with no declared dependencies and no listed embedded JARs prints
`No dependencies found.` on standard error.

## How dependencies are merged

A loader can declare the same dependency more than once. Presence declarations
merge to the strongest kind, and ordering-only entries fold their order into
that entry:

```text
required > optional > recommended > suggested
```

Positive and negative declarations are not merged into each other: a mod that
declares the same id as both required and incompatible keeps both entries, so
neither contradiction disappears. The version range comes from the presence
entry that won.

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
      "load_order": null,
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
      "load_order": null,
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
`LoadOrder`, `Incompatible`, and `Discouraged`, and the load order as `Before`
or `After`. The text table uses lowercase labels.

`jar_in_jar` is empty unless `--include-jar-in-jar` was passed. Each entry has a
`path`, such as `META-INF/jars/fabric-api-base-0.4.30.jar`.

With several JARs, the JSON is an array of reports instead of one object. The
paging flags do not change JSON; it always contains every report.

## Related

- [`metadata`](/docs/metadata): the raw dependency fields each loader declares.
- [`loader`](/docs/loader): which platform owns the JAR.
- [`filter`](/docs/filter): select JARs by their dependency relationships.
- [`graph`](/docs/graph): resolve dependencies across many JARs from Rust.
- [`dupes`](/docs/dupes): classes that collide across JARs.
