import { beforeAll, describe, expect, test } from 'vitest';
import { parseLine } from './engine';
import {
	ACTION_LABEL,
	actionColor,
	badge,
	cellBackground,
	cellDetail,
	contextLine,
	heroCellIndex,
	nearestNodeLabel,
	pushFoldGrid,
	rangeShares,
	recommendedLabel,
	treeGrid,
	verdictText
} from './result';
import { ctxB, loadEngine } from './test-utils';
import type { DecisionAnalysis } from './types/DecisionAnalysis';
import type { PreflopNodeView } from './types/PreflopNodeView';
import type { PushFoldSolution } from './types/PushFoldSolution';

beforeAll(loadEngine);

const NNBSP = ' ';

// Décision de la main B, telle que le serveur la renvoie (relevé du 2026-12-03).
const mainB: DecisionAnalysis = {
	idx: 0,
	street: 'Preflop',
	seat: 0,
	played: 'jam',
	node: 'SbOpen',
	stack_bb: 9,
	sb_post_bb: 0.5,
	hero_class: 'K9s',
	actions: [
		{ action: 'jam', ev_bb: 0.5576351881027222, gto_freq: 1 },
		{ action: 'fold', ev_bb: -0.5, gto_freq: 0 }
	],
	best: ['jam'],
	ev_loss_bb: 0,
	quality: 'ApproxModel',
	reason: null,
	note: null,
	exploitability_bb: 9.738407785557512e-8,
	details: [],
	stability_bb: null,
	tree_path: null
};

// Solution construite à la main : tapis avec K9s (case 18) seulement, call avec AA seulement.
function solution(): PushFoldSolution {
	const zeros = () => Array<number>(169).fill(0);
	const jam = zeros();
	jam[18] = 1;
	const call = zeros();
	call[0] = 1;
	return {
		stack_bb: 9,
		sb_post_bb: 0.5,
		jam,
		call,
		ev_jam: zeros().map((_, i) => i / 100),
		ev_call: zeros().map((_, i) => -i / 100),
		ev_fold_sb: -0.5,
		ev_fold_bb: -1,
		sb_value_bb: 0,
		exploitability_bb: 1e-7,
		iterations: 100
	};
}

describe('coup recommandé', () => {
	test('recommended_single', () => {
		expect(recommendedLabel(mainB)).toBe('TAPIS');
		expect(recommendedLabel({ ...mainB, best: ['fold'] })).toBe('PASSER');
		expect(recommendedLabel({ ...mainB, node: 'BbVsJam', best: ['call'] })).toBe('PAYER');
	});

	test('recommended_indifferent', () => {
		expect(recommendedLabel({ ...mainB, best: ['jam', 'fold'], node: 'SbOpen' })).toBe(
			'TAPIS ou PASSER (indifférent)'
		);
		// Ordre du modèle, quel que soit l'ordre des EV.
		expect(recommendedLabel({ ...mainB, best: ['fold', 'jam'], node: 'SbOpen' })).toBe(
			'TAPIS ou PASSER (indifférent)'
		);
		expect(
			recommendedLabel({
				...mainB,
				node: 'BbVsJam',
				actions: [
					{ action: 'call', ev_bb: -1, gto_freq: 0.5 },
					{ action: 'fold', ev_bb: -1, gto_freq: 0.5 }
				],
				best: ['fold', 'call']
			})
		).toBe('PAYER ou PASSER (indifférent)');
	});

	test('libellés des actions', () => {
		expect(ACTION_LABEL.jam).toBe('Tapis');
		expect(ACTION_LABEL.fold).toBe('Passer');
		expect(ACTION_LABEL.call).toBe('Payer');
	});
});

describe('verdict', () => {
	test('verdict_best', () => {
		expect(verdictText(mainB)).toBe('Ton coup : tapis · ✓ Meilleur coup · EV perdue 0,00 bb');
	});

	test('verdict_loss', () => {
		expect(verdictText({ ...mainB, played: 'fold', ev_loss_bb: 1.0576 })).toBe(
			'Ton coup : passer · EV perdue 1,06 bb'
		);
	});

	test('verdict_outside_model', () => {
		const note = "Ton coup n'existe pas dans le modèle tapis/passe : pas d'EV perdue calculée.";
		expect(verdictText({ ...mainB, played: 'limp', ev_loss_bb: null, note })).toBe(
			'Ton coup : limp · ' + note
		);
	});

	test('verdict sans référence : le coup seul', () => {
		expect(
			verdictText({
				...mainB,
				played: 'raise',
				node: null,
				ev_loss_bb: null,
				quality: 'NoReference',
				reason: 'Main à 3 joueurs : analyse prévue en V2.'
			})
		).toBe('Ton coup : relance');
	});

	test('EV perdue de 0,01 bb : encore meilleur coup', () => {
		expect(verdictText({ ...mainB, ev_loss_bb: 0.01 })).toBe(
			'Ton coup : tapis · ✓ Meilleur coup · EV perdue 0,01 bb'
		);
	});
});

describe('badge', () => {
	test('badge_labels', () => {
		const exact = badge({ ...mainB, quality: 'Exact', stack_bb: 5 });
		expect(exact.label).toBe('✓ Exact · tapis/passe');
		expect(exact.tooltip).toBe('Exploitabilité de la solution : 9,7 × 10⁻⁸ bb');

		const approx = badge(mainB);
		expect(approx.label).toBe('≈ Approché (modèle tapis/passe)');
		expect(approx.tooltip).toContain('9,7 × 10⁻⁸ bb');
		expect(approx.tooltip).toContain(
			'Entre 7 et 12 bb, le jeu complet inclut limp et relance : résultat indicatif.'
		);

		const reason = 'Main à 3 joueurs : analyse prévue en V2.';
		const none = badge({ ...mainB, quality: 'NoReference', reason, exploitability_bb: null });
		expect(none.label).toBe('Pas de référence');
		expect(none.tooltip).toBe(reason);
	});

	test('exploitabilité nulle', () => {
		expect(badge({ ...mainB, quality: 'Exact', exploitability_bb: 0 }).tooltip).toBe(
			'Exploitabilité de la solution : 0 bb'
		);
	});
});

describe('grille tapis/passe', () => {
	test('grid_order', () => {
		const grid = pushFoldGrid(solution(), 'SbOpen', 'hero');
		const cells = grid.cells;
		expect(cells).toHaveLength(169);
		expect(cells[0].label).toBe('AA');
		expect(cells[1].label).toBe('AKs');
		expect(cells[13].label).toBe('AKo');
		expect(cells[18].label).toBe('K9s');
		expect(cells[163].label).toBe('72o');
		expect(cells[168].label).toBe('22');
		expect(grid.actions.map((a) => a.id)).toEqual(['jam', 'fold']);
		expect(cells[18].freqs).toEqual([1, 0]);
		expect(cells[18].evs).toEqual([0.18, -0.5]);
		expect(cells.every((c, i) => c.index === i && c.weight === 1)).toBe(true);
		expect(grid.title).toBe('Grille 13×13 : ta range de tapis');
		expect(grid.toggle).toBe('ma range / range adverse');
	});

	test('range_share_weights_combos', () => {
		const sol = solution();
		sol.jam.fill(0);
		sol.jam[0] = 1;
		const share = () => rangeShares(pushFoldGrid(sol, 'SbOpen', 'hero'))![0];
		expect(share()).toBeCloseTo(6 / 1326, 12);
		// Assortie : 4 combos ; dépareillée : 12.
		sol.jam[0] = 0;
		sol.jam[1] = 1;
		sol.jam[13] = 0.5;
		expect(share()).toBeCloseTo(10 / 1326, 12);
		sol.jam.fill(1);
		expect(share()).toBeCloseTo(1, 12);
		expect(rangeShares(pushFoldGrid(sol, 'SbOpen', 'hero'))![1]).toBeCloseTo(0, 12);
	});

	test('villain_side', () => {
		const grid = pushFoldGrid(solution(), 'SbOpen', 'villain');
		expect(grid.title).toBe('Grille 13×13 : range adverse pour payer');
		expect(grid.actions.map((a) => a.id)).toEqual(['call', 'fold']);
		expect(grid.cells[0].freqs[0]).toBe(1);
		expect(grid.cells[18].freqs[0]).toBe(0);
		expect(grid.cells[5].evs).toEqual([-0.05, -1]);
		expect(rangeShares(grid)![0]).toBeCloseTo(6 / 1326, 12);
	});

	test('BbVsJam : le héros paie, l’adversaire fait tapis', () => {
		const sol = solution();
		const hero = pushFoldGrid(sol, 'BbVsJam', 'hero');
		expect(hero.title).toBe('Grille 13×13 : ta range pour payer');
		expect(hero.cells[0].freqs).toEqual([1, 0]);
		expect(hero.cells[0].evs[1]).toBe(-1);
		const villain = pushFoldGrid(sol, 'BbVsJam', 'villain');
		expect(villain.cells[18].freqs[0]).toBe(1);
		expect(villain.cells[18].evs[1]).toBe(-0.5);
	});

	test('case du héros', () => {
		expect(heroCellIndex('K9s')).toBe(18);
		expect(heroCellIndex('AKo')).toBe(13);
		expect(heroCellIndex('22')).toBe(168);
		expect(heroCellIndex('??')).toBe(-1);
	});
});

// Nœud `BbVsLimp` construit à la main : la BB (acteur) checke tout sauf AA (tapis) et AKs
// (moitié relance à 3,5, moitié check) ; la SB a limpé avec toutes ses mains sauf 22.
function bbVsLimp(): PreflopNodeView {
	const rows = (f: (i: number) => number[]) => Array.from({ length: 169 }, (_, i) => f(i));
	const reachSb = Array<number>(169).fill(0.8);
	reachSb[168] = 0;
	const reachBb = Array<number>(169).fill(1);
	reachBb[0] = 0.5;
	return {
		kind: 'BbVsLimp',
		actor: 'Bb',
		actions: ['check', 'raise:3.5', 'jam'],
		freq: rows((i) => (i === 0 ? [0, 0, 1] : i === 1 ? [0.5, 0.5, 0] : [1, 0, 0])),
		ev: rows((i) => [i / 100, 1 + i / 100, 2 + i / 100]),
		reach_sb: reachSb,
		reach_bb: reachBb,
		depths: [30],
		interpolated: false,
		stability_bb: 0.05
	};
}

describe('grille de l’arbre préflop', () => {
	test('couleurs des actions : passer bleu, check/limp/payer vert, relances orange, tapis rouge', () => {
		const open = ['fold', 'limp', 'raise:2', 'raise:3', 'jam'];
		expect(open.map((a) => actionColor(a, open))).toEqual([
			'fold',
			'call',
			'raise',
			'raise-big',
			'jam'
		]);
		const vsLimp = ['check', 'raise:3.5', 'jam'];
		expect(vsLimp.map((a) => actionColor(a, vsLimp))).toEqual(['call', 'raise', 'jam']);
		expect(actionColor('call', ['fold', 'call', 'jam'])).toBe('call');
	});

	test('stratégie du héros : une colonne par action, poids d’atteinte de l’acteur', () => {
		const grid = treeGrid(bbVsLimp(), 'hero');
		expect(grid.title).toBe('Grille 13×13 : ta stratégie');
		expect(grid.toggle).toBe('ma stratégie / range adverse');
		expect(grid.reach).toBe(false);
		expect(grid.actions).toEqual([
			{ id: 'check', label: 'Check', color: 'call' },
			{ id: 'raise:3.5', label: 'Relance 3,5', color: 'raise' },
			{ id: 'jam', label: 'Tapis', color: 'jam' }
		]);
		expect(grid.cells[1].freqs).toEqual([0.5, 0.5, 0]);
		expect(grid.cells[1].evs).toEqual([0.01, 1.01, 2.01]);
		expect(grid.cells[0].weight).toBe(0.5);
		expect(grid.cells[168].weight).toBe(1);
	});

	test('case partagée au prorata, dans l’ordre des actions', () => {
		const grid = treeGrid(bbVsLimp(), 'hero');
		expect(cellBackground(grid.cells[1], grid)).toBe(
			'linear-gradient(to right, var(--call) 0% 50%, var(--raise) 50% 100%)'
		);
		const shared = { ...grid.cells[2], freqs: [0.25, 0.5, 0.25] };
		expect(cellBackground(shared, grid)).toBe(
			'linear-gradient(to right, var(--call) 0% 25%, var(--raise) 25% 75%, var(--jam) 75% 100%)'
		);
		expect(cellDetail(grid.cells[1], grid)).toEqual({
			head: `AKs · check 50${NNBSP}%`,
			lines: ['EV check +0,01 bb', 'EV relance 3,5 +1,01 bb', 'EV tapis +2,01 bb']
		});
		expect(cellDetail(grid.cells[0], grid).head).toBe(`AA · tapis 100${NNBSP}%`);
	});

	test('G : range adverse au nœud, une teinte, 0 à 100 %', () => {
		const grid = treeGrid(bbVsLimp(), 'villain');
		expect(grid.title).toBe('Grille 13×13 : range adverse');
		expect(grid.reach).toBe(true);
		expect(grid.cells[5].freqs).toEqual([0.8]);
		expect(grid.cells[168].freqs).toEqual([0]);
		expect(cellBackground(grid.cells[5], grid)).toBe(
			'linear-gradient(to right, var(--reach) 0% 80%, var(--empty) 80% 100%)'
		);
		expect(cellBackground(grid.cells[168], grid)).toBe('var(--empty)');
		expect(cellDetail(grid.cells[5], grid)).toEqual({
			head: `A9s · range adverse 80${NNBSP}%`,
			lines: []
		});
	});

	test('toute ta range : parts pondérées par les combos et le poids d’atteinte', () => {
		const shares = rangeShares(treeGrid(bbVsLimp(), 'hero'))!;
		// AA (6 combos, poids 0,5) : tapis ; AKs (4 combos) : moitié relance ; le reste check.
		const total = 1326 - 3;
		expect(shares[0]).toBeCloseTo((1326 - 6 - 2) / total, 12);
		expect(shares[1]).toBeCloseTo(2 / total, 12);
		expect(shares[2]).toBeCloseTo(3 / total, 12);
	});
});

// Décision `BbVsLimp` de l'arbre préflop (valeurs fictives).
const vsLimp: DecisionAnalysis = {
	...mainB,
	played: 'check',
	node: 'BbVsLimp',
	stack_bb: 31.5,
	hero_class: 'AQo',
	actions: [
		{ action: 'check', ev_bb: 1.1, gto_freq: 0 },
		{ action: 'raise:3.5', ev_bb: 1.52, gto_freq: 1 },
		{ action: 'jam', ev_bb: 1.31, gto_freq: 0 }
	],
	best: ['raise:3.5'],
	ev_loss_bb: 0.42,
	quality: 'ApproxTree',
	exploitability_bb: null,
	details: [],
	stability_bb: 0.05,
	tree_path: 'limp'
};

describe('nœud le plus proche (décision mélangée)', () => {
	const blendedLine = "Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre.";
	test('libellé du chemin quand une action précédente est rapprochée', () => {
		expect(nearestNodeLabel({ ...vsLimp, details: [blendedLine], tree_path: 'raise:2/raise:7' })).toBe(
			'nœud le plus proche (Relance 2 → Relance 7)'
		);
		expect(nearestNodeLabel({ ...vsLimp, details: ['x', blendedLine], tree_path: 'limp' })).toBe(
			'nœud le plus proche (Limp)'
		);
	});
	test('rien sans mélange, hors arbre ou sans chemin', () => {
		expect(nearestNodeLabel(vsLimp)).toBeNull();
		expect(nearestNodeLabel({ ...vsLimp, details: [blendedLine], tree_path: null })).toBeNull();
		expect(nearestNodeLabel({ ...vsLimp, details: [blendedLine], quality: 'Exact' })).toBeNull();
	});
});

describe('arbre préflop : coup recommandé, verdict, badge', () => {
	test('coups recommandés', () => {
		expect(recommendedLabel(vsLimp)).toBe('RELANCER À 3,5 BB');
		expect(recommendedLabel({ ...vsLimp, best: ['check'] })).toBe('CHECK');
		expect(recommendedLabel({ ...vsLimp, best: ['limp'] })).toBe('LIMP');
		expect(recommendedLabel({ ...vsLimp, best: ['raise:16.1'] })).toBe('RELANCER À 16,1 BB');
		expect(recommendedLabel({ ...vsLimp, best: ['raise:2'] })).toBe('RELANCER À 2 BB');
	});

	test('indifférences à deux et trois actions, dans l’ordre du nœud', () => {
		expect(recommendedLabel({ ...vsLimp, best: ['jam', 'raise:3.5'] })).toBe(
			'RELANCER À 3,5 BB ou TAPIS (indifférent)'
		);
		expect(recommendedLabel({ ...vsLimp, best: ['jam', 'check', 'raise:3.5'] })).toBe(
			'CHECK, RELANCER À 3,5 BB ou TAPIS (indifférent)'
		);
	});

	test('verdict : coup de l’arbre, coup rapproché avec sa note', () => {
		expect(verdictText(vsLimp)).toBe('Ton coup : check · EV perdue 0,42 bb');
		const note = "Ton coup est rapproché des tailles 2 et 3 bb de l'arbre : EV perdue approchée.";
		expect(
			verdictText({ ...vsLimp, node: 'SbOpen', played: 'raise:2.5', ev_loss_bb: 0.123, note })
		).toBe(`Ton coup : relance à 2,5 bb · EV perdue 0,12 bb · ${note}`);
	});

	test('infobulle « Approché (arbre préflop) » : stabilité, puis les détails', () => {
		const details = [
			'Tapis effectif entre deux profondeurs calculées (30 et 32,5 bb) : EV interpolées.',
			"Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre."
		];
		const b = badge({ ...vsLimp, details });
		expect(b.label).toBe('≈ Approché (arbre préflop)');
		expect(b.tooltip).toBe(
			[
				'Arbre préflop complet, postflop simplifié par groupes de mains : résultat approché. Stabilité de la solution : 0,05 bb.',
				...details
			].join('\n')
		);
		expect(badge({ ...vsLimp, stability_bb: null }).tooltip).toBe(
			'Arbre préflop complet, postflop simplifié par groupes de mains : résultat approché.'
		);
	});
});

describe('ligne de contexte', () => {
	const ctxBb = { ...ctxB, default_button: 1 };
	const ctx = (line: string, idx = 0) => {
		const record = parseLine(ctxBb, line).record!;
		return contextLine(record, { ...vsLimp, idx });
	};

	test('actions précédentes du préflop', () => {
		expect(ctx('g ajo c')).toBe('SB : limp');
		expect(ctx('g ajo 1000')).toBe('SB : relance à 2,5 bb');
		expect(ctx('g ajo a')).toBe('SB : tapis');
		expect(ctx('g ajo 1000 3500 a', 1)).toBe(
			'SB : relance à 2,5 bb · BB : relance à 8,75 bb · SB : tapis'
		);
	});

	test('première action de la SB, décision postflop : rien', () => {
		expect(contextLine(parseLine(ctxB, 's ajo a').record!, vsLimp)).toBe('');
		const record = parseLine(ctxBb, 'g ajo c').record!;
		expect(contextLine(record, { ...vsLimp, street: 'Flop' })).toBe('');
	});
});
