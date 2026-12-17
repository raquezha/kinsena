<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';

	let {
		mainCircleSize = 180,
		mainCircleOpacity = 0.2,
		numCircles = 6
	}: {
		mainCircleSize?: number;
		mainCircleOpacity?: number;
		numCircles?: number;
	} = $props();

	const reduced = $derived(prefersReducedMotion.current);
	const circles = $derived(
		Array.from({ length: numCircles }, (_, i) => ({
			size: mainCircleSize + i * 56,
			opacity: Math.max(0.02, mainCircleOpacity - i * 0.03),
			delay: i * 0.14,
			borderStyle: i === numCircles - 1 ? 'dashed' : 'solid'
		}))
	);
</script>

<div class="ripple" class:reduced aria-hidden="true">
	{#each circles as circle, i (i)}
		<span
			class="ring"
			style:width="{circle.size}px"
			style:height="{circle.size}px"
			style:opacity={circle.opacity}
			style:animation-delay="{circle.delay}s"
			style:border-style={circle.borderStyle}
		></span>
	{/each}
</div>

<style>
	.ripple {
		pointer-events: none;
		position: absolute;
		inset: 0;
		z-index: 0;
		display: grid;
		place-items: center;
		overflow: hidden;
		border-radius: inherit;
	}

	.ring {
		position: absolute;
		border-radius: 50%;
		border: 1px solid color-mix(in srgb, var(--accent) 55%, transparent);
		background: color-mix(in srgb, var(--accent-soft) 40%, transparent);
		animation: ripple-pulse 5.5s cubic-bezier(0.4, 0, 0.6, 1) infinite;
		top: 50%;
		left: 50%;
		translate: -50% -50%;
	}

	.ripple.reduced .ring {
		animation: none;
	}

	@keyframes ripple-pulse {
		0%,
		100% {
			transform: scale(0.92);
			opacity: var(--ring-opacity, 0.18);
		}
		50% {
			transform: scale(1.05);
			opacity: 0.05;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.ring {
			animation: none;
		}
	}
</style>
