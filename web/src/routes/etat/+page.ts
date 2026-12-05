import { getStatus } from '#lib/api.ts';
import type { StatusView } from '#lib/types/StatusView.ts';
import type { PageLoad } from './$types';

/** Vue d'état initiale ; un échec n'empêche pas la page de s'ouvrir (elle réinterroge le serveur). */
export const load: PageLoad = async () => {
	try {
		return { status: (await getStatus()) as StatusView | null, error: '' };
	} catch (e) {
		return { status: null, error: e instanceof Error ? e.message : 'État indisponible.' };
	}
};
