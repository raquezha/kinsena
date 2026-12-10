<script lang="ts">
	import { tick } from 'svelte';
	import { enhance } from '$app/forms';
	import { failureMessage } from '../../client/actions.ts';
	import { toasts } from '../../client/toasts.svelte.ts';
	import type { SyncLine, SyncPreview } from '../../domain/payday-sync-describe.ts';
	import Icon from '../icons/Icon.svelte';

	let { preview }: { preview: SyncPreview | null } = $props();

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

{#snippet group(title: string, lines: SyncLine[], tone: string)}
	{#if lines.length > 0}
		<section class="group {tone}">
			<h3>{title} <span class="n">({lines.length})</span></h3>
			<ul>
				{#each lines as line (line.name + line.details.join())}
					<li>
						<strong>{line.name}</strong>
						{#each line.details as detail (detail)}
							<span class="detail tabular">{detail}</span>
						{/each}
					</li>
				{/each}
			</ul>
		</section>
	{/if}
{/snippet}

<div class="sync">
	<button
		type="button"
		class="button ghost sync-button"
		disabled={!preview}
		aria-describedby={preview ? undefined : 'sync-hint'}
		onclick={() => void begin()}
	>
		<Icon name="refresh" size={16} /> Sync
	</button>
	{#if !preview}<span id="sync-hint" class="hint">No open payday to sync.</span>{/if}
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
				<h2 id="sync-title">Sync current payday?</h2>
				<p class="lead">
					Payday: <strong>{preview.paydayTitle}</strong>. Routed and hand-added items stay.
				</p>
				<div class="groups">
					{@render group('This will update', preview.updates, 'update')}
					{@render group('This will be deleted', preview.deletes, 'delete')}
					{@render group('This will be added', preview.adds, 'add')}
					{@render group('Kept, already routed', preview.kept, 'kept')}
				</div>
				<p class="note">
					Double-check. If you'd rather not sync, cancel and edit the payday by hand.
				</p>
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
						Sync {preview.count}
						{preview.count === 1 ? 'change' : 'changes'}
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
		gap: var(--space-2);
	}

	.sync-button {
		min-height: 2.25rem;
		padding-inline: var(--space-3);
		border-color: var(--border);
	}

	.hint {
		font-size: var(--text-xs);
		color: var(--text-dim);
	}

	.sync-dialog {
		width: min(92vw, 30rem);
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
		margin: 0 0 var(--space-2);
		font-size: var(--text-xl);
	}

	.lead,
	.note {
		margin: 0 0 var(--space-3);
		color: var(--text-muted);
		font-size: var(--text-sm);
		line-height: 1.45;
	}

	.note {
		color: var(--accent);
		margin-top: var(--space-3);
	}

	.groups {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.group {
		padding: var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--surface);
	}

	.group.delete {
		border-color: rgb(240 168 160 / 0.35);
	}

	h3 {
		margin: 0 0 var(--space-2);
		font-size: var(--text-sm);
		color: var(--text-muted);
	}

	.group.delete h3 {
		color: var(--danger);
	}

	.n {
		color: var(--text-dim);
		font-weight: 500;
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	li {
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
		font-size: var(--text-sm);
	}

	.detail {
		color: var(--text-muted);
		font-size: var(--text-xs);
	}

	.buttons {
		display: grid;
		grid-template-columns: auto 1fr;
		gap: var(--space-2);
		margin-top: var(--space-4);
	}
</style>
