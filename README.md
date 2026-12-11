<div align="center">

<picture>
  <source media="(max-width: 700px)" srcset="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/banner-mobile.png">
  <img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/banner.png" alt="Modcrawl banner">
</picture>

[![Website](https://img.shields.io/badge/docs-modcrawl.github.io-d8b4fe?style=flat-square)](https://modcrawl.github.io)
[![Crates.io](https://img.shields.io/crates/v/modcrawl?style=flat-square)](https://crates.io/crates/modcrawl)
[![docs.rs](https://img.shields.io/docsrs/modcrawl?style=flat-square)](https://docs.rs/modcrawl)
[![npm](https://img.shields.io/npm/v/modcrawl?style=flat-square)](https://www.npmjs.com/package/modcrawl)
[![CI](https://img.shields.io/github/actions/workflow/status/SirCesarium/modcrawl/ci.yml?branch=main&style=flat-square)](https://github.com/SirCesarium/modcrawl/actions)
[![License](https://img.shields.io/github/license/SirCesarium/modcrawl?style=flat-square)](https://github.com/SirCesarium/modcrawl/blob/main/LICENSE)

</div>

Analyze **Minecraft mods and plugins** to find out which loader they belong to, which dependencies they have, and even **inspect their bytecode** to find out **why your modpack is crashing**.

**Documentation:** <https://modcrawl.github.io> · [Commands](https://modcrawl.github.io/docs/commands) · [Guides](https://modcrawl.github.io/docs/client-side-mods) · [Rust](https://modcrawl.github.io/docs/rust) · [npm](https://modcrawl.github.io/docs/typescript)

## What is `modcrawl`

`modcrawl` is a **CLI**, a **Rust library** and an **npm package** that helps modpackers and server admins inspect, organize and debug modpacks without unzipping every JAR by hand.

- **Mixed loaders:** find leftover Fabric mods in a NeoForge pack with `modcrawl filter --loader fabric`.
- **Client-only mods:** purge them from a server folder before launch.
- **Cryptic crashes:** trace an obfuscated class or method from a crash log back to the JAR that references it.
- **Conflicts:** find duplicate classes and overlapping mixin targets before startup fails.
- **Metadata:** read loaders, dependencies, versions and file lists in one pass.

<div align="center">

<picture>
  <source media="(max-width: 700px)" srcset="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/metadata-mobile.png">
  <img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/metadata.png" alt="modcrawl metadata output for a mod with id, version, authors, side and dependencies">
</picture>

</div>

## Quickstart

```bash
modcrawl loader MyMod.jar
modcrawl metadata MyMod.jar
modcrawl dep MyMod.jar
modcrawl side mods/
modcrawl grep "net/minecraft/world" *.jar --quiet
modcrawl mixins mods/ --overlaps
modcrawl dupes *.jar
modcrawl filter mods/ --side client --paths
```

Every command accepts files, directories or standard input, and every command
supports `--json`. See the [commands reference](https://modcrawl.github.io/docs/commands)
for inputs, scanning options and exit codes.

<div align="center">

<picture>
  <source media="(max-width: 700px)" srcset="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/sides-mobile.png">
  <img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/sides.png" alt="modcrawl filter listing mods by side and disabling client-only JARs">
</picture>

</div>

## Install

### Prebuilt binaries

Download the latest release for your platform from the [releases page](https://github.com/SirCesarium/modcrawl/releases).

<div align="center">

<a href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-windows-x86_64.msi"><img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/windows.png" alt="Modcrawl Windows installer"></a>
<a href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-linux-amd64.deb"><img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/debian.png" alt="Modcrawl Debian package"></a>
<a href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-linux-x86_64.rpm"><img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/fedora.png" alt="Modcrawl Fedora package"></a>
<a href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-macos-arm64"><img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/macos.png" alt="Modcrawl macOS binary"></a>

</div>

The Windows, Debian and Fedora buttons download installers; macOS downloads the
standalone binary. Check the [releases page](https://github.com/SirCesarium/modcrawl/releases)
for other architectures.

### With cargo

```bash
cargo install modcrawl
```

### From source

```bash
git clone https://github.com/SirCesarium/modcrawl.git
cd modcrawl
cargo install --path .
```

## Supported loaders

| Loader                 | Type    |
| ---------------------- | ------- |
| NeoForge               | Mods    |
| Fabric                 | Mods    |
| Forge                  | Mods    |
| Forge (legacy `<1.12`) | Mods    |
| Quilt                  | Mods    |
| Bukkit                 | Plugins |
| Paper                  | Plugins |
| Bungee                 | Plugins |
| Velocity               | Plugins |

<div align="center">

<picture>
  <source media="(max-width: 700px)" srcset="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/library-mobile.png">
  <img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/library.png" alt="modcrawl used from the CLI, as a Rust crate, or as a WebAssembly package on npm">
</picture>

</div>

## Library usage

### Rust

```bash
cargo add modcrawl
```

```rust
use std::path::Path;

use modcrawl::{analyze, classify, identify, read_metadata, Result};

fn main() -> Result<()> {
    let jar = Path::new("MyMod.jar");

    println!("{}", identify(jar)?);

    let metadata = read_metadata(jar)?;
    println!("{metadata}");
    println!("{}", classify(&metadata));

    print!("{}", analyze(jar, false)?);

    Ok(())
}
```

`GraphBuilder` and `DependencyGraph` resolve ids, aliases, dependencies,
orphans and conflicts across many JARs. See the [Rust guide](https://modcrawl.github.io/docs/rust)
and the [dependency graph guide](https://modcrawl.github.io/docs/graph).

### npm

```bash
npm install modcrawl
```

```js
import init, { identify, metadata_json } from "modcrawl";

await init();

const data = new Uint8Array(await (await fetch("/MyMod.jar")).arrayBuffer());
console.log(identify(data));
console.log(metadata_json(data));
```

See the [TypeScript guide](https://modcrawl.github.io/docs/typescript) and the
[WASM bindings](https://modcrawl.github.io/docs/wasm).

<div align="center">

<picture>
  <source media="(max-width: 700px)" srcset="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/crashes-mobile.png">
  <img src="https://raw.githubusercontent.com/SirCesarium/modcrawl/main/web/static/readme/crashes.png" alt="modcrawl grep tracing a crash log class back to the JAR that ships it">
</picture>

</div>

## Documentation

The documentation lives at **<https://modcrawl.github.io>**. It covers every
command, the JSON output, the Rust and npm APIs, and workflow guides for common
modpack problems. The site is a statically generated SvelteKit app.

## License

This project is licensed under the terms of the MIT license. See [LICENSE](./LICENSE) for details.
