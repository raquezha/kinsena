<script lang="ts">
	import { enhance } from '$app/forms';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { closeSheet } from '../../client/sheet-route.ts';
	import {
		everyEditBasis,
		everyEntryFromMonthly,
		type EveryAmountBasis
	} from '../../domain/every-split.ts';
	import { FUND_FROM_LABELS, FUND_FROMS, type FundFrom } from '../../domain/fund-from.ts';
	import type { Destination, TemplateItem } from '../../domain/models.ts';
	import { formatEdit } from '../../domain/money.ts';
	import ConfirmButton from '../checklist/ConfirmButton.svelte';
	import DestinationSelect from '../checklist/DestinationSelect.svelte';
	import Sheet from '../overlay/Sheet.svelte';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';
	import AmountFields from './AmountFields.svelte';
	import IconPicker from './IconPicker.svelte';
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
	let amount = $state('');
	let minimum = $state('');
	let basis = $state('PER_PAYDAY');
	let fundFrom = $state('EVERY');
	let installmentCount = $state('');
	let installmentsCompleted = $state('');
	$effect(() => {
		if (template) {
			shown = template;
			title = template.name;
			icon = template.icon;
			fundFrom = template.fundFrom;
			const everySplit = template.fundFrom === 'EVERY' && template.installmentCount === null;
			// Installments keep their stored amount as-is if the plan is later removed.
			basis = everySplit
				? everyEditBasis([template.defaultAmount, template.minimumAmount])
				: template.installmentCount === null
					? 'PER_PAYDAY'
					: 'PER_MONTH';
			const shownAmount = (cents: number | null) =>
				cents === null
					? ''
					: formatEdit(
							everySplit ? everyEntryFromMonthly(cents, basis as EveryAmountBasis) : cents
						);
			amount = shownAmount(template.defaultAmount);
			minimum = shownAmount(template.minimumAmount);
			installmentCount = template.installmentCount?.toString() ?? '';
			installmentsCompleted = template.installmentsCompleted.toString();
		}
	});
	const isInstallment = $derived(installmentCount.trim() !== '');
	const everyPayday = $derived((fundFrom as FundFrom) === 'EVERY' && !isInstallment);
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
				<AmountFields every={everyPayday} {currency} bind:amount bind:minimum bind:basis />
				<label class="field">
					<span>Due day of month</span>
					<input
						class="input"
						name="dueDay"
						inputmode="numeric"
						maxlength="2"
						value={shown.dueDay ?? ''}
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
						{#if (fundFrom as FundFrom) === 'EVERY' && isInstallment}
							Installment + Every payday uses the full amount once per month (not split).
						{:else if isInstallment}
							Fixed N payments of that amount.
						{:else}
							Fixed N payments of that amount. Leave blank for a normal recurring item.
						{/if}
					</small>
				</label>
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
