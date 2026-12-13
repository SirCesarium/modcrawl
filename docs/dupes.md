---
title: "Duplicates"
seoTitle: "Minecraft duplicate class finder"
description: "Find duplicate classes across Minecraft mods and plugins, and separate copies with matching size and CRC32 from copies that differ."
topics:
  - "CLI"
  - "Class files"
section: "Analysis"
updated: "2026-12-12 UTC-4"
---

`dupes` finds `.class` entries that appear in more than one JAR. It compares the
size and CRC32 from each archive's ZIP directory, so it can separate copies that
match from copies that changed between versions. A match is strong evidence but
not proof: two different files can share a size and a 32-bit CRC32.

It also looks inside nested JARs, which is where most accidental collisions
come from.

## Usage

```bash
modcrawl dupes mods/*.jar
modcrawl dupes mods/ --by-class
modcrawl dupes mods/ --count
modcrawl dupes mods/ --json
modcrawl dupes mods/ --all
```

## Options

| Option           | Meaning                                                      |
| ---------------- | ------------------------------------------------------------ |
| `-b, --by-class` | Group by class instead of by file pair.                      |
| `-c, --count`    | Print only the totals. `--count` ignores the paging flags.   |
| `-a, --all`      | Also list duplicates whose copies match in size and CRC32.  |
| `--page <N>`     | Print one page of the table, starting at 1.                  |
| `--per-page <N>` | Pair or class rows per page; defaults to 25.                 |
| `--no-paging`    | Print the whole table without pagination.                    |

`dupes` also accepts `-j, --json` and the scanning options shared by every
command, but unlike the other commands it cannot read a JAR archive from
standard input; see [`commands`](/docs/commands).

## Reading the output

By default, `dupes` hides matching copies: two JARs that ship the same class
with the same size and CRC32 do not need attention. Each row is a pair of JARs
with the number of shared classes and how many of them differ:

```bash
modcrawl dupes mods/*.jar
```

```text
DUPLICATE CLASSES  2 pairs  ·  507 shared  ·  56 differ

FILE A                FILE B                STATE     SHARED  DIFFER
mods/foo.jar          mods/bar.jar          CONFLICT     442      55
mods/baz.jar          mods/qux.jar          CONFLICT      65       1

Matching pairs stay hidden until --all.
```

Pairs are ordered worst first: the most differing classes, then the most shared
classes. `CONFLICT` means at least one shared class has a different size or
CRC32, which proves the bytes differ; `MATCH` means every copy has the same
size and CRC32.

In a terminal, a table longer than 25 rows is split into pages, and the footer
names the range; a pipe gets the whole table unless `--page` or `--per-page` is
passed. The note after the table appears only on the page where the table ends.

`--by-class` flips the grouping and lists every class whose copies differ:

```text
DUPLICATE CLASSES  2 classes  ·  2 differ

CLASS                       FILES                                      CONTENT
com/example/Shared.class    mods/foo.jar, mods/bar.jar, mods/baz.jar   CONFLICT
com/example/Util.class      mods/foo.jar, mods/baz.jar                 CONFLICT
```

`--all` adds the matching copies to either view. They join the same table, with
the class view marking them `MATCH` under `CONTENT` instead of starting a second
section.

`--count` prints one line:

```text
Found 2 duplicate classes (1 with different bytes) across 3 JAR files.
```

When nothing is duplicated, the report prints `No duplicate classes found.` on
standard error and is not an error. When duplicates exist but every copy has a
matching fingerprint, it prints `No divergent copies: ...` unless `--all` is
given. With `--json` an empty report is an empty array.

`--json` always includes every duplicate: each class carries a `differs` flag
with `--by-class`, and each pair carries `differing_classes` otherwise. `--all`
and the paging flags only change the text view.

## What it means

- **Matching copies** are almost always harmless to the JVM: whichever copy
  loads first has the same contents as the other.
- **Copies with different bytes** make load order matter. The game picks one
  copy, and behavior can change between machines or versions.
- Neither case proves that two mods or plugins cannot run together. Loaders
  often resolve duplicate mod versions, and Paper isolates plugins in separate
  classloaders. Treat `dupes` as a collision report, not a compatibility check.
  Use [`dep`](/docs/dep) for declared dependencies and [`mixins`](/docs/mixins)
  for mixin conflicts.

## Embedded JARs

An embedded JAR is a separate archive label in the report, so a class present in
both it and the outer JAR counts as a duplicate:

```text
mods/foo.jar!/META-INF/jars/library.jar
```

## JSON

The default JSON is an array of file pairs:

```json
[
  {
    "file_a": "mods/foo.jar",
    "file_b": "mods/bar.jar",
    "classes": ["com/example/Shared.class", "com/example/Util.class"],
    "differing_classes": 1
  }
]
```

`differing_classes` counts the classes whose size or CRC32 differs between the
two files. The full `classes` list is always present, even when every copy
matches.

With `--by-class`, it is an array of classes and the JARs that contain them:

```json
[
  {
    "class_name": "com/example/Shared.class",
    "files": ["mods/foo.jar", "mods/bar.jar", "mods/baz.jar"],
    "differs": true
  }
]
```

With `--count`, it is a compact object:

```json
{
  "total_duplicate_classes": 2,
  "differing_classes": 1,
  "total_files_with_dupes": 3
}
```

`--count` wins when it is combined with `--by-class` or `--all`. With `--json`
it prints the totals object above.

## Related

- [`classes`](/docs/classes): every class file in one JAR.
- [`dep`](/docs/dep): declared and embedded dependencies.
- [`mixins`](/docs/mixins): another kind of cross-JAR conflict.
