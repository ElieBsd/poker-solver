import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeAll, expect, test, vi } from 'vitest';
import { parseLine } from '#lib/engine.ts';
import { tableView } from '#lib/table.ts';
import { ctxA, loadEngine } from '#lib/test-utils.ts';
import CardPicker from './CardPicker.svelte';

beforeAll(loadEngine);

const viewOf = (line: string) => tableView(ctxA, line, parseLine(ctxA, line));

function setup(line: string, title = 'Flop ? (3 cartes)') {
	const onpick = vi.fn();
	const onremove = vi.fn();
	const onescape = vi.fn();
	render(CardPicker, { props: { view: viewOf(line), title, onpick, onremove, onescape } });
	return { onpick, onremove, onescape };
}

const cell = (name: string) => screen.getByRole('gridcell', { name });

test('52 cards with accessible names, used cards disabled', () => {
	setup('basjd450cckh7s');
	expect(screen.getByRole('grid', { name: 'Sélecteur de cartes' })).toBeTruthy();
	expect(screen.getByText('Flop ? (3 cartes)')).toBeTruthy();
	expect(screen.getAllByRole('gridcell')).toHaveLength(52);
	expect(cell('As de pique').getAttribute('aria-disabled')).toBe('true');
	expect(cell('As de pique').getAttribute('title')).toBe('Déjà utilisée');
	expect(cell('Dame de carreau').getAttribute('aria-disabled')).toBeNull();
	expect(screen.getByRole('row', { name: 'Cœurs' })).toBeTruthy();
	expect(screen.getAllByRole('row').map((r) => r.getAttribute('aria-label'))).toEqual([
		'Piques',
		'Cœurs',
		'Carreaux',
		'Trèfles'
	]);
	// Rangée des piques : de l'as au deux, symbole en tête.
	const spades = screen.getByRole('row', { name: 'Piques' });
	expect(spades.textContent?.startsWith('♠')).toBe(true);
	expect(
		Array.from(spades.querySelectorAll('[role="gridcell"]')).map((c) => c.getAttribute('aria-label'))
	).toEqual([
		'As de pique',
		'Roi de pique',
		'Dame de pique',
		'Valet de pique',
		'Dix de pique',
		'Neuf de pique',
		'Huit de pique',
		'Sept de pique',
		'Six de pique',
		'Cinq de pique',
		'Quatre de pique',
		'Trois de pique',
		'Deux de pique'
	]);
});

test('clicking an available card picks it, a used card does nothing', async () => {
	const { onpick } = setup('basjd450cckh7s');
	await fireEvent.click(cell('Deux de carreau'));
	expect(onpick).toHaveBeenCalledWith('2d');
	await fireEvent.click(cell('As de pique'));
	expect(onpick).toHaveBeenCalledTimes(1);
});

test('clicking the last pending card removes it, an earlier one does nothing', async () => {
	const { onpick, onremove } = setup('basjd450cckh7s');
	expect(cell('Sept de pique').getAttribute('aria-selected')).toBe('true');
	await fireEvent.click(cell('Roi de cœur'));
	expect(onremove).not.toHaveBeenCalled();
	await fireEvent.click(cell('Sept de pique'));
	expect(onremove).toHaveBeenCalledTimes(1);
	expect(onpick).not.toHaveBeenCalled();
});

test('assumed cards stay clickable', async () => {
	const { onpick } = setup('b ajo 450 c c / K72r');
	const assumed = cell('As de pique');
	expect(assumed.getAttribute('aria-disabled')).toBeNull();
	expect(assumed.classList.contains('assumed')).toBe(true);
	await fireEvent.click(assumed);
	expect(onpick).toHaveBeenCalledWith('As');
});

test('a mouse press never takes the focus', async () => {
	setup('');
	expect(await fireEvent.mouseDown(cell('Roi de cœur'))).toBe(false);
});

test('keyboard: roving focus, arrows move, Enter picks, Escape returns to the line', async () => {
	const { onpick, onescape } = setup('');
	const cells = screen.getAllByRole('gridcell');
	expect(cells.filter((c) => c.getAttribute('tabindex') === '0')).toEqual([cell('As de pique')]);
	cell('As de pique').focus();
	await fireEvent.keyDown(cell('As de pique'), { key: 'ArrowRight' });
	expect(document.activeElement).toBe(cell('Roi de pique'));
	expect(cell('Roi de pique').getAttribute('tabindex')).toBe('0');
	expect(cell('As de pique').getAttribute('tabindex')).toBe('-1');
	await fireEvent.keyDown(cell('Roi de pique'), { key: 'Enter' });
	expect(onpick).toHaveBeenCalledWith('Ks');
	await fireEvent.keyDown(cell('Roi de pique'), { key: 'ArrowDown' });
	expect(document.activeElement).toBe(cell('Roi de cœur'));
	await fireEvent.keyDown(cell('Roi de cœur'), { key: ' ' });
	expect(onpick).toHaveBeenCalledWith('Kh');
	await fireEvent.keyDown(cell('Roi de cœur'), { key: 'ArrowLeft' });
	await fireEvent.keyDown(cell('As de cœur'), { key: 'ArrowLeft' });
	expect(document.activeElement).toBe(cell('As de cœur'));
	await fireEvent.keyDown(cell('As de cœur'), { key: 'ArrowUp' });
	await fireEvent.keyDown(cell('As de pique'), { key: 'ArrowUp' });
	expect(document.activeElement).toBe(cell('As de pique'));
	await fireEvent.keyDown(cell('As de pique'), { key: 'Escape' });
	expect(onescape).toHaveBeenCalledTimes(1);
});
