<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';
	import { fly } from 'svelte/transition';
	import { DESTINATION_KIND_LABELS } from '../../domain/destination.ts';
	import type { Destination } from '../../domain/models.ts';
	import { attachFloating } from '../floating.ts';
	import Icon from '../icons/Icon.svelte';

	let {
		destinations,
		value = null,
		name = 'destinationId'
	}: {
		destinations: Destination[];
		value?: number | null;
		name?: string;
	} = $props();

	const uid = $props.id();
	const labelId = `${uid}-label`;

	let selected = $derived(value);
	let open = $state(false);
	let rootEl = $state<HTMLDivElement | null>(null);
	let triggerEl = $state<HTMLButtonElement | null>(null);
	let menuEl = $state<HTMLUListElement | null>(null);

	const selectedLabel = $derived.by(() => {
		if (selected === null) return 'None yet';
		const match = destinations.find((d) => d.id === selected);
		return match ? `${match.name} · ${DESTINATION_KIND_LABELS[match.kind]}` : 'None yet';
	});

	$effect(() => {
		if (!open || !triggerEl || !menuEl) return;
		return attachFloating(triggerEl, menuEl, {
			placement: 'bottom-start',
			strategy: 'fixed',
			matchWidth: true,
			gap: 4
		});
	});

	function pick(next: number | null) {
		selected = next;
		open = false;
	}

	function onWindowClick(event: MouseEvent) {
		if (!open || !rootEl) return;
		if (!rootEl.contains(event.target as Node)) open = false;
	}

	function onKeydown(event: KeyboardEvent) {
		if (!open) return;
		if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			open = false;
		}
	}
</script>

<svelte:window onclick={onWindowClick} onkeydown={onKeydown} />

<div class="field" bind:this={rootEl}>
	<span id={labelId} class="field-label">Destination</span>
	<input type="hidden" {name} value={selected ?? ''} />
	<div class="dropdown">
		<button
			bind:this={triggerEl}
			type="button"
			class="input trigger"
			class:open
			aria-labelledby={labelId}
			aria-haspopup="listbox"
			aria-expanded={open}
			onclick={() => (open = !open)}
		>
			<span class="trigger-label" class:muted={selected === null}>{selectedLabel}</span>
			<span class="trigger-chev" class:rotated={open} aria-hidden="true">
				<Icon name="chevron" size={16} />
			</span>
		</button>
		{#if open}
			<ul
				bind:this={menuEl}
				class="menu"
				role="listbox"
				aria-labelledby={labelId}
				transition:fly={{ y: -4, duration: prefersReducedMotion.current ? 0 : 140 }}
			>
				<li role="option" aria-selected={selected === null}>
					<button
						type="button"
						class="option"
						class:selected={selected === null}
						onclick={() => pick(null)}
					>
						<span>None yet</span>
						{#if selected === null}
							<span class="check" aria-hidden="true"><Icon name="check" size={16} /></span>
						{/if}
					</button>
				</li>
				{#each destinations as destination (destination.id)}
					{@const isSelected = destination.id === selected}
					<li role="option" aria-selected={isSelected}>
						<button
							type="button"
							class="option"
							class:selected={isSelected}
							onclick={() => pick(destination.id)}
						>
							<span class="opt-text">
								{destination.name} · {DESTINATION_KIND_LABELS[destination.kind]}
							</span>
							{#if isSelected}
								<span class="check" aria-hidden="true"><Icon name="check" size={16} /></span>
							{/if}
						</button>
					</li>
				{/each}
			</ul>
		{/if}
	</div>
	<small>An account to transfer to, or the biller you will pay.</small>
</div>

<style>
	.field-label {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-muted);
	}

	.dropdown {
		position: relative;
	}

	.trigger {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		text-align: left;
		cursor: pointer;
	}

	.trigger.open {
		border-color: var(--accent);
		box-shadow: 0 0 0 3px var(--accent-soft);
	}

	.trigger-label {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.trigger-label.muted {
		color: var(--text-muted);
	}

	.trigger-chev {
		flex-shrink: 0;
		display: inline-grid;
		place-items: center;
		color: var(--text-muted);
		transform: rotate(90deg);
		transition: transform var(--duration-fast) var(--ease-out);
	}

	.trigger-chev.rotated {
		transform: rotate(-90deg);
	}

	.menu {
		position: fixed;
		top: 0;
		left: 0;
		z-index: var(--z-menu);
		list-style: none;
		margin: 0;
		padding: var(--space-1);
		max-height: 16rem;
		overflow-y: auto;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-strong);
		background: var(--surface-raised);
		box-shadow: var(--shadow-float);
		display: grid;
		gap: 2px;
	}

	.option {
		width: 100%;
		min-height: 44px;
		padding: 0 var(--space-3);
		border: 0;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		text-align: left;
		font-size: var(--text-md);
		transition: background var(--duration-fast) var(--ease-out);
	}

	@media (hover: hover) {
		.option:hover {
			background: var(--tint-muted);
		}
	}

	.option.selected {
		background: var(--accent-soft);
		color: var(--accent-strong);
		font-weight: 600;
	}

	.opt-text {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.check {
		flex-shrink: 0;
		display: inline-grid;
		place-items: center;
		color: var(--accent);
	}
</style>
