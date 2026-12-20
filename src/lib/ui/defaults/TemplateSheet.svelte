<script lang="ts">
	import { enhance } from '$app/forms';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { closeSheet } from '../../client/sheet-route.ts';
	import { everyPaydayShares } from '../../domain/every-split.ts';
	import { FUND_FROM_LABELS, FUND_FROMS, type FundFrom } from '../../domain/fund-from.ts';
	import type { Destination, TemplateItem } from '../../domain/models.ts';
	import { formatEdit, formatMoney } from '../../domain/money.ts';
	import ConfirmButton from '../checklist/ConfirmButton.svelte';
	import DestinationSelect from '../checklist/DestinationSelect.svelte';
	import Sheet from '../overlay/Sheet.svelte';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';
	import IconPicker from './IconPicker.svelte';
	import InstallmentProgress from './InstallmentProgress.svelte';
	import { installmentProgressFromText } from '../../domain/installment-progress.ts';
	import { localIsoDate } from '../../domain/dates.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';

	let {
		template,
		destinations,
		currency = 'PHP'
	}: {
		template: TemplateItem | undefined;
		destinations: Destination[];
		currency?: CurrencyCode;
	} = $props();

	const form = new FormState();
	const archive = new FormState();
	let shown: TemplateItem | undefined = $state();
	let title = $state('');
	let icon = $state<string | null>(null);
	let fundFrom = $state('EVERY');
	let installmentCount = $state('');
	let installmentsCompleted = $state('');
	let installmentCadence = $state<'month' | 'payday'>('month');
	let amountText = $state('');
	let dueDayText = $state('');
	$effect(() => {
		if (template) {
			shown = template;
			title = template.name;
			icon = template.icon;
			fundFrom = template.fundFrom;
			installmentCount = template.installmentCount?.toString() ?? '';
			installmentsCompleted = template.installmentsCompleted.toString();
			installmentCadence = template.installmentPerPayday ? 'payday' : 'month';
			amountText = template.defaultAmount === null ? '' : formatEdit(template.defaultAmount);
			dueDayText = template.dueDay?.toString() ?? '';
		}
	});
	const isInstallment = $derived(installmentCount.trim() !== '');
	const monthlySplit = $derived((fundFrom as FundFrom) === 'EVERY');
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
	const perPaydayHint = $derived.by(() => {
		if (!monthlySplit || !shown || shown.defaultAmount === null) return null;
		const { mid, end } = everyPaydayShares(shown.defaultAmount);
		if (mid === end) return `${formatMoney(mid, currency)} each payday`;
		return `${formatMoney(mid, currency)} mid · ${formatMoney(end, currency)} end`;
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
	open={template !== undefined}
	title={shown?.name ?? 'Saved item'}
	description={shown ? FUND_FROM_LABELS[shown.fundFrom] : undefined}
	closeHref="/defaults"
	onclose={closeSheet}
>
	{#if shown}
		<div class="stack">
			<form
				method="POST"
				action="?/update"
				class="stack"
				use:enhance={form.enhance({ success: 'Saved item updated' })}
			>
				<input type="hidden" name="templateId" value={shown.id} />
				<IconPicker bind:title bind:value={icon} />
				<label class="field">
					<span
						>{perPayday
							? 'Amount per payday'
							: monthlySplit
								? 'Monthly amount'
								: 'Default amount'}</span
					>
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
							Split evenly across mid-month and month-end
							{#if perPaydayHint}
								· {perPaydayHint}
							{/if}
						</small>
					{/if}
				</label>
				<label class="field">
					<span>{monthlySplit && !perPayday ? 'Monthly minimum' : 'Minimum'}</span>
					<input
						class="input money"
						name="minimum"
						inputmode="decimal"
						autocomplete="off"
						value={shown.minimumAmount === null ? '' : formatEdit(shown.minimumAmount)}
					/>
				</label>
				<label class="field">
					<span>Due day of month</span>
					<input
						class="input"
						name="dueDay"
						inputmode="numeric"
						maxlength="2"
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
						bind:value={installmentCount}
					/>
					<small>
						{#if perPayday}
							Installment + Per payday: each payday charges the full amount and counts as 1 payment.
						{:else if (fundFrom as FundFrom) === 'EVERY' && isInstallment}
							Installment + Split monthly: the monthly amount is split across mid-month and
							month-end. One payment counts per month.
						{:else if isInstallment}
							Fixed N payments of that amount.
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
							bind:value={installmentsCompleted}
						/>
						<small>
							{installmentsCompleted.trim() || '0'} of {installmentCount.trim()} paid — edit if the plan
							already started.
						</small>
					</label>
					{#if progress}
						<InstallmentProgress {progress} {currency} label={title || shown.name} />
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
				<DestinationSelect {destinations} value={shown.destinationId} />
				{#if form.error}<p class="form-error" role="alert">{form.error}</p>{/if}
				<button class="button primary block" type="submit" disabled={form.busy}>Save</button>
			</form>
			<ConfirmButton
				action="?/archive"
				fields={{ templateId: shown.id }}
				confirm="Yes, remove it"
				tone="danger"
				onsubmit={archive.enhance({ success: 'Saved item removed' })}
			>
				Remove from defaults
			</ConfirmButton>
			{#if archive.error}<p class="form-error" role="alert">{archive.error}</p>{/if}
		</div>
	{/if}
</Sheet>
