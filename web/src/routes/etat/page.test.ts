import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import * as api from '#lib/api.ts';
import type { JobView } from '#lib/types/JobView.ts';
import type { StatusView } from '#lib/types/StatusView.ts';
import Page from './+page.svelte';
import { load } from './+page';

vi.mock('#lib/api.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/api.ts')>()),
	getStatus: vi.fn(),
	createJobs: vi.fn(),
	cancelJob: vi.fn(),
	reanalyze: vi.fn()
}));

const KEY = 'pf1-trivial-8d722947';
const DEPTHS = [
	5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 27.5, 30, 32.5, 35, 37.5,
	40, 42.5, 45, 47.5, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100, 110, 120, 130, 140, 150
];
const COMPUTED = [5, 9, 13, 14, 20, 30, 40];

function job(over: Partial<JobView>): JobView {
	return {
		id: 1,
		key: `preflop:${KEY}:20`,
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

function status(over: Partial<StatusView> = {}): StatusView {
	return {
		solver_key: KEY,
		workers: [
			{
				name: 'mac',
				ram_mb: 2500,
				threads: 4,
				arch: 'aarch64',
				solver_key: KEY,
				last_seen: '2026-12-04T22:10:00.000Z',
				seen_ago_s: 12
			}
		],
		jobs: [
			job({
				id: 7,
				key: `preflop:${KEY}:21`,
				depth_bb: 21,
				state: 'running',
				worker: 'mac',
				progress: { iterations: 1000, stability: { ev_bb: 0.05, freq_pts: 2 }, eta_s: 7800 }
			}),
			job({ id: 8, key: `preflop:${KEY}:22`, depth_bb: 22, state: 'queued', worker: 'mac' }),
			job({ id: 3, key: `preflop:${KEY}:6`, depth_bb: 6, state: 'failed', error: 'Calcul impossible.' })
		],
		depths: DEPTHS.map((d) => ({
			depth_bb: d,
			state: COMPUTED.includes(d) ? 'computed' : d === 21 ? 'running' : 'missing'
		})),
		last_selftest: null,
		...over
	};
}

const data = (s: StatusView | null = status(), error = '') => ({ status: s, error });

beforeEach(() => {
	vi.clearAllMocks();
	vi.mocked(api.getStatus).mockResolvedValue(status());
	vi.mocked(api.createJobs).mockResolvedValue([]);
	vi.mocked(api.cancelJob).mockResolvedValue(job({ id: 8, state: 'cancelled' }));
	vi.mocked(api.reanalyze).mockResolvedValue(null);
});
afterEach(() => vi.useRealTimers());

test('titres, ouvrier, calculs, bibliothèque 7 / 46, tests longs (spec § 11.2)', () => {
	render(Page, { props: { data: data() } });
	expect(screen.getByRole('heading', { name: 'État' })).toBeTruthy();
	expect(screen.getByText('solveur pf1 · trivial').getAttribute('title')).toBe(KEY);
	expect(screen.getByRole('heading', { name: 'Ouvriers' })).toBeTruthy();
	expect(screen.getByText('mac · vu il y a 12 s · 4 fils · 2 500 Mo · calcule 21 bb')).toBeTruthy();
	expect(screen.getByRole('heading', { name: 'Calculs' })).toBeTruthy();
	const rows = screen.getAllByTestId('job');
	expect(rows.map((r) => r.querySelector('.title')?.textContent)).toEqual(['21 bb', '22 bb', '6 bb']);
	expect(rows.map((r) => r.querySelector('.state')?.textContent)).toEqual(['en cours', 'en attente', 'échoué']);
	expect(rows[0].textContent).toContain('stabilité 0,05 bb · reste ≈ 2 h 10');
	expect(rows[2].textContent).toContain('Calcul impossible.');
	// « Annuler » pour un job en file ou en cours seulement.
	expect(rows.map((r) => r.querySelector('button')?.textContent ?? null)).toEqual(['Annuler', 'Annuler', null]);
	expect(screen.getByRole('heading', { name: 'Bibliothèque préflop (7 / 46)' })).toBeTruthy();
	const depths = screen.getAllByTestId('depth');
	expect(depths).toHaveLength(46);
	expect(depths.filter((d) => d.textContent?.includes('calculée'))).toHaveLength(7);
	expect(depths.filter((d) => d.textContent?.includes('en cours'))).toHaveLength(1);
	expect(depths.filter((d) => d.textContent?.includes('manquante'))).toHaveLength(38);
	expect(depths[21].getAttribute('title')).toBe('27,5 bb : manquante');
	expect(screen.getByRole('heading', { name: 'Tests longs' })).toBeTruthy();
	expect(screen.getByText('Tests longs : jamais lancés')).toBeTruthy();
	for (const name of ['Calculer les profondeurs manquantes', 'Lancer', 'Ré-analyser toutes les mains']) {
		expect(screen.getByRole('button', { name })).toBeTruthy();
	}
});

test('aucun ouvrier, aucun calcul', () => {
	render(Page, { props: { data: data(status({ workers: [], jobs: [] })) } });
	expect(screen.getByText('Aucun ouvrier connecté.')).toBeTruthy();
	expect(screen.getByText('Aucun calcul.')).toBeTruthy();
});

test('« Calculer les profondeurs manquantes » : POST /api/jobs puis rafraîchissement', async () => {
	vi.mocked(api.createJobs).mockResolvedValue([job({ id: 9 })]);
	vi.mocked(api.getStatus).mockResolvedValue(status({ workers: [] }));
	render(Page, { props: { data: data() } });
	await fireEvent.click(screen.getByRole('button', { name: 'Calculer les profondeurs manquantes' }));
	expect(api.createJobs).toHaveBeenCalledWith({ kind: 'preflop' });
	await waitFor(() => expect(screen.getByText('Aucun ouvrier connecté.')).toBeTruthy());
	expect(api.getStatus).toHaveBeenCalledTimes(1);
});

test('rien de manquant : message, pas d’erreur', async () => {
	render(Page, { props: { data: data() } });
	await fireEvent.click(screen.getByRole('button', { name: 'Calculer les profondeurs manquantes' }));
	await waitFor(() => expect(screen.getByText('Rien à mettre en file.')).toBeTruthy());
});

test('« Annuler » annule le job de la ligne', async () => {
	render(Page, { props: { data: data() } });
	const rows = screen.getAllByTestId('job');
	await fireEvent.click(rows[1].querySelector('button')!);
	expect(api.cancelJob).toHaveBeenCalledWith(8);
	await waitFor(() => expect(api.getStatus).toHaveBeenCalledTimes(1));
});

test('« Lancer » crée un job selftest ; « Ré-analyser toutes les mains » demande la ré-analyse', async () => {
	render(Page, { props: { data: data() } });
	await fireEvent.click(screen.getByRole('button', { name: 'Lancer' }));
	expect(api.createJobs).toHaveBeenCalledWith({ kind: 'selftest' });
	// Boutons désactivés jusqu'à la vue relue.
	await waitFor(() => expect(api.getStatus).toHaveBeenCalledTimes(1));
	await fireEvent.click(screen.getByRole('button', { name: 'Ré-analyser toutes les mains' }));
	expect(api.reanalyze).toHaveBeenCalledTimes(1);
	await waitFor(() => expect(screen.getByText('Ré-analyse demandée.')).toBeTruthy());
});

test('erreur du serveur sur une action : message lisible', async () => {
	vi.mocked(api.createJobs).mockRejectedValue(new api.ApiFailure(422, { error: 'Profondeurs entre 5 et 150 bb.' }));
	render(Page, { props: { data: data() } });
	await fireEvent.click(screen.getByRole('button', { name: 'Calculer les profondeurs manquantes' }));
	await waitFor(() => expect(screen.getByRole('alert').textContent).toBe('Profondeurs entre 5 et 150 bb.'));
});

test('interrogation toutes les 5 s, arrêtée en quittant la page', async () => {
	vi.useFakeTimers();
	const { unmount } = render(Page, { props: { data: data() } });
	expect(api.getStatus).not.toHaveBeenCalled();
	await vi.advanceTimersByTimeAsync(4999);
	expect(api.getStatus).not.toHaveBeenCalled();
	vi.mocked(api.getStatus).mockResolvedValue(status({ workers: [] }));
	await vi.advanceTimersByTimeAsync(1);
	expect(api.getStatus).toHaveBeenCalledTimes(1);
	expect(screen.getByText('Aucun ouvrier connecté.')).toBeTruthy();
	await vi.advanceTimersByTimeAsync(5000);
	expect(api.getStatus).toHaveBeenCalledTimes(2);
	unmount();
	await vi.advanceTimersByTimeAsync(20000);
	expect(api.getStatus).toHaveBeenCalledTimes(2);
});

test('réponses dans le désordre : la plus ancienne ne remplace pas la plus récente', async () => {
	vi.useFakeTimers();
	let resolveSlow: (s: StatusView) => void = () => {};
	const slow = new Promise<StatusView>((r) => (resolveSlow = r));
	vi.mocked(api.getStatus)
		.mockReturnValueOnce(slow)
		.mockResolvedValueOnce(status({ workers: [] }));
	render(Page, { props: { data: data() } });
	// Interrogation lente (première), puis un bouton relit la vue (seconde, rapide).
	await vi.advanceTimersByTimeAsync(5000);
	await fireEvent.click(screen.getByRole('button', { name: 'Lancer' }));
	await vi.advanceTimersByTimeAsync(0);
	expect(api.getStatus).toHaveBeenCalledTimes(2);
	expect(screen.getByText('Aucun ouvrier connecté.')).toBeTruthy();
	resolveSlow(status());
	await vi.advanceTimersByTimeAsync(0);
	expect(screen.getByText('Aucun ouvrier connecté.')).toBeTruthy();
});

test('serveur injoignable : message, puis la page se remplit au tour suivant', async () => {
	vi.useFakeTimers();
	render(Page, { props: { data: data(null, 'Erreur 502') } });
	expect(screen.getByRole('alert').textContent).toBe('Erreur 502');
	await vi.advanceTimersByTimeAsync(5000);
	expect(screen.queryByRole('alert')).toBeNull();
	expect(screen.getByRole('heading', { name: 'Bibliothèque préflop (7 / 46)' })).toBeTruthy();
});

test('chargement : GET /api/status ; échec → message', async () => {
	const run = () => load({} as Parameters<typeof load>[0]);
	expect(await run()).toEqual({ status: status(), error: '' });
	vi.mocked(api.getStatus).mockRejectedValue(new api.ApiFailure(500, { error: 'Base indisponible.' }));
	expect(await run()).toEqual({ status: null, error: 'Base indisponible.' });
});
