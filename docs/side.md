---
title: "Sides"
seoTitle: "Check if a Minecraft mod is client or server"
description: "Classify a Minecraft mod or plugin as client, server, both or unknown from its metadata, mixin configs and bytecode annotations."
topics:
  - "CLI"
  - "Sides"
section: "Analysis"
updated: "2026-12-13 UTC-4"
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

When the metadata says nothing, `side` checks mixin configs and then class-level
`@Mod`, `@OnlyIn`, and `@SideOnly` annotations. Mixin configs come from the
`*.mixins.json` glob plus every config the loader declares: the `mixins` array of
`fabric.mod.json`, the `[[mixins]]` tables of `mods.toml`/`neoforge.mods.toml`,
and the `MixinConfigs` header of `META-INF/MANIFEST.MF`. Some mods name their
configs `mixins.<mod>.json`, so reading the declaration is the only way to see
them. A JAR with metadata for two loaders also uses the other loader's explicit
side when its own is inconclusive.

A mod classified `both` narrows to `client` only when the archive proves it is
client-only. The archive must either ship mixins that all sit in a `client`
section (at least one), or ship no mixin config and every non-empty entrypoint
must be client-side. In both cases there is no `data/` payload, no entrypoint
runs on both sides, and no class references `net/minecraft/server/`. Entrypoint
keys with an empty list are ignored because they register nothing.

NeoForge and modern Forge have one extra path: when every `@Mod` class is
restricted to the client, the mod is `client` even if `mods.toml` keeps the
default `BOTH` and some class mentions a server type. That code cannot
initialise on a dedicated server, so a stray server reference is not evidence of
running there. A `server` mixin section still keeps `both`; a `mixins` (common)
section does not, because client-only mods often use one for a shared class.

This is still a heuristic; the absence of server references does not prove a mod
never runs server-side code. Any other contrary evidence keeps `both`, because a
false `client` would drop a mod a server needs.

> [!NOTE]
> `both` is not a promise that a dedicated server will boot. Some client-only
> mods load client classes through paths the archive does not expose statically:
> a mixin config plugin, a coremod, or an unguarded client reference in a common
> class. Fabric filters client entrypoints, so it is safer than Forge; on Forge
> the risk concentrates in shaders, GUI and keyboard mods. For a server pack,
> keep `both` and use `filter --side server --side both`, and move rather than
> delete when you are unsure.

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
