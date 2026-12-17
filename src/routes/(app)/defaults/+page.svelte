<script lang="ts">
	import { flip } from 'svelte/animate';
	import { prefersReducedMotion } from 'svelte/motion';
	import { fade } from 'svelte/transition';
	import { currentSheet, openSheet, sheetHref } from '#lib/client/sheet-route.ts';
	import AddTemplateSheet from '#lib/ui/defaults/AddTemplateSheet.svelte';
	import TemplateRow from '#lib/ui/defaults/TemplateRow.svelte';
	import TemplateSheet from '#lib/ui/defaults/TemplateSheet.svelte';
	import AddDestinationSheet from '#lib/ui/defaults/AddDestinationSheet.svelte';
	import DestinationRow from '#lib/ui/defaults/DestinationRow.svelte';
	import DestinationSheet from '#lib/ui/defaults/DestinationSheet.svelte';
	import SyncDefaults from '#lib/ui/defaults/SyncDefaults.svelte';
	import BrandMark from '#lib/ui/defaults/BrandMark.svelte';
	import Icon from '#lib/ui/icons/Icon.svelte';
	import PageHeader from '#lib/ui/layout/PageHeader.svelte';
	import Marquee from '#lib/ui/motion/Marquee.svelte';
	import { DESTINATION_KIND_LABELS } from '#lib/domain/destination.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const sheet = $derived(currentSheet());
	const editing = $derived(data.templates.find((template) => `saved-${template.id}` === sheet));
	const editingDestination = $derived(
		data.destinations.find((destination) => `place-${destination.id}` === sheet)
	);
	const usageCountByDestinationId = $derived.by(() => {
		const counts: Record<number, number> = {};
		for (const template of data.templates) {
			if (template.destinationId === null) continue;
			counts[template.destinationId] = (counts[template.destinationId] ?? 0) + 1;
		}
		return counts;
	});

	function openNewItem(event: MouseEvent) {
		event.preventDefault();
		void openSheet('new');
	}

	function openNewDestination(event: MouseEvent) {
		event.preventDefault();
		void openSheet('place');
	}
</script>

<svelte:head>
	<title>Kinsena · Defaults</title>
</svelte:head>

<PageHeader title="Defaults" description="Starting templates for upcoming paydays.">
	{#snippet actions()}
		<div class="header-actions">
			<SyncDefaults preview={data.sync} />
			<a
				class="button primary add-item"
				href={sheetHref('new')}
				data-sveltekit-noscroll
				onclick={openNewItem}
			>
				<Icon name="plus" size={18} /> Add item
			</a>
		</div>
	{/snippet}
</PageHeader>

<section class="block">
	<h2>Recurring items</h2>
	{#if data.templates.length === 0}
		<p class="empty" in:fade={{ duration: prefersReducedMotion.current ? 0 : 200 }}>
			Nothing saved yet. Add rent, a card statement, or a savings transfer.
		</p>
	{/if}
	<ul class="saved templates">
		{#each data.templates as template (template.id)}
			<li
				animate:flip={{ duration: prefersReducedMotion.current ? 0 : 260 }}
				out:fade={{ duration: prefersReducedMotion.current ? 0 : 160 }}
			>
				<TemplateRow {template} currency={data.currency} destinations={data.destinations} />
			</li>
		{/each}
		<li class="add-slot-item">
			<a class="add-slot" href={sheetHref('new')} data-sveltekit-noscroll onclick={openNewItem}>
				<Icon name="plus" size={18} />
				<span>Add recurring item</span>
			</a>
		</li>
	</ul>
</section>

<section class="block">
	<h2>Accounts and billers</h2>
	{#if data.destinations.length === 0}
		<a
			class="empty empty-add"
			href={sheetHref('place')}
			data-sveltekit-noscroll
			onclick={openNewDestination}
		>
			<span class="empty-cta"><Icon name="plus" size={18} /> Add account or biller</span>
			<span class="empty-sub">Add a bank account or biller so you can route salary to it.</span>
		</a>
	{:else}
		{#if data.destinations.length > 1}
			<div class="dest-marquee" aria-hidden="true">
				<Marquee duration={36} pauseOnHover>
					{#each data.destinations as destination (destination.id)}
						<span class="dest-chip">
							{#if destination.brandIcon}
								<span class="dest-mark"
									><BrandMark brandIcon={destination.brandIcon} size={14} /></span
								>
							{/if}
							<span class="dest-name">{destination.name}</span>
							<span class="dest-kind">{DESTINATION_KIND_LABELS[destination.kind]}</span>
						</span>
					{/each}
				</Marquee>
			</div>
		{/if}
		<ul class="saved places">
			{#each data.destinations as destination (destination.id)}
				<li>
					<DestinationRow
						{destination}
						brandIcon={destination.brandIcon}
						usageCount={usageCountByDestinationId[destination.id] ?? 0}
					/>
				</li>
			{/each}
		</ul>
		<a
			class="add-slot add-destination"
			href={sheetHref('place')}
			data-sveltekit-noscroll
			onclick={openNewDestination}
		>
			<Icon name="plus" size={18} />
			<span>Add account or biller</span>
		</a>
	{/if}
</section>

<AddTemplateSheet open={sheet === 'new'} destinations={data.destinations} />
<TemplateSheet template={editing} destinations={data.destinations} currency={data.currency} />
<AddDestinationSheet open={sheet === 'place'} />
<DestinationSheet destination={editingDestination} />

<style>
	.add-item {
		white-space: nowrap;
	}

	/* Two equal buttons that line up with the card edges below. */
	.header-actions {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-2);
		width: 100%;
	}

	.header-actions > :global(.button) {
		width: 100%;
		min-width: 0;
	}

	@media (min-width: 640px) {
		.header-actions {
			width: auto;
			grid-template-columns: repeat(2, auto);
		}
	}

	.block {
		margin-bottom: var(--space-8);
	}

	h2 {
		margin-bottom: var(--space-3);
		font-size: 1.45rem;
	}

	.dest-marquee {
		margin: 0 0 var(--space-4);
	}

	.dest-chip {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		flex-shrink: 0;
		padding: 0.35rem 0.75rem;
		border-radius: 999px;
		border: 1px solid var(--border);
		background: var(--surface-raised);
		color: var(--text-muted);
		font-size: var(--text-xs);
		white-space: nowrap;
	}

	.dest-mark {
		display: grid;
		place-items: center;
		width: 1.1rem;
		height: 1.1rem;
	}

	.dest-name {
		color: var(--text);
		font-weight: 600;
	}

	.dest-kind {
		color: var(--text-dim);
	}

	.empty-add {
		display: grid;
		place-items: center;
		gap: var(--space-1);
		text-decoration: none;
		transition:
			border-color var(--duration-fast) var(--ease-out),
			color var(--duration-fast) var(--ease-out);
	}

	.empty-add:hover {
		border-color: var(--accent);
		color: var(--text);
	}

	.empty-cta {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		color: var(--accent);
		font-weight: 700;
	}

	.empty-sub {
		font-size: var(--text-sm);
		color: var(--text-dim);
	}

	.saved {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 0.75rem;
	}

	.empty {
		margin-bottom: var(--space-3);
		padding: var(--space-6);
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-lg);
		color: var(--text-muted);
		text-align: center;
	}

	.add-destination {
		margin-top: 0.75rem;
	}

	.add-slot-item {
		display: flex;
	}

	.add-slot {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		width: 100%;
		height: 100%;
		min-height: 3.25rem;
		padding: 0.875rem 1rem;
		border: 1px dashed var(--border-glass-strong);
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--text-muted);
		text-decoration: none;
		cursor: pointer;
		transition:
			border-color var(--duration-fast) var(--ease-out),
			background-color var(--duration-fast) var(--ease-out),
			color var(--duration-fast) var(--ease-out);
	}

	.add-slot:hover,
	.add-slot:focus-visible {
		border-color: var(--accent-border);
		background: var(--tint-subtle);
		color: var(--text);
	}

	@media (min-width: 640px) {
		.saved {
			grid-template-columns: repeat(2, minmax(0, 1fr));
			gap: 0.875rem;
		}

		.add-slot {
			min-height: 6.75rem;
		}
	}

	@media (min-width: 1024px) {
		.saved.templates {
			grid-template-columns: repeat(3, minmax(0, 1fr));
			gap: 1rem;
		}

		.saved.places {
			grid-template-columns: repeat(3, minmax(0, 1fr));
			gap: 1rem;
		}
	}
</style>
