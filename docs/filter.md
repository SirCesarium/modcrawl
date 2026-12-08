---
title: "Filter"
description: "Select JARs by loader and side, print their paths, or run a command on each match."
topics:
  - "CLI"
  - "Loaders"
  - "Sides"
section: "Analysis"
---

`filter` selects JARs by their detected loader and classified side. It prints
the matches, prints only their paths, or runs a command once per match. It
combines the work of [`loader`](/docs/loader) and [`side`](/docs/side) so a
mixed directory can be cleaned with one pass.

## Usage

```bash
modcrawl filter mods/
modcrawl filter mods/ --loader fabric
modcrawl filter mods/ --side client
modcrawl filter mods/ --loader fabric --side client
```

With no `--loader` and no `--side`, every JAR is selected, like `find` without
a predicate.

## Options

| Option | Meaning |
| --- | --- |
| `--loader <LOADER>` | Keep JARs whose detected loader is `LOADER`. Repeatable. |
| `--side <SIDE>` | Keep JARs classified as `SIDE`. Repeatable. |
| `--json` | Print the matches as JSON. |
| `--paths` | Print only the matched paths, one per line. |
| `-0, --print0` | Print paths separated by NUL instead of newline. Implies `--paths`. |
| `--exec <COMMAND>...` | Run `COMMAND` once per match. Everything after `--exec` is the command. |

`--json`, `--paths`, `--print0`, and `--exec` are output modes: only one may be
used per run. `--paths` and `--print0` can be combined.

The loader values are the same ids `loader --json` reports: `fabric`, `quilt`,
`forge`, `forge_legacy`, `neoforge`, `bukkit`, `paper`, `bungee`, `velocity`,
and `unknown`.

The side values are `client`, `server`, `both`, and `unknown`.

Repeating a flag ORs its values; different flags combine with AND:

```bash
# Fabric or Quilt, and client-only.
modcrawl filter mods/ --loader fabric --loader quilt --side client
```

## Paths

`--paths` is the composable primitive when you want to act on the matches with
your own tools:

```bash
modcrawl filter mods/ --loader fabric --paths
modcrawl filter mods/ --side client --print0 | xargs -0 ls -l
```

Paths are printed exactly as they were found, so they stay usable with `mv`,
`rm`, `chmod`, and the rest.

`-0` is the short form of `--print0`. It terminates every path with a NUL byte
instead of a newline and turns on path output. A NUL cannot appear inside a
path, so names that contain spaces, quotes, or even line breaks survive the
pipe intact:

```bash
# Unsafe when a file name contains a newline
modcrawl filter mods/ --side client --paths | xargs rm -v

# Safe
modcrawl filter mods/ --side client -0 | xargs -0 rm -v
```

## Running a command

`--exec` runs a command once per matched JAR. Put the paths and filters before
`--exec`, because everything after it belongs to the command:

```bash
modcrawl filter mods/ --loader fabric --exec mv -v -- {} {}.disabled
```

In each argument, `{}` is replaced by the JAR path. The path is appended as the
last argument when no argument contains `{}`:

```bash
modcrawl filter mods/ --side client --exec rm -v --
```

`--exec` does not use a shell, so spaces in paths are safe and the command runs
exactly as written. Use a shell explicitly when you need shell logic:

```bash
modcrawl filter mods/ --side client \
  --exec sh -c 'mv -v -- "$1" "$1.disabled"' sh {}
```

## Cleaning examples

Remove Fabric mods from a NeoForge folder. Review the list first:

```bash
modcrawl filter mods/ --loader fabric
```

Then move them out of the folder:

```bash
mkdir -p mods-removed
modcrawl filter mods/ --loader fabric --exec mv -v -- {} mods-removed/
```

Disable client-only mods on a server:

```bash
modcrawl filter mods/ --side client --exec mv -v -- {} {}.disabled
```

List the NeoForge mods a folder keeps:

```bash
modcrawl filter mods/ --loader neoforge --paths
```

## Reading the output

The default output is a table:

```text
FILE                              TYPE    SIDE
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
mods/sodium.jar                   Fabric  client
mods/appleskin.jar                Fabric  both
mods/create.jar                   NeoForge both
```

When nothing matches, the table is empty and a note is written to standard
error. `--paths`, `--print0`, and `--exec` stay silent when there is no match.

## JSON

`filter --json` always prints an array:

```json
[
  {
    "file": "mods/sodium.jar",
    "type": "fabric",
    "side": "client"
  }
]
```

## Errors

An unreadable or invalid archive is reported on standard error, the remaining
files are still processed, and the command exits with status 1. A command run
through `--exec` that fails also marks the run as failed.

`filter` cannot select from a JAR archive piped on standard input: it acts on
paths. A piped newline-separated list of paths works as usual.

## Related

- [`loader`](/docs/loader): report the detected platform.
- [`side`](/docs/side): report where a mod runs.
- [`commands`](/docs/commands): shared inputs, scanning, and exit status.
