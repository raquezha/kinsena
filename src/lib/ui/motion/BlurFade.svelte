<script lang="ts">
	import type { Snippet } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';

	let {
		children,
		delayMs = 0,
		durationMs = 400,
		offset = 6,
		direction = 'up',
		blur = '6px'
	}: {
		children: Snippet;
		delayMs?: number;
		durationMs?: number;
		offset?: number;
		direction?: 'up' | 'down' | 'left' | 'right';
		blur?: string;
	} = $props();

	const reduced = $derived(prefersReducedMotion.current);

	const startX = $derived(direction === 'left' ? offset : direction === 'right' ? -offset : 0);
	const startY = $derived(direction === 'up' ? offset : direction === 'down' ? -offset : 0);
</script>

<span
	class="blur-fade"
	class:reduced
	style:--bf-delay="{delayMs}ms"
	style:--bf-duration="{durationMs}ms"
	style:--bf-blur={blur}
	style:--bf-x="{startX}px"
	style:--bf-y="{startY}px"
>
	{@render children()}
</span>

<style>
	.blur-fade {
		display: inline-block;
		max-width: 100%;
		animation: blur-fade-in var(--bf-duration, 400ms) var(--ease-out) both;
		animation-delay: var(--bf-delay, 0ms);
	}

	.blur-fade.reduced {
		animation: none;
	}

	@keyframes blur-fade-in {
		from {
			opacity: 0;
			filter: blur(var(--bf-blur, 6px));
			transform: translate(var(--bf-x, 0), var(--bf-y, 6px));
		}
		to {
			opacity: 1;
			filter: blur(0);
			transform: translate(0, 0);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.blur-fade {
			animation: none;
		}
	}
</style>
