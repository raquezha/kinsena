import type { ActivityAction, ActivityEvent } from '../../domain/activity.ts';
import type { IconName } from '../icons/paths.ts';

export const ACTION_ICON: Record<ActivityAction, IconName> = {
	add: 'plus',
	update: 'note',
	remove: 'trash',
	decide: 'checklist',
	skip: 'chevron',
	finish: 'salary',
	toggle_done: 'check'
};

export const ACTION_TONE: Record<ActivityAction, 'accent' | 'danger' | 'neutral'> = {
	add: 'accent',
	update: 'neutral',
	remove: 'danger',
	decide: 'neutral',
	skip: 'neutral',
	finish: 'accent',
	toggle_done: 'accent'
};

export interface DayGroup {
	key: string;
	label: string;
	items: ActivityEvent[];
}

export interface MonthGroup {
	key: string;
	label: string;
	count: number;
	days: DayGroup[];
}

export interface YearGroup {
	key: string;
	label: string;
	count: number;
	months: MonthGroup[];
}

function dayKey(ms: number): string {
	const d = new Date(ms);
	return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

function formatDayHeading(ms: number): string {
	const date = new Date(ms);
	const now = new Date();
	const todayKey = dayKey(now.getTime());
	const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
	const key = dayKey(ms);
	if (key === todayKey) return 'Today';
	if (key === dayKey(yesterday.getTime())) return 'Yesterday';
	return date.toLocaleDateString(undefined, {
		weekday: 'short',
		month: 'short',
		day: 'numeric'
	});
}

export function formatActivityTime(ms: number): string {
	return new Date(ms).toLocaleTimeString(undefined, {
		hour: 'numeric',
		minute: '2-digit'
	});
}

export function groupActivityEvents(events: ActivityEvent[]): YearGroup[] {
	const years: YearGroup[] = [];
	for (const event of events) {
		const d = new Date(event.createdAt);
		const yKey = String(d.getFullYear());
		const mKey = `${yKey}-${String(d.getMonth() + 1).padStart(2, '0')}`;
		const dKey = dayKey(event.createdAt);

		let year = years.find((y) => y.key === yKey);
		if (!year) {
			year = { key: yKey, label: yKey, count: 0, months: [] };
			years.push(year);
		}
		year.count += 1;

		let month = year.months.find((m) => m.key === mKey);
		if (!month) {
			month = {
				key: mKey,
				label: d.toLocaleDateString(undefined, { month: 'long' }),
				count: 0,
				days: []
			};
			year.months.push(month);
		}
		month.count += 1;

		let day = month.days.find((entry) => entry.key === dKey);
		if (!day) {
			day = { key: dKey, label: formatDayHeading(event.createdAt), items: [] };
			month.days.push(day);
		}
		day.items.push(event);
	}
	return years;
}
