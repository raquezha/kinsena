<script lang="ts">
	import { flip } from 'svelte/animate';
	import { yearFromIsoDate } from '#lib/domain/history-archive.ts';
	import { computeMonthRollup, monthKeyFromIsoDate } from '#lib/domain/monthly-report.ts';
	import ActivityLogSheet from '#lib/ui/history/ActivityLogSheet.svelte';
	import HistoryCard from '#lib/ui/history/HistoryCard.svelte';
	import MonthGroupHeader from '#lib/ui/history/MonthGroupHeader.svelte';
	import StatementLedger from '#lib/ui/history/StatementLedger.svelte';
	import Icon from '#lib/ui/icons/Icon.svelte';
	import PageHeader from '#lib/ui/layout/PageHeader.svelte';
	import Sheet from '#lib/ui/overlay/Sheet.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let selectedId = $state<number | null>(null);
	let activityOpen = $state(false);
	let ledgerOpen = $state(false);

	const years = $derived.by(() => {
		const groups: {
			year: string;
			months: { monthKey: string; paydays: typeof data.paydays }[];
		}[] = [];
		for (const view of data.paydays) {
			const year = yearFromIsoDate(view.payday.scheduledDate);
			const monthKey = monthKeyFromIsoDate(view.payday.scheduledDate);
			let yearGroup = groups.find((group) => group.year === year);
			if (!yearGroup) {
				yearGroup = { year, months: [] };
				groups.push(yearGroup);
			}
			let monthGroup = yearGroup.months.find((entry) => entry.monthKey === monthKey);
			if (!monthGroup) {
				monthGroup = { monthKey, paydays: [] };
				yearGroup.months.push(monthGroup);
			}
			monthGroup.paydays.push(view);
		}
		return groups.map((yearGroup) => ({
			year: yearGroup.year,
			months: yearGroup.months.map((month) => ({
				...month,
				rollup: computeMonthRollup(month.monthKey, month.paydays)
			}))
		}));
	});

	const selected = $derived(data.paydays.find((view) => view.payday.id === selectedId) ?? null);

	function selectPayday(id: number) {
		selectedId = id;
		ledgerOpen = true;
	}

	function closeLedger() {
		ledgerOpen = false;
	}
</script>

<svelte:head>
	<title>Kinsena · History</title>
</svelte:head>

<PageHeader title="History" description="Completed payday cycles and disbursement summaries.">
	{#snippet actions()}
		<button
			class="button activity-btn"
			type="button"
			aria-label="Activity log"
			onclick={() => (activityOpen = true)}
		>
			<Icon name="checklist" size={14} />
			<span>Activity log</span>
		</button>
	{/snippet}
</PageHeader>

{#if data.paydays.length === 0}
	<p class="empty">When you finish a payday it will live here.</p>
{:else}
	<div class="archive">
		{#each years as group (group.year)}
			<section class="year" aria-labelledby={`year-${group.year}`}>
				<h2 id={`year-${group.year}`} class="year-heading">{group.year}</h2>
				<div class="months">
					{#each group.months as month (month.monthKey)}
						<div class="month-group">
							<MonthGroupHeader rollup={month.rollup} currency={data.currency} />
							<ol class="cards">
								{#each month.paydays as view (view.payday.id)}
									<li animate:flip={{ duration: 260 }}>
										<HistoryCard
											{view}
											currency={data.currency}
											destinations={data.destinations}
											selected={ledgerOpen && selected?.payday.id === view.payday.id}
											latest={view.payday.id === data.reopenableId}
											onclick={() => selectPayday(view.payday.id)}
										/>
									</li>
								{/each}
							</ol>
						</div>
					{/each}
				</div>
			</section>
		{/each}
	</div>
{/if}

{#if selected}
	<Sheet
		open={ledgerOpen}
		title={selected.payday.title}
		description="Read-only disbursement statement."
		closeHref="/history"
		onclose={closeLedger}
	>
		<StatementLedger
			view={selected}
			currency={data.currency}
			destinations={data.destinations}
			reopenable={selected.payday.id === data.reopenableId}
		/>
	</Sheet>
{/if}

<ActivityLogSheet
	open={activityOpen}
	events={data.activity}
	onclose={() => (activityOpen = false)}
/>

<style>
	.activity-btn :global(svg) {
		width: 18px;
		height: 18px;
	}

	.empty {
		max-width: 42rem;
		padding: var(--space-8) var(--space-6);
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-lg);
		color: var(--text-muted);
		text-align: center;
	}

	.archive {
		display: grid;
		gap: 1.5rem;
		max-width: 42rem;
	}

	.year-heading {
		margin: 0 0 0.75rem;
		font-size: 0.875rem;
		font-weight: 650;
		color: var(--text-dim);
	}

	.months {
		display: grid;
		gap: 1.25rem;
	}

	.month-group {
		display: grid;
		gap: 0.75rem;
	}

	.cards {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 0.875rem;
	}
</style>
