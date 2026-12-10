<script lang="ts">
	import { onDestroy } from 'svelte';

	export interface TypewriterSegment {
		text: string;
		class?: string;
	}

	interface CharToken {
		char: string;
		class?: string;
	}

	type WordGroup =
		| { kind: 'space'; char: string }
		| { kind: 'word'; startIndex: number; chars: CharToken[]; class?: string };

	interface Props {
		segments: TypewriterSegment[];
		active: boolean;
		reducedMotion?: boolean;
		speed?: number;
		cursorClass?: string;
	}

	let {
		segments,
		active,
		reducedMotion = false,
		speed = 42,
		cursorClass = 'bg-purple-300'
	}: Props = $props();

	const tokens = $derived.by(() => {
		const out: CharToken[] = [];

		for (const segment of segments) {
			for (const char of segment.text) {
				out.push({ char, class: segment.class });
			}
		}

		return out;
	});

	const fullText = $derived(segments.map((segment) => segment.text).join(''));

	let count = $state(0);
	let started = $state(false);
	let done = $state(false);
	let settled = $state<Record<number, boolean>>({});
	let stepTimer: ReturnType<typeof setTimeout> | undefined;
	let hideTimer: ReturnType<typeof setTimeout> | undefined;

	function clearTimers() {
		if (stepTimer !== undefined) {
			clearTimeout(stepTimer);
			stepTimer = undefined;
		}

		if (hideTimer !== undefined) {
			clearTimeout(hideTimer);
			hideTimer = undefined;
		}
	}

	function nextDelay(char: string): number {
		const jitter = Math.round((Math.random() - 0.35) * 18);

		if (char === '.' || char === ',' || char === '!' || char === '?' || char === ':') {
			return Math.max(24, Math.round(speed * 3.4) + jitter);
		}

		if (char === ' ') {
			return Math.max(20, Math.round(speed * 1.35) + jitter);
		}

		return Math.max(22, speed + jitter);
	}

	function scheduleNext() {
		if (count >= tokens.length) {
			hideTimer = setTimeout(() => {
				done = true;
			}, 360);
			return;
		}

		const currentChar = tokens[count]?.char ?? '';

		stepTimer = setTimeout(() => {
			count += 1;
			scheduleNext();
		}, nextDelay(currentChar));
	}

	$effect(() => {
		if (reducedMotion) {
			clearTimers();
			count = tokens.length;
			started = true;
			done = true;
			return;
		}

		if (!active || started) return;

		started = true;
		count = 0;
		done = false;
		settled = {};
		scheduleNext();
	});

	onDestroy(clearTimers);

	const visibleGroups = $derived.by(() => {
		const groups: WordGroup[] = [];
		let currentWord: CharToken[] = [];
		let wordStart = 0;

		for (const [index, token] of tokens.slice(0, count).entries()) {
			if (token.char === ' ') {
				if (currentWord.length > 0) {
					groups.push({
						kind: 'word',
						startIndex: wordStart,
						chars: currentWord,
						class: currentWord[0]?.class
					});
					currentWord = [];
				}
				groups.push({ kind: 'space', char: token.char });
			} else {
				if (currentWord.length === 0) {
					wordStart = index;
				}
				currentWord.push(token);
			}
		}

		if (currentWord.length > 0) {
			groups.push({
				kind: 'word',
				startIndex: wordStart,
				chars: currentWord,
				class: currentWord[0]?.class
			});
		}

		return groups;
	});
</script>

<span class="inline-grid">
	<span class="sr-only">{fullText}</span>
	<span class="invisible col-start-1 row-start-1 select-none" aria-hidden="true">
		{#each segments as segment, index (index)}
			<span class={segment.class}>{segment.text}</span>
		{/each}
	</span>

	<span class="col-start-1 row-start-1" aria-hidden="true">
		{#each visibleGroups as group, groupIndex (groupIndex)}
			{#if group.kind === 'space'}
				<span>{group.char}</span>
			{:else}
				<span class="inline-block whitespace-nowrap {group.class ?? ''}">
					{#each group.chars as token, charIndex (charIndex)}
						{@const tokenIndex = group.startIndex + charIndex}
						{#if reducedMotion || settled[tokenIndex]}
							{token.char}
						{:else}
							<span
								class="inline-block animate-typewriter-drop {token.class ?? ''}"
								onanimationend={() => {
									settled[tokenIndex] = true;
								}}
							>
								{token.char}
							</span>
						{/if}
					{/each}
				</span>
			{/if}
		{/each}{#if active && !done}<span class="relative inline-block w-0 align-baseline"
				><span
					class="absolute bottom-[-0.08em] left-0.5 inline-block h-[0.14em] w-[0.55em] animate-pulse {cursorClass}"
				></span></span
			>{/if}
	</span>
</span>
