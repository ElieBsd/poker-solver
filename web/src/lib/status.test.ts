import { expect, test } from 'vitest';
import {
	depthLabel,
	fmtDuration,
	jobDetail,
	jobTitle,
	libraryTitle,
	selftestLine,
	solverLabel,
	workerLine
} from './status';
import type { DepthView } from './types/DepthView';
import type { JobView } from './types/JobView';
import type { WorkerView } from './types/WorkerView';

const NNBSP = ' ';

function job(over: Partial<JobView> = {}): JobView {
	return {
		id: 1,
		key: 'preflop:pf1-trivial-8d722947:20',
		kind: 'preflop',
		priority: 2,
		state: 'queued',
		attempts: 0,
		min_ram_mb: 513,
		worker: null,
		depth_bb: 20,
		progress: null,
		result: null,
		error: null,
		solution_id: null,
		created_at: '2026-12-04T22:00:00.000Z',
		updated_at: '2026-12-04T22:00:00.000Z',
		...over
	};
}

const mac: WorkerView = {
	name: 'mac',
	ram_mb: 2500,
	threads: 4,
	arch: 'aarch64',
	solver_key: 'pf1-trivial-8d722947',
	last_seen: '2026-12-04T22:10:00.000Z',
	seen_ago_s: 12.4
};

test('durées : secondes, minutes, heures et minutes, jours', () => {
	expect(fmtDuration(0)).toBe('0 s');
	expect(fmtDuration(12.4)).toBe('12 s');
	expect(fmtDuration(59.6)).toBe('1 min');
	expect(fmtDuration(185)).toBe('3 min');
	expect(fmtDuration(7800)).toBe('2 h 10');
	expect(fmtDuration(3900)).toBe('1 h 05');
	expect(fmtDuration(90000)).toBe('1 j 1 h');
});

test('ligne d’ouvrier (spec § 11.2), profondeur calculée seulement pour un job en cours', () => {
	expect(workerLine(mac, [])).toBe(`mac · vu il y a 12 s · 4 fils · 2${NNBSP}500 Mo`);
	const running = job({ state: 'running', worker: 'mac' });
	expect(workerLine(mac, [running])).toBe(
		`mac · vu il y a 12 s · 4 fils · 2${NNBSP}500 Mo · calcule 20 bb`
	);
	// Un job en file garde son dernier détenteur : ce n'est pas un calcul en cours.
	expect(workerLine(mac, [job({ state: 'queued', worker: 'mac' })])).not.toContain('calcule');
	expect(workerLine(mac, [job({ state: 'done', worker: 'mac' })])).not.toContain('calcule');
	expect(workerLine(mac, [job({ state: 'running', worker: 'pc' })])).not.toContain('calcule');
	const selftest = job({ kind: 'selftest', key: 'selftest:1', depth_bb: null, state: 'running', worker: 'mac' });
	expect(workerLine(mac, [selftest])).toBe(
		`mac · vu il y a 12 s · 4 fils · 2${NNBSP}500 Mo · tests longs`
	);
	expect(workerLine({ ...mac, threads: 1 }, [])).toContain(' · 1 fil · ');
});

test('titre et détail d’un job', () => {
	expect(jobTitle(job({ depth_bb: 27.5 }))).toBe('27,5 bb');
	expect(jobTitle(job({ kind: 'selftest', depth_bb: null }))).toBe('Tests longs');
	const progress = { iterations: 4100000, stability: { ev_bb: 0.05, freq_pts: 2.1 }, eta_s: 7800 };
	expect(jobDetail(job({ state: 'running', progress }))).toBe(
		`4${NNBSP}100${NNBSP}000 itérations · stabilité 0,05 bb · reste ≈ 2 h 10`
	);
	// Petites stabilités comme sur l'écran de résultat (`fmtTinyBb`).
	const tiny = (ev_bb: number) =>
		jobDetail(job({ state: 'running', progress: { iterations: 1, stability: { ev_bb, freq_pts: 0 }, eta_s: null } }));
	expect(tiny(0.0123)).toBe('1 itérations · stabilité 0,0123 bb');
	expect(tiny(0.0004)).toBe('1 itérations · stabilité 4,0 × 10⁻⁴ bb');
	// Avant la première mesure de stabilité.
	expect(jobDetail(job({ state: 'running', progress: { iterations: 0, stability: null, eta_s: null } }))).toBe(
		'0 itérations'
	);
	expect(
		jobDetail(job({ state: 'running', progress: { iterations: 10, stability: { ev_bb: null, freq_pts: null }, eta_s: null } }))
	).toBe('10 itérations');
	expect(jobDetail(job({ state: 'running', progress: null }))).toBe('');
	expect(jobDetail(job({ state: 'failed', error: 'Calcul impossible.' }))).toBe('Calcul impossible.');
	expect(jobDetail(job({ state: 'queued' }))).toBe('');
	// Progression d'un job revenu en file : plus d'actualité.
	expect(jobDetail(job({ state: 'queued', progress }))).toBe('');
});

test('bibliothèque : profondeurs calculées sur 46, libellés d’état', () => {
	const depths: DepthView[] = [
		{ depth_bb: 5, state: 'computed' },
		{ depth_bb: 6, state: 'running' },
		{ depth_bb: 27.5, state: 'missing' }
	];
	expect(libraryTitle(depths)).toBe('Bibliothèque préflop (1 / 3)');
	expect(depthLabel(depths[0])).toBe('5 bb : calculée');
	expect(depthLabel(depths[1])).toBe('6 bb : en cours');
	expect(depthLabel(depths[2])).toBe('27,5 bb : manquante');
});

test('tests longs : jamais lancés, en cours, réussis, en échec', () => {
	const when = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' }).format(
		new Date('2026-12-04T22:10:00.000Z')
	);
	const st = (over: Partial<JobView>) =>
		job({ kind: 'selftest', key: 'selftest:1', depth_bb: null, updated_at: '2026-12-04T22:10:00.000Z', ...over });
	expect(selftestLine(null)).toBe('Tests longs : jamais lancés');
	expect(selftestLine(st({ state: 'queued' }))).toBe('Tests longs : en attente');
	expect(selftestLine(st({ state: 'running' }))).toBe('Tests longs : en cours');
	expect(selftestLine(st({ state: 'done', result: { ok: true, checks: [], duration_s: 300 } }))).toBe(
		`Tests longs : dernier passage ${when} · réussi`
	);
	const failedChecks = {
		ok: false,
		checks: [
			{ name: 'seven_card', ok: true, detail: '' },
			{ name: 'river', ok: false, detail: 'x' }
		]
	};
	expect(selftestLine(st({ state: 'done', result: failedChecks }))).toBe(
		`Tests longs : dernier passage ${when} · échoué (river)`
	);
	expect(selftestLine(st({ state: 'failed', error: 'Contrôles interrompus.' }))).toBe(
		`Tests longs : dernier passage ${when} · échoué (Contrôles interrompus.)`
	);
	expect(selftestLine(st({ state: 'cancelled' }))).toBe(`Tests longs : dernier passage ${when} · annulé`);
});

test('clé du solveur abrégée (maquette « solveur pf1 · 3f9c… »)', () => {
	expect(solverLabel('pf1-3f9c0a1b2c3d4e5f-8d722947')).toBe('solveur pf1 · 3f9c…');
	expect(solverLabel('pf1-trivial-8d722947')).toBe('solveur pf1 · trivial');
	expect(solverLabel('pf1-unbuilt-8d722947')).toBe('solveur pf1 · unbuilt');
	expect(solverLabel('bizarre')).toBe('solveur bizarre');
});
