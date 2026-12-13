---
title: "TypeScript and npm"
seoTitle: "modcrawl npm and TypeScript package"
description: "Use the modcrawl npm package from TypeScript or JavaScript, with typed JSON results for loaders, metadata, dependencies and sides."
topics:
  - "Library"
  - "TypeScript"
  - "npm"
section: "Library"
updated: "2026-12-09 UTC-4"
---

The `modcrawl` npm package is the wasm-pack `web` build of the crate. It is an
ES module with a default `init` function and the named exports listed in
[`WASM bindings`](/docs/wasm). The functions return JSON strings; this page adds
the TypeScript types for those payloads and shows how to consume them.

## Install

```bash
npm install modcrawl
```

The package works with npm, pnpm, and Bun. It is the same build that is attached
to the GitHub release as `modcrawl-wasm-web.tar.gz`.

## Initialize

```ts
import init from "modcrawl";

await init();
```

Bundlers such as Vite resolve the `.wasm` file automatically. If you serve the
files yourself, make sure the WebAssembly module is served as
`application/wasm`.

`init()` must finish before any analysis function is called.

## Quick start

```ts
import init, {
  deps_json,
  identify_json,
  metadata_json,
  side_json,
} from "modcrawl";

await init();

async function inspect(url: string) {
  const response = await fetch(url);
  const bytes = new Uint8Array(await response.arrayBuffer());

  return {
    type: JSON.parse(identify_json(bytes)) as ModTypeId,
    metadata: JSON.parse(metadata_json(bytes)) as Metadata,
    dependencies: JSON.parse(deps_json(bytes, true)) as DepReport,
    side: JSON.parse(side_json(bytes)) as Side,
  };
}
```

`identify_json` and `side_json` return JSON strings, not objects. Their parsed
values are the plain strings `"fabric"` and `"client"`. Use `identify` and `side`
only when you want the human text (`Fabric`, `client`).

The `ModTypeId`, `Metadata`, `Side`, and `DepReport` names in this example are
local definitions, not exports of the package. The package's declaration file
types the functions, not their JSON payloads; the definitions are below.

## API

The exports and their exact signatures are listed in
[`WASM bindings`](/docs/wasm). The generated declaration types the multi-JAR
`jars` parameter as `any[]`; pass an array of `Uint8Array` values.

## Result types

```ts
export type Side = "client" | "server" | "both" | "unknown";

export type ModTypeId =
  | "fabric"
  | "quilt"
  | "forge"
  | "forge_legacy"
  | "neoforge"
  | "bukkit"
  | "paper"
  | "bungee"
  | "velocity"
  | "unknown";

export interface Classification {
  type: ModTypeId;
  side: Side;
}

export type Metadata = { type: ModTypeId } & Record<string, unknown>;

export type DepKind =
  | "Required"
  | "Optional"
  | "Recommended"
  | "Suggested"
  | "LoadOrder"
  | "Incompatible"
  | "Discouraged";

export type LoadOrder = "Before" | "After";

export interface VersionRange {
  min: string | null;
  max: string | null;
  min_inclusive: boolean;
  max_inclusive: boolean;
  raw: string | null;
}

export interface DepEntry {
  name: string;
  kind: DepKind;
  load_order: LoadOrder | null;
  version_range: VersionRange;
}

export interface JarInJar {
  path: string;
}

export interface DepReport {
  dependencies: DepEntry[];
  jar_in_jar: JarInJar[];
}

export interface ClassEntry {
  name: string;
  java_version: string;
  access_flags: string[];
}

export interface GrepMatch {
  class_file: string;
  pool_tag: string;
  value: string;
}

export interface MixinEntry {
  mixin_class: string;
  target: string;
}

export interface OverlapEntry {
  jar: string;
  mixin_class: string;
}

export interface MixinOverlap {
  target: string;
  mixins: OverlapEntry[];
}

export interface DupEntry {
  class_name: string;
  files: string[];
  differs: boolean;
}

export interface ConflictEntry {
  file_a: string;
  file_b: string;
  classes: string[];
  differing_classes: number;
}
```

`Metadata` is loader-specific. The `type` key tells you which loader's fields
are present. Legacy Forge is the exception:

```ts
export interface LegacyMetadata {
  type: "forge_legacy";
  mods: Array<Record<string, unknown>>;
}
```

The Rust types and their exact fields are listed in
[`Rust library`](/docs/rust).

## File input

```ts
import init, { metadata_json } from "modcrawl";

await init();

const input = document.querySelector<HTMLInputElement>("#jar");

input?.addEventListener("change", async () => {
  const file = input.files?.[0];
  if (!file) return;

  const bytes = new Uint8Array(await file.arrayBuffer());
  const metadata = JSON.parse(metadata_json(bytes)) as Metadata;

  console.log(metadata);
});
```

## Multi-JAR analysis

`mixin_overlaps_json` and `dupes_json` are the only functions that compare
several archives:

```ts
import {
  dupes_json,
  mixin_overlaps_json,
  type ConflictEntry,
  type DupEntry,
  type MixinOverlap,
} from "modcrawl";

const names = ["foo.jar", "bar.jar"];
const jars = [fooBytes, barBytes];

const overlaps = JSON.parse(mixin_overlaps_json(names, jars)) as MixinOverlap[];
const conflicts = JSON.parse(dupes_json(names, jars, false)) as ConflictEntry[];
const byClass = JSON.parse(dupes_json(names, jars, true)) as DupEntry[];
```

`names` and `jars` must have the same length. The labels in `names` appear as
the `jar`, `files`, or `file_a`/`file_b` values in the result.

## Filter archives

`classify_json` returns a JAR's loader and side in one call, which is the same
decision `modcrawl filter` makes in the CLI. A browser holds the list of files,
so it only needs the classification and can filter the list itself:

```ts
import init, { classify_json } from "modcrawl";

await init();

function classify(bytes: Uint8Array): Classification {
  return JSON.parse(classify_json(bytes)) as Classification;
}

const clientFabric = archives.filter((bytes) => {
  const result = classify(bytes);

  return result.type === "fabric" && result.side === "client";
});
```

The JSON object has two keys:

```json
{
  "type": "fabric",
  "side": "client"
}
```

## Web workers

Parsing is CPU-bound. In a browser, run it in a worker and send the
`ArrayBuffer` instead of copying it:

```ts
// analysis.worker.ts
import init, { metadata_json } from "modcrawl";

await init();

self.onmessage = async (event: MessageEvent<ArrayBuffer>) => {
  const bytes = new Uint8Array(event.data);
  const metadata = JSON.parse(metadata_json(bytes));

  self.postMessage(metadata);
};
```

```ts
const worker = new Worker(new URL("./analysis.worker.ts", import.meta.url), {
  type: "module",
});

const buffer = await file.arrayBuffer();
worker.postMessage(buffer, [buffer]);
```

## Differences from the CLI and Rust

The package is the same build as the WASM bindings, so the limitations are the
same; see [`WASM bindings`](/docs/wasm).

## Related

- [`WASM bindings`](/docs/wasm): the raw exports and build command.
- [`Rust library`](/docs/rust): the source API and type definitions.
- [`commands`](/docs/commands): the CLI equivalents.
