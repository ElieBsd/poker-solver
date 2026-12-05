<!-- EV et fréquences de chaque action du nœud pour la main du héros, dans l'ordre du nœud, et
     part de chaque action dans toute sa range (spec 1.2 § 11.1). -->
<script lang="ts">
	import { fmtEv, fmtPct } from '#lib/format.ts';
	import { actionShort } from '#lib/labels.ts';
	import { actionColor } from '#lib/result.ts';
	import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';

	let { decision, shares }: { decision: DecisionAnalysis; shares: number[] | null } = $props();

	const actions = $derived(decision.actions);
	const ids = $derived(actions.map((a) => a.action));
	const color = (a: string) => actionColor(a, ids);
	const rangeRow = $derived(shares !== null && shares.length === actions.length ? shares : null);
</script>

<table class="ev" data-testid="ev-table">
	<thead>
		<tr>
			<th></th>
			{#each actions as a (a.action)}<th class={color(a.action)}>{actionShort(a.action)}</th>{/each}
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
		{#if rangeRow}
			<tr>
				<th>Toute ta range</th>
				<td colspan={actions.length}>
					<span class="share">
						<span>{fmtPct(rangeRow[0])}</span>
						<span class="bar" aria-hidden="true">
							{#each actions as a, j (a.action)}
								<span class={color(a.action)} style:width={`${rangeRow[j] * 100}%`}></span>
							{/each}
						</span>
						<span>{rangeRow.slice(1).map((s) => fmtPct(s)).join(' · ')}</span>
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
	thead th.fold {
		color: var(--fold);
	}
	thead th.call {
		color: var(--call);
	}
	thead th.raise {
		color: var(--raise);
	}
	thead th.raise-big {
		color: var(--raise-big);
	}
	thead th.jam {
		color: var(--jam);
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
	.bar .fold {
		background: var(--fold);
	}
	.bar .call {
		background: var(--call);
	}
	.bar .raise {
		background: var(--raise);
	}
	.bar .raise-big {
		background: var(--raise-big);
	}
	.bar .jam {
		background: var(--jam);
	}
</style>
