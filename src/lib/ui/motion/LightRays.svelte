<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';

	let {
		count = 6,
		color = 'var(--accent-glow)',
		blur = 28,
		opacity = 0.55,
		speed = 14,
		length = '65vh'
	}: {
		count?: number;
		color?: string;
		blur?: number;
		opacity?: number;
		/** Average cycle duration in seconds. */
		speed?: number;
		length?: string;
	} = $props();

	const reduced = $derived(prefersReducedMotion.current);
	const rays = $derived(
		Array.from({ length: count }, (_, i) => {
			const mid = (count - 1) / 2;
			const t = count === 1 ? 0 : (i - mid) / mid;
			return {
				rotate: t * 28,
				left: 50 + t * 18,
				width: 10 + (i % 3) * 4,
				delay: (i * speed) / count,
				duration: speed + (i % 3) * 2
			};
		})
	);
</script>

<div
	class="rays"
	class:reduced
	style:--ray-color={color}
	style:--ray-blur="{blur}px"
	style:--ray-opacity={opacity}
	style:--ray-length={length}
	aria-hidden="true"
>
	{#each rays as ray, i (i)}
		<span
			class="ray"
			style:left="{ray.left}%"
			style:width="{ray.width}px"
			style:--ray-rotate="{ray.rotate}deg"
			style:animation-delay="-{ray.delay}s"
			style:animation-duration="{ray.duration}s"
		></span>
	{/each}
</div>

<style>
	.rays {
		pointer-events: none;
		position: absolute;
		inset: 0;
		z-index: 0;
		overflow: hidden;
	}

	.ray {
		position: absolute;
		top: -8%;
		height: var(--ray-length, 65vh);
		transform-origin: top center;
		transform: translateX(-50%) rotate(var(--ray-rotate, 0deg));
		background: linear-gradient(to bottom, var(--ray-color) 0%, transparent 78%);
		opacity: 0;
		filter: blur(var(--ray-blur, 28px));
		animation: ray-breathe var(--ray-speed, 14s) ease-in-out infinite;
	}

	.rays.reduced .ray {
		animation: none;
		opacity: calc(var(--ray-opacity, 0.55) * 0.35);
	}

	@keyframes ray-breathe {
		0%,
		100% {
			opacity: 0;
		}
		40%,
		60% {
			opacity: var(--ray-opacity, 0.55);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.ray {
			animation: none;
			opacity: calc(var(--ray-opacity, 0.55) * 0.35);
		}
	}
</style>
