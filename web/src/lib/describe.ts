// Textes de l'écran de saisie : bandeau de relecture, bandeau-guide, résumé d'une main de la liste.
import { fmtBb, fmtChips, fmtEvLoss, fmtPct } from '#lib/format.ts';
import { QUALITY_LABEL, bestLabel } from '#lib/labels.ts';
import type { Action } from '#lib/types/Action.ts';
import type { Expect } from '#lib/types/Expect.ts';
import type { HandRecord } from '#lib/types/HandRecord.ts';
import type { HandSummary } from '#lib/types/HandSummary.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';
import type { Street } from '#lib/types/Street.ts';

export const STREET_LABEL: Record<Street, string> = {
	Preflop: 'Préflop',
	Flop: 'Flop',
	Turn: 'Turn',
	River: 'River'
};

const SUIT_SYMBOL: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' };

/** « Kh » → « K♥ ». */
export function cardText(card: string): string {
	return card[0] + (SUIT_SYMBOL[card[1]] ?? card[1]);
}

/** À 2 joueurs, le bouton est la petite blinde. */
export function positionLabel(rec: HandRecord, seat: number): string {
	const n = rec.players.length;
	const offset = (seat - rec.button + n) % n;
	if (n === 2) return offset === 0 ? 'SB' : 'BB';
	return ['BTN', 'SB', 'BB'][offset];
}

/**
 * Une ligne par street, actions implicites omises. Les pourcentages sont ceux de la saisie `p` :
 * (montant − mise courante) / (pot + montant à payer), soit montant / pot pour une mise.
 */
export function reviewLines(record: HandRecord): { label: string; text: string }[] {
	const lines: { label: string; text: string }[] = [];
	for (const street of record.streets) {
		const preflop = street.street === 'Preflop';
		const parts: string[] = [];
		if (!preflop) {
			if (street.board.length > 0) parts.push(street.board.map(cardText).join(' '));
			parts.push(
				`pot ${fmtChips(street.pot_before)} (${fmtBb(street.pot_before / record.bb)})`
			);
		}
		let pot = street.pot_before;
		let currentBet = 0;
		const committed = new Map<number, number>();
		for (const a of street.actions) {
			const toCall = currentBet - (committed.get(a.seat) ?? 0);
			if (!a.implicit) {
				const name = record.players[a.seat];
				const who = preflop ? `${name} (${positionLabel(record, a.seat)})` : name;
				parts.push(`${who} ${verb(a.action, a.to, { preflop, bb: record.bb, pot, currentBet, toCall })}`);
			}
			pot += a.added;
			committed.set(a.seat, a.to);
			currentBet = Math.max(currentBet, a.to);
		}
		if (parts.length > 0) lines.push({ label: STREET_LABEL[street.street], text: parts.join(' · ') });
	}
	return lines;
}

type Spot = { preflop: boolean; bb: number; pot: number; currentBet: number; toCall: number };

function verb(action: Action, to: number, s: Spot): string {
	if (action === 'Fold') return 'passe';
	if (action === 'Check') return 'check';
	if (action === 'Call') return 'paie';
	if (action === 'AllIn') return `tapis ${fmtChips(to)}`;
	if (s.preflop) return `relance à ${fmtChips(to)} (${fmtBb(to / s.bb)})`;
	const base = s.pot + s.toCall;
	const pct = fmtPct(base > 0 ? (to - s.currentBet) / base : 0);
	return s.currentBet === 0 ? `mise ${fmtChips(to)} (${pct})` : `relance à ${fmtChips(to)} (${pct})`;
}

/** Ce que l'automate attend. `record` (s'il existe) fournit les noms ; sinon `ctx`. */
export function guideText(expect: Expect, ctx: SessionCtx, record: HandRecord | null): string {
	if (expect === 'HeroCards') return 'Tes cartes ? (ex. asjd, ajo, 99)';
	if (expect === 'Outcome') return 'Résultat ? [G] gagné · [P] perdu · [E] égalité';
	if (expect === 'Done') return 'Main terminée';
	if ('Board' in expect) {
		return expect.Board.street === 'Flop'
			? 'Flop ? (3 cartes)'
			: `${STREET_LABEL[expect.Board.street]} ? (1 carte)`;
	}
	const { seat, legal } = expect.Action;
	const max = legal.max_raise_to;
	const parts =
		legal.call !== null
			? ['[F] passer', `[C] payer ${fmtChips(legal.call)}`]
			: ['[X] check'];
	if (max !== null) {
		parts.push(legal.call !== null ? '[nombre] relancer à…' : '[nombre] miser…');
		parts.push(`[A] tapis ${fmtChips(max)}`);
	}
	return `${speakerTitle(seat, ctx, record)} : ${parts.join(' · ')}`;
}

/** « À Léa de parler » : titre de la barre d'actions et début du guide. */
export function speakerTitle(seat: number, ctx: SessionCtx, record: HandRecord | null): string {
	return `À ${(record?.players ?? ctx.players)[seat]} de parler`;
}

/** Seconde ligne du bandeau-guide, constante. */
export const GUIDE_KEYS = 'Entrée : valider et analyser · Ctrl+Entrée : brouillon · ↑ : main précédente · ? : aide';

/** Résumé d'une main enregistrée (jamais de la ligne en cours de saisie). */
export function summaryText(h: HandSummary): string {
	if (h.is_draft) return 'brouillon';
	const hl = h.headline;
	if (!hl || hl.quality === 'NoReference') return QUALITY_LABEL.NoReference;
	const parts = [bestLabel(hl.best)];
	if (hl.ev_loss_bb !== null) parts.push(`EV perdue ${fmtEvLoss(hl.ev_loss_bb)}`);
	parts.push(QUALITY_LABEL[hl.quality]);
	return parts.join(' · ');
}
