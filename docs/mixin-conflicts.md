---
title: "Find mixin conflicts"
seoTitle: "Find Minecraft mixin conflicts"
description: "Find two Minecraft mods that mix into the same class or method, the usual cause of a crash before the main menu, and confirm the overlap."
topics:
  - "CLI"
  - "Mixins"
section: "Guides"
updated: "2026-12-09 UTC-4"
---

A mixin patches another class at load time. When two mods patch the same class
or the same method, the result can be a crash before the main menu, a silent
behaviour change, or an error that names neither mod. `modcrawl mixins` reads
the annotations and shows where the patches overlap.

## List every target

```bash
modcrawl mixins mods/
```

Each JAR is listed with the classes it mixes into. Read this first to see which
mods touch the same part of the game.

## Find shared targets

```bash
modcrawl mixins mods/ --overlaps
```

This groups targets that more than one JAR mixes into. A shared class is not
always a bug, especially for common hooks, but it is where to look first.

## Narrow down to method-level conflicts

```bash
modcrawl mixins mods/ --conflicts
```

This compares injectors that land on the same target method, which is much more
likely to break than two mixins that only touch different methods of the same
class. The output names the target and the mods involved.

## Read the result

If two mods mix into the same method, update one of them first. Mixin conflicts
are usually fixed upstream, and forcing a load order only hides the problem.
When no update exists, remove one of the two mods and confirm the crash is gone.

`mixins` only reads class files. It does not load the game, so it is safe to run
on a broken pack. See the [`mixins` reference](/docs/mixins) for the full
output, `--pairs` and the JSON shape.
