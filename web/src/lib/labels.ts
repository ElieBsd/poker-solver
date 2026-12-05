// Libellés partagés par la liste des mains (tâche 12) et l'écran de résultat (tâche 13).
import type { Quality } from '#lib/types/Quality.ts';

/** Actions d'une décision analysée (`played`, `best`, `actions[].action`). */
export const ACTION_LABEL: Record<string, string> = {
	jam: 'Tapis',
	fold: 'Passer',
	call: 'Payer',
	check: 'Check',
	limp: 'Limp',
	raise: 'Relance',
	bet: 'Mise'
};

/** Badge de qualité, spec 1.1 § 7.2 et spec 1.2 § 9.6. */
export const QUALITY_LABEL: Record<Quality, string> = {
	Exact: '✓ Exact · tapis/passe',
	ApproxModel: '≈ Approché (modèle tapis/passe)',
	ApproxTree: '≈ Approché (arbre préflop)',
	NoReference: 'Pas de référence'
};

/** Coup recommandé en minuscules après le premier : « Tapis », « Tapis ou passer », « Payer ou passer ». */
export function bestLabel(best: string[]): string {
	return best
		.map((a, i) => {
			const label = ACTION_LABEL[a] ?? a;
			return i === 0 ? label : label.toLowerCase();
		})
		.join(' ou ');
}
