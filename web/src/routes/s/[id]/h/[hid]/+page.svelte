<!-- Écran de résultat (spec § 10.3) : une décision du héros à la fois. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import Badge from '#lib/components/Badge.svelte';
	import EvTable from '#lib/components/EvTable.svelte';
	import RangeGrid from '#lib/components/RangeGrid.svelte';
	import { STREET_LABEL, cardText, positionLabel, reviewLines } from '#lib/describe.ts';
	import { fmtBbFixed, fmtChips } from '#lib/format.ts';
	import { QUALITY_LABEL } from '#lib/labels.ts';
	import {
		gridCells,
		heroCellIndex,
		rangeShare,
		recommendedLabel,
		sideAction,
		verdictText
	} from '#lib/result.ts';

	let { data } = $props();

	const hand = $derived(data.hand);
	const record = $derived(hand.record);
	const sessionId = $derived(hand.session_id);
	/** Dernier numéro de la session : la liste numérote les mains par `seq`. */
	const total = $derived(Math.max(hand.seq, ...data.session.hands.map((h) => h.seq)));

	let index = $state(0);
	let side = $state<'hero' | 'villain'>('hero');

	// Le composant est réutilisé d'une main à l'autre (↑/↓) : première décision, côté héros.
	$effect(() => {
		void data.hand.id;
		index = 0;
		side = 'hero';
	});

	const decision = $derived(hand.decisions[index] ?? null);
	const analysed = $derived(
		decision !== null && decision.node !== null && decision.actions.length > 0
	);
	const node = $derived(analysed ? decision!.node : null);
	const sol = $derived(data.solution);
	const cells = $derived(node && sol ? gridCells(sol, node, side) : []);
	const action = $derived(node ? sideAction(node, side) : 'jam');
	const heroShare = $derived(node && sol ? rangeShare(sol, node, 'hero') : null);
	const gridTitle = $derived(
		`Grille 13×13 : ${side === 'hero' ? 'ta range' : 'range adverse'} ${action === 'jam' ? 'de tapis' : 'pour payer'}`
	);
	const recommendedColor = $derived(
		decision && decision.best.length === 1
			? { jam: 'raise', call: 'call', fold: 'fold' }[decision.best[0]] ?? ''
			: ''
	);
	const review = $derived(record ? reviewLines(record) : []);
	const where = $derived(
		decision
			? `Main ${hand.seq}/${total} · décision ${index + 1}/${hand.decisions.length} · ${STREET_LABEL[decision.street]}`
			: `Main ${hand.seq}/${total}`
	);
	const keys = $derived(
		`←/→ décision · ↑/↓ main · Échap saisie${node ? ' · G ma range / range adverse' : ''}`
	);
	const heroLine = $derived.by(() => {
		if (!record) return '';
		const parts = [
			`${record.players[record.hero]} (${positionLabel(record, record.hero)})`,
			record.hero_cards.map(cardText).join(' ')
		];
		if (decision?.stack_bb != null) parts.push(`tapis effectif ${fmtBbFixed(decision.stack_bb)}`);
		return parts.join(' · ');
	});

	function onkeydown(e: KeyboardEvent) {
		if (e.ctrlKey || e.metaKey || e.altKey) return;
		switch (e.key) {
			case 'ArrowLeft':
				e.preventDefault();
				if (index > 0) index -= 1;
				break;
			case 'ArrowRight':
				e.preventDefault();
				if (index < hand.decisions.length - 1) index += 1;
				break;
			case 'ArrowUp':
				e.preventDefault();
				if (hand.prev_id !== null) goto(`/s/${sessionId}/h/${hand.prev_id}`);
				break;
			case 'ArrowDown':
				e.preventDefault();
				if (hand.next_id !== null) goto(`/s/${sessionId}/h/${hand.next_id}`);
				break;
			case 'Escape':
				e.preventDefault();
				goto(`/s/${sessionId}`);
				break;
			case 'g':
			case 'G':
				if (node) toggleSide();
				break;
		}
	}

	function toggleSide() {
		side = side === 'hero' ? 'villain' : 'hero';
	}
</script>

<svelte:head>
	<title>Main {hand.seq} · {data.session.name} · Poker Solver</title>
</svelte:head>

<svelte:window {onkeydown} />

<p class="back"><a href={`/s/${sessionId}`}>← Saisie</a></p>

<article class="result">
	<header class="head">
		<span class="nav">
			<a
				href={hand.prev_id !== null ? `/s/${sessionId}/h/${hand.prev_id}` : undefined}
				aria-label="Main précédente">‹</a
			>
			<a
				href={hand.next_id !== null ? `/s/${sessionId}/h/${hand.next_id}` : undefined}
				aria-label="Main suivante">›</a
			>
		</span>
		<span>{where}</span>
		{#if record}<span class="level">niveau {fmtChips(record.sb)}/{fmtChips(record.bb)}</span>{/if}
	</header>

	{#if heroLine}<p class="hero-line">{heroLine}</p>{/if}
	<p class="canonical mono">{hand.canonical}</p>

	{#if decision === null}
		<p class="reason">
			{hand.is_draft
				? "Brouillon : la main n'est pas analysée."
				: `${QUALITY_LABEL.NoReference} : aucune décision du héros dans cette main.`}
		</p>
	{:else if analysed}
		<div class="verdict-row">
			<span class="recommended {recommendedColor}" data-testid="recommended"
				>{recommendedLabel(decision)}</span
			>
			<Badge {decision} />
		</div>
		<p class="verdict" data-testid="verdict">{verdictText(decision)}</p>
		<EvTable {decision} share={heroShare} />
		{#if sol && node}
			{#key hand.id}
				<RangeGrid
					{cells}
					{action}
					heroIndex={side === 'hero' ? heroCellIndex(decision.hero_class) : -1}
					title={gridTitle}
					ontoggle={toggleSide}
				/>
			{/key}
		{/if}
	{:else}
		<div class="verdict-row">
			<p class="reason" data-testid="reason">{decision.reason}</p>
			<Badge {decision} />
		</div>
		<p class="verdict" data-testid="verdict">{verdictText(decision)}</p>
	{/if}

	{#if review.length > 0 && !analysed}
		<div class="review">
			{#each review as l (l.label)}
				<div class="row"><span class="label">{l.label}</span><span>{l.text}</span></div>
			{/each}
		</div>
	{/if}

	<p class="keys">{keys}</p>
</article>

<style>
	.back {
		margin: 0 0 0.75rem;
	}
	.result {
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
		padding: 0.9rem 1.2rem;
	}
	.head {
		display: flex;
		gap: 1rem;
		align-items: baseline;
	}
	.nav {
		display: inline-flex;
		gap: 0.4rem;
	}
	.nav a:not([href]) {
		color: var(--muted);
		opacity: 0.5;
	}
	.level {
		margin-left: auto;
		color: var(--muted);
	}
	.hero-line {
		margin: 0.25rem 0 0;
		font-weight: 600;
	}
	.canonical {
		margin: 0.25rem 0 1rem;
		color: var(--muted);
	}
	.verdict-row {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem 1.5rem;
		align-items: center;
		justify-content: space-between;
		margin: 0.5rem 0;
	}
	.recommended {
		font-size: 2rem;
		font-weight: 700;
		letter-spacing: 0.02em;
	}
	.recommended.raise {
		color: var(--raise);
	}
	.recommended.call {
		color: var(--call);
	}
	.recommended.fold {
		color: var(--fold);
	}
	.reason {
		margin: 0;
		font-size: 1.1rem;
	}
	.verdict {
		margin: 0.25rem 0;
	}
	.review {
		margin-top: 1rem;
		padding-top: 0.5rem;
		border-top: 1px solid var(--border);
	}
	.review .row {
		display: grid;
		grid-template-columns: 5rem 1fr;
		gap: 0.5rem;
	}
	.review .label {
		color: var(--muted);
	}
	.keys {
		margin: 1rem 0 0;
		color: var(--muted);
		font-size: 0.9rem;
	}
</style>
