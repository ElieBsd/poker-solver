<!--
	Zone de commande (spec interface table § 2.1 point 4, § 4, § 5) : ce que l'automate attend
	(sélecteur de cartes, barre d'actions, résultat), puis « ⌫ Retirer » et « Valider », puis le rappel
	constant des touches. N'écrit jamais la ligne : la page relaie chaque demande à `HandLine`.
-->
<script lang="ts">
	import { GUIDE_KEYS, guideText } from '#lib/describe.ts';
	import { cardGlue, type Glue } from '#lib/line.ts';
	import { heroPosition, type TableView } from '#lib/table.ts';
	import type { ParseResult } from '#lib/types/ParseResult.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';
	import ActionBar from './ActionBar.svelte';
	import CardPicker from './CardPicker.svelte';

	type Props = {
		ctx: SessionCtx;
		line: string;
		/** Analyse de la page ; `null` si elle a levé (alors rien d'autre que les touches). */
		result: ParseResult | null;
		view: TableView | null;
		onappend: (text: string, glue?: Glue) => void;
		onhead: (letter: 'b' | 's' | 'g') => void;
		ondrop: () => void;
		onsave: () => void;
		/** Focus rendu à la ligne (`Échap` dans le sélecteur ou le champ « autre montant »). */
		onreturn: () => void;
	};

	let { ctx, line, result, view, onappend, onhead, ondrop, onsave, onreturn }: Props = $props();

	const expect = $derived(result?.expect ?? null);
	const act = $derived(expect !== null && typeof expect === 'object' && 'Action' in expect ? expect.Action : null);
	const empty = $derived(line.trim() === '');
	const pending = $derived((view?.pending.length ?? 0) > 0);
	const positions = $derived(
		ctx.players.length === 2
			? ([
					['SB', 's'],
					['BB', 'g']
				] as const)
			: ([
					['BTN', 'b'],
					['SB', 's'],
					['BB', 'g']
				] as const)
	);
	const OUTCOMES = [
		{ label: 'Gagné', key: 'G', text: 'g' },
		{ label: 'Perdu', key: 'P', text: 'p' },
		{ label: 'Égalité', key: 'E', text: 'e' }
	];

	function pick(card: string) {
		if (result) onappend(card, cardGlue(line, result.expect));
	}

	// `dropLastToken` analyse la ligne : jamais sans analyse valable (contexte illisible).
	function drop() {
		if (result && !empty) ondrop();
	}

	const keepFocus = (e: MouseEvent) => e.preventDefault();
</script>

<section class="command">
	<div class="body">
		{#if result && view && expect !== null}
			{#if expect === 'HeroCards'}
				<div class="cards">
					<CardPicker
						{view}
						title={guideText(expect, ctx, result.record)}
						onpick={pick}
						onremove={drop}
						onescape={onreturn}
					/>
					{#if !pending}
						{@const at = heroPosition(result.canonical, ctx)}
						<div class="position">
							<span class="label">Position</span>
							<span class="seg">
								{#each positions as [label, letter] (letter)}
									<button
										type="button"
										aria-pressed={at === label}
										onmousedown={keepFocus}
										onclick={() => onhead(letter)}>{label}</button
									>
								{/each}
							</span>
						</div>
					{/if}
				</div>
			{:else if expect === 'Outcome'}
				<div class="outcomes">
					{#each OUTCOMES as o (o.key)}
						<button
							type="button"
							class="big"
							aria-keyshortcuts={o.key}
							disabled={pending}
							onmousedown={keepFocus}
							onclick={() => onappend(o.text)}>{o.label} <kbd aria-hidden="true">{o.key}</kbd></button
						>
					{/each}
				</div>
				<CardPicker
					{view}
					title="Cartes montrées (facultatif)"
					onpick={pick}
					onremove={drop}
					onescape={onreturn}
				/>
			{:else if expect === 'Done'}
				<div class="title">Main terminée</div>
			{:else if act}
				<ActionBar
					{ctx}
					{line}
					{result}
					{act}
					{onappend}
					{onreturn}
				/>
			{:else}
				<CardPicker
					{view}
					title={guideText(expect, ctx, result.record)}
					onpick={pick}
					onremove={drop}
					onescape={onreturn}
				/>
			{/if}
		{/if}
	</div>
	<div class="side">
		<button
			type="button"
			class="ghost"
			disabled={empty || !result}
			onmousedown={keepFocus}
			onclick={drop}><span aria-hidden="true">⌫</span> Retirer</button
		>
		<button
			type="button"
			class="primary"
			aria-keyshortcuts="Enter"
			disabled={empty}
			onmousedown={keepFocus}
			onclick={onsave}>Valider <kbd aria-hidden="true">Entrée</kbd></button
		>
	</div>
	<div class="keys">{GUIDE_KEYS}</div>
</section>

<style>
	/* « Retirer » et « Valider » en haut à droite, sur la ligne du titre ; le contenu garde toute
	   la largeur (la rangée « Relancer à » tient sur une ligne). */
	.command {
		position: relative;
		margin-top: 0.75rem;
		padding: 0.6rem 0.9rem 0.55rem;
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
	}
	.body {
		min-width: 0;
		min-height: 40px;
	}
	.side {
		position: absolute;
		top: 0.6rem;
		right: 0.9rem;
		display: flex;
		gap: 10px;
	}
	.keys {
		margin-top: 0.55rem;
		color: var(--muted);
		font-size: 0.85rem;
	}
	.title {
		font-weight: 600;
		line-height: 40px;
	}
	button {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 40px;
		padding: 0 0.85rem;
		border-radius: 7px;
		white-space: nowrap;
		transition:
			background 120ms,
			border-color 120ms;
	}
	button:hover:not(:disabled):not(.primary) {
		background: #22262d;
		border-color: #3a414c;
	}
	.ghost {
		background: transparent;
	}
	kbd {
		font-family: var(--mono);
		font-size: 0.72rem;
		color: var(--muted);
		border: 1px solid #3a404a;
		border-bottom-width: 2px;
		border-radius: 4px;
		padding: 0 5px;
		line-height: 1.35;
	}
	.primary kbd {
		color: #dfe8fa;
		border-color: rgba(255, 255, 255, 0.4);
	}
	/* Position sous le titre du sélecteur (colonne de gauche) ; après la grille dans le DOM, pour
	   que `Tab` depuis la ligne entre d'abord dans la grille (§ 4.6). */
	.cards {
		position: relative;
	}
	.position {
		position: absolute;
		left: 0;
		top: 4.6rem;
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.label {
		color: var(--muted);
		font-size: 0.88rem;
	}
	.seg {
		display: inline-flex;
		border: 1px solid var(--border);
		border-radius: 7px;
		overflow: hidden;
	}
	.seg button {
		height: 32px;
		border: none;
		border-radius: 0;
		background: transparent;
		padding: 0 14px;
		font-size: 0.85rem;
		font-weight: 600;
	}
	.seg button + button {
		border-left: 1px solid var(--border);
	}
	.seg button[aria-pressed='true'] {
		background: var(--accent);
		color: #fff;
	}
	.outcomes {
		display: flex;
		gap: 10px;
		margin-bottom: 0.4rem;
	}
	.big {
		min-width: 112px;
		justify-content: center;
		font-weight: 600;
	}

	@media (prefers-reduced-motion: reduce) {
		button {
			transition: none;
		}
	}
</style>
