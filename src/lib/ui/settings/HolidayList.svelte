<script lang="ts">
	import { enhance } from '$app/forms';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { formatShortDate } from '../checklist/dates.ts';
	import Icon from '../icons/Icon.svelte';
	import type { Holiday } from '../../domain/models.ts';
	import { DEFAULT_PAY_RULE, HOLIDAY_KINDS, type PayRule } from '../../domain/pay-rule.ts';

	let {
		holidays,
		payRule = DEFAULT_PAY_RULE
	}: {
		holidays: Holiday[];
		payRule?: PayRule;
	} = $props();

	const add = new FormState();
	const removeForm = new FormState();
	let confirmingId = $state<number | null>(null);
	const enabledKinds = $derived(
		HOLIDAY_KINDS.filter((kind) =>
			kind === 'NATIONAL' ? payRule.includeNationalHolidays : payRule.includeLocalHolidays
		)
	);
	const visibleHolidays = $derived(
		holidays.filter((holiday) => enabledKinds.includes(holiday.kind))
	);
	const grouped = $derived.by(() => {
		const years = [
			...new Set(visibleHolidays.map((holiday) => Number(holiday.date.slice(0, 4))))
		].sort((left, right) => left - right);
		return years.map((year) => ({
			year,
			rows: visibleHolidays.filter((holiday) => Number(holiday.date.slice(0, 4)) === year)
		}));
	});
</script>

<section class="card">
	<h2>Holidays</h2>
	<p class="hint">
		Official Philippine national holidays are included automatically.{payRule.includeLocalHolidays
			? ' Add local holidays below.'
			: ''}
	</p>

	{#if payRule.includeLocalHolidays}
		<form
			method="POST"
			action="?/addHoliday"
			class="add"
			use:enhance={add.enhance({ close: false, success: 'Holiday added' })}
		>
			<input type="hidden" name="kind" value="LOCAL" />
			<label class="field">
				<span>Date</span>
				<input class="input" type="date" name="date" required />
			</label>
			<label class="field">
				<span>Name</span>
				<input
					class="input"
					name="name"
					maxlength="128"
					placeholder="e.g. Quezon City Day"
					required
				/>
			</label>
			<button class="button" type="submit" disabled={add.busy}>Add local holiday</button>
			{#if add.error}<p class="form-error" role="alert">{add.error}</p>{/if}
		</form>
	{/if}

	{#each grouped as group (group.year)}
		<details class="year-group">
			<summary class="year-summary">
				<span class="year-title">
					<span class="year-chev" aria-hidden="true"><Icon name="chevron" size={16} /></span>
					<span>{group.year}</span>
				</span>
				<span class="year-count">{group.rows.length} holidays</span>
			</summary>
			<ul>
				{#each group.rows as holiday (holiday.id)}
					<li class:local={holiday.kind === 'LOCAL'}>
						<span class="date tabular">{formatShortDate(holiday.date)}</span>
						<span class="name" title={holiday.name}>
							{holiday.name}
							{#if holiday.kind === 'LOCAL'}<span class="kind">Local</span>{/if}
						</span>
						{#if holiday.kind === 'LOCAL'}
							{#if confirmingId === holiday.id}
								<form
									method="POST"
									action="?/removeHoliday"
									class="confirm-row"
									use:enhance={removeForm.enhance({
										close: false,
										success: 'Holiday removed',
										onsuccess: () => (confirmingId = null)
									})}
								>
									<input type="hidden" name="id" value={holiday.id} />
									<button class="button danger" type="submit" disabled={removeForm.busy}>
										Confirm
									</button>
									<button class="button ghost" type="button" onclick={() => (confirmingId = null)}>
										Cancel
									</button>
								</form>
							{:else}
								<button
									class="button remove-btn"
									type="button"
									onclick={() => (confirmingId = holiday.id)}
								>
									Remove
								</button>
							{/if}
						{/if}
					</li>
				{/each}
			</ul>
		</details>
	{:else}
		<p class="empty">No holidays yet.</p>
	{/each}
	{#if removeForm.error}<p class="form-error" role="alert">{removeForm.error}</p>{/if}
</section>

<style>
	h2 {
		font-size: 1.45rem;
		margin-bottom: var(--space-3);
	}

	.year-group {
		margin-top: var(--space-5);
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-4);
	}

	.year-summary {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		cursor: pointer;
		font-size: var(--text-md);
		font-weight: 700;
		color: var(--text);
		list-style: none;
	}

	.year-summary::-webkit-details-marker {
		display: none;
	}

	.year-title {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
	}

	.year-chev {
		display: inline-flex;
		color: var(--text-dim);
		transition: transform var(--duration-fast) var(--ease-out);
	}

	.year-group[open] .year-chev {
		transform: rotate(90deg);
	}

	.year-count {
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.year-group[open] .year-summary {
		margin-bottom: var(--space-3);
	}

	.hint {
		color: var(--text-muted);
		font-size: var(--text-sm);
		margin-bottom: var(--space-4);
		line-height: var(--line);
	}

	.empty {
		margin-top: var(--space-5);
		padding-top: var(--space-4);
		border-top: 1px solid var(--border-subtle);
		color: var(--text-dim);
		font-size: var(--text-sm);
	}

	.add {
		display: grid;
		gap: var(--space-4);
	}

	.confirm-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	ul {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
		gap: 0 var(--space-5);
	}

	li {
		display: grid;
		grid-template-columns: 4rem minmax(0, 1fr) auto;
		align-items: baseline;
		gap: var(--space-3);
		padding: 0.45rem 0;
		border-top: 1px solid var(--border-subtle);
	}

	.date {
		font-weight: 650;
		font-size: var(--text-sm);
		color: var(--text);
		white-space: nowrap;
	}

	.name {
		color: var(--text-muted);
		font-size: var(--text-sm);
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.kind {
		margin-left: var(--space-2);
		padding: 0.1rem 0.4rem;
		border-radius: 9999px;
		background: var(--accent-soft);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--accent);
	}

	.remove-btn {
		min-height: 2rem;
		padding: 0 var(--space-3);
		font-size: var(--text-xs);
	}

	@media (min-width: 640px) {
		.add {
			grid-template-columns: 11.5rem minmax(0, 22rem) auto;
			justify-content: start;
			align-items: end;
		}

		.add .form-error {
			grid-column: 1 / -1;
		}

		ul {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	@media (min-width: 1024px) {
		ul {
			grid-template-columns: repeat(3, minmax(0, 1fr));
			column-gap: var(--space-6);
		}
	}
</style>
