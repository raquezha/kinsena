<script lang="ts">
	import { tick } from 'svelte';
	import { enhance } from '$app/forms';
	import { failureMessage } from '../../client/actions.ts';
	import { toasts } from '../../client/toasts.svelte.ts';
	import type { SyncCompact } from '../../domain/payday-sync-lines.ts';
	import Icon from '../icons/Icon.svelte';

	let { preview }: { preview: SyncCompact | null } = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let opened = $state(false);
	let busy = $state(false);
	let error: string | null = $state(null);
	const hasDeletes = $derived((preview?.deletes.length ?? 0) > 0);

	async function begin() {
		if (!preview) return;
		if (preview.count === 0) {
			toasts.show(`Already in sync with ${preview.paydayTitle}`);
			return;
		}
		error = null;
		opened = true;
		await tick();
		dialog?.showModal();
	}

	function summary(result: { added: number; updated: number; deleted: number }): string {
		const parts = [
			result.updated ? `${result.updated} updated` : '',
			result.deleted ? `${result.deleted} deleted` : '',
			result.added ? `${result.added} added` : ''
		].filter(Boolean);
		return `Synced ${preview?.paydayTitle ?? 'payday'}: ${parts.join(', ')}`;
	}
</script>

<div class="sync">
	<button
		type="button"
		class="button sync-button"
		disabled={!preview}
		aria-describedby={preview ? undefined : 'sync-hint'}
		onclick={() => void begin()}
	>
		<Icon name="repeat" size={16} /> Sync
	</button>
	{#if !preview}<span id="sync-hint" class="sr-only">No open payday to sync.</span>{/if}
</div>

{#if preview}
	<dialog
		bind:this={dialog}
		class="sync-dialog"
		aria-labelledby="sync-title"
		onclose={() => (opened = false)}
	>
		{#if opened}
			<form
				method="POST"
				action="?/sync"
				use:enhance={() => {
					busy = true;
					error = null;
					return async ({ result, update }) => {
						error = failureMessage(result);
						if (!error) {
							await update({ reset: false, navigate: false });
							dialog?.close();
							if (result.type === 'success' && result.data) {
								toasts.show(summary(result.data as never));
							}
						}
						busy = false;
					};
				}}
			>
				<input type="hidden" name="paydayId" value={preview.paydayId} />
				<input type="hidden" name="signature" value={preview.signature} />
				<h2 id="sync-title">{preview.title}</h2>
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
				{#if error}<p class="form-error" role="alert">{error}</p>{/if}
				<div class="buttons">
					<button type="button" class="button ghost" onclick={() => dialog?.close()}>Cancel</button>
					<button
						type="submit"
						class="button"
						class:danger={hasDeletes}
						class:primary={!hasDeletes}
						disabled={busy}
					>
						Sync
					</button>
				</div>
			</form>
		{/if}
	</dialog>
{/if}

<style>
	.sync {
		display: flex;
		align-items: center;
	}

	.sync-button {
		min-height: 2.5rem;
		padding-inline: var(--space-4);
		border-color: var(--accent);
		color: var(--accent);
	}

	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip: rect(0, 0, 0, 0);
	}

	.sync-dialog {
		width: min(92vw, 24rem);
		max-height: 86dvh;
		margin: auto;
		padding: var(--space-5);
		border: 1px solid var(--border);
		border-radius: var(--radius-lg);
		background: var(--surface-raised);
		color: var(--text);
		overflow-y: auto;
	}

	.sync-dialog::backdrop {
		background: rgb(0 0 0 / 0.6);
	}

	h2 {
		margin: 0 0 var(--space-3);
		font-size: var(--text-lg);
	}

	.rows {
		margin: 0;
		padding: var(--space-2) 0;
		list-style: none;
		border-top: 1px solid var(--border-subtle);
		border-bottom: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
	}

	.row {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-3);
		padding: 0.55rem 0;
		font-size: var(--text-sm);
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
		margin: var(--space-2) 0 0;
	}

	.buttons {
		display: flex;
		justify-content: flex-end;
		align-items: center;
		gap: var(--space-2);
		margin-top: var(--space-4);
	}
</style>
