import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeAll, expect, test, vi } from 'vitest';
import { GUIDE_KEYS } from '#lib/describe.ts';
import { parseLine } from '#lib/engine.ts';
import { tableView } from '#lib/table.ts';
import { ctxA, ctxB, loadEngine } from '#lib/test-utils.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';
import CommandZone from './CommandZone.svelte';

beforeAll(loadEngine);

function setup(line: string, ctx: SessionCtx = ctxA) {
	const result = parseLine(ctx, line);
	const handlers = {
		onappend: vi.fn(),
		onhead: vi.fn(),
		ondrop: vi.fn(),
		onsave: vi.fn(),
		onreturn: vi.fn()
	};
	render(CommandZone, {
		props: { ctx, line, result, view: tableView(ctx, line, result), ...handlers }
	});
	return handlers;
}

test('hero cards: position switch, then the picker; a card is glued to the line', async () => {
	const { onappend, onhead } = setup('');
	expect(screen.getAllByRole('button', { pressed: true }).map((b) => b.textContent)).toEqual([
		'BTN'
	]);
	await fireEvent.click(screen.getByRole('button', { name: 'BB' }));
	expect(onhead).toHaveBeenCalledWith('g');
	await fireEvent.click(screen.getByRole('gridcell', { name: 'As de pique' }));
	expect(onappend).toHaveBeenCalledWith('As', 'word');
});

test('heads-up: two segments, SB and BB, the head letter marks the active one', () => {
	setup('s', ctxB);
	expect(screen.getByRole('button', { name: 'SB' }).getAttribute('aria-pressed')).toBe('true');
	expect(screen.queryByRole('button', { name: 'BTN' })).toBeNull();
	expect(screen.getByRole('button', { name: 'BB' })).toBeTruthy();
});

test('the switch hides once a hero card is typed; the second card is attached', async () => {
	const { onappend } = setup('b As');
	expect(screen.queryByRole('button', { name: 'BTN' })).toBeNull();
	await fireEvent.click(screen.getByRole('gridcell', { name: 'Valet de carreau' }));
	expect(onappend).toHaveBeenCalledWith('Jd', 'attach');
});

test('board: a new street starts with a slash', async () => {
	const { onappend } = setup('basjd450cc');
	expect(screen.getByText('Flop ? (3 cartes)')).toBeTruthy();
	await fireEvent.click(screen.getByRole('gridcell', { name: 'Roi de cœur' }));
	expect(onappend).toHaveBeenCalledWith('Kh', 'street');
});

test('showdown: outcome buttons, shown cards optional', async () => {
	const line = 'basjd450cckh7s2dx600c f9sxxjcxx';
	expect(parseLine(ctxA, line).expect).toBe('Outcome');
	const { onappend } = setup(line);
	expect(screen.getByText('Cartes montrées (facultatif)')).toBeTruthy();
	for (const [name, text] of [
		['Gagné', 'g'],
		['Perdu', 'p'],
		['Égalité', 'e']
	]) {
		await fireEvent.click(screen.getByRole('button', { name }));
		expect(onappend).toHaveBeenLastCalledWith(text);
	}
	await fireEvent.click(screen.getByRole('gridcell', { name: 'Dame de cœur' }));
	expect(onappend).toHaveBeenLastCalledWith('Qh', 'show');
});

test('showdown: outcome buttons wait while a shown card is pending', () => {
	setup('basjd450cckh7s2dx600c f9sxxjcxx v qh');
	expect((screen.getByRole('button', { name: 'Gagné' }) as HTMLButtonElement).disabled).toBe(true);
});

test('hand over: « Main terminée », Retirer and Valider only', async () => {
	const { onsave, ondrop } = setup('s asjd a c / kh7s2d 9s jc p', ctxB);
	expect(screen.getByText('Main terminée')).toBeTruthy();
	expect(screen.queryByRole('grid')).toBeNull();
	expect(screen.getAllByRole('button')).toHaveLength(2);
	await fireEvent.click(screen.getByRole('button', { name: 'Valider' }));
	expect(onsave).toHaveBeenCalledTimes(1);
	await fireEvent.click(screen.getByRole('button', { name: 'Retirer' }));
	expect(ondrop).toHaveBeenCalledTimes(1);
});

test('an empty line: Retirer and Valider disabled', () => {
	setup('');
	expect((screen.getByRole('button', { name: 'Retirer' }) as HTMLButtonElement).disabled).toBe(true);
	expect((screen.getByRole('button', { name: 'Valider' }) as HTMLButtonElement).disabled).toBe(true);
});

test('Retirer and Valider: symbol and key are not read out', () => {
	setup('basjd');
	const drop = screen.getByRole('button', { name: 'Retirer' });
	expect(drop.textContent).toContain('⌫');
	const save = screen.getByRole('button', { name: 'Valider' });
	expect(save.querySelector('kbd')?.textContent).toBe('Entrée');
	expect(save.getAttribute('aria-keyshortcuts')).toBe('Enter');
});

test('no parse result (unreadable context): only the keys, Retirer never parses', async () => {
	const handlers = {
		onappend: vi.fn(),
		onhead: vi.fn(),
		ondrop: vi.fn(),
		onsave: vi.fn(),
		onreturn: vi.fn()
	};
	render(CommandZone, {
		props: { ctx: {} as SessionCtx, line: 'basjd', result: null, view: null, ...handlers }
	});
	expect(screen.getByText(GUIDE_KEYS)).toBeTruthy();
	expect(screen.queryByRole('grid')).toBeNull();
	expect(screen.queryByTestId('action-bar')).toBeNull();
	const drop = screen.getByRole('button', { name: 'Retirer' }) as HTMLButtonElement;
	expect(drop.disabled).toBe(true);
	await fireEvent.click(drop);
	expect(handlers.ondrop).not.toHaveBeenCalled();
	expect((screen.getByRole('button', { name: 'Valider' }) as HTMLButtonElement).disabled).toBe(false);
});
