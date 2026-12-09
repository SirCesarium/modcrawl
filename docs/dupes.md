---
title: "Duplicates"
seoTitle: "Minecraft duplicate class finder"
description: "Find duplicate classes across Minecraft mods and plugins to spot classpath collisions and JARs that ship the same class twice."
topics:
  - "CLI"
  - "Class files"
section: "Analysis"
updated: "2026-12-09 UTC-4"
---

`dupes` finds `.class` entries that appear in more than one JAR. It is meant for
classpath conflicts: two mods shipping the same class, or a mod shipping a class
that is already inside another mod's embedded JAR.

It also looks inside nested JARs, which is where most accidental collisions
come from.

## Usage

```bash
modcrawl dupes mods/*.jar
modcrawl dupes mods/ --by-class
modcrawl dupes mods/ --count
modcrawl dupes mods/ --json
```

## Options

| Option           | Meaning                                            |
| ---------------- | -------------------------------------------------- |
| `-b, --by-class` | Group by class instead of by conflicting JAR pair. |
| `-c, --count`    | Print only the totals.                             |

`dupes` also accepts `-j, --json` and the scanning options shared by every
command, but unlike the other commands it cannot read a JAR archive from
standard input; see [`commands`](/docs/commands).

## Reading the output

By default, each row is a pair of JARs and the classes they share:

```bash
modcrawl dupes mods/*.jar
```

```text
Classpath conflicts

FILES                                          SHARED CLASSES
mods/foo.jar  <->  mods/bar.jar                com/example/Shared.class, com/example/Util.class
mods/foo.jar  <->  mods/baz.jar                com/example/Shared.class
```

`--by-class` flips the grouping:

```text
Duplicate classes

CLASS                              FILES
com/example/Shared.class           mods/foo.jar, mods/bar.jar, mods/baz.jar
com/example/Util.class             mods/foo.jar, mods/bar.jar
```

`--count` prints one line:

```text
Found 2 duplicate classes across 3 JAR files.
```

Without `--count` or `--json`, an empty report prints `No duplicate classes
found.` on standard error and is not an error. With `--json` it is an empty
array.

## Embedded JARs

An embedded JAR is a separate archive label in the report, so a class present in
both it and the outer JAR counts as a duplicate:

```text
mods/foo.jar!/META-INF/jars/library.jar
```

## JSON

The default JSON is an array of conflict pairs:

```json
[
  {
    "file_a": "mods/foo.jar",
    "file_b": "mods/bar.jar",
    "classes": ["com/example/Shared.class", "com/example/Util.class"]
  }
]
```

With `--by-class`, it is an array of classes and the JARs that contain them:

```json
[
  {
    "class_name": "com/example/Shared.class",
    "files": ["mods/foo.jar", "mods/bar.jar", "mods/baz.jar"]
  }
]
```

With `--count`, it is a compact object:

```json
{ "total_duplicate_classes": 2, "total_files_with_dupes": 3 }
```

`--count` wins when it is combined with `--by-class`.

## Related

- [`classes`](/docs/classes): every class file in one JAR.
- [`dep`](/docs/dep): declared and embedded dependencies.
- [`mixins`](/docs/mixins): another kind of cross-JAR conflict.
