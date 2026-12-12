---
title: "Loader"
seoTitle: "Minecraft mod loader detection"
description: "Detect whether a JAR is Fabric, Quilt, Forge, NeoForge, Paper, Spigot, Bukkit, Bungee or Velocity from its metadata files and nested archives."
topics:
  - "CLI"
  - "Loaders"
section: "Analysis"
updated: "2026-12-11 UTC-4"
---

`loader` reads the files that identify a mod or plugin and prints the platform
that owns the JAR.

Use it first when a JAR is not loading, or when a folder still mixes platforms.

## Usage

```bash
modcrawl loader MyMod.jar
modcrawl loader mods/
modcrawl loader mods/ --flat
modcrawl loader mods/ --json
```

`type` is an alias: `modcrawl type MyMod.jar` does the same thing.

## Options

| Option   | Meaning                                               |
| -------- | ----------------------------------------------------- |
| `--flat` | Print one row per JAR instead of grouping by loader.  |

`loader` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

## Detection

The first matching file wins. The order matters when a JAR ships metadata for
more than one platform.

| Metadata file                 | JSON id        | Text label     |
| ----------------------------- | -------------- | -------------- |
| `paper-plugin.yml`            | `paper`        | Paper          |
| `plugin.yml`                  | `bukkit`       | Bukkit         |
| `META-INF/neoforge.mods.toml` | `neoforge`     | NeoForge       |
| `META-INF/mods.toml`          | `forge`        | Forge          |
| `mcmod.info`                  | `forge_legacy` | Forge (legacy) |
| `fabric.mod.json`             | `fabric`       | Fabric         |
| `quilt.mod.json`              | `quilt`        | Quilt          |
| `velocity-plugin.json`        | `velocity`     | Velocity       |
| `bungee.yml`                  | `bungee`       | Bungee         |

A `META-INF/mods.toml` that identifies NeoForge, through its loader or a
NeoForge dependency, is reported as `neoforge` even though it uses the Forge
file name. A JAR that carries both `fabric.mod.json`
and `quilt.mod.json` is reported as Fabric.

A valid ZIP with no known metadata is `Unknown` in text and `"unknown"` in JSON.
That is a result, not an error.

## Reading the output

One named file prints a single line:

```bash
modcrawl loader appleskin-fabric-mc1.20.1-2.5.2.jar
```

```text
Fabric
```

A directory, or several paths, groups the JARs by loader:

```text
LOADERS  grouped by type

FABRIC
mods/appleskin.jar

NEOFORGE
mods/create.jar

BUKKIT
mods/chunky.jar
```

`--flat` keeps one row per JAR:

```text
LOADERS  3 files

TYPE      FILE
Fabric    mods/appleskin.jar
NeoForge  mods/create.jar
Bukkit    mods/chunky.jar
```

Several JAR archives concatenated on standard input are numbered:

```text
[1] Fabric
[2] NeoForge
```

## JSON

One named file produces one object:

```bash
modcrawl loader MyMod.jar --json
```

```json
{
  "file": "MyMod.jar",
  "type": "fabric"
}
```

A directory or several paths produces an array:

```json
[
  {
    "file": "mods/appleskin.jar",
    "type": "fabric"
  },
  {
    "file": "mods/create.jar",
    "type": "neoforge"
  }
]
```

A streamed archive uses `<stdin>` as its file name. A concatenated stream uses
`<stdin:1>`, `<stdin:2>`, and so on.

The `type` values are the ids listed above, plus `unknown`:
`fabric`, `quilt`, `forge`, `forge_legacy`, `neoforge`, `bukkit`, `paper`,
`bungee`, `velocity`, and `unknown`.

## Related

- [`metadata`](/docs/metadata): what the detected platform declares.
- [`side`](/docs/side): where the detected mod or plugin runs.
- [`filter`](/docs/filter): select JARs by loader, side, features, or dependencies.
- [`dep`](/docs/dep): what the detected mod or plugin needs.
