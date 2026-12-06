import type { ActivityEvent } from '../../domain/activity.ts';
import type { Payday } from '../../domain/models.ts';
import type { PaydayView } from '../../domain/summary.ts';
import type { ApplyMissingResult } from './template-apply.ts';

export interface NewOtherPayday {
	title: string;
	date: string;
	salary: string;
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
	/** Add to expected (upcoming) or received (already marked) salary on an open payday. */
	addAmount(paydayId: number, amount: string, cameFrom?: string): void;
	setPayDate(paydayId: number, payDate: string): void;
	setTitle(paydayId: number, title: string): void;
	setNote(paydayId: number, note: string): void;
	receive(paydayId: number, salary: string): void;
	/** Clear Mark received so the open payday returns to Upcoming. */
	unreceive(paydayId: number): void;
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
}
