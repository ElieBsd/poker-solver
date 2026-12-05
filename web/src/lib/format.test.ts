import { describe, expect, test } from 'vitest';
import {
	fmtBb,
	fmtBbFixed,
	fmtChips,
	fmtDecimal,
	fmtEv,
	fmtEvLoss,
	fmtPct,
	fmtTinyBb,
	parseLevels
} from './format';

const NNBSP = ' ';
const MINUS = '−';

describe('format', () => {
	test('chips', () => {
		expect(fmtChips(6400)).toBe(`6${NNBSP}400`);
		expect(fmtChips(950)).toBe('950');
		expect(fmtChips(1234567)).toBe(`1${NNBSP}234${NNBSP}567`);
	});
	test('bb', () => {
		expect(fmtBb(2.25)).toBe('2,25 bb');
		expect(fmtBb(32)).toBe('32 bb');
		expect(fmtBb(20.75, 1)).toBe('20,8 bb');
		expect(fmtBb(1234.5)).toBe(`1${NNBSP}234,5 bb`);
	});
	test('decimal (tailles de relance)', () => {
		expect(fmtDecimal(3.5)).toBe('3,5');
		expect(fmtDecimal(16.1)).toBe('16,1');
		expect(fmtDecimal(2)).toBe('2');
		expect(fmtDecimal(8.75)).toBe('8,75');
		expect(fmtDecimal(-0.5)).toBe(`${MINUS}0,5`);
		expect(fmtDecimal(-0.001)).toBe('0');
	});
	test('ev', () => {
		expect(fmtEv(0.5576)).toBe('+0,56 bb');
		expect(fmtEv(-0.5)).toBe(`${MINUS}0,50 bb`);
		expect(fmtEv(0)).toBe('0,00 bb');
		expect(fmtEv(-0.004)).toBe('0,00 bb');
	});
	test('ev lost: unsigned, two decimals', () => {
		expect(fmtEvLoss(0)).toBe('0,00 bb');
		expect(fmtEvLoss(1.0576)).toBe('1,06 bb');
		expect(fmtEvLoss(-0.000001)).toBe('0,00 bb');
		expect(fmtEvLoss(1234.5)).toBe(`1${NNBSP}234,50 bb`);
	});
	test('bb at fixed precision: trailing zeros kept', () => {
		expect(fmtBbFixed(9)).toBe('9,0 bb');
		expect(fmtBbFixed(20.75)).toBe('20,8 bb');
		expect(fmtBbFixed(1234)).toBe(`1${NNBSP}234,0 bb`);
	});
	test('tiny bb (exploitability): power of ten', () => {
		expect(fmtTinyBb(9.738407785557512e-8)).toBe('9,7 × 10⁻⁸ bb');
		expect(fmtTinyBb(1.2e-10)).toBe('1,2 × 10⁻¹⁰ bb');
		expect(fmtTinyBb(0)).toBe('0 bb');
		expect(fmtTinyBb(0.0042)).toBe('0,0042 bb');
	});
	test('pct', () => {
		expect(fmtPct(0.35)).toBe(`35${NNBSP}%`);
		expect(fmtPct(0.5294)).toBe(`53${NNBSP}%`);
		expect(fmtPct(0.5988, 1)).toBe(`59,9${NNBSP}%`);
	});
	test('levels', () => {
		expect(parseLevels('25/50, 50/100,100/200')).toEqual([
			{ sb: 25, bb: 50 },
			{ sb: 50, bb: 100 },
			{ sb: 100, bb: 200 }
		]);
		expect(parseLevels('100/50')).toBeNull();
		expect(parseLevels('abc')).toBeNull();
		expect(parseLevels('')).toBeNull();
		expect(parseLevels('25/50,')).toBeNull();
	});
});
