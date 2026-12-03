<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiFailure, createSession, listSessions } from '#lib/api.ts';
	import { parseLevels } from '#lib/format.ts';
	import type { SessionListItem } from '#lib/types/SessionListItem.ts';

	let sessions = $state<SessionListItem[] | null>(null);
	let listError = $state('');

	let name = $state('');
	let playersText = $state('');
	let heroIndex = $state(0);
	let stackText = $state('');
	let levelsText = $state('');
	let formError = $state('');
	let busy = $state(false);

	const players = $derived(
		playersText
			.split(',')
			.map((p) => p.trim())
			.filter((p) => p !== '')
	);

	const dateFormat = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' });

	function fmtDate(iso: string): string {
		const d = new Date(iso);
		return Number.isNaN(d.getTime()) ? iso : dateFormat.format(d);
	}

	function handsLabel(n: number): string {
		return n === 0 ? 'aucune main' : n === 1 ? '1 main' : `${n} mains`;
	}

	$effect(() => {
		listSessions().then(
			(l) => (sessions = l),
			(e) => (listError = e instanceof Error ? e.message : 'Liste indisponible.')
		);
	});

	// Le siège du héros reste dans la table quand on retire un joueur.
	$effect(() => {
		if (heroIndex >= players.length) heroIndex = 0;
	});

	function validate() {
		if (name.trim() === '') return { error: 'Le nom de la session est vide.' };
		const rawPlayers = playersText.split(',').map((p) => p.trim());
		if (rawPlayers.length < 2 || rawPlayers.length > 3) {
			return { error: 'Une session compte 2 ou 3 joueurs, séparés par des virgules.' };
		}
		if (rawPlayers.some((p) => p === '')) return { error: 'Un nom de joueur est vide.' };
		if (new Set(rawPlayers).size !== rawPlayers.length) {
			return { error: 'Les noms de joueurs doivent être distincts.' };
		}
		const stack = Number(stackText.trim());
		if (!/^\d+$/.test(stackText.trim()) || !Number.isSafeInteger(stack) || stack <= 0) {
			return { error: 'Le tapis de départ doit être un nombre entier de jetons, supérieur à zéro.' };
		}
		const levels = parseLevels(levelsText);
		if (!levels) {
			return { error: 'Niveaux de blindes illisibles : écrire par exemple 25/50, 50/100, 100/200.' };
		}
		return {
			body: {
				name: name.trim(),
				players: rawPlayers,
				hero_index: heroIndex,
				start_stack: stack,
				levels
			}
		};
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (busy) return;
		const v = validate();
		if ('error' in v) {
			formError = v.error ?? '';
			return;
		}
		formError = '';
		busy = true;
		try {
			const created = await createSession(v.body!);
			await goto(resolve('/s/[id]', { id: String(created.id) }));
		} catch (e) {
			formError =
				e instanceof ApiFailure || e instanceof Error ? e.message : 'La création a échoué.';
		} finally {
			busy = false;
		}
	}

	// Entrée dans la liste déroulante ne soumet pas le formulaire par défaut.
	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			(event.currentTarget as HTMLSelectElement).form?.requestSubmit();
		}
	}
</script>

<svelte:head>
	<title>Sessions · Poker Solver</title>
</svelte:head>

<h1>Poker Solver</h1>

<section>
	<h2>Sessions</h2>
	{#if listError}
		<p class="error" role="alert">{listError}</p>
	{:else if sessions === null}
		<p class="muted">Chargement…</p>
	{:else if sessions.length === 0}
		<p class="muted">Aucune session pour l'instant.</p>
	{:else}
		<ul class="sessions">
			{#each sessions as s (s.id)}
				<li>
					<a href={resolve('/s/[id]', { id: String(s.id) })}>{s.name}</a>
					<span class="muted">{fmtDate(s.created_at)} · {handsLabel(s.hand_count)}</span>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<section>
	<h2>Nouvelle session</h2>
	<form onsubmit={submit} novalidate>
		<label for="session-name">Nom</label>
		<input id="session-name" bind:value={name} autocomplete="off" />

		<label for="session-players">Joueurs</label>
		<input
			id="session-players"
			bind:value={playersText}
			placeholder="Moi, Alice, Bob"
			autocomplete="off"
		/>

		<label for="session-hero">Siège du héros</label>
		<select id="session-hero" bind:value={heroIndex} {onkeydown}>
			{#each players as p, i (i)}
				<option value={i}>{i + 1}. {p}</option>
			{/each}
		</select>

		<label for="session-stack">Tapis de départ</label>
		<input
			id="session-stack"
			bind:value={stackText}
			inputmode="numeric"
			placeholder="5000"
			autocomplete="off"
		/>

		<label for="session-levels">Niveaux</label>
		<input
			id="session-levels"
			class="mono"
			bind:value={levelsText}
			placeholder="25/50, 50/100, 100/200"
			autocomplete="off"
		/>

		{#if formError}
			<p class="error" role="alert">{formError}</p>
		{/if}
		<button type="submit" class="primary" disabled={busy}>Créer la session</button>
	</form>
</section>

<style>
	h1 {
		margin: 0 0 1.5rem;
	}
	section {
		margin-bottom: 2.5rem;
	}
	h2 {
		font-size: 1.1rem;
		color: var(--muted);
		margin: 0 0 0.75rem;
	}
	.muted {
		color: var(--muted);
	}
	.sessions {
		list-style: none;
		margin: 0;
		padding: 0;
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
	}
	.sessions li {
		display: flex;
		justify-content: space-between;
		gap: 1rem;
		padding: 0.6rem 0.9rem;
		border-bottom: 1px solid var(--border);
	}
	.sessions li:last-child {
		border-bottom: none;
	}
	form {
		display: grid;
		gap: 0.35rem;
		background: var(--panel);
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 1rem;
	}
	label {
		margin-top: 0.5rem;
		color: var(--muted);
		font-size: 0.9rem;
	}
	form button {
		margin-top: 1rem;
		justify-self: start;
	}
</style>
