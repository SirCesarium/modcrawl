---
title: "Commands"
seoTitle: "modcrawl command reference"
description: "See what every modcrawl command reports, which inputs and options they share, how directory scanning works and what the exit codes mean."
topics:
  - "CLI"
  - "Commands"
section: "Getting Started"
updated: "2026-12-10 UTC-4"
---

Each command answers one kind of question about the JARs you give it. They all
accept files and directories, can read a list of paths from standard input, and
support `--json`.

## Commands

| Command                      | Aliases                     | Answers                                                                                              |
| ---------------------------- | --------------------------- | ---------------------------------------------------------------------------------------------------- |
| [`metadata`](/docs/metadata) | `meta`, `md`                | What does the mod or plugin say about itself?                                                        |
| [`loader`](/docs/loader)     | `t`, `ty`, `type`           | Which loader or plugin platform owns the JAR?                                                        |
| [`dep`](/docs/dep)           | `d`, `deps`, `dependencies` | Which dependencies are declared, and which JARs are bundled?                                         |
| [`side`](/docs/side)         | `sd`                        | Is it `client`, `server`, `both`, or `unknown`?                                                      |
| [`filter`](/docs/filter)     | —                           | Which JARs match these loader, side, feature, or dependency predicates?                              |
| [`classes`](/docs/classes)   | `c`, `cls`                  | Which classes does it ship, and which Java version do they target?                                   |
| [`grep`](/docs/grep)         | `g`, `search`               | Which constant-pool entries contain this string?                                                     |
| [`mixins`](/docs/mixins)     | `m`, `mixin`                | Which targets do its mixins touch, which overlap across JARs, and which inject into the same method? |
| [`dupes`](/docs/dupes)       | `dp`, `duplicate`           | Which classes appear in more than one JAR, and which copies differ?                                  |

## Inputs

A command accepts one or more paths. A path may name a JAR or a directory.

With no path, or with a lone `-`, the command reads standard input:

- A JAR archive on the stream is read as one archive; anything else is read as
  a newline-separated list of paths.
- If standard input is a terminal, the command reports a usage error instead of
  waiting.

`dupes` and `filter` are exceptions: they label and act on archives by path, so
they accept JAR paths or a piped list of paths, but not a JAR archive on
standard input.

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

| Command    | One JAR                                  | Several JARs         |
| ---------- | ---------------------------------------- | -------------------- |
| `metadata` | object                                   | array                |
| `dep`      | object                                   | array                |
| `loader`   | object for a named file, array otherwise | array                |
| `side`     | array                                    | array                |
| `filter`   | array                                    | array                |
| `classes`  | array                                    | array                |
| `grep`     | array                                    | array                |
| `mixins`   | array                                    | array                |
| `dupes`    | depends on the flags                     | depends on the flags |

`classes`, `grep`, and `mixins` merge results from every input into one array,
and an entry does not record which JAR it came from. Classes inside embedded
JARs keep their `<jar>!/<entry>` prefix.

`grep --limit` only truncates the text output; `--json` returns every match.
`mixins --overlaps --json` returns the overlap report instead of the per-JAR
entries; `--pairs` and `--conflicts` replace it with their own reports.
`dupes --count` wins over `--by-class` and `--all`; with `--json` it prints a
totals object. `dupes --all` only changes the text view; JSON otherwise includes
every duplicate.

Colors are stripped automatically when output is piped or redirected.

## Errors

An unreadable or invalid archive fails for that input and is reported on
standard error. With several inputs the remaining files are still processed, and
the command exits with status 1.

`filter --exec` also marks the run as failed when one of its commands exits with
a non-zero status.

`classes`, `grep`, and `mixins` skip a class file that cannot be parsed or that
exceeds the 32 MB class-size limit, and print a warning with the class name and
the reason:

```text
warning: MyMod.jar: 1 class file(s) could not be parsed
  com/example/Broken.class: unexpected end of input
```

Without `--strict` the command still succeeds. With `--strict` it exits with
status 1 after listing the classes it did parse.

By default, `grep` and `mixins` read a class's bytes only to decide whether it
can contain a match, so a broken class that cannot match is not parsed or
reported. `--strict` parses every class and reports every failure.

## Shell JARs

JarJar-style shells keep the real mod inside an embedded JAR. When the outer
archive has no metadata of its own, `loader`, `metadata`, and `dep` read the
first embedded JAR that carries some, so the report describes the inner mod.

## Limits

- A metadata file is capped at 10 MB.
- A class file is capped at 32 MB; larger classes are skipped.
- Standard input is capped at 256 MB.

## Exit status

| Status | Meaning                                                                                                                                                    |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0`    | Every input was processed.                                                                                                                                 |
| `1`    | One or more inputs failed, or `--strict` found a class file it could not parse.                                                                            |
| `2`    | The invocation itself was invalid: no input, a terminal on standard input, an oversized stream, or `dupes`/`filter` given a JAR archive on standard input. |

A broken pipe, such as `modcrawl metadata mods/ | head`, is not an error.

## Help

`modcrawl --help` lists every command, `modcrawl <command> --help` lists its
options, and `modcrawl --version` prints the version.
