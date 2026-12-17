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
	import GlareHover from '../motion/GlareHover.svelte';
	import './template-row.css';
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

<div class="template-row" class:paused={!active}>
	<GlareHover opacity={0.22} duration={520} />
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

	<div class="body">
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
	</div>
</div>
