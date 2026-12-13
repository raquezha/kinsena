<script lang="ts">
	import { toasts } from '../../client/toasts.svelte.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { formatMoney } from '../../domain/money.ts';
	import { formatMonthlyReportText, type MonthRollup } from '../../domain/monthly-report.ts';
	import Icon from '../icons/Icon.svelte';

	let {
		rollup,
		currency
	}: {
		rollup: MonthRollup;
		currency: CurrencyCode;
	} = $props();

	async function copySummary() {
		try {
			const text = formatMonthlyReportText(rollup, currency);
			await navigator.clipboard.writeText(text);
			toasts.show('Copied monthly summary');
		} catch {
			toasts.error('Could not copy monthly summary');
		}
	}
</script>

<div class="month-header" data-month={rollup.monthKey}>
	<div class="month-info">
		<h3 class="month-title">{rollup.label}</h3>
		<p class="month-stats tabular">
			<span
				>In {rollup.salaryTotal !== null
					? formatMoney(rollup.salaryTotal, currency)
					: 'Not set'}</span
			>
			<span class="sep" aria-hidden="true">·</span>
			<span>Routed {formatMoney(rollup.routedTotal, currency)}</span>
			{#if rollup.keptTotal !== null}
				<span class="sep" aria-hidden="true">·</span>
				<span>
					Kept {formatMoney(rollup.keptTotal, currency)}{rollup.keptPct !== null
						? ` (${rollup.keptPct}%)`
						: ''}
				</span>
			{/if}
		</p>
	</div>
	<button
		type="button"
		class="copy-btn"
		aria-label={`Copy ${rollup.label} summary`}
		onclick={copySummary}
	>
		<Icon name="copy" size={14} />
		<span>Copy summary</span>
	</button>
</div>

<style>
	.month-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
		flex-wrap: wrap;
		padding: 0.625rem 0.875rem;
		border-radius: var(--radius-md);
		background: rgb(255 255 255 / 0.03);
		border: 1px solid rgb(255 255 255 / 0.06);
	}

	.month-info {
		display: grid;
		gap: 0.15rem;
		min-width: 0;
	}

	.month-title {
		margin: 0;
		font-size: 0.9375rem;
		font-weight: 700;
		color: var(--text);
	}

	.month-stats {
		margin: 0;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.35rem;
		font-size: var(--text-xs);
		color: var(--text-muted);
		font-variant-numeric: tabular-nums;
	}

	.sep {
		color: var(--text-dim);
	}

	.copy-btn {
		display: inline-flex;
		align-items: center;
		gap: 0.35rem;
		padding: 0.35rem 0.65rem;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-strong);
		background: transparent;
		color: var(--text);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition:
			border-color var(--duration-fast) var(--ease-out),
			background var(--duration-fast) var(--ease-out);
	}

	.copy-btn:hover {
		border-color: var(--accent);
		background: var(--accent-soft);
	}
</style>
