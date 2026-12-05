import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeAll, expect, test, vi } from 'vitest';
import { ApiFailure } from '../api';
import { ctxA, ctxB, loadEngine, press, type } from '../test-utils';
import type { HandInput } from '../types/HandInput';
import type { SessionCtx } from '../types/SessionCtx';
import HandLineHarness from './HandLineHarness.svelte';

beforeAll(loadEngine);

/** `saveHand` simulé : se résout après 50 ms. */
function slowSave() {
	return vi.fn((_input: HandInput) => new Promise<void>((resolve) => setTimeout(resolve, 50)));
}

function setup(ctx: SessionCtx, submit = slowSave()) {
	const onshortcut = vi.fn();
	render(HandLineHarness, { props: { ctx, submit, onshortcut } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	return { input, submit, onshortcut };
}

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

test('a finished session: its reason replaces the invalid-context error', async () => {
	const submit = slowSave();
	const ended = 'Session terminée : il reste un seul joueur.';
	render(HandLineHarness, { props: { ctx: { ...ctxB, stacks: [11600, 0] }, submit, ended } });
	expect(screen.getByText(ended)).toBeTruthy();
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 's k9s a');
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText(ended)).toBeTruthy();
	expect(document.body.textContent).not.toContain('Contexte de session invalide');
	expect(document.body.textContent).not.toContain('Ligne incomplète');
});

test('a 422 without diagnostics says nothing is saved', async () => {
	const submit = vi.fn(async (_input: HandInput) => {
		throw new ApiFailure(422, { diagnostics: [] });
	});
	const { input } = setup(ctxB, submit);
	await type(input, 's k9s a');
	await press(input, 'Enter');
	await waitFor(() => expect(screen.getByText("Ligne incomplète : rien n'est enregistré.")).toBeTruthy());
	expect(input.value).toBe('s k9s a');
});

test('browsing a recalled line: ↑ and ↓ go to the page even on a non-empty line', async () => {
	const onshortcut = vi.fn();
	render(HandLineHarness, { props: { ctx: ctxB, submit: slowSave(), onshortcut, line: 's k9s a', browsing: true } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await press(input, 'ArrowUp');
	expect(onshortcut).toHaveBeenCalledWith('recall');
	await press(input, 'ArrowDown');
	expect(onshortcut).toHaveBeenCalledWith('recallNewer');
});

test('Enter on an incomplete line says nothing is saved', async () => {
	const { input, submit } = setup(ctxB);
	await type(input, 's k9');
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText("Ligne incomplète : rien n'est enregistré.")).toBeTruthy();
});

test('a warning hidden on a trailing amount is shown by a first Enter, saved by a second', async () => {
	const { input, submit } = setup(ctxA);
	await type(input, 'basjd300');
	expect(document.body.textContent).not.toContain('Relance sous le minimum');
	await press(input, 'Enter');
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText('Relance sous le minimum (400) : acceptée')).toBeTruthy();
	await press(input, 'Enter');
	expect(submit).toHaveBeenCalledTimes(1);
	expect(submit).toHaveBeenCalledWith({ line: 'basjd300', draft: false });
	await waitFor(() => expect(input.value).toBe(''));
});

test('a warning already visible does not cost a second Enter', async () => {
	const { input, submit } = setup(ctxB);
	await type(input, 's k9s 9000 ');
	expect(screen.getByText(/Montant ramené au tapis/)).toBeTruthy();
	await press(input, 'Enter');
	expect(submit).toHaveBeenCalledTimes(1);
});

// Méthodes appelées par la zone de commande (spec interface table § 5.5).
function withMethods(line = '', ctx: SessionCtx = ctxA) {
	const submit = slowSave();
	const { component } = render(HandLineHarness, { props: { ctx, submit, line } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	return { component, input, submit };
}

test('append writes at the end of the line, caret at the end, focus kept', async () => {
	const { component, input } = withMethods();
	input.blur();
	component.append('As');
	component.append('Jd', 'attach');
	expect(input.value).toBe('AsJd');
	expect(input.selectionStart).toBe(4);
	expect(document.activeElement).toBe(input);
	// Curseur au milieu : l'ajout se fait quand même en fin de ligne.
	input.setSelectionRange(1, 1);
	component.append('450');
	expect(input.value).toBe('AsJd 450');
	expect(input.selectionStart).toBe(8);
	// La valeur liée suit : la forme canonique est celle de la nouvelle ligne.
	await waitFor(() => expect(screen.getByText('AsJd 450')).toBeTruthy());
});

test('dropLast removes the last token, setHead writes the head letter', () => {
	const { component, input } = withMethods('b AsJd 450');
	component.dropLast();
	expect(input.value).toBe('b AsJd');
	component.setHead('g');
	expect(input.value).toBe('g AsJd');
	expect(input.selectionStart).toBe(6);
});

test('setHead on a bare head letter replaces it', () => {
	const { component, input } = withMethods('b');
	component.setHead('g');
	expect(input.value).toBe('g');
});

test('save is Enter: same lock, saved once', async () => {
	const { component, input, submit } = withMethods('s k9s a', ctxB);
	void component.save();
	void component.save();
	expect(submit).toHaveBeenCalledTimes(1);
	expect(submit).toHaveBeenCalledWith({ line: 's k9s a', draft: false });
	await waitFor(() => expect(input.value).toBe(''));
	expect(submit).toHaveBeenCalledTimes(1);
});

test('save reveals a hidden trailing diagnostic first, like Enter', async () => {
	const { component, submit } = withMethods('basjd300');
	await component.save();
	expect(submit).not.toHaveBeenCalled();
	expect(screen.getByText('Relance sous le minimum (400) : acceptée')).toBeTruthy();
	await component.save();
	expect(submit).toHaveBeenCalledTimes(1);
});
