import { api } from '#lib/client/api.ts';
import type { Holiday } from '#lib/domain/models.ts';
import type { ApiSettings } from '../+layout.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const [settings, holidays] = await Promise.all([
		api.get<ApiSettings>('/api/v1/settings', fetch),
		api.get<Holiday[]>('/api/v1/holidays', fetch)
	]);
	return { settings, holidays };
};
