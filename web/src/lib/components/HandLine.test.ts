import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeAll, expect, test, vi } from 'vitest';
import { ApiFailure } from '../api';
import { initEngine } from '../engine';
import type { HandInput } from '../types/HandInput';
import type { SessionCtx } from '../types/SessionCtx';
import HandLine from './HandLine.svelte';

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
	await initEngine(readFileSync(join(import.meta.dirname, '../engine-pkg/engine_wasm_bg.wasm')));
});

/** `saveHand` simulé : se résout après 50 ms. */
function slowSave() {
	return vi.fn((_input: HandInput) => new Promise<void>((resolve) => setTimeout(resolve, 50)));
}

function setup(ctx: SessionCtx, submit = slowSave()) {
	const onshortcut = vi.fn();
	render(HandLine, { props: { ctx, submit, onshortcut } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	return { input, submit, onshortcut };
}

function codeOf(ch: string): string {
	if (/[0-9]/.test(ch)) return `Digit${ch}`;
	if (/[a-z]/i.test(ch)) return `Key${ch.toUpperCase()}`;
	return ch === ' ' ? 'Space' : '';
}

/** Frappe comme un navigateur : `keydown`, puis insertion et `input` si rien ne l'a empêché. */
async function type(input: HTMLInputElement, text: string) {
	for (const ch of text) {
		const notPrevented = await fireEvent.keyDown(input, { key: ch, code: codeOf(ch) });
		if (notPrevented) {
			const s = input.selectionStart ?? input.value.length;
			const e = input.selectionEnd ?? s;
			input.value = input.value.slice(0, s) + ch + input.value.slice(e);
			input.setSelectionRange(s + 1, s + 1);
			await fireEvent.input(input);
		}
	}
}

const press = (input: HTMLInputElement, key: string, mods: Partial<KeyboardEventInit> = {}) =>
	fireEvent.keyDown(input, { key, code: key, ...mods });

test('double_enter_saves_once', async () => {
	const { input, submit } = setup(ctxB);
	await type(input, 's k9s a');
	await press(input, 'Enter');
	await press(input, 'Enter');
	expect(submit).toHaveBeenCalledTimes(1);
	expect(submit).toHaveBeenCalledWith({ line: 's k9s a', draft: false });
	expect(input.value).toBe('s k9s a');
	await waitFor(() => expect(input.value).toBe(''));
	expect(submit).toHaveBeenCalledTimes(1);
});

test('azerty_digit_is_inserted', async () => {
	const { input } = setup(ctxA);
	await fireEvent.keyDown(input, { code: 'Digit4', key: "'" });
	expect(input.value).toBe('4');
	expect(input.value).not.toContain("'");
});

test('digit goes to the caret and replaces the selection', async () => {
	const { input } = setup(ctxA);
	await type(input, 'basjd50');
	input.setSelectionRange(5, 5);
	await fireEvent.keyDown(input, { code: 'Digit4', key: "'" });
	expect(input.value).toBe('basjd450');
	expect(input.selectionStart).toBe(6);
	input.setSelectionRange(5, 8);
	await fireEvent.keyDown(input, { code: 'Digit9', key: 'ç' });
	expect(input.value).toBe('basjd9');
});

test('invalid_line_is_not_sent', async () => {
	const { input, submit } = setup(ctxB);
	await type(input, 's aj a');
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText('Précise s (assorties) ou o (dépareillées)')).toBeTruthy();
	expect(input.value).toBe('s aj a');
});

test('draft_is_sent_even_when_invalid', async () => {
	const { input, submit } = setup(ctxB);
	await type(input, 's aj a');
	await press(input, 'Enter', { ctrlKey: true });
	expect(submit).toHaveBeenCalledWith({ line: 's aj a', draft: true });
});

test('no_advice_before_validation', async () => {
	const { input } = setup(ctxB);
	await type(input, 's k9s a');
	const text = document.body.textContent ?? '';
	expect(text).not.toContain('TAPIS');
	expect(text).not.toContain('EV');
});

test('server_422_shows_diagnostics', async () => {
	const failure = new ApiFailure(422, {
		diagnostics: [
			{ severity: 'Error', start: 2, end: 4, code: 'carte_double', message: 'Carte déjà utilisée : Kh' }
		]
	});
	const submit = vi.fn((_input: HandInput) => Promise.reject(failure));
	const { input } = setup(ctxB, submit);
	await type(input, 's k9s a');
	await press(input, 'Enter');
	await waitFor(() => expect(screen.getByText('Carte déjà utilisée : Kh')).toBeTruthy());
	expect(input.value).toBe('s k9s a');
});

test('an amount being typed shows no error until a separator or Enter', async () => {
	const { input, submit } = setup(ctxA);
	await type(input, 'basjd4');
	expect(document.body.textContent).not.toContain('La relance doit dépasser');
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText('La relance doit dépasser 200')).toBeTruthy();
});

test('Escape clears, other shortcuts go to the page', async () => {
	const { input, onshortcut } = setup(ctxB);
	await press(input, 'ArrowUp');
	expect(onshortcut).toHaveBeenCalledWith('recall');
	await press(input, 'Enter');
	expect(onshortcut).toHaveBeenCalledWith('openLast');
	await type(input, 's k9s');
	await press(input, 'Escape');
	expect(input.value).toBe('');
	expect(onshortcut).toHaveBeenCalledWith('clear');
});

test('a busted player: the invalid context is explained', async () => {
	const { input, submit } = setup({ ...ctxB, stacks: [11600, 0] });
	await type(input, 's k9s a');
	expect(screen.getByText('Contexte de session invalide')).toBeTruthy();
	expect(screen.getByText("Marc n'a plus de jetons : la session ne peut pas continuer.")).toBeTruthy();
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
});

test('Enter on an incomplete line says nothing is saved', async () => {
	const { input, submit } = setup(ctxB);
	await type(input, 's k9');
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText("Ligne incomplète : rien n'est enregistré.")).toBeTruthy();
});
