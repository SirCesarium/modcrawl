---
title: "Overview"
description: "Install modcrawl, learn what every command reports, and use the same engine from Rust, npm or WASM to inspect Minecraft mod and plugin JARs and get typed JSON."
topics:
  - "Overview"
  - "Getting Started"
section: "Getting Started"
updated: "2026-12-09 UTC-4"
---

<script>
	import Button from '#app/components/Button.svelte';
	import DocCard from '#app/docs/DocCard.svelte';
</script>

## Installation

Download the installer for your platform:

<div class="my-5 flex flex-wrap items-center gap-3">
	<Button
		href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-windows-x86_64.msi"
		icon="windows"
		pixel
		uppercase
    size="lg"
		particleClass="bg-blue-50 ring-blue-700"
		class="border-blue-300 bg-blue-300 shadow-[3px_3px_0_0_color-mix(in_srgb,var(--color-blue-700)_70%,transparent)] hover:border-blue-200 hover:bg-blue-200 active:border-blue-400 active:bg-blue-400"
	>
		Windows
	</Button>
	<Button
		href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-linux-amd64.deb"
		icon="debian"
		color="danger"
		pixel
		uppercase
    size="lg"
	>
		Debian
	</Button>
	<Button
		href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-linux-x86_64.rpm"
		icon="fedora"
		pixel
		uppercase
    size="lg"
		particleClass="bg-blue-50 ring-blue-700"
		class="border-blue-400 bg-blue-400 shadow-[3px_3px_0_0_color-mix(in_srgb,var(--color-blue-800)_70%,transparent)] hover:border-blue-300 hover:bg-blue-300 active:border-blue-500 active:bg-blue-500"
	>
		Fedora
	</Button>
	<Button
		href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-macos-arm64"
		icon="macos"
		color="neutral"
		pixel
		uppercase
    size="lg"
		class="border-[#e0e2e6] bg-[#e0e2e6] shadow-[3px_3px_0_0_color-mix(in_srgb,var(--color-neutral-600)_70%,transparent)] hover:border-[#eceef2] hover:bg-[#eceef2] active:border-[#c9ccd2] active:bg-[#c9ccd2]"
	>
		macOS
	</Button>
</div>

For other architectures, like Linux ARM64, check
[all releases](https://github.com/SirCesarium/modcrawl/releases).

### Using Cargo

- Make sure you have [Rust](https://rust-lang.org/) installed.

```bash
cargo install modcrawl
```

## Explore the docs

Start with the command reference, then dig into the analysis each command performs.

<div class="mt-6 grid gap-3 sm:grid-cols-2">
	<DocCard
		href="/docs/commands"
		title="Commands"
		description="Shared inputs, scanning options, JSON shapes, and exit codes."
	/>
	<DocCard
		href="/docs/loader"
		title="Loaders"
		description="Which loader or plugin platform owns a JAR, and why."
	/>
	<DocCard
		href="/docs/metadata"
		title="Metadata"
		description="What a mod or plugin declares about itself, field by field."
	/>
	<DocCard
		href="/docs/dep"
		title="Dependencies"
		description="Declared and bundled dependencies, and what is missing."
	/>
	<DocCard
		href="/docs/side"
		title="Sides"
		description="Client, server, both, or unknown, with the evidence behind it."
	/>
	<DocCard
		href="/docs/filter"
		title="Filter"
		description="Select JARs by loader, side, features, or dependency relationships."
	/>
	<DocCard
		href="/docs/classes"
		title="Class files"
		description="Every class, its Java version and access flags."
	/>
	<DocCard
		href="/docs/grep"
		title="Grep"
		description="Search constant pools for class, method, field, and string references."
	/>
	<DocCard
		href="/docs/mixins"
		title="Mixins"
		description="Mixin targets and the targets shared by several JARs."
	/>
	<DocCard
		href="/docs/dupes"
		title="Duplicate classes"
		description="Classes that collide on the classpath and the JARs behind them."
	/>
	<DocCard
		href="/docs/rust"
		title="Library"
		description="The same analysis from Rust, or from JavaScript through the WASM and npm packages."
	/>
</div>

## Need help?

- [Open an issue](https://github.com/SirCesarium/modcrawl/issues).
- [Join the discussions](https://github.com/SirCesarium/modcrawl/discussions) for
  questions and roadmap updates.
