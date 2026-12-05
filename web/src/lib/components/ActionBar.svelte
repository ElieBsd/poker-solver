<!--
	Barre d'actions (spec interface table § 5) pour le siège qui doit parler, quel qu'il soit. Ce qui
	est permis vient de `legal`, les montants de `parse_line` (`presets`, `previewAmount`) ; aucun
	bouton n'est mis en avant (même classe pour tous, aucune couleur d'action, aucun `aria-pressed`).
	N'écrit rien elle-même : `onappend(texte)` l'ajoute en fin de ligne.
-->
<script lang="ts">
	import { speakerTitle } from '#lib/describe.ts';
	import { fmtChips } from '#lib/format.ts';
	import { digitFromKey } from '#lib/keys.ts';
	import { insertText, type Glue } from '#lib/line.ts';
	import { presets, previewAmount } from '#lib/presets.ts';
	import type { Expect } from '#lib/types/Expect.ts';
	import type { ParseResult } from '#lib/types/ParseResult.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';

	type ActionExpect = Extract<Expect, { Action: unknown }>['Action'];

	type Props = {
		ctx: SessionCtx;
		line: string;
		result: ParseResult;
		act: ActionExpect;
		onappend: (text: string, glue?: Glue) => void;
		/** `Échap` dans le champ « autre montant » : focus rendu à la ligne, rien d'inséré. */
		onreturn: () => void;
	};

	let { ctx, line, result, act, onappend, onreturn }: Props = $props();

	const title = $derived(speakerTitle(act.seat, ctx, result.record));
	const legal = $derived(act.legal);
	const canRaise = $derived(legal.max_raise_to !== null);
	// Rien à payer : on mise, sinon on relance.
	const raiseVerb = $derived(legal.call === null ? 'Miser' : 'Relancer');
	const groupLabel = $derived(legal.call === null ? 'Miser' : 'Relancer à');
	const choices = $derived(canRaise ? presets(ctx, line, result) : []);

	type Key = { label: string; key: string; text: string };
	const basics = $derived(
		[
			legal.fold ? { label: 'Passer', key: 'F', text: 'f' } : null,
			legal.check ? { label: 'Check', key: 'X', text: 'x' } : null,
			legal.call !== null ? { label: `Payer ${fmtChips(legal.call)}`, key: 'C', text: 'c' } : null,
			legal.max_raise_to !== null
				? { label: `Tapis ${fmtChips(legal.max_raise_to)}`, key: 'A', text: 'a' }
				: null
		].filter((k): k is Key => k !== null)
	);

	/** Taille tapée dans « autre montant » (toute `taille` de la notation). */
	let size = $state('');
	let field = $state<HTMLInputElement>();
	const preview = $derived(size.trim() === '' ? null : previewAmount(ctx, line, result, size));

	/** Toute insertion vide « autre montant » : sa saisie ne passe pas au joueur suivant. */
	function insert(text: string) {
		size = '';
		onappend(text);
	}

	function commit() {
		if (!preview || preview.blocked || preview.amount === null) return;
		insert(String(preview.amount));
	}

	function onfieldkey(e: KeyboardEvent) {
		if (e.isComposing) return;
		// AZERTY : la rangée du haut tape toujours le chiffre, comme dans la ligne.
		const digit = digitFromKey(e);
		if (digit !== null && field) {
			e.preventDefault();
			const start = field.selectionStart ?? size.length;
			const next = insertText(size, start, field.selectionEnd ?? start, digit);
			field.value = next.value;
			field.setSelectionRange(next.caret, next.caret);
			size = next.value;
		} else if (e.key === 'Enter') {
			e.preventDefault();
			commit();
		} else if (e.key === 'Escape') {
			e.preventDefault();
			size = '';
			onreturn();
		}
	}

	const keepFocus = (e: MouseEvent) => e.preventDefault();
</script>

<div class="bar" data-testid="action-bar">
	<div class="title">{title}</div>
	<div class="basics">
		{#each basics as b (b.key)}
			<button
				type="button"
				class="act"
				aria-keyshortcuts={b.key}
				onmousedown={keepFocus}
				onclick={() => insert(b.text)}>{b.label} <kbd aria-hidden="true">{b.key}</kbd></button
			>
		{/each}
	</div>
	{#if canRaise}
		<div class="raise" role="group" aria-label={groupLabel}>
			<span class="label" aria-hidden="true">{groupLabel}</span>
			{#each choices as p (p.amount)}
				<button
					type="button"
					class="act"
					onmousedown={keepFocus}
					onclick={() => insert(String(p.amount))}
					><span class="preset">{p.label} ·</span> {fmtChips(p.amount)}</button
				>
			{/each}
			<span class="other">
				<input
					bind:this={field}
					bind:value={size}
					class="amount mono"
					placeholder="autre montant"
					aria-label="Autre montant"
					aria-describedby="amount-preview"
					autocomplete="off"
					spellcheck="false"
					data-keeps-focus
					onkeydown={onfieldkey}
				/>
				<button
					type="button"
					class="act"
					disabled={preview?.blocked ?? true}
					onmousedown={keepFocus}
					onclick={commit}>{raiseVerb}</button
				>
			</span>
		</div>
		<div class="preview" id="amount-preview" aria-live="polite">
			{#if preview}
				{#if preview.detail}<span>{preview.detail}</span>{/if}
				{#each preview.messages as m, i (i)}
					<span class={m.severity === 'Error' ? 'error' : 'warning'}>{m.message}</span>
				{/each}
			{/if}
		</div>
	{/if}
</div>

<style>
	.title {
		font-weight: 600;
		line-height: 40px;
		margin-bottom: 0.3rem;
	}
	.basics,
	.raise {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 10px;
	}
	.raise {
		margin-top: 10px;
		gap: 6px;
		padding: 5px 8px;
		width: fit-content;
		border: 1px solid var(--border);
		border-radius: 9px;
		background: rgba(0, 0, 0, 0.14);
	}
	.label {
		color: var(--muted);
		font-size: 0.88rem;
		margin: 0 4px 0 2px;
	}
	/* Mêmes boutons partout (aucun mis en avant) ; la taille dépend seulement de la rangée. */
	.act {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		height: 40px;
		padding: 0 0.85rem;
		border-radius: 7px;
		white-space: nowrap;
		transition:
			background 120ms,
			border-color 120ms;
	}
	.act:hover:not(:disabled) {
		background: #22262d;
		border-color: #3a414c;
	}
	.basics .act {
		min-width: 112px;
		font-weight: 600;
	}
	.raise .act {
		height: 34px;
		padding: 0 0.6rem;
		font-size: 0.9rem;
	}
	.preset {
		color: var(--muted);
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
	.other {
		display: inline-flex;
		gap: 6px;
	}
	.amount {
		height: 34px;
		width: 150px;
		padding: 0 0.6rem;
		border-radius: 7px;
	}
	.amount::placeholder {
		color: #7d8592;
		font-family: var(--sans);
	}
	.preview {
		display: flex;
		gap: 12px;
		min-height: 1.3rem;
		margin-top: 4px;
		font-size: 0.85rem;
		color: var(--muted);
		font-variant-numeric: tabular-nums;
	}
	.preview .warning {
		color: var(--warn);
	}

	@media (prefers-reduced-motion: reduce) {
		.act {
			transition: none;
		}
	}
</style>
