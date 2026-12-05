// Édition de la ligne de saisie : fonctions pures, testées sans DOM (contre le vrai module wasm
// quand elles analysent la ligne).
import { parseLine } from '#lib/engine.ts';
import { pendingCards } from '#lib/table.ts';
import type { Diagnostic } from '#lib/types/Diagnostic.ts';
import type { Expect } from '#lib/types/Expect.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';

/**
 * Comment un jeton s'ajoute en fin de ligne : `word` précédé d'une espace (sauf ligne vide ou
 * finissant par un séparateur), `attach` collé, `street` après ` / `, `show` après ` v `.
 */
export type Glue = 'word' | 'attach' | 'street' | 'show';

const TRAILING_SEPARATORS = /[\s/]+$/;

export function appendToken(line: string, token: string, glue: Glue = 'word'): string {
	switch (glue) {
		case 'attach':
			return line + token;
		case 'street':
			return `${line.replace(TRAILING_SEPARATORS, '')} / ${token}`;
		case 'show':
			return `${line.replace(TRAILING_SEPARATORS, '')} v ${token}`;
		case 'word':
			return line === '' || /[\s/]$/.test(line) ? line + token : `${line} ${token}`;
	}
}

/** Glu d'une carte choisie au sélecteur, d'après ce que l'automate attend (spec § 4.3). */
export function cardGlue(line: string, expect: Expect): Glue {
	const pending = pendingCards(line, expect);
	if (expect === 'HeroCards') return pending.length > 0 ? 'attach' : 'word';
	if (expect === 'Outcome') {
		if (pending.length > 0) return 'attach';
		return /v[\s/]*$/i.test(line) ? 'word' : 'show';
	}
	if (typeof expect === 'object' && 'Board' in expect) {
		return pending.length === 0 ? 'street' : 'attach';
	}
	return 'word';
}

const CARD_AT_END = /[2-9tjqka][shdc]$/i;
const AMOUNT_AT_END = /(?:p\d*|\d+(?:[.,]\d+)?[kb]?)$/i;

/**
 * « ⌫ Retirer » (spec § 5.4) : une carte si la ligne sans elle attend des cartes (ce qui distingue
 * la carte `5c` de `5` suivi de « payer »), sinon un montant, sinon un caractère ; puis les
 * séparateurs finaux. Une ligne qui finit par un séparateur perd aussi son dernier jeton (un clic,
 * un jeton).
 */
export function dropLastToken(ctx: SessionCtx, input: string): string {
	const line = input.replace(TRAILING_SEPARATORS, '');
	let rest: string;
	const amount = AMOUNT_AT_END.exec(line);
	if (CARD_AT_END.test(line) && expectsCards(parseLine(ctx, line.slice(0, -2)).expect)) {
		rest = line.slice(0, -2);
	} else if (amount) {
		rest = line.slice(0, amount.index);
	} else {
		rest = Array.from(line).slice(0, -1).join('');
	}
	return rest.replace(TRAILING_SEPARATORS, '');
}

function expectsCards(expect: Expect): boolean {
	return (
		expect === 'HeroCards' || expect === 'Outcome' || (typeof expect === 'object' && 'Board' in expect)
	);
}

/** Écrit ou remplace la lettre d'entête `b`/`s`/`g` en tête de ligne (choix de position, § 4.5). */
export function setHeadLetter(line: string, letter: 'b' | 's' | 'g'): string {
	const m = /^[\s/]*[bsg]/i.exec(line);
	if (m) return line.slice(0, m[0].length - 1) + letter + line.slice(m[0].length);
	return line === '' ? letter : `${letter} ${line}`;
}

/**
 * Vrai si la ligne finit sur un nombre que la frappe suivante peut encore prolonger : des
 * chiffres, éventuellement suivis d'une virgule ou d'un point et de chiffres (`4`, `45`, `2,`,
 * `2,5`, et aussi `n2` ou `p6`). Un séparateur, un suffixe `k`/`b` ou toute lettre le termine.
 */
export function endsOnUnfinishedNumber(line: string): boolean {
	return /\d+(?:[.,]\d*)?$/.test(line);
}

/**
 * Diagnostics à afficher. `parse_line` est stricte : en tapant `450`, la ligne passe par `4` et
 * `45`, qui donnent `relance_trop_petite`. Un diagnostic dont la plage finit en fin de ligne sur
 * un nombre inachevé attend donc un séparateur, un autre caractère ou `Entrée` (`revealAll`).
 * Les plages comptent des caractères (pas des unités UTF-16).
 */
export function visibleDiagnostics(
	line: string,
	diagnostics: Diagnostic[],
	revealAll: boolean
): Diagnostic[] {
	if (revealAll || !endsOnUnfinishedNumber(line)) return diagnostics;
	const length = Array.from(line).length;
	return diagnostics.filter((d) => d.end < length);
}

/** Remplace la sélection `start..end` par `text` ; le curseur se place après le texte inséré. */
export function insertText(
	value: string,
	start: number,
	end: number,
	text: string
): { value: string; caret: number } {
	return { value: value.slice(0, start) + text + value.slice(end), caret: start + text.length };
}

export type Segment = { text: string; mark: 'error' | 'warning' | null };

/**
 * Découpe la ligne pour la souligner : chaque morceau porte la gravité la plus forte des
 * diagnostics qui le couvrent (plages en caractères).
 */
export function underline(line: string, diagnostics: Diagnostic[]): Segment[] {
	const chars = Array.from(line);
	const marks = chars.map((): Segment['mark'] => null);
	for (const d of diagnostics) {
		for (let i = d.start; i < Math.min(d.end, chars.length); i++) {
			if (d.severity === 'Error') marks[i] = 'error';
			else marks[i] ??= 'warning';
		}
	}
	const segments: Segment[] = [];
	chars.forEach((c, i) => {
		const last = segments.at(-1);
		if (last && last.mark === marks[i]) last.text += c;
		else segments.push({ text: c, mark: marks[i] });
	});
	return segments;
}

