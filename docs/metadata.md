---
title: "Metadata"
seoTitle: "Read Minecraft mod and plugin metadata"
description: "Read the id, name, version, authors, license, environment, dependencies and links that a Minecraft mod or plugin declares about itself."
topics:
  - "CLI"
  - "Metadata"
section: "Analysis"
updated: "2026-12-09 UTC-4"
---

`metadata` prints what a mod or plugin declares about itself, such as its id or
name, version, authors, license, side, and dependencies.

A JAR that declares several mods prints one block per mod, so nothing is hidden
behind the first entry.

## Usage

```bash
modcrawl metadata MyMod.jar
modcrawl metadata mods/ --json
```

## Reading a block

One JAR prints one or more blocks. A JAR that declares several mods gets one
block per mod. With more than one JAR, a separator and the file path appear
before each JAR's blocks.

The first line of a block is the loader label and the mod name.

```bash
modcrawl metadata appleskin-fabric-mc1.20.1-2.5.2.jar
```

```text
Fabric AppleSkin

FIELD        VALUE
ID           appleskin
Version      2.5.2+mc1.20.1
Description  Adds various food-related HUD improvements
Authors      squeek502
License      Unlicense
Environment  *
Sources      https://github.com/squeek502/AppleSkin
Homepage     https://minecraft.curseforge.com/projects/appleskin

DEPENDS       VERSION    KIND
fabric-api    *          required
fabricloader  >=0.14.21  required
```

For Fabric and Quilt, `Environment *` means both sides; `client` and `server`
are the other common values.

The `DEPENDS` table lists the declared dependencies, with the version range and
the dependency kind. Forge and NeoForge add a `SIDE` column when a dependency
declares one; it shows `client`, `server`, or `both`. See [`dep`](/docs/dep) for
the kinds.

## Field names by loader

Each loader prints its own field names, so the same information can appear under
a different label. This table covers the fields most likely to differ; use it to
find the same information in a block from a loader you do not usually read.
`—` means the loader does not print that information as a field.

| Information    | Fabric        | Quilt          | Forge and NeoForge | Forge (legacy) | Plugins                                         |
| -------------- | ------------- | -------------- | ------------------ | -------------- | ----------------------------------------------- |
| ID             | `ID`          | `ID`           | `Mod ID`           | `Mod ID`       | `Name` (Bukkit, Bungee, Paper), `ID` (Velocity) |
| Name           | —             | `Name`         | —                  | `Name`         | `Name`                                          |
| Authors        | `Authors`     | `Contributors` | `Authors`          | `Authors`      | `Authors`                                       |
| Side           | `Environment` | `Environment`  | `Client side only` | —              | —                                               |
| License        | `License`     | `License`      | `License`          | —              | —                                               |
| Loader         | —             | —              | `Loader`           | —              | —                                               |
| Loader version | —             | —              | `Loader Version`   | —              | —                                               |
| Entry point    | —             | —              | —                  | —              | `Main`                                          |

Fabric, Forge, and NeoForge put the mod name on the first line of the block, not
in a field. Bukkit, Bungee, and Paper have no separate id field; `Name` is both
the id and the display name, while Velocity prints `ID` and `Name`. `Client side
only` appears only when a Forge or NeoForge mod declares it.

`Version` and `Description` use the same label in every loader, so they are not
listed. The table does not cover every field: Fabric and Quilt also print
`Sources` and `Homepage`, Forge prints `Display URL`, and Paper prints `Load`.

## JSON

`--json` prints one object for one file. `"type"` is the loader id, and the rest
of the object follows that loader's metadata format. The keys are the loader's
own, so they differ between loaders.

```bash
modcrawl metadata Chunky-Bukkit-1.5.66.jar --json
```

```json
{
  "type": "bukkit",
  "api-version": "1.13",
  "author": null,
  "authors": ["pop4959"],
  "depend": [],
  "description": "Pre-generates chunks, quickly, efficiently, and safely",
  "folia-supported": true,
  "load": "POSTWORLD",
  "loadbefore": [],
  "main": "org.popcraft.chunky.ChunkyBukkit",
  "name": "Chunky",
  "prefix": null,
  "softdepend": ["dynmap", "BlueMap", "squaremap", "WorldBorder"],
  "version": "1.5.66",
  "website": "https://www.spigotmc.org/resources/chunky.81534/"
}
```

The `type` value is the loader id that [`loader`](/docs/loader) reports.

Forge, NeoForge, and legacy Forge always put their mods in a `mods` array,
because the metadata file can describe more than one. Forge and NeoForge also
keep file-level fields such as `loaderVersion` and `license` at the top level.
Quilt nests `id` and `version` under `quilt_loader`, and fields such as `name`
and `contributors` under `quilt_loader.metadata`.

Legacy entries use `modid` and `name`; Forge and NeoForge entries use `modId` and
`displayName`.

```json
{
  "type": "forge_legacy",
  "mods": [
    {
      "modid": "appleskin",
      "name": "AppleSkin",
      "version": "1.0.14"
    }
  ]
}
```

With several JARs, the output is an array.

## JARs without metadata

If a JAR has no loader metadata and no embedded JAR with metadata, the command
reports the error on standard error and exits with status 1:

```text
$ modcrawl metadata library.jar
library.jar: Unsupported metadata format for library.jar
```

## Related

- [`loader`](/docs/loader): the platform that owns the JAR.
- [`dep`](/docs/dep): the dependencies the metadata declares.
- [`side`](/docs/side): the side the metadata implies.
