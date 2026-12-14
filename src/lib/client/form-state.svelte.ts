import type { SubmitFunction } from '$app/forms';
import { goto, invalidateAll } from '$app/navigation';
import { failureMessage } from './actions.ts';
import { dispatchFormAction } from './dispatch-action.ts';
import { closeSheet } from './sheet-route.ts';
import { toasts } from './toasts.svelte.ts';
import { undoStack } from './undo.svelte.ts';

interface Options {
	/** Toast shown after a successful save. */
	success?: string;
	/** Close the open sheet after success (default true). */
	close?: boolean;
	/** Reset the form DOM after success (default true). Set false for edit-in-place forms. */
	reset?: boolean;
	onsuccess?: () => void;
}

/** Busy and error state for one enhanced form, routing submissions through /api/v1/*. */
export class FormState {
	busy = $state(false);
	error: string | null = $state(null);

	enhance(options: Options = {}): SubmitFunction {
		return ({ action, formData, formElement, cancel }) => {
			cancel();
			this.busy = true;
			this.error = null;
			void (async () => {
				const result = await dispatchFormAction(action.pathname, action.search, formData);
				this.error = failureMessage(result);
				if (!this.error) {
					if (result.type === 'redirect') {
						await goto(result.location, { invalidateAll: true });
					} else {
						if (options.reset !== false) formElement.reset();
						await invalidateAll();
					}
					if (options.close !== false) closeSheet();
					if (options.success) {
						const undo = result.type === 'success' ? result.data?.undo : undefined;
						if (undo) undoStack.push(undo, options.success);
						else toasts.show(options.success);
					}
					options.onsuccess?.();
				}
				this.busy = false;
			})();
			return async () => {};
		};
	}
}
