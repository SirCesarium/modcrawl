<script lang="ts">
	import { twMerge } from 'tailwind-merge';
	import CodeToolbar from '#app/docs/CodeToolbar.svelte';
	import { highlightCode } from './prism';

	type Language =
		'java' | 'json' | 'bash' | 'powershell' | 'markdown' | 'python' | 'typescript' | (string & {});

	interface Props {
		code: string;
		language?: Language;
		class?: string;
	}

	let { code, language = 'java', class: className = '' }: Props = $props();

	const highlighted = $derived.by(() => {
		try {
			return highlightCode(code.trim(), language);
		} catch {
			return code.trim();
		}
	});
</script>

<div
	data-code-block
	class={twMerge(
		'group/code relative my-6 overflow-hidden rounded-md border border-white/10 bg-neutral-900/50',
		className
	)}
>
	<CodeToolbar {language} />
	<!-- eslint-disable svelte/no-at-html-tags -- Safe internal Prism.js highlighted output -->
	<pre
		class="language-{language} overflow-x-auto px-4 pt-1 pb-4 font-mono text-[13px] leading-6 sm:text-sm"><code
			class="language-{language}">{@html highlighted}</code
		></pre>
</div>
