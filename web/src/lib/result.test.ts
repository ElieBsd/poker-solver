import { describe, expect, test } from 'vitest';
import {
	ACTION_LABEL,
	badge,
	gridCells,
	heroCellIndex,
	rangeShare,
	recommendedLabel,
	verdictText
} from './result';
import type { DecisionAnalysis } from './types/DecisionAnalysis';
import type { PushFoldSolution } from './types/PushFoldSolution';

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

describe('grille', () => {
	test('grid_order', () => {
		const cells = gridCells(solution(), 'SbOpen', 'hero');
		expect(cells).toHaveLength(169);
		expect(cells[0].label).toBe('AA');
		expect(cells[1].label).toBe('AKs');
		expect(cells[13].label).toBe('AKo');
		expect(cells[18].label).toBe('K9s');
		expect(cells[163].label).toBe('72o');
		expect(cells[168].label).toBe('22');
		expect(cells[18].freq).toBe(1);
		expect(cells[18].evAction).toBe(0.18);
		expect(cells[18].evFold).toBe(-0.5);
		expect(cells.every((c, i) => c.index === i)).toBe(true);
	});

	test('range_share_weights_combos', () => {
		const sol = solution();
		sol.jam.fill(0);
		sol.jam[0] = 1;
		expect(rangeShare(sol, 'SbOpen', 'hero')).toBeCloseTo(6 / 1326, 12);
		// Assortie : 4 combos ; dépareillée : 12.
		sol.jam[0] = 0;
		sol.jam[1] = 1;
		sol.jam[13] = 0.5;
		expect(rangeShare(sol, 'SbOpen', 'hero')).toBeCloseTo(10 / 1326, 12);
		sol.jam.fill(1);
		expect(rangeShare(sol, 'SbOpen', 'hero')).toBeCloseTo(1, 12);
	});

	test('villain_side', () => {
		const sol = solution();
		const cells = gridCells(sol, 'SbOpen', 'villain');
		expect(cells[0].freq).toBe(1);
		expect(cells[18].freq).toBe(0);
		expect(cells[5].evAction).toBe(-0.05);
		expect(cells[5].evFold).toBe(-1);
		expect(rangeShare(sol, 'SbOpen', 'villain')).toBeCloseTo(6 / 1326, 12);
	});

	test('BbVsJam : le héros paie, l’adversaire fait tapis', () => {
		const sol = solution();
		expect(gridCells(sol, 'BbVsJam', 'hero')[0].freq).toBe(1);
		expect(gridCells(sol, 'BbVsJam', 'hero')[0].evFold).toBe(-1);
		expect(gridCells(sol, 'BbVsJam', 'villain')[18].freq).toBe(1);
		expect(gridCells(sol, 'BbVsJam', 'villain')[18].evFold).toBe(-0.5);
	});

	test('case du héros', () => {
		expect(heroCellIndex('K9s')).toBe(18);
		expect(heroCellIndex('AKo')).toBe(13);
		expect(heroCellIndex('22')).toBe(168);
		expect(heroCellIndex('??')).toBe(-1);
	});
});
