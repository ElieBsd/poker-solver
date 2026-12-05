import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeAll, beforeEach, expect, test, vi } from 'vitest';
import { goto } from '$app/navigation';
import * as api from '#lib/api.ts';
import { parseLine } from '#lib/engine.ts';
import { ctxA, ctxB, loadEngine } from '#lib/test-utils.ts';
import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { PreflopNodeView } from '#lib/types/PreflopNodeView.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';
import type { SessionView } from '#lib/types/SessionView.ts';
import Page from './+page.svelte';
import { load } from './+page';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/api.ts')>()),
	getHand: vi.fn(),
	getSession: vi.fn(),
	getPushFold: vi.fn(),
	getPreflopNode: vi.fn()
}));

beforeAll(loadEngine);
beforeEach(() => vi.clearAllMocks());

const NNBSP = '\u202f';

const session = (hands: number): SessionView => ({
	id: 1,
	name: 'HU',
	created_at: '2026-12-03T17:00:00Z',
	ctx: ctxB,
	stacks_estimated: [false, false],
	hands: Array.from({ length: hands }, (_, i) => ({
		id: 10 + hands - i,
		seq: hands - i,
		canonical: 's K9s a',
		is_draft: false,
		headline: null
	})),
	hand_count: hands,
	flops_3way: 0,
	ended: null
});

// Main B (décision relevée sur le serveur le 2026-12-03).
const decisionB: DecisionAnalysis = {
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

function solution(): PushFoldSolution {
	const zeros = () => Array<number>(169).fill(0);
	const jam = zeros().fill(1, 0, 100);
	const call = zeros().fill(1, 0, 40);
	return {
		stack_bb: 9,
		sb_post_bb: 0.5,
		jam,
		call,
		ev_jam: zeros().fill(0.5576351881027222),
		ev_call: zeros().fill(-0.2),
		ev_fold_sb: -0.5,
		ev_fold_bb: -1,
		sb_value_bb: 0,
		exploitability_bb: 9.7e-8,
		iterations: 5800
	};
}

function handB(over: Partial<HandView> = {}): HandView {
	return {
		id: 12,
		session_id: 1,
		seq: 2,
		created_at: '2026-12-03T17:01:00Z',
		notation: 's k9s a',
		canonical: 's K9s a',
		ctx: ctxB,
		is_draft: false,
		record: parseLine(ctxB, 's k9s a').record,
		decisions: [decisionB],
		prev_id: 11,
		next_id: null,
		...over
	};
}

const key = (key: string) => fireEvent.keyDown(window, { key, code: key });

test('main B : coup recommandé, EV, verdict, badge, grille', async () => {
	render(Page, { props: { data: { hand: handB(), session: session(2), solution: solution(), nodes: [] } } });
	expect(screen.getByText(/Main 2\/2 · décision 1\/1 · Préflop/)).toBeTruthy();
	expect(screen.getByText('Héros (SB) · K♠ 9♠ · tapis effectif 9,0 bb')).toBeTruthy();
	expect(screen.getByTestId('recommended').textContent).toBe('TAPIS');
	const ev = screen.getByTestId('ev-table').textContent!;
	expect(ev).toContain('+0,56 bb');
	expect(ev).toContain('−0,50 bb');
	expect(ev).toContain('Ta main (K9s)');
	expect(screen.getByTestId('verdict').textContent).toBe(
		'Ton coup : tapis · ✓ Meilleur coup · EV perdue 0,00 bb'
	);
	const badge = screen.getByTestId('badge');
	expect(badge.textContent).toBe('≈ Approché (modèle tapis/passe)');
	expect(badge.getAttribute('title')).toContain('Entre 7 et 12 bb');
	expect(screen.getByTestId('cell-18').classList.contains('hero')).toBe(true);
	expect(screen.getByText('Grille 13×13 : ta range de tapis')).toBeTruthy();
	expect(screen.getByText('K9s · tapis 100 %')).toBeTruthy();
});

test('G bascule sur la range adverse, survol → détail de la case', async () => {
	render(Page, { props: { data: { hand: handB(), session: session(2), solution: solution(), nodes: [] } } });
	await key('g');
	expect(screen.getByText('Grille 13×13 : range adverse pour payer')).toBeTruthy();
	expect(screen.getByTestId('cell-18').classList.contains('hero')).toBe(false);
	await fireEvent.mouseEnter(screen.getByTestId('cell-0'));
	expect(screen.getByText('AA · payer 100 %')).toBeTruthy();
	expect(screen.getByText('EV payer −0,20 bb')).toBeTruthy();
	expect(screen.getByText('EV passer −1,00 bb')).toBeTruthy();
	await key('G');
	expect(screen.getByText('Grille 13×13 : ta range de tapis')).toBeTruthy();
});

test('Échap revient à la saisie ; ↑ ouvre la main précédente, ↓ rien en dernière main', async () => {
	render(Page, { props: { data: { hand: handB(), session: session(2), solution: solution(), nodes: [] } } });
	await key('ArrowDown');
	expect(goto).not.toHaveBeenCalled();
	await key('ArrowUp');
	expect(goto).toHaveBeenLastCalledWith('/s/1/h/11');
	await key('Escape');
	expect(goto).toHaveBeenLastCalledWith('/s/1');
});

test('main A : la raison à la place du coup, relecture complète, pas de grille ; ←/→ entre décisions', async () => {
	const record = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900cg').record!;
	const three = 'Main à 3 joueurs : analyse prévue en V2.';
	const none = (idx: number, street: DecisionAnalysis['street'], played: string): DecisionAnalysis => ({
		...decisionB,
		idx,
		street,
		played,
		node: null,
		stack_bb: null,
		sb_post_bb: null,
		hero_class: 'AJo',
		actions: [],
		best: [],
		ev_loss_bb: null,
		quality: 'NoReference',
		reason: three,
		exploitability_bb: null
	});
	const hand = handB({
		canonical: 'b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g',
		record,
		decisions: [none(0, 'Preflop', 'raise'), none(1, 'Flop', 'bet'), none(2, 'Turn', 'check')]
	});
	render(Page, { props: { data: { hand, session: session(2), solution: null, nodes: [] } } });
	expect(screen.getByTestId('reason').textContent).toBe(three);
	expect(screen.getByTestId('badge').textContent).toBe('Pas de référence');
	expect(screen.queryByTestId('recommended')).toBeNull();
	expect(screen.queryByTestId('cell-0')).toBeNull();
	expect(screen.getByText(/Héros \(BTN\) relance à 450/)).toBeTruthy();
	expect(screen.getByText(/Marc mise 900/)).toBeTruthy();
	expect(screen.getByTestId('verdict').textContent).toBe('Ton coup : relance');
	await key('ArrowRight');
	expect(screen.getByText(/décision 2\/3 · Flop/)).toBeTruthy();
	expect(screen.getByTestId('verdict').textContent).toBe('Ton coup : mise');
	await key('ArrowLeft');
	await key('ArrowLeft');
	expect(screen.getByText(/décision 1\/3 · Préflop/)).toBeTruthy();
});

// Main A jouée : quatre décisions du héros (préflop 450, flop 350, turn check, river paie).
function handAPlayed(): HandView {
	const line = 'basjd450fckh7s2dx350c9sxxjc900cg';
	const parsed = parseLine(ctxA, line);
	const streets: DecisionAnalysis['street'][] = ['Preflop', 'Flop', 'Turn', 'River'];
	const decision = (idx: number): DecisionAnalysis => ({
		idx,
		street: streets[idx],
		seat: 0,
		played: ['raise', 'bet', 'check', 'call'][idx],
		node: null,
		stack_bb: null,
		sb_post_bb: null,
		hero_class: 'AJo',
		actions: [],
		best: [],
		ev_loss_bb: null,
		quality: 'NoReference',
		reason: 'Main à 3 joueurs : analyse prévue en V2.',
		note: null,
		exploitability_bb: null,
		details: [],
		stability_bb: null,
		tree_path: null
	});
	return handB({
		notation: line,
		canonical: parsed.canonical,
		ctx: ctxA,
		record: parsed.record,
		decisions: [0, 1, 2, 3].map(decision)
	});
}

test('compact table shows the spot just before each decision', async () => {
	const data = { hand: handAPlayed(), session: session(2), solution: null, nodes: [null, null, null, null] };
	render(Page, { props: { data } });
	const table = () => screen.getByTestId('poker-table');
	expect(table().textContent).toContain('À parler');
	expect(screen.getByTestId('bet-2').textContent).toContain('200');
	await fireEvent.keyDown(window, { key: 'ArrowRight' });
	expect(screen.getByTestId('pot').textContent).toBe(`Pot 1${NNBSP}000 · 5 bb`);
	await fireEvent.keyDown(window, { key: 'ArrowRight' });
	await fireEvent.keyDown(window, { key: 'ArrowRight' });
	expect(screen.getByTestId('bet-2').textContent).toContain('900');
	expect(table().querySelectorAll('button')).toHaveLength(0);
});

test('← / → redraw the compact table for the decision shown', async () => {
	const data = { hand: handAPlayed(), session: session(2), solution: null, nodes: [null, null, null, null] };
	render(Page, { props: { data } });
	const board = () => [...screen.getByTestId('board').querySelectorAll('.card.face')].length;
	await key('ArrowRight');
	await key('ArrowRight');
	expect(screen.getByText(/décision 3\/4 · Turn/)).toBeTruthy();
	expect(screen.getByTestId('pot').textContent).toBe(`Pot 1${NNBSP}700 · 8,5 bb`);
	expect(board()).toBe(4);
	expect(screen.queryByTestId('bet-2')).toBeNull();
	await key('ArrowLeft');
	expect(screen.getByTestId('pot').textContent).toBe(`Pot 1${NNBSP}000 · 5 bb`);
	expect(board()).toBe(3);
	await key('ArrowLeft');
	expect(screen.queryByTestId('pot')).toBeNull();
	expect(board()).toBe(0);
	expect(screen.getByTestId('bet-2').textContent).toContain('200');
});

test('main sans décision du héros, brouillon', () => {
	const { unmount } = render(Page, {
		props: { data: { hand: handB({ decisions: [] }), session: session(2), solution: null, nodes: [] } }
	});
	expect(screen.getByText(/aucune décision du héros/)).toBeTruthy();
	unmount();
	render(Page, {
		props: {
			data: {
				hand: handB({ decisions: [], is_draft: true, record: null }),
				session: session(2),
				solution: null,
				nodes: []
			}
		}
	});
	expect(screen.getByText("Brouillon : la main n'est pas analysée.")).toBeTruthy();
});

// Tapis effectif de 20 bb : le moteur garde le nœud `SbOpen` mais n'analyse pas (pas d'actions).
const beyond: DecisionAnalysis = {
	...decisionB,
	stack_bb: 20,
	actions: [],
	best: [],
	ev_loss_bb: null,
	quality: 'NoReference',
	reason:
		"Tapis effectif de 20 bb : au-delà de 12 bb, le modèle tapis/passe ne s'applique plus (arbres complets au jalon 1.2).",
	exploitability_bb: null
};

type Loaded = {
	hand: HandView;
	session: SessionView;
	solution: PushFoldSolution | null;
	nodes: (PreflopNodeView | null)[];
};

async function runLoad(hand: HandView): Promise<Loaded> {
	vi.mocked(api.getHand).mockResolvedValue(hand);
	vi.mocked(api.getSession).mockResolvedValue(session(2));
	const params = { id: '1', hid: String(hand.id) };
	return (await load({ params } as unknown as Parameters<typeof load>[0])) as Loaded;
}

test('chargement : une décision analysée demande la solution à son tapis effectif', async () => {
	vi.mocked(api.getPushFold).mockResolvedValue(solution());
	const data = await runLoad(handB());
	expect(api.getPushFold).toHaveBeenCalledExactlyOnceWith(9, 0.5);
	expect(data.solution).not.toBeNull();
});

test('au-delà de 12 bb : pas de résolution, la raison et la relecture, pas de grille', async () => {
	const hand = handB({ decisions: [beyond] });
	const data = await runLoad(hand);
	expect(api.getPushFold).not.toHaveBeenCalled();
	expect(data.solution).toBeNull();
	render(Page, { props: { data } });
	expect(screen.getByTestId('reason').textContent).toBe(beyond.reason);
	expect(screen.getByTestId('badge').textContent).toBe('Pas de référence');
	expect(screen.queryByTestId('recommended')).toBeNull();
	expect(screen.queryByTestId('cell-0')).toBeNull();
	expect(screen.getByText(/Héros \(SB\) tapis 3/)).toBeTruthy();
});

test('solution refusée par le serveur : la page reste lisible, sans grille', async () => {
	vi.mocked(api.getPushFold).mockRejectedValue(new api.ApiFailure(422, { error: 'Hors domaine.' }));
	const data = await runLoad(handB());
	expect(data.solution).toBeNull();
	render(Page, { props: { data } });
	expect(screen.getByTestId('recommended').textContent).toBe('TAPIS');
	expect(screen.getByTestId('ev-table').textContent).toContain('+0,56 bb');
	expect(screen.getByTestId('ev-table').textContent).not.toContain('Toute ta range');
	expect(screen.queryByTestId('cell-0')).toBeNull();
});

// Arbre préflop : le héros (BB, AJo) face au limp de Marc, à 9 bb (valeurs fictives).
const vsLimp: DecisionAnalysis = {
	...decisionB,
	played: 'check',
	node: 'BbVsLimp',
	seat: 0,
	hero_class: 'AJo',
	actions: [
		{ action: 'check', ev_bb: 1.1, gto_freq: 0 },
		{ action: 'raise:3.5', ev_bb: 1.52, gto_freq: 1 },
		{ action: 'jam', ev_bb: 1.31, gto_freq: 0 }
	],
	best: ['raise:3.5'],
	ev_loss_bb: 0.42,
	quality: 'ApproxTree',
	exploitability_bb: null,
	details: [
		'Tapis effectif entre deux profondeurs calculées (8 et 10 bb) : EV interpolées.',
		'Petite blinde de 0,25 bb : arbre calculé avec 0,5 bb.'
	],
	stability_bb: 0.05,
	tree_path: 'limp'
};

// Nœud correspondant : la BB relance AJo (case 39), checke le reste ; la SB a limpé avec 40 %
// de AA et toutes ses autres mains.
function vsLimpNode(): PreflopNodeView {
	const rows = (f: (i: number) => number[]) => Array.from({ length: 169 }, (_, i) => f(i));
	const reachSb = Array<number>(169).fill(1);
	reachSb[0] = 0.4;
	return {
		kind: 'BbVsLimp',
		actor: 'Bb',
		actions: ['check', 'raise:3.5', 'jam'],
		freq: rows((i) => (i === 39 ? [0, 1, 0] : [1, 0, 0])),
		ev: rows(() => [1.1, 1.52, 1.31]),
		reach_sb: reachSb,
		reach_bb: Array<number>(169).fill(1),
		depths: [8, 10],
		interpolated: true,
		stability_bb: 0.05
	};
}

function handTree(over: Partial<HandView> = {}): HandView {
	return handB({
		notation: 'g asjd c x',
		canonical: 'g AsJd c x',
		record: parseLine(ctxB, 'g asjd c x').record,
		decisions: [vsLimp],
		...over
	});
}

test('arbre préflop : trois actions, contexte, EV par action, grille partagée', () => {
	render(Page, {
		props: { data: { hand: handTree(), session: session(2), solution: null, nodes: [vsLimpNode()] } }
	});
	expect(screen.getByText('Héros (BB) · A♠ J♦ · tapis effectif 9,0 bb · SB : limp')).toBeTruthy();
	expect(screen.getByTestId('recommended').textContent).toBe('RELANCER À 3,5 BB');
	expect(screen.getByTestId('verdict').textContent).toBe('Ton coup : check · EV perdue 0,42 bb');
	const heads = [...screen.getByTestId('ev-table').querySelectorAll('thead th')].map(
		(th) => th.textContent
	);
	expect(heads).toEqual(['', 'Check', 'Relance 3,5', 'Tapis']);
	const ev = screen.getByTestId('ev-table').textContent!;
	expect(ev).toContain('+1,10 bb');
	expect(ev).toContain('+1,52 bb');
	expect(ev).toContain('+1,31 bb');
	expect(ev).toContain('Ta main (AJo)');
	// Toute ta range : AJo (12 combos) relance, le reste check.
	expect(ev).toContain(`99${NNBSP}%`);
	expect(ev).toContain(`1${NNBSP}% · 0${NNBSP}%`);
	expect(screen.getByText('Grille 13×13 : ta stratégie')).toBeTruthy();
	expect(screen.getByTestId('cell-39').classList.contains('hero')).toBe(true);
	// `getByText` ramène U+202F à une espace ordinaire (normalisation des blancs).
	expect(screen.getByText('AJo · relance 3,5 100 %')).toBeTruthy();
	expect(screen.getByText('EV relance 3,5 +1,52 bb')).toBeTruthy();
	expect(screen.getByText(/G ma stratégie \/ range adverse/)).toBeTruthy();
});

test('arbre préflop : G montre la range adverse au nœud', async () => {
	render(Page, {
		props: { data: { hand: handTree(), session: session(2), solution: null, nodes: [vsLimpNode()] } }
	});
	await key('g');
	expect(screen.getByText('Grille 13×13 : range adverse')).toBeTruthy();
	expect(screen.getByTestId('cell-39').classList.contains('hero')).toBe(false);
	await fireEvent.mouseEnter(screen.getByTestId('cell-0'));
	expect(screen.getByText('AA · range adverse 40 %')).toBeTruthy();
	await key('g');
	expect(screen.getByText('Grille 13×13 : ta stratégie')).toBeTruthy();
});

test('arbre préflop : décision mélangée (action précédente rapprochée) → grille « nœud le plus proche »', async () => {
	const blended: DecisionAnalysis = {
		...vsLimp,
		details: ["Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre."],
		tree_path: 'raise:2'
	};
	render(Page, {
		props: {
			data: {
				hand: handTree({ decisions: [blended] }),
				session: session(2),
				solution: null,
				nodes: [vsLimpNode()]
			}
		}
	});
	expect(screen.getByText('Grille 13×13 : ta stratégie · nœud le plus proche (Relance 2)')).toBeTruthy();
	await key('g');
	expect(screen.getByText('Grille 13×13 : range adverse · nœud le plus proche (Relance 2)')).toBeTruthy();
});

test('arbre préflop : infobulle avec la stabilité et les deux détails', () => {
	render(Page, {
		props: { data: { hand: handTree(), session: session(2), solution: null, nodes: [vsLimpNode()] } }
	});
	const badge = screen.getByTestId('badge');
	expect(badge.textContent).toBe('≈ Approché (arbre préflop)');
	expect(badge.getAttribute('title')).toBe(
		[
			'Arbre préflop complet, postflop simplifié par groupes de mains : résultat approché. Stabilité de la solution : 0,05 bb.',
			...vsLimp.details
		].join('\n')
	);
});

test('chargement : arbre préflop par getPreflopNode (chemin du nœud), jamais tapis/passe', async () => {
	vi.mocked(api.getPreflopNode).mockResolvedValue(vsLimpNode());
	const data = await runLoad(handTree());
	expect(api.getPreflopNode).toHaveBeenCalledExactlyOnceWith(9, 0.5, 'limp');
	expect(api.getPushFold).not.toHaveBeenCalled();
	expect(data.solution).toBeNull();
	expect(data.nodes).toHaveLength(1);
	expect(data.nodes[0]!.kind).toBe('BbVsLimp');
});

test('nœud absent de la bibliothèque : la page reste lisible, sans grille', async () => {
	vi.mocked(api.getPreflopNode).mockRejectedValue(
		new api.ApiFailure(404, { error: 'Nœud absent de la bibliothèque.' })
	);
	const data = await runLoad(handTree());
	expect(data.nodes).toEqual([null]);
	render(Page, { props: { data } });
	expect(screen.getByTestId('recommended').textContent).toBe('RELANCER À 3,5 BB');
	expect(screen.getByTestId('ev-table').textContent).toContain('+1,52 bb');
	expect(screen.getByTestId('ev-table').textContent).not.toContain('Toute ta range');
	expect(screen.queryByTestId('cell-0')).toBeNull();
	expect(screen.queryByText(/G ma/)).toBeNull();
});
