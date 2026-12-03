// Écran de résultat (spec § 7.3, § 10.3) : textes d'une décision analysée, grille 13×13.
import { fmtEvLoss, fmtTinyBb } from '#lib/format.ts';
import { ACTION_LABEL, QUALITY_LABEL } from '#lib/labels.ts';
import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';
import type { NodeKind } from '#lib/types/NodeKind.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';

// Une seule source des libellés d'action (liste des mains et résultat).
export { ACTION_LABEL };

/** Écart d'EV jusqu'auquel le coup joué est le « Meilleur coup » (spec § 7.3). */
const BEST_MOVE_EPS_BB = 0.01;

const APPROX_SENTENCE =
	'Entre 7 et 12 bb, le jeu complet inclut limp et relance : résultat indicatif.';

/**
 * « TAPIS », « PASSER », « PAYER » ; deux actions indifférentes : dans l'ordre du modèle
 * (action, puis passer), « TAPIS ou PASSER (indifférent) ». Chaîne vide sans référence.
 */
export function recommendedLabel(d: DecisionAnalysis): string {
	if (d.best.length === 0) return '';
	const order = d.actions.map((a) => a.action);
	const rank = (a: string) => (order.includes(a) ? order.indexOf(a) : order.length);
	const best = [...d.best].sort((a, b) => rank(a) - rank(b));
	const text = best.map((a) => (ACTION_LABEL[a] ?? a).toUpperCase()).join(' ou ');
	return best.length > 1 ? `${text} (indifférent)` : text;
}

/** « Ton coup : tapis · ✓ Meilleur coup · EV perdue 0,00 bb » ; hors modèle, la note. */
export function verdictText(d: DecisionAnalysis): string {
	const parts = [`Ton coup : ${(ACTION_LABEL[d.played] ?? d.played).toLowerCase()}`];
	if (d.ev_loss_bb !== null) {
		if (d.ev_loss_bb <= BEST_MOVE_EPS_BB) parts.push('✓ Meilleur coup');
		parts.push(`EV perdue ${fmtEvLoss(d.ev_loss_bb)}`);
	} else if (d.note) {
		parts.push(d.note);
	}
	return parts.join(' · ');
}

/** Badge de qualité (spec § 7.2) et son infobulle (spec § 10.3). */
export function badge(d: DecisionAnalysis): { label: string; tooltip: string } {
	const label = QUALITY_LABEL[d.quality];
	if (d.quality === 'NoReference') return { label, tooltip: d.reason ?? '' };
	const lines: string[] = [];
	if (d.exploitability_bb !== null) {
		lines.push(`Exploitabilité de la solution : ${fmtTinyBb(d.exploitability_bb)}`);
	}
	if (d.quality === 'ApproxModel') lines.push(APPROX_SENTENCE);
	return { label, tooltip: lines.join('\n') };
}

const RANKS = 'AKQJT98765432';

/** Libellé de la classe d'indice i (spec § 6.1) : AA = 0, AKs = 1, AKo = 13, 22 = 168. */
export function classLabel(i: number): string {
	const row = Math.floor(i / 13);
	const col = i % 13;
	if (row === col) return RANKS[row] + RANKS[col];
	return row < col ? `${RANKS[row]}${RANKS[col]}s` : `${RANKS[col]}${RANKS[row]}o`;
}

/** Combos d'une classe : paire 6, assortie 4, dépareillée 12. */
function classSize(i: number): number {
	const row = Math.floor(i / 13);
	const col = i % 13;
	return row === col ? 6 : row < col ? 4 : 12;
}

const LABELS = Array.from({ length: 169 }, (_, i) => classLabel(i));

/** Indice de la classe du héros (« K9s » → 18), −1 si inconnue. */
export function heroCellIndex(heroClass: string): number {
	return LABELS.indexOf(heroClass);
}

export type Cell = { index: number; label: string; freq: number; evAction: number; evFold: number };

/** Action du modèle (autre que passer) du joueur affiché : la SB fait tapis, la BB paie. */
export function sideAction(node: NodeKind, side: 'hero' | 'villain'): 'jam' | 'call' {
	const heroIsSb = node === 'SbOpen';
	return heroIsSb === (side === 'hero') ? 'jam' : 'call';
}

/** 169 cases dans l'ordre de la grille : fréquence de l'action du joueur affiché, ses EV. */
export function gridCells(sol: PushFoldSolution, node: NodeKind, side: 'hero' | 'villain'): Cell[] {
	const sb = sideAction(node, side) === 'jam';
	const freq = sb ? sol.jam : sol.call;
	const ev = sb ? sol.ev_jam : sol.ev_call;
	const evFold = sb ? sol.ev_fold_sb : sol.ev_fold_bb;
	return LABELS.map((label, index) => ({
		index,
		label,
		freq: freq[index],
		evAction: ev[index],
		evFold
	}));
}

/** Part des 1 326 combos jouée par l'action du joueur affiché. */
export function rangeShare(sol: PushFoldSolution, node: NodeKind, side: 'hero' | 'villain'): number {
	const freq = sideAction(node, side) === 'jam' ? sol.jam : sol.call;
	let combos = 0;
	for (let i = 0; i < 169; i++) combos += freq[i] * classSize(i);
	return combos / 1326;
}
