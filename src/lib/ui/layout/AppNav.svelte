<script lang="ts">
	import { page } from '$app/state';
	import type { Payday } from '../../domain/models.ts';
	import Logo from '../brand/Logo.svelte';
	import Icon from '../icons/Icon.svelte';
	import PaydayRail from '../payday/PaydayRail.svelte';
	import { isCurrent, NAV_ITEMS } from './nav-items.ts';
	import './app-nav.css';

	let {
		version,
		paydays = [],
		collapsed = $bindable(false)
	}: {
		version: string;
		paydays?: Payday[];
		collapsed?: boolean;
	} = $props();

	// Toggle bindable state directly — context callbacks are flaky in Firefox/Zen.
	function onCollapseClick(event: MouseEvent) {
		event.preventDefault();
		event.stopPropagation();
		collapsed = !collapsed;
	}
</script>

<nav class="nav" class:collapsed data-collapsed={collapsed ? 'true' : 'false'} aria-label="Main">
	<div class="brand-row">
		<a class="brand" href="/" aria-label="Kinsena home">
			<span class="brand-mark"><Logo size={36} /></span>
			<span class="brand-name">Kinsena</span>
		</a>
		<button
			type="button"
			class="collapse-btn"
			data-testid="sidebar-toggle"
			aria-label={collapsed ? 'Open sidebar' : 'Close sidebar'}
			aria-pressed={collapsed}
			onclick={onCollapseClick}
		>
			<span class="collapse-icon" aria-hidden="true">
				<Icon name="panelLeft" size={18} stroke={1.75} />
			</span>
			<span class="collapse-tip" aria-hidden="true"
				>{collapsed ? 'Open sidebar' : 'Close sidebar'}</span
			>
		</button>
	</div>
	<ul>
		{#each NAV_ITEMS as item (item.href)}
			{@const current = isCurrent(item, page.url.pathname)}
			<li class:active-item={item.href === '/'}>
				<a href={item.href} aria-current={current ? 'page' : undefined} title={item.label}>
					<span class="icon"><Icon name={item.icon} /></span>
					<span class="label">{item.label}</span>
					<kbd class="kbd shortcut" aria-hidden="true">{item.shortcut}</kbd>
				</a>
				{#if item.href === '/'}
					<div class="paydays-nested">
						<PaydayRail {paydays} variant="nested" />
					</div>
				{/if}
			</li>
		{/each}
	</ul>
	<div class="paydays-rail">
		<PaydayRail {paydays} variant="rail" />
	</div>
	<p class="foot">
		<span class="shortcuts-row">
			<span class="hint-label">Shortcuts:</span>
			<span class="hint-item"><kbd class="kbd">n</kbd> add</span>
			<span class="hint-item"><kbd class="kbd">i</kbd> money in</span>
			<span class="hint-item"><kbd class="kbd">[</kbd> rail</span>
		</span>
		<span>Kinsena {version}</span>
	</p>
</nav>
