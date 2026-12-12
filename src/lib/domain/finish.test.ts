import { describe, expect, it } from 'vitest';
import { computeFinishIssues } from './finish.ts';

describe('computeFinishIssues', () => {
	it('flags pending, skipped, and undone items in order', () => {
		const issues = computeFinishIssues([
			{ id: 1, name: 'Rent', decision: 'FULL', isDone: true },
			{ id: 2, name: 'Water', decision: 'PENDING', isDone: false },
			{ id: 3, name: 'Gym', decision: 'SKIPPED', isDone: false },
			{ id: 4, name: 'Internet', decision: 'MINIMUM', isDone: false }
		]);
		expect(issues).toEqual([
			{ itemId: 2, name: 'Water', kind: 'pending' },
			{ itemId: 3, name: 'Gym', kind: 'skipped' },
			{ itemId: 4, name: 'Internet', kind: 'undone' }
		]);
	});
});
