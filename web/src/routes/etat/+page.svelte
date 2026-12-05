<!-- Page « État » (spec 1.2 § 11.2) : ouvriers, calculs, bibliothèque préflop, tests longs ;
     interrogation de GET /api/status toutes les 5 s. -->
<script lang="ts">
	import { cancelJob, createJobs, getStatus, reanalyze } from '#lib/api.ts';
	import { fmtDecimal } from '#lib/format.ts';
	import {
		DEPTH_STATE_LABEL,
		DEPTH_SYMBOL,
		JOB_STATE_LABEL,
		depthLabel,
		jobDetail,
		jobTitle,
		libraryTitle,
		selftestLine,
		solverLabel,
		workerLine
	} from '#lib/status.ts';
	import type { StatusView } from '#lib/types/StatusView.ts';

	const POLL_MS = 5000;

	let { data }: { data: { status: StatusView | null; error: string } } = $props();

	// Dernière vue relue ; avant la première relecture, celle du chargement.
	let polled = $state<{ status: StatusView | null; error: string } | null>(null);
	const status = $derived(polled?.status ?? data.status);
	const loadError = $derived(polled ? polled.error : data.error);
	let actionError = $state('');
	let message = $state('');
	let busy = $state(false);

	// Relectures numérotées : une réponse plus ancienne que la dernière affichée (interrogation
	// lente doublée par celle d'un bouton) est ignorée.
	let issued = 0;
	let shown = 0;

	async function refresh() {
		const n = ++issued;
		let next: { status: StatusView | null; error: string };
		try {
			next = { status: await getStatus(), error: '' };
		} catch (e) {
			next = { status, error: e instanceof Error ? e.message : 'État indisponible.' };
		}
		if (n < shown) return;
		shown = n;
		polled = next;
	}

	$effect(() => {
		const timer = setInterval(refresh, POLL_MS);
		return () => clearInterval(timer);
	});

	/** Action d'un bouton : un message éventuel, puis la vue relue. */
	async function act(run: () => Promise<string>) {
		if (busy) return;
		busy = true;
		actionError = '';
		message = '';
		try {
			message = await run();
			await refresh();
		} catch (e) {
			actionError = e instanceof Error ? e.message : 'La demande a échoué.';
		} finally {
			busy = false;
		}
	}

	const computeMissing = () =>
		act(async () => ((await createJobs({ kind: 'preflop' })).length === 0 ? 'Rien à mettre en file.' : ''));
	const runSelftest = () => act(async () => (await createJobs({ kind: 'selftest' }), ''));
	const cancel = (id: number) => act(async () => (await cancelJob(id), ''));
	const reanalyzeAll = () => act(async () => (await reanalyze(), 'Ré-analyse demandée.'));

	const error = $derived(actionError || loadError);
</script>

<svelte:head>
	<title>État · Poker Solver</title>
</svelte:head>

<header class="head">
	<h1>État</h1>
	{#if status}<span class="key" title={status.solver_key}>{solverLabel(status.solver_key)}</span>{/if}
</header>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if message}<p class="message" role="status">{message}</p>{/if}

{#if status}
	<section>
		<h2>Ouvriers</h2>
		{#if status.workers.length === 0}
			<p class="muted">Aucun ouvrier connecté.</p>
		{:else}
			<ul class="plain">
				{#each status.workers as w (w.name)}
					<li data-testid="worker">{workerLine(w, status.jobs)}</li>
				{/each}
			</ul>
		{/if}
	</section>

	<section>
		<div class="title-row">
			<h2>Calculs</h2>
			<button type="button" disabled={busy} onclick={computeMissing}
				>Calculer les profondeurs manquantes</button
			>
		</div>
		{#if status.jobs.length === 0}
			<p class="muted">Aucun calcul.</p>
		{:else}
			<ul class="plain jobs">
				{#each status.jobs as j (j.id)}
					<li data-testid="job">
						<span class="title">{jobTitle(j)}</span>
						<span class="state {j.state}">{JOB_STATE_LABEL[j.state]}</span>
						<span class="detail">{jobDetail(j)}</span>
						{#if j.state === 'queued' || j.state === 'running'}
							<button type="button" disabled={busy} onclick={() => cancel(j.id)}>Annuler</button>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
	</section>

	<section>
		<h2>{libraryTitle(status.depths)}</h2>
		<ol class="depths">
			{#each status.depths as d (d.depth_bb)}
				<li data-testid="depth" class={d.state} title={depthLabel(d)}>
					{fmtDecimal(d.depth_bb)}
					<span aria-hidden="true">{DEPTH_SYMBOL[d.state]}</span>
					<span class="sr-only">{DEPTH_STATE_LABEL[d.state]}</span>
				</li>
			{/each}
		</ol>
		<p class="muted legend">
			{DEPTH_SYMBOL.computed} calculée · {DEPTH_SYMBOL.running} en cours · {DEPTH_SYMBOL.missing} manquante
		</p>
	</section>

	<section>
		<h2>Tests longs</h2>
		<div class="title-row">
			<p>{selftestLine(status.last_selftest)}</p>
			<button type="button" disabled={busy} onclick={runSelftest}>Lancer</button>
		</div>
	</section>

	<p class="reanalyze">
		<button type="button" disabled={busy} onclick={reanalyzeAll}>Ré-analyser toutes les mains</button>
	</p>
{/if}

<style>
	.head {
		display: flex;
		justify-content: space-between;
		align-items: baseline;
		gap: 1rem;
	}
	h1 {
		margin: 0 0 1.5rem;
	}
	.key {
		color: var(--muted);
		font-family: var(--mono);
		font-size: 0.9rem;
	}
	section {
		margin-bottom: 2rem;
	}
	h2 {
		font-size: 1.1rem;
		color: var(--muted);
		margin: 0 0 0.75rem;
	}
	.title-row {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 1rem;
		margin-bottom: 0.75rem;
	}
	.title-row h2,
	.title-row p {
		margin: 0;
	}
	.muted {
		color: var(--muted);
	}
	.plain {
		list-style: none;
		margin: 0;
		padding: 0;
	}
	.plain li {
		padding: 0.25rem 0;
	}
	.jobs li {
		display: grid;
		grid-template-columns: 6rem 6rem minmax(0, 1fr) auto;
		align-items: center;
		gap: 0.75rem;
		border-bottom: 1px solid var(--border);
	}
	.state.running {
		color: var(--accent);
	}
	.state.failed {
		color: var(--error);
	}
	.state.done {
		color: var(--call);
	}
	.detail {
		color: var(--muted);
		font-size: 0.9rem;
	}
	.depths {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem 0.9rem;
		font-family: var(--mono);
	}
	.depths .computed {
		color: var(--call);
	}
	.depths .running {
		color: var(--accent);
	}
	.depths .missing {
		color: var(--muted);
	}
	.legend {
		font-size: 0.9rem;
	}
	.reanalyze {
		text-align: right;
	}
	.message {
		color: var(--muted);
	}
	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip-path: inset(50%);
		white-space: nowrap;
	}
</style>
