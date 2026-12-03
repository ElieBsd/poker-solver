import { error } from '@sveltejs/kit';
import { ApiFailure, getSession } from '#lib/api.ts';
import { initEngine } from '#lib/engine.ts';
import type { PageLoad } from './$types';

// Le module de notation et la session sont chargés avant l'affichage : la ligne est utilisable
// dès la première frappe.
export const load: PageLoad = async ({ params }) => {
	const id = Number(params.id);
	if (!Number.isSafeInteger(id)) error(404, 'Session introuvable.');
	try {
		const [session] = await Promise.all([getSession(id), initEngine()]);
		return { session };
	} catch (e) {
		if (e instanceof ApiFailure) error(e.status, e.message);
		throw e;
	}
};
