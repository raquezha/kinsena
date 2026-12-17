<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';

	let {
		size = 220,
		borderFrom = 'var(--accent)',
		borderTo = 'var(--accent-strong)'
	}: {
		/** Spotlight diameter in px. */
		size?: number;
		borderFrom?: string;
		borderTo?: string;
	} = $props();

	let root = $state<HTMLDivElement | null>(null);
	let x = $state(-999);
	let y = $state(-999);
	let active = $state(false);

	const reduced = $derived(prefersReducedMotion.current);

	$effect(() => {
		if (reduced) return;
		const parent = root?.parentElement;
		if (!parent) return;
		const off = -size;

		const onMove = (event: PointerEvent) => {
			const rect = parent.getBoundingClientRect();
			x = event.clientX - rect.left;
			y = event.clientY - rect.top;
			active = true;
		};
		const onLeave = () => {
			active = false;
			x = off;
			y = off;
		};

		parent.addEventListener('pointermove', onMove);
		parent.addEventListener('pointerleave', onLeave);
		return () => {
			parent.removeEventListener('pointermove', onMove);
			parent.removeEventListener('pointerleave', onLeave);
		};
	});
</script>

<!-- Absolute layers: parent must be position:relative. -->
<div
	bind:this={root}
	class="magic"
	class:active
	class:reduced
	style:--spot-size="{size}px"
	style:--spot-x="{x}px"
	style:--spot-y="{y}px"
	style:--border-from={borderFrom}
	style:--border-to={borderTo}
	aria-hidden="true"
>
	<span class="border-glow"></span>
	<span class="fill"></span>
</div>

<style>
	.magic {
		pointer-events: none;
		position: absolute;
		inset: 0;
		z-index: 0;
		border-radius: inherit;
		overflow: hidden;
	}

	.magic.reduced {
		display: none;
	}

	.border-glow {
		position: absolute;
		inset: 0;
		border-radius: inherit;
		padding: 1px;
		opacity: 0;
		transition: opacity 220ms var(--ease-out);
		background: radial-gradient(
			var(--spot-size, 220px) circle at var(--spot-x) var(--spot-y),
			var(--border-from),
			var(--border-to),
			transparent 72%
		);
		-webkit-mask:
			linear-gradient(#fff 0 0) content-box,
			linear-gradient(#fff 0 0);
		mask:
			linear-gradient(#fff 0 0) content-box,
			linear-gradient(#fff 0 0);
		-webkit-mask-composite: xor;
		mask-composite: exclude;
	}

	.fill {
		position: absolute;
		inset: 1px;
		border-radius: inherit;
		opacity: 0;
		transition: opacity 220ms var(--ease-out);
		background: radial-gradient(
			var(--spot-size, 220px) circle at var(--spot-x) var(--spot-y),
			var(--accent-soft),
			transparent 70%
		);
	}

	@media (hover: hover) {
		.magic.active .border-glow,
		.magic.active .fill {
			opacity: 1;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.magic {
			display: none;
		}
	}
</style>
