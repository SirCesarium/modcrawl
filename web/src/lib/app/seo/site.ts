/** Canonical site metadata and external links shared by every route. */
export const site = {
	name: 'modcrawl',
	title: 'modcrawl · Minecraft mod and plugin JAR analyzer',
	docsTitle: 'modcrawl documentation · inspect Minecraft mods and plugins',
	description:
		'Debug your broken Minecraft modpack by inspecting mod and plugin JARs for loaders, dependencies, client or server sides, duplicate classes and mixin conflicts.',
	docsDescription:
		'Install modcrawl, learn what every command reports, and use the same engine from Rust, npm or WASM to inspect Minecraft mod and plugin JARs and get typed JSON.',
	url: 'https://modcrawl.github.io',
	updated: '2026-12-09 UTC-4',
	// Keep in sync with the crate version in Cargo.toml.
	version: '1.0.0-rc.2',
	ogImage: '/og.png',
	ogImageAlt: 'modcrawl, a Minecraft mod and plugin JAR analyzer',
	feed: '/rss.xml',
	x: 'https://x.com/SirCesarium',
	repository: 'https://github.com/SirCesarium/modcrawl',
	releases: 'https://github.com/SirCesarium/modcrawl/releases/latest',
	website: 'https://github.com/SirCesarium/modcrawl/tree/main/web',
	contributing: 'https://github.com/SirCesarium/modcrawl/blob/main/CONTRIBUTING.md',
	crates: 'https://crates.io/crates/modcrawl',
	npm: 'https://www.npmjs.com/package/modcrawl',
	docsRs: 'https://docs.rs/modcrawl',
	license: 'https://github.com/SirCesarium/modcrawl/blob/main/LICENSE',
	twitter: '@SirCesarium',
	author: {
		name: 'Cesar Marcano',
		alternateName: 'SirCesarium',
		url: 'https://github.com/SirCesarium'
	},
	keywords: [
		'modcrawl',
		'Minecraft mod analyzer',
		'Minecraft plugin analyzer',
		'Minecraft JAR inspector',
		'mod loader detection',
		'Fabric',
		'Quilt',
		'Forge',
		'NeoForge',
		'Paper',
		'Spigot',
		'Bukkit',
		'Folia',
		'Velocity',
		'dependency analysis',
		'mixin conflicts',
		'duplicate classes',
		'Rust',
		'WebAssembly'
	],
	features: [
		'Detect Fabric, Quilt, Forge, NeoForge, Paper, Spigot, Bukkit, Folia and Velocity',
		'Read mod and plugin metadata',
		'Resolve dependencies and mod identities',
		'Classify client, server and both sides',
		'Find mixin conflicts and duplicate classes',
		'Filter JARs by loader, side, identity and archive features'
	]
} as const;

/** Builds the absolute canonical URL for a route path. */
export function canonicalUrl(pathname: string): string {
	const path = pathname === '/' ? '/' : pathname.replace(/\/+$/, '');

	return `${site.url}${path}`;
}

/** Formats the document title of a documentation page. */
export function docTitle(title: string): string {
	return `${title} · modcrawl docs`;
}
