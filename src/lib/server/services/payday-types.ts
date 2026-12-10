import type { ActivityEvent } from '../../domain/activity.ts';
import type { PaydayIncome } from '../../domain/income.ts';
import type { Payday } from '../../domain/models.ts';
import type { PaydayView } from '../../domain/summary.ts';
import type { SyncPreview } from '../../domain/payday-sync-describe.ts';
import type { SyncResult } from './payday-sync.ts';
import type { ApplyMissingResult } from './template-apply.ts';

export interface NewOtherPayday {
	title: string;
	date: string;
	salary: string;
}

export interface NewIncome {
	amount: string;
	/** One of INCOME_SOURCES; validated by the service. */
	source: string;
	note?: string | null;
}

export interface History {
	paydays: PaydayView[];
	reopenableId: number | null;
	activity: ActivityEvent[];
}

export interface PaydayService {
	ensureUpcoming(): void;
	listOpen(): Payday[];
	view(paydayId: number): PaydayView;
	/** The payday the home screen should show, honouring a requested id. */
	active(preferredId?: number | null): PaydayView | null;
	createOther(input: NewOtherPayday): number;
	setExpected(paydayId: number, salary: string): void;
	/** Money-in entries on a payday, oldest first. */
	incomes(paydayId: number): PaydayIncome[];
	/** Record money that arrived. Any entry makes the payday received (routing on). */
	addIncome(paydayId: number, input: NewIncome): number;
	/** Delete one entry; removing the last one returns the payday to Upcoming. */
	removeIncome(incomeId: number): PaydayIncome;
	setPayDate(paydayId: number, payDate: string): void;
	setTitle(paydayId: number, title: string): void;
	setNote(paydayId: number, note: string): void;
	/** Shortcut: add a Salary entry (blank uses the expected salary). */
	receive(paydayId: number, salary: string): number;
	close(paydayId: number): void;
	reopen(paydayId: number): void;
	history(): History;
	/** The next already-open payday after this one, if any. */
	findNext(paydayId: number): Payday | null;
	/** The next open payday after this one, creating it if needed. */
	nextAfter(paydayId: number): Payday;
	/** Drop a manual pay-date override and restore the computed date. */
	resetPayDate(paydayId: number): void;
	/** Add active defaults missing from this open payday. */
	applyMissingDefaults(paydayId: number): ApplyMissingResult;
	/** What "Sync with defaults" would add, update and delete on this open payday. */
	syncPreview(paydayId: number): SyncPreview;
	/** Apply the previewed sync; refuses when the preview is stale. */
	syncWithDefaults(paydayId: number, signature: string): SyncResult;
}
