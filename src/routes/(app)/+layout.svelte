<script lang="ts">
	import { goto, invalidateAll } from '$app/navigation';
	import { syncClientId } from '#lib/client/api.ts';
	import { currentSheet, openSheet } from '#lib/client/sheet-route.ts';
	import { sidebarCollapsedCookie } from '#lib/client/sidebar.ts';
	import { shortcutFor } from '#lib/client/shortcuts.ts';
	import { undoStack } from '#lib/client/undo.svelte.ts';
	import AppNav from '#lib/ui/layout/AppNav.svelte';
	import PullToRefresh from '#lib/ui/layout/PullToRefresh.svelte';
	import Toaster from '#lib/ui/layout/Toaster.svelte';
	import type { LayoutProps } from './$types';

	let { children, data }: LayoutProps = $props();
	// Seed from SSR cookie so first paint matches (cookie updates keep later loads aligned).
	// svelte-ignore state_referenced_locally
	let sidebarCollapsed = $state(data.sidebarCollapsed);
	let syncStatus = $state<'connecting' | 'connected' | 'disconnected'>('connecting');

	$effect(() => {
		document.cookie = sidebarCollapsedCookie(sidebarCollapsed);
	});

	$effect(() => {
		let events: EventSource | undefined;
		let refresh: ReturnType<typeof setTimeout> | undefined;
		let disconnectNotice: ReturnType<typeof setTimeout> | undefined;
		let pending = false;
		const scheduleRefresh = () => {
			pending = true;
			clearTimeout(refresh);
			refresh = setTimeout(() => {
				if (document.hidden || currentSheet() !== null) return;
				pending = false;
				void invalidateAll();
			}, 500);
		};
		const connect = () => {
			if (document.hidden || !navigator.onLine || events) return;
			syncStatus = 'connecting';
			events = new EventSource(`/api/v1/sync/events?client=${encodeURIComponent(syncClientId())}`);
			events.addEventListener('open', () => {
				clearTimeout(disconnectNotice);
				disconnectNotice = undefined;
				syncStatus = 'connected';
				scheduleRefresh();
			});
			events.addEventListener('error', () => {
				disconnectNotice ??= setTimeout(() => {
					disconnectNotice = undefined;
					syncStatus = 'disconnected';
				}, 1_500);
			});
			events.addEventListener('changed', scheduleRefresh);
		};
		const disconnect = () => {
			clearTimeout(disconnectNotice);
			disconnectNotice = undefined;
			events?.close();
			events = undefined;
		};
		const onVisibilityChange = () => {
			if (document.hidden) disconnect();
			else {
				connect();
				scheduleRefresh();
			}
		};
		const onOffline = () => {
			disconnect();
			syncStatus = 'disconnected';
		};
		const onOnline = () => {
			connect();
			scheduleRefresh();
		};
		if (navigator.onLine) connect();
		else syncStatus = 'disconnected';
		window.addEventListener('offline', onOffline);
		window.addEventListener('online', onOnline);
		document.addEventListener('visibilitychange', onVisibilityChange);
		const pendingCheck = setInterval(() => {
			if (pending && !document.hidden && currentSheet() === null) scheduleRefresh();
		}, 1_000);
		const fallback = setInterval(() => {
			if (!document.hidden) scheduleRefresh();
		}, 60_000);
		return () => {
			clearTimeout(refresh);
			clearInterval(pendingCheck);
			clearInterval(fallback);
			window.removeEventListener('offline', onOffline);
			window.removeEventListener('online', onOnline);
			document.removeEventListener('visibilitychange', onVisibilityChange);
			disconnect();
		};
	});

	function toggleSidebar() {
		sidebarCollapsed = !sidebarCollapsed;
	}

	function onKeydown(event: KeyboardEvent) {
		const target = event.target as HTMLElement;
		const typing =
			target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
		if (
			!typing &&
			(event.metaKey || event.ctrlKey) &&
			event.key.toLowerCase() === 'z' &&
			!event.shiftKey
		) {
			event.preventDefault();
			void undoStack.undo();
			return;
		}
		if (!typing && event.key === '[' && !event.metaKey && !event.ctrlKey && !event.altKey) {
			event.preventDefault();
			toggleSidebar();
			return;
		}
		if (!typing && (event.metaKey || event.ctrlKey) && event.key === '\\') {
			event.preventDefault();
			toggleSidebar();
			return;
		}
		const shortcut = shortcutFor({
			key: event.key,
			metaKey: event.metaKey,
			ctrlKey: event.ctrlKey,
			altKey: event.altKey,
			targetTag: target.tagName,
			targetEditable: target.isContentEditable,
			dialogOpen: document.querySelector('dialog[open]') !== null
		});
		if (shortcut.kind === 'navigate') void goto(shortcut.href);
		if (shortcut.kind === 'sheet' && location.pathname === '/') void openSheet(shortcut.name);
	}
</script>

<svelte:window onkeydown={onKeydown} />

<div class="shell" class:sidebar-collapsed={sidebarCollapsed}>
	<AppNav version={data.version} paydays={data.openPaydays} bind:collapsed={sidebarCollapsed} />
	<main class="content">
		<p class="sync-status" aria-live="polite">
			{syncStatus === 'connected'
				? 'Live sync connected'
				: syncStatus === 'connecting'
					? 'Connecting live sync...'
					: 'Live sync disconnected; updates may be delayed'}
		</p>
		<PullToRefresh>
			{@render children()}
		</PullToRefresh>
	</main>
	<Toaster />
</div>

<style>
	.shell {
		min-height: 100dvh;
	}

	.sync-status {
		margin-bottom: var(--space-3);
		color: var(--text-dim);
		font-size: var(--text-xs);
	}

	.content {
		view-transition-name: page;
		width: 100%;
		max-width: var(--content-max);
		margin: 0 auto;
		padding: calc(var(--safe-top) + var(--space-8)) var(--space-6)
			calc(var(--nav-height) + var(--safe-bottom) + var(--nav-dock-inset) + 6rem);
	}

	@media (min-width: 640px) {
		.content {
			padding: var(--space-10);
			padding-left: calc(var(--rail-width) + var(--space-10));
			transition:
				padding-left var(--duration-collapse) var(--ease-collapse),
				max-width var(--duration-collapse) var(--ease-collapse);
		}
	}

	@media (min-width: 1100px) {
		.content {
			max-width: calc(var(--content-max) + var(--sidebar-width));
			padding-left: calc(var(--sidebar-width) + var(--space-12));
			padding-right: var(--space-12);
			padding-top: var(--space-12);
			padding-bottom: var(--space-16);
		}

		.shell.sidebar-collapsed .content {
			max-width: calc(var(--content-max) + var(--rail-width));
			padding-left: calc(var(--rail-width) + var(--space-10));
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.content {
			transition: none;
		}
	}
</style>
