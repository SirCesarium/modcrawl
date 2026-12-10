<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';
	import { supportsWebGl2 } from '../logo/webgl';

	interface Props {
		class?: string;
	}

	let { class: className = '' }: Props = $props();

	const CODE_LINES = [
		{ src: '/code/code-1.png', width: 'w-8 sm:w-14' },
		{ src: '/code/code-2.png', width: 'w-7 sm:w-12' },
		{ src: '/code/code-3.png', width: 'w-6 sm:w-10' }
	];

	let container: HTMLDivElement;
	let canvas: HTMLCanvasElement;
	let converted = $state(false);
	let ready = $state(false);
	let fallback = $state(false);

	onMount(() => {
		if (!supportsWebGl2()) {
			fallback = true;
			return;
		}

		let cancelled = false;
		let portal: { destroy: () => void } | undefined;

		// Three.js is the largest chunk on the page; importing it after mount keeps
		// it out of the module graph that has to parse before the first paint.
		import('../logo/scene')
			.then(({ createPortalLogo }) => {
				if (cancelled) return;

				portal = createPortalLogo({
					canvas,
					container,
					onReady: () => (ready = true),
					onAbsorb: () => (converted = true),
					onReset: () => (converted = false),
					onUnsupported: () => (fallback = true)
				});
			})
			.catch(() => {
				if (!cancelled) fallback = true;
			});

		return () => {
			cancelled = true;
			portal?.destroy();
		};
	});
</script>

<div class="relative isolate aspect-[0.54] h-28 sm:h-36 lg:h-44 {className}" aria-hidden="true">
	<div class="absolute inset-y-0 left-1/2 aspect-square -translate-x-1/2">
		<div bind:this={container} class="relative size-full">
			<canvas
				bind:this={canvas}
				class="block size-full origin-center transition-[opacity,transform] duration-1200 ease-out {ready
					? 'translate-y-0 scale-100 opacity-100'
					: 'translate-y-2 scale-90 opacity-0'}"
			></canvas>

			{#if fallback}
				<img
					src="/icons/modcrawl.png"
					alt=""
					draggable="false"
					in:fade={{ duration: 500 }}
					class="pointer-events-none absolute inset-0 block size-full [image-rendering:pixelated]"
				/>
			{/if}
		</div>

		<div class="pointer-events-none absolute inset-0 -z-10">
			<div
				class="absolute top-1/2 -right-6 flex -translate-y-1/2 flex-col items-end gap-1.5 sm:-right-3"
			>
				{#each CODE_LINES as line (line.src)}
					<img
						src={line.src}
						alt=""
						draggable="false"
						class="block {line.width} {converted
							? 'animate-code-line opacity-100'
							: 'opacity-0'} drop-shadow-[0_0_10px_#b35cff59] transition-opacity duration-500 ease-out [image-rendering:pixelated] motion-reduce:animate-none motion-reduce:transition-none"
					/>
				{/each}
			</div>
		</div>
	</div>
</div>
