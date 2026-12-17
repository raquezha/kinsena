/** Register pure-web-bottom-sheet custom elements once (browser only). */
let ready: Promise<void> | null = null;

export function ensureBottomSheet(): Promise<void> {
	if (typeof window === 'undefined') return Promise.resolve();
	if (customElements.get('bottom-sheet') && customElements.get('bottom-sheet-dialog-manager')) {
		return Promise.resolve();
	}
	ready ??= import('pure-web-bottom-sheet')
		.then(({ BottomSheet, BottomSheetDialogManager }) => {
			// Idempotent — HMR / double-import must not throw NotSupportedError.
			if (!customElements.get('bottom-sheet')) {
				customElements.define('bottom-sheet', BottomSheet);
			}
			if (!customElements.get('bottom-sheet-dialog-manager')) {
				customElements.define('bottom-sheet-dialog-manager', BottomSheetDialogManager);
			}
		})
		.catch((err) => {
			ready = null;
			// Already defined by a previous module instance (Vite HMR).
			if (customElements.get('bottom-sheet') && customElements.get('bottom-sheet-dialog-manager')) {
				return;
			}
			throw err;
		});
	return ready;
}
