<script lang="ts">
	import type { Snippet } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';

	let {
		children,
		reverse = false,
		pauseOnHover = true,
		vertical = false,
		repeat = 4,
		duration = 40
	}: {
		children: Snippet;
		reverse?: boolean;
		pauseOnHover?: boolean;
		vertical?: boolean;
		/** How many times to duplicate the track for a seamless loop. */
		repeat?: number;
		/** Loop duration in seconds. */
		duration?: number;
	} = $props();

	const reduced = $derived(prefersReducedMotion.current);
	const copies = $derived(Array.from({ length: Math.max(1, repeat) }, (_, i) => i));
</script>

<div
	class="marquee"
	class:reverse
	class:vertical
	class:pause-on-hover={pauseOnHover}
	class:reduced
	style:--marquee-duration="{duration}s"
	role="presentation"
>
	{#each copies as copy (copy)}
		<div class="track">
			{@render children()}
		</div>
	{/each}
</div>

<style>
	.marquee {
		display: flex;
		overflow: hidden;
		user-select: none;
		gap: var(--space-3);
		mask-image: linear-gradient(to right, transparent, #000 8%, #000 92%, transparent);
		-webkit-mask-image: linear-gradient(to right, transparent, #000 8%, #000 92%, transparent);
	}

	.marquee.vertical {
		flex-direction: column;
		mask-image: linear-gradient(to bottom, transparent, #000 8%, #000 92%, transparent);
		-webkit-mask-image: linear-gradient(to bottom, transparent, #000 8%, #000 92%, transparent);
	}

	.track {
		display: flex;
		flex-shrink: 0;
		justify-content: space-around;
		gap: var(--space-3);
		min-width: 100%;
		animation: marquee-x var(--marquee-duration, 40s) linear infinite;
	}

	.marquee.vertical .track {
		flex-direction: column;
		min-width: 0;
		min-height: 100%;
		animation-name: marquee-y;
	}

	.marquee.reverse .track {
		animation-direction: reverse;
	}

	.marquee.reduced .track {
		animation: none;
	}

	@media (hover: hover) {
		.marquee.pause-on-hover:hover .track {
			animation-play-state: paused;
		}
	}

	@keyframes marquee-x {
		from {
			transform: translateX(0);
		}
		to {
			transform: translateX(calc(-100% - var(--space-3)));
		}
	}

	@keyframes marquee-y {
		from {
			transform: translateY(0);
		}
		to {
			transform: translateY(calc(-100% - var(--space-3)));
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.track {
			animation: none;
		}
	}
</style>
