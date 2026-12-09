import { getAllDocs } from '#app/docs/loader.ts';
import { getDocHref } from '#app/docs/nav.ts';
import { isoDateTime } from '#app/seo/datetime.ts';
import { canonicalUrl, site } from '#app/seo/site.ts';
import { escapeXml } from '#app/seo/xml.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

/** Prerendered sitemap for the landing page and every documentation page. */
export const GET: RequestHandler = async () => {
	const docs = await getAllDocs();
	const entries = [
		{ path: '/', updated: site.updated },
		...docs.map((doc) => ({ path: getDocHref(doc.slug), updated: doc.metadata.updated }))
	];

	const urls = entries
		.map((entry) => {
			const lastmod = entry.updated ? `\n\t\t<lastmod>${isoDateTime(entry.updated)}</lastmod>` : '';

			return `	<url>
		<loc>${escapeXml(canonicalUrl(entry.path))}</loc>${lastmod}
	</url>`;
		})
		.join('\n');

	const body = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls}
</urlset>
`;

	return new Response(body, {
		headers: { 'content-type': 'application/xml; charset=utf-8' }
	});
};
