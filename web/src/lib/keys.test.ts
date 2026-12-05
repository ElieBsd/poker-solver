import { expect, test } from 'vitest';
import { digitFromKey, shortcutFromKey, type KeyLike } from './keys';

const k = (code: string, key: string, mods: Partial<KeyLike> = {}): KeyLike => ({
	code,
	key,
	ctrlKey: false,
	altKey: false,
	metaKey: false,
	...mods
});

test('top-row digits work on AZERTY without Shift', () => {
	expect(digitFromKey(k('Digit4', "'"))).toBe('4');
	expect(digitFromKey(k('Digit0', 'à'))).toBe('0');
	expect(digitFromKey(k('Digit4', '4'))).toBe('4');
	expect(digitFromKey(k('Digit4', '4', { ctrlKey: true }))).toBeNull();
	expect(digitFromKey(k('KeyA', 'a'))).toBeNull();
});

test('digits ignore Alt and Meta, keep numpad as typed', () => {
	expect(digitFromKey(k('Digit7', 'è', { altKey: true }))).toBeNull();
	expect(digitFromKey(k('Digit7', 'è', { metaKey: true }))).toBeNull();
	expect(digitFromKey(k('Numpad7', '7'))).toBeNull();
});

test('shortcuts', () => {
	expect(shortcutFromKey(k('Enter', 'Enter'), false)).toBe('save');
	expect(shortcutFromKey(k('Enter', 'Enter'), true)).toBe('openLast');
	expect(shortcutFromKey(k('Enter', 'Enter', { ctrlKey: true }), false)).toBe('draft');
	expect(shortcutFromKey(k('ArrowUp', 'ArrowUp'), true)).toBe('recall');
	expect(shortcutFromKey(k('ArrowUp', 'ArrowUp'), false)).toBeNull();
	expect(shortcutFromKey(k('ArrowUp', 'ArrowUp', { ctrlKey: true }), false)).toBe('levelUp');
	expect(shortcutFromKey(k('ArrowDown', 'ArrowDown', { ctrlKey: true }), false)).toBe('levelDown');
	expect(shortcutFromKey(k('KeyD', 'd', { ctrlKey: true }), false)).toBe('duplicate');
	expect(shortcutFromKey(k('Escape', 'Escape'), false)).toBe('clear');
	expect(shortcutFromKey(k('Slash', '?'), false)).toBe('help');
});

test('macOS: Cmd stands for Ctrl; plain letters are not shortcuts', () => {
	expect(shortcutFromKey(k('Enter', 'Enter', { metaKey: true }), false)).toBe('draft');
	expect(shortcutFromKey(k('KeyD', 'd', { metaKey: true }), false)).toBe('duplicate');
	expect(shortcutFromKey(k('ArrowUp', 'ArrowUp', { metaKey: true }), true)).toBe('levelUp');
	expect(shortcutFromKey(k('KeyD', 'd'), false)).toBeNull();
	expect(shortcutFromKey(k('Comma', '?'), false)).toBe('help'); // AZERTY : Maj + virgule
	expect(shortcutFromKey(k('ArrowDown', 'ArrowDown'), true)).toBeNull();
});

test('while a recalled line is untouched, ↑ goes further back and ↓ comes forward', () => {
	expect(shortcutFromKey(k('ArrowUp', 'ArrowUp'), false, true)).toBe('recall');
	expect(shortcutFromKey(k('ArrowDown', 'ArrowDown'), false, true)).toBe('recallNewer');
	expect(shortcutFromKey(k('ArrowDown', 'ArrowDown'), false, false)).toBeNull();
	expect(shortcutFromKey(k('ArrowUp', 'ArrowUp', { ctrlKey: true }), false, true)).toBe('levelUp');
	expect(shortcutFromKey(k('ArrowDown', 'ArrowDown', { ctrlKey: true }), false, true)).toBe('levelDown');
});
