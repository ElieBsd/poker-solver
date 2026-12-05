import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeAll, beforeEach, expect, test, vi } from 'vitest';
import { goto } from '$app/navigation';
import * as api from '#lib/api.ts';
import { parseLine } from '#lib/engine.ts';
import { ctxA, ctxB, loadEngine } from '#lib/test-utils.ts';
import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';
import type { SessionView } from '#lib/types/SessionView.ts';
import Page from './+page.svelte';
import { load } from './+page';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/api.ts')>()),
	getHand: vi.fn(),
	getSession: vi.fn(),
	getPushFold: vi.fn()
}));

beforeAll(loadEngine);
beforeEach(() => vi.clearAllMocks());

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
	render(Page, { props: { data: { hand: handB(), session: session(2), solution: solution() } } });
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
	render(Page, { props: { data: { hand: handB(), session: session(2), solution: solution() } } });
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
	render(Page, { props: { data: { hand: handB(), session: session(2), solution: solution() } } });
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
	render(Page, { props: { data: { hand, session: session(2), solution: null } } });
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

test('main sans décision du héros, brouillon', () => {
	const { unmount } = render(Page, {
		props: { data: { hand: handB({ decisions: [] }), session: session(2), solution: null } }
	});
	expect(screen.getByText(/aucune décision du héros/)).toBeTruthy();
	unmount();
	render(Page, {
		props: {
			data: {
				hand: handB({ decisions: [], is_draft: true, record: null }),
				session: session(2),
				solution: null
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

type Loaded = { hand: HandView; session: SessionView; solution: PushFoldSolution | null };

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
