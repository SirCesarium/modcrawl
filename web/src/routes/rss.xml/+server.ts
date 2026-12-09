import { canonicalUrl, site } from '#app/seo/site.ts';
import { escapeXml } from '#app/seo/xml.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

const changelogModules = import.meta.glob<string>('../../../../CHANGELOG.md', {
	query: '?raw',
	import: 'default',
	eager: true
});

interface Release {
	version: string;
	date: string;
	body: string;
}

function parseChangelog(markdown: string): Release[] {
	const releases: Release[] = [];
	let current: Release | null = null;

	for (const line of markdown.split(/\r?\n/)) {
		const heading = /^## \[([^\]]+)\] - (\d{4}-\d{2}-\d{2})$/.exec(line);

		if (heading) {
			const version = heading[1];
			const date = heading[2];

			if (version && date) {
				current = { version, date, body: '' };
				releases.push(current);
			}

			continue;
		}

		if (line.startsWith('## ')) {
			current = null;
			continue;
		}

		if (current) {
			current.body += `${line}\n`;
		}
	}

	return releases;
}

function toPlainText(markdown: string): string {
	return markdown
		.replace(/```[\s\S]*?```/g, ' ')
		.replace(/`([^`]+)`/g, '$1')
		.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
		.replace(/^#{1,6}\s+/gm, '')
		.replace(/^\s*[-*]\s+/gm, '• ')
		.replace(/\*\*([^*]+)\*\*/g, '$1')
		.replace(/\*([^*]+)\*/g, '$1')
		.replace(/\s+/g, ' ')
		.trim();
}

function summarize(markdown: string, limit = 600): string {
	const text = toPlainText(markdown);

	if (text.length <= limit) return text;

	const cut = text.slice(0, limit);
	const lastSpace = cut.lastIndexOf(' ');

	return `${cut.slice(0, lastSpace > 0 ? lastSpace : limit).trimEnd()}…`;
}

const changelog = Object.values(changelogModules)[0];

if (!changelog) {
	throw new Error('CHANGELOG.md was not found for the RSS feed');
}

const releases = parseChangelog(changelog);
const feedUrl = canonicalUrl(site.feed);
const latest = releases[0];

/** Prerendered RSS feed generated from the repository changelog. */
export const GET: RequestHandler = () => {
	const items = releases
		.map((release) => {
			const url = `${site.repository}/releases/tag/v${release.version}`;

			return `		<item>
			<title>modcrawl v${escapeXml(release.version)}</title>
			<link>${escapeXml(url)}</link>
			<guid isPermaLink="true">${escapeXml(url)}</guid>
			<pubDate>${new Date(`${release.date}T00:00:00Z`).toUTCString()}</pubDate>
			<description>${escapeXml(summarize(release.body))}</description>
		</item>`;
		})
		.join('\n');

	const body = `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
	<channel>
		<title>modcrawl releases</title>
		<link>${escapeXml(canonicalUrl('/'))}</link>
		<description>Release notes for modcrawl, a Minecraft mod and plugin JAR analyzer.</description>
		<language>en</language>
		<atom:link href="${escapeXml(feedUrl)}" rel="self" type="application/rss+xml" />
${latest ? `\t\t<lastBuildDate>${new Date(`${latest.date}T00:00:00Z`).toUTCString()}</lastBuildDate>\n` : ''}${items}
	</channel>
</rss>
`;

	return new Response(body, {
		headers: { 'content-type': 'application/rss+xml; charset=utf-8' }
	});
};
