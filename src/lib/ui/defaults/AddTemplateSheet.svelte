<script lang="ts">
	import { enhance } from '$app/forms';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { closeSheet } from '../../client/sheet-route.ts';
	import { FUND_FROM_LABELS, FUND_FROMS, type FundFrom } from '../../domain/fund-from.ts';
	import type { Destination } from '../../domain/models.ts';
	import DestinationSelect from '../checklist/DestinationSelect.svelte';
	import Sheet from '../overlay/Sheet.svelte';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';
	import IconPicker from './IconPicker.svelte';
	import InstallmentProgress from './InstallmentProgress.svelte';
	import { installmentProgressFromText } from '../../domain/installment-progress.ts';
	import { localIsoDate } from '../../domain/dates.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';

	let {
		open,
		destinations,
		currency = 'PHP'
	}: { open: boolean; destinations: Destination[]; currency?: CurrencyCode } = $props();
	const form = new FormState();
	let title = $state('');
	let icon = $state<string | null>(null);
	let fundFrom = $state('EVERY');
	let installmentCount = $state('');
	let installmentsCompleted = $state('');
	let installmentCadence = $state<'month' | 'payday'>('month');
	let amountText = $state('');
	let dueDayText = $state('');
	$effect(() => {
		if (open) {
			title = '';
			icon = null;
			fundFrom = 'EVERY';
			installmentCount = '';
			installmentsCompleted = '';
			installmentCadence = 'month';
			amountText = '';
			dueDayText = '';
		}
	});
	const monthlySplit = $derived((fundFrom as FundFrom) === 'EVERY');
	const isInstallment = $derived(installmentCount.trim() !== '');
	const perPayday = $derived(monthlySplit && isInstallment && installmentCadence === 'payday');
	const progress = $derived(
		installmentProgressFromText(
			{
				amount: amountText,
				count: installmentCount,
				completed: installmentsCompleted,
				fundFrom: fundFrom as FundFrom,
				dueDay: dueDayText,
				perPayday
			},
			localIsoDate(new Date())
		)
	);
	const installmentCap = $derived.by(() => {
		const n = Number(installmentCount.trim());
		return Number.isInteger(n) && n >= 1 ? n : null;
	});

	function clampAlreadyPaid() {
		if (installmentCap === null) return;
		const text = installmentsCompleted.trim();
		if (text === '') return;
		const n = Number(text);
		if (!Number.isInteger(n)) return;
		if (n > installmentCap) installmentsCompleted = String(installmentCap);
		else if (n < 0) installmentsCompleted = '0';
	}

	$effect(() => {
		void installmentCount;
		clampAlreadyPaid();
	});
</script>

<Sheet
	{open}
	title="New saved item"
	description="Copied into upcoming paydays that match this rule."
	closeHref="/defaults"
	onclose={closeSheet}
>
	<form method="POST" action="?/add" class="stack" use:enhance={form.enhance({ success: 'Saved' })}>
		<IconPicker bind:title bind:value={icon} />
		<label class="field">
			<span>
				{perPayday ? 'Amount per payday' : monthlySplit ? 'Monthly amount' : 'Default amount'}
			</span>
			<input
				class="input money"
				name="amount"
				inputmode="decimal"
				autocomplete="off"
				bind:value={amountText}
			/>
			{#if perPayday}
				<small>Charged on both the 15th and month-end. Each payday counts as 1 payment.</small>
			{:else if monthlySplit}
				<small>
					Monthly total — split evenly across mid-month and month-end. Leave blank if it varies.
				</small>
			{:else}
				<small>Leave blank for bills that change every time.</small>
			{/if}
		</label>
		<label class="field">
			<span>{monthlySplit && !perPayday ? 'Monthly minimum' : 'Minimum'}</span>
			<input class="input money" name="minimum" inputmode="decimal" autocomplete="off" />
		</label>
		<label class="field">
			<span>Due day of month</span>
			<input
				class="input"
				name="dueDay"
				inputmode="numeric"
				maxlength="2"
				placeholder="e.g. 20"
				bind:value={dueDayText}
			/>
		</label>
		<label class="field">
			<span>Installments (optional)</span>
			<input
				class="input"
				name="installmentCount"
				inputmode="numeric"
				maxlength="3"
				placeholder="e.g. 6"
				bind:value={installmentCount}
			/>
			<small>
				{#if perPayday}
					Installment + Per payday: each payday charges the full amount and counts as 1 payment.
				{:else if (fundFrom as FundFrom) === 'EVERY' && isInstallment}
					Installment + Split monthly: the monthly amount is split across mid-month and month-end.
					One payment counts per month.
				{:else}
					Fixed N payments of that amount. Leave blank for a normal recurring item.
				{/if}
			</small>
		</label>
		{#if isInstallment && monthlySplit}
			<ChoiceGroup
				name="installmentPerPayday"
				legend="Count payments"
				bind:value={installmentCadence}
				options={[
					{ value: 'month', label: 'Per month' },
					{ value: 'payday', label: 'Per payday' }
				]}
			/>
		{/if}
		{#if isInstallment}
			<label class="field">
				<span>Already paid</span>
				<input
					class="input"
					name="installmentsCompleted"
					inputmode="numeric"
					maxlength="3"
					placeholder="0"
					bind:value={installmentsCompleted}
				/>
				<small>Start at e.g. 15 of 21 if some payments already happened.</small>
			</label>
			{#if progress}
				<InstallmentProgress {progress} {currency} label={title || 'New item'} />
			{/if}
		{/if}
		<ChoiceGroup
			name="fundFrom"
			legend="Fund from"
			bind:value={fundFrom}
			options={FUND_FROMS.map((value) => ({
				value,
				label: FUND_FROM_LABELS[value]
			}))}
		/>
		<DestinationSelect {destinations} />
		<label class="option">
			<input type="hidden" name="applyToOpen" value="false" />
			<input type="checkbox" name="applyToOpen" value="true" checked />
			Add to open paydays if missing
		</label>
		{#if form.error}<p class="form-error" role="alert">{form.error}</p>{/if}
		<button class="button primary block" type="submit" disabled={form.busy}>Save item</button>
	</form>
</Sheet>

<style>
	.option {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-sm);
		color: var(--text-muted);
		line-height: 1.4;
	}

	.option input[type='checkbox'] {
		margin-top: 0.2rem;
	}
</style>
