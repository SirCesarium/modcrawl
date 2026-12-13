---
title: "Filter"
seoTitle: "Filter Minecraft mods by loader and side"
description: "Select Minecraft mods and plugins by loader, side, id, author, archive features or dependency relations, then print paths or run a command per match."
topics:
  - "CLI"
  - "Loaders"
  - "Sides"
  - "Dependencies"
section: "Analysis"
updated: "2026-12-11 UTC-4"
---

`filter` selects JARs by what they are, what they ship, or how they relate to
each other. It prints the matches, prints only their paths, or runs a command
once per match. It combines the work of [`loader`](/docs/loader),
[`side`](/docs/side), and [`dep`](/docs/dep) so a mixed directory can be
organized or cleaned with one pass.

> [!WARNING]
> The `--side` predicate relies on `side`, a heuristic, **not a guarantee**.
> `both` usually means "not proven one-sided", not "runs on both sides", and
> most server-side mods land there. `client` is high-confidence but can still
> be wrong for a mod that runs on both sides; `server` is rare. It is right
> _most of the time_, but prefer a reversible step: use **`mv` instead of
> `rm`** with `--exec` so you can undo a bad match.
>
> **Cross-check with [Modrinth](https://modrinth.com)**, where authors publish
> the loader and environment; it can improve accuracy. Treat that data as a
> hint too, because some authors mark Fabric mods as NeoForge when they only
> work through [Sinytra Connector](https://connector.sinytra.org/), or declare
> the wrong side.

## Usage

```bash
modcrawl filter mods/
modcrawl filter mods/ --loader fabric
modcrawl filter mods/ --side client
modcrawl filter mods/ --loader fabric --side client
modcrawl filter mods/ --has-mixins
modcrawl filter mods/ --depends-on fabric-api
modcrawl filter mods/ --orphans-of sodium
```

With no predicate, every JAR is selected, like `find` without an expression.

## Options

`filter` combines three groups of predicates.

### Loader, side, and identity

| Option              | Meaning                                                                              |
| ------------------- | ------------------------------------------------------------------------------------ |
| `--loader <LOADER>` | Keep JARs whose detected loader is `LOADER`. Repeatable.                             |
| `--side <SIDE>`     | Keep JARs classified as `SIDE`. Repeatable.                                          |
| `--id <ID>`         | Keep JARs that declare `ID` as their own mod or plugin id. Repeatable.               |
| `--author <TEXT>`   | Keep JARs with an author whose name contains `TEXT`, case-insensitively. Repeatable. |
| `--entry <GLOB>`    | Keep JARs with an outer archive entry matching `GLOB`. Repeatable.                   |

The loader values are the same ids `loader --json` reports: `fabric`, `quilt`,
`forge`, `forge_legacy`, `neoforge`, `bukkit`, `paper`, `bungee`, `velocity`,
and `unknown`.

The side values are `client`, `server`, `both`, and `unknown`.

`--id` matches declared identities only. A `provides` alias (Fabric, Quilt,
Bukkit, Paper, or Velocity) is a capability used to resolve dependencies, not a
second id.

`--entry` sees the outer archive's entries. `*` matches any characters, including
`/`, so `--entry 'com/example/*'` can select a package without listing every
class. Embedded JARs are not searched; use [`grep`](/docs/grep) for their
contents.

### Archive features

| Option                 | Selects JARs that                                                          |
| ---------------------- | -------------------------------------------------------------------------- |
| `--has-mixins`         | ship a `*.mixins.json` configuration, including one inside an embedded JAR |
| `--has-jij`            | embed another JAR (alias: `--has-jar-in-jar`)                              |
| `--has-datapack`       | contain a `data/` payload                                                  |
| `--has-resourcepack`   | contain an `assets/` payload                                               |
| `--has-access-widener` | ship or declare an access widener                                          |
| `--has-services`       | declare `META-INF/services` providers                                      |
| `--has-native`         | ship a native library (`.so`, `.dll`, or `.dylib`)                         |

### Dependencies and findings

| Option                 | Meaning                                                                  |
| ---------------------- | ------------------------------------------------------------------------ |
| `--depends-on <ID>`    | Keep JARs that depend on `ID`. Repeatable.                               |
| `--dependency-of <ID>` | Keep JARs that `ID` depends on. Repeatable.                              |
| `--transitive`         | Follow the chain instead of one hop.                                     |
| `--orphans-of <ID>`    | Keep JARs that would be orphaned if `ID` were removed. Repeatable.       |
| `--include-target`     | Include the orphan target itself.                                        |
| `--include-optional`   | Count optional, recommended, and suggested dependencies as edges.        |
| `--missing-deps`       | Keep JARs with required dependencies outside the scanned set.            |
| `--incompatible`       | Keep both sides of a declared incompatibility.                           |
| `--duplicate-id`       | Keep JARs that declare an id shared with another JAR of the same loader. |
| `--mixin-overlap`      | Keep JARs that share a mixin target with another JAR.                    |

`--orphans-of` follows the cleanup direction: removing a mod makes the
dependencies only it still used unused. `--include-target` adds the removed mod
back to the result so you can see the whole subtree in one pass.

`--dependency-of` and `--orphans-of` fail with a usage error when the id is not
in the scanned set, because the answer would always be empty. `--depends-on`
accepts an id from outside the set.

`--transitive` affects `--depends-on` and `--dependency-of`. Using it without
one of those flags (or `--orphans-of`) is a usage error. `--orphans-of` always
follows the cascade, so `--transitive` adds nothing there.

`--missing-deps` looks at required dependencies only. Platform ids such as
`minecraft`, `forge`, and `fabricloader` never count as missing. Use
`--include-optional` to make optional edges count for the dependency and orphan
queries; it does not turn an optional dependency into a missing one.

Repeating a flag ORs its values; different flags combine with AND:

```bash
# Fabric or Quilt, and client-only.
modcrawl filter mods/ --loader fabric --loader quilt --side client

# Client-only JARs that also ship a mixin configuration.
modcrawl filter mods/ --side client --has-mixins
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

Move a mod together with the dependencies that only it used:

```bash
modcrawl filter mods/ --orphans-of sodium --include-target \
  --exec mv -v -- {} mods-removed/
```

List the NeoForge mods a folder keeps:

```bash
modcrawl filter mods/ --loader neoforge --paths
```

## Reading the output

The default output is a table:

```text
MATCHED  3 files

FILE                 TYPE      SIDE
mods/sodium.jar      Fabric    client
mods/appleskin.jar   Fabric    both
mods/create.jar      NeoForge  both
```

When any predicate beyond loader and side is active, `KIND` and `VALUE` carry
the reason and the file repeats once per reason:

```text
MATCHED  2 files

FILE             TYPE    SIDE    KIND         VALUE
mods/indium.jar  Fabric  client  missing dep  fabric-renderer-api-v1
mods/indium.jar  Fabric  client  missing dep  sodium
mods/iris.jar    Fabric  client  missing dep  sodium
```

Missing and incompatible findings are red; every other reason is secondary
text.

When nothing matches, the table is empty and a note is written to standard
error. `--paths`, `--print0`, and `--exec` stay silent when there is no match.

## JSON

`filter --json` always prints an array:

```json
[
  {
    "file": "mods/indium.jar",
    "type": "fabric",
    "side": "client",
    "ids": ["indium"],
    "matches": [{ "kind": "depends_on", "value": "sodium" }]
  }
]
```

`ids` lists every identity the JAR declares, without `provides` aliases.
`matches` is empty when no predicate beyond loader and side was active.

## Errors

An unreadable or invalid archive is reported on standard error, the remaining
files are still processed, and the command exits with status 1. A command run
through `--exec` that fails also marks the run as failed.

`filter` cannot select from a JAR archive piped on standard input: it acts on
paths. A piped newline-separated list of paths works as usual.

An unknown id passed to `--dependency-of` or `--orphans-of`, or a flag
combination the command cannot interpret, exits with status 2.

## Related

- [`loader`](/docs/loader): report the detected platform.
- [`side`](/docs/side): report where a mod runs.
- [`dep`](/docs/dep): report the dependencies of one JAR.
- [`graph`](/docs/graph): resolve ids, aliases, and dependencies across JARs from Rust.
- [`commands`](/docs/commands): shared inputs, scanning, and exit status.
