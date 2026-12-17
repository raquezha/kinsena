<script lang="ts">
	import { enhance, type SubmitFunction } from '$app/forms';
	import { dragHandle } from 'svelte-dnd-action';
	import './checklist-item-card.css';
	import { copyText } from '../../client/clipboard.ts';
	import { sheetHref } from '../../client/sheet-route.ts';
	import { toasts } from '../../client/toasts.svelte.ts';
	import type { ResolvedBrandIcon } from '../../domain/brand-icon.ts';
	import type { CurrencyCode } from '../../domain/currency.ts';
	import { isRoutedDecision } from '../../domain/decision.ts';
	import type { Destination, RouteItem } from '../../domain/models.ts';
	import { formatMoney } from '../../domain/money.ts';
	import { getRecurringIcon } from '../../domain/recurring-icon.ts';
	import { formatRouteVariance, resolveCardAmount } from '../../domain/variance.ts';
	import type { IconName } from '../icons/paths.ts';
	import Icon from '../icons/Icon.svelte';
	import BrandMark from '../defaults/BrandMark.svelte';
	import { formatShortDate } from './dates.ts';
	import RouteMoreMenu from './RouteMoreMenu.svelte';

	let {
		item,
		currency,
		destination,
		installment = null,
		routing,
		showHandle = false,
		sheet,
		ontoggle,
		onOpen
	}: {
		item: RouteItem & { resolvedBrandIcon?: ResolvedBrandIcon | null };
		currency: CurrencyCode;
		destination: (Destination & { brandIcon?: ResolvedBrandIcon | null }) | null;
		installment?: string | null;
		routing: boolean;
		showHandle?: boolean;
		sheet: string;
		ontoggle: SubmitFunction;
		onOpen: (event: MouseEvent) => void;
	} = $props();

	const brandIcon = $derived(item.resolvedBrandIcon ?? null);
	const categoryIcon = $derived(getRecurringIcon(item.name, destination?.kind, item.icon));
	const amount = $derived(resolveCardAmount(item));
	const metaLabel = $derived.by(() => {
		const parts: string[] = [];
		if (item.dueDate) parts.push(`Due ${formatShortDate(item.dueDate)}`);
		if (installment) parts.push(installment);
		if (item.isDone) parts.push('Paid');
		return parts.join(' · ');
	});
	const pillColor = $derived(destination?.brandIcon?.color ?? null);
	const showMore = $derived(routing && !item.isDone);
	const variance = $derived(formatRouteVariance(item, currency));
	const amountLabel = $derived(amount === null ? null : formatMoney(amount, currency));

	function stopSwipe(event: Event) {
		event.stopPropagation();
	}

	async function copyAmount(event: MouseEvent) {
		event.stopPropagation();
		event.preventDefault();
		if (!amountLabel) return;
		if (await copyText(amountLabel)) toasts.show('Copied');
		else toasts.error('Could not copy');
	}
</script>

<div class="checklist-item">
	<div class="top">
		{#if showHandle}
			<div class="grip" use:dragHandle aria-label={`Reorder ${item.name}`}>
				<Icon name="grip" size={16} />
			</div>
		{/if}
		<a
			class="identity"
			href={sheetHref(sheet)}
			onclick={onOpen}
			data-sveltekit-noscroll
			aria-label={`Edit ${item.name}`}
		>
			<span class="glyph" class:brand={Boolean(brandIcon)} aria-hidden="true">
				{#if brandIcon}
					<BrandMark {brandIcon} size={14} />
				{:else}
					<Icon name={categoryIcon as IconName} size={16} />
				{/if}
			</span>
			<span class="text">
				<span class="name">{item.name}</span>
				{#if metaLabel}<span class="meta">{metaLabel}</span>{/if}
			</span>
		</a>
		{#if routing}
			<div class="actions">
				<form method="POST" action="?/toggle" use:enhance={ontoggle}>
					<input type="hidden" name="itemId" value={item.id} />
					<button
						class="check"
						type="submit"
						aria-pressed={item.isDone}
						aria-label={item.isDone
							? `Mark ${item.name} not routed`
							: isRoutedDecision(item.decision)
								? `Mark ${item.name} routed`
								: `Pay full and Mark ${item.name} routed`}
						onpointerdown={(event) => event.stopPropagation()}
						onclick={(event) => event.stopPropagation()}
					>
						{#if item.isDone}<Icon name="check" size={14} stroke={2.6} />{/if}
					</button>
				</form>
				{#if showMore}
					<RouteMoreMenu {item} />
				{/if}
			</div>
		{/if}
	</div>

	<div class="body">
		<div class="bottom">
			{#if destination}
				<span
					class="pill"
					style:color={pillColor ?? undefined}
					style:background={pillColor
						? `color-mix(in srgb, ${pillColor} 14%, transparent)`
						: undefined}
				>
					<span class="arrow" aria-hidden="true">→</span>
					<span class="dest">{destination.name}</span>
				</span>
			{:else}
				<span class="dest-empty">Unassigned</span>
			{/if}
			{#if amount !== null && amountLabel}
				<span class="amount-stack">
					<button
						type="button"
						class="amount tabular"
						title="Copy amount"
						aria-label={`Copy ${amountLabel}`}
						onpointerdown={stopSwipe}
						onclick={copyAmount}
					>
						{amountLabel}
					</button>
					{#if variance}<span class="variance tabular">{variance}</span>{/if}
				</span>
			{:else}
				<span class="amount missing">Set amount</span>
			{/if}
		</div>
	</div>
</div>
