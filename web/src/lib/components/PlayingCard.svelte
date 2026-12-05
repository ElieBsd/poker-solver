<!--
	Carte de la table (spec interface table § 7) : face (jeu à 4 couleurs, rang et symbole toujours
	présents), dos, ou emplacement en creux (`card` nul). Tout en CSS, aucune image.
-->
<script lang="ts">
	import type { TableCard } from '#lib/table.ts';

	type Props = {
		card: TableCard | null;
		back?: boolean;
		size?: 'sm' | 'md' | 'lg';
		/** Emplacement attendu (en creux seulement) : surbrillance douce. */
		highlight?: boolean;
	};

	let { card, back = false, size = 'md', highlight = false }: Props = $props();

	const SYMBOL: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' };
	const rank = $derived(card ? (card.card[0] === 'T' ? '10' : card.card[0]) : '');
	const suit = $derived(card ? card.card[1] : '');
</script>

{#if back}
	<div class="card back {size}"></div>
{:else if card}
	<div
		class="card face {size} suit-{suit}"
		class:assumed={card.assumed}
		class:pending={card.pending}
		title={card.assumed ? 'Couleur supposée' : undefined}
	>
		<span class="r">{rank}</span><span class="p">{SYMBOL[suit]}</span>
	</div>
{:else}
	<div class="card slot {size}" class:target={highlight}></div>
{/if}

<style>
	.card {
		position: relative;
		flex: none;
		width: 46px;
		height: 64px;
		border-radius: 6px;
		font-weight: 700;
		line-height: 1;
	}
	.card.sm {
		width: 34px;
		height: 48px;
		border-radius: 5px;
	}
	.card.lg {
		width: 58px;
		height: 80px;
	}
	.face {
		background: var(--card-face);
		box-shadow:
			0 1px 2px rgba(0, 0, 0, 0.35),
			0 4px 10px rgba(0, 0, 0, 0.25);
	}
	.r {
		position: absolute;
		left: 6px;
		top: 6px;
		font-size: 1rem;
		letter-spacing: -0.04em;
	}
	.p {
		position: absolute;
		left: 50%;
		top: 58%;
		transform: translate(-50%, -50%);
		font-size: 1.6rem;
	}
	.sm .r {
		left: 4px;
		top: 4px;
		font-size: 0.85rem;
	}
	.sm .p {
		font-size: 1.1rem;
		top: 62%;
	}
	.lg .r {
		font-size: 1.15rem;
	}
	.lg .p {
		font-size: 2rem;
	}
	.suit-s {
		color: var(--suit-s);
	}
	.suit-h {
		color: var(--suit-h);
	}
	.suit-d {
		color: var(--suit-d);
	}
	.suit-c {
		color: var(--suit-c);
	}
	/* Couleur choisie par le moteur : liseré pointillé intérieur. */
	.assumed {
		outline: 2px dashed rgba(29, 36, 48, 0.55);
		outline-offset: -5px;
	}
	/* Carte tapée, encore en attente dans l'automate : bordure pointillée. */
	.pending {
		box-shadow: none;
		outline: 2px dashed var(--amber);
		outline-offset: 2px;
	}
	.back {
		background:
			repeating-linear-gradient(45deg, rgba(255, 255, 255, 0.09) 0 2px, transparent 2px 7px),
			repeating-linear-gradient(-45deg, rgba(255, 255, 255, 0.09) 0 2px, transparent 2px 7px),
			linear-gradient(160deg, #2a3c66, var(--card-back));
		box-shadow:
			inset 0 0 0 3px #f2efe6,
			0 2px 6px rgba(0, 0, 0, 0.4);
	}
	.slot {
		background: rgba(0, 0, 0, 0.14);
		box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.12);
	}
	.slot.target {
		background: rgba(232, 184, 74, 0.1);
		box-shadow: inset 0 0 0 1.5px rgba(232, 184, 74, 0.55);
	}
</style>
