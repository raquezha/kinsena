<script lang="ts">
	import { enhance } from '$app/forms';
	import { invalidateAll } from '$app/navigation';
	import { dispatchFormAction } from '../../client/dispatch-action.ts';
	import { openSheet, sheetHref } from '../../client/sheet-route.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import type { ResolvedBrandIcon } from '../../domain/brand-icon.ts';
	import type { Destination, TemplateItem } from '../../domain/models.ts';
	import { getRecurringIcon } from '../../domain/recurring-icon.ts';
	import type { IconName } from '../icons/paths.ts';
	import Icon from '../icons/Icon.svelte';
	import BrandMark from './BrandMark.svelte';
	import InstallmentProgress from './InstallmentProgress.svelte';
	import { templateAmountParts, templateScheduleLabel } from './template-labels.ts';
	import { templateInstallmentProgress } from '../../domain/installment-progress.ts';
	import { localIsoDate } from '../../domain/dates.ts';

	let {
		template,
		currency,
		destinations
	}: {
		template: TemplateItem & { resolvedBrandIcon?: ResolvedBrandIcon | null };
		currency: CurrencyCode;
		destinations: Destination[];
	} = $props();

	const destination = $derived(destinations.find((entry) => entry.id === template.destinationId));
	const sheet = $derived(`saved-${template.id}`);
	const icon = $derived(getRecurringIcon(template.name, destination?.kind, template.icon));
	const brandIcon = $derived(template.resolvedBrandIcon ?? null);
	const amount = $derived(templateAmountParts(template, currency));
	const scheduleLabel = $derived(templateScheduleLabel(template));

	const progress = $derived(templateInstallmentProgress(template, localIsoDate(new Date())));

	/** Optimistic override until the server refresh lands. */
	let pendingActive: boolean | null = $state(null);
	const active = $derived(pendingActive ?? template.isActive);

	function openEditor(event: MouseEvent) {
		event.preventDefault();
		void openSheet(sheet);
	}
</script>

<div class="card" class:paused={!active}>
	<div class="top">
		<a
			class="identity"
			href={sheetHref(sheet)}
			data-sveltekit-noscroll
			onclick={openEditor}
			aria-label={`Edit ${template.name}`}
		>
			<span class="glyph" class:brand={Boolean(brandIcon)} aria-hidden="true">
				{#if brandIcon}
					<BrandMark {brandIcon} size={14} />
				{:else}
					<Icon name={icon as IconName} size={16} />
				{/if}
			</span>
			<span class="name">{template.name}</span>
		</a>
		<form
			class="toggle-form"
			method="POST"
			action="?/toggleActive"
			use:enhance={({ action, formData, cancel }) => {
				cancel();
				const next = !active;
				pendingActive = next;
				void (async () => {
					const result = await dispatchFormAction(action.pathname, action.search, formData);
					if (result.type === 'success') {
						await invalidateAll();
					}
					pendingActive = null;
				})();
				return async () => {};
			}}
		>
			<input type="hidden" name="templateId" value={template.id} />
			<button
				type="submit"
				class="toggle"
				class:on={active}
				role="switch"
				aria-checked={active}
				aria-label={active ? `Pause ${template.name}` : `Activate ${template.name}`}
				onclick={(event) => event.stopPropagation()}
				onkeydown={(event) => event.stopPropagation()}
			>
				<span class="thumb"></span>
			</button>
		</form>
	</div>

	<a
		class="body"
		href={sheetHref(sheet)}
		data-sveltekit-noscroll
		onclick={openEditor}
		aria-label={`Edit ${template.name} details`}
	>
		<p class="schedule">{scheduleLabel}</p>
		{#if progress}
			<InstallmentProgress {progress} {currency} label={template.name} compact />
		{/if}
		<div class="divider" aria-hidden="true"></div>
		<div class="bottom">
			{#if destination}
				<span class="pill">
					<span class="arrow" aria-hidden="true">→</span>
					<span class="dest">{destination.name}</span>
				</span>
			{:else}
				<span class="dest-empty">Unassigned</span>
			{/if}
			<span class="amount tabular">
				<span class="amt-primary">{amount.primary}</span>
				{#if amount.secondary}
					<span class="amt-sub">{amount.secondary}</span>
				{/if}
			</span>
		</div>
	</a>
</div>

<style>
	.card {
		position: relative;
		display: flex;
		flex-direction: column;
		height: 100%;
		min-width: 0;
		overflow: hidden;
		padding: 0.875rem 1rem;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--surface);
		transition:
			border-color var(--duration-fast) var(--ease-out),
			opacity var(--duration-fast) var(--ease-out);
	}

	.card:hover {
		border-color: var(--border);
	}
	.card.paused {
		opacity: 0.5;
	}
	.top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
	}
	.identity,
	.body {
		display: flex;
		min-width: 0;
		color: inherit;
		text-decoration: none;
	}
	.identity {
		align-items: center;
		gap: 10px;
	}
	.body {
		flex-direction: column;
		flex: 1;
	}

	.glyph.brand {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 1.5rem;
		height: 1.5rem;
		border-radius: 0.375rem;
		background: var(--tint-muted);
		border: 1px solid var(--border-glass);
		overflow: hidden;
		padding: 0.125rem;
	}

	.glyph {
		flex-shrink: 0;
		color: var(--accent);
	}

	.card.paused .glyph {
		color: rgb(255 255 255 / 0.4);
	}

	.name {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-size: 0.9375rem;
		font-weight: 600;
		color: var(--text);
	}

	.schedule {
		margin: 0.25rem 0 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-size: var(--text-xs);
		color: rgb(255 255 255 / 0.5);
	}

	.divider {
		margin: 0.625rem 0;
		border-top: 1px solid var(--border-glass);
	}

	.bottom {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		min-width: 0;
	}
	.dest-empty {
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 500;
	}
	.pill {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		flex: 0 1 auto;
		max-width: 55%;
		min-width: 0;
		padding: 4px 10px;
		border-radius: 999px;
		background: var(--accent-soft);
		color: color-mix(in srgb, var(--accent) 90%, transparent);
		font-size: var(--text-xs);
		font-weight: 500;
	}
	.card.paused .pill {
		background: var(--tint-muted);
		color: var(--text-dim);
	}
	.arrow {
		flex-shrink: 0;
	}
	.dest {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.amount {
		display: grid;
		justify-items: end;
		flex-shrink: 0;
		margin-left: auto;
		text-align: right;
	}
	.amt-primary {
		font-size: var(--text-sm);
		font-weight: 650;
		color: var(--text);
		white-space: nowrap;
	}
	.amt-sub {
		font-size: var(--text-xs);
		font-weight: 500;
		color: var(--text-dim);
		white-space: nowrap;
	}

	.toggle-form {
		display: flex;
		align-items: center;
		flex-shrink: 0;
		margin: 0;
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
		background: var(--tint-strong);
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
</style>
