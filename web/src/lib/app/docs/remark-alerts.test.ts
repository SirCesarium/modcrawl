import { describe, expect, it } from 'vitest';
import { remarkAlerts } from './remark-alerts';

type MarkdownNode = Parameters<ReturnType<typeof remarkAlerts>>[0];

function makeTree(marker: string, body: string, inline = false): MarkdownNode {
	return {
		type: 'root',
		children: [
			{
				type: 'blockquote',
				children: [
					{
						type: 'paragraph',
						children: [
							{
								type: 'linkReference',
								identifier: `!${marker.toLowerCase()}`,
								children: [{ type: 'text', value: `!${marker}` }]
							},
							{ type: 'text', value: `${inline ? ' ' : '\n'}${body}` }
						]
					}
				]
			}
		]
	};
}

function makeTextTree(value: string): MarkdownNode {
	return {
		type: 'root',
		children: [
			{
				type: 'blockquote',
				children: [{ type: 'paragraph', children: [{ type: 'text', value }] }]
			}
		]
	};
}

function firstBlockquote(tree: MarkdownNode): MarkdownNode {
	const blockquote = tree.children?.[0];
	if (!blockquote) throw new Error('missing blockquote');
	return blockquote;
}

function textContent(node: MarkdownNode | undefined): string {
	if (!node) return '';
	if (node.type === 'text') return node.value ?? '';
	return (node.children ?? []).map(textContent).join('');
}

describe('remarkAlerts', () => {
	it.each([
		['NOTE', 'note', 'Note'],
		['TIP', 'tip', 'Tip'],
		['IMPORTANT', 'important', 'Important'],
		['WARNING', 'warning', 'Warning'],
		['CAUTION', 'caution', 'Caution']
	])('turns %s blockquotes into a styled aside', (marker, kind, label) => {
		const tree = makeTree(marker, 'Body text');

		remarkAlerts()(tree);

		const blockquote = firstBlockquote(tree);
		expect(blockquote.data?.hName).toBe('aside');
		expect(blockquote.data?.hProperties).toMatchObject({
			className: ['docs-alert', `docs-alert-${kind}`],
			'data-alert': kind
		});
		expect(textContent(blockquote.children?.[0])).toBe(label);
		expect(textContent(blockquote.children?.[1])).toBe('Body text');
	});

	it('keeps the marker content when it starts on the same line', () => {
		const tree = makeTree('TIP', 'Body text', true);

		remarkAlerts()(tree);

		const blockquote = firstBlockquote(tree);
		expect(textContent(blockquote.children?.[0])).toBe('Tip');
		expect(textContent(blockquote.children?.[1])).toBe('Body text');
	});

	it('handles a marker parsed as plain text', () => {
		const tree = makeTextTree('[!NOTE]\nBody text');

		remarkAlerts()(tree);

		const blockquote = firstBlockquote(tree);
		expect(textContent(blockquote.children?.[0])).toBe('Note');
		expect(textContent(blockquote.children?.[1])).toBe('Body text');
	});

	it('leaves ordinary blockquotes alone', () => {
		const tree = makeTextTree('Just a quote');

		remarkAlerts()(tree);

		const blockquote = firstBlockquote(tree);
		expect(blockquote.data).toBeUndefined();
		expect(textContent(blockquote.children?.[0])).toBe('Just a quote');
	});
});
