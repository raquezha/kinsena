import { describe, expect, it } from 'vitest';
import {
	ACTIVITY_ACTIONS,
	activityAddSummary,
	activityDecideSummary,
	activityRemoveSummary,
	activitySkipSummary,
	activityToggleDoneSummary,
	activityUpdateSummary
} from './activity.ts';

describe('activity summaries', () => {
	it('exposes exactly the seven History-feed actions', () => {
		expect([...ACTIVITY_ACTIONS]).toEqual([
			'decide',
			'skip',
			'add',
			'update',
			'remove',
			'finish',
			'toggle_done'
		]);
	});

	it('formats decide summaries for each decision', () => {
		expect(activityDecideSummary('Rent', 'FULL')).toBe('Chose full for Rent');
		expect(activityDecideSummary('Rent', 'MINIMUM')).toBe('Chose minimum for Rent');
		expect(activityDecideSummary('Rent', 'CUSTOM')).toBe('Chose custom for Rent');
		expect(activityDecideSummary('Rent', 'PENDING')).toBe('Cleared decision for Rent');
		expect(activityDecideSummary('Rent', 'SKIPPED')).toBe('Updated Rent');
	});

	it('formats decide summaries with amounts', () => {
		expect(activityDecideSummary('Rent', 'FULL', 250000, 'PHP')).toBe(
			'Chose full for Rent (₱2,500.00)'
		);
		expect(activityDecideSummary('Rent', 'MINIMUM', 50000, 'PHP')).toBe(
			'Chose minimum for Rent (₱500.00)'
		);
		expect(activityDecideSummary('Rent', 'CUSTOM', 10000, 'PHP')).toBe(
			'Chose custom for Rent (₱100.00)'
		);
		expect(activityDecideSummary('Rent', 'CUSTOM', 150000, 'PHP')).toBe(
			'Chose custom for Rent (₱1,500.00)'
		);
		expect(activityDecideSummary('Rent', 'PENDING', null, 'PHP')).toBe('Cleared decision for Rent');
	});

	it('formats add summaries with and without amount', () => {
		expect(activityAddSummary('Rent', 250000, 'PHP')).toBe('Added Rent (₱2,500.00)');
		expect(activityAddSummary('Rent', 0, 'PHP')).toBe('Added Rent');
		expect(activityAddSummary('Rent')).toBe('Added Rent');
	});

	it('formats update and remove summaries with amounts', () => {
		expect(activityUpdateSummary('Water', 60000, 'PHP', 50000)).toBe('Updated Water to ₱600.00');
		expect(activityUpdateSummary('Water', 10000, 'PHP', 60000)).toBe('Updated Water to ₱100.00');
		expect(activityUpdateSummary('Cold Water', 60000, 'PHP', 50000, 'Water')).toBe(
			'Updated Cold Water to ₱600.00 (renamed from Water)'
		);
		expect(activityUpdateSummary('Cold Water', 50000, 'PHP', 50000, 'Water')).toBe(
			'Renamed Water to Cold Water'
		);
		expect(activityUpdateSummary('Water', 50000, 'PHP')).toBe('Updated Water');
		expect(activityRemoveSummary('Water', 10000, 'PHP')).toBe('Removed Water (₱100.00)');
		expect(activityRemoveSummary('Water', 0, 'PHP')).toBe('Removed Water');
	});

	it('formats skip and toggle-done summaries', () => {
		expect(activitySkipSummary('Card', false)).toBe('Skipped Card');
		expect(activitySkipSummary('Card', true)).toBe('Moved Card to next payday');
		expect(activityToggleDoneSummary('Gas', true)).toBe('Marked Gas routed');
		expect(activityToggleDoneSummary('Gas', false)).toBe('Marked Gas not routed');
	});
});
