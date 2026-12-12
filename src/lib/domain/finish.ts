/** Items that still need a look before a payday can be finished cleanly. */
export type FinishIssueKind = 'pending' | 'undone' | 'skipped';

export interface FinishIssue {
	itemId: number;
	name: string;
	kind: FinishIssueKind;
}

export function computeFinishIssues(
	items: readonly { id: number; name: string; decision: string; isDone: boolean }[]
): FinishIssue[] {
	const issues: FinishIssue[] = [];
	for (const item of items) {
		if (item.decision === 'PENDING') {
			issues.push({ itemId: item.id, name: item.name, kind: 'pending' });
		} else if (item.decision === 'SKIPPED') {
			issues.push({ itemId: item.id, name: item.name, kind: 'skipped' });
		} else if (!item.isDone) {
			issues.push({ itemId: item.id, name: item.name, kind: 'undone' });
		}
	}
	return issues;
}
