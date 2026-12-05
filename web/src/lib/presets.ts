// Montants de la barre d'actions (spec interface table § 5.2, § 5.3). Chaque montant est lu dans
// le `record` de `parse_line(ligne + jeton)` : même arrondi que le clavier, aucun calcul refait ici.
import { parseLine } from '#lib/engine.ts';
import { fmtBb, fmtChips, fmtDecimal, fmtPct } from '#lib/format.ts';
import { appendToken } from '#lib/line.ts';
import type { Diagnostic } from '#lib/types/Diagnostic.ts';
import type { HandRecord } from '#lib/types/HandRecord.ts';
import type { Legal } from '#lib/types/Legal.ts';
import type { ParseResult } from '#lib/types/ParseResult.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';

/** `text` = « 50 % · 1 875 ». */
export type Preset = { label: string; amount: number; text: string };
export type AmountPreview = {
	amount: number | null;
	detail: string;
	messages: Diagnostic[];
	blocked: boolean;
};

type Spot = { seat: number; legal: Legal; pot: number; record: HandRecord };

/** L'action attendue et le `record` de la ligne, ou null (pas d'action attendue, ligne en erreur). */
function spot(result: ParseResult): Spot | null {
	const { expect, record } = result;
	if (typeof expect !== 'object' || !('Action' in expect) || !record) return null;
	return { ...expect.Action, record };
}

/** Plus grand `to` non implicite de la dernière street (au préflop, au moins la grosse blinde). */
function currentBet(record: HandRecord): number {
	const street = record.streets[record.streets.length - 1];
	const max = Math.max(0, ...street.actions.filter((a) => !a.implicit).map((a) => a.to));
	return street.street === 'Preflop' ? Math.max(max, record.bb) : max;
}

/** Analyse `ligne + jeton` : `to` si la dernière action est une relance ou un tapis de `seat`. */
function raiseTo(
	ctx: SessionCtx,
	line: string,
	seat: number,
	token: string
): { to: number | null; preview: ParseResult } {
	const preview = parseLine(ctx, appendToken(line, token));
	const last = preview.record?.streets
		.flatMap((s) => s.actions)
		.filter((a) => !a.implicit)
		.at(-1);
	// `RaiseTo` est la seule action objet.
	const raise = last?.seat === seat && (last.action === 'AllIn' || typeof last.action === 'object');
	return { to: raise && last ? last.to : null, preview };
}

const BB_SIZES = [2, 2.5, 3, 3.5];
const MULTIPLES = [2.5, 3, 3.5];
const POT_SIZES: [string, string][] = [
	[fmtPct(0.33), 'p33'],
	[fmtPct(0.5), 'p50'],
	[fmtPct(0.75), 'p75'],
	['Pot', 'p']
];

/**
 * Montants prédéfinis : « Min » puis tailles en bb (préflop sans relance), multiples de la mise
 * courante (préflop face à une relance) ou fractions du pot (après le flop). Seuls les montants
 * de `min_raise_to` (inclus) à `max_raise_to` (exclu, « Tapis » le couvre) restent, sans doublon.
 */
export function presets(ctx: SessionCtx, line: string, result: ParseResult): Preset[] {
	const s = spot(result);
	const min = s?.legal.min_raise_to ?? null;
	const max = s?.legal.max_raise_to ?? null;
	if (!s || min === null || max === null) return [];
	const current = currentBet(s.record);
	const choices: [string, string][] = [['Min', String(min)]];
	if (s.record.streets[s.record.streets.length - 1].street !== 'Preflop') {
		choices.push(...POT_SIZES);
	} else if (current <= s.record.bb) {
		choices.push(...BB_SIZES.map((x): [string, string] => [fmtBb(x), `${fmtDecimal(x)}b`]));
	} else {
		choices.push(
			...MULTIPLES.map((m): [string, string] => [
				`×${fmtDecimal(m)}`,
				String(Math.round(m * current))
			])
		);
	}
	const out: Preset[] = [];
	for (const [label, token] of choices) {
		const { to } = raiseTo(ctx, line, s.seat, token);
		if (to === null || to < min || to >= max || out.some((p) => p.amount === to)) continue;
		out.push({ label, amount: to, text: `${label} · ${fmtChips(to)}` });
	}
	return out;
}

/**
 * Aperçu du champ « autre montant » : même analyse que les montants prédéfinis, sans filtre
 * (une relance sous le minimum ou un tapis s'affichent). `messages` : diagnostics du jeton ajouté.
 */
export function previewAmount(
	ctx: SessionCtx,
	line: string,
	result: ParseResult,
	size: string
): AmountPreview {
	const token = size.trim();
	const s = spot(result);
	if (token === '' || !s) return { amount: null, detail: '', messages: [], blocked: true };
	const { to, preview } = raiseTo(ctx, line, s.seat, token);
	const length = Array.from(line).length;
	const messages = preview.diagnostics.filter((d) => d.start >= length);
	if (to === null) return { amount: null, detail: '', messages, blocked: true };
	const share = (to - currentBet(s.record)) / (s.pot + (s.legal.call ?? 0));
	return {
		amount: to,
		detail: `= ${fmtChips(to)} · ${fmtBb(to / s.record.bb)} · ${fmtPct(share)} du pot`,
		messages,
		blocked: messages.some((d) => d.severity === 'Error')
	};
}
