---
title: "Find client-only mods"
seoTitle: "Find client-only Minecraft mods"
description: "Identify client-only Minecraft mods in a server folder and move or disable them before launch, without unzipping every JAR by hand."
topics:
  - "CLI"
  - "Sides"
section: "Guides"
updated: "2026-12-09 UTC-4"
---

A dedicated server only needs mods that run on the server. Client-only mods
often load without an obvious error, then crash on startup or waste memory.
`modcrawl side` classifies every JAR as `client`, `server`, `both` or `unknown`
without launching the game.

## Classify the folder

```bash
modcrawl side mods/
```

The table lists each JAR with its side. `both` mods are required on the server
and must stay. `unknown` means modcrawl found no side signal, which is common
for very small mods and is not automatically an error.

## Preview what would go

`filter` uses the same classification and prints matches without touching the
files:

```bash
modcrawl filter mods/ --side client
```

Review the list. A mod marked `client` may still be needed by another mod as a
dependency, so remove it only when nothing else requires it.

## Move or disable the matches

`filter` never deletes anything by itself. It runs the command you give it once
per match:

```bash
mkdir -p mods-removed
modcrawl filter mods/ --side client --exec mv -v -- {} mods-removed/
```

To keep the files next to the others but stop the loader from reading them, add
a suffix instead:

```bash
modcrawl filter mods/ --side client --exec mv -v -- {} {}.disabled
```

Paths and filters go before `--exec`, because everything after it belongs to
the command.

## Why a mod is classified as client

`side` reads the environment field in the mod metadata, mixin configuration
files and bytecode annotations. When those disagree, the strongest signal wins.
A mod that only registers client code from Java is still detected, as long as
the reference is visible in the class files.

See the [`side` reference](/docs/side) for the full order of signals and the
JSON shape, or [`filter`](/docs/filter) for the rest of the selectors.
