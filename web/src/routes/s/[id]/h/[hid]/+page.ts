import { error } from '@sveltejs/kit';
import { ApiFailure, getHand, getPreflopNode, getPushFold, getSession } from '#lib/api.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { PreflopNodeView } from '#lib/types/PreflopNodeView.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';
import type { PageLoad } from './$types';

/**
 * Solution tapis/passe pour la grille, seulement si une décision du héros a été analysée par ce
 * modèle (`Exact` ou `ApproxModel`) : une décision de l'arbre préflop ou sans référence ne doit
 * pas déclencher de résolution (jusqu'à 500 bb, refus au-delà). Toutes les décisions d'une main
 * partagent le même tapis effectif et la même petite blinde. Un échec laisse `null` : la page
 * reste lisible, sans grille.
 */
async function loadSolution(hand: HandView): Promise<PushFoldSolution | null> {
	const modeled = hand.decisions.find(
		(d) => (d.quality === 'Exact' || d.quality === 'ApproxModel') && d.actions.length > 0
	);
	if (!modeled || modeled.stack_bb === null || modeled.sb_post_bb === null) return null;
	try {
		return await getPushFold(modeled.stack_bb, modeled.sb_post_bb);
	} catch {
		return null;
	}
}

/**
 * Nœud de la bibliothèque de chaque décision lue dans l'arbre préflop (aligné sur
 * `hand.decisions`, `null` ailleurs ou en cas d'échec, par exemple 404 « Nœud absent »).
 */
function loadNodes(hand: HandView): Promise<(PreflopNodeView | null)[]> {
	return Promise.all(
		hand.decisions.map(async (d) => {
			if (d.quality !== 'ApproxTree' || d.tree_path === null) return null;
			if (d.stack_bb === null || d.sb_post_bb === null) return null;
			try {
				return await getPreflopNode(d.stack_bb, d.sb_post_bb, d.tree_path);
			} catch {
				return null;
			}
		})
	);
}

// Main, session (numérotation « Main n/N »), solution tapis/passe et nœuds de l'arbre préflop.
export const load: PageLoad = async ({ params }) => {
	const sessionId = Number(params.id);
	const handId = Number(params.hid);
	if (!Number.isSafeInteger(sessionId) || !Number.isSafeInteger(handId)) {
		error(404, 'Main introuvable.');
	}
	try {
		const [hand, session] = await Promise.all([getHand(handId), getSession(sessionId)]);
		if (hand.session_id !== sessionId) error(404, 'Main introuvable.');
		const [solution, nodes] = await Promise.all([loadSolution(hand), loadNodes(hand)]);
		return { hand, session, solution, nodes };
	} catch (e) {
		if (e instanceof ApiFailure) error(e.status, e.message);
		throw e;
	}
};
