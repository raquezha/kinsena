<script lang="ts">
	import { prefersReducedMotion, Tween } from 'svelte/motion';
	import { cubicOut } from 'svelte/easing';

	let {
		value = 0,
		max = 100,
		min = 0,
		size = 56,
		stroke = 7,
		showLabel = true,
		label = 'Progress',
		primary = 'var(--accent)',
		secondary = 'var(--border-subtle)'
	}: {
		value?: number;
		max?: number;
		min?: number;
		size?: number;
		stroke?: number;
		showLabel?: boolean;
		/** Accessible name for the progressbar. */
		label?: string;
		primary?: string;
		secondary?: string;
	} = $props();

	const radius = 45;
	const circumference = 2 * Math.PI * radius;
	const percent = $derived(
		Math.max(0, Math.min(100, Math.round(((value - min) / (max - min || 1)) * 100)))
	);

	const tween = new Tween(0, {
		duration: 0,
		easing: cubicOut
	});

	$effect(() => {
		void tween.set(percent, {
			duration: prefersReducedMotion.current ? 0 : 700
		});
	});

	const shown = $derived(Math.round(tween.current));
	const dash = $derived((shown / 100) * circumference);
</script>

<div
	class="gauge"
	style:--gauge-size="{size}px"
	style:width="{size}px"
	style:height="{size}px"
	role="progressbar"
	aria-label={label}
	aria-valuemin={min}
	aria-valuemax={max}
	aria-valuenow={value}
>
	<svg viewBox="0 0 100 100" fill="none" aria-hidden="true">
		<circle class="track" cx="50" cy="50" r={radius} stroke={secondary} stroke-width={stroke} />
		<circle
			class="fill"
			cx="50"
			cy="50"
			r={radius}
			stroke={primary}
			stroke-width={stroke}
			stroke-linecap="round"
			stroke-dasharray="{dash} {circumference}"
			transform="rotate(-90 50 50)"
		/>
	</svg>
	{#if showLabel}
		<span class="label tabular">{shown}</span>
	{/if}
</div>

<style>
	.gauge {
		position: relative;
		display: grid;
		place-items: center;
		flex-shrink: 0;
	}

	svg {
		width: 100%;
		height: 100%;
		display: block;
	}

	.track,
	.fill {
		fill: none;
		transition: stroke-dasharray 0.7s var(--ease-out);
	}

	.label {
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
		font-size: calc(var(--gauge-size, 56px) * 0.26);
		font-weight: 700;
		letter-spacing: -0.02em;
		color: var(--text);
		pointer-events: none;
	}

	@media (prefers-reduced-motion: reduce) {
		.track,
		.fill {
			transition: none;
		}
	}
</style>
