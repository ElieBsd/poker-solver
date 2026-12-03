import { error } from '@sveltejs/kit';
import { ApiFailure, getHand, getPushFold, getSession } from '#lib/api.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';
import type { PageLoad } from './$types';

// Main, session (numérotation « Main n/N ») et, si une décision du héros relève du modèle
// tapis/passe, la solution complète pour la grille (toutes les décisions d'une main partagent
// le même tapis effectif et la même petite blinde).
export const load: PageLoad = async ({ params }) => {
	const sessionId = Number(params.id);
	const handId = Number(params.hid);
	if (!Number.isSafeInteger(sessionId) || !Number.isSafeInteger(handId)) {
		error(404, 'Main introuvable.');
	}
	try {
		const [hand, session] = await Promise.all([getHand(handId), getSession(sessionId)]);
		if (hand.session_id !== sessionId) error(404, 'Main introuvable.');
		const modeled = hand.decisions.find((d) => d.node !== null);
		let solution: PushFoldSolution | null = null;
		if (modeled && modeled.stack_bb !== null && modeled.sb_post_bb !== null) {
			solution = await getPushFold(modeled.stack_bb, modeled.sb_post_bb);
		}
		return { hand, session, solution };
	} catch (e) {
		if (e instanceof ApiFailure) error(e.status, e.message);
		throw e;
	}
};
