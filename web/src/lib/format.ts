import type { Level } from '#lib/types/Level.ts';

// Format français : virgule décimale, U+202F pour les milliers et avant « % », U+2212 pour le moins.
const NNBSP = ' ';
const MINUS = '−';

function group(digits: string): string {
	return digits.replace(/\B(?=(\d{3})+(?!\d))/g, NNBSP);
}

/** Nombre fixe à `digits` décimales, séparateurs français, sans signe. */
function fixed(abs: number, digits: number): string {
	const [int, frac] = abs.toFixed(digits).split('.');
	return frac ? `${group(int)},${frac}` : group(int);
}

/** 6400 → « 6 400 » (U+202F). */
export function fmtChips(n: number): string {
	const s = group(String(Math.abs(Math.round(n))));
	return n < 0 ? MINUS + s : s;
}

/** 3.5 → « 3,5 », 16.1 → « 16,1 », 2 → « 2 » : `digits` décimales au plus, zéros finaux retirés. */
export function fmtDecimal(x: number, digits = 2): string {
	let s = fixed(Math.abs(x), digits);
	if (s.includes(',')) s = s.replace(/0+$/, '').replace(/,$/, '');
	const rounded = s !== '0';
	return `${x < 0 && rounded ? MINUS : ''}${s}`;
}

/** 2.25 → « 2,25 bb » ; zéros décimaux finaux retirés (« 32 bb », « 20,8 bb »). */
export function fmtBb(x: number, digits = 2): string {
	return `${fmtDecimal(x, digits)} bb`;
}

/** Toujours `digits` décimales : 9 → « 9,0 bb » (tapis effectif de l'écran de résultat). */
export function fmtBbFixed(x: number, digits = 1): string {
	const s = fixed(Math.abs(x), digits);
	const zero = /^[0,]+$/.test(s);
	return `${x < 0 && !zero ? MINUS : ''}${s} bb`;
}

const SUPERSCRIPT: Record<string, string> = {
	'-': '⁻',
	'0': '⁰',
	'1': '¹',
	'2': '²',
	'3': '³',
	'4': '⁴',
	'5': '⁵',
	'6': '⁶',
	'7': '⁷',
	'8': '⁸',
	'9': '⁹'
};

/**
 * Petite quantité positive (exploitabilité) : « 9,7 × 10⁻⁸ bb » sous 0,001 bb, sinon quatre
 * décimales au plus (« 0,0042 bb ») ; « 0 bb » pour zéro.
 */
export function fmtTinyBb(x: number): string {
	if (x === 0) return '0 bb';
	if (Math.abs(x) >= 0.001) return fmtBb(x, 4);
	const [mantissa, exponent] = x.toExponential(1).split('e');
	const exp = String(Number(exponent))
		.split('')
		.map((c) => SUPERSCRIPT[c])
		.join('');
	return `${mantissa.replace('-', MINUS).replace('.', ',')} × 10${exp} bb`;
}

/** EV signée, deux décimales : « +0,56 bb », « −0,50 bb », « 0,00 bb » (sans signe si arrondi à zéro). */
export function fmtEv(x: number): string {
	const s = fixed(Math.abs(x), 2);
	if (s === '0,00') return '0,00 bb';
	return `${x < 0 ? MINUS : '+'}${s} bb`;
}

/** EV perdue : valeur absolue, deux décimales, sans signe : « 0,00 bb », « 1,06 bb ». */
export function fmtEvLoss(x: number): string {
	return `${fixed(Math.abs(x), 2)} bb`;
}

/** 0.35 → « 35 % » (U+202F avant %). */
export function fmtPct(x: number, digits = 0): string {
	return `${fixed(x * 100, digits)}${NNBSP}%`;
}

/** « 25/50, 50/100 » → niveaux ; null si le texte est vide ou mal formé (0 < sb ≤ bb, entiers). */
export function parseLevels(text: string): Level[] | null {
	if (text.trim() === '') return null;
	const levels: Level[] = [];
	for (const part of text.split(',')) {
		const m = /^\s*(\d+)\s*\/\s*(\d+)\s*$/.exec(part);
		if (!m) return null;
		const sb = Number(m[1]);
		const bb = Number(m[2]);
		if (!Number.isSafeInteger(sb) || !Number.isSafeInteger(bb) || sb <= 0 || sb > bb) return null;
		levels.push({ sb, bb });
	}
	return levels;
}
