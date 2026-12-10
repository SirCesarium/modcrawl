<script lang="ts">
	import Button from '#app/components/Button.svelte';
	import Code from '#app/components/Code.svelte';
	import Typography from '#app/components/Typography.svelte';

	interface Props {
		open: boolean;
		onclose: () => void;
	}

	let { open, onclose }: Props = $props();

	let dialog = $state<HTMLDialogElement>();

	$effect(() => {
		if (!dialog) return;

		if (open && !dialog.open) {
			dialog.showModal();
		} else if (!open && dialog.open) {
			dialog.close();
		}
	});
</script>

<dialog
	id="downloads-modal"
	bind:this={dialog}
	{onclose}
	onclick={(event) => {
		if (event.target === dialog) onclose();
	}}
	aria-labelledby="downloads-modal-title"
	class="m-auto max-h-[calc(100svh-2rem)] w-[min(calc(100vw-2rem),44rem)] overflow-y-auto border border-white/10 bg-neutral-950 p-0 text-neutral-200 shadow-[4px_4px_0_0_rgba(0,0,0,0.85)]"
>
	<div class="p-6 sm:p-8">
		<div class="flex items-start justify-between gap-4">
			<Typography
				id="downloads-modal-title"
				variant="h5"
				component="h2"
				pixel
				uppercase
				class="text-sm sm:text-lg"
			>
				Download <span
					class="bg-linear-to-r from-purple-200 to-purple-400 bg-clip-text text-transparent"
					>modcrawl</span
				> CLI
			</Typography>
			<Button
				variant="ghost"
				color="neutral"
				size="sm"
				pixel
				uppercase
				class="shrink-0"
				onclick={onclose}
			>
				Close
			</Button>
		</div>

		<div class="mt-6 grid grid-cols-2 gap-3">
			<Button
				href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-windows-x86_64.msi"
				icon="windows"
				pixel
				uppercase
				size="md"
				full
				particleClass="bg-blue-50 ring-blue-700"
				class="border-blue-300 bg-blue-300 shadow-[3px_3px_0_0_color-mix(in_srgb,var(--color-blue-700)_70%,transparent)] hover:border-blue-200 hover:bg-blue-200 active:border-blue-400 active:bg-blue-400"
			>
				Windows
			</Button>
			<Button
				href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-linux-amd64.deb"
				icon="debian"
				color="danger"
				pixel
				uppercase
				size="md"
				full
			>
				Debian
			</Button>
			<Button
				href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-linux-x86_64.rpm"
				icon="fedora"
				pixel
				uppercase
				size="md"
				full
				particleClass="bg-blue-50 ring-blue-700"
				class="border-blue-400 bg-blue-400 shadow-[3px_3px_0_0_color-mix(in_srgb,var(--color-blue-800)_70%,transparent)] hover:border-blue-300 hover:bg-blue-300 active:border-blue-500 active:bg-blue-500"
			>
				Fedora
			</Button>
			<Button
				href="https://github.com/SirCesarium/modcrawl/releases/latest/download/modcrawl-macos-arm64"
				icon="macos"
				color="neutral"
				pixel
				uppercase
				size="md"
				full
				class="border-[#e0e2e6] bg-[#e0e2e6] shadow-[3px_3px_0_0_color-mix(in_srgb,var(--color-neutral-600)_70%,transparent)] hover:border-[#eceef2] hover:bg-[#eceef2] active:border-[#c9ccd2] active:bg-[#c9ccd2]"
			>
				macOS
			</Button>
		</div>

		<div class="mt-8 border-t border-white/10 pt-6">
			<Typography variant="h6" component="h3" pixel uppercase class="text-sm sm:text-base">
				Install with Cargo
			</Typography>
			<p class="mt-2 text-sm text-neutral-400">
				Build and install the CLI directly from crates.io (requires Rust 1.89+):
			</p>

			<Code language="bash" class="mt-4 mb-0" code="cargo install modcrawl" />
		</div>

		<p class="mt-6 text-xs leading-6 text-neutral-400 sm:text-sm">
			Need another architecture (such as Linux ARM64) or checksums? Browse
			<a
				href="https://github.com/SirCesarium/modcrawl/releases"
				target="_blank"
				rel="noopener noreferrer"
				class="text-purple-300 underline decoration-dotted underline-offset-4 hover:text-purple-200"
			>
				all GitHub releases
			</a>.
		</p>
	</div>
</dialog>
