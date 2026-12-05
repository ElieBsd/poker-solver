import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeAll, beforeEach, expect, test, vi } from 'vitest';
import * as api from '#lib/api.ts';
import { parseLine } from '#lib/engine.ts';
import { GUIDE_KEYS } from '#lib/describe.ts';
import { ctxA, ctxB, erase, loadEngine, press, type } from '#lib/test-utils.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { SessionView } from '#lib/types/SessionView.ts';
import Page from './+page.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/api.ts')>()),
	getHand: vi.fn(),
	getSession: vi.fn(),
	saveHand: vi.fn(),
	updateHand: vi.fn(),
	patchSession: vi.fn()
}));

beforeAll(loadEngine);

// Session HU après la main B.
const session: SessionView = {
	id: 1,
	name: 'HU',
	created_at: '2026-12-03T17:00:00Z',
	ctx: { ...ctxB, stacks: [4000, 7600], default_button: 1 },
	stacks_estimated: [false, false],
	hands: [
		{
			id: 7,
			seq: 1,
			canonical: 's K9s a',
			is_draft: false,
			headline: { best: ['jam'], ev_loss_bb: 0, quality: 'ApproxModel' }
		}
	],
	hand_count: 1,
	flops_3way: 0,
	ended: null
};

// Session à 3 joueurs sans main (contexte de la main A).
const sessionA: SessionView = {
	...session,
	name: 'Vendredi',
	ctx: ctxA,
	stacks_estimated: [false, false, false],
	hands: [],
	hand_count: 0
};

const N = '\u202f';

beforeEach(() => {
	vi.clearAllMocks();
	const hand: HandView = {
		id: 7,
		session_id: 1,
		seq: 1,
		created_at: '2026-12-03T17:01:00Z',
		notation: 's k9s a',
		canonical: 's K9s a',
		ctx: ctxB,
		is_draft: false,
		record: parseLine(ctxB, 's k9s a').record,
		decisions: [],
		prev_id: null,
		next_id: null
	};
	vi.mocked(api.getHand).mockResolvedValue(hand);
	vi.mocked(api.getSession).mockResolvedValue(session);
	vi.mocked(api.saveHand).mockResolvedValue(hand);
	vi.mocked(api.updateHand).mockResolvedValue(hand);
});

async function recall() {
	const view = render(Page, { props: { data: { session } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await press(input, 'ArrowUp');
	await waitFor(() => expect(input.value).toBe('s k9s a'));
	expect(screen.getByText('Modification de la main 1')).toBeTruthy();
	return { view, input };
}

test('the table follows the line', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	await type(screen.getByRole('textbox') as HTMLInputElement, 'basjd450cckh7s2dx600');
	expect(screen.getByTestId('seat-0').textContent).toContain('À parler');
	expect(screen.getByTestId('bet-2').textContent).toContain('600');
	expect(screen.getByRole('heading', { name: 'Relecture' })).toBeTruthy();
});

test('a recalled hand is drawn with its own context', async () => {
	// Session HU : contexte 4 000 / 7 600 ; main rappelée en contexte B (3 600).
	await recall();
	expect(screen.getByTestId('bet-0').textContent).toContain(`3${N}600`);
	expect(screen.getByTestId('seat-0').textContent).toContain('Tapis');
});

test('emptying the line leaves edit mode: the next hand is created, not overwritten', async () => {
	const { input } = await recall();
	await erase(input);
	await waitFor(() => expect(screen.queryByText('Modification de la main 1')).toBeNull());
	await type(input, 's qq a');
	await press(input, 'Enter');
	await waitFor(() => expect(api.saveHand).toHaveBeenCalledWith(1, { line: 's qq a', draft: false }));
	expect(api.updateHand).not.toHaveBeenCalled();
});

test('recalled hand is still updated when the line is edited without being emptied', async () => {
	const { input } = await recall();
	await type(input, ' ');
	await press(input, 'Enter');
	await waitFor(() => expect(api.updateHand).toHaveBeenCalledWith(7, { line: 's k9s a ', draft: false }));
	expect(api.saveHand).not.toHaveBeenCalled();
});

test('changing session resets the line, edit mode and help', async () => {
	const { view, input } = await recall();
	await press(input, '?');
	expect(screen.getByLabelText('Aide')).toBeTruthy();
	await view.rerender({ data: { session: { ...session, id: 2, name: 'Autre', hands: [] } } });
	await waitFor(() => expect(input.value).toBe(''));
	expect(screen.queryByText('Modification de la main 1')).toBeNull();
	expect(screen.queryByLabelText('Aide')).toBeNull();
});

// Session à 3 mains : la 3 est un brouillon, la 1 s'est jouée à 3 joueurs (main A, contexte
// propre), la session continue en tête-à-tête.
const MAIN_A = 'v4150v9800basjd450fckh7s2dx350c9sxxjc900cg';
let hands: Record<number, HandView>;
let three: SessionView;

beforeAll(() => {
	hands = {
		7: handView(7, 1, MAIN_A, ctxA, false),
		8: handView(8, 2, 's k9s a', ctxB, false),
		9: handView(9, 3, 's qq', { ...ctxB, stacks: [4000, 7600], default_button: 1 }, true)
	};
	three = {
		...session,
		hands: [9, 8, 7].map((id) => ({
			id,
			seq: hands[id].seq,
			canonical: hands[id].canonical,
			is_draft: hands[id].is_draft,
			headline: null
		})),
		hand_count: 3
	};
});

function handView(id: number, seq: number, notation: string, ctx: HandView['ctx'], draft: boolean): HandView {
	const p = parseLine(ctx, notation);
	return {
		id,
		session_id: 1,
		seq,
		created_at: '2026-12-03T17:01:00Z',
		notation,
		canonical: p.canonical,
		ctx,
		is_draft: draft,
		record: p.can_save ? p.record : null,
		decisions: [],
		prev_id: null,
		next_id: null
	};
}

async function walk(input: HTMLInputElement, key: 'ArrowUp' | 'ArrowDown', seq: number | null) {
	await press(input, key);
	if (seq === null) {
		await waitFor(() => expect(input.value).toBe(''));
		expect(document.body.textContent).not.toContain('Modification de la main');
	} else {
		const h = Object.values(hands).find((v) => v.seq === seq)!;
		await waitFor(() => expect(input.value).toBe(h.notation));
		expect(screen.getByText(`Modification de la main ${seq}`)).toBeTruthy();
	}
}

test('↑ walks back through older hands, ↓ forward, then back to an empty line', async () => {
	vi.mocked(api.getHand).mockImplementation(async (id) => hands[id]);
	render(Page, { props: { data: { session: three } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await walk(input, 'ArrowUp', 3);
	await walk(input, 'ArrowUp', 2);
	await walk(input, 'ArrowUp', 1);
	await walk(input, 'ArrowUp', 1); // plus ancienne : on y reste
	await walk(input, 'ArrowDown', 2);
	await walk(input, 'ArrowDown', 3);
	await walk(input, 'ArrowDown', null);
});

test('an older hand is edited in its own context and saved by PUT', async () => {
	vi.mocked(api.getHand).mockImplementation(async (id) => hands[id]);
	render(Page, { props: { data: { session: three } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await walk(input, 'ArrowUp', 3);
	await walk(input, 'ArrowUp', 2);
	await walk(input, 'ArrowUp', 1);
	// Main à 3 joueurs : relue avec son contexte (main A), pas celui, tête-à-tête, de la session.
	expect(document.body.textContent).not.toContain('Contexte de session invalide');
	expect(document.body.textContent).toContain('AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g');
	await type(input, ' ');
	// Ligne modifiée : ↑ ne change plus de main.
	await press(input, 'ArrowUp');
	expect(input.value).toBe(MAIN_A + ' ');
	await press(input, 'Enter');
	await waitFor(() => expect(api.updateHand).toHaveBeenCalledWith(7, { line: MAIN_A + ' ', draft: false }));
	expect(api.saveHand).not.toHaveBeenCalled();
});

test('a draft can be recalled and completed', async () => {
	vi.mocked(api.getHand).mockImplementation(async (id) => hands[id]);
	render(Page, { props: { data: { session: three } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await walk(input, 'ArrowUp', 3);
	await type(input, ' a');
	await press(input, 'Enter');
	await waitFor(() => expect(api.updateHand).toHaveBeenCalledWith(9, { line: 's qq a', draft: false }));
});

test('Ctrl+D still copies the last hand while browsing older ones', async () => {
	vi.mocked(api.getHand).mockImplementation(async (id) => hands[id]);
	render(Page, { props: { data: { session: three } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await walk(input, 'ArrowUp', 3);
	await walk(input, 'ArrowUp', 2);
	await erase(input);
	await press(input, 'd', { ctrlKey: true });
	await waitFor(() => expect(input.value).toBe('s qq'));
	expect(document.body.textContent).not.toContain('Modification de la main');
});

test('a finished session shows why instead of an invalid-context error', async () => {
	const ended = 'Session terminée : le héros est éliminé.';
	const done: SessionView = { ...session, ctx: { ...session.ctx, stacks: [0, 11600] }, ended };
	render(Page, { props: { data: { session: done } } });
	expect(screen.getByText(ended)).toBeTruthy();
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 's k9s a');
	expect(document.body.textContent).not.toContain('Contexte de session invalide');
	// Rappel d'une main : son propre contexte, la session terminée n'y fait pas obstacle.
	await erase(input);
	await press(input, 'ArrowUp');
	await waitFor(() => expect(input.value).toBe('s k9s a'));
	expect(screen.queryByText(ended)).toBeNull();
});

// Zone de commande (spec interface table § 4, § 5).

/** Clic souris : `mousedown` (doit être empêché, le focus reste dans la ligne) puis `click`. */
async function click(el: HTMLElement) {
	expect(await fireEvent.mouseDown(el)).toBe(false);
	await fireEvent.click(el);
}

test('mixed entry: cards and buttons keep the focus in the line', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 'basjd450cc');
	for (const name of ['Roi de cœur', 'Sept de pique', 'Deux de carreau']) {
		await click(screen.getByRole('gridcell', { name }));
	}
	expect(input.value).toBe('basjd450cc / Kh7s2d');
	expect(screen.getByText('b AsJd 450 c c / Kh7s2d')).toBeTruthy();
	await click(screen.getByRole('button', { name: 'Check' }));
	expect(input.value).toBe('basjd450cc / Kh7s2d x');
	expect(document.activeElement).toBe(input);
	// Marc mise 600 au clavier, Héros paie à la souris.
	await type(input, ' 600');
	await click(screen.getByRole('button', { name: 'Payer 600' }));
	expect(input.value).toBe('basjd450cc / Kh7s2d x 600 c');
	expect(document.activeElement).toBe(input);
	expect(api.saveHand).not.toHaveBeenCalled();
});

test('the command zone follows what the line expects', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	expect(screen.getByText('Tes cartes ? (ex. asjd, ajo, 99)')).toBeTruthy();
	expect(screen.getByRole('grid', { name: 'Sélecteur de cartes' })).toBeTruthy();
	expect(screen.queryByTestId('action-bar')).toBeNull();
	await type(input, 'basjd');
	expect(screen.queryByRole('grid')).toBeNull();
	expect(screen.getByTestId('action-bar')).toBeTruthy();
	expect(screen.getByText('À Héros de parler')).toBeTruthy();
	await type(input, '450cc');
	expect(screen.getByText('Flop ? (3 cartes)')).toBeTruthy();
	expect(screen.getByText(GUIDE_KEYS)).toBeTruthy();
});

test('Valider saves like Enter, once', async () => {
	// Review Focus 2
	vi.mocked(api.saveHand).mockImplementation(
		(_id, _input) => new Promise((resolve) => setTimeout(() => resolve(hands[8]), 50))
	);
	render(Page, { props: { data: { session } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	const valider = screen.getByRole('button', { name: 'Valider' }) as HTMLButtonElement;
	expect(valider.disabled).toBe(true);
	await type(input, 's k9s a');
	expect(valider.disabled).toBe(false);
	await click(valider);
	await click(valider);
	await waitFor(() => expect(input.value).toBe(''));
	expect(api.saveHand).toHaveBeenCalledTimes(1);
	expect(api.saveHand).toHaveBeenCalledWith(1, { line: 's k9s a', draft: false });
	expect(document.activeElement).toBe(input);
});

test('the other-amount field keeps the focus', async () => {
	// Review Focus 3
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 'basjd450cckh7s2dx600');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	field.focus();
	await fireEvent.click(field);
	expect(document.activeElement).toBe(field);
	// Entrée y insère le montant et rend le focus à la ligne ; Échap le rend sans rien insérer.
	await type(field, '1250');
	await press(field, 'Enter');
	expect(input.value).toBe('basjd450cckh7s2dx600 1250');
	expect(document.activeElement).toBe(input);
});

test('Escape in the other-amount field returns to the line', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 'basjd450cckh7s2dx600');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	field.focus();
	await type(field, '1250');
	await press(field, 'Escape');
	expect(input.value).toBe('basjd450cckh7s2dx600');
	expect(document.activeElement).toBe(input);
});

test('position switch writes the header letter', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	const segment = (name: string) => screen.getByRole('button', { name });
	expect(segment('BTN').getAttribute('aria-pressed')).toBe('true');
	await click(segment('SB'));
	expect(input.value).toBe('s');
	expect(segment('SB').getAttribute('aria-pressed')).toBe('true');
	expect(segment('BTN').getAttribute('aria-pressed')).toBe('false');
	await click(segment('BB'));
	expect(input.value).toBe('g');
	expect(document.activeElement).toBe(input);
});

test('Retirer drops the last token', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 'basjd450cckh7s2d');
	await click(screen.getByRole('button', { name: 'Retirer' }));
	expect(input.value).toBe('basjd450cckh7s');
	expect(document.activeElement).toBe(input);
});

test('a recalled hand: Retirer reads the line in its own context', async () => {
	// Main à 3 joueurs rappelée dans une session tête-à-tête.
	vi.mocked(api.getHand).mockImplementation(async (id) => hands[id]);
	render(Page, { props: { data: { session: three } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await walk(input, 'ArrowUp', 3);
	await walk(input, 'ArrowUp', 2);
	await walk(input, 'ArrowUp', 1);
	await click(screen.getByRole('button', { name: 'Retirer' }));
	expect(input.value).toBe(MAIN_A.slice(0, -1));
});

test('text left in « autre montant » does not carry over to the next player', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 'basjd450cckh7s2dx');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	field.focus();
	await type(field, '900');
	// Marc mise au bouton prédéfini : c'est à Héros, le champ est vide.
	expect(screen.getByText('À Marc de parler')).toBeTruthy();
	await click(screen.getByRole('button', { name: `Pot · 1${N}350` }));
	expect(input.value).toBe('basjd450cckh7s2dx 1350');
	expect(screen.getByText('À Héros de parler')).toBeTruthy();
	expect((screen.getByPlaceholderText('autre montant') as HTMLInputElement).value).toBe('');
});
