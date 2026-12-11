import { refreshAll } from '$app/navigation';
import { toasts } from './toasts.svelte.ts';

/** Shared busy and completion state so pull-to-refresh and the header button stay in sync. */
class AppRefresh {
	busy = $state(false);
	justUpdated = $state(false);
	#doneTimer: ReturnType<typeof setTimeout> | null = null;

	async run(options: { quiet?: boolean } = {}): Promise<void> {
		if (this.busy) return;
		if (this.#doneTimer) {
			clearTimeout(this.#doneTimer);
			this.#doneTimer = null;
		}
		this.justUpdated = false;
		this.busy = true;
		try {
			await refreshAll();
			this.justUpdated = true;
			this.#doneTimer = setTimeout(() => {
				this.justUpdated = false;
				this.#doneTimer = null;
			}, 1400);
			if (!options.quiet) toasts.show('Updated');
		} catch {
			toasts.error('Could not refresh');
		} finally {
			this.busy = false;
		}
	}
}

export const appRefresh = new AppRefresh();
