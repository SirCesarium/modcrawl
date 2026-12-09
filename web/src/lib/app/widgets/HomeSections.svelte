<script lang="ts">
	import { onMount } from 'svelte';
	import { cubicOut } from 'svelte/easing';
	import { fly } from 'svelte/transition';
	import { resolve } from '$app/paths';
	import { DEFAULT_STARFIELD_ACCENT, setStarfieldAccent, type Rgb } from '../backdrop/starfield';
	import Badge from '#app/components/Badge.svelte';
	import Button from '#app/components/Button.svelte';
	import Code from '#app/components/Code.svelte';
	import Icon from '#app/components/Icon.svelte';
	import PlatformMarquee, { type MarqueeItem } from '#app/widgets/PlatformMarquee.svelte';
	import Typewriter from '#app/components/Typewriter.svelte';
	import Typography from '#app/components/Typography.svelte';

	type SurfaceId = 'cli' | 'rust' | 'wasm';
	type SectionId = 'loaders' | 'graph' | 'mixins' | 'surfaces' | 'faq' | 'local';
	type AccentSectionId = 'hero' | SectionId;

	interface Props {
		openDownloads: () => void;
	}

	let { openDownloads }: Props = $props();

	const SECTION_ACCENTS: Record<AccentSectionId, Rgb> = {
		hero: DEFAULT_STARFIELD_ACCENT,
		loaders: [179, 92, 255],
		graph: [251, 191, 36],
		mixins: [251, 113, 133],
		surfaces: [251, 146, 60],
		faq: [167, 139, 250],
		local: [192, 132, 252]
	};

	interface FaqItem {
		question: string;
		answer: string;
	}

	const faqs: FaqItem[] = [
		{
			question: 'Can I run modcrawl in the browser?',
			answer:
				'Yes. The npm package ships the same engine as WebAssembly, so it runs wherever JavaScript does.'
		},
		{
			question: 'Which mod loaders and plugin platforms are supported?',
			answer:
				'Fabric, Quilt, Forge (mods.toml and legacy mcmod.info), NeoForge, Bukkit, Spigot, Paper, Folia, BungeeCord, and Velocity, including nested Jar-in-Jar archives.'
		},
		{
			question: 'How does client and server side detection work?',
			answer:
				'It combines loader metadata, mixin configuration sections, and bytecode annotations (@Environment, @OnlyIn) to classify each JAR as client, server, both, or unknown.'
		},
		{
			question: 'Can it find dependency and mixin conflicts across a pack?',
			answer:
				'Yes. The dependency graph resolves mod IDs and provides aliases to spot missing dependencies, orphans, duplicate IDs, and incompatible pairs, while mixins --conflicts flags method-level injector collisions.'
		},
		{
			question: 'Can I automate modcrawl in CI or embed it in an app?',
			answer:
				'Yes. Every CLI subcommand supports --json output, and the same engine is available as a Rust crate and a WebAssembly npm package.'
		}
	];

	interface SurfaceExample {
		id: SurfaceId;
		label: string;
		language: string;
		docSlug: string;
		docLabel: string;
		code: string;
	}

	const modLoaders: MarqueeItem[] = [
		{ name: 'Fabric', logo: '/icons/loaders/fabric.png', href: 'https://fabricmc.net/' },
		{ name: 'Quilt', logo: '/icons/loaders/quilt.svg', href: 'https://quiltmc.org/' },
		{ name: 'Forge', logo: '/icons/loaders/forge.png', href: 'https://files.minecraftforge.net/' },
		{ name: 'NeoForge', logo: '/icons/loaders/neoforge.svg', href: 'https://neoforged.net/' }
	];

	const serverPlatforms: MarqueeItem[] = [
		{ name: 'Paper', logo: '/icons/loaders/paper.png', href: 'https://papermc.io/software/paper' },
		{ name: 'Folia', logo: '/icons/loaders/folia.png', href: 'https://papermc.io/software/folia' },
		{ name: 'Spigot', logo: '/icons/loaders/spigot.png', href: 'https://www.spigotmc.org/' },
		{ name: 'Bukkit', logo: '/icons/loaders/bukkit.png', href: 'https://dev.bukkit.org/' },
		{
			name: 'BungeeCord',
			logo: '/icons/loaders/spigot.png',
			href: 'https://www.spigotmc.org/wiki/bungeecord/'
		},
		{
			name: 'Velocity',
			logo: '/icons/loaders/paper.png',
			href: 'https://papermc.io/software/velocity'
		}
	];

	const surfaces: SurfaceExample[] = [
		{
			id: 'cli',
			label: 'CLI',
			language: 'bash',
			docSlug: 'commands',
			docLabel: 'CLI commands',
			code: `modcrawl filter ./mods --missing-deps --incompatible
modcrawl mixins ./mods --conflicts
modcrawl filter ./mods --loader fabric --side client -0`
		},
		{
			id: 'rust',
			label: 'Rust',
			language: 'rust',
			docSlug: 'rust',
			docLabel: 'Rust crate',
			code: `use std::path::Path;

use modcrawl::GraphBuilder;

let mut builder = GraphBuilder::new();
builder.add_path(Path::new("./mods/sodium.jar"))?;

for missing in builder.build().missing_dependencies() {
    println!("{} -> {}", missing.file, missing.id);
}`
		},
		{
			id: 'wasm',
			label: 'WASM',
			language: 'typescript',
			docSlug: 'wasm',
			docLabel: 'WASM API',
			code: `import init, { classify_json } from 'modcrawl';

await init();
const info = JSON.parse(classify_json(jarBytes));`
		}
	];

	const graphCapabilities = [
		'Missing dependencies',
		'Duplicate mod IDs',
		'Incompatible pairs',
		'Orphaned libraries'
	];

	const mixinCapabilities = [
		'Java class versions',
		'Constant pool search',
		'Duplicate classes',
		'Mixin injector collisions'
	];

	const sectionShell = 'mx-auto w-full max-w-7xl px-5 py-16 sm:px-8 sm:py-32';
	const closingShell = 'mx-auto w-full max-w-7xl px-5 py-16 sm:px-8 sm:py-20';
	const splitGrid = 'grid grid-cols-1 items-start gap-12 lg:grid-cols-12 lg:gap-16';
	const sectionBadge = 'px-3 py-1.5 uppercase';

	let activeSurface = $state<SurfaceId>('cli');
	let openFaqs = $state<Record<string, boolean>>({});
	let reducedMotion = $state(false);
	let visible = $state<Record<SectionId, boolean>>({
		loaders: false,
		graph: false,
		mixins: false,
		surfaces: false,
		faq: false,
		local: false
	});

	const currentSurface = $derived(
		surfaces.find((surface) => surface.id === activeSurface) ?? surfaces[0]!
	);

	function revealClass(id: SectionId, delayClass = ''): string {
		const shown = visible[id] || reducedMotion;

		return `transition-[opacity,transform] duration-700 ease-[cubic-bezier(0.16,1,0.3,1)] motion-reduce:translate-y-0 motion-reduce:opacity-100 motion-reduce:transition-none ${delayClass} ${
			shown ? 'translate-y-0 opacity-100' : 'translate-y-6 opacity-0'
		}`;
	}

	onMount(() => {
		reducedMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

		if (reducedMotion || typeof IntersectionObserver === 'undefined') {
			visible = {
				loaders: true,
				graph: true,
				mixins: true,
				surfaces: true,
				faq: true,
				local: true
			};
			return;
		}

		const observer = new IntersectionObserver(
			(entries) => {
				for (const entry of entries) {
					if (!entry.isIntersecting) continue;
					const id = entry.target.getAttribute('data-reveal-id') as SectionId | null;

					if (id) {
						visible[id] = true;
						observer.unobserve(entry.target);
					}
				}
			},
			{ threshold: 0.14, rootMargin: '0px 0px -48px 0px' }
		);

		const targets = document.querySelectorAll<HTMLElement>('[data-reveal-id]');

		for (const el of targets) observer.observe(el);

		const accentObserver = new IntersectionObserver(
			(entries) => {
				for (const entry of entries) {
					if (!entry.isIntersecting) continue;
					const id = entry.target.getAttribute('data-accent-section') as AccentSectionId | null;

					if (id) {
						setStarfieldAccent(SECTION_ACCENTS[id]);
					}
				}
			},
			{ rootMargin: '-25% 0px -25% 0px', threshold: 0 }
		);

		const accentTargets = document.querySelectorAll<HTMLElement>('[data-accent-section]');

		for (const el of accentTargets) accentObserver.observe(el);

		return () => {
			observer.disconnect();
			accentObserver.disconnect();
			setStarfieldAccent(DEFAULT_STARFIELD_ACCENT);
		};
	});
</script>

<section
	id="loaders"
	data-reveal-id="loaders"
	data-accent-section="loaders"
	class="relative isolate flex w-full scroll-mt-16 flex-col justify-center border-t border-white/10 sm:min-h-svh"
>
	<div
		class="pointer-events-none absolute top-12 left-1/2 -z-10 h-72 w-2xl -translate-x-1/2 bg-[radial-gradient(ellipse_at_center,rgba(179,92,255,0.1)_0%,transparent_70%)]"
		aria-hidden="true"
	></div>

	<div class={sectionShell}>
		<div class={splitGrid}>
			<div class="lg:col-span-6 xl:col-span-5 {revealClass('loaders')}">
				<div class="mb-4">
					<Badge variant="topic" class={sectionBadge}>Loaders &amp; sides</Badge>
				</div>
				<Typography variant="h2" pixel uppercase class="text-3xl sm:text-4xl md:text-5xl">
					<Typewriter
						active={visible.loaders}
						{reducedMotion}
						cursorClass="bg-purple-300"
						segments={[
							{ text: 'Identify loaders and ' },
							{
								text: 'side',
								class: 'bg-linear-to-r from-purple-200 to-purple-400 bg-clip-text text-transparent'
							},
							{ text: ' support' }
						]}
					/>
				</Typography>
				<p class="mt-5 text-base leading-7 text-neutral-400 sm:text-lg sm:leading-8">
					Reads mod manifests, nested Jar-in-Jar archives, mixin configs, and bytecode annotations
					to classify client, server, or both.
				</p>

				<div class="mt-8 flex flex-wrap gap-4">
					<Button
						href={resolve('/docs/[slug]', { slug: 'loader' })}
						variant="ghost"
						size="md"
						pixel
						uppercase
					>
						Loaders
					</Button>
					<Button
						href={resolve('/docs/[slug]', { slug: 'side' })}
						variant="ghost"
						size="md"
						pixel
						uppercase
					>
						Side detection
					</Button>
				</div>
			</div>

			<div class="lg:col-span-6 lg:self-center xl:col-span-7 {revealClass('loaders', 'delay-150')}">
				<Code
					language="bash"
					class="my-0"
					code={`# Identify the mod loader
modcrawl loader sodium-fabric-0.6.0.jar

# Classify client, server, or both
modcrawl side sodium-fabric-0.6.0.jar`}
				/>
			</div>
		</div>

		<div
			class="mt-16 flex flex-col gap-10 sm:mt-20 sm:gap-12 {revealClass('loaders', 'delay-300')}"
		>
			<PlatformMarquee label="Mod loaders" items={modLoaders} />
			<PlatformMarquee label="Server platforms" items={serverPlatforms} reverse />
		</div>
	</div>
</section>

<section
	id="graph"
	data-reveal-id="graph"
	data-accent-section="graph"
	class="relative isolate flex w-full scroll-mt-16 flex-col justify-center border-t border-white/10 bg-neutral-950/60 sm:min-h-svh"
>
	<div
		class="pointer-events-none absolute top-1/2 left-[12%] -z-10 size-72 -translate-y-1/2 bg-[radial-gradient(ellipse_at_center,rgba(251,191,36,0.08)_0%,transparent_70%)]"
		aria-hidden="true"
	></div>

	<div class="{sectionShell} {splitGrid}">
		<div class="lg:col-span-6 xl:col-span-5 {revealClass('graph')}">
			<div class="mb-4">
				<Badge
					variant="topic"
					class="{sectionBadge} border-amber-400/30 bg-amber-950/40 text-amber-200"
				>
					Dependency graph
				</Badge>
			</div>
			<Typography variant="h2" pixel uppercase class="text-3xl sm:text-4xl md:text-5xl">
				<Typewriter
					active={visible.graph}
					{reducedMotion}
					cursorClass="bg-amber-300"
					segments={[
						{ text: 'Catch ' },
						{
							text: 'broken',
							class: 'bg-linear-to-r from-amber-200 to-amber-400 bg-clip-text text-transparent'
						},
						{ text: ' modpacks early' }
					]}
				/>
			</Typography>
			<p class="mt-5 text-base leading-7 text-neutral-400 sm:text-lg sm:leading-8">
				Resolves mod IDs and <code class="font-mono text-amber-200">provides</code> aliases across an
				entire folder to surface missing dependencies, duplicate IDs, and incompatible pairs.
			</p>

			<div class="mt-8 flex flex-wrap gap-4">
				<Button
					href={resolve('/docs/[slug]', { slug: 'graph' })}
					variant="ghost"
					color="warning"
					size="md"
					pixel
					uppercase
				>
					Dependency graph
				</Button>
				<Button
					href={resolve('/docs/[slug]', { slug: 'filter' })}
					variant="ghost"
					color="warning"
					size="md"
					pixel
					uppercase
				>
					Pack filtering
				</Button>
			</div>
		</div>

		<div
			class="flex flex-col gap-6 lg:col-span-6 lg:self-center xl:col-span-7 {revealClass(
				'graph',
				'delay-150'
			)}"
		>
			<Code
				language="bash"
				class="my-0"
				code={`# Spot missing dependencies and incompatibilities
modcrawl filter ./mods --missing-deps --incompatible

# Find orphaned libraries left behind by a mod
modcrawl filter ./mods --orphans-of sodium`}
			/>

			<ul class="border-y border-white/10">
				{#each graphCapabilities as capability (capability)}
					<li
						class="flex items-center gap-3 border-b border-white/8 py-3.5 font-mono text-base text-neutral-300 last:border-b-0"
					>
						<span class="size-1.5 shrink-0 bg-amber-400/80" aria-hidden="true"></span>
						{capability}
					</li>
				{/each}
			</ul>
		</div>
	</div>
</section>

<section
	id="mixins"
	data-reveal-id="mixins"
	data-accent-section="mixins"
	class="relative isolate flex w-full scroll-mt-16 flex-col justify-center border-t border-white/10 sm:min-h-svh"
>
	<div
		class="pointer-events-none absolute top-1/2 right-[10%] -z-10 size-72 -translate-y-1/2 bg-[radial-gradient(ellipse_at_center,rgba(244,63,94,0.08)_0%,transparent_70%)]"
		aria-hidden="true"
	></div>

	<div class="{sectionShell} {splitGrid}">
		<div class="lg:col-span-6 xl:col-span-5 {revealClass('mixins')}">
			<div class="mb-4">
				<Badge
					variant="topic"
					class="{sectionBadge} border-rose-400/30 bg-rose-950/40 text-rose-200"
				>
					Bytecode &amp; mixins
				</Badge>
			</div>
			<Typography variant="h2" pixel uppercase class="text-3xl sm:text-4xl md:text-5xl">
				<Typewriter
					active={visible.mixins}
					{reducedMotion}
					cursorClass="bg-rose-300"
					segments={[
						{ text: 'Spot ' },
						{
							text: 'mixin',
							class: 'bg-linear-to-r from-rose-200 to-rose-400 bg-clip-text text-transparent'
						},
						{ text: ' and class conflicts' }
					]}
				/>
			</Typography>
			<p class="mt-5 text-base leading-7 text-neutral-400 sm:text-lg sm:leading-8">
				Parses <code class="font-mono text-rose-200">.class</code> files directly to list Java
				versions, grep constant pools, find duplicate classes, and detect method-level
				<code class="font-mono text-rose-200">@Mixin</code> injector collisions.
			</p>

			<div class="mt-8 flex flex-wrap gap-4">
				<Button
					href={resolve('/docs/[slug]', { slug: 'mixins' })}
					variant="ghost"
					color="danger"
					size="md"
					pixel
					uppercase
				>
					Mixins
				</Button>
				<Button
					href={resolve('/docs/[slug]', { slug: 'classes' })}
					variant="ghost"
					color="danger"
					size="md"
					pixel
					uppercase
				>
					Classfile tools
				</Button>
			</div>
		</div>

		<div
			class="flex flex-col gap-6 lg:col-span-6 lg:self-center xl:col-span-7 {revealClass(
				'mixins',
				'delay-150'
			)}"
		>
			<Code
				language="bash"
				class="my-0"
				code={`# Report method-level injector conflicts across JARs
modcrawl mixins ./mods --conflicts

# Find duplicate .class entries across a modpack
modcrawl dupes ./mods`}
			/>

			<ul class="border-y border-white/10">
				{#each mixinCapabilities as capability (capability)}
					<li
						class="flex items-center gap-3 border-b border-white/8 py-3.5 font-mono text-base text-neutral-300 last:border-b-0"
					>
						<span class="size-1.5 shrink-0 bg-rose-400/80" aria-hidden="true"></span>
						{capability}
					</li>
				{/each}
			</ul>
		</div>
	</div>
</section>

<section
	id="surfaces"
	data-reveal-id="surfaces"
	data-accent-section="surfaces"
	class="relative isolate flex w-full scroll-mt-16 flex-col justify-center border-t border-white/10 bg-neutral-950/60 sm:min-h-svh"
>
	<div
		class="pointer-events-none absolute right-[10%] bottom-0 -z-10 size-80 bg-[radial-gradient(ellipse_at_center,rgba(254,128,25,0.08)_0%,transparent_70%)]"
		aria-hidden="true"
	></div>

	<div class={sectionShell}>
		<div class="grid grid-cols-1 gap-10 lg:grid-cols-12 lg:items-start lg:gap-16">
			<div class="lg:col-span-6 xl:col-span-5 {revealClass('surfaces')}">
				<div class="mb-4">
					<Badge
						variant="topic"
						class="{sectionBadge} border-orange-400/30 bg-orange-950/40 text-orange-200"
					>
						CLI · Rust · WASM
					</Badge>
				</div>
				<Typography variant="h2" pixel uppercase class="text-3xl sm:text-4xl md:text-5xl">
					<Typewriter
						active={visible.surfaces}
						{reducedMotion}
						cursorClass="bg-orange-300"
						segments={[
							{ text: 'Run it ' },
							{
								text: 'anywhere',
								class: 'bg-linear-to-r from-orange-200 to-orange-400 bg-clip-text text-transparent'
							}
						]}
					/>
				</Typography>
				<p class="mt-5 text-base leading-7 text-neutral-400 sm:text-lg sm:leading-8">
					The same engine ships as a command-line tool, a Rust crate, and a WebAssembly package.
				</p>

				<div class="mt-8 flex flex-wrap gap-4">
					<Button
						variant="outline"
						color="warning"
						size="md"
						pixel
						uppercase
						onclick={openDownloads}
					>
						Download CLI
					</Button>
					<Button
						href={resolve('/docs/[slug]', { slug: currentSurface.docSlug })}
						variant="ghost"
						color="warning"
						size="md"
						pixel
						uppercase
					>
						{currentSurface.docLabel}
					</Button>
				</div>
			</div>

			<div class="lg:col-span-6 xl:col-span-7 {revealClass('surfaces', 'delay-150')}">
				<div class="mb-4 flex flex-wrap gap-3" role="tablist" aria-label="Usage examples">
					{#each surfaces as surface (surface.id)}
						<Button
							size="md"
							pixel
							uppercase
							color="warning"
							variant={activeSurface === surface.id ? 'solid' : 'outline'}
							role="tab"
							aria-selected={activeSurface === surface.id}
							onclick={() => (activeSurface = surface.id)}
						>
							{surface.label}
						</Button>
					{/each}
				</div>

				{#key currentSurface.id}
					<div
						in:fly={{
							y: reducedMotion ? 0 : 8,
							duration: reducedMotion ? 0 : 220,
							easing: cubicOut
						}}
					>
						<Code
							code={currentSurface.code}
							language={currentSurface.language}
							class="my-0 min-h-48"
						/>
					</div>
				{/key}
			</div>
		</div>
	</div>
</section>

<section
	id="faq"
	data-reveal-id="faq"
	data-accent-section="faq"
	class="w-full scroll-mt-16 border-t border-white/10"
>
	<div class={sectionShell}>
		<div class="grid grid-cols-1 gap-10 lg:grid-cols-12 lg:items-start lg:gap-16">
			<div class="lg:col-span-5 {revealClass('faq')}">
				<div class="mb-4">
					<Badge variant="topic" class={sectionBadge}>FAQ</Badge>
				</div>
				<Typography variant="h2" pixel uppercase class="text-3xl sm:text-4xl md:text-5xl">
					<Typewriter
						active={visible.faq}
						{reducedMotion}
						cursorClass="bg-purple-300"
						segments={[
							{ text: 'Frequently asked ' },
							{
								text: 'questions',
								class: 'bg-linear-to-r from-purple-200 to-purple-400 bg-clip-text text-transparent'
							}
						]}
					/>
				</Typography>
				<p class="mt-5 text-base leading-7 text-neutral-400 sm:text-lg sm:leading-8">
					Answers about local analysis, supported platforms, side detection, and automation.
				</p>
				<div class="mt-8">
					<Button href={resolve('/docs')} variant="ghost" size="md" pixel uppercase>
						Read the docs
					</Button>
				</div>
			</div>

			<div class="flex flex-col gap-3 lg:col-span-7 {revealClass('faq', 'delay-150')}">
				{#each faqs as item, index (item.question)}
					{@const open = openFaqs[item.question] === true}
					<div
						class="border border-white/10 bg-neutral-950/75 shadow-[3px_3px_0_0_rgba(0,0,0,0.85)] transition-colors {open
							? 'border-purple-400/40'
							: ''}"
					>
						<h3>
							<button
								type="button"
								aria-expanded={open}
								aria-controls="faq-answer-{index}"
								onclick={() => (openFaqs[item.question] = !open)}
								class="flex w-full cursor-pointer items-center justify-between gap-4 px-5 py-4 text-left text-sm font-medium text-neutral-100 transition-colors select-none hover:text-purple-200 sm:text-base"
							>
								<span>{item.question}</span>
								<span
									class="shrink-0 font-mono text-lg leading-none text-purple-300 transition-transform duration-200 {open
										? 'rotate-45'
										: ''}"
									aria-hidden="true"
								>
									+
								</span>
							</button>
						</h3>
						<div
							id="faq-answer-{index}"
							class="grid transition-[grid-template-rows] duration-200 ease-out {open
								? 'grid-rows-[1fr]'
								: 'grid-rows-[0fr]'}"
							aria-hidden={!open}
						>
							<div class="overflow-hidden">
								<div class="border-t border-white/8 px-5 py-4 text-sm leading-7 text-neutral-400">
									{item.answer}
								</div>
							</div>
						</div>
					</div>
				{/each}
			</div>
		</div>
	</div>
</section>

<section
	id="local"
	data-reveal-id="local"
	data-accent-section="local"
	class="w-full scroll-mt-16 border-t border-white/10 bg-neutral-950/60"
>
	<div class={closingShell}>
		<div
			class="relative grid grid-cols-1 gap-8 overflow-hidden border border-purple-400/25 bg-[linear-gradient(135deg,rgba(88,28,135,0.18)_0%,rgba(23,23,23,0.85)_55%,rgba(124,45,18,0.16)_100%)] p-7 shadow-[4px_4px_0_0_rgba(0,0,0,0.85)] sm:p-10 lg:grid-cols-12 lg:items-center lg:gap-10 {revealClass(
				'local'
			)}"
		>
			<span
				class="pointer-events-none absolute inset-x-0 top-0 h-0.5 bg-linear-to-r from-purple-400/80 via-purple-300/40 to-orange-400/80"
				aria-hidden="true"
			></span>

			<div class="lg:col-span-7">
				<Typography variant="h2" pixel uppercase class="text-3xl sm:text-4xl md:text-5xl">
					<Typewriter
						active={visible.local}
						{reducedMotion}
						cursorClass="bg-purple-300"
						segments={[{ text: 'Enough reading' }]}
					/>
				</Typography>
				<p class="mt-4 text-base leading-7 text-neutral-300 sm:text-lg">
					Visit the docs to get started, or head to GitHub for the source and issues.
				</p>
			</div>

			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:col-span-5">
				<Button href={resolve('/docs')} variant="solid" full pixel uppercase>Read the docs</Button>
				<Button
					href="https://github.com/SirCesarium/modcrawl"
					target="_blank"
					rel="noopener noreferrer"
					variant="outline"
					icon="github"
					full
					pixel
					uppercase
				>
					GitHub
				</Button>
			</div>
		</div>
	</div>
</section>

<footer class="relative w-full border-t border-white/10 bg-neutral-950/85">
	<span
		class="pointer-events-none absolute inset-x-0 top-0 h-px bg-linear-to-r from-transparent via-purple-400/45 to-transparent"
		aria-hidden="true"
	></span>

	<div
		class="mx-auto grid w-full max-w-6xl grid-cols-1 gap-10 px-5 py-14 sm:px-8 sm:py-16 md:grid-cols-12"
	>
		<div class="flex flex-col gap-3 md:col-span-5">
			<div class="flex items-center gap-3">
				<Icon name="modcrawl" size={32} alt="" aria-hidden="true" />
				<Typography
					variant="h4"
					component="span"
					pixel
					uppercase
					class="text-xl text-neutral-100 sm:text-2xl"
				>
					<span class="bg-linear-to-r from-purple-200 to-purple-400 bg-clip-text text-transparent"
						>mod</span
					>crawl
				</Typography>
			</div>
			<p class="max-w-xs text-sm leading-6 text-neutral-400">
				Inspect Minecraft mods and plugins locally with the CLI or Rust.
			</p>
		</div>

		<nav
			aria-label="Footer"
			class="grid grid-cols-2 gap-8 sm:grid-cols-3 md:col-span-7 md:justify-items-end"
		>
			<div class="flex flex-col gap-2.5 text-xs">
				<Typography variant="caption" pixel uppercase class="text-purple-300">Docs</Typography>
				<a href={resolve('/docs')} class="text-neutral-400 transition-colors hover:text-purple-200">
					Overview
				</a>
				<a
					href={resolve('/docs/[slug]', { slug: 'commands' })}
					class="text-neutral-400 transition-colors hover:text-purple-200"
				>
					CLI
				</a>
				<a
					href={resolve('/docs/[slug]', { slug: 'rust' })}
					class="text-neutral-400 transition-colors hover:text-purple-200"
				>
					Rust
				</a>
				<a
					href={resolve('/docs/[slug]', { slug: 'wasm' })}
					class="text-neutral-400 transition-colors hover:text-purple-200"
				>
					WASM
				</a>
			</div>

			<div class="flex flex-col gap-2.5 text-xs">
				<Typography variant="caption" pixel uppercase class="text-purple-300">Packages</Typography>
				<a
					href="https://crates.io/crates/modcrawl"
					target="_blank"
					rel="noopener noreferrer"
					class="text-neutral-400 transition-colors hover:text-purple-200"
				>
					crates.io
				</a>
				<a
					href="https://docs.rs/modcrawl"
					target="_blank"
					rel="noopener noreferrer"
					class="text-neutral-400 transition-colors hover:text-purple-200"
				>
					docs.rs
				</a>
				<a
					href="https://www.npmjs.com/package/modcrawl"
					target="_blank"
					rel="noopener noreferrer"
					class="text-neutral-400 transition-colors hover:text-purple-200"
				>
					npm
				</a>
			</div>

			<div class="flex flex-col gap-2.5 text-xs">
				<Typography variant="caption" pixel uppercase class="text-orange-300">Project</Typography>
				<button
					type="button"
					class="text-left text-neutral-400 transition-colors hover:text-orange-200"
					onclick={openDownloads}
				>
					Download CLI
				</button>
				<a
					href="https://github.com/SirCesarium/modcrawl"
					target="_blank"
					rel="noopener noreferrer"
					class="text-neutral-400 transition-colors hover:text-orange-200"
				>
					GitHub
				</a>
				<a
					href="https://github.com/SirCesarium/modcrawl/releases"
					target="_blank"
					rel="noopener noreferrer"
					class="text-neutral-400 transition-colors hover:text-orange-200"
				>
					Releases
				</a>
				<a
					href="https://github.com/SirCesarium/modcrawl/issues"
					target="_blank"
					rel="noopener noreferrer"
					class="text-neutral-400 transition-colors hover:text-orange-200"
				>
					Issues
				</a>
			</div>
		</nav>
	</div>
</footer>
