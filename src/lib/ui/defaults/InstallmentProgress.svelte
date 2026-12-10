<script lang="ts">
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { finishLabel, type InstallmentProgress } from '../../domain/installment-progress.ts';
	import { formatMoney } from '../../domain/money.ts';

	let {
		progress,
		currency,
		label,
		compact = false
	}: {
		progress: InstallmentProgress;
		currency: CurrencyCode;
		label: string;
		compact?: boolean;
	} = $props();

	const amounts = $derived(
		progress.total === null || progress.paid === null || progress.left === null
			? null
			: {
					paid: formatMoney(progress.paid, currency),
					total: formatMoney(progress.total, currency),
					left: formatMoney(progress.left, currency)
				}
	);
	const counts = $derived(`${progress.completed} of ${progress.count}`);
</script>

<div class="installment" class:compact>
	<div class="bar-row">
		<div
			class="bar"
			role="progressbar"
			aria-label={`${label} installments`}
			aria-valuemin={0}
			aria-valuemax={progress.count}
			aria-valuenow={progress.completed}
			aria-valuetext={`${counts} paid`}
		>
			<span class="fill" style:width={`${progress.percent}%`}></span>
		</div>
		<span class="count tabular">{counts}</span>
	</div>
	{#if amounts}
		<p class="detail tabular">
			{#if compact}
				{amounts.left} left · {finishLabel(progress)}
			{:else}
				{amounts.paid} paid of {amounts.total} · {amounts.left} left · {finishLabel(progress)}
			{/if}
		</p>
	{:else}
		<p class="detail">{finishLabel(progress)}</p>
	{/if}
</div>

<style>
	.installment {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
		min-width: 0;
	}

	.bar-row {
		display: flex;
		align-items: center;
		gap: 0.6rem;
	}

	.bar {
		flex: 1;
		height: 0.4rem;
		border-radius: 999px;
		background: var(--surface-sunken);
		border: 1px solid var(--border-subtle);
		overflow: hidden;
	}

	.fill {
		display: block;
		height: 100%;
		border-radius: 999px;
		background: var(--accent);
		transition: width var(--duration-fast) var(--ease-out);
	}

	.count {
		font-size: var(--text-xs);
		color: var(--text-muted);
		white-space: nowrap;
	}

	.detail {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-dim);
		line-height: 1.4;
	}

	.compact {
		margin-top: 0.5rem;
	}
</style>
