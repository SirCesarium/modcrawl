import Prism from 'prismjs';
import type { GrammarValue } from 'prismjs';

// The Code component highlights at render time. Prism's automatic DOM pass
// rewrites the already-highlighted markup before Svelte finishes hydrating.
Prism.manual = true;
import 'prismjs/components/prism-bash';
import 'prismjs/components/prism-java';
import 'prismjs/components/prism-javascript';
import 'prismjs/components/prism-json';
import 'prismjs/components/prism-markdown';
import 'prismjs/components/prism-powershell';
import 'prismjs/components/prism-python';
import 'prismjs/components/prism-rust';
import 'prismjs/components/prism-toml';
import 'prismjs/components/prism-typescript';

const bash = Prism.languages.bash as Record<string, GrammarValue>;

// Docs and the homepage show bare `modcrawl` transcripts, which the bash
// grammar leaves uncolored because `modcrawl` is not one of its known commands.
bash.cli = /\bmodcrawl\b/;

/**
 * Highlights `code` with the Prism grammar for `language`.
 *
 * The build-time mdsvex highlighter and the runtime `Code` component share this
 * module so both paths always support the same languages.
 */
export function highlightCode(code: string, language: string): string {
	const grammar = Prism.languages[language] ?? Prism.languages.text;

	return Prism.highlight(code, grammar, language);
}
