<!--
	Sélecteur de cartes (spec interface table § 4) : 4 rangées ♠ ♥ ♦ ♣ de l'as au deux. N'écrit rien
	lui-même : `onpick(carte)` (la zone de commande l'ajoute en fin de ligne), `onremove` pour la
	dernière carte en cours. Grille à focus itinérant (§ 4.6) ; un clic ne prend jamais le focus.
-->
<script lang="ts">
	import { tick, type Snippet } from 'svelte';
	import { cardName, PICKER_RANKS, PICKER_SUITS, pickState, type TableView } from '#lib/table.ts';

	type Props = {
		view: TableView | null;
		title: string;
		onpick: (card: string) => void;
		onremove: () => void;
		/** `Échap`, ou grille disparue après un choix au clavier : le focus revient à la ligne. */
		onescape: () => void;
		/**
		 * Commandes de l'étape (position du héros, résultat) sous le titre, dans la colonne de
		 * gauche ; après la grille dans le DOM, pour que `Tab` depuis la ligne entre d'abord dans
		 * la grille (§ 4.6).
		 */
		aside?: Snippet;
	};

	let { view, title, onpick, onremove, onescape, aside }: Props = $props();

	const RANKS = Array.from(PICKER_RANKS);
	const COLUMNS = RANKS.length;
	const rows = PICKER_SUITS.map((s) => ({ ...s, cards: RANKS.map((r) => r + s.suit) }));

	/** Seule carte atteignable par `Tab` (index 0..51, rangée par rangée). */
	let active = $state(0);
	const cells: HTMLElement[] = [];

	function choose(card: string) {
		const state = pickState(view, card);
		if (state === 'used') return;
		if (state === 'pending') {
			// Seule la dernière carte tapée se retire (comme « ⌫ Retirer »).
			if (view?.pending.at(-1) === card) onremove();
			return;
		}
		onpick(card);
	}

	function target(index: number, key: string): number | null {
		const row = Math.floor(index / COLUMNS);
		const col = index % COLUMNS;
		switch (key) {
			case 'ArrowRight':
				return row * COLUMNS + Math.min(col + 1, COLUMNS - 1);
			case 'ArrowLeft':
				return row * COLUMNS + Math.max(col - 1, 0);
			case 'ArrowDown':
				return Math.min(row + 1, rows.length - 1) * COLUMNS + col;
			case 'ArrowUp':
				return Math.max(row - 1, 0) * COLUMNS + col;
			case 'Home':
				return row * COLUMNS;
			case 'End':
				return row * COLUMNS + COLUMNS - 1;
			default:
				return null;
		}
	}

	async function onkeydown(e: KeyboardEvent, index: number, card: string) {
		if (e.key === 'Escape') {
			e.preventDefault();
			onescape();
			return;
		}
		if (e.key === 'Enter' || e.key === ' ') {
			e.preventDefault();
			const cell = e.currentTarget as HTMLElement;
			choose(card);
			await tick();
			// La ligne prend le focus à chaque ajout : il revient sur la carte si la grille est
			// toujours là, sinon (2e carte du héros, flop complet) il reste dans la ligne.
			if (cell.isConnected) cell.focus();
			else onescape();
			return;
		}
		const next = target(index, e.key);
		if (next === null) return;
		e.preventDefault();
		active = next;
		cells[next]?.focus();
	}
</script>

<div class="picker">
	<div class="title">{title}</div>
	<div class="grid" role="grid" aria-label="Sélecteur de cartes">
		{#each rows as row, r (row.suit)}
			<div class="row" role="row" aria-label={row.row}>
				<span class="suit suit-{row.suit}" aria-hidden="true">{row.symbol}</span>
				{#each row.cards as card, c (card)}
					{@const index = r * COLUMNS + c}
					{@const state = pickState(view, card)}
					<div
						bind:this={cells[index]}
						class="pc suit-{row.suit} {state}"
						role="gridcell"
						aria-label={cardName(card)}
						aria-disabled={state === 'used' ? 'true' : undefined}
						aria-selected={state === 'pending' ? 'true' : undefined}
						title={state === 'used'
							? 'Déjà utilisée'
							: state === 'assumed'
								? 'Couleur supposée'
								: undefined}
						tabindex={index === active ? 0 : -1}
						onmousedown={(e) => e.preventDefault()}
						onclick={() => choose(card)}
						onkeydown={(e) => onkeydown(e, index, card)}
						onfocus={() => (active = index)}
					>
						<span class="r">{card[0]}</span><span class="s">{row.symbol}</span>
					</div>
				{/each}
			</div>
		{/each}
	</div>
	{#if aside}<div class="aside">{@render aside()}</div>{/if}
</div>

<style>
	/* Titre et commandes de l'étape à gauche de la grille plutôt qu'au-dessus (maquette) : la
	   zone de commande tient sous la table à 1 440 × 900 (spec § 2.1). */
	.picker {
		display: grid;
		grid-template-columns: 13rem auto;
		grid-template-rows: auto 1fr;
		justify-content: start;
		align-items: start;
		column-gap: 20px;
	}
	.title {
		grid-column: 1;
		grid-row: 1;
		font-weight: 600;
		line-height: 1.35;
		padding-top: 10px;
	}
	.aside {
		grid-column: 1;
		grid-row: 2;
		margin-top: 12px;
	}
	.grid {
		grid-column: 2;
		grid-row: 1 / span 2;
	}
	.grid {
		display: grid;
		gap: 4px;
	}
	.row {
		display: flex;
		align-items: center;
		gap: 4px;
	}
	.suit {
		width: 22px;
		text-align: center;
		font-size: 1.15rem;
	}
	/* Symbole de rangée sur fond sombre : le graphite des piques y serait illisible. */
	.suit.suit-s {
		color: var(--muted);
	}
	.pc {
		position: relative;
		width: 40px;
		height: 52px;
		border-radius: 5px;
		background: var(--card-face);
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 1px;
		font-weight: 700;
		line-height: 1;
		cursor: pointer;
		user-select: none;
		box-shadow: 0 1px 2px rgba(0, 0, 0, 0.4);
		transition:
			transform 120ms,
			box-shadow 120ms;
	}
	.r {
		font-size: 1rem;
	}
	.s {
		font-size: 0.95rem;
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
	.pc:hover:not(.used),
	.pc:focus-visible {
		background: #fff;
		transform: translateY(-3px);
		box-shadow:
			0 0 0 2px var(--accent),
			0 6px 12px rgba(0, 0, 0, 0.45);
		outline: none;
	}
	/* Déjà utilisée : grisée à 30 %, barrée d'un trait fin. */
	.pc.used {
		opacity: 0.3;
		cursor: default;
		background:
			linear-gradient(
				to top right,
				transparent calc(50% - 1px),
				#555 50%,
				transparent calc(50% + 1px)
			),
			var(--card-face);
	}
	.pc.used:focus-visible {
		transform: none;
		box-shadow: 0 0 0 2px var(--accent);
	}
	/* En cours : relevée de 4 px, bordure d'accent. */
	.pc.pending,
	.pc.pending:hover {
		transform: translateY(-4px);
		box-shadow:
			0 0 0 2px var(--accent),
			0 6px 12px rgba(0, 0, 0, 0.45);
	}
	/* Couleur supposée par le moteur : liseré pointillé, cliquable. */
	.pc.assumed {
		outline: 2px dashed rgba(29, 36, 48, 0.55);
		outline-offset: -4px;
	}

	@media (prefers-reduced-motion: reduce) {
		.pc {
			transition: none;
		}
	}
</style>
