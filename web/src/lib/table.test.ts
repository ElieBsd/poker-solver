import { beforeAll, describe, expect, test } from 'vitest';
import { parseLine, parseOrError } from './engine';
import {
	assumedSuits,
	cardName,
	decisionView,
	heroPosition,
	pendingCards,
	pickState,
	PICKER_RANKS,
	PICKER_SUITS,
	sidePots,
	tableView
} from './table';
import { ctxA, ctxB, loadEngine } from './test-utils';
import type { ParseResult } from './types/ParseResult';
import type { SessionCtx } from './types/SessionCtx';

beforeAll(loadEngine);

const view = (line: string, ctx = ctxA) => tableView(ctx, line, parseLine(ctx, line))!;

describe('tableView', () => {
	test('empty line: blinds posted from the session context', () => {
		const v = view('');
		expect(v.seats.map((s) => s.position)).toEqual(['BTN', 'SB', 'BB']);
		expect(v.seats.map((s) => s.slot)).toEqual(['bottom', 'top-left', 'top-right']);
		expect(v.seats.map((s) => s.bet)).toEqual([0, 100, 200]);
		expect(v.seats.map((s) => s.stack)).toEqual([6400, 4050, 9600]);
		expect(v.seats.filter((s) => s.dealer).map((s) => s.seat)).toEqual([0]);
		expect(v.pot).toBeNull();
		expect(v.total).toBe(300);
		expect(v.seats.some((s) => s.toAct)).toBe(false);
		expect(v.stage).toBe('cards');
		expect(v.seats[0].cards).toEqual([null, null]);
	});
	test('flop bet: implicit folds are not drawn', () => {
		const v = view('basjd450cckh7s2dx600');
		expect(v.seats.filter((s) => s.toAct).map((s) => s.seat)).toEqual([0]);
		expect(v.seats.map((s) => s.stack)).toEqual([5950, 3700, 8750]);
		expect(v.seats.map((s) => s.bet)).toEqual([0, 0, 600]);
		expect(v.seats.map((s) => s.lastAction)).toEqual([null, 'Check', 'Mise']);
		expect(v.seats.some((s) => s.folded)).toBe(false);
		expect([v.pot, v.total]).toEqual([1350, 1950]);
		expect(v.board.map((c) => c?.card ?? null)).toEqual(['Kh', '7s', '2d', null, null]);
		expect(v.streetLabel).toBe('Flop');
	});
	test('an error shows the state before the faulty token', () => {
		const v = view('basjd450cckh7s2dx600 x');
		expect(v.beforeError).toBe(true);
		expect({ ...v, beforeError: false }).toEqual(view('basjd450cckh7s2dx600'));
	});
	test('flop being typed: cards pending, third slot empty, nobody to act', () => {
		const v = view('basjd450cckh7s');
		expect(v.board).toEqual([
			{ card: 'Kh', assumed: false, pending: true },
			{ card: '7s', assumed: false, pending: true },
			null,
			null,
			null
		]);
		expect(v.pending).toEqual(['Kh', '7s']);
		expect([v.stage, v.boardTarget, v.pot, v.total]).toEqual(['board', 3, 1350, 1350]);
		expect(v.seats.some((s) => s.toAct)).toBe(false);
	});
	test('a street that has just closed gathers the bets', () => {
		// spec § 9.1
		const v = view('basjd450cc');
		expect(v.seats.map((s) => s.bet)).toEqual([0, 0, 0]);
		expect(v.seats.map((s) => s.lastAction)).toEqual([null, null, null]);
		expect([v.pot, v.total, v.streetLabel]).toEqual([1350, 1350, 'Flop']);
	});
	test('assumed suits from a class and a short flop', () => {
		const v = view('b ajo 450 c c / K72r');
		expect(v.seats[0].cards).toEqual([
			{ card: 'As', assumed: true, pending: false },
			{ card: 'Jh', assumed: true, pending: false }
		]);
		expect(v.board.slice(0, 3).every((c) => c?.assumed)).toBe(true);
		expect(v.assumed).toEqual(['As', 'Jh', 'Ks', '7h', '2d']);
		expect(v.used).toEqual([]);
	});
	test('side pots by stack levels', () => {
		const v = view('b asjd a c c');
		expect([v.seats[0].allIn, v.seats[1].allIn, v.seats[2].allIn]).toEqual([true, true, false]);
		expect(v.pots).toEqual([12450, 4500]);
		expect(v.pot).toBe(16950);
	});
	test('side pots only split the gathered chips, not the bets of an open street', () => {
		const v = view('b asjd 450 c c / kh7s2d a c');
		expect(v.seats.map((s) => s.bet)).toEqual([0, 3700, 3700]);
		expect([v.pot, v.total, v.pots]).toEqual([1350, 8750, []]);
	});
	test('the uncalled part of a bet goes back', () => {
		const v = view('b asjd a c f');
		expect(v.seats[0].stack).toBe(2250);
		expect([v.pot, v.pots]).toEqual([8500, []]);
		expect([v.seats[2].folded, v.seats[2].lastAction, v.seats[2].cards]).toEqual([
			true,
			'Passe',
			null
		]);
	});
	test('showdown: shown cards face up', () => {
		const v = view('b asjd 450 c c / kh7s2d x x x / 9s x x x / jc x x x v qhqd');
		expect([v.stage, v.centre]).toEqual(['showdown', 'Abattage']);
		expect(v.seats[1].cards).toEqual([
			{ card: 'Qh', assumed: false, pending: false },
			{ card: 'Qd', assumed: false, pending: false }
		]);
		expect(v.seats[2].cards).toBe('backs');
		expect(v.used).toEqual(
			expect.arrayContaining(['As', 'Jd', 'Kh', '7s', '2d', '9s', 'Jc', 'Qh', 'Qd'])
		);
	});
	test('hand over: final stacks and the hero outcome', () => {
		const v = view('basjd450fckh7s2dx350c9sxxjc900cg');
		expect([v.stage, v.centre]).toEqual(['done', 'Main terminée']);
		expect(v.seats.map((s) => s.stack)).toEqual([8200, 4050, 8100]);
		expect(v.seats[0].outcome).toBe('Gagné');
	});
	test('heads-up: hero at the bottom, opponent at the top', () => {
		const v = view('', ctxB);
		expect(v.seats.map((s) => [s.slot, s.position, s.bet])).toEqual([
			['bottom', 'SB', 200],
			['top', 'BB', 400]
		]);
		expect(v.seats[0].dealer).toBe(true);
	});
	test('hero first card being typed', () => {
		const v = view('b As');
		expect(v.seats[0].cards).toEqual([{ card: 'As', assumed: false, pending: true }, null]);
		expect(v.pending).toEqual(['As']);
	});
	test('open preflop street with a record: raise and call labels, no central pot', () => {
		const v = view('basjd450');
		expect(v.seats.map((s) => s.bet)).toEqual([450, 100, 200]);
		expect(v.seats.map((s) => s.lastAction)).toEqual(['Relance', null, null]);
		expect(v.seats.filter((s) => s.toAct).map((s) => s.seat)).toEqual([1]);
		expect([v.stage, v.streetLabel, v.pot, v.total]).toEqual(['action', 'Préflop', null, 750]);
		const called = view('basjd450c');
		expect(called.seats.map((s) => s.bet)).toEqual([450, 450, 200]);
		expect(called.seats.map((s) => s.lastAction)).toEqual(['Relance', 'Paie', null]);
	});
	test('turn and river expected: board target', () => {
		const turn = view('basjd450cckh7s2dx600cf');
		expect([turn.stage, turn.streetLabel, turn.boardTarget]).toEqual(['board', 'Turn', 4]);
		const river = view('basjd450cckh7s2dx600cf9sxx');
		expect([river.stage, river.streetLabel, river.boardTarget]).toEqual(['board', 'River', 5]);
		expect(river.board.map((c) => c?.card ?? null)).toEqual(['Kh', '7s', '2d', '9s', null]);
	});
	test('invalid context gives no table', () => {
		// Review Focus 4
		const ctx = { ...ctxB, players: ['Héros'], stacks: [11600] };
		expect(tableView(ctx, '', parseLine(ctx, ''))).toBeNull();
		expect(tableView(ctxA, 'x', null)).toBeNull();
	});
});

describe('decisionView', () => {
	// Main A jouée, héros : préflop 450, flop 350, turn check, river paie. Analysée une fois le
	// module chargé (le `beforeAll` du fichier passe avant celui-ci).
	let handA: ParseResult;
	beforeAll(() => {
		handA = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900cg');
	});
	test('decision view: preflop, before the hero opens', () => {
		const v = decisionView(handA.record!, handA.canonical, 0)!;
		expect(v.seats.map((s) => s.bet)).toEqual([0, 100, 200]);
		expect([v.pot, v.total, v.seats[0].toAct, v.seats[0].stack]).toEqual([null, 300, true, 6400]);
		expect([v.seats[1].cards, v.seats[2].cards]).toEqual(['backs', 'backs']);
	});
	test('decision view: flop, Marc has checked', () => {
		const v = decisionView(handA.record!, handA.canonical, 1)!;
		expect(v.board.map((c) => c?.card ?? null)).toEqual(['Kh', '7s', '2d', null, null]);
		expect([v.pot, v.seats[2].lastAction, v.seats[1].folded, v.seats[0].stack]).toEqual([
			1000,
			'Check',
			true,
			5950
		]);
	});
	test('decision view: river, facing 900; shown cards stay hidden', () => {
		const v = decisionView(handA.record!, handA.canonical, 3)!;
		expect([v.seats[2].bet, v.pot, v.total]).toEqual([900, 1700, 2600]);
		expect(v.centre).toBeNull();
		expect(decisionView(handA.record!, handA.canonical, 4)).toBeNull();
		const shown = parseLine(ctxA, 'b asjd 450 c c / kh7s2d x x x / 9s x x x / jc x x x v qhqd g');
		expect(decisionView(shown.record!, shown.canonical, 3)!.seats[1].cards).toBe('backs');
	});
	test('second decision on the same street, and the same spot when it is an implicit fold', () => {
		// Héros relance, Léa paie, Marc sur-relance : le héros reparle au préflop. `b asjd 450 c
		// 1500` le fait passer par complétion (action implicite), `… c c` le fait payer.
		const played = parseLine(ctxA, 'b asjd 450 c 1500 c c');
		const v = decisionView(played.record!, played.canonical, 1)!;
		expect(v.seats.map((s) => s.bet)).toEqual([450, 450, 1500]);
		expect(v.seats.map((s) => s.lastAction)).toEqual(['Relance', 'Paie', 'Relance']);
		expect(v.seats.filter((s) => s.toAct).map((s) => s.seat)).toEqual([0]);
		expect(v.seats.some((s) => s.folded)).toBe(false);
		expect([v.pot, v.total, v.seats[0].stack]).toEqual([null, 2400, 5950]);
		const implicit = parseLine(ctxA, 'b asjd 450 c 1500');
		expect(implicit.record!.streets[0].actions[3]).toMatchObject({ seat: 0, implicit: true });
		expect(decisionView(implicit.record!, implicit.canonical, 1)).toEqual(v);
		expect(decisionView(implicit.record!, implicit.canonical, 2)).toBeNull();
	});
	test('heads-up push/fold: the SB jams, the BB faces the jam', () => {
		const jam = parseLine(ctxB, 's k9s a');
		const sb = decisionView(jam.record!, jam.canonical, 0)!;
		expect(sb.seats.map((s) => s.position)).toEqual(['SB', 'BB']);
		expect(sb.seats.map((s) => s.bet)).toEqual([200, 400]);
		expect([sb.pot, sb.total, sb.seats[0].stack, sb.seats[0].toAct]).toEqual([null, 600, 3400, true]);
		expect(sb.seats[1].cards).toBe('backs');
		const call = parseLine(ctxB, 'g k9s a c');
		const bb = decisionView(call.record!, call.canonical, 0)!;
		expect(bb.seats.map((s) => s.bet)).toEqual([400, 8000]);
		expect([bb.seats[1].lastAction, bb.seats[1].allIn, bb.seats[0].stack]).toEqual(['Tapis', true, 3200]);
		expect(bb.seats[0].toAct).toBe(true);
	});
});

describe('parseOrError', () => {
	test('the result, or the message instead of an exception', () => {
		expect(parseOrError(ctxA, 'basjd')).toEqual({ result: parseLine(ctxA, 'basjd'), error: '' });
		const bad = parseOrError({} as SessionCtx, 'basjd');
		expect(bad.result).toBeNull();
		expect(bad.error).not.toBe('');
	});
});

describe('pendingCards', () => {
	test('flop cards typed so far, separators skipped', () => {
		expect(pendingCards('basjd450cc/kh 7s', { Board: { street: 'Flop', missing: 1 } })).toEqual([
			'Kh',
			'7s'
		]);
	});
	test('hero first card', () => {
		expect(pendingCards('b td', 'HeroCards')).toEqual(['Td']);
		expect(pendingCards('b', 'HeroCards')).toEqual([]);
	});
	test('shown card after a final v', () => {
		expect(pendingCards('… x x x v qh', 'Outcome')).toEqual(['Qh']);
	});
});

describe('sidePots', () => {
	test('one pot per stack level', () => {
		expect(sidePots([6400, 4150, 6400], [true, true, true])).toEqual([12450, 4500]);
	});
	test('a level only one live seat reached is left out', () => {
		expect(sidePots([6400, 4150, 200], [true, true, false])).toEqual([8500]);
	});
});

describe('assumedSuits', () => {
	test('hero class and short flop', () => {
		expect(assumedSuits('b AJo 450 c c / K72r')).toEqual({ hero: true, flop: true });
		expect(assumedSuits('b AsJd 450')).toEqual({ hero: false, flop: false });
		expect(assumedSuits('s 99 a')).toEqual({ hero: true, flop: false });
	});
});

describe('heroPosition', () => {
	test('from the head letter, else the default button', () => {
		expect(heroPosition('', ctxA)).toBe('BTN');
		expect(heroPosition('g', ctxA)).toBe('BB');
		expect(heroPosition('s', ctxB)).toBe('SB');
	});
});

describe('pickState', () => {
	test('pending, used, assumed, available', () => {
		const v = view('basjd450cckh7s');
		expect(pickState(v, '7s')).toBe('pending');
		expect(pickState(v, 'As')).toBe('used');
		expect(pickState(v, 'Qh')).toBe('available');
		expect(pickState(view('b ajo 450 c c / K72r'), 'Ks')).toBe('assumed');
		expect(pickState(null, 'As')).toBe('available');
	});
});

describe('picker labels', () => {
	test('card names', () => {
		expect(cardName('As')).toBe('As de pique');
		expect(cardName('Kh')).toBe('Roi de cœur');
		expect(cardName('Qd')).toBe('Dame de carreau');
		expect(cardName('Jc')).toBe('Valet de trèfle');
		expect(cardName('Ts')).toBe('Dix de pique');
		expect(cardName('2c')).toBe('Deux de trèfle');
	});
	test('ranks and suit rows', () => {
		expect(PICKER_RANKS).toBe('AKQJT98765432');
		expect(PICKER_SUITS.map((s) => `${s.suit}${s.symbol}${s.row}`)).toEqual([
			's♠Piques',
			'h♥Cœurs',
			'd♦Carreaux',
			'c♣Trèfles'
		]);
	});
});
