<script lang="ts">
	import type { PaydayIncome } from '../../domain/income.ts';
	import { isReceived, type Payday } from '../../domain/models.ts';
	import { formatMoney } from '../../domain/money.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import type { PaydaySummary } from '../../domain/summary.ts';
	import Amount from '../money/Amount.svelte';
	import Icon from '../icons/Icon.svelte';
	import CircularProgress from '../motion/CircularProgress.svelte';
	import MagicSpotlight from '../motion/MagicSpotlight.svelte';
	import Ripple from '../motion/Ripple.svelte';
	import MoneyInBreakdown from './MoneyInBreakdown.svelte';
	import './summary-card.css';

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
	<MagicSpotlight size={240} />
	<Ripple mainCircleSize={120} mainCircleOpacity={0.16} numCircles={5} />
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
			<div class="stat-progress">
				<dt>Progress</dt>
				<dd class="progress-dd">
					<CircularProgress
						value={Math.round(Math.min(progress, 1) * 100)}
						size={52}
						stroke={8}
						label="Routed so far"
					/>
					<span class="progress-copy tabular">
						{summary.doneCount} of {summary.itemCount}
						<span class="sub-stat">{remaining} remaining</span>
					</span>
				</dd>
			</div>
		</dl>
	</div>

	<div
		class="progress"
		role="progressbar"
		aria-label="Routed amount"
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
