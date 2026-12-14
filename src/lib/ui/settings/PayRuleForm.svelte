<script lang="ts">
	import { tick } from 'svelte';
	import { enhance } from '$app/forms';
	import './pay-rule-form.css';
	import { FormState } from '../../client/form-state.svelte.ts';
	import ChoiceGroup from '../forms/ChoiceGroup.svelte';
	import {
		SHIFT_DIRECTIONS,
		WEEKDAY_INDEXES,
		WEEKDAY_LABELS,
		formatDaysOfMonth,
		formatWeekendDays,
		type PayRule,
		type WeekdayIndex
	} from '../../domain/pay-rule.ts';

	let { rule }: { rule: PayRule } = $props();

	const form = new FormState();
	let formElement: HTMLFormElement | undefined = $state();
	let weekendDraft: WeekdayIndex[] | undefined = $state();
	let shiftOnNonWorkingDraft: boolean | undefined = $state();
	let day1Draft: string | undefined = $state();
	let day2Draft: string | undefined = $state();
	const weekends = $derived(weekendDraft ?? rule.weekendDays);
	const shiftOnNonWorking = $derived(shiftOnNonWorkingDraft ?? rule.shiftOnNonWorking);
	const day1 = $derived(day1Draft ?? String(rule.daysOfMonth[0] ?? 15));
	const day2 = $derived(day2Draft ?? String(rule.daysOfMonth[1] ?? 30));

	const SHIFT_LABELS = {
		PREVIOUS: 'Previous working day',
		NEXT: 'Next working day'
	} as const;

	async function saveRule() {
		await tick();
		if (!formElement?.checkValidity()) {
			formElement?.reportValidity();
			return;
		}
		formElement.requestSubmit();
	}

	function toggleWeekend(day: WeekdayIndex, checked: boolean) {
		const current = weekendDraft ?? [...rule.weekendDays];
		weekendDraft = checked
			? [...new Set([...current, day])].sort((left, right) => left - right)
			: current.filter((entry) => entry !== day);
	}
</script>

<section class="card pay-rule-card">
	<div class="head-row">
		<h2>Pay rule</h2>
		<a class="calendar-link" href="/calendar">View the full-year pay calendar</a>
	</div>
	<p class="hint">
		Salary is scheduled on these days each month (shorter months use the last day).
		{#if shiftOnNonWorking}
			Non-working days shift to the {SHIFT_LABELS[rule.shift].toLowerCase()}.
		{:else}
			Non-working day shifting is disabled; paydays land strictly on scheduled dates.
		{/if}
	</p>
	<form
		bind:this={formElement}
		method="POST"
		action="?/payRule"
		class="rule-form"
		class:two-col={shiftOnNonWorking}
		onchange={() => void saveRule()}
		use:enhance={form.enhance({
			close: false,
			reset: false,
			success: 'Pay rule saved',
			onsuccess: () => {
				weekendDraft = undefined;
				shiftOnNonWorkingDraft = undefined;
				day1Draft = undefined;
				day2Draft = undefined;
			}
		})}
	>
		<div class="rule-main">
			<fieldset>
				<legend>Pay days of the month</legend>
				<div class="day-pair">
					<label class="field">
						<span class="day-label">First payday</span>
						<input
							class="input tabular"
							type="number"
							name="payday1"
							min="1"
							max="31"
							required
							value={day1}
							oninput={(e) => (day1Draft = e.currentTarget.value)}
						/>
					</label>
					<label class="field">
						<span class="day-label">Second payday</span>
						<input
							class="input tabular"
							type="number"
							name="payday2"
							min="1"
							max="31"
							required
							value={day2}
							oninput={(e) => (day2Draft = e.currentTarget.value)}
						/>
					</label>
				</div>
				<input type="hidden" name="daysOfMonth" value={`${day1}, ${day2}`} />
				<span class="help">Two days from 1 to 31, for example 15 and 30.</span>
			</fieldset>

			<div class="toggle-row">
				<div class="toggle-text">
					<span class="toggle-title">When the day is non-working</span>
					<span class="help">Shift the date if a payday lands on a weekend or holiday.</span>
				</div>
				<button
					type="button"
					role="switch"
					aria-checked={shiftOnNonWorking}
					aria-label="When the day is non-working"
					class="toggle"
					class:on={shiftOnNonWorking}
					onclick={() => {
						shiftOnNonWorkingDraft = !shiftOnNonWorking;
						void saveRule();
					}}
				>
					<span class="thumb" aria-hidden="true"></span>
				</button>
				<input
					type="hidden"
					name="shiftOnNonWorking"
					value={shiftOnNonWorking ? 'true' : 'false'}
				/>
			</div>

			{#if !shiftOnNonWorking}
				<input type="hidden" name="shift" value={rule.shift} />
				<input type="hidden" name="weekendDays" value={formatWeekendDays(weekends)} />
				<input
					type="hidden"
					name="includeNationalHolidays"
					value={rule.includeNationalHolidays ? 'true' : 'false'}
				/>
				<input
					type="hidden"
					name="includeLocalHolidays"
					value={rule.includeLocalHolidays ? 'true' : 'false'}
				/>
				<p class="disabled-hint">
					Paydays will honor scheduled dates only (e.g. {formatDaysOfMonth(rule.daysOfMonth)})
					without shifting for weekends or holidays.
				</p>
			{/if}
		</div>

		{#if shiftOnNonWorking}
			<div class="rule-side">
				<ChoiceGroup
					name="shift"
					legend="Shift direction"
					value={rule.shift}
					options={SHIFT_DIRECTIONS.map((direction) => ({
						value: direction,
						label: SHIFT_LABELS[direction]
					}))}
				/>

				<fieldset>
					<legend>Non-working weekdays</legend>
					<div class="day-pills">
						{#each WEEKDAY_INDEXES as day (day)}
							<label class="day-pill" class:checked={weekends.includes(day)}>
								<input
									type="checkbox"
									checked={weekends.includes(day)}
									aria-label={WEEKDAY_LABELS[day]}
									onchange={(e) => toggleWeekend(day, e.currentTarget.checked)}
								/>
								<span>{WEEKDAY_LABELS[day].slice(0, 3)}</span>
							</label>
						{/each}
					</div>
					<input type="hidden" name="weekendDays" value={formatWeekendDays(weekends)} />
				</fieldset>

				<fieldset>
					<legend>Holidays that count as non-working</legend>
					<div class="options wrap">
						<label class="option">
							<input type="hidden" name="includeNationalHolidays" value="false" />
							<input
								type="checkbox"
								name="includeNationalHolidays"
								value="true"
								checked={rule.includeNationalHolidays}
							/>
							National holidays
						</label>
						<label class="option">
							<input type="hidden" name="includeLocalHolidays" value="false" />
							<input
								type="checkbox"
								name="includeLocalHolidays"
								value="true"
								checked={rule.includeLocalHolidays}
							/>
							Local holidays
						</label>
					</div>
				</fieldset>
			</div>
		{/if}

		{#if form.error}<p class="form-error" role="alert">{form.error}</p>{/if}
		<noscript><button class="button primary" type="submit">Save pay rule</button></noscript>
	</form>
</section>
