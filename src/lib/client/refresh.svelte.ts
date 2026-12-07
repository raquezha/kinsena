import { refreshAll } from '$app/navigation';
import { toasts } from './toasts.svelte.ts';

/** Shared busy flag so pull-to-refresh and the header button stay in sync. */
class AppRefresh {
	busy = $state(false);

	async run(options: { quiet?: boolean } = {}): Promise<void> {
		if (this.busy) return;
		this.busy = true;
		try {
			await refreshAll();
			if (!options.quiet) toasts.show('Updated');
		} catch {
			toasts.error('Could not refresh');
		} finally {
			this.busy = false;
		}
	}
}

export const appRefresh = new AppRefresh();
