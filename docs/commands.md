---
title: "Commands"
seoTitle: "modcrawl command reference"
description: "See what every modcrawl command reports, which inputs and options they share, how directory scanning works and what the exit codes mean."
topics:
  - "CLI"
  - "Commands"
section: "Getting Started"
updated: "2026-12-12 UTC-4"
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

## Paging

Commands that can print long listings split their human-readable output into
pages. While everything fits on one page, the output is printed whole and has
no footer. Paging only applies when stdout is a terminal; a pipe or a file
receives the complete output. Passing `--page` or `--per-page` opts into paging
even when stdout is redirected.

| Command    | One page contains  | Default |
| ---------- | ------------------ | ------- |
| `classes`  | class rows         | 20      |
| `grep`     | match rows         | 40      |
| `mixins`   | table rows         | 25      |
| `dupes`    | pair or class rows | 25      |
| `metadata` | whole JAR reports  | 4       |
| `dep`      | whole JAR reports  | 8       |

- `--page <N>` prints one page, starting at 1. A page past the end prints the
  last page.
- `--per-page <N>` changes how many rows or JAR reports a page holds.
- `--no-paging` prints everything on one page.

A table page never splits a row, and `metadata` and `dep` never split a JAR
report. When a page starts inside a table, its JAR banner and column headers are
repeated. The footer names the page and the range:

```text
Page 2/184  ·  21-40 of 3669 classes  ·  prev: --page 1  ·  next: --page 3
```

`--json` ignores the paging flags and returns every entry.

`grep --limit <N>` caps matches per JAR in both text modes, before paging; it is
not a page-size flag. `grep --quiet` and `mixins --quiet` are never paginated.

## Filtering class paths

`classes --match <TEXT>` and `grep --class <TEXT>` keep only class paths that
contain `TEXT`. `grep` also accepts `--match` as an alias. The match is literal,
case-sensitive, and repeatable; several flags combine with OR. `classes`
matches the full class path, while `grep` matches the `.class` entry that holds
the constant-pool value. The filter applies to text and JSON, before counts and
pages are computed.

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

Paging flags only change the text output; `--json` returns every match or entry.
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
