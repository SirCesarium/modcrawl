<script lang="ts">
	import { resolve } from '$app/paths';
	import Button from '#app/components/Button.svelte';
	import Seo from '#app/seo/Seo.svelte';

	const description =
		'The page you are looking for does not exist. Check the URL, or go back to the app or documentation.';
</script>

<Seo title="Page not found · modcrawl" {description} noindex />

<main class="flex min-h-screen flex-col items-center justify-center gap-6 px-5 py-16 text-center">
	<p class="font-mono text-sm tracking-widest text-purple-300 uppercase">404</p>

	<h1 class="text-3xl font-bold tracking-tight text-neutral-100 sm:text-4xl">Page not found</h1>

	<p class="max-w-md text-[15px] leading-7 text-neutral-400 sm:text-base">
		The page you are looking for does not exist. Check the URL, or go back to the app or
		documentation.
	</p>

	<div class="flex flex-wrap items-center justify-center gap-3">
		<Button href={resolve('/')} variant="outline" pixel uppercase>Back to modcrawl</Button>
		<Button href={resolve('/docs')} variant="ghost" pixel uppercase>Open the documentation</Button>
	</div>
</main>
