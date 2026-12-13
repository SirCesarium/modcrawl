import { getDocsNavigation } from '#app/docs/loader.ts';
import { getDocHref } from '#app/docs/nav.ts';
import { canonicalUrl, site } from '#app/seo/site.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

const summary =
	'modcrawl is an open-source CLI, Rust crate and WebAssembly package that inspects Minecraft mod and plugin JARs. It detects loaders, reads metadata, resolves dependencies, classifies client and server sides, and finds mixin conflicts and duplicate classes.';

const intro = `modcrawl is built for modpackers and server admins. It works with Fabric, Quilt, Forge, NeoForge, Paper, Folia, Spigot, Bukkit and Velocity, and the same engine powers the CLI, Rust crate, npm package and WASM module.

Every command accepts files, directories or standard input, and every command supports \`--json\` for machine-readable output.

For more information, read the full documentation at ${canonicalUrl('/llms-full.txt')}. It concatenates every documentation page as plain Markdown.`;

const install = `## Install

\`\`\`sh
cargo install modcrawl
\`\`\`

Prebuilt binaries for Windows, macOS and Linux are published on the releases page. The npm package exposes the same engine to JavaScript and TypeScript.`;

const usage = `## Commands

| Command | What it reports |
| --- | --- |
| \`modcrawl loader <path>\` | The loader or plugin platform that owns a JAR. |
| \`modcrawl metadata <path>\` | Id, name, version, authors, license, side, dependencies and links declared by each mod. |
| \`modcrawl dep <path>\` | Declared dependencies, merged and stripped of ones already bundled. |
| \`modcrawl side <path>\` | Whether a mod runs on \`client\`, \`server\`, \`both\` or \`unknown\`. |
| \`modcrawl filter <path>\` | Selects JARs by loader, side, id, author, archive features or dependency relations. |
| \`modcrawl classes <path>\` | Every class file, its Java version and access flags. |
| \`modcrawl grep <pattern> <path>\` | Class, method, field and string references in class constant pools. |
| \`modcrawl mixins <path>\` | Mixin targets, shared targets and method-level conflicts. |
| \`modcrawl dupes <path>\` | Classes that appear in more than one JAR, separating copies with matching size and CRC32 from ones that differ. |

Common options: \`-j, --json\`, \`--strict\`, \`--quiet\`, and the shared directory scanning flags. See the command reference for the full list and exit codes.`;

const tasks = `## Common tasks

Remove client-only mods from a server folder:

\`\`\`sh
modcrawl filter mods/ --side client
modcrawl filter mods/ --side client --exec mv -v -- {} {}.disabled
\`\`\`

Find leftover Fabric mods in a NeoForge pack:

\`\`\`sh
modcrawl filter mods/ --loader fabric --paths
\`\`\`

Find duplicate classes and classpath collisions:

\`\`\`sh
modcrawl dupes mods/
modcrawl dupes mods/ --by-class
\`\`\`

Find mixin targets shared by several mods:

\`\`\`sh
modcrawl mixins mods/ --overlaps
modcrawl mixins mods/ --conflicts
\`\`\`

Trace an obfuscated reference from a crash log back to a JAR:

\`\`\`sh
modcrawl grep "net/minecraft/world/level/Level" mods/ --quiet
\`\`\`

Check which mod declares a dependency that is missing:

\`\`\`sh
modcrawl filter mods/ --missing-deps
modcrawl filter mods/ --orphans-of sodium --include-target
\`\`\`

\`filter\` never deletes or moves a file by itself. It only runs the command passed after \`--exec\`, once per match.`;

const filtering = `## Filter

\`modcrawl filter <path>\` keeps the JARs that match every active predicate and prints a table, paths or JSON, or runs a command once per match. It combines loader detection, side classification and dependency analysis in one pass, so a mixed directory can be organized or cleaned without separate tools. With no predicate it selects every JAR.

\`\`\`sh
modcrawl filter mods/ --loader fabric --side client
modcrawl filter mods/ --side client --exec mv -v -- {} {}.disabled
modcrawl filter mods/ --orphans-of sodium --include-target --paths
\`\`\`

Repeating a flag ORs its values; different flags combine with AND.

| Predicate | Keeps JARs that |
| --- | --- |
| \`--loader <LOADER>\` | have one of these loaders (repeatable): \`fabric\`, \`quilt\`, \`forge\`, \`forge_legacy\`, \`neoforge\`, \`bukkit\`, \`paper\`, \`bungee\`, \`velocity\`, \`unknown\`. |
| \`--side <SIDE>\` | are \`client\`, \`server\`, \`both\` or \`unknown\`. Repeatable. |
| \`--id <ID>\` | declare \`ID\` as their own mod or plugin id. Repeatable. |
| \`--author <TEXT>\` | have an author whose name contains \`TEXT\`, case-insensitively. Repeatable. |
| \`--entry <GLOB>\` | contain an outer archive entry matching \`GLOB\`. Repeatable. |
| \`--has-mixins\` | ship a \`*.mixins.json\`, including inside an embedded JAR. |
| \`--has-jij\` | embed another JAR (alias \`--has-jar-in-jar\`). |
| \`--has-datapack\` | contain a \`data/\` payload. |
| \`--has-resourcepack\` | contain an \`assets/\` payload. |
| \`--has-access-widener\` | ship or declare an access widener. |
| \`--has-services\` | declare \`META-INF/services\` providers. |
| \`--has-native\` | ship a native library. |
| \`--depends-on <ID>\` | depend on \`ID\`. Repeatable. |
| \`--dependency-of <ID>\` | be a dependency of \`ID\`. Repeatable; \`ID\` must be in the scanned set. |
| \`--transitive\` | follow the chain for \`--depends-on\` or \`--dependency-of\`. |
| \`--orphans-of <ID>\` | become orphaned if \`ID\` were removed. Repeatable; \`ID\` must be in the scanned set. |
| \`--include-target\` | add the \`--orphans-of\` target to the result. |
| \`--include-optional\` | count optional, recommended and suggested dependencies as edges. |
| \`--missing-deps\` | have required dependencies outside the scanned set. |
| \`--incompatible\` | be one side of a declared incompatibility. |
| \`--duplicate-id\` | declare an id shared with another JAR of the same loader. |
| \`--mixin-overlap\` | share a mixin target with another JAR. |

| Output | Prints |
| --- | --- |
| (none) | A table with the matched file, loader, side and match reasons. |
| \`--paths\` | One matched path per line. |
| \`-0, --print0\` | NUL-terminated paths for \`xargs -0\`. |
| \`--json\` | An array with \`file\`, \`type\`, \`side\`, \`ids\` and \`matches\`. |
| \`--exec <COMMAND>\` | Runs a command once per match. \`{}\` is replaced by the path; the path is appended when no argument contains \`{}\`. Everything after \`--exec\` belongs to the command, and no shell is used. |

\`filter\` reads JAR paths, not an archive on standard input.`;

const packages = [
	{ name: 'GitHub', url: site.repository, description: 'Source code, releases and issue tracker.' },
	{ name: 'crates.io', url: site.crates, description: 'The Rust crate.' },
	{ name: 'npm', url: site.npm, description: 'The npm package with typed JSON results.' },
	{ name: 'docs.rs', url: site.docsRs, description: 'API reference for the Rust crate.' },
	{
		name: 'Releases',
		url: site.releases,
		description: 'CLI installers for Windows, macOS and Linux.'
	},
	{
		name: 'Website source',
		url: site.website,
		description: 'The SvelteKit documentation site.'
	},
	{
		name: 'Contributing',
		url: site.contributing,
		description: 'Build, test and contribution guidelines.'
	}
];

/** Prerendered `llms.txt` with the project summary, usage and every documentation page. */
export const GET: RequestHandler = async () => {
	const sections = await getDocsNavigation();
	const lines = [
		`# ${site.name}`,
		'',
		`> ${summary}`,
		'',
		intro,
		'',
		install,
		'',
		usage,
		'',
		tasks,
		'',
		filtering,
		'',
		'## Full documentation',
		'',
		`- [llms-full.txt](${canonicalUrl('/llms-full.txt')}): Every documentation page concatenated as plain Markdown, for models that need the complete reference.`,
		'',
		'## Packages',
		'',
		...packages.map((pkg) => `- [${pkg.name}](${pkg.url}): ${pkg.description}`),
		'',
		'## Documentation',
		''
	];

	for (const section of sections) {
		if (section.name) {
			lines.push(`### ${section.name}`, '');
		}

		for (const doc of section.docs) {
			const url = canonicalUrl(getDocHref(doc.slug));
			const description = doc.metadata.description ?? site.docsDescription;

			lines.push(`- [${doc.metadata.title}](${url}): ${description}`);
		}

		lines.push('');
	}

	return new Response(lines.join('\n'), {
		headers: { 'content-type': 'text/plain; charset=utf-8' }
	});
};
