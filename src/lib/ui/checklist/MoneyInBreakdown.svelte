<script lang="ts">
	import { sheetHref } from '../../client/sheet-route.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { salaryPending, summarizeIncomes, type PaydayIncome } from '../../domain/income.ts';
	import type { Payday } from '../../domain/models.ts';
	import { formatMoney } from '../../domain/money.ts';

	let {
		payday,
		incomes,
		currency,
		hidden = false
	}: {
		payday: Payday;
		incomes: PaydayIncome[];
		currency: CurrencyCode;
		hidden?: boolean;
	} = $props();

	const money = $derived(summarizeIncomes(incomes));
	const pending = $derived(salaryPending(payday.expectedAmount, money));
</script>

{#if money.lines.length > 0}
	<a class="sources" href={sheetHref('receive')} title="Manage money in" data-sveltekit-noscroll>
		{#each money.lines as line (line.key)}
			<span class="source">
				{line.label}
				<strong>{hidden ? '••••' : formatMoney(line.amount, currency)}</strong>
			</span>
		{/each}
		{#if pending !== null}
			<span class="source pending">
				Salary pending
				<strong>{hidden ? '••••' : formatMoney(pending, currency)}</strong>
			</span>
		{/if}
	</a>
{/if}

<style>
	.sources {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
		margin-top: calc(var(--space-2) * -1);
		color: inherit;
		text-decoration: none;
	}

	.source {
		display: inline-flex;
		align-items: baseline;
		gap: var(--space-1);
		padding: 4px var(--space-3);
		border-radius: 999px;
		border: 1px solid var(--border-subtle);
		background: rgb(255 255 255 / 0.04);
		color: var(--text-muted);
		font-size: var(--text-sm);
		font-weight: 600;
	}

	.source strong {
		color: var(--text);
		font-variant-numeric: tabular-nums;
	}

	.source.pending {
		border-style: dashed;
		color: var(--notice);
	}

	.source.pending strong {
		color: var(--notice);
		font-weight: 600;
	}
</style>
