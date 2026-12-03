<!-- Grille 13×13 d'une range au nœud tapis/passe (spec § 10.3) : chaque case est colorée au
     prorata de la fréquence (couleur de l'action, puis bleu pour passer) ; survol ou clic d'une
     case → panneau de détail (classe, fréquence, EV des deux actions). -->
<script lang="ts">
	import { fmtEv, fmtPct } from '#lib/format.ts';
	import { ACTION_LABEL, type Cell } from '#lib/result.ts';

	let {
		cells,
		action,
		heroIndex,
		title,
		ontoggle
	}: {
		cells: Cell[];
		action: 'jam' | 'call';
		/** Case encadrée (main du héros), −1 pour aucune. */
		heroIndex: number;
		title: string;
		ontoggle: () => void;
	} = $props();

	let hovered = $state<number | null>(null);
	let pinned = $state<number | null>(null);

	const color = $derived(action === 'jam' ? 'var(--raise)' : 'var(--call)');
	const actionText = $derived(ACTION_LABEL[action].toLowerCase());
	const shown = $derived(cells[hovered ?? pinned ?? (heroIndex >= 0 ? heroIndex : 0)]);

	function background(freq: number): string {
		const p = Math.round(freq * 1000) / 10;
		return `linear-gradient(to right, ${color} 0 ${p}%, var(--fold) ${p}% 100%)`;
	}
</script>

<section class="range">
	<div>
		<h2>{title}</h2>
		<div class="grid">
			{#each cells as c (c.index)}
				<button
					type="button"
					tabindex="-1"
					class="cell"
					class:hero={c.index === heroIndex}
					class:pinned={c.index === pinned}
					data-testid={`cell-${c.index}`}
					style:background={background(c.freq)}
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
		<p class="head">{shown.label} · {actionText} {fmtPct(shown.freq)}</p>
		<p>EV {actionText} {fmtEv(shown.evAction)}</p>
		<p>EV passer {fmtEv(shown.evFold)}</p>
		<button type="button" class="toggle" tabindex="-1" onclick={ontoggle}>
			[G] ma range / range adverse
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
