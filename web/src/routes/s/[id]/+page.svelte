<!--
	Écran de saisie (spec § 10.2 ; interface table § 2) : table et relecture en deux colonnes, puis
	la ligne pleine largeur. La page analyse la ligne une fois par frappe et partage le résultat.
-->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { getHand, getSession, patchSession, saveHand, updateHand } from '#lib/api.ts';
	import CommandZone from '#lib/components/CommandZone.svelte';
	import HandLine from '#lib/components/HandLine.svelte';
	import HandList from '#lib/components/HandList.svelte';
	import HelpPanel from '#lib/components/HelpPanel.svelte';
	import PokerTable from '#lib/components/PokerTable.svelte';
	import ReviewBand from '#lib/components/ReviewBand.svelte';
	import Ribbon from '#lib/components/Ribbon.svelte';
	import { parseOrError } from '#lib/engine.ts';
	import type { Shortcut } from '#lib/keys.ts';
	import { tableView } from '#lib/table.ts';
	import type { HandInput } from '#lib/types/HandInput.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';

	let { data } = $props();

	// Rechargée après chaque enregistrement ou changement de niveau.
	let session = $derived(data.session);
	let line = $state('');
	/**
	 * Main rappelée par ↑ : `Entrée` la modifie (PUT) au lieu d'en créer une, dans son propre
	 * contexte. `index` : rang dans `session.hands` (0 = la plus récente).
	 */
	let editing = $state<{
		id: number;
		seq: number;
		ctx: SessionCtx;
		notation: string;
		index: number;
	} | null>(null);
	// Ligne rappelée encore intacte : ↑/↓ passent à la main précédente/suivante.
	const browsing = $derived(editing !== null && line === editing.notation);
	// Une main rappelée se lit (et se dessine) dans son propre contexte, jamais celui de la session.
	const ctx = $derived(editing?.ctx ?? session.ctx);
	// Une seule analyse par frappe, partagée par la ligne, la table, la relecture et la zone de
	// commande.
	const parsed = $derived(parseOrError(ctx, line));
	const view = $derived(tableView(ctx, line, parsed.result));
	const record = $derived(parsed.result?.record ?? null);
	let help = $state(false);
	let pageError = $state('');
	let handLine: HandLine;

	// Le composant est réutilisé d'une session à l'autre : repartir d'un écran vierge.
	$effect(() => {
		void data.session.id;
		line = '';
		editing = null;
		help = false;
		pageError = '';
	});

	// Ligne vidée : on ne modifie plus la main rappelée, `Entrée` créera une nouvelle main.
	$effect(() => {
		if (line.trim() === '') editing = null;
	});

	async function refresh() {
		try {
			session = await getSession(session.id);
		} catch (e) {
			pageError = e instanceof Error ? e.message : 'Session indisponible.';
		}
	}

	async function submit(input: HandInput) {
		if (editing) await updateHand(editing.id, input);
		else await saveHand(session.id, input);
		editing = null;
		pageError = '';
		await refresh();
	}

	async function lastHand() {
		const last = session.hands[0];
		return last ? getHand(last.id) : null;
	}

	/** Rappelle la main de rang `index` (0 = la plus récente) ; rien s'il n'y en a pas. */
	async function recallAt(index: number) {
		const summary = session.hands[index];
		if (!summary) return;
		const h = await getHand(summary.id);
		line = h.notation;
		editing = { id: h.id, seq: h.seq, ctx: h.ctx, notation: h.notation, index };
	}

	async function onshortcut(s: Shortcut) {
		pageError = '';
		try {
			switch (s) {
				case 'openLast': {
					const last = session.hands[0];
					if (last) await goto(`/s/${session.id}/h/${last.id}`);
					break;
				}
				case 'recall':
					await recallAt(browsing && editing ? editing.index + 1 : 0);
					break;
				case 'recallNewer':
					if (!editing) break;
					if (editing.index === 0) {
						line = '';
						editing = null;
					} else await recallAt(editing.index - 1);
					break;
				case 'duplicate': {
					const h = await lastHand();
					if (!h) break;
					line = h.notation;
					editing = null;
					break;
				}
				case 'levelUp':
				case 'levelDown': {
					const next = session.ctx.level_index + (s === 'levelUp' ? 1 : -1);
					if (next < 0 || next >= session.ctx.levels.length) break;
					session = await patchSession(session.id, { level_index: next });
					break;
				}
				case 'help':
					help = !help;
					break;
				case 'clear':
					editing = null;
					help = false;
					break;
			}
		} catch (e) {
			pageError = e instanceof Error ? e.message : 'Action impossible.';
		}
		handLine?.focus();
	}

	// Focus permanent : un clic ailleurs (hors sélection de texte) le rend à la ligne, sauf dans un
	// champ qui garde le focus (« autre montant » de la barre d'actions).
	function onclick(e: MouseEvent) {
		if (e.target instanceof Element && e.target.closest('[data-keeps-focus]')) return;
		if (window.getSelection()?.isCollapsed ?? true) handLine?.focus();
	}
</script>

<svelte:head>
	<title>{session.name} · Poker Solver</title>
</svelte:head>

<svelte:window {onclick} />

<p class="back"><a href="/">← Sessions</a></p>

<Ribbon {session} />

<div class="grid">
	<div class="table-cell">
		{#if view}<PokerTable {view} />{/if}
	</div>
	<aside class="review-panel">
		<h2>Relecture</h2>
		<ReviewBand {record} />
	</aside>
</div>

<HandLine
	bind:this={handLine}
	bind:line
	result={parsed.result}
	parseError={parsed.error}
	{submit}
	{onshortcut}
	{browsing}
	ended={editing ? '' : (session.ended ?? '')}
	note={editing ? `Modification de la main ${editing.seq}` : ''}
/>

<!-- Les boutons et le sélecteur n'écrivent que du texte de notation, par les méthodes de la ligne. -->
<CommandZone
	{ctx}
	{line}
	result={parsed.result}
	{view}
	onappend={(text, glue) => handLine.append(text, glue)}
	onhead={(letter) => handLine.setHead(letter)}
	ondrop={() => handLine.dropLast(ctx)}
	onsave={() => void handLine.save()}
	onreturn={() => handLine.focus()}
/>

{#if pageError}<p class="error" role="alert">{pageError}</p>{/if}

{#if help}<HelpPanel />{/if}

<HandList hands={session.hands} sessionId={session.id} />

<style>
	.back {
		margin: 0 0 0.75rem;
	}
	.grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 340px;
		gap: 24px;
		margin-bottom: 0.75rem;
	}
	.review-panel {
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
		padding: 0.6rem 0;
		max-height: clamp(280px, 42vh, 410px);
		overflow-y: auto;
		font-variant-numeric: tabular-nums;
	}
	.review-panel h2 {
		margin: 0 0.9rem 0.3rem;
		font-size: 0.78rem;
		letter-spacing: 0.12em;
		text-transform: uppercase;
		color: var(--muted);
		font-weight: 600;
	}
	/* Le bandeau garde ses textes ; dans le panneau, ni filet ni marge en haut. */
	.review-panel :global(.review) {
		border-bottom: none;
		padding-top: 0;
	}
</style>
