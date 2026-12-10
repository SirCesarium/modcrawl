<script lang="ts">
	import './layout.css';
	import PageBackdrop from '#app/widgets/PageBackdrop.svelte';
	import { site } from '#app/seo/site.ts';
	import { page } from '$app/state';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const hasOwnChrome = $derived(
		page.url.pathname === '/docs' || page.url.pathname.startsWith('/docs/')
	);
</script>

<svelte:head>
	<link rel="icon" type="image/png" sizes="48x48" href="/favicon-48x48.png" />
	<link rel="icon" type="image/png" sizes="96x96" href="/favicon-96x96.png" />
	<link rel="shortcut icon" href="/favicon.ico" />
	<link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png" />
	<link rel="manifest" href="/site.webmanifest" />
	<link rel="alternate" type="text/plain" href="/llms.txt" title="modcrawl for LLMs" />
	<link
		rel="alternate"
		type="text/plain"
		href="/llms-full.txt"
		title="modcrawl full documentation"
	/>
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

<div class="relative z-10 w-full overflow-x-clip">
	{@render children()}
</div>
