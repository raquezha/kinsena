import { dispatchFormAction } from './dispatch-action.ts';

export type ClientActionResult =
	| { type: 'success'; status: number; data?: Record<string, unknown> }
	| { type: 'redirect'; status: number; location: string }
	| { type: 'failure'; status: number; data?: Record<string, unknown> }
	| { type: 'error'; error: { status: number; message: string } };

/** Calls a backend API action from code (undo, swipe), returning an ActionResult. */
export async function postAction(
	action: string,
	fields: Record<string, string | number | boolean | null | undefined>
): Promise<ClientActionResult> {
	const body = new FormData();
	for (const [key, value] of Object.entries(fields)) {
		if (value === null || value === undefined) body.set(key, '');
		else body.set(key, String(value));
	}
	const pathname = typeof location !== 'undefined' ? location.pathname : '/';
	const search = action.includes('?') ? `?${action.split('?')[1]}` : action;
	return dispatchFormAction(pathname, search, body);
}

/** The message to show for anything other than a success. */
export function failureMessage(result: ClientActionResult): string | null {
	if (result.type === 'success' || result.type === 'redirect') return null;
	if (result.type === 'failure') {
		const error: unknown = result.data?.error;
		return typeof error === 'string' ? error : 'Could not save. Try again.';
	}
	return result.error.message || 'Something went wrong';
}
