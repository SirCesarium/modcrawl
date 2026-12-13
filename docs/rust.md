---
title: "Rust library"
seoTitle: "Minecraft mod analysis from Rust"
description: "Use the modcrawl Rust crate to detect loaders, read metadata, resolve dependencies, classify sides and inspect class files from your own code."
topics:
  - "Library"
  - "Rust"
section: "Library"
updated: "2026-12-13 UTC-4"
---

The `modcrawl` crate exposes the same analysis as the CLI: loader detection,
metadata, dependencies, sides, and optional class-file inspection. The library
never writes to the terminal, so every result is returned as a value or a
serializable type.

## Installation

```bash
cargo add modcrawl
```

The default features are `cli` and `classfile`. A library that does not need the
command-line interface can turn it off:

```toml
[dependencies]
modcrawl = { version = "1.0.0", default-features = false, features = ["classfile"] }
```

Disabling default features also removes `classfile`; add it back when you need
the class-file APIs.

| Feature     | Default | Enables                                                                      |
| ----------- | ------- | ---------------------------------------------------------------------------- |
| `cli`       | yes     | The command-line entry point, the `modcrawl` binary, and miette diagnostics. |
| `classfile` | yes     | Class listings, constant-pool search, mixins, and duplicates.                |
| `wasm`      | no      | The `wasm-bindgen` exports, on `wasm32` only.                                |

## Minimum supported Rust version

The MSRV is the `rust-version` in `Cargo.toml` (currently 1.89.0). A patch
release never raises it. A minor release may raise it when a dependency or a
language feature requires a newer compiler; the release notes say so.

## Quick start

```rust
use std::path::Path;

use modcrawl::{analyze, identify, read_metadata, side, Result};

fn main() -> Result<()> {
    let jar = Path::new("MyMod.jar");

    println!("{}", identify(jar)?);
    println!("{}", side(jar)?);

    let metadata = read_metadata(jar)?;
    println!("{metadata}");
    println!("{}", analyze(jar, false)?);

    Ok(())
}
```

`identify` returns a `ModType`, whose `Display` is the human label (`Fabric`,
`NeoForge`, `Bukkit`, and so on). `side` returns a `Side`. `read_metadata`
returns a `ModMetadata` whose `Display` is a plain text form, not the CLI's
colored tables. `analyze` returns a `DepReport`.

## Reading from memory

Every path-based function has a reader counterpart. A `Cursor` is enough for
most of them:

```rust
use std::fs::read;
use std::io::Cursor;

use modcrawl::{identify_reader, read_metadata_reader};

let bytes = read("MyMod.jar")?;
let mut cursor = Cursor::new(bytes);

let kind = identify_reader(&mut cursor)?;
cursor.set_position(0);

let metadata = read_metadata_reader(&mut cursor)?;
```

Each call builds its own archive reader, so reset the cursor between calls.
`side`, `side_reader`, and `side_report_reader` require `Read + Seek`; the other
reader APIs require `Read`.

## API map

### Detection

| Function                                   | Returns           |
| ------------------------------------------ | ----------------- |
| `identify(path: &Path)`                    | `Result<ModType>` |
| `identify_reader<R: Read>(reader: &mut R)` | `Result<ModType>` |

### Metadata

| Function                                        | Returns               |
| ----------------------------------------------- | --------------------- |
| `read_metadata(path: &Path)`                    | `Result<ModMetadata>` |
| `read_metadata_reader<R: Read>(reader: &mut R)` | `Result<ModMetadata>` |

### Dependencies

| Function                                                     | Returns             |
| ------------------------------------------------------------ | ------------------- |
| `analyze(path: &Path, include_jij: bool)`                    | `Result<DepReport>` |
| `analyze_reader<R: Read>(reader: &mut R, include_jij: bool)` | `Result<DepReport>` |

`include_jij` only controls whether the `jar_in_jar` list is included. Embedded
JARs are always scanned, and dependencies they bundle are always filtered out of
the dependency list.

`ModMetadata::entries()` returns every `ModEntry` an archive declares. Most
loaders declare one; Forge and legacy Forge can declare several.

### Dependency graph

`DependencyGraph` resolves identities and dependencies across a set of JARs.
See the [dependency graph guide](/docs/graph) for the node model and query
semantics.

| Function                                        | Returns                              |
| ----------------------------------------------- | ------------------------------------ |
| `GraphBuilder::new()`                           | An empty builder.                    |
| `builder.add_path(path: &Path)`                 | `Result<()>` for one JAR on disk.    |
| `builder.add_buffer(label: &str, bytes: &[u8])` | `Result<()>` for an in-memory JAR.   |
| `builder.include_entries(bool)`                 | Keep outer entry names on each node. |
| `builder.build()`                               | `DependencyGraph`.                   |

The graph exposes `nodes`, `providers`, `declarers`, `dependencies_of`,
`dependents_of`, `transitive_dependencies_of`, `transitive_dependents_of`,
`orphans_if_removed`, `missing_dependencies`, `duplicate_ids`,
`incompatibilities`, and `report`.

### Sides

| Function                                             | Returns              |
| ---------------------------------------------------- | -------------------- |
| `side(path: &Path)`                                  | `Result<Side>`       |
| `side_reader<R: Read + Seek>(reader: &mut R)`        | `Result<Side>`       |
| `side_report(path: &Path)`                           | `Result<SideReport>` |
| `side_report_reader<R: Read + Seek>(reader: &mut R)` | `Result<SideReport>` |
| `classify(metadata: &ModMetadata)`                   | `Side`               |

`classify` only reads the metadata. `side` and `side_report` also inspect mixin
configs and, with `classfile`, bytecode annotations. `SideReport` keeps the
detected `mod_type` for Rust callers; the JSON form carries only the side.

### Class files

Requires the `classfile` feature.

| Function                                                   | Returns                             |
| ---------------------------------------------------------- | ----------------------------------- |
| `list_classes(path: &Path)`                                | `Result<Vec<ClassEntry>>`           |
| `list_classes_reader<R: Read>(reader: &mut R)`             | `Result<Vec<ClassEntry>>`           |
| `scan_classes(path: &Path)`                                | `Result<ClassScan<ClassEntry>>`     |
| `scan_classes_reader<R: Read>(reader: &mut R)`             | `Result<ClassScan<ClassEntry>>`     |
| `grep(path: &Path, pattern: &str)`                         | `Result<Vec<GrepMatch>>`            |
| `grep_reader<R: Read>(reader: &mut R, pattern: &str)`      | `Result<Vec<GrepMatch>>`            |
| `scan_grep(path: &Path, pattern: &str)`                    | `Result<ClassScan<GrepMatch>>`      |
| `scan_grep_reader<R: Read>(reader: &mut R, pattern: &str)` | `Result<ClassScan<GrepMatch>>`      |
| `mixins(path: &Path)`                                      | `Result<Vec<MixinEntry>>`           |
| `mixins_reader<R: Read>(reader: &mut R)`                   | `Result<Vec<MixinEntry>>`           |
| `scan_mixins(path: &Path)`                                 | `Result<ClassScan<MixinEntry>>`     |
| `scan_mixins_reader<R: Read>(reader: &mut R)`              | `Result<ClassScan<MixinEntry>>`     |
| `scan_mixin_injections(path: &Path)`                       | `Result<ClassScan<MixinInjection>>` |
| `scan_mixin_injections_reader<R: Read>(reader: &mut R)`    | `Result<ClassScan<MixinInjection>>` |

The `list_*`, `grep`, and `mixins` functions return only the entries that
parsed. The `scan_*` functions also return a `skipped` list with the class files
that could not be parsed and the reason.

### Duplicates and mixin overlaps

Requires the `classfile` feature.

| Function                                                      | Returns                      |
| ------------------------------------------------------------- | ---------------------------- |
| `find_duplicates(paths: &[&Path])`                            | `Result<Vec<DupEntry>>`      |
| `find_duplicates_buffers(jars: &[(&str, &[u8])])`             | `Result<Vec<DupEntry>>`      |
| `group_conflicts(entries: &[DupEntry])`                       | `Vec<ConflictEntry>`         |
| `find_mixin_overlaps(paths: &[&Path])`                        | `Result<Vec<MixinOverlap>>`  |
| `find_mixin_overlaps_buffers(jars: &[(&str, &[u8])])`         | `Result<Vec<MixinOverlap>>`  |
| `group_mixin_overlaps(entries: &[(String, MixinEntry)])`      | `Vec<MixinOverlap>`          |
| `group_mixin_pairs(overlaps: &[MixinOverlap])`                | `Vec<MixinPairOverlap>`      |
| `find_mixin_conflicts(paths: &[&Path])`                       | `Result<Vec<MixinConflict>>` |
| `find_mixin_conflicts_buffers(jars: &[(&str, &[u8])])`        | `Result<Vec<MixinConflict>>` |
| `group_mixin_conflicts(entries: &[(String, MixinInjection)])` | `Vec<MixinConflict>`         |

```rust
use std::path::Path;

use modcrawl::{find_duplicates, group_conflicts};

let paths = [Path::new("mods/foo.jar"), Path::new("mods/bar.jar")];
let entries = find_duplicates(&paths)?;
let conflicts = group_conflicts(&entries);
```

`find_duplicates` returns one entry per duplicated class, with the labels of
every JAR that contains it. `group_conflicts` turns that into pairs of JARs and
the classes they share.

The buffer variants are for archives you already hold in memory. The labels you
pass become the `jar` or `files` values in the report.

## Types and serialization

Every result type implements `serde`'s `Serialize`, but not `Deserialize`. The
JSON shapes match the CLI's `--json` output.

| Type                | Meaning                                      | Serialized as                                                            |
| ------------------- | -------------------------------------------- | ------------------------------------------------------------------------ |
| `ModType`           | Loader or plugin platform.                   | Its stable id, such as `"fabric"`.                                       |
| `ForgeModFormat`    | `ModsToml` or `McmodInfo`.                   | `"mods.toml"` or `"mcmod.info"`.                                         |
| `PluginType`        | Bukkit, Paper, Bungee, or Velocity.          | Its display label.                                                       |
| `Side`              | `Client`, `Server`, `Both`, or `Unknown`.    | Lowercase, such as `"client"`.                                           |
| `SideReport`        | `mod_type` and `side`.                       | `side` only.                                                             |
| `ModMetadata`       | Parsed metadata for one loader.              | A flat object with a `"type"` key.                                       |
| `ModEntry`          | One mod or plugin identity.                  | `id`, `version`, `name`, `authors`, `provides`.                          |
| `DepKind`           | Dependency semantics.                        | The Rust variant name, such as `"Required"`.                             |
| `LoadOrder`         | This mod's order relative to a dependency.   | `"Before"` or `"After"`.                                                 |
| `VersionRange`      | Structured version bounds.                   | `min`, `max`, `min_inclusive`, `max_inclusive`, `raw`.                   |
| `DepEntry`          | One declared dependency.                     | `name`, `kind`, `load_order`, `version_range`.                           |
| `JarInJar`          | One embedded JAR.                            | `path`.                                                                  |
| `DepReport`         | Dependencies and embedded JARs.              | `dependencies`, `jar_in_jar`.                                            |
| `ClassEntry`        | One `.class` entry.                          | `name`, `java_version`, `access_flags`.                                  |
| `ClassScan<T>`      | Parsed entries and skipped files.            | `items`, `skipped`.                                                      |
| `SkippedClass`      | One class file that could not be parsed.     | `name`, `reason`.                                                        |
| `GrepMatch`         | One constant-pool match.                     | `class_file`, `pool_tag`, `value`.                                       |
| `MixinEntry`        | One `@Mixin` target.                         | `mixin_class`, `target`.                                                 |
| `MixinOverlap`      | A target shared by several JARs.             | `target`, `mixins`.                                                      |
| `OverlapEntry`      | One contributor to an overlap.               | `jar`, `mixin_class`.                                                    |
| `MixinPairOverlap`  | A JAR pair and the targets it shares.        | `jar_a`, `jar_b`, `shared_targets`.                                      |
| `MixinInjection`    | One method-level injector.                   | `mixin_class`, `target`, `annotation`, `method`, `at`.                   |
| `MixinConflict`     | A target method touched by several JARs.     | `target`, `method`, `injections`.                                        |
| `ConflictInjection` | One contributor to a conflict.               | `jar`, `mixin_class`, `annotation`, `at`.                                |
| `ModNode`           | One JAR in the dependency graph.             | `file`, `loader`, `side`, `mods`, `dependencies`, `features`, `entries`. |
| `JarFeatures`       | Archive-level features.                      | One boolean per feature.                                                 |
| `GraphReport`       | A graph snapshot and its findings.           | `nodes`, `missing_dependencies`, `duplicate_ids`, `incompatibilities`.   |
| `MissingDep`        | A required dependency absent from the graph. | `file`, `id`, `version_range`.                                           |
| `DuplicateId`       | An id declared by several JARs.              | `id`, `loader`, `files`.                                                 |
| `IncompatiblePair`  | A declared incompatibility that is present.  | `file`, `target`, `id`.                                                  |
| `DupEntry`          | A class found in several JARs.               | `class_name`, `files`, `differs`.                                        |
| `ConflictEntry`     | A pair of JARs and their shared classes.     | `file_a`, `file_b`, `classes`, `differing_classes`.                      |

Public enums, loader metadata payloads, and report structs are
`#[non_exhaustive]`: match them with a wildcard arm. Loader metadata payloads
derive `Deserialize`, so a custom `ModHandler` can parse the file it detects
into the matching built-in payload and return the corresponding `ModMetadata`
variant. A loader with a different metadata shape needs a new `ModType` and
`ModMetadata` variant in this crate; those variants are additive. Report types
also have constructors (`SideReport::new`, `MixinEntry::new`, `DupEntry::new`)
or come from the analysis functions.

`ModMetadata` is an enum with `Fabric`, `Quilt`, `ForgeLegacy`, `Forge`,
`NeoForge`, `Bukkit`, `Bungee`, `Paper`, and `Velocity` variants. Its JSON is
loader-specific: the `type` key carries the loader id and the remaining keys sit
at the top level. Legacy Forge is the exception and wraps its entries under
`mods`.

`ModType` has `id()` for the stable JSON id and `label()` for the human name.
`DepKind` has `is_required()` for the strict requirement and `is_positive()` for
the kinds that describe a wanted dependency: `Required`, `Optional`,
`Recommended`, and `Suggested`. Incompatibilities, discouraged entries, and
ordering-only entries are not positive. `LoadOrder::label()` returns the
lowercase form used in text output.

## Stability

The crate follows Semantic Versioning. Within a major release:

- The crate-root re-exports and the public paths under `modcrawl::core` are both
  supported API. Paths and method signatures do not change.
- `#[non_exhaustive]` enums, metadata payloads, and report structs can gain
  fields and variants. Match them with a wildcard arm.
- JSON output can gain object fields. Existing field names and meanings do not
  change, and fields are not removed.
- New `ModHandler` methods ship with a default implementation, so external
  implementations keep compiling.
- The default feature set stays stable. New optional features are additive, and
  disabling default features keeps working.
- A dependency major version that appears in a public signature (for example
  `serde_json` or `miette`) can force a major release of this crate.

## Errors

The crate's `Result<T>` is the standard `Result` with `Error` as its error type.

The `Error` type is `#[non_exhaustive]` and implements the standard library's
`Error` trait. With the `cli` feature it also implements `miette`'s
`Diagnostic` trait. Variants and their fields can grow, so match with `..`.
`Archive` is itself `#[non_exhaustive]` and carries the path-aware message and
the underlying source.

| Variant               | Meaning                                                                                          |
| --------------------- | ------------------------------------------------------------------------------------------------ |
| `Io`                  | An I/O operation failed.                                                                         |
| `Archive`             | The ZIP/JAR archive could not be read. Carries the path-aware message and the underlying source. |
| `Json`                | JSON metadata could not be parsed.                                                               |
| `Toml`                | TOML metadata could not be parsed.                                                               |
| `Yaml`                | YAML metadata could not be parsed.                                                               |
| `UnsupportedMetadata` | No supported metadata was found.                                                                 |
| `Usage`               | The command was invoked with invalid arguments.                                                  |
| `Failed`              | One or more inputs failed. Used by the CLI.                                                      |
| `ClassFile`           | A class file could not be read or interpreted.                                                   |
| `Parse`               | A class-file structure could not be parsed.                                                      |

The last two require the `classfile` feature.

## Limits and behavior

- A metadata file is capped at 10 MB.
- A class file is capped at 32 MB; larger classes are skipped.
- The CLI caps standard input at 256 MB. The library functions have no such cap.
- Class files and duplicate detection include the JARs embedded in an archive.
  Their entries are labeled `<jar>!/<entry>`.
- `read_metadata` and `analyze` fall back to the first embedded JAR that carries
  metadata when the outer archive has none.
- `identify` returns the `Unknown` variant for a valid archive with no
  recognized metadata; it does not fail.

## Registry

`REGISTRY` is the global registry of built-in handlers. It is useful for
introspection:

```rust
use modcrawl::{ModType, REGISTRY};

let handler = REGISTRY.handler(&ModType::Fabric);
let file = REGISTRY.metadata_file_path(&ModType::Fabric);
```

`Registry` also exposes `detect`, `find_metadata_file`, `extract_deps`, and
`read_metadata`, and the `ModHandler` trait describes one loader. `detect` and
`find_metadata_file` take the entry names as `&[&str]`, so a custom registry
never needs a `zipcrawl` type:

```rust
let mod_type = REGISTRY.detect(&["fabric.mod.json", "quilt.mod.json"]);
```

`modcrawl::core::loaders::register_all` fills an empty registry with the
built-in handlers. Register a custom handler before it to give that handler
priority for the same detection file:

```rust
use modcrawl::Registry;
use modcrawl::core::loaders::register_all;

let mut registry = Registry::new();
// `MyHandler` is your own `ModHandler` implementation.
registry.register(Box::new(MyHandler));
register_all(&mut registry);
```

A `ModHandler` can recognize a new metadata file only when it maps to one of the
built-in `ModMetadata` payloads. A loader with its own payload requires a new
`ModType` and `ModMetadata` variant in this crate.

The high-level functions (`identify`, `read_metadata`, `analyze`, `side`) use
the built-in `REGISTRY`; registering a custom handler on a separate `Registry`
does not change their behavior.

## Related

- [`WASM bindings`](/docs/wasm): the same analysis from JavaScript.
- [`TypeScript and npm`](/docs/typescript): the published package and its typed
  JSON results.
- [`commands`](/docs/commands): the CLI equivalents.
