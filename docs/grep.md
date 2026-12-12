---
title: "Grep"
seoTitle: "Search Minecraft mod classes and strings"
description: "Search class, method, field and string references in the constant pool of Minecraft mod and plugin JARs, including classes inside nested JARs."
topics:
  - "CLI"
  - "Class files"
section: "Analysis"
updated: "2026-12-12 UTC-4"
---

`grep` searches the constant pool of every `.class` file in a JAR for a
substring. It finds references to classes, methods, fields, and arbitrary UTF-8
strings, including the classes inside embedded JARs.

Use it to trace an obfuscated class or method from a crash log back to the JAR
and mod that references it.

## Usage

```bash
modcrawl grep "net/minecraft/world" MyMod.jar
modcrawl grep "sodium" mods/ --quiet
modcrawl grep "@Mod" MyMod.jar --json
modcrawl grep "net/minecraft" mods/ --class mymod
```

The pattern is required and comes before the paths.

## Options

| Option           | Meaning                                                                        |
| ---------------- | ------------------------------------------------------------------------------ |
| `--class <TEXT>` | Only search class paths that contain `TEXT` (repeatable, case-sensitive).      |
| `-q, --quiet`    | Print only the class file names that contain a match.                          |
| `--limit <N>`    | Show at most `N` matches per JAR; `--json` still returns every match.          |
| `--strict`       | Fail when any class file cannot be parsed instead of skipping it.              |
| `--page <N>`     | Print one page of the table, starting at 1.                                    |
| `--per-page <N>` | Match rows per page; defaults to 40.                                           |
| `--no-paging`    | Print the whole table without pagination.                                      |

`grep` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

`--class` filters which `.class` entries are searched; the positional pattern
still searches inside the constant pool. `--match` is an alias. Repeat the flag
to keep any of several paths.

## What is searched

The pattern is a literal, case-sensitive substring, not a regular expression.
It matches class names, method and field references (`owner.name:descriptor`),
and any UTF-8 string in the class file's constant pool, so method names,
descriptors, and annotation values can match too.

## Reading the output

```bash
modcrawl grep "net/minecraft/world/level/Level" MyMod.jar
```

```text
CONSTANT POOL  2 matches

CLASS                TAG        VALUE
example/Mod.class    Class      net/minecraft/world/level/Level
example/Mod.class    MethodRef  net/minecraft/world/level/Level.getBlockState:(Lnet/minecraft/core/BlockPos;)Lnet/minecraft/world/level/block/state/BlockState;
```

One row per matching entry. `CLASS` is the last two segments of the class path,
so a deep package stays scannable; the full path is still in `--json`. Long
values wrap under their value column.

`--quiet` prints one line per class file instead:

```text
com/example/Mod.class
com/example/ClientMod.class
```

In a terminal, a table longer than 40 rows is split into pages, and the footer
names the range:

```text
Page 2/164  ·  41-80 of 6561 matches  ·  prev: --page 1  ·  next: --page 3
```

When stdout is a pipe or a file, the whole table is printed unless `--page` or
`--per-page` is passed.

`--limit` caps matches per JAR before paging. When it hides rows, the table
adds a note instead; `--quiet` prints the same note:

```text
… 42 matches hidden (raise --limit or use --json)
```

A search with no matches prints `No matches found for pattern "...".` on
standard error and exits with status 0.

## JSON

```json
[
  {
    "class_file": "com/example/Mod.class",
    "pool_tag": "Class",
    "value": "net/minecraft/world/level/Level"
  },
  {
    "class_file": "com/example/Mod.class",
    "pool_tag": "MethodRef",
    "value": "net/minecraft/world/level/Level.getBlockState:(Lnet/minecraft/core/BlockPos;)Lnet/minecraft/world/level/block/state/BlockState;"
  }
]
```

`--json` returns every match, regardless of `--limit` and the paging flags.
`--class` filters this array by `class_file` before it is printed.

## Related

- [`classes`](/docs/classes): list the classes and their Java versions.
- [`mixins`](/docs/mixins): find mixin targets rather than arbitrary strings.
- [`dupes`](/docs/dupes): classes that collide across JARs.
