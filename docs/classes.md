---
title: "Classes"
seoTitle: "Minecraft class file inspection"
description: "List every class file inside a Minecraft mod or plugin JAR, including nested JARs, with its Java classfile version and class access flags."
topics:
  - "CLI"
  - "Class files"
section: "Analysis"
updated: "2026-12-09 UTC-4"
---

`classes` lists every `.class` entry in a JAR, including the classes inside
embedded JARs, with the Java version the class targets and its class-level
access flags.

It is the quickest way to confirm which Java version a mod targets before
mixing it into an older pack.

## Usage

```bash
modcrawl classes MyMod.jar
modcrawl classes mods/ --json
modcrawl classes MyMod.jar --strict
```

## Options

| Option     | Meaning                                                           |
| ---------- | ----------------------------------------------------------------- |
| `--strict` | Fail when any class file cannot be parsed instead of skipping it. |

`classes` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

## Reading the output

```bash
modcrawl classes MyMod.jar
```

```text
Classes

CLASS                              JAVA  ACCESS
com/example/Mod.class              21    public
com/example/ClientMod.class        21    public final
com/example/api/Plugin.class       17    public abstract interface
```

`JAVA` is the class-file version as a Java release. Versions newer than Java 21
print with a `+`, such as `22+`.

`ACCESS` lists the class-level flags that are set:

`public`, `final`, `abstract`, `interface`, `annotation`, `enum`, `synthetic`,
and `module`.

## Embedded JARs

Classes inside an embedded JAR are labeled with the path of that JAR:

```text
META-INF/jarjar/inner.jar!/com/example/Inner.class
```

## JSON

```json
[
  {
    "name": "com/example/Mod.class",
    "java_version": "21",
    "access_flags": ["public"]
  },
  {
    "name": "com/example/ClientMod.class",
    "java_version": "21",
    "access_flags": ["public", "final"]
  }
]
```

`--json` returns only the classes that parsed. Skipped classes are not part of
the JSON document; the warning still goes to standard error.

## Related

- [`grep`](/docs/grep): search the constant pool of these classes.
- [`mixins`](/docs/mixins): the targets declared by their annotations.
- [`dupes`](/docs/dupes): classes that appear in more than one JAR.
