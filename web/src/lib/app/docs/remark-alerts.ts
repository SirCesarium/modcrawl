//! GitHub-style callouts for docs Markdown.
//!
//! A blockquote that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`,
//! `[!WARNING]`, or `[!CAUTION]` becomes an `<aside>` with a colored title.
//! Every other blockquote keeps the default docs styling.

type AlertKind = 'note' | 'tip' | 'important' | 'warning' | 'caution';

interface MarkdownNode {
	type: string;
	value?: string;
	identifier?: string;
	children?: MarkdownNode[];
	data?: {
		hName?: string;
		hProperties?: Record<string, unknown>;
		[key: string]: unknown;
	};
}

const ALERT_PATTERN = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\][ \t]*(?:\r?\n[ \t]*)?/i;

const ALERT_LABELS: Record<AlertKind, string> = {
	note: 'Note',
	tip: 'Tip',
	important: 'Important',
	warning: 'Warning',
	caution: 'Caution'
};

/** Convert GitHub alert blockquotes in a Markdown tree into styled asides. */
export function remarkAlerts() {
	return (tree: MarkdownNode) => {
		visit(tree);
	};
}

function visit(node: MarkdownNode) {
	if (node.type === 'blockquote') {
		applyAlert(node);
	}

	for (const child of node.children ?? []) {
		visit(child);
	}
}

function applyAlert(blockquote: MarkdownNode) {
	if (blockquote.data?.hProperties?.['data-alert']) return;

	const paragraph = blockquote.children?.[0];
	if (paragraph?.type !== 'paragraph') return;

	const kind = takeMarker(paragraph);
	if (!kind) return;

	if (paragraph.children?.length === 0) {
		blockquote.children?.shift();
	}

	blockquote.children?.unshift({
		type: 'paragraph',
		data: { hProperties: { className: ['docs-alert-title'] } },
		children: [{ type: 'text', value: ALERT_LABELS[kind] }]
	});

	blockquote.data = {
		...blockquote.data,
		hName: 'aside',
		hProperties: {
			...blockquote.data?.hProperties,
			className: ['docs-alert', `docs-alert-${kind}`],
			'data-alert': kind
		}
	};
}

/**
 * Remove the `[!NOTE]` marker from the first paragraph and return its kind.
 *
 * The Markdown parser turns `[!NOTE]` into a `linkReference` node, so the
 * marker can arrive as either that node or plain text depending on the source.
 */
function takeMarker(paragraph: MarkdownNode): AlertKind | null {
	const first = paragraph.children?.[0];
	if (!first) return null;

	let kind: AlertKind;

	if (first.type === 'text' && typeof first.value === 'string') {
		const match = ALERT_PATTERN.exec(first.value);
		if (!match) return null;

		kind = match[1].toLowerCase() as AlertKind;
		first.value = first.value.slice(match[0].length);

		if (first.value.length === 0) {
			paragraph.children?.shift();
		}
	} else if (first.type === 'linkReference') {
		const identifier =
			typeof first.identifier === 'string' ? first.identifier.slice(1).toLowerCase() : '';

		if (!isAlertKind(identifier)) return null;

		kind = identifier;
		paragraph.children?.shift();
	} else {
		return null;
	}

	while (paragraph.children?.[0]?.type === 'break') {
		paragraph.children.shift();
	}

	const next = paragraph.children?.[0];
	if (next?.type === 'text' && typeof next.value === 'string') {
		next.value = next.value.replace(/^[ \t]*(?:\r?\n[ \t]*)?/, '');

		if (next.value.length === 0) {
			paragraph.children?.shift();
		}
	}

	return kind;
}

function isAlertKind(value: string): value is AlertKind {
	return Object.hasOwn(ALERT_LABELS, value);
}
