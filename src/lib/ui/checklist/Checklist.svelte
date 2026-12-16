<script lang="ts">
	import { flip } from 'svelte/animate';
	import { prefersReducedMotion } from 'svelte/motion';
	import { crossfade, fade, slide } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { dragHandleZone, type DndEvent } from 'svelte-dnd-action';
	import { failureMessage, postAction } from '../../client/actions.ts';
	import type { Checklist } from '../../client/checklist.svelte.ts';
	import { CHECKLIST_FLIP_MS, styleChecklistDragGhost } from '../../client/checklist-dnd.ts';
	import { toasts } from '../../client/toasts.svelte.ts';
	import type { ResolvedBrandIcon } from '../../domain/brand-icon.ts';
	import type { PaydayCadence } from '../../domain/cadence.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { formatPaydayInstallment } from '../../domain/installment-progress.ts';
	import type { Destination, RouteItem, TemplateItem } from '../../domain/models.ts';
	import ChecklistRow from './ChecklistRow.svelte';
	import MoveActions from './MoveActions.svelte';
	import Icon from '../icons/Icon.svelte';
	import './checklist-dnd.css';

	let {
		checklist,
		paydayId,
		paydayCadence,
		currency,
		destinations,
		templates
	}: {
		checklist: Checklist;
		paydayId: number;
		paydayCadence?: PaydayCadence;
		currency: CurrencyCode;
		destinations: (Destination & { brandIcon?: ResolvedBrandIcon | null })[];
		templates: TemplateItem[];
	} = $props();

	const duration = () => (prefersReducedMotion.current ? 0 : 340);
	const [send, receive] = crossfade({
		duration,
		easing: cubicOut,
		fallback: (node) => slide(node, { duration: duration() })
	});

	/** Local draft while dragging/saving — avoids $effect sync loops and refresh flicker. */
	let draftOpen = $state<RouteItem[] | null>(null);
	let saving = $state(false);
	let openListEl = $state<HTMLUListElement | null>(null);

	const LAYOUT_STORAGE_KEY = 'kinsena:checklist-layout';
	let layout = $state<'grid' | 'list'>('grid');

	$effect(() => {
		const stored = localStorage.getItem(LAYOUT_STORAGE_KEY);
		if (stored === 'grid' || stored === 'list') layout = stored;
	});

	function toggleLayout() {
		layout = layout === 'grid' ? 'list' : 'grid';
		localStorage.setItem(LAYOUT_STORAGE_KEY, layout);
	}

	const openItems = $derived(draftOpen ?? checklist.unpaid);
	const showHandles = $derived(openItems.length > 1);
	/**
	 * dragDisabled must not flip on save (library reconfigures and grips flicker).
	 * Saving blocks input via CSS pointer-events instead.
	 */
	const canDrag = $derived(showHandles);

	function destinationFor(id: number | null) {
		return destinations.find((entry) => entry.id === id) ?? null;
	}

	function installmentLabel(item: RouteItem): string | null {
		if (item.templateId === null) return null;
		const template = templates.find((entry) => entry.id === item.templateId);
		return formatPaydayInstallment(template, item, paydayCadence);
	}

	function onConsider(event: CustomEvent<DndEvent<RouteItem>>) {
		draftOpen = event.detail.items;
		clearZoneMinSize();
	}

	function clearZoneMinSize() {
		if (!openListEl) return;
		openListEl.style.minHeight = '';
		openListEl.style.minWidth = '';
	}

	// svelte-dnd-action writes inline minHeight on drag start; strip it as soon as it appears.
	$effect(() => {
		const el = openListEl;
		if (!el || typeof MutationObserver === 'undefined') return;
		const observer = new MutationObserver(() => clearZoneMinSize());
		observer.observe(el, { attributes: true, attributeFilter: ['style'] });
		clearZoneMinSize();
		return () => observer.disconnect();
	});

	function onFinalize(event: CustomEvent<DndEvent<RouteItem>>) {
		clearZoneMinSize();
		void saveOrder(event.detail.items);
	}

	function moveItem(index: number, direction: number) {
		const next = [...openItems];
		const target = index + direction;
		const current = next[index];
		const other = next[target];
		if (!current || !other || saving) return;
		[next[index], next[target]] = [other, current];
		void saveOrder(next);
	}

	async function saveOrder(next: RouteItem[]) {
		const orderedIds = next.map((item) => item.id);
		const unchanged = orderedIds.join(',') === checklist.unpaid.map((item) => item.id).join(',');
		// In-flight save: keep posted draft — never clear it from a stale "unchanged" finalize.
		if (saving) return;
		// Unchanged drop: drop draft.
		if (unchanged) {
			draftOpen = null;
			return;
		}
		draftOpen = next;
		saving = true;
		try {
			const result = await postAction('?/reorder', {
				paydayId,
				orderedIds: JSON.stringify(orderedIds)
			});
			const error = failureMessage(result);
			if (error) {
				draftOpen = null;
				toasts.error(error);
				return;
			}
			// Keep local rank — do not refreshAll (that remounts and flickers).
			checklist.applyOrder(orderedIds);
			draftOpen = null;
		} finally {
			saving = false;
			clearZoneMinSize();
		}
	}
</script>

{#snippet staticSection(title: string, count: string, items: RouteItem[], kind: string)}
	<section class="group" aria-labelledby="{kind}-heading">
		<h2 id="{kind}-heading">{title} <span class="count">{count}</span></h2>
		<ul class="rows" class:list={layout === 'list'}>
			{#each items as item (item.id)}
				<li
					class="row-wrap"
					animate:flip={{ duration: duration() }}
					in:receive={{ key: item.id }}
					out:send={{ key: item.id }}
				>
					<ChecklistRow
						{item}
						{currency}
						destination={destinationFor(item.destinationId)}
						installment={installmentLabel(item)}
						routing={checklist.routing}
						ontoggle={checklist.toggle(item)}
						ondelete={() => checklist.remove(item)}
					/>
				</li>
			{/each}
		</ul>
	</section>
{/snippet}

<div class="checklist">
	{#if checklist.items.length === 0}
		<p class="empty" in:fade={{ duration: duration() }}>
			{#if checklist.routing}
				No bills yet. Unrouted money stays kept, or add a transfer.
			{:else}
				Add bills or transfers for this payday.
			{/if}
		</p>
	{/if}
	{#if openItems.length > 0}
		<section class="group" aria-labelledby="open-heading">
			<div class="group-header">
				<h2 id="open-heading">
					{checklist.routing ? 'To route' : 'Planned'}
					<span class="count">{openItems.length}</span>
					{#if saving}<span class="count" role="status">Saving order...</span>{/if}
				</h2>
				<button
					type="button"
					class="layout-toggle"
					aria-label={layout === 'grid' ? 'Switch to list view' : 'Switch to grid view'}
					title={layout === 'grid' ? 'Switch to list view' : 'Switch to grid view'}
					onclick={toggleLayout}
				>
					<Icon name={layout === 'grid' ? 'list' : 'layoutGrid'} size={18} />
				</button>
			</div>
			<ul
				class="rows"
				class:list={layout === 'list'}
				class:saving
				bind:this={openListEl}
				aria-label={checklist.routing ? 'To route' : 'Planned'}
				aria-busy={saving}
				use:dragHandleZone={{
					items: openItems,
					flipDurationMs: CHECKLIST_FLIP_MS,
					type: 'checklist-open',
					dragDisabled: !canDrag,
					dropFromOthersDisabled: true,
					// Kill default yellow outline "glow" on the list while dragging.
					dropTargetStyle: {},
					// Tall grid cards + morph = chunky flings; keep ghost stable.
					morphDisabled: true,
					centreDraggedOnCursor: false,
					// Handle is intentional — no long-press delay (NN/g: separate drag from swipe).
					delayTouchStart: false,
					transformDraggedElement: styleChecklistDragGhost,
					useCursorForDetection: true
				}}
				onconsider={onConsider}
				onfinalize={onFinalize}
			>
				{#each openItems as item, index (item.id)}
					<li class="row-wrap" class:movable={showHandles} aria-label={item.name}>
						<ChecklistRow
							{item}
							{currency}
							destination={destinationFor(item.destinationId)}
							installment={installmentLabel(item)}
							routing={checklist.routing}
							showHandle={showHandles}
							ontoggle={checklist.toggle(item)}
							ondelete={() => checklist.remove(item)}
						/>
						{#if showHandles}
							<MoveActions
								name={item.name}
								{index}
								count={openItems.length}
								{saving}
								onmove={(direction) => moveItem(index, direction)}
							/>
						{/if}
					</li>
				{/each}
			</ul>
			{#if showHandles}
				<p class="hint">Drag handles to reorder.</p>
			{/if}
		</section>
	{/if}
	{#if checklist.paid.length > 0}
		{@render staticSection('Routed', `${checklist.paid.length}`, checklist.paid, 'done')}
	{/if}
	{#if checklist.skipped.length > 0}
		{@render staticSection('Skipped', `${checklist.skipped.length}`, checklist.skipped, 'skipped')}
	{/if}
</div>

<style>
	.checklist {
		display: grid;
		gap: var(--space-8);
	}

	.group {
		display: grid;
		gap: var(--space-5);
	}

	.group-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	h2 {
		font-size: 1.45rem;
	}

	.count {
		margin-left: var(--space-1);
		color: var(--text-dim);
		font-size: var(--text-sm);
		font-weight: 600;
	}

	.rows {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 0.75rem;
		align-items: stretch;
		/* Beat svelte-dnd-action preventShrinking — grid must reflow mid-drag. */
		min-height: 0 !important;
	}

	.row-wrap {
		min-width: 0;
		min-height: 0;
		height: 100%;
	}

	@media (min-width: 640px) {
		.rows:not(.list) {
			grid-template-columns: repeat(2, minmax(0, 1fr));
			gap: 1rem;
		}
	}

	@media (min-width: 1024px) {
		.rows:not(.list) {
			grid-template-columns: repeat(3, minmax(0, 1fr));
			gap: 1rem;
		}
	}

	.hint {
		margin: 0;
		color: var(--text-dim);
		font-size: var(--text-sm);
	}

	.empty {
		padding: var(--space-6);
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-lg);
		color: var(--text-muted);
		text-align: center;
	}
</style>
