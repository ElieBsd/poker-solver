<!-- Grille 13×13 (spec 1.2 § 11.1) : stratégie du héros, chaque case partagée entre les actions au
     prorata des fréquences (couleurs constantes), ou range adverse au nœud (une teinte, 0 à
     100 %) ; survol ou clic d'une case → panneau de détail (classe, action principale, EV). -->
<script lang="ts">
	import { cellBackground, cellDetail, type Grid } from '#lib/result.ts';

	let {
		grid,
		heroIndex,
		ontoggle
	}: {
		grid: Grid;
		/** Case encadrée (main du héros), −1 pour aucune. */
		heroIndex: number;
		ontoggle: () => void;
	} = $props();

	let hovered = $state<number | null>(null);
	let pinned = $state<number | null>(null);

	const shown = $derived(grid.cells[hovered ?? pinned ?? (heroIndex >= 0 ? heroIndex : 0)]);
	const detail = $derived(cellDetail(shown, grid));
</script>

<section class="range">
	<div>
		<h2>{grid.title}</h2>
		<div class="grid">
			{#each grid.cells as c (c.index)}
				<button
					type="button"
					tabindex="-1"
					class="cell"
					class:hero={c.index === heroIndex}
					class:pinned={c.index === pinned}
					class:unreached={c.weight === 0}
					data-testid={`cell-${c.index}`}
					style:background={cellBackground(c, grid)}
					onmouseenter={() => (hovered = c.index)}
					onmouseleave={() => (hovered = null)}
					onclick={() => (pinned = pinned === c.index ? null : c.index)}
				>
					{c.label}
				</button>
			{/each}
		</div>
	</div>
	<aside class="detail" aria-live="polite">
		<p class="head">{detail.head}</p>
		{#each detail.lines as line (line)}<p>{line}</p>{/each}
		<button type="button" class="toggle" tabindex="-1" onclick={ontoggle}>
			[G] {grid.toggle}
		</button>
	</aside>
</section>

<style>
	.range {
		display: flex;
		flex-wrap: wrap;
		gap: 1rem 1.5rem;
		align-items: flex-start;
		margin-top: 1rem;
	}
	h2 {
		font-size: 0.95rem;
		font-weight: 600;
		margin: 0 0 0.4rem;
		color: var(--muted);
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(13, 2.6rem);
		gap: 2px;
	}
	.cell {
		height: 2rem;
		padding: 0;
		border: 1px solid transparent;
		border-radius: 2px;
		font-family: var(--mono);
		font-size: 0.72rem;
		color: #fff;
		text-shadow: 0 0 2px #000;
	}
	/* Classe que le héros n'a jamais à ce nœud : sa stratégie n'y compte pas. */
	.cell.unreached {
		opacity: 0.35;
	}
	.cell:hover,
	.cell.pinned {
		border-color: var(--text);
	}
	.cell.hero {
		border: 2px solid #fff;
		box-shadow: 0 0 0 1px #000;
	}
	.detail {
		min-width: 12rem;
	}
	.detail p {
		margin: 0 0 0.25rem;
		font-variant-numeric: tabular-nums;
	}
	.detail .head {
		font-weight: 600;
	}
	.toggle {
		margin-top: 0.5rem;
		color: var(--muted);
	}
</style>
