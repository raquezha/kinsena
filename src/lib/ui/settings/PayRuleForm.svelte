<script lang="ts">
	import { enhance } from '$app/forms';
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
	let weekendDraft: WeekdayIndex[] | undefined = $state();
	let shiftOnNonWorkingDraft: boolean | undefined = $state();
	const weekends = $derived(weekendDraft ?? rule.weekendDays);
	const shiftOnNonWorking = $derived(shiftOnNonWorkingDraft ?? rule.shiftOnNonWorking);

	const SHIFT_LABELS = {
		PREVIOUS: 'Previous working day',
		NEXT: 'Next working day'
	} as const;

	function toggleWeekend(day: WeekdayIndex, checked: boolean) {
		const current = weekendDraft ?? [...rule.weekendDays];
		weekendDraft = checked
			? [...new Set([...current, day])].sort((left, right) => left - right)
			: current.filter((entry) => entry !== day);
	}
</script>

<section class="card">
	<h2>Pay rule</h2>
	<p class="hint">
		Salary is scheduled on these days of each month. If a month is shorter than a pay day, the last
		day is used.
		{#if shiftOnNonWorking}
			When that day is non-working, the date shifts to the {SHIFT_LABELS[rule.shift].toLowerCase()}.
		{:else}
			Non-working day shifting is disabled; paydays land strictly on scheduled dates.
		{/if}
	</p>
	<p class="calendar-link">
		<a href="/calendar">View the full-year pay calendar</a>
	</p>
	<form
		method="POST"
		action="?/payRule"
		class="stack"
		use:enhance={form.enhance({ close: false, success: 'Pay rule saved' })}
	>
		<label class="field">
			<span>Pay days of the month</span>
			<input class="input" name="daysOfMonth" value={formatDaysOfMonth(rule.daysOfMonth)} />
			<span class="help">Two days, for example 15, 30.</span>
		</label>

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
				onclick={() => (shiftOnNonWorkingDraft = !shiftOnNonWorking)}
			>
				<span class="thumb" aria-hidden="true"></span>
			</button>
			<input type="hidden" name="shiftOnNonWorking" value={shiftOnNonWorking ? 'true' : 'false'} />
		</div>

		{#if shiftOnNonWorking}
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
				<div class="options wrap">
					{#each WEEKDAY_INDEXES as day (day)}
						<label class="option">
							<input
								type="checkbox"
								checked={weekends.includes(day)}
								onchange={(e) => toggleWeekend(day, e.currentTarget.checked)}
							/>
							{WEEKDAY_LABELS[day]}
						</label>
					{/each}
				</div>
				<input type="hidden" name="weekendDays" value={formatWeekendDays(weekends)} />
			</fieldset>

			<fieldset>
				<legend>Holidays that count as non-working</legend>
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
			</fieldset>
		{:else}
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
				Paydays will honor scheduled dates only (e.g. {formatDaysOfMonth(rule.daysOfMonth)}) without
				shifting for weekends or holidays.
			</p>
		{/if}

		{#if form.error}<p class="form-error" role="alert">{form.error}</p>{/if}
		<button class="button primary" type="submit" disabled={form.busy}>Save pay rule</button>
	</form>
</section>

<style>
	h2 {
		font-size: 1.45rem;
		margin-bottom: var(--space-3);
	}

	.hint,
	.calendar-link {
		color: var(--text-muted);
		font-size: var(--text-sm);
	}

	.help {
		color: var(--text-dim);
		font-size: var(--text-xs);
		margin-top: var(--space-1);
	}

	.hint {
		margin-bottom: var(--space-3);
		line-height: 1.55;
	}

	.calendar-link {
		margin-bottom: var(--space-4);
	}

	fieldset {
		border: 0;
		padding: 0;
		min-width: 0;
	}

	legend {
		font-weight: 600;
		margin-bottom: var(--space-2);
	}

	.options {
		display: grid;
		gap: var(--space-2);
	}

	.options.wrap {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
	}

	.option {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-height: var(--tap);
	}

	.toggle-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		padding: var(--space-3) 0;
		border-top: 1px solid var(--border-subtle);
		border-bottom: 1px solid var(--border-subtle);
	}

	.toggle-text {
		display: grid;
		gap: var(--space-1);
	}

	.toggle-title {
		font-weight: 600;
		font-size: var(--text-sm);
		color: var(--text);
	}

	.toggle {
		position: relative;
		display: inline-flex;
		align-items: center;
		flex-shrink: 0;
		width: 2.25rem;
		height: 1.25rem;
		padding: 0;
		border: 0;
		border-radius: 999px;
		background: rgb(255 255 255 / 0.1);
		cursor: pointer;
		transition: background-color var(--duration-fast) var(--ease-out);
	}

	.toggle.on {
		background: var(--accent);
	}

	.thumb {
		display: block;
		width: 0.875rem;
		height: 0.875rem;
		border-radius: 999px;
		background: rgb(255 255 255 / 0.5);
		transform: translateX(0.2rem);
		transition:
			transform var(--duration-fast) var(--ease-out),
			background-color var(--duration-fast) var(--ease-out);
	}

	.toggle.on .thumb {
		background: var(--surface);
		transform: translateX(1.15rem);
	}

	.disabled-hint {
		margin: 0;
		color: var(--text-muted);
		font-size: var(--text-sm);
		line-height: 1.5;
	}
</style>
