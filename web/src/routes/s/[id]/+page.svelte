<!-- Écran de saisie (spec § 10.2). -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { getHand, getSession, patchSession, saveHand, updateHand } from '#lib/api.ts';
	import HandLine from '#lib/components/HandLine.svelte';
	import HandList from '#lib/components/HandList.svelte';
	import HelpPanel from '#lib/components/HelpPanel.svelte';
	import Ribbon from '#lib/components/Ribbon.svelte';
	import type { Shortcut } from '#lib/keys.ts';
	import { ctxFromRecord } from '#lib/line.ts';
	import type { HandInput } from '#lib/types/HandInput.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';

	let { data } = $props();

	// Rechargée après chaque enregistrement ou changement de niveau.
	let session = $derived(data.session);
	let line = $state('');
	/** Main rappelée par ↑ : `Entrée` la modifie (PUT) au lieu d'en créer une. */
	let editing = $state<{ id: number; seq: number; ctx: SessionCtx } | null>(null);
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

	async function onshortcut(s: Shortcut) {
		pageError = '';
		try {
			switch (s) {
				case 'openLast': {
					const last = session.hands[0];
					if (last) await goto(`/s/${session.id}/h/${last.id}`);
					break;
				}
				case 'recall': {
					const h = await lastHand();
					if (!h) break;
					line = h.notation;
					editing = { id: h.id, seq: h.seq, ctx: h.record ? ctxFromRecord(h.record) : session.ctx };
					break;
				}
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

	// Focus permanent : un clic ailleurs (hors sélection de texte) le rend à la ligne.
	function onclick() {
		if (window.getSelection()?.isCollapsed ?? true) handLine?.focus();
	}
</script>

<svelte:head>
	<title>{session.name} · Poker Solver</title>
</svelte:head>

<svelte:window {onclick} />

<p class="back"><a href="/">← Sessions</a></p>

<Ribbon {session} />

<HandLine
	bind:this={handLine}
	bind:line
	ctx={editing?.ctx ?? session.ctx}
	{submit}
	{onshortcut}
	note={editing ? `Modification de la main ${editing.seq}` : ''}
/>

{#if pageError}<p class="error" role="alert">{pageError}</p>{/if}

{#if help}<HelpPanel />{/if}

<HandList hands={session.hands} sessionId={session.id} />

<style>
	.back {
		margin: 0 0 0.75rem;
	}
</style>
