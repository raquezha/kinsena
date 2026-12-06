<script lang="ts">
	import { enhance } from '$app/forms';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { closeSheet } from '../../client/sheet-route.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { isReceived, type Payday } from '../../domain/models.ts';
	import { formatMoney } from '../../domain/money.ts';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';
	import Sheet from '../overlay/Sheet.svelte';

	let {
		open,
		paydays,
		activePaydayId,
		currency
	}: {
		open: boolean;
		paydays: Payday[];
		activePaydayId: number;
		currency: CurrencyCode;
	} = $props();

	const form = new FormState();
	let selectedId = $state('');
	let cameFrom = $state('salary');
	$effect(() => {
		if (open) {
			selectedId = String(activePaydayId);
			cameFrom = 'salary';
		}
	});
	const options = $derived(
		paydays.map((payday) => ({
			value: String(payday.id),
			label: payday.title
		}))
	);
	const selected = $derived(
		paydays.find((payday) => String(payday.id) === selectedId) ??
			paydays.find((payday) => payday.id === activePaydayId) ??
			paydays[0]
	);
	const currentSalary = $derived.by(() => {
		if (!selected) return null;
		return isReceived(selected) ? selected.receivedAmount : selected.expectedAmount;
	});
</script>

<Sheet
	{open}
	title="Add to payday"
	description="Adds to that payday’s salary total and records where it came from under the title."
	closeHref="./"
	onclose={closeSheet}
>
	<form
		method="POST"
		action="?/addAmount"
		class="stack"
		use:enhance={form.enhance({ success: 'Added to salary' })}
	>
		{#if paydays.length > 1}
			<ChoiceGroup
				name="paydayId"
				legend="Payday"
				bind:value={selectedId}
				options={options}
				required
			/>
		{:else if selected}
			<input type="hidden" name="paydayId" value={selected.id} />
		{/if}

		<label class="field">
			<span>Amount to add</span>
			<input
				class="input money"
				name="amount"
				inputmode="decimal"
				autocomplete="off"
				required
			/>
			<small>
				{#if selected && currentSalary !== null}
					{selected.title} is currently {formatMoney(currentSalary, currency)}.
				{:else if selected}
					{selected.title} has no salary set yet.
				{/if}
			</small>
		</label>

		<label class="field">
			<span>Came from</span>
			<input
				class="input"
				name="cameFrom"
				maxlength="128"
				required
				bind:value={cameFrom}
				autocomplete="off"
			/>
			<small>Shown under the payday with the amount you add. Defaults to salary.</small>
		</label>

		{#if form.error}<p class="form-error" role="alert">{form.error}</p>{/if}
		<button class="button primary block" type="submit" disabled={form.busy}>Add to salary</button>
	</form>
</Sheet>
