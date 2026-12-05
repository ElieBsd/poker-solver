import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, test } from 'vitest';
import { initEngine, parseLine } from './engine';
import {
	appendToken,
	cardGlue,
	dropLastToken,
	endsOnUnfinishedNumber,
	insertText,
	setHeadLetter,
	underline,
	visibleDiagnostics
} from './line';
import type { Diagnostic } from './types/Diagnostic';
import type { SessionCtx } from './types/SessionCtx';

const ctxA: SessionCtx = {
	players: ['Héros', 'Léa', 'Marc'],
	hero: 0,
	stacks: [6400, 4150, 9800],
	levels: [{ sb: 100, bb: 200 }],
	level_index: 0,
	default_button: 0
};

beforeAll(async () => {
	await initEngine(readFileSync(join(import.meta.dirname, './engine-pkg/engine_wasm_bg.wasm')));
});

const diag = (start: number, end: number): Diagnostic => ({
	severity: 'Error',
	start,
	end,
	code: 'relance_trop_petite',
	message: 'La relance doit dépasser 200'
});

describe('endsOnUnfinishedNumber', () => {
	test('digits, possibly with a decimal separator, are unfinished', () => {
		for (const line of ['4', 'b asjd 45', 'x 2,', 'x 2,5', 'x 2.5', 'n2', 'p6']) {
			expect(endsOnUnfinishedNumber(line), line).toBe(true);
		}
	});
	test('a separator, a suffix or a letter finishes it', () => {
		for (const line of ['', '45 ', '45/', '2,5b', '1,2k', 'x', '450f', 'asjd', 'p']) {
			expect(endsOnUnfinishedNumber(line), line).toBe(false);
		}
	});
});

describe('visibleDiagnostics', () => {
	test('a diagnostic ending on an unfinished number at the end waits', () => {
		expect(visibleDiagnostics('basjd4', [diag(5, 6)], false)).toEqual([]);
		expect(visibleDiagnostics('basjd2,5', [diag(5, 8)], false)).toEqual([]);
	});
	test('Enter reveals everything', () => {
		expect(visibleDiagnostics('basjd4', [diag(5, 6)], true)).toEqual([diag(5, 6)]);
	});
	test('shown once the number is closed or when it is not at the end', () => {
		expect(visibleDiagnostics('basjd4 ', [diag(5, 6)], false)).toEqual([diag(5, 6)]);
		expect(visibleDiagnostics('basjd4x', [diag(5, 6)], false)).toEqual([diag(5, 6)]);
		expect(visibleDiagnostics('basjd2b', [diag(5, 7)], false)).toEqual([diag(5, 7)]);
	});
	test('ranges count characters, not UTF-16 units', () => {
		// « é » est un caractère ; le 4 final est le 3e caractère.
		expect(visibleDiagnostics('é 4', [diag(2, 3)], false)).toEqual([]);
	});
	test('real engine: typing 450 never flashes relance_trop_petite', () => {
		for (const line of ['basjd4', 'basjd45', 'basjd450']) {
			const r = parseLine(ctxA, line);
			expect(visibleDiagnostics(line, r.diagnostics, false), line).toEqual([]);
		}
		const done = parseLine(ctxA, 'basjd4 ');
		expect(visibleDiagnostics('basjd4 ', done.diagnostics, false).map((d) => d.code)).toEqual([
			'relance_trop_petite'
		]);
	});
});

describe('insertText', () => {
	test('inserts at the caret', () => {
		expect(insertText('ab', 1, 1, '4')).toEqual({ value: 'a4b', caret: 2 });
		expect(insertText('', 0, 0, '4')).toEqual({ value: '4', caret: 1 });
	});
	test('replaces the selection', () => {
		expect(insertText('abcd', 1, 3, '9')).toEqual({ value: 'a9d', caret: 2 });
	});
});

describe('underline', () => {
	test('marks the ranges, errors over warnings', () => {
		const warn: Diagnostic = { ...diag(0, 3), severity: 'Warning' };
		expect(underline('abcdef', [warn, diag(2, 4)])).toEqual([
			{ text: 'ab', mark: 'warning' },
			{ text: 'cd', mark: 'error' },
			{ text: 'ef', mark: null }
		]);
	});
	test('character ranges with non-ASCII text', () => {
		expect(underline('é4x', [diag(1, 2)])).toEqual([
			{ text: 'é', mark: null },
			{ text: '4', mark: 'error' },
			{ text: 'x', mark: null }
		]);
		expect(underline('', [diag(0, 0)])).toEqual([]);
	});
});

describe('appendToken', () => {
	test('a word gets a space unless the line is empty or ends with a separator', () => {
		expect(appendToken('', 'As')).toBe('As');
		expect(appendToken('b', 'As')).toBe('b As');
		expect(appendToken('450', '1500')).toBe('450 1500');
		expect(appendToken('basjd450cc ', 'x')).toBe('basjd450cc x');
	});
	test('attached cards, new street, shown cards', () => {
		expect(appendToken('b As', 'Jd', 'attach')).toBe('b AsJd');
		expect(appendToken('b AsJd 450 c c', 'Kh', 'street')).toBe('b AsJd 450 c c / Kh');
		expect(appendToken('basjd450cc ', 'Kh', 'street')).toBe('basjd450cc / Kh');
		expect(appendToken('b AsJd 450 c c / Kh', '7s', 'attach')).toBe('b AsJd 450 c c / Kh7s');
		expect(appendToken('… c', 'Qh', 'show')).toBe('… c v Qh');
		expect(appendToken('… c v Qh', 'Qd', 'attach')).toBe('… c v QhQd');
	});
});

describe('cardGlue', () => {
	test('hero cards', () => {
		expect(cardGlue('', 'HeroCards')).toBe('word');
		expect(cardGlue('b As', 'HeroCards')).toBe('attach');
	});
	test('board', () => {
		expect(cardGlue('basjd450cc', { Board: { street: 'Flop', missing: 3 } })).toBe('street');
		expect(cardGlue('basjd450cc / Kh', { Board: { street: 'Flop', missing: 2 } })).toBe('attach');
		expect(cardGlue('… x x', { Board: { street: 'Turn', missing: 1 } })).toBe('street');
	});
	test('shown cards', () => {
		expect(cardGlue('… x x x', 'Outcome')).toBe('show');
		expect(cardGlue('… x x x v', 'Outcome')).toBe('word');
		expect(cardGlue('… x x x v Qh', 'Outcome')).toBe('attach');
	});
});

describe('dropLastToken', () => {
	test('a card when cards are expected, else an amount, else a character', () => {
		expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s2d')).toBe('b AsJd 450 c c / Kh7s');
		expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s2d x 600')).toBe('b AsJd 450 c c / Kh7s2d x');
		expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s2d x p50')).toBe('b AsJd 450 c c / Kh7s2d x');
		// « 5c » n'est pas une carte : « …187 » attend une action.
		expect(dropLastToken(ctxA, 'basjd450cckh7s2dx600 1875c')).toBe('basjd450cckh7s2dx600 1875');
		expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh')).toBe('b AsJd 450 c c');
		expect(dropLastToken(ctxA, 'b AsJd 1,2k')).toBe('b AsJd');
		expect(dropLastToken(ctxA, 'b AsJd')).toBe('b As');
	});
	test('a line ending with a separator loses its last token, not only the separator', () => {
		expect(dropLastToken(ctxA, 'b AsJd 450 ')).toBe('b AsJd');
		expect(dropLastToken(ctxA, 'b AsJd 450 c c / ')).toBe('b AsJd 450 c');
		expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s ')).toBe('b AsJd 450 c c / Kh');
		expect(dropLastToken(ctxA, '  ')).toBe('');
	});
});

describe('setHeadLetter', () => {
	test('replaces or inserts the head letter', () => {
		expect(setHeadLetter('', 'g')).toBe('g');
		expect(setHeadLetter('b', 's')).toBe('s');
		expect(setHeadLetter('As', 's')).toBe('s As');
		expect(setHeadLetter('m5000', 'g')).toBe('g m5000');
	});
});
