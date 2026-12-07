---
title: "Mixins"
description: "Which classes a JAR mixes into, and which targets overlap across JARs."
topics:
  - "CLI"
  - "Mixins"
section: "Analysis"
---

`mixins` reads class-level `@Mixin` annotations and prints the classes they
target. With several JARs it can also report targets that more than one JAR
mixes into.

## Usage

```bash
modcrawl mixins MyMod.jar
modcrawl mixins mods/ --overlaps
modcrawl mixins mods/ --overlaps --json
```

## Options

| Option | Meaning |
| --- | --- |
| `-o, --overlaps` | Report targets mixed into by more than one JAR. |
| `-q, --quiet` | Print mixin class names, or target names with `--overlaps`. |
| `--strict` | Fail when any class file cannot be parsed instead of skipping it. |

`mixins` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

## What is extracted

`mixins` reads class-level `@Mixin` annotations and their `value` and `targets`
elements, which may name one class or several. Method-level annotations such as
`@Inject` or `@Redirect` are not inspected.

Targets use JVM names, such as `net/minecraft/world/level/Level`.
Classes from embedded JARs keep their `<jar>!/<entry>` prefix in the mixin class
column.

## Reading the output

```bash
modcrawl mixins MyMod.jar
```

```text
Mixins

MIXIN                              TARGET
com/example/mixin/LevelMixin       net/minecraft/world/level/Level
com/example/mixin/ClientMixin      net/minecraft/client/Minecraft
```

With `--quiet`, one mixin class per line:

```text
com/example/mixin/LevelMixin
com/example/mixin/ClientMixin
```

With `--overlaps`, the table groups contributors by target:

```text
Overlapping mixin targets

TARGET                              JAR                  MIXIN
net/minecraft/world/level/Level     mods/foo.jar         com/example/foo/LevelMixin
net/minecraft/world/level/Level     mods/bar.jar         com/example/bar/LevelMixin
```

Only targets that appear in more than one JAR are listed. Two mixins in the same
JAR do not count as an overlap.

`--overlaps --quiet` prints only the target names.

A JAR with no mixins prints `No mixins found.` on standard error. With
`--overlaps`, an empty text report prints `No overlapping mixin targets found.`
instead.

## JSON

Without `--overlaps`, the JSON is an array of mixin entries:

```json
[
  {
    "mixin_class": "com/example/mixin/LevelMixin",
    "target": "net/minecraft/world/level/Level"
  }
]
```

With `--overlaps`, the JSON is an array of overlap objects:

```json
[
  {
    "target": "net/minecraft/world/level/Level",
    "mixins": [
      {
        "jar": "mods/foo.jar",
        "mixin_class": "com/example/foo/LevelMixin"
      },
      {
        "jar": "mods/bar.jar",
        "mixin_class": "com/example/bar/LevelMixin"
      }
    ]
  }
]
```

`--overlaps --json` prints the overlap report instead of the per-JAR entries.

## Related

- [`classes`](/docs/classes): every class file in the JAR.
- [`grep`](/docs/grep): search the constant pool for annotation strings.
- [`side`](/docs/side): the mixin sections can decide a side when metadata is
  silent.
