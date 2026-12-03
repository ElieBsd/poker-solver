// Édition de la ligne de saisie : fonctions pures, testées sans DOM.
import type { Diagnostic } from '#lib/types/Diagnostic.ts';
import type { HandRecord } from '#lib/types/HandRecord.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';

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

/**
 * Contexte pour modifier une main enregistrée : celui de la main, reconstruit depuis son
 * enregistrement (tapis de départ, niveau joué, bouton), pas l'état courant de la session.
 */
export function ctxFromRecord(rec: HandRecord): SessionCtx {
	return {
		players: rec.players,
		hero: rec.hero,
		stacks: rec.start_stacks,
		levels: [{ sb: rec.sb, bb: rec.bb }],
		level_index: 0,
		default_button: rec.button
	};
}
