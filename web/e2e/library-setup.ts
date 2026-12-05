// Mise en place globale des bouts en bout (après le démarrage du serveur par `webServer`) :
// calcule hors ligne, avec l'abstraction triviale et peu d'itérations, les profondeurs des mains
// de référence (spec 1.2 § 14.4), les téléverse par `worker push-mirror` comme le ferait le Mac,
// puis vérifie que la page « État » les voit calculées. Les solutions ne valent rien comme
// stratégie : seuls la structure des arbres, la traduction et l'affichage sont contrôlés.
import { execFileSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { FullConfig } from '@playwright/test';
import { E2E_DIR, E2E_TOKEN, REPO_ROOT } from './env';

/** Profondeurs des mains de référence : 5 (3 bb), 9, 13 et 14 (13,4 bb), 20, 30, 40. */
export const LIBRARY_DEPTHS = [5, 9, 13, 14, 20, 30, 40];

/**
 * `TreeConfig::v1()` (crates/engine/src/preflop/tree.rs) en JSON. Une divergence change
 * l'empreinte de l'arbre, donc la `solver_key` : `push-mirror` ignorerait alors les fichiers et la
 * vérification finale échouerait.
 */
const TREE_V1 = {
	allow_limp: true,
	sb_opens: [
		{ value: 2, min_depth: 0 },
		{ value: 3, min_depth: 15 }
	],
	bb_iso: [{ value: 3.5, min_depth: 0 }],
	sb_reiso_mult: [{ value: 3, min_depth: 30 }],
	bb_3bet_mult: [{ value: 3.5, min_depth: 20 }],
	sb_4bet_mult: [{ value: 2.3, min_depth: 30 }],
	max_raise_frac: 0.4,
	postflop: { bet_fracs: [0.5, 1], raise_mult: 3, jam_above_frac_of_stack: 2 / 3, max_raises: 3 }
};

/** `SolveSpec` courte : 10⁵ itérations sur un fil (moins d'une seconde par profondeur). */
function spec(depth: number) {
	return {
		depth_bb: depth,
		tree: TREE_V1,
		seed: 1,
		threads: 1,
		first_check: 10_000,
		max_iterations: 100_000,
		max_seconds: 120,
		stop: { ev_bb: 0, freq_pts: 0 },
		eval_samples: 2_000,
		checkpoint_every_s: 600
	};
}

export default async function setup(config: FullConfig) {
	const baseURL = config.projects[0].use.baseURL!;
	const data = join(E2E_DIR, 'worker');
	const solutions = join(data, 'solutions');
	mkdirSync(solutions, { recursive: true });
	const run = (cmd: string, args: string[]) =>
		execFileSync(cmd, args, { cwd: REPO_ROOT, stdio: ['ignore', 'ignore', 'inherit'] });
	run('cargo', ['build', '-p', 'worker', '--release']);
	const worker = join(REPO_ROOT, 'target', 'release', 'worker');
	for (const depth of LIBRARY_DEPTHS) {
		const file = join(data, `spec-${depth}.json`);
		writeFileSync(file, JSON.stringify(spec(depth)));
		run(worker, [
			'--data-dir',
			data,
			'solve',
			file,
			'-o',
			join(solutions, `${depth}.pfsol`),
			'--abstraction',
			'trivial'
		]);
	}
	run(worker, ['--data-dir', data, 'push-mirror', '--server', baseURL, '--token', E2E_TOKEN]);

	const res = await fetch(`${baseURL}/api/status`);
	if (!res.ok) throw new Error(`GET /api/status : ${res.status}`);
	const status = (await res.json()) as { depths: { depth_bb: number; state: string }[] };
	const computed = status.depths.filter((d) => d.state === 'computed').map((d) => d.depth_bb);
	if (JSON.stringify(computed) !== JSON.stringify(LIBRARY_DEPTHS)) {
		throw new Error(
			`Bibliothèque des bouts en bout : profondeurs calculées ${JSON.stringify(computed)}, ` +
				`attendues ${JSON.stringify(LIBRARY_DEPTHS)} (TREE_V1 différent de TreeConfig::v1 ?)`
		);
	}

	return () => rmSync(E2E_DIR, { recursive: true, force: true });
}
