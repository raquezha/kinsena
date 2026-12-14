<script lang="ts">
	import type { PaydayIncome } from '../../domain/income.ts';
	import { isReceived, type Payday } from '../../domain/models.ts';
	import { formatMoney } from '../../domain/money.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import type { PaydaySummary } from '../../domain/summary.ts';
	import Amount from '../money/Amount.svelte';
	import Icon from '../icons/Icon.svelte';
	import MoneyInBreakdown from './MoneyInBreakdown.svelte';

	let {
		payday,
		incomes = [],
		summary,
		currency
	}: {
		payday: Payday;
		incomes?: PaydayIncome[];
		summary: PaydaySummary;
		currency: CurrencyCode;
	} = $props();

	let hidden = $state(false);

	const received = $derived(isReceived(payday) || incomes.length > 0);
	const remaining = $derived(summary.itemCount - summary.doneCount - summary.skippedCount);
	const progress = $derived(summary.plannedFull === 0 ? 0 : summary.routed / summary.plannedFull);
	const kept = $derived(
		received && summary.itemCount - summary.skippedCount === 0 && summary.salary !== null
	);
	const minMoney = $derived(formatMoney(summary.plannedMin, currency));
	const fullMoney = $derived(formatMoney(summary.plannedFull, currency));
	const range = $derived(
		summary.plannedMin === summary.plannedFull ? fullMoney : `${minMoney} – ${fullMoney}`
	);
</script>

<section class="wallet" aria-label="Payday summary">
	<header>
		<div class="brand">
			<span class="emblem"><Icon name="salary" size={22} /></span>
			<span class="eyebrow">
				{#if kept}
					Kept in full
				{:else if received}
					Left to route
				{:else}
					Expected salary
				{/if}
			</span>
		</div>
		<button
			type="button"
			class="privacy-toggle"
			aria-label={hidden ? 'Show numbers' : 'Hide numbers'}
			aria-pressed={hidden}
			title={hidden ? 'Show numbers' : 'Hide numbers'}
			onclick={() => (hidden = !hidden)}
		>
			<Icon name={hidden ? 'eye' : 'eyeOff'} size={18} />
		</button>
	</header>

	<div class="summary-body">
		<div class="primary">
			<div class="hero" class:negative={(summary.leftToRoute ?? 0) < 0}>
				{#if hidden}
					<span class="masked" aria-label="Amount hidden">••••••</span>
				{:else if !received && summary.salary === null}
					<span class="not-set">Not set</span>
				{:else}
					<Amount
						cents={received ? (summary.leftToRoute ?? summary.salary ?? 0) : (summary.salary ?? 0)}
						{currency}
						size="hero"
					/>
				{/if}
			</div>

			{#if received && incomes.length > 1}
				<MoneyInBreakdown {payday} {incomes} {currency} {hidden} />
			{/if}
		</div>

		<dl class="stats">
			<div>
				<dt>{received ? 'Money in' : 'Salary'}</dt>
				<dd>
					{#if hidden}
						<span class="masked-stat">••••••</span>
					{:else if summary.salary !== null}
						<Amount cents={summary.salary} {currency} />
					{:else}
						<span class="muted">Not set</span>
					{/if}
				</dd>
			</div>
			<div class="stat-planned">
				<dt>Planned</dt>
				<dd class="tabular">
					{#if hidden}
						<span class="masked-stat">••••••</span>
					{:else}
						{range}
					{/if}
				</dd>
			</div>
			<div>
				<dt>Routed</dt>
				<dd>
					{#if hidden}
						<span class="masked-stat">••••••</span>
					{:else}
						<Amount cents={summary.routed} {currency} />
					{/if}
				</dd>
			</div>
			<div>
				<dt>Progress</dt>
				<dd class="tabular">
					{summary.doneCount} of {summary.itemCount}
					<span class="sub-stat">{remaining} remaining</span>
				</dd>
			</div>
		</dl>
	</div>

	<div
		class="progress"
		role="progressbar"
		aria-label="Routed so far"
		aria-valuemin={0}
		aria-valuemax={100}
		aria-valuenow={Math.round(Math.min(progress, 1) * 100)}
	>
		<span style:transform="scaleX({Math.min(progress, 1)})"></span>
	</div>

	{#if summary.missingCount > 0}
		<p class="warning" role="note">
			{summary.missingCount}
			{summary.missingCount === 1 ? 'amount' : 'amounts'} missing; totals exclude
			{summary.missingCount === 1 ? 'it' : 'them'}.
		</p>
	{/if}
</section>

<style>
	.wallet {
		position: relative;
		overflow: hidden;
		display: grid;
		gap: var(--space-4);
		padding: var(--space-5);
		border-radius: var(--radius-lg);
		border: 1px solid var(--border-subtle);
		background:
			radial-gradient(circle at 100% 0%, var(--accent-soft), transparent 55%), var(--surface);
	}

	@media (min-width: 640px) {
		.wallet {
			padding: var(--space-6);
		}
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.brand {
		display: flex;
		align-items: center;
		gap: var(--space-3);
	}

	.privacy-toggle {
		background: transparent;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		color: var(--text-muted);
		width: 32px;
		height: 32px;
		display: grid;
		place-items: center;
		cursor: pointer;
		padding: 0;
		transition:
			color var(--duration-fast),
			border-color var(--duration-fast);
	}

	.privacy-toggle:hover {
		color: var(--text);
		border-color: var(--border-strong);
	}

	.masked {
		letter-spacing: 0.18em;
		color: var(--text-muted);
		user-select: none;
	}

	.masked-stat {
		letter-spacing: 0.12em;
		color: var(--text-muted);
		user-select: none;
	}

	.emblem {
		display: grid;
		place-items: center;
		color: var(--accent);
	}

	.eyebrow {
		color: var(--accent);
		font-size: var(--text-xs);
		font-weight: 700;
		letter-spacing: 0.08em;
		text-transform: uppercase;
	}

	.summary-body {
		display: grid;
		gap: var(--space-4);
	}

	.primary {
		display: grid;
		gap: var(--space-3);
		min-width: 0;
	}

	.hero {
		font-size: clamp(2rem, 6vw, 2.75rem);
		line-height: 1.05;
	}

	.not-set {
		font-size: var(--text-xl);
		font-weight: 700;
		color: var(--text-muted);
	}

	.hero.negative {
		color: var(--danger);
	}

	.progress {
		height: 4px;
		border-radius: 999px;
		background: var(--tint-muted);
		overflow: hidden;
	}

	.progress span {
		display: block;
		height: 100%;
		background: linear-gradient(90deg, var(--accent), var(--accent-strong));
		transform-origin: left;
		transition: transform var(--duration-slow) var(--ease-out);
	}

	.stats {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-3) var(--space-4);
		margin: 0;
	}

	.sub-stat {
		display: block;
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 500;
	}

	dt {
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 700;
		letter-spacing: 0.06em;
		text-transform: uppercase;
	}

	dd {
		margin: 2px 0 0;
		font-weight: 700;
	}

	.muted {
		color: var(--text-dim);
		font-weight: 600;
	}

	.warning {
		padding: var(--space-2) var(--space-3);
		border-radius: var(--radius-sm);
		background: var(--notice-soft);
		color: var(--notice);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	@media (min-width: 640px) {
		.stats {
			grid-template-columns: repeat(4, minmax(0, 1fr));
			gap: var(--space-4) var(--space-5);
		}
	}

	@media (min-width: 900px) {
		.summary-body {
			grid-template-columns: auto minmax(0, 1fr);
			align-items: center;
			gap: var(--space-6);
		}

		.stats {
			padding-left: var(--space-6);
			border-left: 1px solid var(--border-subtle);
		}
	}
</style>
