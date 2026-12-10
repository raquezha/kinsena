<script lang="ts">
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { everyPaydayShares } from '../../domain/every-split.ts';
	import type { TemplateItem } from '../../domain/models.ts';
	import { formatMoney } from '../../domain/money.ts';

	let { template, currency }: { template: TemplateItem; currency: CurrencyCode } = $props();

	const everyPayday = $derived(template.fundFrom === 'EVERY' && template.installmentCount === null);
	/** Main amount, plus the monthly total as secondary text for Every payday. */
	const lines = $derived.by((): { primary: string; secondary: string | null } => {
		if (template.defaultAmount === null) return { primary: 'Varies', secondary: null };
		const monthly = formatMoney(template.defaultAmount, currency);
		if (!everyPayday) return { primary: monthly, secondary: null };
		const { mid, end } = everyPaydayShares(template.defaultAmount);
		return {
			primary:
				mid === end
					? `${formatMoney(mid, currency)} per payday`
					: `${formatMoney(mid, currency)} mid · ${formatMoney(end, currency)} end`,
			secondary: `${monthly} per month`
		};
	});
</script>

<span class="amount tabular">
	<span class="primary">{lines.primary}</span>
	{#if lines.secondary}<span class="secondary">{lines.secondary}</span>{/if}
</span>

<style>
	.amount {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		flex-shrink: 0;
		margin-left: auto;
		gap: 2px;
		text-align: right;
		color: var(--text);
	}

	.primary {
		font-size: 0.9375rem;
		font-weight: 600;
	}

	.secondary {
		font-size: var(--text-xs);
		font-weight: 500;
		color: var(--text-dim);
	}
</style>
