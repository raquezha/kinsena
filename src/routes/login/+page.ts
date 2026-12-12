import { redirect } from '@sveltejs/kit';
import { api } from '#lib/client/api.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	try {
		await api.get('/api/v1/auth/session', fetch);
		redirect(303, '/');
	} catch (err) {
		if (err && typeof err === 'object' && 'status' in err && err.status === 303) throw err;
		return {};
	}
};
