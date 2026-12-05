import { fireEvent, getDefaultNormalizer, render, screen, within } from '@testing-library/svelte';
import { beforeAll, expect, test, vi } from 'vitest';
import { parseLine } from '#lib/engine.ts';
import { ctxA, loadEngine, press, type } from '#lib/test-utils.ts';
import type { Legal } from '#lib/types/Legal.ts';
import ActionBar from './ActionBar.svelte';

beforeAll(loadEngine);

// Le normaliseur par défaut change U+202F en espace dans le texte du nœud, pas dans le texte cherché.
const exact = { normalizer: getDefaultNormalizer({ collapseWhitespace: false }) };
const N = ' ';

/** Barre d'actions de la ligne (contexte de la main A) ; `patch` modifie `legal`. */
function setup(line: string, patch: Partial<Legal> = {}) {
	const result = parseLine(ctxA, line);
	const exp = result.expect;
	if (typeof exp !== 'object' || !('Action' in exp)) throw new Error(`no action: ${line}`);
	const act = { ...exp.Action, legal: { ...exp.Action.legal, ...patch } };
	const onappend = vi.fn();
	const onreturn = vi.fn();
	render(ActionBar, { props: { ctx: ctxA, line, result, act, onappend, onreturn } });
	return { onappend, onreturn };
}

test('buttons from legal, call appends c', async () => {
	const { onappend } = setup('basjd450cckh7s2dx600');
	expect(screen.getByText('À Héros de parler')).toBeTruthy();
	await fireEvent.click(screen.getByRole('button', { name: 'Payer 600' }));
	expect(onappend).toHaveBeenCalledWith('c');
	await fireEvent.click(screen.getByRole('button', { name: 'Passer' }));
	expect(onappend).toHaveBeenCalledWith('f');
	await fireEvent.click(screen.getByRole('button', { name: `Tapis 5${N}950` }));
	expect(onappend).toHaveBeenCalledWith('a');
	expect(screen.queryByRole('button', { name: 'Check' })).toBeNull();
	expect(screen.getByRole('group', { name: 'Relancer à' })).toBeTruthy();
	expect(
		screen
			.getAllByRole('button')
			.map((b) => b.textContent?.trim())
			.filter((t) => t?.includes(' · '))
	).toEqual([`Min · 1${N}200`, `33${N}% · 1${N}442`, `50${N}% · 1${N}875`, `75${N}% · 2${N}513`, `Pot · 3${N}150`]);
	await fireEvent.click(screen.getByRole('button', { name: `50${N}% · 1${N}875` }));
	expect(onappend).toHaveBeenLastCalledWith('1875');
});

test('keys are shown but not read out', () => {
	setup('basjd450cckh7s2dx600');
	const call = screen.getByRole('button', { name: 'Payer 600' });
	expect(call.getAttribute('aria-keyshortcuts')).toBe('C');
	const kbd = call.querySelector('kbd')!;
	expect(kbd.textContent).toBe('C');
	expect(kbd.getAttribute('aria-hidden')).toBe('true');
});

test('free check: no Passer', async () => {
	const { onappend } = setup('b ajo 450 c c / K72r');
	expect(screen.getByText('À Léa de parler')).toBeTruthy();
	expect(screen.queryByRole('button', { name: 'Passer' })).toBeNull();
	expect(screen.queryByRole('button', { name: /^Payer/ })).toBeNull();
	await fireEvent.click(screen.getByRole('button', { name: 'Check' }));
	expect(onappend).toHaveBeenCalledWith('x');
	expect(screen.getByRole('group', { name: 'Miser' })).toBeTruthy();
	expect(screen.getByRole('button', { name: 'Miser' })).toBeTruthy();
});

test('no button stands out', () => {
	setup('basjd450cckh7s2dx600');
	const buttons = within(screen.getByTestId('action-bar')).getAllByRole('button');
	expect(buttons.length).toBeGreaterThan(5);
	expect(new Set(buttons.map((b) => b.className)).size).toBe(1);
	expect(buttons.some((b) => b.hasAttribute('aria-pressed'))).toBe(false);
});

test('a mouse press on a button never takes the focus', async () => {
	setup('basjd450cckh7s2dx600');
	for (const b of within(screen.getByTestId('action-bar')).getAllByRole('button')) {
		expect(await fireEvent.mouseDown(b)).toBe(false);
	}
});

test('no raise possible: no Tapis and no raise group', () => {
	// Review Focus 5
	setup('basjd450cckh7s2dx600', { min_raise_to: null, max_raise_to: null });
	expect(screen.queryByRole('button', { name: /^Tapis/ })).toBeNull();
	expect(screen.queryByRole('group')).toBeNull();
	expect(screen.queryByPlaceholderText('autre montant')).toBeNull();
	expect(screen.getByRole('button', { name: 'Payer 600' })).toBeTruthy();
});

test('other amount: preview, blocking error, Enter inserts, Escape inserts nothing', async () => {
	const { onappend, onreturn } = setup('basjd450cckh7s2dx600');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	expect(field.hasAttribute('data-keeps-focus')).toBe(true);
	await type(field, '1250');
	expect(field.value).toBe('1250');
	expect(screen.getByText(`= 1${N}250 · 6,25 bb · 25${N}% du pot`, exact)).toBeTruthy();
	await press(field, 'Enter');
	expect(onappend).toHaveBeenCalledWith('1250');
	expect(field.value).toBe('');

	await type(field, '500');
	expect(screen.getByText('La relance doit dépasser 600')).toBeTruthy();
	const raise = screen.getByRole('button', { name: 'Relancer' }) as HTMLButtonElement;
	expect(raise.disabled).toBe(true);
	await press(field, 'Enter');
	expect(onappend).toHaveBeenCalledTimes(1);

	await press(field, 'Escape');
	expect(onreturn).toHaveBeenCalledTimes(1);
	expect(onappend).toHaveBeenCalledTimes(1);
	expect(field.value).toBe('');
});

test('other amount: the Relancer button inserts the resolved amount', async () => {
	const { onappend } = setup('basjd450cckh7s2dx600');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	await type(field, 'p50');
	await fireEvent.click(screen.getByRole('button', { name: 'Relancer' }));
	expect(onappend).toHaveBeenCalledWith('1875');
	expect(field.value).toBe('');
});

test('AZERTY: the top row types digits in the amount field', async () => {
	setup('basjd450cckh7s2dx600');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	await fireEvent.keyDown(field, { code: 'Digit1', key: '&' });
	await fireEvent.keyDown(field, { code: 'Digit2', key: 'é' });
	expect(field.value).toBe('12');
});

test('a preset or an action button clears the other-amount field', async () => {
	const { onappend } = setup('basjd450cckh7s2dx600');
	const field = screen.getByPlaceholderText('autre montant') as HTMLInputElement;
	await type(field, '1250');
	await fireEvent.click(screen.getByRole('button', { name: `Pot · 3${N}150` }));
	expect(onappend).toHaveBeenLastCalledWith('3150');
	expect(field.value).toBe('');
	expect(screen.queryByText(/du pot$/)).toBeNull();
	await type(field, '1250');
	await fireEvent.click(screen.getByRole('button', { name: 'Payer 600' }));
	expect(onappend).toHaveBeenLastCalledWith('c');
	expect(field.value).toBe('');
});
