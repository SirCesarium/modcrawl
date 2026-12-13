---
title: "Dependency graph"
seoTitle: "Minecraft mod dependency graph"
description: "Resolve Minecraft mod ids and dependencies across a folder, then query dependents, orphans, missing dependencies and version conflicts."
topics:
  - "Library"
  - "Rust"
  - "Dependencies"
section: "Library"
updated: "2026-12-09 UTC-4"
---

`DependencyGraph` answers questions that need more than one JAR: which archive
provides an id, what a mod depends on, what would become unused if a mod were
removed, and which declared constraints are violated by the folder as a whole.

Use it when a single JAR is not enough and the answer depends on the whole
folder.

The CLI builds the same graph for [`filter`](/docs/filter). The graph is a
library API, not a separate command.

## Building a graph

```rust
use std::path::Path;

use modcrawl::{DependencyGraph, GraphBuilder, Result};

fn main() -> Result<()> {
    let mut builder = GraphBuilder::new();

    for jar in ["mods/sodium.jar", "mods/indium.jar"] {
        if let Err(error) = builder.add_path(Path::new(jar)) {
            eprintln!("{jar}: {error}");
        }
    }

    let graph: DependencyGraph = builder.build();
    println!("{} JARs", graph.nodes().len());

    Ok(())
}
```

`add_path` and `add_buffer` analyze one archive at a time. A broken archive
fails that call and leaves the nodes added so far intact, so a caller can
report the file and keep scanning the rest of the directory.

`include_entries(true)` keeps the outer entry names on every node. Leave it off
unless you search archive contents, because the names are not free to collect.

## What a node holds

A node is a JAR, not a mod id. Forge's `[[mods]]` table and legacy Forge's
`mcmod.info` list can declare several mods in one archive, and the loader shares
the archive's dependencies. `ModNode` keeps them together:

| Field          | Meaning                                                |
| -------------- | ------------------------------------------------------ |
| `file`         | Path or label of the JAR.                              |
| `loader`       | Detected loader or plugin platform.                    |
| `side`         | Classified side.                                       |
| `mods`         | Every `ModEntry` the JAR declares.                     |
| `dependencies` | Declared `DepEntry` values, after deduplication.       |
| `features`     | Archive features detected without parsing class files. |
| `entries`      | Outer entry names, when requested.                     |

`ModEntry` holds `id`, `version`, `name`, `authors`, and `provides`. Every
loader that declares aliases (Fabric, Quilt, Bukkit, Paper, and Velocity)
registers them as providers, so a dependency on an alias finds the archive that
declares it. `entries()` on `ModMetadata` produces the same list for one
archive.

`JarFeatures` records `mixins`, `jar_in_jar`, `datapack`, `resourcepack`,
`access_widener`, `services`, and `native`.

## Queries

All indices returned by the queries refer to `graph.nodes()`.

| Query                                      | Returns                                                                  |
| ------------------------------------------ | ------------------------------------------------------------------------ |
| `providers(id)`                            | Nodes that declare `id` or provide it as an alias.                       |
| `declarers(id)`                            | Nodes that declare `id` as their own id, ignoring aliases.               |
| `dependencies_of(id, optional)`            | Nodes the providers of `id` depend on.                                   |
| `dependents_of(id, optional)`              | Nodes that declare a dependency on `id`.                                 |
| `transitive_dependencies_of(id, optional)` | The dependency closure of the providers of `id`.                         |
| `transitive_dependents_of(id, optional)`   | Every node that depends on `id`, directly or indirectly.                 |
| `orphans_if_removed(id, optional)`         | Nodes that lose every remaining required dependent when `id` is removed. |
| `missing_dependencies()`                   | Required dependencies that no node provides.                             |
| `duplicate_ids()`                          | Ids declared by more than one JAR of the same loader.                    |
| `incompatibilities()`                      | Declared `incompatible` dependencies whose target is present.            |
| `report()`                                 | A serializable `GraphReport` with the nodes and every finding.           |

`optional` includes `Optional`, `Recommended`, and `Suggested` edges. `Required`
edges are always counted, including required entries that also declare load
order. Ordering-only (`LoadOrder`) entries and `Incompatible` declarations are
never positive edges.

`orphans_if_removed` follows the cleanup direction. Removing a mod leaves its
own dependencies without a consumer, and those dependencies can leave theirs
without one in turn. The query returns that cascade. The providers of the
removed id are not included.

`missing_dependencies` ignores ids supplied by the launcher, such as
`minecraft`, `java`, `fabricloader`, `forge`, `neoforge`, and the plugin
platforms.

`duplicate_ids` compares declared ids within one loader. A `provides` alias is a
capability, not an identity, so it never appears as a duplicate.

`incompatibilities` reports both the declaring JAR and the JAR that provides the
incompatible id.

## Version ranges

The graph stores the `VersionRange` declared by each dependency but does not
evaluate it. Whether a provider satisfies a range is a policy decision for the
caller, and conduit applies its own rules.

## Limitations

Edges are JAR-level. When a Forge archive declares several mods, the graph
cannot say which mod id declared which dependency entry, because the dependency
tables are keyed per mod id but flatten to one list. The edge still points at
the correct archive.

## Related

- [`dep`](/docs/dep): the dependencies of one JAR from the CLI.
- [`filter`](/docs/filter): select JARs with graph predicates.
- [`Rust library`](/docs/rust): the full API map.
