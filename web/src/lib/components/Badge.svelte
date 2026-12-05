<!-- Badge de qualité (spec 1.2 § 9.6) ; l'infobulle porte l'exploitabilité (tapis/passe) et la
     mise en garde du modèle, ou, pour l'arbre préflop, la stabilité puis les `details`. -->
<script lang="ts">
	import { badge } from '#lib/result.ts';
	import type { DecisionAnalysis } from '#lib/types/DecisionAnalysis.ts';

	let { decision }: { decision: DecisionAnalysis } = $props();

	const b = $derived(badge(decision));
</script>

<span
	class="badge"
	class:exact={decision.quality === 'Exact'}
	class:approx={decision.quality === 'ApproxModel' || decision.quality === 'ApproxTree'}
	data-testid="badge"
	title={b.tooltip || undefined}>{b.label}</span
>

<style>
	.badge {
		display: inline-block;
		padding: 0.15rem 0.6rem;
		border: 1px solid var(--border);
		border-radius: 999px;
		color: var(--muted);
		white-space: nowrap;
		cursor: default;
	}
	.exact {
		border-color: var(--call);
		color: var(--call);
	}
	.approx {
		border-color: var(--warn);
		color: var(--warn);
	}
</style>
