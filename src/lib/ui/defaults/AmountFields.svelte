<script lang="ts">
	import type { CurrencyCode } from '../../domain/currency.ts';
	import {
		EVERY_AMOUNT_BASES,
		EVERY_AMOUNT_BASIS_LABELS,
		everyEntryPreview,
		type EveryAmountBasis
	} from '../../domain/every-split.ts';
	import { formatMoney } from '../../domain/money.ts';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';

	let {
		every,
		currency = 'PHP',
		amount = $bindable(''),
		minimum = $bindable(''),
		basis = $bindable('PER_PAYDAY')
	}: {
		/** Every payday, not an installment: amounts are entered per payday or per month. */
		every: boolean;
		currency?: CurrencyCode;
		amount?: string;
		minimum?: string;
		basis?: string;
	} = $props();

	const id = $props.id();
	const perPayday = $derived(basis === 'PER_PAYDAY');
	const unit = $derived(perPayday ? 'per payday' : 'per month');
	const amountPreview = $derived(everyEntryPreview(amount, basis as EveryAmountBasis));
	const minimumPreview = $derived(everyEntryPreview(minimum, basis as EveryAmountBasis));
	const showMinimum = $derived(minimumPreview.status === 'ok');
	const oddCent = $derived(
		(amountPreview.status === 'ok' && amountPreview.mid !== amountPreview.end) ||
			(minimumPreview.status === 'ok' && minimumPreview.mid !== minimumPreview.end)
	);
	const money = (cents: number) => formatMoney(cents, currency);
</script>

{#if every}
	<ChoiceGroup
		name="amountBasis"
		legend="Enter amounts"
		bind:value={basis}
		options={EVERY_AMOUNT_BASES.map((value) => ({
			value,
			label: EVERY_AMOUNT_BASIS_LABELS[value]
		}))}
	/>
{/if}
<label class="field">
	<span>{every ? `Amount ${unit}` : 'Default amount'}</span>
	<input
		class="input money"
		name="amount"
		inputmode="decimal"
		autocomplete="off"
		aria-describedby={every ? `${id}-hint ${id}-preview` : `${id}-hint-single`}
		bind:value={amount}
	/>
	{#if !every}
		<small id="{id}-hint-single">Leave blank for bills that change every time.</small>
	{:else if amountPreview.status === 'blank'}
		<small id="{id}-hint">Leave blank if it changes every payday.</small>
	{:else}
		<small id="{id}-hint">
			{perPayday
				? 'Shows up on both paydays, mid-month and month-end.'
				: 'Split evenly across mid-month and month-end.'}
		</small>
	{/if}
</label>
<label class="field">
	<span>{every ? `Minimum ${unit}` : 'Minimum'}</span>
	<input
		class="input money"
		name="minimum"
		inputmode="decimal"
		autocomplete="off"
		bind:value={minimum}
	/>
</label>
{#if every}
	<div class="preview" id="{id}-preview">
		{#if amountPreview.status === 'ok'}
			<table>
				<caption>What lands on each payday</caption>
				<thead>
					<tr>
						<th scope="col"><span class="visually-hidden">Payday</span></th>
						<th scope="col" class="num">Amount</th>
						{#if showMinimum}<th scope="col" class="num">Minimum</th>{/if}
					</tr>
				</thead>
				<tbody>
					<tr>
						<th scope="row">Mid-month</th>
						<td class="num tabular">{money(amountPreview.mid)}</td>
						{#if minimumPreview.status === 'ok'}
							<td class="num tabular">{money(minimumPreview.mid)}</td>
						{/if}
					</tr>
					<tr>
						<th scope="row">Month-end</th>
						<td class="num tabular">{money(amountPreview.end)}</td>
						{#if minimumPreview.status === 'ok'}
							<td class="num tabular">{money(minimumPreview.end)}</td>
						{/if}
					</tr>
					<tr class="total">
						<th scope="row">Per month</th>
						<td class="num tabular">{money(amountPreview.monthly)}</td>
						{#if minimumPreview.status === 'ok'}
							<td class="num tabular">{money(minimumPreview.monthly)}</td>
						{/if}
					</tr>
				</tbody>
			</table>
			{#if oddCent}
				<p class="note">An odd cent can't split evenly, so month-end takes the extra cent.</p>
			{/if}
		{:else if amountPreview.status === 'invalid'}
			<p class="note" role="alert">{amountPreview.message}</p>
		{:else}
			<p class="note">Type an amount to see what lands on each payday.</p>
		{/if}
		{#if minimumPreview.status === 'invalid'}
			<p class="note" role="alert">Minimum: {minimumPreview.message}</p>
		{/if}
	</div>
{/if}

<style>
	.preview {
		padding: var(--space-4);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		background: var(--surface-sunken);
	}

	table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-sm);
	}

	caption {
		padding-bottom: var(--space-3);
		text-align: left;
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-muted);
	}

	th,
	td {
		padding: var(--space-2) 0;
		font-weight: 500;
	}

	thead th {
		padding-top: 0;
		font-size: var(--text-xs);
		color: var(--text-dim);
	}

	tbody th {
		text-align: left;
		color: var(--text-muted);
	}

	td {
		color: var(--text);
	}

	.num {
		text-align: right;
		padding-left: var(--space-4);
	}

	.total th,
	.total td {
		border-top: 1px solid var(--border-subtle);
		font-weight: 700;
	}

	.total td {
		color: var(--accent-strong);
	}

	.note {
		margin: var(--space-3) 0 0;
		font-size: var(--text-xs);
		line-height: 1.5;
		color: var(--text-dim);
	}

	.preview > .note:first-child {
		margin-top: 0;
	}
</style>
