<script lang="ts">
	import { enhance } from '$app/forms';
	import { goto } from '$app/navigation';
	import { FormState } from '../../client/form-state.svelte.ts';
	import { closeSheet, openSheet, sheetHref } from '../../client/sheet-route.ts';
	import { summarizeIncomes, type PaydayIncome } from '../../domain/income.ts';
	import type { Payday } from '../../domain/models.ts';
	import { formatEdit } from '../../domain/money.ts';
	import { celebrateFinish } from '../motion/confetti.ts';
	import Sheet from '../overlay/Sheet.svelte';
	import ConfirmButton from './ConfirmButton.svelte';

	let {
		open,
		payday,
		incomes = [],
		unpaidCount,
		missingCount,
		issuesCount = 0
	}: {
		open: boolean;
		payday: Payday;
		incomes?: PaydayIncome[];
		unpaidCount: number;
		missingCount: number;
		issuesCount?: number;
	} = $props();

	const expected = new FormState();
	const payDate = new FormState();
	const resetPay = new FormState();
	const title = new FormState();
	const note = new FormState();
	const finish = new FormState();
	const delPayday = new FormState();
	const hasSalary = $derived(summarizeIncomes(incomes).hasSalary);
	const finishHint = $derived.by(() => {
		const parts: string[] = [];
		if (unpaidCount > 0) parts.push(`${unpaidCount} not routed yet`);
		if (missingCount > 0) parts.push(`${missingCount} missing amounts`);
		return parts.length
			? parts.join(', ') + '. Unrouted money stays kept.'
			: 'Unrouted money stays kept.';
	});
</script>

<Sheet {open} title="This payday" description={payday.title} closeHref="./" onclose={closeSheet}>
	<div class="sections">
		{#if !hasSalary}
			<form
				method="POST"
				action="?/expected"
				class="stack"
				use:enhance={expected.enhance({
					close: false,
					reset: false,
					success: 'Expected salary saved'
				})}
			>
				<input type="hidden" name="paydayId" value={payday.id} />
				<label class="field">
					<span>Expected salary</span>
					<input
						class="input money"
						name="salary"
						inputmode="decimal"
						autocomplete="off"
						value={payday.expectedAmount === null ? '' : formatEdit(payday.expectedAmount)}
					/>
				</label>
				{#if expected.error}<p class="form-error" role="alert">{expected.error}</p>{/if}
				<button class="button primary block" type="submit" disabled={expected.busy}
					>Save expected salary</button
				>
			</form>
		{/if}

		{#if hasSalary}
			<p class="hint">
				Salary is in, so the pay date is locked. Remove it in Add money in to change the date.
			</p>
		{:else}
			<form
				method="POST"
				action="?/payDate"
				class="stack"
				use:enhance={payDate.enhance({ close: false, reset: false, success: 'Pay date saved' })}
			>
				<input type="hidden" name="paydayId" value={payday.id} />
				<label class="field">
					<span>Pay date</span>
					<input class="input" name="payDate" type="date" value={payday.payDate} />
				</label>
				{#if payDate.error}<p class="form-error" role="alert">{payDate.error}</p>{/if}
				<button class="button block" type="submit" disabled={payDate.busy}>Save pay date</button>
			</form>
			<form
				method="POST"
				action="?/resetPayDate"
				use:enhance={resetPay.enhance({
					close: false,
					reset: false,
					success: 'Pay date reset to scheduled date'
				})}
			>
				<input type="hidden" name="paydayId" value={payday.id} />
				{#if resetPay.error}<p class="form-error" role="alert">{resetPay.error}</p>{/if}
				<button class="button block" type="submit" disabled={resetPay.busy}>
					Reset to scheduled date
				</button>
			</form>
		{/if}

		<form
			method="POST"
			action="?/title"
			class="stack"
			use:enhance={title.enhance({ close: false, reset: false, success: 'Title saved' })}
		>
			<input type="hidden" name="paydayId" value={payday.id} />
			<label class="field">
				<span>Title</span>
				<input class="input" name="title" maxlength="128" value={payday.title} />
				<small>Leave blank to use the date.</small>
			</label>
			{#if title.error}<p class="form-error" role="alert">{title.error}</p>{/if}
			<button class="button block" type="submit" disabled={title.busy}>Save title</button>
		</form>

		<form
			method="POST"
			action="?/note"
			class="stack"
			use:enhance={note.enhance({ close: false, reset: false, success: 'Note saved' })}
		>
			<input type="hidden" name="paydayId" value={payday.id} />
			<label class="field">
				<span>Note</span>
				<textarea class="input" name="note" maxlength="280" rows="2">{payday.note ?? ''}</textarea>
			</label>
			{#if note.error}<p class="form-error" role="alert">{note.error}</p>{/if}
			<button class="button block" type="submit" disabled={note.busy}>Save note</button>
		</form>

		<p class="links">
			<a href={sheetHref('receive')}>Add money in</a>
			<a href="?sheet=other">Add a one-off payday</a>
		</p>

		<div class="stack danger-zone">
			<p class="hint">{finishHint}</p>
			{#if issuesCount > 0}
				<button
					class="button danger block"
					type="button"
					onclick={() => void openSheet('finish-check', { replace: true })}
				>
					Finish payday
				</button>
			{:else}
				<ConfirmButton
					action="?/finish"
					fields={{ paydayId: payday.id }}
					confirm="Yes, finish it"
					onsubmit={finish.enhance({
						success: 'Payday finished. It is in History.',
						onsuccess: celebrateFinish
					})}
				>
					Finish payday
				</ConfirmButton>
			{/if}
			{#if finish.error}
				<p class="form-error" role="alert">{finish.error}</p>
			{/if}
			{#if payday.cadence === 'OTHER'}
				<ConfirmButton
					action="?/deletePayday"
					fields={{ paydayId: payday.id }}
					confirm="Yes, delete payday"
					onsubmit={delPayday.enhance({
						close: false,
						success: 'Custom payday deleted',
						onsuccess: () => void goto('/', { replaceState: true })
					})}
				>
					Delete payday
				</ConfirmButton>
				{#if delPayday.error}
					<p class="form-error" role="alert">{delPayday.error}</p>
				{/if}
			{/if}
		</div>
	</div>
</Sheet>

<style>
	.sections {
		display: grid;
		gap: var(--space-6);
	}

	.hint {
		color: var(--text-muted);
		font-size: var(--text-sm);
	}

	.links {
		display: grid;
		gap: var(--space-2);
	}

	.danger-zone {
		padding-top: var(--space-5);
		border-top: 1px solid var(--border-subtle);
	}
</style>
