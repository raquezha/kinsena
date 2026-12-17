<script lang="ts">
	import { enhance } from '$app/forms';
	import { undoEnhance } from '../../client/undo.svelte.ts';
	import { openSheet } from '../../client/sheet-route.ts';
	import type { Decision } from '../../domain/decision.ts';
	import { DECISION_LABELS } from '../../domain/decision.ts';
	import type { RouteItem } from '../../domain/models.ts';
	import { attachFloating } from '../floating.ts';
	import Icon from '../icons/Icon.svelte';

	let { item }: { item: RouteItem } = $props();

	let open = $state(false);
	let rootEl = $state<HTMLDivElement | null>(null);
	let triggerEl = $state<HTMLButtonElement | null>(null);
	let popoverEl = $state<HTMLDivElement | null>(null);
	/** Ignore the opening click so the menu does not instantly close. */
	let ignoreOutsideUntil = 0;

	const actions: { decision: Decision; label: string }[] = [
		{ decision: 'FULL', label: DECISION_LABELS.FULL },
		{ decision: 'MINIMUM', label: DECISION_LABELS.MINIMUM },
		{ decision: 'CUSTOM', label: DECISION_LABELS.CUSTOM },
		{ decision: 'SKIPPED', label: DECISION_LABELS.SKIPPED }
	];

	$effect(() => {
		if (!open || !triggerEl || !popoverEl) return;
		return attachFloating(triggerEl, popoverEl, {
			placement: 'bottom-end',
			strategy: 'fixed',
			gap: 6
		});
	});

	function stopSwipe(event: Event) {
		event.stopPropagation();
	}

	function toggle(event: MouseEvent) {
		event.preventDefault();
		event.stopPropagation();
		open = !open;
		if (open) ignoreOutsideUntil = Date.now() + 50;
	}

	function close() {
		open = false;
	}

	function onWindowPointerDown(event: PointerEvent) {
		if (!open || !rootEl) return;
		if (Date.now() < ignoreOutsideUntil) return;
		if (rootEl.contains(event.target as Node)) return;
		close();
	}

	function onWindowKeyDown(event: KeyboardEvent) {
		if (event.key === 'Escape' && open) {
			event.preventDefault();
			close();
		}
	}

	function onCustomOrSkip(event: MouseEvent, decision: Decision) {
		if (decision !== 'CUSTOM' && decision !== 'SKIPPED') {
			close();
			return;
		}
		event.preventDefault();
		close();
		void openSheet(decision === 'CUSTOM' ? `custom-${item.id}` : `skip-${item.id}`);
	}
</script>

<svelte:window onpointerdown={onWindowPointerDown} onkeydown={onWindowKeyDown} />

<div class="more" class:open bind:this={rootEl}>
	<button
		bind:this={triggerEl}
		class="trigger"
		type="button"
		aria-label={`More routing actions for ${item.name}`}
		aria-haspopup="menu"
		aria-expanded={open}
		onpointerdown={stopSwipe}
		onclick={toggle}
	>
		<Icon name="more" size={14} />
	</button>
	{#if open}
		<div
			bind:this={popoverEl}
			class="popover"
			role="menu"
			aria-label={`Routing options for ${item.name}`}
		>
			{#each actions as action (action.decision)}
				<form method="POST" action="?/decide" use:enhance={undoEnhance('Decision saved')}>
					<input type="hidden" name="itemId" value={item.id} />
					<input type="hidden" name="decision" value={action.decision} />
					<button
						class="option"
						class:skip={action.decision === 'SKIPPED'}
						type="submit"
						role="menuitem"
						onclick={(event) => onCustomOrSkip(event, action.decision)}
					>
						{action.label}
					</button>
				</form>
			{/each}
		</div>
	{/if}
</div>

<style>
	.more {
		position: relative;
		flex-shrink: 0;
		z-index: 1;
	}

	.more.open {
		z-index: var(--z-menu);
	}

	.trigger {
		position: relative;
		display: grid;
		place-items: center;
		width: 1.5rem;
		height: 1.5rem;
		padding: 0;
		border-radius: 0.4375rem;
		border: 1px solid var(--border-glass);
		background: var(--tint-subtle);
		color: var(--text-muted);
	}
	.trigger::after {
		content: '';
		position: absolute;
		inset: -0.625rem;
	}

	.more.open .trigger,
	.trigger:hover {
		border-color: var(--border-glass-strong);
		color: var(--text);
		background: var(--tint-muted);
	}

	.popover {
		position: fixed;
		top: 0;
		left: 0;
		z-index: calc(var(--z-menu) + 1);
		display: grid;
		width: 8rem;
		padding: 0.35rem;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-glass-strong);
		background: var(--surface-raised);
		box-shadow: var(--shadow-float);
	}

	.popover form {
		margin: 0;
	}

	.option {
		display: block;
		width: 100%;
		padding: 0.5rem 0.625rem;
		border: 0;
		border-radius: 0.4rem;
		background: transparent;
		color: var(--text);
		font-size: 0.8125rem;
		font-weight: 600;
		text-align: left;
	}

	.option:hover,
	.option:focus-visible {
		background: var(--tint-muted);
	}

	.option.skip {
		color: var(--text-muted);
	}
</style>
