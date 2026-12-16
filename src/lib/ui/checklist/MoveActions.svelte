<script lang="ts">
	let {
		name,
		index,
		count,
		saving,
		onmove
	}: {
		name: string;
		index: number;
		count: number;
		saving: boolean;
		onmove: (direction: number) => void;
	} = $props();
</script>

<div class="move-actions" role="group" aria-label="Reorder {name}">
	<button type="button" aria-disabled={saving || index === 0} onclick={() => onmove(-1)}
		>Move up</button
	>
	<button type="button" aria-disabled={saving || index === count - 1} onclick={() => onmove(1)}
		>Move down</button
	>
</div>

<style>
	.move-actions {
		display: flex;
		gap: var(--space-2);
		padding: var(--space-1) var(--space-2);
	}
	button {
		min-height: 36px;
		border: 0;
		background: transparent;
		color: var(--text-muted);
		font-size: var(--text-xs);
	}
	button[aria-disabled='true'] {
		opacity: 0.45;
	}
</style>
