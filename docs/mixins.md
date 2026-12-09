---
title: "Mixins"
seoTitle: "Minecraft mixin target inspection"
description: "List the classes a Minecraft mod mixes into, find targets shared by several JARs and locate method-level injectors that land on the same target."
topics:
  - "CLI"
  - "Mixins"
section: "Analysis"
updated: "2026-12-09 UTC-4"
---

`mixins` reads class-level `@Mixin` annotations and prints the classes they
target. With several JARs it can group targets that more than one JAR mixes
into, or find method-level injectors that land on the same target method.

Use it to catch two mods that patch the same method before the game crashes on
startup.

## Usage

```bash
modcrawl mixins MyMod.jar
modcrawl mixins mods/ --overlaps
modcrawl mixins mods/ --overlaps --pairs
modcrawl mixins mods/ --conflicts
modcrawl mixins mods/ --conflicts --json
```

## Options

| Option           | Meaning                                                                   |
| ---------------- | ------------------------------------------------------------------------- |
| `-o, --overlaps` | Report targets mixed into by more than one JAR.                           |
| `--pairs`        | Group `--overlaps` output by JAR pair instead of by target.               |
| `--conflicts`    | Report injectors from different JARs that target the same method.         |
| `-q, --quiet`    | Print mixin class names, target names, JAR pairs, or conflicting methods. |
| `--strict`       | Fail when any class file cannot be parsed instead of skipping it.         |

`mixins` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

`--pairs` requires `--overlaps`. `--conflicts` cannot be combined with
`--overlaps`.

## What is extracted

At class level, `mixins` reads `@Mixin` and its `value` and `targets` elements,
which may name one class or several. With `--conflicts` it also reads the
method-level injectors `@Inject`, `@Redirect`, `@ModifyArg`, `@ModifyArgs`,
`@ModifyVariable`, `@ModifyConstant`, `@Overwrite`, and the MixinExtras
injectors `@WrapOperation`, `@WrapWithCondition`, `@ModifyReturnValue`, and
`@ModifyExpressionValue`. It reads the target method and the `@At` injection
point when the annotation declares one.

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

With `--overlaps --pairs`, the report flips: one row per JAR pair and the number
of targets they share.

```text
Overlapping mixin pairs

JAR A              JAR B              SHARED
mods/foo.jar       mods/bar.jar       2
```

With `--conflicts`, method-level injections are grouped by target class and
method. Only methods touched by more than one JAR are listed.

```text
Method-level mixin conflicts

TARGET                          METHOD   JAR            MIXIN                ANNOTATION   AT
net/minecraft/client/Minecraft  tick     mods/foo.jar   com/example/FooMix   Inject       HEAD
net/minecraft/client/Minecraft  tick     mods/bar.jar   com/example/BarMix   Redirect     ...
```

Two injectors from the same JAR are not a conflict: the mod author can
coordinate them. The `AT` column is `-` when the annotation does not declare a
reachable injection point.

A JAR with no mixins prints `No mixins found.` on standard error. With
`--overlaps`, an empty text report prints `No overlapping mixin targets found.`
instead; `--pairs` and `--conflicts` have their own empty messages.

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

With `--overlaps --pairs`, the JSON is an array of pairs:

```json
[
  {
    "jar_a": "mods/foo.jar",
    "jar_b": "mods/bar.jar",
    "shared_targets": ["net/minecraft/world/level/Level"]
  }
]
```

With `--conflicts`, the JSON is an array of method-level conflicts:

```json
[
  {
    "target": "net/minecraft/client/Minecraft",
    "method": "tick",
    "injections": [
      {
        "jar": "mods/foo.jar",
        "mixin_class": "com/example/FooMix",
        "annotation": "Inject",
        "at": "HEAD"
      }
    ]
  }
]
```

## Related

- [`classes`](/docs/classes): every class file in the JAR.
- [`grep`](/docs/grep): search the constant pool for annotation strings.
- [`side`](/docs/side): the mixin sections can decide a side when metadata is
  silent.
