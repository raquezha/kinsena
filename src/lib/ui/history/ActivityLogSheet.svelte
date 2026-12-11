<script lang="ts">
	import type { ActivityEvent } from '../../domain/activity.ts';
	import Icon from '../icons/Icon.svelte';
	import Sheet from '../overlay/Sheet.svelte';
	import {
		ACTION_ICON,
		ACTION_TONE,
		formatActivityTime,
		groupActivityEvents,
		type DayGroup,
		type MonthGroup
	} from './activity-groups.ts';

	let {
		open,
		events,
		onclose
	}: {
		open: boolean;
		events: ActivityEvent[];
		onclose: () => void;
	} = $props();

	const tree = $derived(groupActivityEvents(events));
	const firstYear = $derived(tree[0]);
	const firstMonth = $derived(firstYear?.months[0]);
	const showYear = $derived(tree.length > 1);
	const showMonth = $derived(
		tree.length > 1 || (firstYear !== undefined && firstYear.months.length > 1)
	);
</script>

{#snippet dayBlock(day: DayGroup, defaultOpen: boolean)}
	<details class="day-group" open={defaultOpen}>
		<summary class="group-summary day-summary">
			<span>{day.label}</span>
			<span class="group-meta">
				<span class="group-count">{day.items.length}</span>
				<span class="chev" aria-hidden="true"><Icon name="chevron" size={14} /></span>
			</span>
		</summary>
		<ol class="activity-list">
			{#each day.items as event (event.id)}
				{@const tone = ACTION_TONE[event.action]}
				<li class="event-row">
					<span class="badge {tone}" aria-hidden="true">
						<Icon name={ACTION_ICON[event.action]} size={14} />
					</span>
					<p class="summary">{event.summary}</p>
					<time class="tabular" datetime={new Date(event.createdAt).toISOString()}
						>{formatActivityTime(event.createdAt)}</time
					>
				</li>
			{/each}
		</ol>
	</details>
{/snippet}

{#snippet monthBlock(month: MonthGroup, defaultOpen: boolean)}
	<details class="month-group" open={defaultOpen}>
		<summary class="group-summary month-summary">
			<span>{month.label}</span>
			<span class="group-meta">
				<span class="group-count">{month.count}</span>
				<span class="chev" aria-hidden="true"><Icon name="chevron" size={14} /></span>
			</span>
		</summary>
		<div class="nested-days">
			{#each month.days as day, dayIdx (day.key)}
				{@render dayBlock(day, defaultOpen && dayIdx === 0)}
			{/each}
		</div>
	</details>
{/snippet}

<Sheet
	{open}
	title="Activity log"
	description="Audit trail for payday actions."
	closeHref="/history"
	{onclose}
>
	{#if events.length === 0}
		<p class="empty">No activity yet.</p>
	{:else if showYear}
		<div class="groups">
			{#each tree as year, yIdx (year.key)}
				<details class="year-group" open={yIdx === 0}>
					<summary class="group-summary year-summary">
						<span>{year.label}</span>
						<span class="group-meta">
							<span class="group-count">{year.count}</span>
							<span class="chev" aria-hidden="true"><Icon name="chevron" size={14} /></span>
						</span>
					</summary>
					<div class="nested-months">
						{#each year.months as month, mIdx (month.key)}
							{@render monthBlock(month, yIdx === 0 && mIdx === 0)}
						{/each}
					</div>
				</details>
			{/each}
		</div>
	{:else if showMonth && firstYear}
		<div class="groups">
			{#each firstYear.months as month, mIdx (month.key)}
				{@render monthBlock(month, mIdx === 0)}
			{/each}
		</div>
	{:else if firstMonth}
		<div class="groups">
			{#each firstMonth.days as day, dIdx (day.key)}
				{@render dayBlock(day, dIdx === 0)}
			{/each}
		</div>
	{/if}
</Sheet>

<style>
	.empty {
		margin: 0;
		padding: var(--space-6);
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-md);
		color: var(--text-muted);
		text-align: center;
	}

	.groups,
	.nested-months,
	.nested-days {
		display: grid;
		gap: var(--space-3);
	}

	.nested-months,
	.nested-days {
		margin-top: var(--space-2);
		padding-left: var(--space-3);
		border-left: 1px solid var(--border-subtle);
	}

	.group-summary {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		padding: var(--space-2) 0;
		cursor: pointer;
		list-style: none;
		user-select: none;
	}

	.group-summary::-webkit-details-marker {
		display: none;
	}

	.year-summary {
		font-size: var(--text-md);
		font-weight: 700;
		color: var(--text);
	}

	.month-summary {
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-muted);
	}

	.day-summary {
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 700;
		letter-spacing: 0.05em;
		text-transform: uppercase;
	}

	.group-meta {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		color: var(--text-dim);
	}

	.group-count {
		padding: 1px var(--space-2);
		border-radius: 999px;
		background: var(--tint-subtle);
		font-size: var(--text-xs);
		font-weight: 600;
		font-variant-numeric: tabular-nums;
	}

	.chev {
		display: inline-grid;
		place-items: center;
		transition: transform var(--duration-fast) var(--ease-out);
	}

	details[open] > summary .chev {
		transform: rotate(90deg);
	}

	.activity-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
	}

	.event-row {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.event-row:last-child {
		border-bottom: 0;
	}

	.badge {
		flex-shrink: 0;
		display: grid;
		place-items: center;
		width: 1.75rem;
		height: 1.75rem;
		border-radius: var(--radius-sm);
		background: var(--tint-muted);
		color: var(--text-muted);
	}

	.badge.accent {
		background: var(--accent-soft);
		color: var(--accent);
	}

	.badge.danger {
		background: var(--danger-soft);
		color: var(--danger);
	}

	.summary {
		margin: 0;
		min-width: 0;
		flex: 1;
		font-size: var(--text-sm);
		line-height: 1.4;
		color: var(--text);
		overflow-wrap: anywhere;
	}

	time {
		flex-shrink: 0;
		color: var(--text-dim);
		font-size: var(--text-xs);
		white-space: nowrap;
	}
</style>
