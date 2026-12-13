---
title: "Find duplicate classes"
seoTitle: "Find duplicate Minecraft mod classes"
description: "Find duplicate classes between Minecraft mods and plugins, separate copies with matching size and CRC32 from divergent ones, and decide which collisions matter."
topics:
  - "CLI"
  - "Class files"
section: "Guides"
updated: "2026-12-11 UTC-4"
---

Two mods that ship the same class create a collision. Which copy the game loads
can depend on order, so behavior may change between machines or versions.
`modcrawl dupes` finds those classes across a folder, including classes hidden
inside nested JARs, and reports whether the copies match in size and CRC32 or
differ.

## Find the collisions

```bash
modcrawl dupes mods/
```

The default view groups by file pair and shows how many classes each pair
shares, plus how many of those differ:

```text
DUPLICATE CLASSES  1 pair  ·  442 shared  ·  55 differ

FILE A         FILE B         STATE     SHARED  DIFFER
mods/a.jar     mods/b.jar     CONFLICT     442      55

Matching pairs stay hidden until --all.
```

A pair marked `MATCH` has `DIFFER 0` and is hidden unless you pass `--all`;
matching copies almost always store the same bytes and do not change behavior.

## Group the output by class

```bash
modcrawl dupes mods/ --by-class
```

This lists each class whose copies differ and every JAR that contains it, so
you can see which mods are involved without reading pair by pair.

## Confirm before deleting a JAR

Removing either copy is not always safe. Some mods bundle a library on purpose
and expect their own version. Check the dependencies of both mods first:

```bash
modcrawl dep mods/example-mod.jar
modcrawl dep mods/other-mod.jar
```

If both declare the same library at different versions, the collision is worth
investigating. If one JAR only bundles it for convenience, removing the bundled
copy is not possible without rebuilding the mod, so keep the newer mod and look
for an update.

## What counts as a duplicate

`dupes` compares `.class` entries by path inside the archive, then compares the
entry size and CRC32 from the ZIP directory. Resources, assets and metadata
files are ignored, because they overlap constantly and rarely cause crashes. Use
[`classes`](/docs/classes) when you need the full class list for one JAR, or
[`grep`](/docs/grep) to trace a specific reference.

## What duplicates do not tell you

A duplicate class does not prove that two mods cannot run together:

- Copies with matching size and CRC32 are almost always harmless to the JVM.
- Divergent copies make load order matter, but many loaders pick one version of
  a nested library and keep running.
- Paper gives each plugin its own classloader, so copies across plugins do not
  collide at all.

Use the collision report to find the copies, then confirm the actual
incompatibility with the logs, [`dep`](/docs/dep), and
[`mixins`](/docs/mixins).
