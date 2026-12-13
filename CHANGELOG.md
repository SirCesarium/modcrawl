# Changelog

All notable changes are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.1] - 2026-12-13

### Fixed

- `side` ignores Fabric and Quilt entrypoints whose list is empty, so an empty
  `main`/`init` no longer invents an initializer that runs on both sides. A mod
  with only non-empty client entrypoints now narrows from `both` to `client`
  when no mixin config, `data/` payload or server class reference says
  otherwise.
- `side` reads mixin configs declared by loader metadata, not only the
  `*.mixins.json` glob: the `mixins` array of `fabric.mod.json`, the `[[mixins]]`
  tables of `mods.toml`/`neoforge.mods.toml`, and the `MixinConfigs` manifest
  header. Mods that name a config `mixins.<mod>.json` now narrow to `client`
  when every declared config is client-only.
- `side` reports a NeoForge or modern Forge mod as `client` when every `@Mod`
  class is `dist = CLIENT`, even if `mods.toml` keeps the default `BOTH`. The
  array form of `dist` (`dist = Dist.CLIENT`) and the nested-JAR `@Mod` classes
  are handled, so a bundled library no longer masks the host's declaration.

### Documented

- `docs/side.md` states that `both` is not a promise that a dedicated server
  boots, with the failure modes static analysis cannot see and the server-pack
  workaround.

## [1.0.0] - 2026-12-13

### Changed

- `Error::Archive` is `#[non_exhaustive]`, so new fields can ship without a
  breaking change.
- YAML metadata is parsed with `serde-saphyr` 3.0, so `Error::Yaml` carries the
  3.0 error type.
- The `ModHandler` trait documents its extension limits and the policy that new
  trait methods ship with default implementations.
- The `modcrawl::core` paths are documented as supported API, together with the
  compatibility policy for `#[non_exhaustive]` types and JSON output.
- Long text output is paged only when stdout is a terminal. `--page` and
  `--per-page` opt into paging in a pipe or file, and `--no-paging` always
  prints the complete output.
- The human-readable palette leaves base text uncolored and uses ANSI accents,
  so light and dark terminal themes stay readable.
- `grep`'s class-path filter is named `--class`; `--match` remains as an alias.
- `dupes` compares class entry contents through the ZIP size and CRC32, hides
  copies with matching fingerprints by default, and reports how many shared
  classes differ per file pair. `dupes --json` adds `differs` to class entries
  and `differing_classes` to file pairs.
- Scanning commands analyze JARs in parallel across the available cores while
  keeping output and error order identical to a serial run.
- `classes` reads only the class header instead of decoding the whole file.
- `grep`, `mixins`, `mixins --overlaps`, `mixins --pairs`, and
  `mixins --conflicts` skip class files whose bytes cannot match. `--strict`
  still parses every class.
- Loader metadata structs and enums are `#[non_exhaustive]`, so new fields and
  variants can ship without a breaking change.
- `DepKind::LoadBefore` is now `DepKind::LoadOrder`, and the order itself lives
  in `DepEntry.load_order` as `LoadOrder::Before` or `LoadOrder::After`. A
  required dependency can now also declare an order.

### Added

- `DepKind::is_positive()` is public and reports whether a kind describes a
  wanted dependency rather than an incompatibility or an ordering-only entry.
- `--page`, `--per-page`, and `--no-paging` on `classes`, `grep`, `mixins`,
  `dupes`, `metadata`, and `dep`.
- `classes --match` and `grep --class` (alias `--match`) keep only class paths
  that contain a literal, case-sensitive substring.
- `dupes --all` lists duplicate classes whose copies match in size and CRC32.
- `DepEntry.load_order` and `LoadOrder` record whether a mod loads before or
  after a dependency without changing whether that dependency is required.
- `provides` aliases are read from Fabric, Quilt, Bukkit, Paper, and Velocity
  metadata.
- `scripts/bench.sh` times the scanning commands against a directory of JARs.

### Fixed

- JAR blocks start without a leading rule; the rule now separates adjacent
  blocks only.
- Multi-JAR `mixins` output shows each JAR's full path instead of only its file
  name.
- `classes` reports `No classes found.` for a valid JAR with no class entries.
- `VersionRange` reports correct bounds for `<=` and combined constraints.
  Alternative (`|`) and hyphen ranges keep only `raw`, as documented.
- Quilt dependencies accept the `any` object form and parse `all` as a
  conjunction instead of an alternative. Dependency arrays are treated as
  alternatives, `unless` as optional, `breaks` as incompatibilities, and bare
  versions use Quilt's caret semantics. `dedicated_server` maps to the server
  side.
- Malformed Maven ranges keep only `raw` instead of exposing partial bounds.
- Dependency deduplication keeps required and incompatible declarations of the
  same id side by side and folds ordering-only entries into the presence entry.
- Embedded metadata discovery and secondary side detection stop at the first
  relevant archive instead of reading every entry.
- Human-readable output escapes terminal control characters from archive text.
  `--json` still preserves the original data.
- Metadata files over 10 MB are reported as input errors instead of CLI usage
  errors.
- Public rustdoc no longer links to a private type, and non-CLI builds compile
  without warnings.

## [1.0.0-rc.2] - 2026-12-08

### Added

- `modcrawl filter`: select JARs by detected loader and side, print only their
  paths (`--paths`, `-0`), or run a command once per match (`--exec`), without
  `jq` or `xargs`. Filter JARs further by id (`--id`), author (`--author`),
  archive entry (`--entry`), archive features (`--has-mixins`, `--has-jij`,
  `--has-datapack`, `--has-resourcepack`, and related flags), dependencies
  (`--depends-on`, `--dependency-of`, `--orphans-of`, `--missing-deps`), or
  findings (`--incompatible`, `--duplicate-id`, `--mixin-overlap`).
- `DependencyGraph` and `GraphBuilder`: resolve mod ids and `provides` aliases
  across a set of JARs, then query dependencies, dependents, orphans, missing
  dependencies, duplicate ids, and incompatibilities.
- `ModEntry` and `ModMetadata::entries()`: every mod or plugin identity declared
  by one archive, including multi-mod Forge files.
- `JarFeatures`: archive-level mixins, jar-in-jar, datapack, resourcepack,
  access widener, services, and native-library detection.
- `mixins --pairs`: group overlapping mixin targets by JAR pair.
- `mixins --conflicts`: report method-level injectors from different JARs that
  target the same method, with the injection point when available.
- The `classify_json` WebAssembly export, returning a JAR's loader and side.

### Changed

- `mixins`, `mixins --overlaps`, `mixins --pairs`, and `mixins --conflicts`
  print the mixin class name without the archive's `.class` suffix.

## [1.0.0-rc.1] - 2026-12-07

The 1.0 release freezes the public API. The changes below are the breaking
changes from 0.15; see [Migration from 0.15](#migration-from-015).

### Added

- `SideReport::new` and `MixinEntry::new` constructors for types marked
  `#[non_exhaustive]`.
- Metadata payload types are re-exported from `modcrawl::core::metadata`
  (`FabricModMetadata`, `ModsTomlMetadata`, `QuiltModMetadata`, and the rest).
- `#![warn(missing_docs)]`; every public item is documented.
- This changelog.

### Changed

- The CLI is reached through `modcrawl::cmd::run`. The `Cli`, `Commands`,
  `ScanArgs`, and per-command `Args` types are no longer public.
- `Registry::detect` and `Registry::find_metadata_file` take a slice of entry
  names (`&[&str]`) instead of `zipcrawl::ZipEntry` values.
- `zipcrawl` is upgraded to 5.0.
- The MSRV is 1.89.0, the highest `rust-version` required by the dependency
  graph (`zipcrawl` and `serde-saphyr`).
- Public enums and structs are `#[non_exhaustive]` so variants and fields can
  grow without another major release.
- MSRV policy documented in the Rust library guide.

### Removed

- `Error::ZipCrawl`. Archive failures are reported through
  `Error::Archive { message, source }` instead.
- Public `scan_mod_side` and `references_server_classes`; use `side` and
  `side_report` instead.

## Migration from 0.15

### Archive errors

`Error::ZipCrawl` is gone, and `Error` is now `#[non_exhaustive]`. Match the new
variant and keep a wildcard arm for future variants:

```rust
match err {
    modcrawl::Error::Archive { message, .. } => eprintln!("{message}"),
    other => return Err(other),
}
```

The variant also implements `std::error::Error::source`, so the original
`zipcrawl` error stays available without exposing the `zipcrawl` type in
modcrawl's public API.

### Registry entry names

Hand-built registries pass the names they already have instead of building
`ZipEntry` values:

```rust
let mod_type = registry.detect(&["fabric.mod.json", "quilt.mod.json"]);
```

### Non-exhaustive types

`ModMetadata`, `ModType`, `PluginType`, `ForgeModFormat`, `Side`, `SideReport`,
the dependency types, the loader metadata payloads, and the class-file report
types are `#[non_exhaustive]`. Add a wildcard arm when matching them, and
construct the report types through their constructors or the analysis
functions. A custom `ModHandler` can deserialize a payload type from its own
format with serde before returning it in `ModMetadata`.

### CLI

Only `modcrawl::cmd::run` is public. Code that imported `cmd::Cli`,
`cmd::Commands`, or a per-command `Args` type should call the binary or run the
matching library function (`identify`, `read_metadata`, `analyze`, `side`).
