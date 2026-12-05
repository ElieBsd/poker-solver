import { render, screen, within } from '@testing-library/svelte';
import { beforeAll, expect, test } from 'vitest';
import { parseLine } from '#lib/engine.ts';
import { tableView } from '#lib/table.ts';
import { ctxA, ctxB, loadEngine } from '#lib/test-utils.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';
import PokerTable from './PokerTable.svelte';

beforeAll(loadEngine);

const N = ' ';
const viewOf = (l: string, ctx: SessionCtx = ctxA) => tableView(ctx, l, parseLine(ctx, l))!;

test('seats, stacks, bets, dealer and a single seat to act', () => {
	render(PokerTable, { props: { view: viewOf('basjd450cckh7s2dx600') } });
	const seat = (n: number) => screen.getByTestId(`seat-${n}`).textContent;
	expect(seat(0)).toContain('Héros');
	expect(seat(0)).toContain('BTN');
	expect(seat(0)).toContain(`5${N}950 · 29,8 bb`);
	expect(seat(0)).toContain('À parler');
	expect(seat(1)).toContain(`3${N}700`);
	expect(seat(1)).toContain('Check');
	expect(seat(2)).toContain(`8${N}750`);
	expect(seat(2)).toContain('Mise');
	expect(screen.getByTestId('bet-2').textContent).toContain('600');
	expect(screen.getAllByText('À parler')).toHaveLength(1);
	expect(screen.getAllByTestId('dealer')).toHaveLength(1);
	expect(within(screen.getByTestId('seat-0')).getByTestId('dealer')).toBeTruthy();
	expect(screen.getByTestId('pot').textContent).toBe(`Pot 1${N}350 · 6,75 bb`);
	expect(screen.getByTestId('total').textContent).toBe(`Total 1${N}950`);
	expect(screen.getByTestId('poker-table').getAttribute('aria-hidden')).toBe('true');
});

test('state before an error is flagged', () => {
	render(PokerTable, { props: { view: viewOf('basjd450cckh7s2dx600 x') } });
	expect(screen.getByText("État avant l'erreur")).toBeTruthy();
});

test('side pots are shown when there is more than one', () => {
	render(PokerTable, { props: { view: viewOf('b asjd a c c') } });
	expect(screen.getByTestId('side-pots').textContent).toBe(
		`Pot principal 12${N}450 · Pot annexe 4${N}500`
	);
});

test('compact: side pots on their own row, the pot and total row stays short', () => {
	const view = viewOf('b asjd a c c');
	const { unmount } = render(PokerTable, { props: { view, compact: true, readonly: true } });
	const side = screen.getByTestId('side-pots');
	expect(side.textContent).toBe(`Pot principal 12${N}450 · Pot annexe 4${N}500`);
	expect(side.closest('.sub')).toBeNull();
	expect(side.classList.contains('side-row')).toBe(true);
	unmount();
	render(PokerTable, { props: { view } });
	expect(screen.getByTestId('side-pots').closest('.sub')).not.toBeNull();
});

test('empty line: blinds in front of the blinds, no central pot, nobody to act', () => {
	render(PokerTable, { props: { view: viewOf('') } });
	expect(screen.getByTestId('bet-1').textContent).toContain('100');
	expect(screen.getByTestId('bet-2').textContent).toContain('200');
	expect(screen.queryByTestId('bet-0')).toBeNull();
	expect(screen.queryByTestId('pot')).toBeNull();
	expect(screen.getByTestId('total').textContent).toBe('Total 300');
	expect(screen.queryByText('À parler')).toBeNull();
});

test('cards are drawn face up with rank and suit, opponents face down', () => {
	render(PokerTable, { props: { view: viewOf('basjd450cckh7s2dx600') } });
	const hero = screen.getByTestId('seat-0');
	expect(hero.querySelectorAll('.card.face')).toHaveLength(2);
	expect(hero.textContent).toContain('A♠');
	expect(hero.textContent).toContain('J♦');
	expect(screen.getByTestId('seat-1').querySelectorAll('.card.back')).toHaveLength(2);
	expect(screen.getByTestId('board').querySelectorAll('.card.face')).toHaveLength(3);
	expect(screen.getByTestId('board').querySelectorAll('.card.slot')).toHaveLength(2);
});

test('assumed suits carry the tooltip', () => {
	render(PokerTable, { props: { view: viewOf('b ajo 450 c c / K72r') } });
	expect(screen.getAllByTitle('Couleur supposée')).toHaveLength(5);
});

test('a flop being typed: pending cards and the missing slot are highlighted', () => {
	render(PokerTable, { props: { view: viewOf('basjd450cckh7s') } });
	const board = screen.getByTestId('board');
	expect(board.querySelectorAll('.card.pending')).toHaveLength(2);
	expect(board.querySelectorAll('.card.slot.target')).toHaveLength(1);
	expect(screen.getByText('Flop')).toBeTruthy();
});

test('read-only: no expected-slot highlight and no error flag', () => {
	// Deux tables dans le même document : chaque requête reste dans son conteneur.
	const pending = render(PokerTable, {
		props: { view: viewOf('basjd450cckh7s'), readonly: true, compact: true }
	});
	expect(within(pending.container).getByTestId('board').querySelectorAll('.card.target')).toHaveLength(0);
	const faulty = render(PokerTable, {
		props: { view: viewOf('basjd450cckh7s2dx600 x'), readonly: true }
	});
	expect(within(faulty.container).getByTestId('poker-table')).toBeTruthy();
	expect(within(faulty.container).queryByText("État avant l'erreur")).toBeNull();
});

test('a folded seat is dimmed and keeps « Passe »', () => {
	render(PokerTable, { props: { view: viewOf('basjd450fc') } });
	const lea = screen.getByTestId('seat-1');
	expect(lea.classList.contains('folded')).toBe(true);
	expect(lea.textContent).toContain('Passe');
	expect(lea.querySelectorAll('.card')).toHaveLength(0);
});

test('all-in seat shows the « Tapis » badge instead of its stack', () => {
	render(PokerTable, { props: { view: viewOf('b asjd a c c') } });
	expect(within(screen.getByTestId('seat-0')).getByTestId('stack').textContent).toBe('Tapis');
});

test('hand over: final stacks, hero outcome, no central pot and no « Tapis » badge', () => {
	render(PokerTable, { props: { view: viewOf('s asjd a c / kh7s2d 9s jc p', ctxB) } });
	const hero = screen.getByTestId('seat-0');
	expect(hero.textContent).toContain('Perdu');
	expect(within(hero).getByTestId('stack').textContent).toBe('0 · 0,0 bb');
	expect(screen.getByText('Main terminée')).toBeTruthy();
	expect(screen.queryByTestId('pot')).toBeNull();
	expect(screen.queryByTestId('total')).toBeNull();
	expect(document.body.textContent).not.toContain('Tapis');
});

test('« Total » only when it differs from the pot', () => {
	// Street close (flop attendu) : le total répéterait le pot.
	const closed = render(PokerTable, { props: { view: viewOf('basjd450cc') } });
	expect(within(closed.container).getByTestId('pot').textContent).toContain(`1${N}350`);
	expect(within(closed.container).queryByTestId('total')).toBeNull();
	// Mise devant un joueur : le total dit autre chose.
	const open = render(PokerTable, { props: { view: viewOf('basjd450cckh7s2dx600') } });
	expect(within(open.container).getByTestId('total').textContent).toBe(`Total 1${N}950`);
});
