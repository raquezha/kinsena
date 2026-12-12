import type { ClientActionResult } from './actions.ts';
import { ApiError } from './api.ts';
import { checklistActions } from './dispatch-checklist.ts';
import { manageActions } from './dispatch-manage.ts';

const handlers = { ...checklistActions, ...manageActions };

export async function dispatchFormAction(
	pathname: string,
	actionSearch: string,
	fd: FormData
): Promise<ClientActionResult> {
	const name = actionSearch.replace(/^\?\//, '').split('&')[0] ?? '';
	const key = `${pathname}:${name}`;
	const handler = handlers[key];
	if (!handler) {
		return { type: 'failure', status: 400, data: { error: `Unsupported action: ${key}` } };
	}
	try {
		return await handler(fd);
	} catch (err) {
		if (err instanceof ApiError) {
			return { type: 'failure', status: err.status, data: { error: err.message } };
		}
		return { type: 'error', error: { status: 0, message: 'You seem to be offline' } };
	}
}
