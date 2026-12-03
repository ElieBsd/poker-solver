<!-- Ruban de la session (spec § 10.2) : nom, niveau, joueurs et tapis, flops vus à 3. -->
<script lang="ts">
	import { fmtBb, fmtChips } from '#lib/format.ts';
	import type { SessionView } from '#lib/types/SessionView.ts';

	let { session }: { session: SessionView } = $props();

	const ctx = $derived(session.ctx);
	const level = $derived(ctx.levels[ctx.level_index]);
	const saved = $derived(session.hands.filter((h) => !h.is_draft).length);
	const estimated = $derived(session.stacks_estimated.some((e) => e));
</script>

<header class="ribbon" data-testid="ribbon">
	<div class="top">
		<span>Session « {session.name} »</span>
		<span>Niveau {ctx.level_index + 1} : {fmtChips(level.sb)}/{fmtChips(level.bb)}</span>
		<span>{ctx.players.length} joueurs</span>
		<span>Flops vus à 3 : {session.flops_3way} / {saved}</span>
	</div>
	<div class="stacks">
		{#each ctx.players as name, i (i)}
			<span class:hero={i === ctx.hero}>
				{name}
				{fmtChips(ctx.stacks[i])} ({fmtBb(ctx.stacks[i] / level.bb, 1)})
			</span>
		{/each}
		{#if estimated}<span class="estimated">tapis ≈ estimés</span>{/if}
	</div>
</header>

<style>
	.ribbon {
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
		padding: 0.6rem 0.9rem;
		margin-bottom: 0.75rem;
	}
	.top,
	.stacks {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem 1.5rem;
	}
	.top {
		color: var(--muted);
		margin-bottom: 0.25rem;
	}
	.top span:first-child {
		color: var(--text);
		font-weight: 600;
	}
	.hero {
		font-weight: 600;
	}
	.estimated {
		margin-left: auto;
		color: var(--warn);
	}
</style>
