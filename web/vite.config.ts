import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

export default defineConfig({
	// SvelteKit 3 n'a plus de svelte.config.js : sa configuration passe par le plugin.
	plugins: [
		sveltekit({
			// Application monopage : le serveur répond index.html à toute route hors /api.
			adapter: adapter({ fallback: 'index.html' })
		})
	],
	server: {
		// En développement, l'API est servie par `cargo run -p server` (voir CLAUDE.md).
		proxy: { '/api': 'http://127.0.0.1:8080' }
	},
	test: {
		environment: 'jsdom',
		include: ['src/**/*.test.ts']
	}
});
