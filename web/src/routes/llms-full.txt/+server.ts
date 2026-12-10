import { getDocsNavigation } from '#app/docs/loader.ts';
import { getDocHref } from '#app/docs/nav.ts';
import { canonicalUrl, site } from '#app/seo/site.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

const docSources = import.meta.glob<string>('../../../../docs/*.md', {
	query: '?raw',
	import: 'default',
	eager: true
});

const sources = new Map(
	Object.entries(docSources).map(([path, raw]) => [
		(path.split('/').pop() ?? '').replace(/\.md$/, ''),
		raw
	])
);

function stripFrontmatter(markdown: string): string {
	return markdown.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n?/, '').trim();
}

/**
 * Prerendered `llms-full.txt` with every documentation page as plain Markdown,
 * ordered by `docs/index.json`. The overview page is skipped because it is a
 * component-heavy landing page; its summary lives in `llms.txt`.
 */
export const GET: RequestHandler = async () => {
	const sections = await getDocsNavigation();
	const lines = [
		`# ${site.name} — full documentation`,
		'',
		`> ${site.description}`,
		'',
		'Every documentation page concatenated as plain Markdown, so a model can read the complete reference in one request. The generated index is at /llms.txt.',
		''
	];

	for (const section of sections) {
		for (const doc of section.docs) {
			if (doc.slug === 'home') continue;

			const raw = sources.get(doc.slug);
			if (!raw) continue;

			const url = canonicalUrl(getDocHref(doc.slug));

			lines.push('---', '', `## ${doc.metadata.title}`, '', `Source: ${url}`, '');
			lines.push(stripFrontmatter(raw), '');
		}
	}

	return new Response(lines.join('\n'), {
		headers: { 'content-type': 'text/plain; charset=utf-8' }
	});
};
