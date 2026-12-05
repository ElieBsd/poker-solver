<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';

	let { children } = $props();

	// L'écran de saisie et le résultat ont besoin de la largeur de la maquette (spec § 10.2).
	const wide = $derived(page.route.id?.startsWith('/s/') ?? false);
	// L'écran de saisie, avec sa table, prend 76 rem (interface table § 2.2) ; bureau seulement.
	const entry = $derived(page.route.id === '/s/[id]');
</script>

<main class:wide class:entry>
	<!-- Entête (spec 1.2 § 11.2 : lien « État »). -->
	<nav class="top">
		<a href={resolve('/')}>Sessions</a>
		<a href={resolve('/etat')} aria-current={page.route.id === '/etat' ? 'page' : undefined}>État</a>
	</nav>
	{@render children()}
</main>

<style>
	main {
		max-width: 44rem;
		margin: 0 auto;
		padding: 2rem 1rem 4rem;
	}
	main.wide {
		max-width: 64rem;
	}
	main.entry {
		max-width: 76rem;
		min-width: 76rem;
	}
	.top {
		display: flex;
		justify-content: flex-end;
		gap: 1rem;
		margin: -1.25rem 0 0.75rem;
		font-size: 0.9rem;
	}
	.top a {
		color: var(--muted);
		text-decoration: none;
	}
	.top a:hover,
	.top a[aria-current='page'] {
		color: var(--text);
	}
</style>
