import { join } from 'node:path';
import { defineConfig, devices } from '@playwright/test';
import { E2E_DIR, E2E_TOKEN, PORT } from './e2e/env';

// Parcours de bout en bout contre le vrai serveur (build release), qui sert `web/build` :
// lancer `npm run build` d'abord. Base en mémoire, donc vierge à chaque lancement ; abstraction
// triviale et solutions dans un dossier temporaire, remplies par la mise en place globale
// (`e2e/library-setup.ts`, après le démarrage du serveur).
export default defineConfig({
	testDir: 'e2e',
	fullyParallel: false,
	workers: 1,
	forbidOnly: !!process.env.CI,
	reporter: 'list',
	globalSetup: './e2e/library-setup.ts',
	use: {
		baseURL: `http://127.0.0.1:${PORT}`,
		trace: 'retain-on-failure',
		// Chromium déjà installé d'une autre version que celle de Playwright (session cloud).
		launchOptions: { executablePath: process.env.PLAYWRIGHT_CHROMIUM_PATH || undefined }
	},
	projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
	webServer: {
		// Depuis la racine du dépôt : `WEB_DIR=web/build` est relatif.
		command: 'cargo run -p server --release',
		cwd: '..',
		env: {
			AUTH_MODE: 'dev',
			DATABASE_URL: 'sqlite::memory:',
			WEB_DIR: 'web/build',
			BIND: `127.0.0.1:${PORT}`,
			SOLVER_ABSTRACTION: 'trivial',
			WORKER_TOKENS: `e2e:${E2E_TOKEN}`,
			SOLUTIONS_DIR: join(E2E_DIR, 'server')
		},
		url: `http://127.0.0.1:${PORT}/api/health`,
		reuseExistingServer: false,
		// Première compilation release du serveur : plusieurs minutes.
		timeout: 15 * 60 * 1000,
		stdout: 'ignore',
		stderr: 'pipe'
	}
});
