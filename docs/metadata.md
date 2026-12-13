---
title: "Metadata"
seoTitle: "Read Minecraft mod and plugin metadata"
description: "Read the id, name, version, authors, license, environment, dependencies and links that a Minecraft mod or plugin declares about itself."
topics:
  - "CLI"
  - "Metadata"
section: "Analysis"
updated: "2026-12-12 UTC-4"
---

`metadata` prints what a mod or plugin declares about itself, such as its id or
name, version, authors, license, side, and dependencies.

A JAR that declares several mods prints one block per mod, so nothing is hidden
behind the first entry.

## Usage

```bash
modcrawl metadata MyMod.jar
modcrawl metadata mods/
modcrawl metadata mods/ --json
```

`metadata` also accepts `-j, --json` and the scanning options shared by every
command; see [`commands`](/docs/commands).

In a terminal, long runs are paged by whole JAR reports, 4 per page by default;
a pipe gets every report unless `--page` or `--per-page` is passed. Use
`--page <N>` to pick a page, `--per-page <N>` to change the size, or
`--no-paging` to print every report. A page never splits a JAR's blocks.

## Reading a block

One JAR prints one or more blocks. A JAR that declares several mods gets one
block per mod.

The first line is the mod name and version. `PROJECT` starts with the
normalized `LOADER` and `SIDE`, then the fields the metadata declares. `LINKS`
collects contact URLs, and `DEPENDENCIES` lists the declared dependencies.

```bash
modcrawl metadata appleskin-fabric-mc1.20.1-2.5.2.jar
```

```text
  AppleSkin  2.5.2+mc1.20.1

  PROJECT
    LOADER       Fabric
    SIDE         both
    ID           appleskin
    DESCRIPTION  Adds various food-related HUD improvements
    AUTHORS      squeek502
    LICENSE      Unlicense

  LINKS
    SOURCES   https://github.com/squeek502/AppleSkin
    HOMEPAGE  https://minecraft.curseforge.com/projects/appleskin

  DEPENDENCIES
    required  fabric-api    *
    required  fabricloader  >=0.14.21
```

For Fabric and Quilt, `Environment *` means both sides and is shown as `both`;
`client` and `server` are the other common values.

With more than one JAR, the bracketed path starts each block and a rule
separates adjacent blocks, so a folder scan keeps them apart:

```bash
modcrawl metadata mods/
```

```text
[ mods/appleskin.jar ]

  AppleSkin  2.5.2+mc1.20.1

  PROJECT
  ...

────────────────────────────────────────────────────────────
[ mods/sodium.jar ]
```

Dependency rows start with the kind, so every row says whether it is `required`
or not; the kind keeps its color. Forge and NeoForge also show the side when a
dependency declares one, as `client`, `server`, or `both`. See [`dep`](/docs/dep)
for the kinds.

## Field names by loader

Each loader prints its own field names, so the same information can appear under
a different label. `LOADER` and `SIDE` are normalized labels shown in `PROJECT`;
the rest of this table covers the loader's own field names. Use it to find the
same information in a block from a loader you do not usually read. `—` means the
loader does not print that information as a field.

| Information    | Fabric        | Quilt          | Forge and NeoForge | Forge (legacy) | Plugins                                         |
| -------------- | ------------- | -------------- | ------------------ | -------------- | ----------------------------------------------- |
| ID             | `ID`          | `ID`           | `Mod ID`           | `Mod ID`       | `Name` (Bukkit, Bungee, Paper), `ID` (Velocity) |
| Name           | —             | `Name`         | —                  | `Name`         | `Name`                                          |
| Authors        | `Authors`     | `Contributors` | `Authors`          | `Authors`      | `Authors`                                       |
| License        | `License`     | `License`      | `License`          | —              | —                                               |
| Provides       | `Provides`    | `Provides`     | —                  | —              | `Provides`                                      |
| Loader version | —             | —              | `Loader Version`   | —              | —                                               |
| Entry point    | —             | —              | —                  | —              | `Main`                                          |

Fabric, Forge, and NeoForge put the mod name on the first line of the block, not
in a field. Bukkit, Bungee, and Paper have no separate id field; `Name` is both
the id and the display name, while Velocity prints `ID` and `Name`. `Client side
only` appears only when a Forge or NeoForge mod declares it; when it is `true`,
it becomes the normalized `SIDE` row in `PROJECT`.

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

With several JARs, the output is an array. The paging flags do not change the
JSON: it always contains every report, even when the text view is paged.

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
