<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';

	let {
		angle = -45,
		size = 250,
		duration = 650,
		opacity = 0.28
	}: {
		/** Gradient angle in degrees. */
		angle?: number;
		/** Glare tile size as % of the host. */
		size?: number;
		/** Sweep duration in ms. */
		duration?: number;
		/** Glare highlight opacity 0–1. */
		opacity?: number;
	} = $props();

	const reduced = $derived(prefersReducedMotion.current);
</script>

<!-- Absolute overlay: parent must be position:relative (and ideally overflow:hidden). -->
<div
	class="glare"
	class:reduced
	style:--gh-angle="{angle}deg"
	style:--gh-size="{size}%"
	style:--gh-duration="{duration}ms"
	style:--gh-rgba="color-mix(in srgb, var(--accent-strong) {Math.round(opacity * 100)}%,
	transparent)"
	aria-hidden="true"
></div>

<style>
	.glare {
		pointer-events: none;
		position: absolute;
		inset: 0;
		z-index: 1;
		overflow: hidden;
		border-radius: inherit;
	}

	.glare::before {
		content: '';
		position: absolute;
		inset: 0;
		background-image: linear-gradient(
			var(--gh-angle, -45deg),
			transparent 55%,
			var(--gh-rgba) 70%,
			transparent 85%
		);
		background-size: var(--gh-size, 250%) var(--gh-size, 250%);
		background-repeat: no-repeat;
		background-position: -100% -100%;
		transition: background-position var(--gh-duration, 650ms) ease-in-out;
	}

	.glare.reduced::before {
		display: none;
	}

	/* Fire when any positioned parent is hovered (desktop only). */
	@media (hover: hover) {
		:global(*:hover) > .glare:not(.reduced)::before {
			background-position: 100% 100%;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.glare::before {
			display: none;
		}
	}
</style>
