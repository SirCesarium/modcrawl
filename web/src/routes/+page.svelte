<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import AppBar from '#app/widgets/AppBar.svelte';
	import DownloadsModal from '#app/widgets/DownloadsModal.svelte';
	import HomeSections from '#app/widgets/HomeSections.svelte';
	import Logo from '#app/widgets/Logo.svelte';
	import ScrollHint from '#app/widgets/ScrollHint.svelte';
	import Button from '#app/components/Button.svelte';
	import Typewriter from '#app/components/Typewriter.svelte';
	import Typography from '#app/components/Typography.svelte';
	import Seo from '#app/seo/Seo.svelte';
	import { homeSchema } from '#app/seo/schema.ts';
	import { site } from '#app/seo/site.ts';

	let heroBrand: HTMLDivElement;
	let heroBrandVisible = $state(true);
	let downloadsOpen = $state(false);
	let reducedMotion = $state(false);

	onMount(() => {
		reducedMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

		const observer = new IntersectionObserver(
			(entries) => {
				const entry = entries[0];

				if (entry) heroBrandVisible = entry.isIntersecting;
			},
			{ rootMargin: '-56px 0px 0px 0px' }
		);

		observer.observe(heroBrand);

		return () => observer.disconnect();
	});
</script>

<Seo title={site.title} description={site.description} path="/" schema={homeSchema()} />

<AppBar showLogo={!heroBrandVisible} />

<main class="pt-14 sm:pt-16">
	<section
		data-accent-section="hero"
		class="relative isolate flex min-h-[calc(100svh-3.5rem)] flex-col items-center justify-center gap-10 px-5 pt-8 pb-24 sm:min-h-[calc(100svh-4rem)] sm:gap-12 sm:px-8 sm:pt-12 lg:px-12 xl:px-24 2xl:px-40"
	>
		<div class="pointer-events-none absolute inset-0 -z-10" aria-hidden="true">
			<div
				class="absolute top-1/2 left-1/2 h-96 w-[85vw] -translate-1/2 animate-fog bg-[radial-gradient(ellipse_at_center,rgba(179,92,255,0.16)_0%,rgba(179,92,255,0.05)_38%,transparent_70%)] sm:h-144 sm:w-xl lg:left-[10%] lg:translate-x-0"
			></div>
			<div
				class="absolute top-[20%] left-1/2 h-96 w-[90vw] -translate-x-1/2 animate-fog bg-[radial-gradient(ellipse_at_center,rgba(179,92,255,0.1)_0%,rgba(179,92,255,0.03)_40%,transparent_70%)] [animation-delay:-8s] sm:h-120 sm:w-2xl lg:left-[34%] lg:translate-x-0"
			></div>
			<div
				class="absolute right-0 -bottom-24 size-96 animate-fog bg-[radial-gradient(ellipse_at_center,rgba(254,128,25,0.1)_0%,rgba(254,128,25,0.03)_40%,transparent_70%)] [animation-delay:-14s] sm:right-[4%] sm:-bottom-40 sm:size-120"
			></div>
		</div>

		<div
			class="flex w-full max-w-2xl animate-hero-rise flex-col items-center gap-6 motion-reduce:animate-none sm:gap-8"
		>
			<div class="flex flex-col items-center gap-2 sm:flex-row sm:gap-4" bind:this={heroBrand}>
				<Logo />
				<Typography
					variant="h1"
					component="h1"
					pixel
					uppercase
					class="relative z-10 text-5xl drop-shadow-[-5px_5px_5px_rgba(0,0,0,1)] sm:text-6xl md:text-7xl lg:text-8xl"
				>
					<span class="bg-linear-to-r from-purple-200 to-purple-400 bg-clip-text text-transparent"
						>mod</span
					>crawl<span class="sr-only">, a Minecraft mod and plugin JAR analyzer</span>
				</Typography>
			</div>

			<Typography
				variant="h5"
				component="p"
				pixel
				uppercase
				class="max-w-sm text-center text-base leading-7 sm:max-w-none sm:text-xl sm:leading-8 md:text-2xl md:leading-9"
			>
				<Typewriter
					active
					{reducedMotion}
					speed={36}
					cursorClass="bg-purple-300"
					segments={[
						{ text: 'Analyze ' },
						{
							text: 'Minecraft',
							class: 'bg-linear-to-r from-purple-200 to-purple-400 bg-clip-text text-transparent'
						},
						{ text: ' mods and plugins!' }
					]}
				/>
			</Typography>

			<div
				class="flex animate-hero-rise flex-wrap items-center justify-center gap-4 [animation-delay:180ms] motion-reduce:animate-none"
			>
				<Button
					variant="outline"
					size="lg"
					pixel
					uppercase
					class="w-full max-w-xs sm:w-auto sm:min-w-44"
					onclick={() => (downloadsOpen = true)}
				>
					Download CLI
				</Button>
				<Button
					href={resolve('/docs')}
					variant="ghost"
					size="lg"
					pixel
					uppercase
					class="w-full max-w-xs sm:w-auto sm:min-w-44"
				>
					Documentation
				</Button>
			</div>
		</div>

		<ScrollHint />
	</section>

	<HomeSections openDownloads={() => (downloadsOpen = true)} />

	<DownloadsModal open={downloadsOpen} onclose={() => (downloadsOpen = false)} />
</main>
