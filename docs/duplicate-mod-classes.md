---
title: "Find duplicate classes"
seoTitle: "Find duplicate Minecraft mod classes"
description: "Find duplicate classes between Minecraft mods and plugins to diagnose classpath collisions, embedded JAR conflicts and startup crashes."
topics:
  - "CLI"
  - "Class files"
section: "Guides"
updated: "2026-12-09 UTC-4"
---

Two mods that ship the same class create a classpath collision. Which copy the
game loads depends on order, so the same modpack can work on one machine and
crash on another. `modcrawl dupes` finds those classes across a folder,
including classes hidden inside nested JARs.

## Find the collisions

```bash
modcrawl dupes mods/
```

The default view groups by class name and lists every JAR that contains it. A
class that appears in two unrelated mods is the interesting one. A class that
appears in a mod and in its own embedded JAR is usually expected.

## Group the output by mod

When there are many matches, group them by JAR instead:

```bash
modcrawl dupes mods/ --by-class
```

This makes it easier to see which mod is the common source of the collisions.

## Confirm before deleting a JAR

Removing either copy is not always safe. Some mods bundle a library on purpose
and expect their own version. Check the dependencies of both mods first:

```bash
modcrawl dep mods/example-mod.jar
modcrawl dep mods/other-mod.jar
```

If both declare the same library at different versions, the collision is a real
conflict. If one JAR only bundles it for convenience, removing the bundled copy
is not possible without rebuilding the mod, so keep the newer mod and look for
an update.

## What counts as a duplicate

`dupes` compares `.class` entries by path inside the archive. Resources, assets
and metadata files are ignored, because they overlap constantly and rarely
cause the crash. Use [`classes`](/docs/classes) when you need the full class
list for one JAR, or [`grep`](/docs/grep) to trace a specific reference.
