---
title: "Sides"
seoTitle: "Check if a Minecraft mod is client or server"
description: "Classify a Minecraft mod or plugin as client, server, both or unknown from its metadata, mixin configs and bytecode annotations."
topics:
  - "CLI"
  - "Sides"
section: "Analysis"
updated: "2026-12-11 UTC-4"
---

`side` classifies where a mod or plugin runs: `client`, `server`, `both`, or
`unknown`.

A mod that only declares its side in code is still classified, so the result
does not depend on a well-formed manifest.

> [!WARNING]
> `side` is a heuristic, **not a guarantee**. `both` usually means "not proven
> one-sided", not "runs on both sides", and most server-side mods land there.
> `client` is high-confidence but can still be wrong for a mod that runs on
> both sides; `server` is rare. It is right _most of the time_, but prefer a
> reversible step: use **`mv` instead of `rm`** in `modcrawl filter` so you can
> undo a bad match.
>
> **Cross-check with [Modrinth](https://modrinth.com)**, where authors publish
> the loader and environment; it can improve accuracy. Treat that data as a
> hint too, because some authors mark Fabric mods as NeoForge when they only
> work through [Sinytra Connector](https://connector.sinytra.org/), or declare
> the wrong side.

## Usage

```bash
modcrawl side sodium.jar
modcrawl side mods/
modcrawl side mods/ --json
```

## Options

`side` has no options of its own. It accepts `-j, --json` and the scanning
options shared by every command; see [`commands`](/docs/commands).

## Reading the output

One named file prints its side alone:

```bash
modcrawl side sodium-fabric-0.5.8.jar
```

```text
client
```

A directory, or several paths, prints the side first, one line per JAR:

```text
SIDES  3 files
client   mods/sodium.jar
both     mods/create.jar
server   mods/chunky.jar
```

## How a side is decided

Loader metadata comes first. Server plugins are always `server`; Fabric and
Quilt read their `environment` fields, then their entrypoints; Forge and
NeoForge read `clientSideOnly`, then a per-mod `side`, then the sides their
dependencies declare. Legacy Forge has no side field.

When the metadata says nothing, `side` checks `*.mixins.json` configs and then
class-level `@Mod`, `@OnlyIn`, and `@SideOnly` annotations. A JAR with metadata
for two loaders also uses the other loader's explicit side when its own is
inconclusive.

A mod classified `both` narrows to `client` only when the archive looks
client-only: either every mixin sits in a `client` section (at least one), or the
archive ships no mixin config and every non-empty entrypoint is client-side. In
both cases there is no `data/` payload, no entrypoint runs on both sides, and no
class references `net/minecraft/server/`. Entrypoint keys with an empty list are
ignored because they register nothing. This is still a heuristic; the absence of
server references does not prove a mod never runs server-side code. Any contrary
evidence keeps `both`; a false `client` would drop a mod a server needs.

## JSON

`side --json` always prints an array, even for one file:

```json
[
  {
    "file": "sodium-fabric-0.5.8.jar",
    "side": "client"
  }
]
```

The side values are lowercase: `client`, `server`, `both`, and `unknown`.

The JSON does not repeat the detected loader. Use [`loader`](/docs/loader) when
you need it.

## Related

- [`loader`](/docs/loader): the platform that owns the JAR.
- [`filter`](/docs/filter): select JARs by loader, side, features, or dependencies.
- [`metadata`](/docs/metadata): the fields the classification reads.
- [`mixins`](/docs/mixins): the mixin targets behind the mixin fallback.
