// Écran de résultat (spec 1.1 § 7.3, § 10.3 ; spec 1.2 § 9.6, § 11.1) : textes d'une décision
// analysée, ligne de contexte, grille 13×13 (tapis/passe ou nœud de l'arbre préflop).
import { positionLabel } from '#lib/describe.ts';
import { fmtBb, fmtEv, fmtEvLoss, fmtPct, fmtTinyBb } from '#lib/format.ts';
import {
	ACTION_LABEL,
	QUALITY_LABEL,
	actionLabel,
	actionShort,
	joinOr,
	moveLabel,
	raiseSize
} from '#lib/labels.ts';
import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';
import type { HandRecord } from '#lib/types/HandRecord.ts';
import type { NodeKind } from '#lib/types/NodeKind.ts';
import type { PreflopNodeView } from '#lib/types/PreflopNodeView.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';

// Une seule source des libellés d'action (liste des mains et résultat).
export { ACTION_LABEL };

/** Écart d'EV jusqu'auquel le coup joué est le « Meilleur coup » (spec § 7.3). */
const BEST_MOVE_EPS_BB = 0.01;

const APPROX_SENTENCE =
	'Entre 7 et 12 bb, le jeu complet inclut limp et relance : résultat indicatif.';

const TREE_SENTENCE =
	'Arbre préflop complet, postflop simplifié par groupes de mains : résultat approché.';

/**
 * « RELANCER À 3,5 BB », « TAPIS »… ; actions indifférentes dans l'ordre du nœud :
 * « TAPIS ou PASSER (indifférent) », « CHECK, RELANCER À 3,5 BB ou TAPIS (indifférent) ».
 * Chaîne vide sans référence.
 */
export function recommendedLabel(d: DecisionAnalysis): string {
	if (d.best.length === 0) return '';
	const order = d.actions.map((a) => a.action);
	const rank = (a: string) => (order.includes(a) ? order.indexOf(a) : order.length);
	const best = [...d.best].sort((a, b) => rank(a) - rank(b));
	const text = joinOr(best.map(moveLabel));
	return best.length > 1 ? `${text} (indifférent)` : text;
}

/**
 * « Ton coup : relance à 2,5 bb · EV perdue 0,12 bb · {note} » ; « ✓ Meilleur coup » sous
 * 0,01 bb d'EV perdue ; la note (coup rapproché, coup hors modèle) en dernier.
 */
export function verdictText(d: DecisionAnalysis): string {
	const parts = [`Ton coup : ${actionLabel(d.played).toLowerCase()}`];
	if (d.ev_loss_bb !== null) {
		if (d.ev_loss_bb <= BEST_MOVE_EPS_BB) parts.push('✓ Meilleur coup');
		parts.push(`EV perdue ${fmtEvLoss(d.ev_loss_bb)}`);
	}
	if (d.note) parts.push(d.note);
	return parts.join(' · ');
}

/** Badge de qualité (spec 1.2 § 9.6) et son infobulle, une ligne par phrase. */
export function badge(d: DecisionAnalysis): { label: string; tooltip: string } {
	const label = QUALITY_LABEL[d.quality];
	if (d.quality === 'NoReference') return { label, tooltip: d.reason ?? '' };
	if (d.quality === 'ApproxTree') {
		// Stabilité non mesurée : la phrase de base sans sa seconde moitié.
		const stability =
			d.stability_bb !== null ? ` Stabilité de la solution : ${fmtTinyBb(d.stability_bb)}.` : '';
		return { label, tooltip: [TREE_SENTENCE + stability, ...d.details].join('\n') };
	}
	const lines: string[] = [];
	if (d.exploitability_bb !== null) {
		lines.push(`Exploitabilité de la solution : ${fmtTinyBb(d.exploitability_bb)}`);
	}
	if (d.quality === 'ApproxModel') lines.push(APPROX_SENTENCE);
	return { label, tooltip: lines.join('\n') };
}

/**
 * Actions du préflop avant la décision `d` (« SB : limp », « SB : relance à 2,5 bb · BB : … ») ;
 * vide pour une première action ou une décision postflop. `d.idx` compte les actions du héros
 * dans l'ordre de la main, implicites comprises, comme l'analyse.
 */
export function contextLine(record: HandRecord, d: DecisionAnalysis): string {
	if (d.street !== 'Preflop') return '';
	const preflop = record.streets.find((s) => s.street === 'Preflop');
	if (!preflop) return '';
	const parts: string[] = [];
	let heroActions = 0;
	let raised = false;
	for (const a of preflop.actions) {
		if (a.seat === record.hero) {
			if (heroActions === d.idx) break;
			heroActions += 1;
		}
		let verb: string;
		if (a.action === 'Fold') verb = 'passe';
		else if (a.action === 'Check') verb = 'check';
		else if (a.action === 'Call') verb = raised ? 'paie' : 'limp';
		else if (a.action === 'AllIn') verb = 'tapis';
		else verb = `relance à ${fmtBb(a.to / record.bb)}`;
		if (!a.implicit) parts.push(`${positionLabel(record, a.seat)} : ${verb}`);
		if (a.action === 'AllIn' || typeof a.action === 'object') raised = true;
	}
	return parts.join(' · ');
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

/**
 * Couleurs constantes (spec § 11.1) : passer bleu, check / limp / payer vert, relances orange
 * (`raise-big`, plus foncé, pour la plus grande taille quand le nœud en a deux), tapis rouge.
 * Ce sont aussi les noms des variables CSS (`var(--raise-big)`).
 */
export type ActionColor = 'fold' | 'call' | 'raise' | 'raise-big' | 'jam';

/** Couleur de l'action `id` parmi les actions `ids` du nœud. */
export function actionColor(id: string, ids: string[]): ActionColor {
	if (id === 'fold') return 'fold';
	if (id === 'jam') return 'jam';
	if (id === 'check' || id === 'limp' || id === 'call') return 'call';
	const size = raiseSize(id);
	const sizes = ids.map(raiseSize).filter((s): s is number => s !== null);
	return size !== null && sizes.length > 1 && size === Math.max(...sizes) ? 'raise-big' : 'raise';
}

export type GridAction = { id: string; label: string; color: ActionColor };

/**
 * Une case : `freqs` et `evs` alignés sur `Grid.actions` (stratégie), ou `freqs = [poids]` (range
 * adverse) ; `weight` : poids d'atteinte de la classe dans la range affichée (1 en tapis/passe).
 */
export type Cell = { index: number; label: string; freqs: number[]; evs: number[]; weight: number };

/** Grille 13×13 : stratégie d'un joueur (`reach` faux) ou range adverse au nœud (`reach` vrai). */
export type Grid = {
	title: string;
	/** Texte de la bascule `G` (« ma stratégie / range adverse »). */
	toggle: string;
	reach: boolean;
	actions: GridAction[];
	cells: Cell[];
};

/** Action du modèle (autre que passer) du joueur affiché : la SB fait tapis, la BB paie. */
function sideAction(node: NodeKind, side: 'hero' | 'villain'): 'jam' | 'call' {
	const heroIsSb = node === 'SbOpen';
	return heroIsSb === (side === 'hero') ? 'jam' : 'call';
}

/**
 * Modèle tapis/passe (jalon 1.1) : stratégie du joueur affiché (tapis ou payer, puis passer) ;
 * la range adverse reste sa stratégie de réponse, comme au jalon 1.1.
 */
export function pushFoldGrid(sol: PushFoldSolution, node: NodeKind, side: 'hero' | 'villain'): Grid {
	const action = sideAction(node, side);
	const sb = action === 'jam';
	const freq = sb ? sol.jam : sol.call;
	const ev = sb ? sol.ev_jam : sol.ev_call;
	const evFold = sb ? sol.ev_fold_sb : sol.ev_fold_bb;
	const ids = [action, 'fold'];
	return {
		title: `Grille 13×13 : ${side === 'hero' ? 'ta range' : 'range adverse'} ${sb ? 'de tapis' : 'pour payer'}`,
		toggle: 'ma range / range adverse',
		reach: false,
		actions: ids.map((id) => ({ id, label: actionShort(id), color: actionColor(id, ids) })),
		cells: LABELS.map((label, index) => ({
			index,
			label,
			freqs: [freq[index], 1 - freq[index]],
			evs: [ev[index], evFold],
			weight: 1
		}))
	};
}

const clamp01 = (x: number) => Math.min(1, Math.max(0, x));

/**
 * Nœud de l'arbre préflop. Le héros est l'acteur du nœud : sa stratégie, pondérée par son poids
 * d'atteinte ; `villain` : poids d'atteinte de l'autre siège (range adverse au nœud).
 */
export function treeGrid(view: PreflopNodeView, side: 'hero' | 'villain'): Grid {
	const reach = view.actor === 'Sb' ? [view.reach_sb, view.reach_bb] : [view.reach_bb, view.reach_sb];
	if (side === 'villain') {
		return {
			title: 'Grille 13×13 : range adverse',
			toggle: 'ma stratégie / range adverse',
			reach: true,
			actions: [],
			cells: LABELS.map((label, index) => ({
				index,
				label,
				freqs: [clamp01(reach[1][index])],
				evs: [],
				weight: 1
			}))
		};
	}
	return {
		title: 'Grille 13×13 : ta stratégie',
		toggle: 'ma stratégie / range adverse',
		reach: false,
		actions: view.actions.map((id) => ({
			id,
			label: actionShort(id),
			color: actionColor(id, view.actions)
		})),
		cells: LABELS.map((label, index) => ({
			index,
			label,
			freqs: view.freq[index],
			evs: view.ev[index],
			weight: clamp01(reach[0][index])
		}))
	};
}

/**
 * Décision lue sur deux nœuds mélangés (une action précédente rapprochée de deux tailles de
 * l'arbre, ligne « … rapprochée … » des détails) : la table d'EV est mélangée, la grille montre
 * seulement le nœud de poids ≥ 0,5 (`tree_path`). Libellé « nœud le plus proche (Relance 2 →
 * Relance 7) » pour le titre de la grille ; null sans mélange.
 */
export function nearestNodeLabel(d: DecisionAnalysis): string | null {
	if (d.quality !== 'ApproxTree' || d.tree_path === null) return null;
	if (!d.details.some((line) => line.includes(' rapprochée '))) return null;
	const path = d.tree_path === '' ? 'racine' : d.tree_path.split('/').map(actionShort).join(' → ');
	return `nœud le plus proche (${path})`;
}

/** « Toute ta range » : part de chaque action, pondérée par les combos et le poids d'atteinte. */
export function rangeShares(grid: Grid): number[] | null {
	if (grid.reach) return null;
	const shares = grid.actions.map(() => 0);
	let total = 0;
	for (const c of grid.cells) {
		const w = c.weight * classSize(c.index);
		total += w;
		c.freqs.forEach((f, j) => (shares[j] += w * f));
	}
	return total > 0 ? shares.map((s) => s / total) : null;
}

/** Case partagée au prorata (dans l'ordre des actions) ; une seule teinte pour la range adverse. */
export function cellBackground(cell: Cell, grid: Grid): string {
	const parts: [string, number][] = grid.reach
		? [
				['reach', cell.freqs[0]],
				['empty', 1 - cell.freqs[0]]
			]
		: grid.actions.map((a, j) => [a.color, cell.freqs[j] ?? 0]);
	const pct = (x: number) => Math.round(x * 1000) / 10;
	const stops: string[] = [];
	let cum = 0;
	for (const [color, f] of parts) {
		const from = pct(cum);
		cum += f;
		const to = pct(cum);
		if (to > from) stops.push(`var(--${color}) ${from}% ${to}%`);
	}
	if (stops.length === 0) return 'var(--empty)';
	if (stops.length === 1) return stops[0].replace(/ .*/, '');
	return `linear-gradient(to right, ${stops.join(', ')})`;
}

/** Panneau de détail : « AQo · relance 3,5 100 % », puis l'EV de chaque action. */
export function cellDetail(cell: Cell, grid: Grid): { head: string; lines: string[] } {
	if (grid.reach) {
		return { head: `${cell.label} · range adverse ${fmtPct(cell.freqs[0])}`, lines: [] };
	}
	let top = 0;
	cell.freqs.forEach((f, j) => {
		if (f > cell.freqs[top]) top = j;
	});
	const name = (j: number) => grid.actions[j].label.toLowerCase();
	return {
		head: `${cell.label} · ${name(top)} ${fmtPct(cell.freqs[top])}`,
		lines: grid.actions.map((_, j) => `EV ${name(j)} ${fmtEv(cell.evs[j])}`)
	};
}
