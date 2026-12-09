<script lang="ts">
	import { onMount } from 'svelte';
	import {
		createStarfield,
		DEFAULT_STARFIELD_ACCENT,
		subscribeStarfieldAccent,
		type Rgb
	} from '../backdrop/starfield';

	let canvas: HTMLCanvasElement;
	let ready = $state(false);
	let accent = $state<Rgb>([...DEFAULT_STARFIELD_ACCENT]);

	onMount(() => {
		const starfield = createStarfield(canvas);
		const unsubscribe = subscribeStarfieldAccent((rgb) => {
			accent = rgb;
		});

		ready = true;

		return () => {
			unsubscribe();
			starfield.destroy();
		};
	});
</script>

<div
	class="pointer-events-none fixed inset-0 z-0 overflow-hidden transition-[--ambient-r,--ambient-g,--ambient-b] duration-1000 ease-out"
	style="--ambient-r: {accent[0]}; --ambient-g: {accent[1]}; --ambient-b: {accent[2]};"
	aria-hidden="true"
>
	<div
		class="absolute -top-32 left-1/4 h-128 w-2xl -translate-x-1/2 animate-fog bg-[radial-gradient(ellipse_at_center,rgb(var(--ambient-r)_var(--ambient-g)_var(--ambient-b)/0.16)_0%,rgb(var(--ambient-r)_var(--ambient-g)_var(--ambient-b)/0.04)_45%,transparent_72%)] motion-reduce:animate-none"
	></div>
	<div
		class="absolute -right-24 -bottom-32 h-120 w-xl animate-fog bg-[radial-gradient(ellipse_at_center,rgb(var(--ambient-r)_var(--ambient-g)_var(--ambient-b)/0.12)_0%,transparent_70%)] [animation-delay:-10s] motion-reduce:animate-none"
	></div>

	<canvas
		bind:this={canvas}
		class="block size-full transition-opacity duration-1000 ease-out [image-rendering:pixelated] {ready
			? 'opacity-100'
			: 'opacity-0'}"
	></canvas>

	<div
		class="absolute inset-0 bg-[radial-gradient(ellipse_at_center,transparent_48%,rgba(0,0,0,0.5)_100%)]"
	></div>

	<!-- eslint-disable tailwindcss/no-unnecessary-arbitrary-value -- Tailwind v4 does not support opacity-0.045; arbitrary value is required -->
	<div
		class="absolute -inset-24 bg-[url('/noise.png')] bg-size-[128px_128px] bg-repeat opacity-[0.045] [image-rendering:pixelated]"
	></div>
</div>
