import { afterEach, describe, expect, it, vi } from 'vitest';
import { toasts } from './toasts.svelte.ts';

afterEach(() => {
	for (const toast of toasts.items) toasts.dismiss(toast.id);
	vi.useRealTimers();
});

describe('toast timing', () => {
	it('keeps undo longer and pauses while in use', () => {
		vi.useFakeTimers();
		const id = toasts.show('Changed', { action: { label: 'Undo', run: () => {} } });
		vi.advanceTimersByTime(5_000);
		expect(toasts.items.some((toast) => toast.id === id)).toBe(true);
		toasts.pause(id);
		vi.advanceTimersByTime(30_000);
		expect(toasts.items.some((toast) => toast.id === id)).toBe(true);
		toasts.resume(id);
		vi.advanceTimersByTime(15_000);
		expect(toasts.items.some((toast) => toast.id === id)).toBe(false);
	});
});
