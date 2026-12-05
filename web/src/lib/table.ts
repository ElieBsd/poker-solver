// Table de l'écran de saisie : rendu pur du résultat de `parse_line` (spec interface table § 3),
// plus les états du sélecteur de cartes (§ 4). Aucune règle de jeu refaite ici : les montants
// viennent du `record`, la table ne fait que les répartir (mises, pot, pots annexes).
import { STREET_LABEL } from '#lib/describe.ts';
import { parseLine } from '#lib/engine.ts';
import type { Action } from '#lib/types/Action.ts';
import type { Expect } from '#lib/types/Expect.ts';
import type { HandRecord } from '#lib/types/HandRecord.ts';
import type { ParseResult } from '#lib/types/ParseResult.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';
import type { Street } from '#lib/types/Street.ts';

export type Slot = 'bottom' | 'top' | 'top-left' | 'top-right';
export type LastAction = 'Passe' | 'Check' | 'Paie' | 'Mise' | 'Relance' | 'Tapis';
export type SeatPosition = 'BTN' | 'SB' | 'BB';
/** `card` comme dans la forme canonique : « Kh ». */
export type TableCard = { card: string; assumed: boolean; pending: boolean };
export type TableSeat = {
	seat: number;
	slot: Slot;
	name: string;
	position: SeatPosition;
	/** Tapis restant (`final_stacks` au stade 'done'). */
	stack: number;
	/** Engagé sur la street courante ; 0 = rien devant le siège. */
	bet: number;
	lastAction: LastAction | null;
	folded: boolean;
	allIn: boolean;
	toAct: boolean;
	hero: boolean;
	dealer: boolean;
	/**
	 * Héros : 2 emplacements (null = en creux) ; adversaire : cartes montrées, 'backs',
	 * null si couché.
	 */
	cards: (TableCard | null)[] | 'backs' | null;
	/** Héros au stade 'done' seulement. */
	outcome: 'Gagné' | 'Perdu' | 'Égalité' | null;
};
export type TableView = {
	/** Indexé par siège. */
	seats: TableSeat[];
	bb: number;
	stage: 'cards' | 'action' | 'board' | 'showdown' | 'done';
	/** Street attendue au stade 'board', sinon la dernière street du record. */
	streetLabel: string;
	/** Toujours 5 emplacements. */
	board: (TableCard | null)[];
	/** Cartes du board après la street attendue (3, 4, 5) au stade 'board', sinon le board connu. */
	boardTarget: number;
	/** Pot central ; null au préflop tant que la street est ouverte. */
	pot: number | null;
	/** Pot + mises de la street. */
	total: number;
	/** [principal, annexe…] s'il y en a plus d'un, sinon []. */
	pots: number[];
	centre: 'Abattage' | 'Main terminée' | null;
	beforeError: boolean;
	/** Cartes en cours, dans l'ordre de la ligne. */
	pending: string[];
	/** Cartes utilisées pour le sélecteur (§ 4.2). */
	used: string[];
	/** Cartes aux couleurs supposées. */
	assumed: string[];
};

const CARD = '[2-9tjqka][shdc]';
const SEP = '[\\s/]*';
const TRAILING_CARD = new RegExp(`(${CARD})${SEP}$`, 'i');
const SHOWN_CARD = new RegExp(`v${SEP}(${CARD})${SEP}$`, 'i');

/** « kh » → « Kh ». */
function normCard(text: string): string {
	return text[0].toUpperCase() + text[1].toLowerCase();
}

/** Jusqu'à `max` cartes en fin de ligne, séparateurs sautés, dans l'ordre de la ligne. */
function trailingCards(line: string, max: number): string[] {
	const cards: string[] = [];
	let rest = line;
	while (cards.length < max) {
		const m = TRAILING_CARD.exec(rest);
		if (!m) break;
		cards.unshift(normCard(m[1]));
		rest = rest.slice(0, m.index);
	}
	return cards;
}

/**
 * Cartes tapées que le moteur garde en attente (absentes du `record`) : flop incomplet, première
 * carte du héros, première carte montrée après un `v` final.
 */
export function pendingCards(line: string, expect: Expect): string[] {
	if (expect === 'HeroCards') return trailingCards(line, 1);
	if (expect === 'Outcome') {
		const m = SHOWN_CARD.exec(line);
		return m ? [normCard(m[1])] : [];
	}
	if (typeof expect === 'object' && 'Board' in expect) {
		const { street, missing } = expect.Board;
		const count = (street === 'Flop' ? 3 : 1) - missing;
		return count > 0 ? trailingCards(line, count) : [];
	}
	return [];
}

/**
 * Couleurs choisies par le moteur, repérées dans la forme canonique : jeton du héros en classe
 * (`K9s`, `AJo`, `99`) et flop abrégé (`K72r`, `K72m`).
 */
export function assumedSuits(canonical: string): { hero: boolean; flop: boolean } {
	const cut = canonical.indexOf(' / ');
	const head = (cut < 0 ? canonical : canonical.slice(0, cut)).split(' ').filter(Boolean);
	let i = 0;
	if (/^[bsg]$/.test(head[i] ?? '')) i++;
	while (/^[mvn]\d/.test(head[i] ?? '')) i++;
	return {
		hero: /^[2-9TJQKA]{2}[so]?$/.test(head[i] ?? ''),
		flop: cut >= 0 && /^[2-9TJQKA]{3}[rm]/.test(canonical.slice(cut + 3))
	};
}

/**
 * Pots par paliers de tapis : un palier par contribution distincte d'un siège vivant ; chaque
 * siège (couché compris) y verse sa part entre le palier précédent et celui-ci. Un palier atteint
 * par un seul siège vivant est une mise non payée : exclu.
 */
export function sidePots(contributions: number[], live: boolean[]): number[] {
	const levels = [...new Set(contributions.filter((c, i) => live[i] && c > 0))].sort(
		(a, b) => a - b
	);
	const pots: number[] = [];
	let previous = 0;
	for (const level of levels) {
		const reached = contributions.filter((c, i) => live[i] && c >= level).length;
		if (reached >= 2) {
			const share = (c: number) => Math.min(Math.max(c - previous, 0), level - previous);
			pots.push(contributions.reduce((sum, c) => sum + share(c), 0));
		}
		previous = level;
	}
	return pots;
}

export type PickState = 'available' | 'used' | 'pending' | 'assumed';

export function pickState(view: TableView | null, card: string): PickState {
	if (!view) return 'available';
	if (view.pending.includes(card)) return 'pending';
	if (view.used.includes(card)) return 'used';
	if (view.assumed.includes(card)) return 'assumed';
	return 'available';
}

/** À 2 joueurs, le bouton est la petite blinde (comme `positionLabel`). */
function positionOf(seat: number, button: number, n: number): SeatPosition {
	const offset = (seat - button + n) % n;
	if (n === 2) return offset === 0 ? 'SB' : 'BB';
	return (['BTN', 'SB', 'BB'] as const)[offset] ?? 'BB';
}

/** Position que donnera la ligne : lettre d'entête de la forme canonique, sinon bouton par défaut. */
export function heroPosition(canonical: string, ctx: SessionCtx): SeatPosition {
	const letter = canonical[0];
	if (ctx.players.length === 2) {
		if (letter === 's') return 'SB';
		if (letter === 'g') return 'BB';
	} else {
		if (letter === 'b') return 'BTN';
		if (letter === 's') return 'SB';
		if (letter === 'g') return 'BB';
	}
	return positionOf(ctx.hero, ctx.default_button, ctx.players.length);
}

export const PICKER_RANKS = 'AKQJT98765432';
export const PICKER_SUITS: { suit: 's' | 'h' | 'd' | 'c'; symbol: string; row: string }[] = [
	{ suit: 's', symbol: '♠', row: 'Piques' },
	{ suit: 'h', symbol: '♥', row: 'Cœurs' },
	{ suit: 'd', symbol: '♦', row: 'Carreaux' },
	{ suit: 'c', symbol: '♣', row: 'Trèfles' }
];

const RANK_NAME: Record<string, string> = {
	A: 'As',
	K: 'Roi',
	Q: 'Dame',
	J: 'Valet',
	T: 'Dix',
	'9': 'Neuf',
	'8': 'Huit',
	'7': 'Sept',
	'6': 'Six',
	'5': 'Cinq',
	'4': 'Quatre',
	'3': 'Trois',
	'2': 'Deux'
};
const SUIT_NAME: Record<string, string> = { s: 'pique', h: 'cœur', d: 'carreau', c: 'trèfle' };

/** Nom accessible : « As de pique », « Dix de cœur ». */
export function cardName(card: string): string {
	return `${RANK_NAME[card[0]]} de ${SUIT_NAME[card[1]]}`;
}

function slotOf(seat: number, hero: number, n: number): Slot {
	const offset = (seat - hero + n) % n;
	if (offset === 0) return 'bottom';
	if (n === 2) return 'top';
	return offset === 1 ? 'top-left' : 'top-right';
}

/** Blindes posées, plafonnées au tapis ; à 3 joueurs SB = bouton + 1, à 2 SB = bouton. */
function blinds(n: number, button: number, sb: number, bb: number, stacks: number[]): number[] {
	const posted = Array<number>(n).fill(0);
	const sbSeat = n === 2 ? button : (button + 1) % n;
	const bbSeat = (sbSeat + 1) % n;
	posted[sbSeat] = Math.min(sb, stacks[sbSeat]);
	posted[bbSeat] = Math.min(bb, stacks[bbSeat]);
	return posted;
}

const sum = (xs: number[]) => xs.reduce((s, x) => s + x, 0);
const emptyBoard = (): (TableCard | null)[] => [null, null, null, null, null];

/**
 * Vue de la table. Ligne en erreur : état juste avant le premier jeton fautif. Sans `record`
 * (cartes du héros pas saisies) : contexte de session. `null` si `result` est nul ou si la table
 * n'a pas 2 ou 3 joueurs.
 */
export function tableView(
	ctx: SessionCtx,
	line: string,
	result: ParseResult | null
): TableView | null {
	const n = ctx.players.length;
	if (!result || (n !== 2 && n !== 3)) return null;
	let beforeError = false;
	const error = result.diagnostics.find((d) => d.severity === 'Error');
	if (error) {
		beforeError = true;
		line = Array.from(line).slice(0, error.start).join('');
		result = parseLine(ctx, line);
		if (result.diagnostics.some((d) => d.severity === 'Error')) {
			return contextView(ctx, [], beforeError);
		}
	}
	const pending = pendingCards(line, result.expect);
	if (!result.record) return contextView(ctx, pending, beforeError);
	return recordView(result.record, stepOf(result.expect), result.canonical, pending, beforeError);
}

/**
 * Table de l'écran de résultat (spec interface table § 6) : situation juste avant la `idx`-ième
 * action du héros dans `record` (toutes streets, actions implicites comptées : l'ordre de
 * `engine::analysis`, donc `DecisionAnalysis.idx`). Héros à parler, cartes adverses toujours en
 * dos (même montrées à l'abattage). `null` si le héros a moins de `idx + 1` actions.
 */
export function decisionView(record: HandRecord, canonical: string, idx: number): TableView | null {
	let seen = 0;
	for (const [i, street] of record.streets.entries()) {
		for (const [j, a] of street.actions.entries()) {
			if (a.seat !== record.hero || seen++ < idx) continue;
			const cut: HandRecord = {
				...record,
				streets: [...record.streets.slice(0, i), { ...street, actions: street.actions.slice(0, j) }],
				villain_cards: [],
				outcome: null,
				final_stacks: null
			};
			const step: Step = { stage: 'action', toAct: record.hero, boardStreet: null };
			return recordView(cut, step, canonical, [], false);
		}
	}
	return null;
}

/** Avant les cartes du héros : joueurs, tapis et bouton de la session, blindes posées. */
function contextView(ctx: SessionCtx, pending: string[], beforeError: boolean): TableView {
	const n = ctx.players.length;
	const level = ctx.levels[ctx.level_index] ?? { sb: 0, bb: 0 };
	const bets = blinds(n, ctx.default_button, level.sb, level.bb, ctx.stacks);
	const seats = ctx.players.map((name, seat): TableSeat => {
		const stack = ctx.stacks[seat] - bets[seat];
		const hero = seat === ctx.hero;
		return {
			seat,
			slot: slotOf(seat, ctx.hero, n),
			name,
			position: positionOf(seat, ctx.default_button, n),
			stack,
			bet: bets[seat],
			lastAction: null,
			folded: false,
			allIn: stack === 0,
			toAct: false,
			hero,
			dealer: seat === ctx.default_button,
			cards: hero
				? [pending[0] ? { card: pending[0], assumed: false, pending: true } : null, null]
				: 'backs',
			outcome: null
		};
	});
	return {
		seats,
		bb: level.bb,
		stage: 'cards',
		streetLabel: STREET_LABEL.Preflop,
		board: emptyBoard(),
		boardTarget: 0,
		pot: null,
		total: sum(bets),
		pots: [],
		centre: null,
		beforeError,
		pending,
		used: [...pending],
		assumed: []
	};
}

/** Ce que la table montre de l'attente : stade, siège à parler, street dont on attend le board. */
type Step = { stage: TableView['stage']; toAct: number | null; boardStreet: Street | null };

function stepOf(expect: Expect): Step {
	if (expect === 'HeroCards') return { stage: 'cards', toAct: null, boardStreet: null };
	if (expect === 'Outcome') return { stage: 'showdown', toAct: null, boardStreet: null };
	if (expect === 'Done') return { stage: 'done', toAct: null, boardStreet: null };
	if ('Board' in expect) return { stage: 'board', toAct: null, boardStreet: expect.Board.street };
	return { stage: 'action', toAct: expect.Action.seat, boardStreet: null };
}

function actionLabel(action: Action, currentBet: number): LastAction {
	if (action === 'Fold') return 'Passe';
	if (action === 'Check') return 'Check';
	if (action === 'Call') return 'Paie';
	if (action === 'AllIn') return 'Tapis';
	return currentBet === 0 ? 'Mise' : 'Relance';
}

/** La part de la plus forte mise au-delà de la deuxième revient à son auteur. */
function refundUncalled(committed: number[]): void {
	const top = committed.indexOf(Math.max(...committed));
	const second = Math.max(0, ...committed.filter((_, s) => s !== top));
	committed[top] = Math.min(committed[top], second);
}

const OUTCOME_LABEL = { Won: 'Gagné', Lost: 'Perdu', Tie: 'Égalité' } as const;
const BOARD_TARGET: Record<Street, number> = { Preflop: 0, Flop: 3, Turn: 4, River: 5 };

function recordView(
	rec: HandRecord,
	step: Step,
	canonical: string,
	pending: string[],
	beforeError: boolean
): TableView {
	const n = rec.players.length;
	const { stage, boardStreet } = step;
	const lastClosed = stage === 'board' || stage === 'showdown' || stage === 'done';
	const posted = blinds(n, rec.button, rec.sb, rec.bb, rec.start_stacks);

	// Mises ramassées des streets closes (remboursement fait), mises de la street ouverte.
	const collected = Array<number>(n).fill(0);
	const folded = Array<boolean>(n).fill(false);
	let bets = Array<number>(n).fill(0);
	let last: (LastAction | null)[] = Array<LastAction | null>(n).fill(null);
	rec.streets.forEach((street, i) => {
		const committed = street.street === 'Preflop' ? [...posted] : Array<number>(n).fill(0);
		let currentBet = Math.max(...committed);
		last = Array<LastAction | null>(n).fill(null);
		for (const a of street.actions) {
			if (a.implicit) continue;
			if (a.action === 'Fold') folded[a.seat] = true;
			else committed[a.seat] = a.to;
			last[a.seat] = actionLabel(a.action, currentBet);
			currentBet = Math.max(currentBet, committed[a.seat]);
		}
		if (i < rec.streets.length - 1 || lastClosed) {
			refundUncalled(committed);
			committed.forEach((c, s) => (collected[s] += c));
			bets = Array<number>(n).fill(0);
			last = Array<LastAction | null>(n).fill(null);
		} else {
			bets = committed;
		}
	});

	const current = rec.streets[rec.streets.length - 1];
	let pot: number | null;
	if (lastClosed) pot = sum(collected);
	else pot = current.street === 'Preflop' ? null : current.pot_before;
	const total = (pot ?? 0) + sum(bets);
	// Pots annexes sur les jetons ramassés seulement : les mises d'une street ouverte ne sont pas
	// encore payées par tous (un palier y serait une mise en attente, pas un pot).
	const potsBySize = sidePots(collected, folded.map((f) => !f));

	const suits = assumedSuits(canonical);
	const known = rec.streets.flatMap((s) => s.board);
	const board: (TableCard | null)[] = known.map((card, i) => ({
		card,
		assumed: suits.flop && i < 3,
		pending: false
	}));
	if (stage === 'board') {
		board.push(...pending.map((card) => ({ card, assumed: false, pending: true })));
	}
	while (board.length < 5) board.push(null);

	const shown = new Map(rec.villain_cards.map((v) => [v.seat, v.cards]));
	const finalStacks = stage === 'done' ? rec.final_stacks : null;
	const seats = rec.players.map((name, seat): TableSeat => {
		const hero = seat === rec.hero;
		const stack = finalStacks?.[seat] ?? rec.start_stacks[seat] - collected[seat] - bets[seat];
		let cards: TableSeat['cards'];
		if (hero) cards = rec.hero_cards.map((card) => ({ card, assumed: suits.hero, pending: false }));
		else if (folded[seat]) cards = null;
		else {
			const faceUp = shown.get(seat);
			cards = faceUp ? faceUp.map((card) => ({ card, assumed: false, pending: false })) : 'backs';
		}
		return {
			seat,
			slot: slotOf(seat, rec.hero, n),
			name,
			position: positionOf(seat, rec.button, n),
			stack,
			bet: bets[seat],
			lastAction: folded[seat] ? 'Passe' : last[seat],
			folded: folded[seat],
			allIn: stack === 0,
			toAct: step.toAct === seat,
			hero,
			dealer: seat === rec.button,
			cards,
			outcome: stage === 'done' && hero && rec.outcome ? OUTCOME_LABEL[rec.outcome] : null
		};
	});

	const heroCards = suits.hero ? [] : rec.hero_cards;
	const exactBoard = suits.flop ? known.slice(3) : known;
	return {
		seats,
		bb: rec.bb,
		stage,
		streetLabel: STREET_LABEL[boardStreet ?? current.street],
		board,
		boardTarget: boardStreet ? BOARD_TARGET[boardStreet] : known.length,
		pot,
		total,
		pots: potsBySize.length > 1 ? potsBySize : [],
		centre: stage === 'showdown' ? 'Abattage' : stage === 'done' ? 'Main terminée' : null,
		beforeError,
		pending,
		used: [...heroCards, ...exactBoard, ...rec.villain_cards.flatMap((v) => v.cards), ...pending],
		assumed: [...(suits.hero ? rec.hero_cards : []), ...(suits.flop ? known.slice(0, 3) : [])]
	};
}
