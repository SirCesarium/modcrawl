import { isoDateTime } from './datetime';
import { canonicalUrl, site } from './site';

const websiteId = `${site.url}/#website`;
const softwareId = `${site.url}/#software`;
const personId = `${site.url}/#person`;

type Breadcrumb = { name: string; path: string };

interface DocsSchemaOptions {
	type: 'TechArticle' | 'CollectionPage';
	title: string;
	description: string;
	path: string;
	section?: string;
	updated?: string;
	breadcrumbs: Breadcrumb[];
}

function personNode(): Record<string, unknown> {
	return {
		'@type': 'Person',
		'@id': personId,
		name: site.author.name,
		alternateName: site.author.alternateName,
		url: site.author.url,
		sameAs: [site.author.url, site.x]
	};
}

function websiteNode(): Record<string, unknown> {
	return {
		'@type': 'WebSite',
		'@id': websiteId,
		url: canonicalUrl('/'),
		name: site.name,
		alternateName: ['modcrawl CLI', 'modcrawl docs'],
		description: site.description,
		inLanguage: 'en',
		publisher: { '@id': personId }
	};
}

function softwareNode(): Record<string, unknown> {
	return {
		'@type': 'SoftwareApplication',
		'@id': softwareId,
		name: site.name,
		url: canonicalUrl('/'),
		description: site.description,
		applicationCategory: 'DeveloperApplication',
		applicationSubCategory: 'Minecraft mod and plugin analysis',
		operatingSystem: 'Windows, macOS, Linux',
		softwareVersion: site.version,
		downloadUrl: site.releases,
		codeRepository: site.repository,
		programmingLanguage: 'Rust',
		license: site.license,
		isAccessibleForFree: true,
		featureList: site.features,
		author: { '@id': personId },
		sameAs: [site.repository, site.crates, site.npm, site.docsRs, site.website],
		offers: {
			'@type': 'Offer',
			price: '0',
			priceCurrency: 'USD'
		}
	};
}

function breadcrumbNode(items: Breadcrumb[]): Record<string, unknown> {
	const last = items.at(-1);
	const current = last ? canonicalUrl(last.path) : canonicalUrl('/');

	return {
		'@type': 'BreadcrumbList',
		'@id': `${current}#breadcrumb`,
		itemListElement: items.map((item, index) => ({
			'@type': 'ListItem',
			position: index + 1,
			name: item.name,
			item: canonicalUrl(item.path)
		}))
	};
}

/** Structured data for the landing page. */
export function homeSchema(): Record<string, unknown> {
	return {
		'@context': 'https://schema.org',
		'@graph': [websiteNode(), softwareNode(), personNode()]
	};
}

/** Structured data for a documentation page and its breadcrumb trail. */
export function docsSchema(options: DocsSchemaOptions): Record<string, unknown> {
	const url = canonicalUrl(options.path);
	const page: Record<string, unknown> = {
		'@type': options.type,
		'@id': `${url}#article`,
		headline: options.title,
		description: options.description,
		url,
		mainEntityOfPage: url,
		inLanguage: 'en',
		isPartOf: { '@id': websiteId },
		author: { '@id': personId },
		publisher: { '@id': personId }
	};

	if (options.section && options.type === 'TechArticle') {
		page.articleSection = options.section;
	}

	if (options.updated) {
		page.dateModified = isoDateTime(options.updated);
	}

	return {
		'@context': 'https://schema.org',
		'@graph': [page, breadcrumbNode(options.breadcrumbs), websiteNode(), personNode()]
	};
}
