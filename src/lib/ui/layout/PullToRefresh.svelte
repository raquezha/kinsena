<script lang="ts">
	import type { Snippet } from 'svelte';
	import { appRefresh } from '../../client/refresh.svelte.ts';
	import {
		canStartPull,
		pullDistance,
		pullProgress,
		shouldRefresh
	} from '../../client/pull-refresh.ts';
	import Icon from '../icons/Icon.svelte';

	let { children }: { children: Snippet } = $props();

	const RING_RADIUS = 11;
	const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;
	const PULL_DEADZONE_PX = 10;

	let pulling = $state(false);
	let distance = $state(0);
	let startY = 0;
	let tracking = false;
	let wasArmed = false;

	const progress = $derived(pullProgress(distance));
	const armed = $derived(shouldRefresh(distance));
	const active = $derived(pulling || appRefresh.busy || appRefresh.justUpdated);
	// Rubber-band curve so the floating pill settles smoothly without shoving page content.
	const pillOffset = $derived(
		appRefresh.busy || appRefresh.justUpdated
			? 16
			: pulling
				? Math.round(28 * (1 - Math.exp(-distance / 56)))
				: -20
	);
	const ringOffset = $derived(
		appRefresh.busy
			? RING_CIRCUMFERENCE * 0.28
			: appRefresh.justUpdated
				? 0
				: RING_CIRCUMFERENCE * (1 - progress)
	);

	function sheetOpen(): boolean {
		return document.querySelector('dialog[open]') !== null;
	}

	function onTouchStart(event: TouchEvent) {
		const touch = event.touches[0];
		if (!touch) return;
		if (
			!canStartPull({
				scrollY: window.scrollY,
				touches: event.touches.length,
				sheetOpen: sheetOpen(),
				busy: appRefresh.busy,
				target: event.target
			})
		) {
			tracking = false;
			return;
		}
		tracking = true;
		pulling = false;
		distance = 0;
		wasArmed = false;
		startY = touch.clientY;
	}

	function onTouchMove(event: TouchEvent) {
		if (!tracking || appRefresh.busy) return;
		const touch = event.touches[0];
		if (!touch) return;
		if (window.scrollY > 1) {
			tracking = false;
			pulling = false;
			distance = 0;
			return;
		}
		const next = pullDistance(startY, touch.clientY);
		if (next <= PULL_DEADZONE_PX) {
			pulling = false;
			distance = 0;
			return;
		}
		pulling = true;
		distance = next;
		const nowArmed = shouldRefresh(next);
		if (nowArmed && !wasArmed) {
			navigator.vibrate?.(10);
		}
		wasArmed = nowArmed;
		event.preventDefault();
	}

	async function onTouchEnd() {
		if (!tracking) return;
		tracking = false;
		const release = distance;
		pulling = false;
		distance = 0;
		wasArmed = false;
		if (shouldRefresh(release)) await appRefresh.run({ quiet: true });
	}

	function onTouchCancel() {
		tracking = false;
		pulling = false;
		distance = 0;
		wasArmed = false;
	}

	function attachWindow(_node: HTMLElement) {
		const opts: AddEventListenerOptions = { passive: false };
		const start = (event: Event) => onTouchStart(event as TouchEvent);
		const move = (event: Event) => onTouchMove(event as TouchEvent);
		const end = () => void onTouchEnd();
		const cancel = () => onTouchCancel();
		window.addEventListener('touchstart', start, opts);
		window.addEventListener('touchmove', move, opts);
		window.addEventListener('touchend', end, opts);
		window.addEventListener('touchcancel', cancel, opts);
		return {
			destroy() {
				window.removeEventListener('touchstart', start, opts);
				window.removeEventListener('touchmove', move, opts);
				window.removeEventListener('touchend', end, opts);
				window.removeEventListener('touchcancel', cancel, opts);
			}
		};
	}
</script>

<div class="pull-host" use:attachWindow>
	<div
		class="pill"
		class:visible={active}
		class:armed
		class:busy={appRefresh.busy}
		class:done={appRefresh.justUpdated}
		style:--pill-y="{pillOffset}px"
		aria-hidden="true"
	>
		<span class="ring-wrap">
			<svg class="ring" viewBox="0 0 28 28" width="28" height="28">
				<circle class="track" cx="14" cy="14" r={RING_RADIUS} />
				<circle
					class="arc"
					cx="14"
					cy="14"
					r={RING_RADIUS}
					stroke-dasharray={RING_CIRCUMFERENCE}
					stroke-dashoffset={ringOffset}
				/>
			</svg>
			<span class="glyph" style:--pull-turns={progress}>
				<Icon name={appRefresh.justUpdated ? 'check' : 'refresh'} size={13} stroke={2.2} />
			</span>
		</span>
		<span class="label">
			{#if appRefresh.justUpdated}
				Updated
			{:else if appRefresh.busy}
				Updating…
			{:else if armed}
				Release to refresh
			{:else}
				Pull to refresh
			{/if}
		</span>
	</div>
	<div class="body">
		{@render children()}
	</div>
</div>

<style>
	.pill {
		position: fixed;
		top: calc(var(--safe-top) + var(--space-2));
		left: 50%;
		z-index: var(--z-nav-overlay);
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		padding: 0.375rem 0.875rem 0.375rem 0.5rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--surface-raised);
		box-shadow: var(--shadow-float);
		color: var(--text-muted);
		font-size: var(--text-xs);
		font-weight: 650;
		white-space: nowrap;
		pointer-events: none;
		opacity: 0;
		transform: translate(-50%, var(--pill-y, -20px)) scale(0.94);
		transition:
			transform var(--duration-base) var(--ease-out),
			opacity var(--duration-fast) var(--ease-out),
			border-color var(--duration-fast) var(--ease-out),
			color var(--duration-fast) var(--ease-out);
	}

	.pill.visible {
		opacity: 1;
		transform: translate(-50%, var(--pill-y, 16px)) scale(1);
	}

	.pill.armed,
	.pill.done {
		border-color: var(--accent-border);
		color: var(--accent-strong);
	}

	.pill.armed {
		transform: translate(-50%, var(--pill-y, 16px)) scale(1.03);
	}

	.ring-wrap {
		position: relative;
		display: grid;
		place-items: center;
		width: 28px;
		height: 28px;
		flex: none;
	}

	.ring {
		transform: rotate(-90deg);
	}

	.ring circle {
		fill: none;
		stroke-width: 2;
	}

	.ring .track {
		stroke: var(--tint-strong);
	}

	.ring .arc {
		stroke: var(--text-muted);
		stroke-linecap: round;
		transition:
			stroke-dashoffset 80ms linear,
			stroke var(--duration-fast) var(--ease-out);
	}

	.pill.armed .ring .arc,
	.pill.busy .ring .arc,
	.pill.done .ring .arc {
		stroke: var(--accent);
	}

	.pill.busy .ring {
		animation: spin 0.9s linear infinite;
	}

	.glyph {
		position: absolute;
		display: grid;
		place-items: center;
		transform: rotate(calc(var(--pull-turns, 0) * 180deg));
		transition: transform 80ms linear;
	}

	.pill.busy .glyph {
		animation: spin 0.8s linear infinite;
		transform: none;
	}

	.pill.done .glyph {
		transform: none;
		color: var(--accent);
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.pill,
		.glyph,
		.ring .arc {
			transition: none;
		}

		.pill.busy .ring,
		.pill.busy .glyph {
			animation: none;
			opacity: 0.7;
		}
	}

	@media (min-width: 640px) {
		/* Keep pull gesture mobile-first. */
		.pill {
			display: none;
		}
	}
</style>
