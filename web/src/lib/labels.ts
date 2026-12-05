// Libellés partagés par la liste des mains et l'écran de résultat (spec 1.2 § 11.1).
import { fmtDecimal } from '#lib/format.ts';
import type { Quality } from '#lib/types/Quality.ts';

/** Actions sans taille d'une décision analysée (`played`, `best`, `actions[].action`). */
export const ACTION_LABEL: Record<string, string> = {
	jam: 'Tapis',
	fold: 'Passer',
	call: 'Payer',
	check: 'Check',
	limp: 'Limp',
	raise: 'Relance',
	bet: 'Mise'
};

/** Coup recommandé de l'écran de résultat, en capitales (spec § 11.1). */
const MOVE_LABEL: Record<string, string> = {
	jam: 'TAPIS',
	fold: 'PASSER',
	call: 'PAYER',
	check: 'CHECK',
	limp: 'LIMP'
};

/** Badge de qualité, spec 1.1 § 7.2 et spec 1.2 § 9.6. */
export const QUALITY_LABEL: Record<Quality, string> = {
	Exact: '✓ Exact · tapis/passe',
	ApproxModel: '≈ Approché (modèle tapis/passe)',
	ApproxTree: '≈ Approché (arbre préflop)',
	NoReference: 'Pas de référence'
};

/** Total en bb d'un identifiant `raise:<total>` (« raise:3.5 » → 3,5), sinon null. */
export function raiseSize(id: string): number | null {
	if (!id.startsWith('raise:')) return null;
	const x = Number(id.slice('raise:'.length));
	return Number.isFinite(x) ? x : null;
}

/** « Passer », « Check », « Limp », « Payer », « Relance à 3,5 bb », « Tapis ». */
export function actionLabel(id: string): string {
	const size = raiseSize(id);
	return size !== null ? `Relance à ${fmtDecimal(size)} bb` : (ACTION_LABEL[id] ?? id);
}

/** En-tête de colonne et détail de la grille : « Relance 3,5 », sinon comme `actionLabel`. */
export function actionShort(id: string): string {
	const size = raiseSize(id);
	return size !== null ? `Relance ${fmtDecimal(size)}` : actionLabel(id);
}

/** « PASSER », « CHECK », « LIMP », « PAYER », « RELANCER À 3,5 BB », « TAPIS ». */
export function moveLabel(id: string): string {
	const size = raiseSize(id);
	if (size !== null) return `RELANCER À ${fmtDecimal(size)} BB`;
	return MOVE_LABEL[id] ?? actionLabel(id).toUpperCase();
}

/** « A », « A ou B », « A, B ou C ». */
export function joinOr(parts: string[]): string {
	if (parts.length <= 1) return parts.join('');
	return `${parts.slice(0, -1).join(', ')} ou ${parts[parts.length - 1]}`;
}

/** Résumé de liste, minuscules après le premier : « Tapis », « Relance à 2 bb ou tapis ». */
export function bestLabel(best: string[]): string {
	return joinOr(
		best.map((a, i) => {
			const label = actionLabel(a);
			return i === 0 ? label : label.toLowerCase();
		})
	);
}
