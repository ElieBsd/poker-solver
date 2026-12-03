<!-- EV et fréquences des actions du modèle pour la main du héros, part de toute sa range
     (spec § 7.3, § 10.3). -->
<script lang="ts">
	import { fmtEv, fmtPct } from '#lib/format.ts';
	import { ACTION_LABEL } from '#lib/result.ts';
	import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';

	let { decision, share }: { decision: DecisionAnalysis; share: number | null } = $props();

	// Deux actions : celle du modèle (tapis ou payer), puis passer.
	const actions = $derived(decision.actions);
	const color = (a: string) => (a === 'jam' ? 'raise' : a === 'call' ? 'call' : 'fold');
</script>

<table class="ev" data-testid="ev-table">
	<thead>
		<tr>
			<th></th>
			{#each actions as a (a.action)}<th class={color(a.action)}>{ACTION_LABEL[a.action] ?? a.action}</th>{/each}
		</tr>
	</thead>
	<tbody>
		<tr>
			<th>EV de ta main</th>
			{#each actions as a (a.action)}<td>{fmtEv(a.ev_bb)}</td>{/each}
		</tr>
		<tr>
			<th>Ta main ({decision.hero_class})</th>
			{#each actions as a (a.action)}<td>{fmtPct(a.gto_freq)}</td>{/each}
		</tr>
		{#if share !== null && actions.length === 2}
			<tr>
				<th>Toute ta range</th>
				<td colspan="2">
					<span class="share">
						<span>{fmtPct(share)}</span>
						<span class="bar" aria-hidden="true">
							<span class={color(actions[0].action)} style:width={`${share * 100}%`}></span>
							<span class="fold" style:width={`${(1 - share) * 100}%`}></span>
						</span>
						<span>{fmtPct(1 - share)}</span>
					</span>
				</td>
			</tr>
		{/if}
	</tbody>
</table>

<style>
	.ev {
		border-collapse: collapse;
		margin: 0.75rem 0;
	}
	th,
	td {
		padding: 0.2rem 1.25rem 0.2rem 0;
		text-align: left;
		font-variant-numeric: tabular-nums;
	}
	tbody th {
		font-weight: normal;
		color: var(--muted);
	}
	thead th.raise {
		color: var(--raise);
	}
	thead th.call {
		color: var(--call);
	}
	thead th.fold {
		color: var(--fold);
	}
	.share {
		display: inline-flex;
		align-items: center;
		gap: 0.6rem;
	}
	.bar {
		display: inline-flex;
		width: 12rem;
		height: 0.7rem;
		border-radius: 3px;
		overflow: hidden;
	}
	.bar .raise {
		background: var(--raise);
	}
	.bar .call {
		background: var(--call);
	}
	.bar .fold {
		background: var(--fold);
	}
</style>
