import { error } from '@sveltejs/kit';
import { ApiFailure, getHand, getPushFold, getSession } from '#lib/api.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';
import type { PageLoad } from './$types';

/**
 * Solution complète pour la grille, seulement si une décision du héros a été analysée par le
 * modèle (des actions avec leurs EV) : une décision `SbOpen` au-delà de 12 bb garde son `node`
 * mais n'a ni actions ni grille, et ne doit pas déclencher de résolution (jusqu'à 500 bb, refus
 * au-delà). Toutes les décisions d'une main partagent le même tapis effectif et la même petite
 * blinde. Un échec laisse `null` : la page reste lisible, sans grille.
 */
async function loadSolution(hand: HandView): Promise<PushFoldSolution | null> {
	const modeled = hand.decisions.find((d) => d.node !== null && d.actions.length > 0);
	if (!modeled || modeled.stack_bb === null || modeled.sb_post_bb === null) return null;
	try {
		return await getPushFold(modeled.stack_bb, modeled.sb_post_bb);
	} catch {
		return null;
	}
}

// Main, session (numérotation « Main n/N ») et solution tapis/passe.
export const load: PageLoad = async ({ params }) => {
	const sessionId = Number(params.id);
	const handId = Number(params.hid);
	if (!Number.isSafeInteger(sessionId) || !Number.isSafeInteger(handId)) {
		error(404, 'Main introuvable.');
	}
	try {
		const [hand, session] = await Promise.all([getHand(handId), getSession(sessionId)]);
		if (hand.session_id !== sessionId) error(404, 'Main introuvable.');
		return { hand, session, solution: await loadSolution(hand) };
	} catch (e) {
		if (e instanceof ApiFailure) error(e.status, e.message);
		throw e;
	}
};
