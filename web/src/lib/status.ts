// Page « État » (spec 1.2 § 11.2) : textes des ouvriers, des calculs, de la bibliothèque et des
// tests longs, tirés de `GET /api/status`.
import { fmtBb, fmtChips, fmtTinyBb } from './format';
import type { DepthState } from './types/DepthState';
import type { DepthView } from './types/DepthView';
import type { JobState } from './types/JobState';
import type { JobView } from './types/JobView';
import type { WorkerView } from './types/WorkerView';

export const JOB_STATE_LABEL: Record<JobState, string> = {
	queued: 'en attente',
	running: 'en cours',
	done: 'terminé',
	failed: 'échoué',
	cancelled: 'annulé'
};

export const DEPTH_STATE_LABEL: Record<DepthState, string> = {
	computed: 'calculée',
	running: 'en cours',
	missing: 'manquante'
};

/** Symboles de la maquette : ■ calculée, ◐ en cours, □ manquante. */
export const DEPTH_SYMBOL: Record<DepthState, string> = {
	computed: '■',
	running: '◐',
	missing: '□'
};

/** 12 → « 12 s », 185 → « 3 min », 7 800 → « 2 h 10 », 90 000 → « 1 j 1 h ». */
export function fmtDuration(seconds: number): string {
	const s = Math.max(0, Math.round(seconds));
	if (s < 60) return `${s} s`;
	const min = Math.floor(s / 60);
	if (min < 60) return `${min} min`;
	const h = Math.floor(min / 60);
	if (h < 24) return `${h} h ${String(min % 60).padStart(2, '0')}`;
	return `${Math.floor(h / 24)} j ${h % 24} h`;
}

/** « 20 bb » pour un job `preflop`, « Tests longs » pour un `selftest`, la clé sinon. */
export function jobTitle(job: JobView): string {
	if (job.kind === 'selftest') return 'Tests longs';
	return job.depth_bb !== null ? fmtBb(job.depth_bb) : job.key;
}

/**
 * « {nom} · vu il y a {durée} · {n} fils · {ram} Mo », suivi de ce que l'ouvrier calcule. Seuls
 * les jobs `running` comptent : un job en file garde son dernier détenteur, un job fini peut
 * nommer un ouvrier qui n'a pas produit la solution.
 */
export function workerLine(w: WorkerView, jobs: JobView[]): string {
	const threads = `${w.threads} ${w.threads === 1 ? 'fil' : 'fils'}`;
	let line = `${w.name} · vu il y a ${fmtDuration(w.seen_ago_s)} · ${threads} · ${fmtChips(w.ram_mb)} Mo`;
	const job = jobs.find((j) => j.state === 'running' && j.worker === w.name);
	if (job) line += job.kind === 'selftest' ? ' · tests longs' : ` · calcule ${jobTitle(job)}`;
	return line;
}

type Progress = {
	iterations?: number;
	stability?: { ev_bb?: number | null } | null;
	eta_s?: number | null;
};

const isNum = (x: unknown): x is number => typeof x === 'number' && Number.isFinite(x);

/**
 * Détail d'un job : progression d'un job en cours (heartbeat de l'ouvrier : itérations,
 * stabilité, temps restant estimé), erreur d'un job échoué, rien sinon.
 */
export function jobDetail(job: JobView): string {
	if (job.state === 'failed') return job.error ?? '';
	if (job.state !== 'running' || job.progress === null || typeof job.progress !== 'object') return '';
	const p = job.progress as Progress;
	const parts: string[] = [];
	if (isNum(p.iterations)) parts.push(`${fmtChips(p.iterations)} itérations`);
	const ev = p.stability?.ev_bb;
	if (isNum(ev)) parts.push(`stabilité ${fmtTinyBb(ev)}`);
	if (isNum(p.eta_s)) parts.push(`reste ≈ ${fmtDuration(p.eta_s)}`);
	return parts.join(' · ');
}

/** « Bibliothèque préflop ({n} / 46) ». */
export function libraryTitle(depths: DepthView[]): string {
	const n = depths.filter((d) => d.state === 'computed').length;
	return `Bibliothèque préflop (${n} / ${depths.length})`;
}

/** « 27,5 bb : manquante ». */
export function depthLabel(d: DepthView): string {
	return `${fmtBb(d.depth_bb)} : ${DEPTH_STATE_LABEL[d.state]}`;
}

const dateFormat = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' });

function fmtWhen(iso: string): string {
	const d = new Date(iso);
	return Number.isNaN(d.getTime()) ? iso : dateFormat.format(d);
}

type SelftestResult = { ok?: boolean; checks?: { name: string; ok: boolean }[] };

/** Dernier job `selftest` : « Tests longs : dernier passage 4 déc. 2026, 23:10 · réussi ». */
export function selftestLine(job: JobView | null): string {
	if (job === null) return 'Tests longs : jamais lancés';
	if (job.state === 'queued' || job.state === 'running') {
		return `Tests longs : ${JOB_STATE_LABEL[job.state]}`;
	}
	let outcome: string;
	if (job.state === 'cancelled') outcome = 'annulé';
	else if (job.state === 'failed') outcome = `échoué (${job.error ?? 'erreur inconnue'})`;
	else {
		const r = (job.result ?? {}) as SelftestResult;
		const failed = (r.checks ?? []).filter((c) => !c.ok).map((c) => c.name);
		outcome = r.ok === true ? 'réussi' : failed.length > 0 ? `échoué (${failed.join(', ')})` : 'échoué';
	}
	return `Tests longs : dernier passage ${fmtWhen(job.updated_at)} · ${outcome}`;
}

/**
 * `solver_key` « {version}-{abstraction}-{arbre} » abrégée comme la maquette : « solveur pf1 ·
 * 3f9c… » (empreinte des tables) ou « solveur pf1 · trivial ».
 */
export function solverLabel(key: string): string {
	const parts = key.split('-');
	if (parts.length !== 3) return `solveur ${key}`;
	const [version, abstraction] = parts;
	const short = /^[0-9a-f]{16}$/.test(abstraction) ? `${abstraction.slice(0, 4)}…` : abstraction;
	return `solveur ${version} · ${short}`;
}
