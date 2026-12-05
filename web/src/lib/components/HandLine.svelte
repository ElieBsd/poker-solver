<!--
	Ligne de saisie (spec § 10.2) : texte brut, `parseLine` à chaque changement, forme canonique,
	diagnostics soulignés, relecture et guide. Aucun conseil : seule la page affiche, après
	validation, le résumé des mains enregistrées.
-->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { ApiFailure } from '#lib/api.ts';
	import { parseLine } from '#lib/engine.ts';
	import { digitFromKey, shortcutFromKey, type Shortcut } from '#lib/keys.ts';
	import { insertText, underline, visibleDiagnostics } from '#lib/line.ts';
	import type { Diagnostic } from '#lib/types/Diagnostic.ts';
	import type { HandInput } from '#lib/types/HandInput.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';
	import GuideBand from './GuideBand.svelte';
	import ReviewBand from './ReviewBand.svelte';

	type Props = {
		ctx: SessionCtx;
		/** Texte tapé ; la page le remplit pour ↑ et Ctrl+D. */
		line?: string;
		/** Enregistre (ou modifie) la main ; lève `ApiFailure` en cas de refus. */
		submit: (input: HandInput) => Promise<unknown>;
		/** Raccourcis traités par la page (Échap vide déjà la ligne ici). */
		onshortcut?: (s: Shortcut) => void;
		/** Mention affichée devant la ligne (mode modification). */
		note?: string;
		/** La ligne est une main rappelée, intacte : `↑`/`↓` changent de main. */
		browsing?: boolean;
		/** Session terminée (`SessionView.ended`) : la raison remplace « contexte invalide ». */
		ended?: string;
	};

	let {
		ctx,
		line = $bindable(''),
		submit,
		onshortcut = () => {},
		note = '',
		browsing = false,
		ended = ''
	}: Props = $props();

	let input: HTMLInputElement;
	let backdrop: HTMLDivElement;
	let saving = $state(false);
	/** `Entrée` a été pressée : tous les diagnostics s'affichent, même sur un nombre inachevé. */
	let revealAll = $state(false);
	/** Diagnostics d'un refus 422 du serveur, jusqu'à la prochaine modification. */
	let serverDiagnostics = $state<Diagnostic[] | null>(null);
	let failure = $state('');

	const parsed = $derived.by(() => {
		try {
			return { result: parseLine(ctx, line), error: '' };
		} catch (e) {
			return { result: null, error: e instanceof Error ? e.message : String(e) };
		}
	});
	const result = $derived(parsed.result);
	const shown = $derived(
		(
			serverDiagnostics ?? (result ? visibleDiagnostics(line, result.diagnostics, revealAll) : [])
		).filter((d) => !(ended && d.code === 'contexte_invalide'))
	);
	const segments = $derived(underline(line, shown));
	const incomplete = $derived(
		!ended &&
			((revealAll &&
				result !== null &&
				!result.can_save &&
				shown.every((d) => d.severity !== 'Error')) ||
				// Refus du serveur sans diagnostic : la ligne lui paraît inachevée.
				serverDiagnostics?.length === 0)
	);

	// Toute modification de la ligne (frappe, Échap, rappel par la page) efface l'état de validation.
	$effect(() => {
		void line;
		revealAll = false;
		serverDiagnostics = null;
		failure = '';
	});

	onMount(() => focus());

	export function focus() {
		input?.focus();
	}

	function syncScroll() {
		if (backdrop && input) backdrop.scrollLeft = input.scrollLeft;
	}

	function insert(text: string) {
		const start = input.selectionStart ?? line.length;
		const end = input.selectionEnd ?? start;
		const next = insertText(line, start, end, text);
		input.value = next.value;
		input.setSelectionRange(next.caret, next.caret);
		line = next.value;
		syncScroll();
	}

	function isInvalidLine(body: unknown): body is { diagnostics: Diagnostic[] } {
		return (
			typeof body === 'object' &&
			body !== null &&
			'diagnostics' in body &&
			Array.isArray(body.diagnostics)
		);
	}

	async function save(draft: boolean) {
		if (saving || line.trim() === '') return;
		if (!draft) {
			// Un diagnostic masqué sur un montant en fin de ligne (avertissement compris) se montre
			// d'abord : ce premier `Entrée` n'enregistre pas, le suivant le fera.
			const hidden =
				!revealAll &&
				result !== null &&
				visibleDiagnostics(line, result.diagnostics, false).length < result.diagnostics.length;
			revealAll = true;
			if (!result?.can_save || hidden) return;
		}
		saving = true;
		try {
			await submit({ line, draft });
			line = '';
		} catch (e) {
			if (e instanceof ApiFailure && isInvalidLine(e.body)) serverDiagnostics = e.body.diagnostics;
			else failure = e instanceof Error ? e.message : "L'enregistrement a échoué.";
		} finally {
			saving = false;
			await tick();
			focus();
		}
	}

	function onkeydown(e: KeyboardEvent) {
		if (e.isComposing) return;
		// Verrouillée pendant l'enregistrement : un second `Entrée` n'enregistre pas deux fois.
		if (saving) {
			e.preventDefault();
			return;
		}
		// AZERTY : la rangée du haut insère toujours le chiffre, avec ou sans Maj.
		const digit = digitFromKey(e);
		if (digit !== null) {
			e.preventDefault();
			insert(digit);
			return;
		}
		const shortcut = shortcutFromKey(e, line.trim() === '', browsing);
		if (shortcut === null) return;
		e.preventDefault();
		if (shortcut === 'save') void save(false);
		else if (shortcut === 'draft') void save(true);
		else {
			if (shortcut === 'clear') line = '';
			onshortcut(shortcut);
		}
	}
</script>

<div class="entry">
	<div class="line" class:saving>
		<span class="prompt" aria-hidden="true">❯</span>
		{#if note}<span class="note">{note}</span>{/if}
		<div class="field">
			<div class="backdrop mono" aria-hidden="true" bind:this={backdrop}>
				{#each segments as s, i (i)}<span class={s.mark}>{s.text}</span>{/each}
			</div>
			<input
				bind:this={input}
				bind:value={line}
				class="mono"
				aria-label="Ligne de saisie"
				aria-busy={saving}
				readonly={saving}
				autocomplete="off"
				autocapitalize="off"
				spellcheck="false"
				{onkeydown}
				oninput={syncScroll}
				onkeyup={syncScroll}
				onclick={syncScroll}
			/>
		</div>
	</div>
	{#if result && line.trim() !== ''}
		<div class="canonical mono">{result.canonical}</div>
	{/if}
	{#if ended || shown.length > 0 || failure || parsed.error || incomplete}
		<ul class="messages" role="alert">
			{#if ended}<li class="error">{ended}</li>{/if}
			{#each shown as d, i (i)}
				<li class={d.severity === 'Error' ? 'error' : 'warning'}>{d.message}</li>
			{/each}
			{#if incomplete}<li class="warning">Ligne incomplète : rien n'est enregistré.</li>{/if}
			{#if failure}<li class="error">{failure}</li>{/if}
			{#if parsed.error}<li class="error">{parsed.error}</li>{/if}
		</ul>
	{/if}
	<ReviewBand record={result?.record ?? null} />
	<GuideBand expect={result?.expect ?? null} {ctx} record={result?.record ?? null} />
</div>

<style>
	.entry {
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
	}
	.line {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		padding: 0.6rem 0.9rem;
		border-bottom: 1px solid var(--border);
	}
	.line.saving {
		opacity: 0.6;
	}
	.prompt {
		color: var(--accent);
	}
	.note {
		color: var(--muted);
		font-size: 0.85rem;
		white-space: nowrap;
	}
	.field {
		position: relative;
		flex: 1;
	}
	/* Le fond reproduit le texte du champ, invisible, pour en souligner les plages. Mêmes police,
	   bordure et marges que le champ. */
	.backdrop,
	input {
		font-size: 1.05rem;
		line-height: 1.5;
		letter-spacing: 0;
		padding: 0.45rem 0.6rem;
		border: 1px solid transparent;
		white-space: pre;
	}
	.backdrop {
		position: absolute;
		inset: 0;
		overflow: hidden;
		color: transparent;
		pointer-events: none;
	}
	.backdrop .error {
		text-decoration: underline wavy var(--raise);
		text-decoration-skip-ink: none;
	}
	.backdrop .warning {
		text-decoration: underline wavy var(--warn);
		text-decoration-skip-ink: none;
	}
	input {
		position: relative;
		width: 100%;
		background: transparent;
		border-color: var(--border);
	}
	.canonical {
		padding: 0.3rem 0.9rem;
		color: var(--muted);
		border-bottom: 1px solid var(--border);
	}
	.messages {
		list-style: none;
		margin: 0;
		padding: 0.4rem 0.9rem;
		border-bottom: 1px solid var(--border);
	}
	.warning {
		color: var(--warn);
	}
</style>
