export class ApiError extends Error {
	status: number;
	constructor(status: number, message: string) {
		super(message);
		this.status = status;
	}
}

let lastMutationAt = 0;

export function syncClientId(): string {
	const key = 'kinsena:sync-client';
	try {
		let id = sessionStorage.getItem(key);
		if (!id) {
			id = globalThis.crypto?.randomUUID?.() ?? `${Date.now()}-${Math.random()}`;
			sessionStorage.setItem(key, id);
		}
		return id;
	} catch {
		return `${Date.now()}-${Math.random()}`;
	}
}

export function hasRecentMutation(): boolean {
	return Date.now() - lastMutationAt < 5_000;
}

export async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
	const isMutation = init.method !== undefined && init.method !== 'GET';
	if (isMutation) lastMutationAt = Date.now();
	const headers = new Headers(init.headers);
	if (isMutation && path !== '/api/v1/auth/login') {
		headers.set('x-kinsena-client', syncClientId());
	}
	if (init.body !== undefined && !headers.has('content-type')) {
		headers.set('content-type', 'application/json');
	}
	const res = await fetch(path, {
		...init,
		headers,
		credentials: 'same-origin'
	});
	if (res.status === 204) return undefined as T;
	const text = await res.text();
	let data: unknown = null;
	if (text) {
		try {
			data = JSON.parse(text);
		} catch {
			data = { error: text };
		}
	}
	if (!res.ok) {
		const msg =
			data && typeof data === 'object' && 'error' in data && typeof data.error === 'string'
				? data.error
				: `Request failed (${res.status})`;
		throw new ApiError(res.status, msg);
	}
	return data as T;
}

export const api = {
	get: <T>(path: string, customFetch?: typeof fetch) =>
		customFetch
			? customFetch(path, { credentials: 'same-origin' }).then(async (r) => {
					if (!r.ok) {
						const body = await r.json().catch(() => ({}));
						throw new ApiError(r.status, body?.error ?? `Request failed (${r.status})`);
					}
					return (await r.json()) as T;
				})
			: apiFetch<T>(path),
	post: <T>(path: string, body?: unknown) =>
		apiFetch<T>(path, {
			method: 'POST',
			body: body === undefined ? undefined : JSON.stringify(body)
		}),
	patch: <T>(path: string, body: unknown) =>
		apiFetch<T>(path, {
			method: 'PATCH',
			body: JSON.stringify(body)
		}),
	put: <T>(path: string, body: unknown) =>
		apiFetch<T>(path, {
			method: 'PUT',
			body: JSON.stringify(body)
		}),
	del: <T = void>(path: string) =>
		apiFetch<T>(path, {
			method: 'DELETE'
		})
};
