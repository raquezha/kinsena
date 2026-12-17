<script lang="ts">
	import { enhance } from '$app/forms';
	import { invalidateAll } from '$app/navigation';
	import { failureMessage } from '../../client/actions.ts';
	import { dispatchFormAction } from '../../client/dispatch-action.ts';
	import { toasts } from '../../client/toasts.svelte.ts';
	import type { SyncCompact } from '../../domain/payday-sync-lines.ts';
	import Icon from '../icons/Icon.svelte';
	import Sheet from '../overlay/Sheet.svelte';

	let { preview }: { preview: SyncCompact | null } = $props();

	let open = $state(false);
	let busy = $state(false);
	let error: string | null = $state(null);
	const hasDeletes = $derived((preview?.rows.some((row) => row.kind === 'delete') ?? false));

	function begin() {
		if (!preview) {
			toasts.show('No open payday to update');
			return;
		}
		if (preview.count === 0) {
			toasts.show(
				preview.paydayTitle === 'open paydays'
					? 'Open paydays already match your Defaults'
					: `${preview.paydayTitle} already matches your Defaults`
			);
			return;
		}
		error = null;
		open = true;
	}
</script>

<button
	type="button"
	class="button update-button"
	disabled={!preview}
	aria-describedby={preview ? undefined : 'sync-hint'}
	onclick={begin}
>
	<Icon name="repeat" size={18} /> Update payday
</button>
{#if !preview}<span id="sync-hint" class="sr-only">No open payday to update.</span>{/if}

{#if preview}
	<Sheet {open} title={preview.title} closeHref="/defaults" onclose={() => (open = false)}>
		<form
			method="POST"
			action="?/sync"
			id="payday-update-form"
			class="stack"
			use:enhance={({ action, formData, cancel }) => {
				cancel();
				busy = true;
				error = null;
				void (async () => {
					const multi = preview.paydayTitle === 'open paydays';
					const result = await dispatchFormAction(action.pathname, action.search, formData);
					error = failureMessage(result);
					if (!error) {
						await invalidateAll();
						open = false;
						toasts.show(
							multi ? 'Updated open paydays from defaults' : 'Updated payday from defaults'
						);
					}
					busy = false;
				})();
				return async () => {};
			}}
		>
			<input type="hidden" name="signature" value={preview.signature} />
			<ul class="rows">
				{#each preview.rows as row, index (index)}
					<li class="row {row.kind}">
						<span class="name">{row.name}</span>
						<span class="change tabular">
							{row.change}
							{#if row.note}<span class="note">· {row.note}</span>{/if}
						</span>
					</li>
				{/each}
			</ul>
			{#if preview.keptLine}<p class="kept">{preview.keptLine}</p>{/if}
		</form>
		{#snippet footer()}
			{#if error}<p class="form-error" role="alert">{error}</p>{/if}
			<div class="buttons">
				<button type="button" class="button ghost" onclick={() => (open = false)}>Cancel</button>
				<button
					type="submit"
					form="payday-update-form"
					class="button"
					class:danger={hasDeletes}
					class:primary={!hasDeletes}
					disabled={busy}
				>
					Update
				</button>
			</div>
		{/snippet}
	</Sheet>
{/if}

<style>
	.update-button {
		white-space: nowrap;
		padding-inline: var(--space-4);
	}

	.update-button :global(svg) {
		flex-shrink: 0;
	}

	/* Half-width header button on phones: drop the icon so the label is never squeezed. */
	@media (max-width: 429.98px) {
		.update-button :global(svg) {
			display: none;
		}
	}

	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip: rect(0, 0, 0, 0);
	}

	.rows {
		margin: 0;
		padding: 0;
		list-style: none;
		display: flex;
		flex-direction: column;
	}

	.row {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		align-items: baseline;
		gap: var(--space-3);
		padding: 0.75rem 0;
		border-bottom: 1px solid var(--border-subtle);
		font-size: var(--text-sm);
	}

	.row:first-child {
		padding-top: 0;
	}

	.name {
		font-weight: 650;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.change {
		text-align: right;
		color: var(--text-muted);
		white-space: nowrap;
	}

	.update .change {
		color: var(--accent);
	}

	.add .change {
		color: var(--text);
	}

	.delete .name,
	.delete .change {
		color: var(--danger);
	}

	.note,
	.kept {
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 400;
	}

	.kept {
		margin: 0;
	}

	.form-error {
		margin: 0 0 var(--space-3);
	}

	.buttons {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-3);
	}
</style>
