<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';

	let { children } = $props();

	// L'écran de saisie et le résultat ont besoin de la largeur de la maquette (spec § 10.2).
	const wide = $derived(page.route.id?.startsWith('/s/') ?? false);
</script>

<main class:wide>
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
</style>
