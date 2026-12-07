import { describe, expect, it } from 'vitest';
import {
	PULL_THRESHOLD_PX,
	canStartPull,
	pullDistance,
	pullProgress,
	shouldRefresh
} from './pull-refresh.ts';

describe('pull-refresh', () => {
	it('blocks pull when scrolled, busy, multi-touch, or a sheet is open', () => {
		expect(
			canStartPull({
				scrollY: 0,
				touches: 1,
				sheetOpen: false,
				busy: false,
				target: null
			})
		).toBe(true);
		expect(
			canStartPull({
				scrollY: 12,
				touches: 1,
				sheetOpen: false,
				busy: false,
				target: null
			})
		).toBe(false);
		expect(
			canStartPull({
				scrollY: 0,
				touches: 2,
				sheetOpen: false,
				busy: false,
				target: null
			})
		).toBe(false);
		expect(
			canStartPull({
				scrollY: 0,
				touches: 1,
				sheetOpen: true,
				busy: false,
				target: null
			})
		).toBe(false);
		expect(
			canStartPull({
				scrollY: 0,
				touches: 1,
				sheetOpen: false,
				busy: true,
				target: null
			})
		).toBe(false);
	});

	it('blocks pull on form fields and open dialogs', () => {
		const input = {
			closest(selector: string) {
				return selector.includes('input') ? this : null;
			}
		};
		expect(
			canStartPull({
				scrollY: 0,
				touches: 1,
				sheetOpen: false,
				busy: false,
				target: input
			})
		).toBe(false);

		const inside = {
			closest(selector: string) {
				return selector.includes('dialog') ? this : null;
			}
		};
		expect(
			canStartPull({
				scrollY: 0,
				touches: 1,
				sheetOpen: false,
				busy: false,
				target: inside
			})
		).toBe(false);
	});

	it('maps distance to progress and refresh threshold', () => {
		expect(pullDistance(100, 80)).toBe(0);
		expect(pullDistance(100, 140)).toBe(40);
		expect(pullDistance(100, 400)).toBe(112);
		expect(shouldRefresh(PULL_THRESHOLD_PX - 1)).toBe(false);
		expect(shouldRefresh(PULL_THRESHOLD_PX)).toBe(true);
		expect(pullProgress(0)).toBe(0);
		expect(pullProgress(PULL_THRESHOLD_PX / 2)).toBe(0.5);
		expect(pullProgress(PULL_THRESHOLD_PX * 2)).toBe(1);
	});
});
