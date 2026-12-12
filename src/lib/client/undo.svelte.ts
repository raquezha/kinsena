import type { SubmitFunction } from '$app/forms';
import { invalidateAll } from '$app/navigation';
import { failureMessage, postAction } from './actions.ts';
import { dispatchFormAction } from './dispatch-action.ts';
import { toasts } from './toasts.svelte.ts';

/** One undo stack for this browser session. */
class UndoStack {
	#entries: unknown[] = $state([]);
	#pending: Promise<unknown> = Promise.resolve();

	get canUndo(): boolean {
		return this.#entries.length > 0;
	}

	/** Ensure an in-flight mutation finishes pushing its undo entry before Ctrl+Z runs. */
	track<T>(promise: Promise<T>): Promise<T> {
		const next = this.#pending.then(
			() => promise,
			() => promise
		);
		this.#pending = next.catch(() => {});
		return next;
	}

	push(payload: unknown, message: string): void {
		if (payload === undefined || payload === null) return;
		this.#entries = [...this.#entries, payload];
		toasts.show(message, { action: { label: 'Undo', run: () => this.undo() } });
	}

	async undo(): Promise<void> {
		await this.#pending;
		const payload = this.#entries.at(-1);
		if (payload === undefined) return;
		this.#entries = this.#entries.slice(0, -1);
		const error = failureMessage(await postAction('/?/undo', { payload: JSON.stringify(payload) }));
		if (error) toasts.error(error);
		await invalidateAll();
	}
}

export const undoStack = new UndoStack();

/** use:enhance that dispatches through /api/v1/* and shows feedback toast. */
export function undoEnhance(message: string): SubmitFunction {
	return ({ action, formData, cancel }) => {
		cancel();
		void (async () => {
			const result = await dispatchFormAction(action.pathname, action.search, formData);
			const error = failureMessage(result);
			if (error) {
				toasts.error(error);
				return;
			}
			await invalidateAll();
			const undo = result.type === 'success' ? result.data?.undo : undefined;
			if (undo) undoStack.push(undo, message);
			else toasts.show(message);
		})();
		return async () => {};
	};
}
