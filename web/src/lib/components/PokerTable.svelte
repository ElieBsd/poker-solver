<!--
	Table dessinée (spec interface table § 3, § 7) : rendu de `tableView`, rien d'autre. Décorative
	pour un lecteur d'écran (`aria-hidden`) : le panneau « Relecture » en est l'équivalent textuel.
	`readonly` (écran de résultat) : ni emplacement attendu en surbrillance, ni « État avant l'erreur ».
-->
<script lang="ts">
	import { fmtBb, fmtBbFixed, fmtChips } from '#lib/format.ts';
	import type { TableSeat, TableView } from '#lib/table.ts';
	import PlayingCard from './PlayingCard.svelte';

	let {
		view,
		compact = false,
		readonly = false
	}: { view: TableView; compact?: boolean; readonly?: boolean } = $props();

	// Main terminée : les tapis finaux disent tout, ni pot central ni pastille « Tapis ».
	const done = $derived(view.stage === 'done');
	const sidePots = $derived(
		view.pots.map((p, i) => `${i === 0 ? 'Pot principal' : 'Pot annexe'} ${fmtChips(p)}`).join(' · ')
	);
	// « Total » seulement s'il dit autre chose que le pot (mises devant les joueurs, ou préflop) :
	// street close ou abattage, il le répète et prendrait la place au-dessus des cartes du héros.
	const showTotal = $derived(view.pot === null || view.total !== view.pot);

	/** Pile décorative de 1 à 3 jetons, teintes selon l'ordre de grandeur (sans aucun sens). */
	function chips(bet: number): string[] {
		const count = 1 + Number(bet >= 2 * view.bb) + Number(bet >= 10 * view.bb);
		const shift = Math.max(0, Math.floor(Math.log10(Math.max(bet, 1))));
		return Array.from({ length: count }, (_, i) => `t${((i + shift) % 3) + 1}`);
	}

	function heroSlots(seat: TableSeat): boolean {
		return !readonly && seat.hero && view.stage === 'cards';
	}
</script>

<div
	class="table"
	class:compact
	data-testid="poker-table"
	aria-hidden="true"
>
	<div class="rail">
		<div class="felt">
			{#if view.beforeError && !readonly}
				<span class="flag">État avant l'erreur</span>
			{/if}
			<div class="centre">
				<div class="street">{view.streetLabel}</div>
				<div class="board" data-testid="board">
					{#each view.board as card, i (i)}
						<PlayingCard
							{card}
							size={compact ? 'sm' : 'lg'}
							highlight={!readonly && view.stage === 'board' && i < view.boardTarget}
						/>
					{/each}
				</div>
				{#if view.centre}<div class="mention">{view.centre}</div>{/if}
				{#if !done}
					{#if view.pot !== null}
						<div class="pot" data-testid="pot">
							<b>Pot {fmtChips(view.pot)}</b> <span class="bb">· {fmtBb(view.pot / view.bb)}</span>
						</div>
					{/if}
					<!-- Pots annexes et total sur une ligne : la place manque au-dessus des cartes du héros. -->
					{#if (view.pots.length > 1 && !compact) || showTotal}
						<div class="sub">
							{#if view.pots.length > 1 && !compact}
								<span data-testid="side-pots">{sidePots}</span>
							{/if}
							{#if showTotal}<span data-testid="total">Total {fmtChips(view.total)}</span>{/if}
						</div>
					{/if}
					<!-- Compacte : pots annexes sur leur propre ligne, la ligne du pot reste courte. -->
					{#if view.pots.length > 1 && compact}
						<div class="side-row" data-testid="side-pots">{sidePots}</div>
					{/if}
				{/if}
			</div>
		</div>
	</div>

	{#each view.seats as seat (seat.seat)}
		<div
			class="seat {seat.slot}"
			class:hero={seat.hero}
			class:toact={seat.toAct}
			class:folded={seat.folded}
			data-testid="seat-{seat.seat}"
		>
			{#if seat.cards === 'backs'}
				<div class="cards">
					<PlayingCard card={null} back size="sm" />
					<PlayingCard card={null} back size="sm" />
				</div>
			{:else if seat.cards}
				<div class="cards">
					{#each seat.cards as card, i (i)}
						<PlayingCard {card} size={seat.hero && !compact ? 'md' : 'sm'} highlight={heroSlots(seat)} />
					{/each}
				</div>
			{/if}
			<div class="plate">
				{#if seat.toAct}<span class="toact-tag">À parler</span>{/if}
				<div class="who">{seat.name} <span class="pos">{seat.position}</span></div>
				<div class="stack" data-testid="stack">
					{#if seat.allIn && !done}<span class="allin">Tapis</span
						>{:else}{fmtChips(seat.stack)} <small>· {fmtBbFixed(seat.stack / view.bb, 1)}</small
						>{/if}
				</div>
			</div>
			{#if seat.outcome}
				<span class="tag outcome">{seat.outcome}</span>
			{:else if seat.lastAction}
				<span class="tag">{seat.lastAction}</span>
			{/if}
			{#if seat.dealer}<span class="dealer" data-testid="dealer">D</span>{/if}
		</div>
		{#if seat.bet > 0}
			<div class="bet {seat.slot}" data-testid="bet-{seat.seat}">
				<span class="chips">
					{#each chips(seat.bet) as tint, i (i)}<span class="chip {tint}"></span>{/each}
				</span>
				<span class="amount">{fmtChips(seat.bet)}</span>
			</div>
		{/if}
	{/each}
</div>

<style>
	.table {
		position: relative;
		height: clamp(280px, 42vh, 410px);
		/* Hauteur connue : le board rétrécit avec la fenêtre (requête de conteneur plus bas). */
		container-type: size;
		font-variant-numeric: tabular-nums;
		color: var(--text);
		user-select: none;
	}
	.table.compact {
		height: 180px;
	}

	/* Rebord graphite et feutre ovale (CSS seulement). */
	.rail {
		position: absolute;
		left: 40px;
		right: 40px;
		top: 13%;
		bottom: 16%;
		border-radius: 200px;
		padding: 13px;
		background: linear-gradient(180deg, var(--rail-top) 0%, #1a1c21 55%, var(--rail-bottom) 100%);
		box-shadow:
			0 18px 40px rgba(0, 0, 0, 0.55),
			inset 0 1px 0 rgba(255, 255, 255, 0.08),
			inset 0 -2px 6px rgba(0, 0, 0, 0.5);
	}
	.felt {
		position: relative;
		width: 100%;
		height: 100%;
		border-radius: 190px;
		overflow: hidden;
		background:
			radial-gradient(ellipse at 50% 42%, rgba(255, 255, 255, 0.07), transparent 60%),
			repeating-radial-gradient(
				circle at 30% 30%,
				rgba(255, 255, 255, 0.012) 0 1px,
				transparent 1px 3px
			),
			radial-gradient(
				ellipse at 50% 50%,
				var(--felt-centre) 0%,
				var(--felt-middle) 62%,
				var(--felt-edge) 100%
			);
		box-shadow:
			inset 0 0 0 2px rgba(255, 255, 255, 0.06),
			inset 0 0 50px rgba(0, 0, 0, 0.45);
	}
	.felt::after {
		content: '';
		position: absolute;
		inset: 18px;
		border-radius: 170px;
		border: 1px solid rgba(255, 255, 255, 0.07);
		pointer-events: none;
	}
	.compact .rail {
		left: 24px;
		right: 24px;
		padding: 8px;
	}

	.flag {
		position: absolute;
		left: 50%;
		top: 10px;
		transform: translateX(-50%);
		z-index: 1;
		background: rgba(0, 0, 0, 0.55);
		border: 1px solid var(--warn);
		color: var(--warn);
		font-size: 0.75rem;
		font-weight: 600;
		padding: 1px 10px;
		border-radius: 999px;
		white-space: nowrap;
	}

	.centre {
		position: absolute;
		left: 50%;
		top: 44%;
		transform: translate(-50%, -50%);
		text-align: center;
		white-space: nowrap;
	}
	/* Textes clairs sur le feutre (§ 3.6, contraste ≥ 4,5:1) : sur pastille sombre, la maquette
	   (blanc à 55-60 % sur le vert) restait vers 3:1. */
	.street {
		display: inline-block;
		font-size: 0.72rem;
		letter-spacing: 0.14em;
		text-transform: uppercase;
		color: #d9dde3;
		background: rgba(0, 0, 0, 0.38);
		border-radius: 999px;
		padding: 0 8px;
		margin-bottom: 6px;
	}
	.board {
		display: flex;
		gap: 7px;
		justify-content: center;
	}
	.compact .board {
		gap: 4px;
	}
	.mention {
		width: fit-content;
		margin: 8px auto 0;
		padding: 0 10px;
		border-radius: 999px;
		background: rgba(0, 0, 0, 0.38);
		font-weight: 600;
		letter-spacing: 0.04em;
	}
	.pot {
		margin-top: 10px;
		display: inline-flex;
		align-items: baseline;
		gap: 6px;
		background: rgba(0, 0, 0, 0.32);
		border: 1px solid rgba(255, 255, 255, 0.08);
		padding: 2px 14px;
		border-radius: 999px;
	}
	.pot .bb,
	.sub {
		color: #c9ced6;
		font-size: 0.8rem;
	}
	.sub {
		display: flex;
		justify-content: center;
		gap: 16px;
		width: fit-content;
		margin: 3px auto 0;
		padding: 0 10px;
		border-radius: 999px;
		background: rgba(0, 0, 0, 0.38);
	}

	/* Sièges. */
	.seat {
		position: absolute;
		width: 178px;
		text-align: center;
	}
	.seat.top-left {
		left: 9%;
		top: 0;
	}
	.seat.top-right {
		right: 9%;
		top: 0;
	}
	.seat.top {
		left: 50%;
		top: 0;
		transform: translateX(-50%);
	}
	.seat.bottom {
		left: 50%;
		bottom: 0;
		transform: translateX(-50%);
	}
	/* Siège couché : effacé sans passer ses textes sous 4,5:1 (§ 3.6) ; une opacité de 45 % sur
	   tout le siège laissait « Passe » vers 3,6:1 et le nom vers 3,9:1. Seules les cartes (le
	   héros garde les siennes) sont estompées ; plaque éteinte, textes en gris lisible. */
	.seat.folded .cards {
		opacity: 0.45;
	}
	.seat.folded .plate {
		border-color: #23272e;
		box-shadow: 0 6px 18px rgba(0, 0, 0, 0.3);
	}
	.seat.folded .who,
	.seat.folded .stack {
		color: var(--muted);
	}
	.cards {
		position: relative;
		display: flex;
		justify-content: center;
		gap: 4px;
		margin-bottom: -10px;
	}
	.seat.hero .cards {
		gap: 6px;
		margin-bottom: -8px;
	}
	.seat.hero .cards > :global(:first-child) {
		transform: rotate(-4deg) translateY(2px);
	}
	.seat.hero .cards > :global(:last-child) {
		transform: rotate(4deg) translateY(2px);
	}
	.plate {
		position: relative;
		z-index: 1;
		background: var(--plate);
		border: 1px solid #2c3139;
		border-radius: 10px;
		padding: 5px 10px 6px;
		box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45);
	}
	.seat.hero .plate {
		border-color: var(--accent);
		box-shadow:
			0 0 0 1px var(--accent),
			0 6px 18px rgba(0, 0, 0, 0.45);
	}
	.seat.toact .plate {
		border-color: var(--amber);
		box-shadow:
			0 0 0 2px var(--amber),
			0 0 22px rgba(232, 184, 74, 0.35),
			0 6px 18px rgba(0, 0, 0, 0.45);
	}
	/* Sur le bord bas de la plaque : en haut, elle couvrait les cartes du siège. */
	.toact-tag {
		position: absolute;
		bottom: -10px;
		left: 50%;
		transform: translateX(-50%);
		white-space: nowrap;
		background: var(--amber);
		color: #1b1608;
		font-size: 0.7rem;
		font-weight: 700;
		padding: 1px 8px;
		border-radius: 999px;
	}
	.who {
		display: flex;
		justify-content: center;
		align-items: center;
		gap: 7px;
		font-weight: 600;
		font-size: 0.95rem;
	}
	.pos {
		font-size: 0.68rem;
		font-weight: 700;
		letter-spacing: 0.06em;
		color: #c9ced6;
		background: #2b3038;
		border-radius: 4px;
		padding: 1px 5px;
	}
	.stack {
		font-size: 1.05rem;
		font-weight: 600;
	}
	.stack small {
		color: var(--muted);
		font-weight: 400;
		font-size: 0.8rem;
	}
	.allin {
		display: inline-block;
		background: var(--jam);
		color: #fff;
		font-size: 0.8rem;
		font-weight: 700;
		letter-spacing: 0.04em;
		padding: 0 10px;
		border-radius: 999px;
	}
	.tag {
		display: inline-block;
		margin-top: 5px;
		font-size: 0.76rem;
		color: #d6dae0;
		background: rgba(0, 0, 0, 0.45);
		border-radius: 999px;
		padding: 1px 10px;
	}
	/* Mention sous la plaque : place laissée à la pastille « À parler ». */
	.seat.toact .tag {
		margin-top: 13px;
	}
	.tag.outcome {
		color: var(--text);
		font-weight: 600;
		background: #2b3038;
	}
	/* Héros en bas : la mention va à gauche de la plaque, le bouton à droite des cartes. */
	.seat.bottom .tag {
		position: absolute;
		right: calc(100% + 8px);
		bottom: 14px;
		margin: 0;
		white-space: nowrap;
	}

	.dealer {
		position: absolute;
		width: 24px;
		height: 24px;
		border-radius: 50%;
		background: #f2efe6;
		color: #15171b;
		font-weight: 800;
		font-size: 0.78rem;
		display: grid;
		place-items: center;
		box-shadow:
			0 2px 4px rgba(0, 0, 0, 0.5),
			inset 0 -2px 0 rgba(0, 0, 0, 0.15);
	}
	/* Héros : à droite de la plaque (la mention est à gauche), loin de ses cartes. */
	.seat.bottom .dealer {
		left: calc(100% + 8px);
		bottom: 18px;
	}
	.seat.top-left .dealer {
		left: calc(100% + 8px);
		bottom: 14px;
	}
	.seat.top .dealer {
		left: calc(100% + 8px);
		bottom: 4px;
	}
	.seat.top-right .dealer {
		right: calc(100% + 8px);
		bottom: 14px;
	}

	/* Mises : entre la plaque et le centre. */
	.bet {
		position: absolute;
		display: flex;
		align-items: center;
		gap: 6px;
	}
	/* Sous la plaque, en dehors du board (à 5 cartes, il occupe le tiers central). */
	.bet.top-left {
		left: 15%;
		top: 47%;
	}
	.bet.top-right {
		right: 15%;
		top: 47%;
	}
	.bet.top {
		left: calc(50% + 175px);
		top: 24%;
	}
	.bet.bottom {
		right: calc(50% + 130px);
		bottom: 26%;
	}
	.chips {
		position: relative;
		width: 22px;
		height: 22px;
	}
	.chip {
		position: absolute;
		left: 0;
		width: 22px;
		height: 22px;
		border-radius: 50%;
		border: 3px dashed rgba(255, 255, 255, 0.85);
		box-shadow:
			0 1px 2px rgba(0, 0, 0, 0.5),
			inset 0 0 0 2px rgba(0, 0, 0, 0.15);
	}
	.chip:nth-child(1) {
		top: 0;
	}
	.chip:nth-child(2) {
		top: -4px;
	}
	.chip:nth-child(3) {
		top: -8px;
	}
	.chip.t1 {
		background: var(--chip-1);
	}
	.chip.t2 {
		background: var(--chip-2);
	}
	.chip.t3 {
		background: var(--chip-3);
	}
	.amount {
		background: rgba(0, 0, 0, 0.6);
		border-radius: 999px;
		padding: 1px 9px;
		font-weight: 600;
		font-size: 0.88rem;
	}

	/* Tête-à-tête : cartes de l'adversaire à gauche de sa plaque, mention à droite, pour laisser
	   le centre au board. */
	.seat.top .cards {
		position: absolute;
		right: calc(100% + 8px);
		top: 4px;
		margin: 0;
	}
	.seat.top .tag {
		position: absolute;
		left: calc(100% + 8px);
		top: 4px;
		margin: 0;
		white-space: nowrap;
	}

	/* Fenêtre basse (1 280 × 800 : table de 336 px) : board et centre plus serrés, la mention
	   « Total » reste au-dessus des cartes du héros. */
	@container (max-height: 380px) {
		.board :global(.card.lg) {
			width: 46px;
			height: 64px;
		}
		.board :global(.card.lg .p) {
			font-size: 1.6rem;
		}
		/* Le bloc central remonte et se resserre : « Total » ne touche pas les cartes du héros. */
		.centre {
			top: 39%;
		}
		.street {
			margin-bottom: 2px;
		}
		.mention {
			margin-top: 4px;
		}
		.pot {
			margin-top: 4px;
		}
		.sub {
			margin-top: 1px;
		}
	}

	/* Table compacte de l'écran de résultat (180 px de haut, spec § 6) : tout en une rangée par
	   bande. Centre en haut (étiquette de street à gauche du board, pot et total sur une ligne),
	   sièges du haut aux deux extrémités, héros en bas au centre ; cartes à côté des plaques.
	   Textes sur pastille sombre (contraste ≥ 4,5:1, spec § 3.6). */
	/* Feutre haut placé (il coupe ce qui dépasse) : board, pot et pots annexes tiennent au-dessus
	   de la pastille « À parler » du héros (117 px du haut de la table). */
	.compact .rail {
		top: 3%;
		bottom: 8%;
	}
	.compact .centre {
		top: 3px;
		transform: translateX(-50%);
	}
	/* Étiquette ancrée au board (5 emplacements de 34 px, écart 4 px : 186 px), pas au bord du
	   centre, que les lignes du pot peuvent élargir. */
	.compact .street {
		position: absolute;
		right: calc(50% + 93px + 10px);
		top: 14px;
		margin: 0;
		padding: 1px 8px;
		border-radius: 999px;
		background: rgba(0, 0, 0, 0.45);
		color: #d6dae0;
		font-size: 0.68rem;
	}
	.compact .pot,
	.compact .sub {
		display: inline-flex;
		vertical-align: middle;
		margin-top: 4px;
		font-size: 0.85rem;
	}
	.compact .pot {
		padding: 1px 12px;
	}
	.compact .pot .bb,
	.compact .sub {
		color: rgba(255, 255, 255, 0.85);
	}
	.compact .sub {
		margin-left: 8px;
		padding: 2px 10px;
		border-radius: 999px;
		background: rgba(0, 0, 0, 0.32);
		font-size: 0.78rem;
	}
	.side-row {
		width: fit-content;
		margin: 2px auto 0;
		padding: 0 10px;
		border-radius: 999px;
		background: rgba(0, 0, 0, 0.32);
		color: rgba(255, 255, 255, 0.85);
		font-size: 0.72rem;
		line-height: 1.35;
	}
	.compact .seat {
		display: flex;
		align-items: center;
		gap: 6px;
		width: auto;
	}
	.compact .seat .cards {
		position: static;
		margin: 0;
		gap: 3px;
	}
	.compact .seat.hero .cards > :global(*) {
		transform: none;
	}
	.compact .plate {
		width: 150px;
		padding: 3px 8px 4px;
	}
	.compact .who {
		font-size: 0.85rem;
	}
	.compact .stack {
		font-size: 0.92rem;
		line-height: 1.3;
	}
	.compact .seat.top-left,
	.compact .seat.top {
		left: 2%;
		top: 6px;
		transform: none;
	}
	.compact .seat.top-right {
		right: 2%;
		top: 6px;
		flex-direction: row-reverse;
	}
	.compact .seat.bottom {
		bottom: 4px;
	}
	.compact .tag {
		position: absolute;
		top: 2px;
		bottom: auto;
		margin: 0;
		white-space: nowrap;
	}
	.compact .seat.top-left .tag,
	.compact .seat.top .tag {
		left: calc(100% + 8px);
		right: auto;
		top: 2px;
	}
	.compact .seat.top-right .tag,
	.compact .seat.bottom .tag {
		right: calc(100% + 8px);
		left: auto;
	}
	.compact .seat.bottom .tag {
		top: 14px;
		bottom: auto;
	}
	.compact .seat .dealer {
		top: 26px;
		bottom: auto;
	}
	.compact .seat.top-left .dealer,
	.compact .seat.top .dealer,
	.compact .seat.bottom .dealer {
		left: calc(100% + 8px);
		right: auto;
	}
	.compact .seat.bottom .dealer {
		top: 14px;
	}
	.compact .seat.top-right .dealer {
		right: calc(100% + 8px);
		left: auto;
	}
	.compact .bet.top-left,
	.compact .bet.top {
		left: 9%;
		right: auto;
		top: 62%;
	}
	.compact .bet.top-right {
		right: 9%;
		top: 62%;
	}
	.compact .bet.bottom {
		left: calc(50% + 160px);
		right: auto;
		bottom: 18px;
	}
	.compact .amount {
		font-size: 0.8rem;
	}

	@media (prefers-reduced-motion: reduce) {
		.seat {
			transition: none;
		}
	}
</style>
