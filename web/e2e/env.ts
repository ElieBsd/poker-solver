// Constantes partagées par la configuration Playwright et la mise en place globale.
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export const REPO_ROOT = resolve(import.meta.dirname, '../..');

/** Port distinct de 8080 pour ne pas heurter un serveur de développement. */
export const PORT = 18080;

/** Jeton de l'ouvrier des bouts en bout (`WORKER_TOKENS=e2e:jeton`). */
export const E2E_TOKEN = 'jeton';

/**
 * Dossier temporaire du lancement (solutions du serveur, données de l'ouvrier), effacé à la fin.
 * Créé une fois par le processus principal ; les processus de test, qui relisent la
 * configuration, héritent de la variable.
 */
export const E2E_DIR = (process.env.POKER_SOLVER_E2E_DIR ??= mkdtempSync(
	join(tmpdir(), 'poker-solver-e2e-')
));
