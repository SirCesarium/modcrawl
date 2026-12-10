<script module lang="ts">
	export interface MarqueeItem {
		name: string;
		logo?: string;
		href: string;
	}
</script>

<script lang="ts">
	import Typography from '#app/components/Typography.svelte';

	interface Props {
		label: string;
		items: MarqueeItem[];
		reverse?: boolean;
	}

	let { label, items, reverse = false }: Props = $props();

	// Constant travel speed; the loop distance grows with the copy count, so a fixed
	// duration would make wide screens scroll faster than narrow ones.
	const SPEED = 30;

	let viewport: HTMLDivElement;
	let firstGroup: HTMLDivElement;
	let viewportWidth = $state(0);
	let groupWidth = $state(0);

	// The animation shifts the track by half its width, so both halves must cover the
	// viewport. Two copies are enough on a phone but not on a wide screen, where the
	// strip runs out and leaves a gap until the next loop.
	const copies = $derived(
		groupWidth > 0 ? Math.max(2, 2 * Math.ceil(viewportWidth / groupWidth)) : 2
	);

	const duration = $derived(groupWidth > 0 ? ((copies / 2) * groupWidth) / SPEED : 40);

	const duplicates = $derived(Array.from({ length: Math.max(0, copies - 1) }, (_, index) => index));

	$effect(() => {
		if (!viewport || !firstGroup) return;

		const measure = () => {
			viewportWidth = viewport.clientWidth;
			groupWidth = firstGroup.offsetWidth;
		};

		const observer = new ResizeObserver(measure);

		observer.observe(viewport);
		observer.observe(firstGroup);
		measure();

		return () => observer.disconnect();
	});
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- Platform links point to external project sites. -->
{#snippet chip(item: MarqueeItem, hidden: boolean)}
	<a
		href={item.href}
		target="_blank"
		rel="noreferrer noopener"
		tabindex={hidden ? -1 : 0}
		class="flex shrink-0 items-center gap-3 border border-white/10 bg-neutral-950/80 px-5 py-3.5 transition-[transform,background-color,border-color] hover:-translate-y-0.5 hover:border-white/25 hover:bg-neutral-900 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-purple-300"
	>
		{#if item.logo}
			<img
				src={item.logo}
				alt=""
				width="28"
				height="28"
				loading="lazy"
				decoding="async"
				class="h-7 w-auto max-w-14 shrink-0 object-contain"
			/>
		{/if}
		<span class="font-pixel text-sm tracking-wide text-neutral-200 uppercase sm:text-base"
			>{item.name}</span
		>
	</a>
{/snippet}

<div class="w-full">
	<Typography
		variant="caption"
		pixel
		uppercase
		class="mb-3 block text-center text-xs tracking-[0.3em] text-purple-300 sm:text-sm"
	>
		{label}
	</Typography>

	<div
		bind:this={viewport}
		class="relative overflow-hidden mask-[linear-gradient(to_right,transparent,black_6%,black_94%,transparent)] py-2"
	>
		<div
			class="flex w-max animate-[marquee_linear_infinite] focus-within:[animation-play-state:paused] hover:[animation-play-state:paused] motion-reduce:animate-none {reverse
				? '[animation-direction:reverse]'
				: ''}"
			style="animation-duration: {duration}s"
		>
			<div bind:this={firstGroup} class="flex shrink-0 gap-3 pr-3">
				{#each items as item (item.name)}
					{@render chip(item, false)}
				{/each}
			</div>

			{#each duplicates as copy (copy)}
				<div class="flex shrink-0 gap-3 pr-3" aria-hidden="true">
					{#each items as item (item.name)}
						{@render chip(item, true)}
					{/each}
				</div>
			{/each}
		</div>
	</div>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
</div>
