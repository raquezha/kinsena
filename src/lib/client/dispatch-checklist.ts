import type { ClientActionResult } from './actions.ts';
import { api } from './api.ts';
import { flag, num, optNum, optStr, str } from './form-fields.ts';

type ActionHandler = (fd: FormData) => Promise<ClientActionResult>;

interface UndoItem {
	id: number;
	paydayId: number | null;
	name: string;
	fullAmount: number;
	fullAmountExpr: string | null;
	minimumAmount: number | null;
	chosenAmount: number;
	decision: string;
	decisionReason: string | null;
	destinationId: number | null;
	dueDate: string | null;
	icon: string | null;
}

type UndoPayload = { kind: 'toggle'; itemId: number } | { kind: 'restore'; item: UndoItem };

const ok = (data?: Record<string, unknown>): ClientActionResult => ({
	type: 'success',
	status: 200,
	...(data ? { data } : {})
});

const centsToStr = (cents: number): string => (cents / 100).toFixed(2);

async function findItem(itemId: number): Promise<UndoItem | undefined> {
	const openPaydays = await api
		.get<{ id: number }[]>('/api/v1/paydays?status=OPEN')
		.catch(() => []);
	for (const p of openPaydays) {
		const detail = await api
			.get<{ items: UndoItem[] }>(`/api/v1/paydays/${p.id}`)
			.catch(() => null);
		const found = detail?.items.find((i) => i.id === itemId);
		if (found) return found;
	}
	return undefined;
}

async function restoreItem(item: UndoItem): Promise<void> {
	if (item.paydayId === null) return;
	const fullAmount =
		item.fullAmountExpr ?? (item.fullAmount > 0 ? centsToStr(item.fullAmount) : undefined);
	const minimumAmount = item.minimumAmount !== null ? centsToStr(item.minimumAmount) : undefined;
	const created = await api.post<{ id: number }>(`/api/v1/paydays/${item.paydayId}/items`, {
		name: item.name,
		fullAmount,
		minimumAmount,
		destinationId: item.destinationId,
		dueDate: item.dueDate,
		icon: item.icon
	});
	if (!item.decision || item.decision === 'PENDING') return;
	await api.post(`/api/v1/items/${created.id}/decide`, {
		decision: item.decision,
		customAmount:
			item.decision === 'CUSTOM' && item.chosenAmount > 0
				? centsToStr(item.chosenAmount)
				: undefined,
		reason: item.decisionReason ?? undefined,
		moveToNext: false
	});
}

async function handleUndo(fd: FormData): Promise<ClientActionResult> {
	const payload = JSON.parse(str(fd, 'payload')) as UndoPayload;
	if (payload.kind === 'toggle') await api.post(`/api/v1/items/${payload.itemId}/toggle-done`);
	else if (payload.kind === 'restore') await restoreItem(payload.item);
	return ok();
}

async function handleReorder(fd: FormData): Promise<ClientActionResult> {
	const rawOrdered = str(fd, 'orderedIds').trim();
	const itemIds: number[] = rawOrdered
		? (JSON.parse(rawOrdered) as number[])
		: str(fd, 'order')
				.split(',')
				.map((s) => Number(s.trim()))
				.filter((n) => Number.isInteger(n) && n > 0);
	await api.post(`/api/v1/paydays/${num(fd, 'paydayId')}/reorder`, { itemIds });
	return ok();
}

async function handleApprovePlan(fd: FormData): Promise<ClientActionResult> {
	const lines = JSON.parse(str(fd, 'plan') || str(fd, 'lines')) as {
		itemId: number;
		decision: string;
		amount: number;
		reason: string;
	}[];
	for (const line of lines) {
		await api.post(`/api/v1/items/${line.itemId}/decide`, {
			decision: line.decision,
			customAmount: line.decision === 'CUSTOM' ? centsToStr(line.amount) : undefined,
			reason: line.reason || undefined,
			moveToNext: false
		});
	}
	return ok();
}

const addItem: ActionHandler = async (fd) => {
	await api.post(`/api/v1/paydays/${num(fd, 'paydayId')}/items`, {
		name: str(fd, 'name'),
		fullAmount: optStr(fd, 'amount'),
		minimumAmount: optStr(fd, 'minimum'),
		destinationId: optNum(fd, 'destinationId'),
		dueDate: optStr(fd, 'dueDate'),
		icon: optStr(fd, 'icon')
	});
	return ok();
};

const updateItem: ActionHandler = async (fd) => {
	await api.patch(`/api/v1/items/${num(fd, 'itemId')}`, {
		name: optStr(fd, 'name'),
		fullAmount: str(fd, 'amount'),
		minimumAmount: str(fd, 'minimum'),
		destinationId: optNum(fd, 'destinationId'),
		dueDate: str(fd, 'dueDate'),
		icon: str(fd, 'icon')
	});
	return ok();
};

const addIncome: ActionHandler = async (fd) => {
	await api.post(`/api/v1/paydays/${num(fd, 'paydayId')}/incomes`, {
		amount: str(fd, 'amount'),
		source: str(fd, 'source') || 'SALARY',
		note: optStr(fd, 'note'),
		receivedAt: optStr(fd, 'receivedAt')
	});
	return ok();
};

const addPayday: ActionHandler = async (fd) => {
	const date = str(fd, 'date') || str(fd, 'payDate');
	await api.post('/api/v1/paydays', {
		title: str(fd, 'title'),
		cadence: 'OTHER',
		scheduledDate: date,
		payDate: date,
		expectedAmount: optStr(fd, 'expected')
	});
	return ok();
};

export const checklistActions: Record<string, ActionHandler> = {
	'/:decide': async (fd) => {
		await api.post(`/api/v1/items/${num(fd, 'itemId')}/decide`, {
			decision: str(fd, 'decision'),
			customAmount: optStr(fd, 'amount'),
			reason: optStr(fd, 'reason'),
			moveToNext: false
		});
		return ok();
	},
	'/:skip': async (fd) => {
		await api.post(`/api/v1/items/${num(fd, 'itemId')}/decide`, {
			decision: 'SKIPPED',
			moveToNext: flag(fd, 'moveToNext')
		});
		return ok();
	},
	'/:toggle': async (fd) => {
		const itemId = num(fd, 'itemId');
		await api.post(`/api/v1/items/${itemId}/toggle-done`);
		return ok({ undo: { kind: 'toggle', itemId } });
	},
	'/:remove': async (fd) => {
		const itemId = num(fd, 'itemId');
		const item = await findItem(itemId);
		await api.del(`/api/v1/items/${itemId}`);
		return ok(item ? { undo: { kind: 'restore', item } } : undefined);
	},
	'/:undo': handleUndo,
	'/:add': addItem,
	'/:addItem': addItem,
	'/:update': updateItem,
	'/:editItem': updateItem,
	'/:reorder': handleReorder,
	'/:approvePlan': handleApprovePlan,
	'/:receive': addIncome,
	'/:addIncome': addIncome,
	'/:removeIncome': async (fd) => {
		await api.del(`/api/v1/paydays/${num(fd, 'paydayId')}/incomes/${num(fd, 'incomeId')}`);
		return ok();
	},
	'/:expected': async (fd) => {
		await api.patch(`/api/v1/paydays/${num(fd, 'paydayId')}`, {
			expectedAmount: fd.has('amount') ? str(fd, 'amount') : undefined,
			note: fd.has('note') ? str(fd, 'note') : undefined
		});
		return ok();
	},
	'/:note': async (fd) => {
		await api.patch(`/api/v1/paydays/${num(fd, 'paydayId')}`, {
			note: fd.has('note') ? str(fd, 'note') : undefined
		});
		return ok();
	},
	'/:finish': async (fd) => {
		await api.post(`/api/v1/paydays/${num(fd, 'paydayId')}/finish`);
		return ok();
	},
	'/:deletePayday': async (fd) => {
		await api.del(`/api/v1/paydays/${num(fd, 'paydayId')}`);
		return ok();
	},
	'/:other': addPayday,
	'/:addPayday': addPayday
};
