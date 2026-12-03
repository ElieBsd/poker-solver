import { defineConfig, devices } from '@playwright/test';

// Parcours de bout en bout contre le vrai serveur (build release), qui sert `web/build` :
// lancer `npm run build` d'abord. Port distinct de 8080 pour ne pas heurter un serveur de
// développement ; base en mémoire, donc vierge à chaque lancement.
const PORT = 18080;

export default defineConfig({
	testDir: 'e2e',
	fullyParallel: false,
	workers: 1,
	forbidOnly: !!process.env.CI,
	reporter: 'list',
	use: {
		baseURL: `http://127.0.0.1:${PORT}`,
		trace: 'retain-on-failure'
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
			BIND: `127.0.0.1:${PORT}`
		},
		url: `http://127.0.0.1:${PORT}/api/health`,
		reuseExistingServer: false,
		// Première compilation release du serveur : plusieurs minutes.
		timeout: 15 * 60 * 1000,
		stdout: 'ignore',
		stderr: 'pipe'
	}
});
