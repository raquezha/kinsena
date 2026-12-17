<script lang="ts">
	import { type SubmitFunction } from '$app/forms';
	import { openSheet } from '../../client/sheet-route.ts';
	import type { ResolvedBrandIcon } from '../../domain/brand-icon.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import type { Destination, RouteItem } from '../../domain/models.ts';
	import Icon from '../icons/Icon.svelte';
	import GlareHover from '../motion/GlareHover.svelte';
	import ChecklistItemCard from './ChecklistItemCard.svelte';
	import { SwipeToDelete } from './swipe.svelte.ts';

	let {
		item,
		currency,
		destination,
		installment = null,
		routing,
		showHandle = false,
		ontoggle,
		ondelete
	}: {
		item: RouteItem & { resolvedBrandIcon?: ResolvedBrandIcon | null };
		currency: CurrencyCode;
		destination: (Destination & { brandIcon?: ResolvedBrandIcon | null }) | null;
		installment?: string | null;
		routing: boolean;
		showHandle?: boolean;
		ontoggle: SubmitFunction;
		ondelete: () => void;
	} = $props();

	const swipe = new SwipeToDelete();
	const sheet = $derived(`item-${item.id}`);

	function onOpen(event: MouseEvent) {
		event.preventDefault();
		if (swipe.swiped || swipe.revealed) {
			swipe.close();
			return;
		}
		void openSheet(sheet);
	}

	function onPointerUp() {
		void swipe.end();
	}

	function confirmDelete() {
		swipe.close();
		ondelete();
	}
</script>

<div class="swipe" style:--swipe={swipe.progress}>
	<button
		type="button"
		class="behind"
		class:revealed={swipe.revealed}
		aria-hidden={!swipe.revealed}
		tabindex={swipe.revealed ? 0 : -1}
		onclick={confirmDelete}
	>
		<Icon name="trash" size={20} /> Delete
	</button>
	<div
		class="card"
		class:paid={item.isDone}
		class:skipped={item.decision === 'SKIPPED'}
		style:transform="translateX({swipe.offset.current}px)"
		onpointerdown={(event) => swipe.start(event)}
		onpointermove={(event) => swipe.move(event)}
		onpointerup={onPointerUp}
		onpointercancel={onPointerUp}
		role="presentation"
	>
		<GlareHover opacity={0.22} duration={520} />
		<ChecklistItemCard
			{item}
			{currency}
			{destination}
			{installment}
			{routing}
			{showHandle}
			{sheet}
			{ontoggle}
			{onOpen}
		/>
	</div>
</div>

<style>
	.swipe {
		position: relative;
		border-radius: var(--radius-md);
		overflow: hidden;
		height: 100%;
	}
	/* Let the routing popover escape the rounded card while open. */
	.swipe:has(:global(.more.open)) {
		overflow: visible;
		z-index: var(--z-fab);
	}
	.behind {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: var(--space-2);
		padding-right: var(--space-5);
		border: 0;
		background: var(--danger-solid);
		color: var(--danger);
		font-weight: 700;
		/* Resting opacity must be 0 — paid/skipped cards used to show Delete through translucency. */
		opacity: var(--swipe);
		pointer-events: none;
	}
	.behind.revealed {
		pointer-events: auto;
		cursor: pointer;
	}
	.card {
		position: relative;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		gap: var(--space-4);
		height: 100%;
		padding: 1rem 1.125rem;
		background: var(--surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		touch-action: pan-y;
		overflow: hidden;
		transition:
			transform 160ms ease,
			border-color 160ms ease,
			opacity 160ms ease;
	}

	/* Keep row content above the glare wash for hit targets / text. */
	.card > :global(:not(.glare)) {
		position: relative;
		z-index: 2;
	}
	.swipe:has(:global(.more.open)) .card {
		overflow: visible;
	}
	/* Fade content only so the opaque surface still hides the swipe Delete layer. */
	.card.paid > :global(*),
	.card.skipped > :global(*) {
		opacity: 0.62;
	}
	@media (hover: hover) {
		.card:hover {
			border-color: var(--border-glass-strong);
		}
	}
</style>
