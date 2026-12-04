---
title: "Commands"
description: "What each command reports, plus the inputs and options they all accept."
topics:
  - "CLI"
  - "Commands"
section: "Getting Started"
---

Each command tells you one thing about a JAR. They all accept files and
directories, can read a list of paths from standard input, and support `--json`.

## Commands

| Command | Aliases | Answers |
| --- | --- | --- |
| [`metadata`](/docs/metadata) | `meta`, `md` | What does the mod or plugin say about itself? |
| [`loader`](/docs/loader) | `t`, `ty`, `type` | Which loader or plugin platform owns the JAR? |
| [`dep`](/docs/dep) | `d`, `deps`, `dependencies` | Which dependencies are declared, and which JARs are bundled? |
| [`side`](/docs/side) | `sd` | Is it `client`, `server`, `both`, or `unknown`? |
| [`classes`](/docs/classes) | `c`, `cls` | Which classes does it ship, and which Java version do they target? |
| [`grep`](/docs/grep) | `g`, `search` | Which constant-pool entries contain this string? |
| [`mixins`](/docs/mixins) | `m`, `mixin` | Which targets do its mixins touch, and which overlap across JARs? |
| [`dupes`](/docs/dupes) | `dp`, `duplicate` | Which classes appear in more than one JAR? |

## Inputs

A command accepts one or more paths. A path may name a JAR or a directory.

With no path, or with a lone `-`, the command reads standard input:

- A JAR archive on the stream is read as one archive; anything else is read as
  a newline-separated list of paths.
- Standard input is capped at 256 MB.
- If standard input is a terminal, the command reports a usage error instead of
  waiting.

`dupes` is the exception: it compares paths, so it accepts JAR paths or a piped
list of paths, but not a JAR archive on standard input.

## Directory scanning

A directory contributes its direct `.jar` children unless you ask for more. The
extension match is case-insensitive, and each directory's entries are sorted by
name.

- `-r, --recursive`: walk subdirectories.
- `--depth <N>`: stop after `N` levels; implies `--recursive`, and `1` means
  direct children only.
- `--exclude <PATTERN>`: skip files and folders whose name matches; `*` matches
  any characters, the match is case-sensitive, and the flag is repeatable.

Symbolic links to directories are followed. Files named explicitly on the
command line keep the order you gave them.

## JSON

`-j, --json` replaces the text output with JSON on standard output. Errors still
go to standard error, so a piped JSON document stays clean.

The shape depends on the command:

| Command | One input | Several inputs |
| --- | --- | --- |
| `metadata` | object | array |
| `dep` | object | array |
| `loader` | object when one file is named | array |
| `side` | array | array |
| `classes` | array | array |
| `grep` | array | array |
| `mixins` | array | array |
| `dupes` | depends on the flags | depends on the flags |

`classes`, `grep`, and `mixins` flatten their results: the JSON array has no
field naming the source JAR. Classes from embedded JARs still carry their
`<jar>!/<entry>` prefix.

`grep --limit` only truncates the text output; `--json` returns every match.
`mixins --overlaps --json` returns the overlap report instead of the per-JAR
entries. `dupes --count` wins over `--by-class` when both are combined with
`--json`.

Colors are stripped automatically when output is piped or redirected.

## Exit status

| Status | Meaning |
| --- | --- |
| `0` | Every input was processed. |
| `1` | One or more inputs failed, or `--strict` found a class file it could not parse. |
| `2` | The invocation itself was invalid: no input, a terminal on standard input, an oversized stream, or `dupes` given a JAR archive on standard input. |

A broken pipe, such as `modcrawl metadata mods/ | head`, is not an error.

## Help

```bash
modcrawl --help
modcrawl dep --help
modcrawl --version
```

## Next

Start with [`metadata`](/docs/metadata). It tells you what a JAR says about
itself, and every other answer builds on that.
