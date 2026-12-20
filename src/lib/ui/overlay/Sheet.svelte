<script lang="ts">
	import { tick, untrack, type Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import Icon from '../icons/Icon.svelte';
	import { ensureBottomSheet } from './register-bottom-sheet.ts';
	import './sheet.css';

	let {
		open,
		title,
		description,
		closeHref,
		onclose,
		children,
		footer
	}: {
		open: boolean;
		title: string;
		description?: string;
		/** Where the close button goes without JavaScript. */
		closeHref: string;
		onclose: () => void;
		children: Snippet;
		/** Pinned below the scrolling body, e.g. action buttons. */
		footer?: Snippet;
	} = $props();

	const uid = $props.id();
	/** Desktop keeps a side panel; phone/tablet use pure-web-bottom-sheet. */
	const desktop = new MediaQuery('min-width: 1100px');
	let dialog: HTMLDialogElement | undefined = $state();
	let panel: HTMLElement | undefined = $state();
	let rendered = $state(untrack(() => open));
	let ready = $state(false);
	// Server-rendered sheets start with the open attribute so they work without JavaScript.
	const serverAttributes = untrack(() => (open ? { open: true } : {}));
	/** Ignore the dialog `close` we trigger ourselves when `open` becomes false. */
	let closingFromProp = false;
	let showToken = 0;
	/** Skip re-entrant show() while already open (MediaQuery / ready flips). */
	let opened = false;
	/**
	 * pure-web-bottom-sheet can emit a collapsed snap while settling the initial
	 * snap point, which auto-closes the dialog. Ignore dismiss until settled.
	 */
	let dismissible = false;
	/** Guard against soft-keyboard open/close viewport resizes collapsing the sheet. */
	let keyboardTransitioning = false;
	let keyboardTimer: number | undefined;
	let explicitClose = false;
	let lastSnapIndex = 1;

	$effect(() => {
		// Prefetch the web component so the first open is snappy.
		if (!desktop.current) {
			void ensureBottomSheet().then(() => {
				ready = true;
			});
		}
	});

	async function show() {
		const token = ++showToken;
		dismissible = false;
		explicitClose = false;
		lastSnapIndex = 1;
		// Register first so `{#if rendered && (desktop || ready)}` mounts the dialog
		// in the same flush as `rendered = true` (avoids a tick where nothing is in the DOM).
		if (!desktop.current) {
			await ensureBottomSheet();
			if (token !== showToken) return;
			ready = true;
		}
		rendered = true;
		await tick();
		if (token !== showToken) return;
		if (!dialog) await tick();
		if (token !== showToken || !dialog) return;

		if (dialog.open) {
			closingFromProp = true;
			dialog.close();
			closingFromProp = false;
		}
		dialog.showModal();
		// Force the initial snap — scroll-driven height stays 0 if snap never lands.
		await tick();
		if (token !== showToken) return;
		const sheet = panel as HTMLElement & {
			snapToPoint?: (index: number, options?: { behavior?: ScrollBehavior }) => void;
		};
		// With [100% top, 70% initial]: 0=collapsed, 1=70%, 2=full.
		sheet?.snapToPoint?.(1, { behavior: 'instant' });
		sheet?.focus?.({ preventScroll: true });
		document.body.classList.add('scroll-locked');
		opened = true;
		// Allow swipe-dismiss only after the opening snap has settled.
		window.setTimeout(() => {
			if (token === showToken) dismissible = true;
		}, 350);
	}

	function hide() {
		showToken += 1;
		dismissible = false;
		opened = false;
		closingFromProp = true;
		dialog?.close();
		closingFromProp = false;
		document.body.classList.remove('scroll-locked');
		rendered = false;
	}

	$effect(() => {
		if (open) {
			if (!opened) void show();
		} else if (rendered) {
			hide();
		}
	});

	$effect(() => () => {
		document.body.classList.remove('scroll-locked');
		window.clearTimeout(keyboardTimer);
	});

	$effect(() => {
		if (!open || desktop.current) return;
		const vv = window.visualViewport;
		if (!vv) return;
		let lastHeight = vv.height;
		const onResize = () => {
			if (vv.height !== lastHeight) {
				keyboardTransitioning = true;
				window.clearTimeout(keyboardTimer);
				keyboardTimer = window.setTimeout(() => {
					keyboardTransitioning = false;
				}, 600);
			}
			lastHeight = vv.height;
		};
		vv.addEventListener('resize', onResize);
		return () => vv.removeEventListener('resize', onResize);
	});

	$effect(() => {
		const el = panel;
		if (!el || desktop.current) return;
		el.addEventListener('snap-position-change', onSnapChange);
		return () => el.removeEventListener('snap-position-change', onSnapChange);
	});

	function onDialogClose() {
		document.body.classList.remove('scroll-locked');
		if (closingFromProp) return;
		// Spurious collapse during open or keyboard resize — put the dialog back.
		if (open && (!dismissible || keyboardTransitioning) && !explicitClose) {
			queueMicrotask(() => {
				if (!open || !dialog || dialog.open) return;
				dialog.showModal();
				const sheet = panel as HTMLElement & {
					snapToPoint?: (index: number, options?: { behavior?: ScrollBehavior }) => void;
				};
				sheet?.snapToPoint?.(lastSnapIndex, { behavior: 'instant' });
				document.body.classList.add('scroll-locked');
			});
			return;
		}
		// Swipe-dismiss / Escape / backdrop — sync parent `open` state.
		explicitClose = false;
		opened = false;
		dismissible = false;
		if (open) onclose();
		rendered = false;
	}

	function onCancel(event: Event) {
		event.preventDefault();
		explicitClose = true;
		onclose();
	}

	function onCloseClick(event: MouseEvent) {
		event.preventDefault();
		explicitClose = true;
		dismissible = true;
		onclose();
	}

	function onBottomDialogClick(event: MouseEvent) {
		if (event.target === dialog) explicitClose = true;
	}

	function onSnapChange(event: Event) {
		const detail = (event as CustomEvent<{ sheetState?: string; snapIndex?: number }>).detail;
		if (detail?.sheetState !== 'collapsed' && typeof detail?.snapIndex === 'number') {
			lastSnapIndex = detail.snapIndex;
		}
	}
</script>

{#if rendered && (desktop.current || ready)}
	{#if desktop.current}
		<dialog
			bind:this={dialog}
			class="sheet-layer side"
			{...serverAttributes}
			aria-labelledby="{uid}-title"
			aria-describedby={description ? `${uid}-description` : undefined}
			oncancel={onCancel}
			onclose={onDialogClose}
		>
			<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
			<div class="backdrop" onclick={onclose}></div>
			<section bind:this={panel} class="panel side-panel" tabindex="-1">
				<header class="grab">
					<div class="title-row">
						<h2 id="{uid}-title">{title}</h2>
						<a class="close" href={closeHref} onclick={onCloseClick} aria-label="Close">
							<Icon name="close" size={18} />
						</a>
					</div>
					{#if description}
						<p id="{uid}-description" class="description">{description}</p>
					{/if}
				</header>
				<div class="body">
					{@render children()}
				</div>
				{#if footer}
					<div class="footer">
						{@render footer()}
					</div>
				{/if}
			</section>
		</dialog>
	{:else}
		<!-- pure-web-bottom-sheet: native CSS scroll-snap motion -->
		<bottom-sheet-dialog-manager class="sheet-host">
			<dialog
				bind:this={dialog}
				class="sheet-layer bottom"
				{...serverAttributes}
				aria-labelledby="{uid}-title"
				aria-describedby={description ? `${uid}-description` : undefined}
				onclick={onBottomDialogClick}
				oncancel={onCancel}
				onclose={onDialogClose}
			>
				<bottom-sheet
					class="kinsena-sheet"
					swipe-to-dismiss
					nested-scroll
					nested-scroll-optimization
					tabindex="-1"
					bind:this={panel}
				>
					<!-- --snap = height from viewport bottom. Larger first; top = fully expanded. -->
					<div slot="snap" style="--snap: 100%" class="top"></div>
					<div slot="snap" style="--snap: 70%" class="initial"></div>
					<div slot="header" class="sheet-header">
						<div class="title-row">
							<h2 id="{uid}-title">{title}</h2>
							<a class="close" href={closeHref} onclick={onCloseClick} aria-label="Close">
								<Icon name="close" size={18} />
							</a>
						</div>
						{#if description}
							<p id="{uid}-description" class="description">{description}</p>
						{/if}
					</div>
					{#if footer}
						<div slot="footer" class="footer">
							{@render footer()}
						</div>
					{/if}
					<div class="sheet-body">
						{@render children()}
					</div>
				</bottom-sheet>
			</dialog>
		</bottom-sheet-dialog-manager>
	{/if}
{/if}
