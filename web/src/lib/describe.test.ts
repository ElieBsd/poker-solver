import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, test } from 'vitest';
import { guideText, reviewLines, speakerTitle, summaryText } from './describe';
import { initEngine, parseLine } from './engine';
import type { HandSummary } from './types/HandSummary';
import type { SessionCtx } from './types/SessionCtx';

const NNBSP = ' ';

// Contexte de la main A (spec § 5.7) et de la main B.
const ctxA: SessionCtx = {
	players: ['Héros', 'Léa', 'Marc'],
	hero: 0,
	stacks: [6400, 4150, 9800],
	levels: [{ sb: 100, bb: 200 }],
	level_index: 0,
	default_button: 0
};
const ctxB: SessionCtx = {
	players: ['Héros', 'Marc'],
	hero: 0,
	stacks: [3600, 8000],
	levels: [{ sb: 200, bb: 400 }],
	level_index: 0,
	default_button: 0
};

beforeAll(async () => {
	// Module réel, construit par scripts/build-wasm.sh.
	await initEngine(readFileSync(join(import.meta.dirname, './engine-pkg/engine_wasm_bg.wasm')));
});

test('review of main A', () => {
	const rec = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900c').record!;
	expect(reviewLines(rec).map((l) => `${l.label}|${l.text}`)).toEqual([
		'Préflop|Héros (BTN) relance à 450 (2,25 bb) · Léa (SB) passe · Marc (BB) paie',
		`Flop|K♥ 7♠ 2♦ · pot 1${NNBSP}000 (5 bb) · Marc check · Héros mise 350 (35${NNBSP}%) · Marc paie`,
		`Turn|9♠ · pot 1${NNBSP}700 (8,5 bb) · Marc check · Héros check`,
		`River|J♣ · pot 1${NNBSP}700 (8,5 bb) · Marc mise 900 (53${NNBSP}%) · Héros paie`
	]);
});

test('guide', () => {
	expect(guideText(parseLine(ctxA, '').expect, ctxA, null)).toBe('Tes cartes ? (ex. asjd, ajo, 99)');
	const r = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900');
	expect(guideText(r.expect, ctxA, r.record)).toBe(
		`À Héros de parler : [F] passer · [C] payer 900 · [nombre] relancer à… · [A] tapis 5${NNBSP}600`
	);
	expect(guideText(parseLine(ctxA, 'basjd450fc').expect, ctxA, null)).toBe('Flop ? (3 cartes)');
});

describe('review details', () => {
	test('heads-up: the button is the small blind, implicit fold hidden', () => {
		const rec = parseLine(ctxB, 's k9s a').record!;
		expect(reviewLines(rec).map((l) => `${l.label}|${l.text}`)).toEqual([
			`Préflop|Héros (SB) tapis 3${NNBSP}600`
		]);
	});

	test('postflop raise shows its share of pot plus call, like the p input', () => {
		const rec = parseLine(ctxA, 'basjd450fckh7s2dx350 1000').record!;
		expect(reviewLines(rec)[1].text).toBe(
			`K♥ 7♠ 2♦ · pot 1${NNBSP}000 (5 bb) · Marc check · Héros mise 350 (35${NNBSP}%) · Marc relance à 1${NNBSP}000 (38${NNBSP}%)`
		);
	});

	test('nothing typed preflop: no line', () => {
		expect(reviewLines(parseLine(ctxA, 'asjd').record!)).toEqual([]);
	});
});

test('speaker title', () => {
	expect(speakerTitle(1, ctxA, null)).toBe('À Léa de parler');
	const rec = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900').record;
	expect(speakerTitle(0, ctxA, rec)).toBe('À Héros de parler');
});

describe('guide details', () => {
	const guide = (ctx: SessionCtx, line: string) => {
		const r = parseLine(ctx, line);
		return guideText(r.expect, ctx, r.record);
	};

	test('no bet to face', () => {
		expect(guide(ctxA, 'basjd450fckh7s2d')).toBe(
			`À Marc de parler : [X] check · [nombre] miser… · [A] tapis 9${NNBSP}350`
		);
	});

	test('board, outcome, done', () => {
		expect(guide(ctxA, 'basjd450fckh7s2dx350c')).toBe('Turn ? (1 carte)');
		expect(guide(ctxA, 'basjd450fckh7s2dx350c9sxx')).toBe('River ? (1 carte)');
		expect(guide(ctxA, 'basjd450fckh7s2dx350c9sxxjc900c')).toBe(
			'Résultat ? [G] gagné · [P] perdu · [E] égalité'
		);
		expect(guide(ctxA, 'basjd450fckh7s2dx350c9sxxjc900cg')).toBe('Main terminée');
	});

	test('a player who cannot raise is only offered fold and call', () => {
		// Héros (BB, 3 600) face au tapis de Marc (8 000) : payer le met à tapis.
		expect(guide(ctxB, 'g k9s a')).toBe(`À Héros de parler : [F] passer · [C] payer 3${NNBSP}200`);
	});
});

describe('summaryText', () => {
	const hand = (over: Partial<HandSummary>): HandSummary => ({
		id: 1,
		seq: 1,
		canonical: 's K9s a',
		is_draft: false,
		headline: { best: ['jam'], ev_loss_bb: 0, quality: 'ApproxModel' },
		...over
	});

	test('recommended move, unsigned EV lost, badge', () => {
		expect(summaryText(hand({}))).toBe('Tapis · EV perdue 0,00 bb · ≈ Approché (modèle tapis/passe)');
		expect(
			summaryText(hand({ headline: { best: ['fold'], ev_loss_bb: 1.0576, quality: 'Exact' } }))
		).toBe('Passer · EV perdue 1,06 bb · ✓ Exact · tapis/passe');
		expect(
			summaryText(hand({ headline: { best: ['call'], ev_loss_bb: -0.000001, quality: 'Exact' } }))
		).toBe('Payer · EV perdue 0,00 bb · ✓ Exact · tapis/passe');
	});

	test('indifference and play outside the model', () => {
		expect(
			summaryText(hand({ headline: { best: ['jam', 'fold'], ev_loss_bb: 0, quality: 'Exact' } }))
		).toBe('Tapis ou passer · EV perdue 0,00 bb · ✓ Exact · tapis/passe');
		expect(
			summaryText(
				hand({ headline: { best: ['call', 'fold'], ev_loss_bb: null, quality: 'ApproxModel' } })
			)
		).toBe('Payer ou passer · ≈ Approché (modèle tapis/passe)');
	});

	test('preflop tree moves: check, limp, raise size, three-way indifference', () => {
		const tree = (best: string[], ev_loss_bb: number | null = 0) =>
			summaryText(hand({ headline: { best, ev_loss_bb, quality: 'ApproxTree' } }));
		expect(tree(['check'])).toBe('Check · EV perdue 0,00 bb · ≈ Approché (arbre préflop)');
		expect(tree(['limp'], 0.5)).toBe('Limp · EV perdue 0,50 bb · ≈ Approché (arbre préflop)');
		expect(tree(['raise:3.5'])).toBe(
			'Relance à 3,5 bb · EV perdue 0,00 bb · ≈ Approché (arbre préflop)'
		);
		expect(tree(['raise:16.1', 'jam'])).toBe(
			'Relance à 16,1 bb ou tapis · EV perdue 0,00 bb · ≈ Approché (arbre préflop)'
		);
		expect(tree(['call', 'raise:2', 'fold'])).toBe(
			'Payer, relance à 2 bb ou passer · EV perdue 0,00 bb · ≈ Approché (arbre préflop)'
		);
	});

	test('no reference, draft, no decision', () => {
		expect(
			summaryText(hand({ headline: { best: [], ev_loss_bb: null, quality: 'NoReference' } }))
		).toBe('Pas de référence');
		expect(summaryText(hand({ is_draft: true, headline: null }))).toBe('brouillon');
		expect(summaryText(hand({ headline: null }))).toBe('Pas de référence');
	});
});
