<script lang="ts">
	import { appRefresh } from '../../client/refresh.svelte.ts';
	import Icon from '../icons/Icon.svelte';

	let { class: className = '' }: { class?: string } = $props();
</script>

<button
	type="button"
	class="button ghost refresh {className}"
	aria-label="Refresh"
	title="Refresh"
	disabled={appRefresh.busy}
	aria-busy={appRefresh.busy}
	onclick={() => void appRefresh.run()}
>
	<span class="glyph" class:spin={appRefresh.busy} aria-hidden="true">
		<Icon name="refresh" size={18} />
	</span>
</button>

<style>
	.refresh {
		width: var(--tap);
		min-width: var(--tap);
		padding: 0;
		flex: none;
	}

	.glyph {
		display: inline-flex;
		transition: transform var(--duration-base) var(--ease-out);
	}

	.glyph.spin {
		animation: spin 0.8s linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.glyph.spin {
			animation: none;
			opacity: 0.6;
		}
	}

	/* Desktop keeps pull-free reload via navigation; button is mobile-only. */
	@media (min-width: 640px) {
		.refresh {
			display: none;
		}
	}
</style>
