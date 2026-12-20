import type { ClientActionResult } from './actions.ts';
import { api, ApiError } from './api.ts';
import type { Payday, RouteItem, TemplateItem } from '../domain/models.ts';
import { formatEdit } from '../domain/money.ts';
import { diffPaydayWithTemplates, syncAllSignature, type SyncPlan } from '../domain/payday-sync.ts';
import { flag, num, optNum, optStr, str } from './form-fields.ts';

type ActionHandler = (fd: FormData) => Promise<ClientActionResult>;

const ok = (): ClientActionResult => ({ type: 'success', status: 200 });

interface PaydayDetail {
	payday: Payday;
	items: RouteItem[];
}

async function applyPaydayPlan(paydayId: number, plan: SyncPlan): Promise<void> {
	// Hand-added items never appear in the plan (templateId-null is skipped by diff).
	for (const entry of plan.deletes) {
		await api.del(`/api/v1/items/${entry.itemId}`);
	}
	for (const entry of plan.updates) {
		const { target } = entry;
		// Omit fullAmount when the default varies — otherwise we'd PATCH "0" and wipe
		// whatever the user typed for this payday while syncing name/destination/etc.
		await api.patch(`/api/v1/items/${entry.itemId}`, {
			name: target.name,
			...(target.fullAmountExpr !== '' ? { fullAmount: target.fullAmountExpr } : {}),
			minimumAmount: target.minimumAmount === null ? '' : formatEdit(target.minimumAmount),
			// Explicit null clears destination (API uses nested Option).
			destinationId: target.destinationId,
			dueDate: target.dueDate ?? ''
		});
	}
	if (plan.adds.length > 0) {
		await api.post(`/api/v1/paydays/${paydayId}/sync-defaults`);
	}
}

/**
 * Apply Defaults → every open payday (add / update / delete of template-linked
 * items only). Preview is computed in the Defaults page load; signature refuses
 * a stale confirm. Adds still go through sync-defaults so new rows keep templateId.
 */
const syncDefaults: ActionHandler = async (fd) => {
	const signature = str(fd, 'signature');
	const [openPaydays, templates] = await Promise.all([
		api.get<Payday[]>('/api/v1/paydays?closed=false'),
		api.get<TemplateItem[]>('/api/v1/defaults')
	]);
	const details = await Promise.all(
		openPaydays.map((payday) => api.get<PaydayDetail>(`/api/v1/paydays/${payday.id}`))
	);
	const entries = details.map((detail) => ({
		paydayId: detail.payday.id,
		plan: diffPaydayWithTemplates({
			payday: detail.payday,
			items: detail.items,
			templates
		})
	}));
	if (syncAllSignature(entries) !== signature) {
		throw new ApiError(
			409,
			'Defaults changed since the preview. Close and review the update again.'
		);
	}

	for (const { paydayId, plan } of entries) {
		await applyPaydayPlan(paydayId, plan);
	}
	return ok();
};

const updateTemplate: ActionHandler = async (fd) => {
	await api.patch(`/api/v1/defaults/${num(fd, 'templateId')}`, {
		name: optStr(fd, 'name'),
		defaultAmount: str(fd, 'amount'),
		minimumAmount: str(fd, 'minimum'),
		dueDay: optNum(fd, 'dueDay'),
		fundFrom: str(fd, 'fundFrom'),
		destinationId: optNum(fd, 'destinationId'),
		installmentCount: optNum(fd, 'installmentCount'),
		installmentsCompleted: fd.has('installmentsCompleted')
			? (optNum(fd, 'installmentsCompleted') ?? 0)
			: undefined,
		installmentPerPayday: fd.has('installmentPerPayday')
			? str(fd, 'installmentPerPayday') === 'payday' || flag(fd, 'installmentPerPayday')
			: undefined,
		icon: str(fd, 'icon')
	});
	return ok();
};

const archiveTemplate: ActionHandler = async (fd) => {
	await api.del(`/api/v1/defaults/${num(fd, 'templateId')}`);
	return ok();
};

const updateDestination: ActionHandler = async (fd) => {
	await api.patch(`/api/v1/destinations/${num(fd, 'destinationId')}`, {
		name: optStr(fd, 'name'),
		kind: optStr(fd, 'kind')
	});
	return ok();
};

const splitInts = (raw: string): number[] =>
	raw
		.split(',')
		.map((s) => Number(s.trim()))
		.filter((n) => Number.isInteger(n));

const updatePayRule: ActionHandler = async (fd) => {
	const days = splitInts(str(fd, 'daysOfMonth'));
	await api.patch('/api/v1/settings', {
		payRule: {
			daysOfMonth: days.length === 2 ? days : [15, 30],
			shortMonthPolicy: 'LAST_DAY',
			shiftOnNonWorking: flag(fd, 'shiftOnNonWorking'),
			shift: str(fd, 'shift') === 'NEXT' ? 'NEXT' : 'PREVIOUS',
			weekendDays: splitInts(str(fd, 'weekendDays')),
			includeNationalHolidays: flag(fd, 'includeNationalHolidays'),
			includeLocalHolidays: flag(fd, 'includeLocalHolidays')
		}
	});
	return ok();
};

export const manageActions: Record<string, ActionHandler> = {
	'/:sync': syncDefaults,
	'/defaults:sync': syncDefaults,
	'/defaults:add': async (fd) => {
		await api.post('/api/v1/defaults', {
			name: str(fd, 'name'),
			defaultAmount: optStr(fd, 'amount'),
			minimumAmount: optStr(fd, 'minimum'),
			dueDay: optNum(fd, 'dueDay'),
			fundFrom: str(fd, 'fundFrom') || 'BEFORE_DUE',
			destinationId: optNum(fd, 'destinationId'),
			installmentCount: optNum(fd, 'installmentCount'),
			installmentsCompleted: optNum(fd, 'installmentsCompleted') ?? 0,
			installmentPerPayday:
				str(fd, 'installmentPerPayday') === 'payday' || flag(fd, 'installmentPerPayday'),
			icon: optStr(fd, 'icon'),
			applyToOpen: fd.has('applyToOpen') ? flag(fd, 'applyToOpen') : true
		});
		return ok();
	},
	'/defaults:update': updateTemplate,
	'/defaults:edit': updateTemplate,
	'/defaults:toggleActive': async (fd) => {
		await api.post(`/api/v1/defaults/${num(fd, 'templateId')}/toggle-active`);
		return ok();
	},
	'/defaults:archive': archiveTemplate,
	'/defaults:remove': archiveTemplate,
	'/defaults:addDestination': async (fd) => {
		await api.post('/api/v1/destinations', {
			name: str(fd, 'name'),
			kind: str(fd, 'kind') || 'ACCOUNT'
		});
		return ok();
	},
	'/defaults:updateDestination': updateDestination,
	'/defaults:editDestination': updateDestination,
	'/defaults:archiveDestination': async (fd) => {
		await api.del(`/api/v1/destinations/${num(fd, 'destinationId')}`);
		return ok();
	},
	'/settings:currency': async (fd) => {
		await api.patch('/api/v1/settings', { currency: str(fd, 'currency') });
		return ok();
	},
	'/settings:salaries': async (fd) => {
		await api.patch('/api/v1/settings', {
			midMonthSalary: str(fd, 'midMonth'),
			monthEndSalary: str(fd, 'monthEnd')
		});
		return ok();
	},
	'/settings:payRule': updatePayRule,
	'/settings:addHoliday': async (fd) => {
		await api.post('/api/v1/holidays', {
			date: str(fd, 'date'),
			name: str(fd, 'name'),
			kind: str(fd, 'kind') || 'NATIONAL'
		});
		return ok();
	},
	'/settings:removeHoliday': async (fd) => {
		await api.del(`/api/v1/holidays/${num(fd, 'id')}`);
		return ok();
	},
	'/calendar:setOverride': async (fd) => {
		await api.put('/api/v1/pay-overrides', {
			scheduledDate: str(fd, 'scheduledDate'),
			payDate: str(fd, 'payDate')
		});
		return ok();
	},
	'/calendar:resetOverride': async (fd) => {
		await api.del(`/api/v1/pay-overrides/${encodeURIComponent(str(fd, 'scheduledDate'))}`);
		return ok();
	},
	'/history:reopen': async (fd) => {
		await api.post(`/api/v1/paydays/${num(fd, 'paydayId')}/reopen`);
		return { type: 'redirect', status: 303, location: '/' };
	}
};
