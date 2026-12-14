<script lang="ts">
	import { enhance } from '$app/forms';
	import { untrack } from 'svelte';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { closeSheet, openSheet } from '../../client/sheet-route.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import {
		defaultIncomeSource,
		INCOME_SOURCE_LABELS,
		INCOME_SOURCES,
		incomePrefill,
		salaryPending,
		summarizeIncomes,
		type IncomeSource,
		type PaydayIncome
	} from '../../domain/income.ts';
	import { isReceived, type Payday } from '../../domain/models.ts';
	import { incomeLabel } from '../../domain/income.ts';
	import { formatEdit, formatMoney } from '../../domain/money.ts';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';
	import Sheet from '../overlay/Sheet.svelte';
	import ConfirmButton from './ConfirmButton.svelte';
	import { formatShortDate } from './dates.ts';

	let {
		open,
		payday,
		incomes,
		currency
	}: {
		open: boolean;
		payday: Payday;
		incomes: PaydayIncome[];
		currency: CurrencyCode;
	} = $props();

	const form = new FormState();
	const remove = new FormState();
	const money = $derived(summarizeIncomes(incomes));
	const pending = $derived(salaryPending(payday.expectedAmount, money));

	let source = $state<string>('SALARY');
	let amount = $state('');
	let note = $state('');
	/** Amount we filled in ourselves, so switching source never wipes a typed number. */
	let prefilled = '';

	function prefillFor(next: string): string {
		const cents = incomePrefill(next as IncomeSource, payday.expectedAmount, incomes);
		return cents === null ? '' : formatEdit(cents);
	}

	// Reset only when the sheet opens; reading source/incomes here must not re-run it.
	$effect(() => {
		if (!open) return;
		untrack(() => {
			source = defaultIncomeSource(incomes);
			prefilled = prefillFor(source);
			amount = prefilled;
			note = '';
		});
	});

	function onSourceChange(next: string) {
		source = next;
		if (amount === prefilled) {
			prefilled = prefillFor(next);
			amount = prefilled;
		}
	}

	const options = INCOME_SOURCES.map((value) => ({ value, label: INCOME_SOURCE_LABELS[value] }));

	const hint = $derived.by(() => {
		if (source === 'SALARY' && prefilled !== '' && amount === prefilled) {
			const expected = formatMoney(payday.expectedAmount ?? 0, currency);
			return `Expected salary ${expected}. Leave as is to confirm it.`;
		}
		if (source === 'SALARY') return 'Enter the salary that arrived.';
		if (!isReceived(payday)) return 'Counts right away, so you can start routing before salary.';
		return 'Adds to what you can route on this payday.';
	});

	function entryLabel(entry: PaydayIncome): string {
		return incomeLabel(entry);
	}
</script>

<Sheet
	{open}
	title="Add money in"
	description="Salary or other money, such as 13th month, for {payday.title}."
	closeHref="./"
	onclose={closeSheet}
>
	{#if incomes.length > 0}
		<section class="entries" aria-label="Money in so far">
			<div class="total">
				<span>In so far</span>
				<strong>{formatMoney(money.total ?? 0, currency)}</strong>
			</div>
			{#if pending !== null}
				<p class="pending">Salary pending · {formatMoney(pending, currency)} expected</p>
			{/if}
			<ul>
				{#each incomes as entry (entry.id)}
					<li>
						<div class="entry">
							<span class="amount">{formatMoney(entry.amount, currency)}</span>
							<span class="label">{entryLabel(entry)} · {formatShortDate(entry.receivedAt)}</span>
						</div>
						<ConfirmButton
							action="?/removeIncome"
							fields={{ paydayId: payday.id, incomeId: entry.id }}
							confirm="Yes, remove"
							tone="danger"
							onsubmit={remove.enhance({
								success:
									incomes.length === 1
										? 'Removed — payday back to Upcoming'
										: `Removed ${entryLabel(entry)}`,
								close: false
							})}
						>
							Remove
						</ConfirmButton>
					</li>
				{/each}
			</ul>
			{#if incomes.length === 1}
				<p class="hint">Removing the last entry moves this payday back to Upcoming.</p>
			{/if}
			{#if remove.error}<p class="form-error" role="alert">{remove.error}</p>{/if}
		</section>
	{/if}

	<form
		method="POST"
		action="?/addIncome"
		class="stack"
		use:enhance={(input) => {
			const firstMoney = !isReceived(payday);
			return form.enhance({
				success: `${INCOME_SOURCE_LABELS[source as IncomeSource]} added`,
				close: !firstMoney,
				onsuccess: () => {
					if (firstMoney) void openSheet('plan', { replace: true });
				}
			})(input);
		}}
	>
		<input type="hidden" name="paydayId" value={payday.id} />
		<ChoiceGroup
			name="source"
			legend="Came from"
			bind:value={() => source, onSourceChange}
			{options}
			required
		/>
		<label class="field">
			<span>Amount</span>
			<input
				class="input money"
				name="amount"
				inputmode="decimal"
				autocomplete="off"
				required
				bind:value={amount}
			/>
			<small>{hint}</small>
		</label>
		{#if source === 'OTHER'}
			<label class="field">
				<span>What was it?</span>
				<input
					class="input"
					name="note"
					maxlength="128"
					autocomplete="off"
					required
					placeholder="e.g. 13th month"
					bind:value={note}
				/>
			</label>
		{/if}
		{#if form.error}<p class="form-error" role="alert">{form.error}</p>{/if}
		<button class="button primary block" type="submit" disabled={form.busy}>Add money in</button>
	</form>
</Sheet>

<style>
	.entries {
		display: grid;
		gap: var(--space-3);
		margin-bottom: var(--space-5);
		padding-bottom: var(--space-5);
		border-bottom: 1px solid var(--border-subtle);
	}

	.total {
		display: flex;
		justify-content: space-between;
		align-items: baseline;
		font-weight: 700;
	}

	.total strong {
		font-size: var(--text-lg);
		font-variant-numeric: tabular-nums;
	}

	.pending {
		color: var(--notice);
		font-size: var(--text-sm);
		font-weight: 600;
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2) var(--space-3);
	}

	.entry {
		display: grid;
		gap: 2px;
		min-width: 0;
		flex: 1 1 10rem;
	}

	.label {
		color: var(--text-muted);
		font-size: var(--text-sm);
		overflow-wrap: anywhere;
	}

	.hint {
		color: var(--text-dim);
		font-size: var(--text-sm);
	}

	.amount {
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}
</style>
