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

	let pulling = $state(false);
	let distance = $state(0);
	let startY = 0;
	let tracking = false;

	const progress = $derived(pullProgress(distance));
	const armed = $derived(shouldRefresh(distance));
	// Keep progress referenced so the derived stays live for the glyph rotation.
	const pullTurns = $derived(progress);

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
		if (next <= 0) {
			pulling = false;
			distance = 0;
			return;
		}
		pulling = true;
		distance = next;
		if (next > 8) event.preventDefault();
	}

	async function onTouchEnd() {
		if (!tracking) return;
		tracking = false;
		const release = distance;
		pulling = false;
		distance = 0;
		if (shouldRefresh(release)) await appRefresh.run();
	}

	function onTouchCancel() {
		tracking = false;
		pulling = false;
		distance = 0;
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

<div
	class="pull-host"
	style:--pull="{pulling || appRefresh.busy ? Math.max(distance, appRefresh.busy ? 48 : 0) : 0}px"
	style:--pull-turns={pullTurns}
	use:attachWindow
>
	<div
		class="indicator"
		class:visible={pulling || appRefresh.busy}
		class:armed
		class:busy={appRefresh.busy}
		aria-hidden="true"
	>
		<span class="glyph" class:spin={appRefresh.busy}>
			<Icon name="refresh" size={18} />
		</span>
		<span class="label"
			>{appRefresh.busy ? 'Updating…' : armed ? 'Release to refresh' : 'Pull to refresh'}</span
		>
	</div>
	<div class="body">
		{@render children()}
	</div>
</div>

<style>
	.pull-host {
		--pull: 0px;
		--pull-turns: 0;
	}

	.indicator {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-2);
		height: 0;
		overflow: hidden;
		opacity: 0;
		color: var(--text-muted);
		font-size: var(--text-sm);
		font-weight: 600;
		pointer-events: none;
		transition:
			height var(--duration-fast) var(--ease-out),
			opacity var(--duration-fast) var(--ease-out);
	}

	.indicator.visible {
		height: min(var(--pull), 112px);
		opacity: 1;
	}

	.indicator.armed {
		color: var(--text);
	}

	.glyph {
		display: inline-flex;
		transform: rotate(calc(var(--pull-turns) * 180deg));
		transition: transform var(--duration-fast) var(--ease-out);
	}

	.glyph.spin,
	.indicator.busy .glyph {
		animation: spin 0.8s linear infinite;
		transform: none;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.glyph,
		.indicator {
			transition: none;
		}

		.glyph.spin,
		.indicator.busy .glyph {
			animation: none;
			opacity: 0.65;
		}
	}

	@media (min-width: 640px) {
		/* Keep the button on desktop; pull gesture stays mobile-first. */
		.indicator {
			display: none;
		}
	}
</style>
