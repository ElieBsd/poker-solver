import { beforeAll, expect, test } from 'vitest';
import { parseLine } from './engine';
import { presets, previewAmount } from './presets';
import { ctxA, loadEngine } from './test-utils';

const N = ' ';

beforeAll(loadEngine);

const texts = (line: string) => presets(ctxA, line, parseLine(ctxA, line)).map((p) => p.text);

test('preflop, nobody has raised: bb sizes', () =>
	expect(texts('basjd')).toEqual(['Min · 400', '2,5 bb · 500', '3 bb · 600', '3,5 bb · 700']));

test('preflop facing a raise: multiples of the current bet', () =>
	expect(texts('basjd450')).toEqual([
		`Min · 700`,
		`×2,5 · 1${N}125`,
		`×3 · 1${N}350`,
		`×3,5 · 1${N}575`
	]));

test('postflop: pot fractions, amounts from the engine', () =>
	expect(texts('basjd450cckh7s2dx600')).toEqual([
		`Min · 1${N}200`,
		`33${N}% · 1${N}442`,
		`50${N}% · 1${N}875`,
		`75${N}% · 2${N}513`,
		`Pot · 3${N}150`
	]));

test('amounts at or above the all-in are not offered', () =>
	expect(texts('basjd450cckh7s2dx600 1875')).toEqual([`Min · 3${N}150`]));

test('no preset when no action is expected or on a line with an error', () => {
	expect(texts('basjd450cc')).toEqual([]);
	expect(texts('basjd450cckh7s2dx600 x')).toEqual([]);
});

test('other amount: preview, engine messages, blocking errors', () => {
	const line = 'basjd450cckh7s2dx600';
	const r = parseLine(ctxA, line);
	expect(previewAmount(ctxA, line, r, '1250')).toEqual({
		amount: 1250,
		detail: `= 1${N}250 · 6,25 bb · 25${N}% du pot`,
		messages: [],
		blocked: false
	});
	expect(previewAmount(ctxA, line, r, '1,2k').amount).toBe(1200);
	expect(previewAmount(ctxA, line, r, '6b').amount).toBe(1200);
	const low = previewAmount(ctxA, line, r, '500');
	expect([low.blocked, low.messages.map((d) => d.message)]).toEqual([
		true,
		['La relance doit dépasser 600']
	]);
	const under = previewAmount(ctxA, line, r, '1000');
	expect([under.amount, under.blocked, under.messages[0].message]).toEqual([
		1000,
		false,
		`Relance sous le minimum (1${N}200) : acceptée`
	]);
	expect(previewAmount(ctxA, line, r, '9000').messages[0].message).toBe(
		`Montant ramené au tapis (5${N}950)`
	);
	expect(previewAmount(ctxA, line, r, '9000').amount).toBe(5950);
	expect(previewAmount(ctxA, line, r, '').blocked).toBe(true);
});
