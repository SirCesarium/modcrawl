<script lang="ts">
	import './layout.css';
	import PageBackdrop from '#app/widgets/PageBackdrop.svelte';
	import { site } from '#app/seo/site.ts';
	import { page } from '$app/state';
	import type { LayoutProps } from './$types';
	import { onMount } from 'svelte';

	let { children }: LayoutProps = $props();
	let ready = $state(false);

	const hasOwnChrome = $derived(
		page.url.pathname === '/docs' || page.url.pathname.startsWith('/docs/')
	);

	onMount(() => {
		if (typeof document !== 'undefined' && 'fonts' in document) {
			const fallbackTimer = setTimeout(() => {
				ready = true;
			}, 350);

			document.fonts.ready.then(() => {
				clearTimeout(fallbackTimer);
				ready = true;
			});
		} else {
			ready = true;
		}
	});
</script>

<svelte:head>
	<link rel="icon" href="/favicon.ico" sizes="any" />
	<link rel="icon" href="/favicon-48x48.png" type="image/png" sizes="48x48" />
	<link rel="icon" href="/favicon-96x96.png" type="image/png" sizes="96x96" />
	<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
	<link rel="manifest" href="/site.webmanifest" />
	<link rel="alternate" type="text/plain" href="/llms.txt" title="modcrawl for LLMs" />
	<link rel="alternate" type="application/rss+xml" title="modcrawl releases" href={site.feed} />
	<meta name="theme-color" content="#0a0a0a" />
	<meta name="author" content="Cesar Marcano (SirCesarium)" />
	<meta name="creator" content="Cesar Marcano (SirCesarium)" />
	<meta name="publisher" content="modcrawl" />
	<meta name="keywords" content={site.keywords.join(', ')} />
</svelte:head>

{#if !hasOwnChrome}
	<PageBackdrop />
{/if}

<div
	class="relative z-10 w-full overflow-x-clip transition-opacity duration-500 ease-out {ready
		? 'opacity-100'
		: 'opacity-0'}"
>
	{@render children()}
</div>
