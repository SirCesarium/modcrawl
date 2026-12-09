---
title: "Grep"
seoTitle: "Search Minecraft mod classes and strings"
description: "Search class, method, field and string references in the constant pool of Minecraft mod and plugin JARs, including classes inside nested JARs."
topics:
  - "CLI"
  - "Class files"
section: "Analysis"
updated: "2026-12-09 UTC-4"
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
```

The pattern is required and comes before the paths.

## Options

| Option        | Meaning                                                           |
| ------------- | ----------------------------------------------------------------- |
| `-q, --quiet` | Print only the class file names that contain a match.             |
| `--limit <N>` | Show at most `N` matches per JAR in text; JSON ignores it.        |
| `--strict`    | Fail when any class file cannot be parsed instead of skipping it. |

`grep` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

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
Constant pool matches

com/example/Mod.class
  Class          net/minecraft/world/level/Level
  MethodRef      net/minecraft/world/level/Level.getBlockState:(Lnet/minecraft/core/BlockPos;)Lnet/minecraft/world/level/block/state/BlockState;
```

Each class file gets a heading, followed by one line per matching entry. Long
values wrap under their value column.

`--quiet` prints one line per class file instead:

```text
com/example/Mod.class
com/example/ClientMod.class
```

When `--limit` hides matches, the command adds a note:

```text
… 42 more matches (raise --limit or use --json)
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

`--json` returns every match, regardless of `--limit`.

## Related

- [`classes`](/docs/classes): list the classes and their Java versions.
- [`mixins`](/docs/mixins): find mixin targets rather than arbitrary strings.
- [`dupes`](/docs/dupes): classes that collide across JARs.
