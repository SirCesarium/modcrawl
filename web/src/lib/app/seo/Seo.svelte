<script lang="ts">
	import { page } from '$app/state';
	import { canonicalUrl, site } from './site';

	interface Props {
		title: string;
		description?: string;
		path?: string;
		image?: string;
		imageAlt?: string;
		type?: 'website' | 'article';
		noindex?: boolean;
		schema?: Record<string, unknown> | Record<string, unknown>[];
	}

	let {
		title,
		description = site.description,
		path = page.url.pathname,
		image = site.ogImage,
		imageAlt = site.ogImageAlt,
		type = 'website',
		noindex = false,
		schema
	}: Props = $props();

	const canonical = $derived(canonicalUrl(path));
	const imageUrl = $derived(new URL(image, site.url).toString());
	const robots = $derived(
		noindex
			? 'noindex, follow'
			: 'index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1'
	);
	// Split so the Svelte parser does not read this string as the end of the component script.
	const closingScript = '</' + 'script>';
	const jsonLd = $derived(
		schema
			? `<script type="application/ld+json">${JSON.stringify(schema).replaceAll('<', '\\u003c')}${closingScript}`
			: null
	);
</script>

<svelte:head>
	<title>{title}</title>
	<meta name="description" content={description} />
	<meta name="robots" content={robots} />

	{#if !noindex}
		<link rel="canonical" href={canonical} />
	{/if}

	<meta property="og:type" content={type} />
	<meta property="og:site_name" content={site.name} />
	<meta property="og:locale" content="en_US" />
	<meta property="og:title" content={title} />
	<meta property="og:description" content={description} />
	{#if !noindex}
		<meta property="og:url" content={canonical} />
	{/if}
	<meta property="og:image" content={imageUrl} />
	<meta property="og:image:alt" content={imageAlt} />
	<meta property="og:image:width" content="1200" />
	<meta property="og:image:height" content="630" />

	<meta name="twitter:card" content="summary_large_image" />
	<meta name="twitter:site" content={site.twitter} />
	<meta name="twitter:creator" content={site.twitter} />
	<meta name="twitter:title" content={title} />
	<meta name="twitter:description" content={description} />
	<meta name="twitter:image" content={imageUrl} />
	<meta name="twitter:image:alt" content={imageAlt} />

	{#if jsonLd}
		<!-- eslint-disable-next-line svelte/no-at-html-tags -- static JSON-LD, escaped for the script context -->
		{@html jsonLd}
	{/if}
</svelte:head>
