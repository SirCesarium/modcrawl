<script lang="ts">
	import { page } from '$app/state';
	import Badge from '#app/components/Badge.svelte';
	import Seo from '#app/seo/Seo.svelte';
	import { docsSchema } from '#app/seo/schema.ts';
	import { docTitle, site } from '#app/seo/site.ts';
	import type { LoadedDoc } from './types';

	interface Props {
		doc: LoadedDoc;
	}

	let { doc }: Props = $props();
	const DocComponent = $derived(doc.component);
	const isOverview = $derived(doc.slug === 'home');
	const path = $derived(page.url.pathname);

	const title = $derived(
		isOverview ? site.docsTitle : docTitle(doc.metadata.seoTitle ?? doc.metadata.title)
	);
	const description = $derived(
		doc.metadata.description ?? (isOverview ? site.docsDescription : site.description)
	);
	const breadcrumbs = $derived([
		{ name: 'Home', path: '/' },
		{ name: 'Documentation', path: '/docs' },
		...(isOverview ? [] : [{ name: doc.metadata.title, path }])
	]);
	const schema = $derived(
		docsSchema({
			type: isOverview ? 'CollectionPage' : 'TechArticle',
			title: doc.metadata.title,
			description,
			path,
			section: doc.metadata.section,
			updated: doc.metadata.updated,
			breadcrumbs
		})
	);
</script>

<Seo {title} {description} {path} {schema} />

<article class="min-w-0">
	<header class="mb-8 border-b border-white/[0.07] pb-6">
		<h1
			class="text-[1.75rem] leading-tight font-bold tracking-tight text-neutral-100 sm:text-[2rem]"
		>
			{doc.metadata.title}
		</h1>

		{#if doc.metadata.description}
			<p class="mt-3 text-[15px] leading-7 text-neutral-400 sm:text-base">
				{doc.metadata.description}
			</p>
		{/if}

		{#if doc.metadata.topics && doc.metadata.topics.length > 0}
			<div class="mt-4 flex flex-wrap gap-2">
				{#each doc.metadata.topics as topic (topic)}
					<Badge variant="topic">#{topic}</Badge>
				{/each}
			</div>
		{/if}
	</header>

	<DocComponent />
</article>
