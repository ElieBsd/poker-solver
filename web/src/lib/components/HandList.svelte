<!-- Mains enregistrées, de la plus récente à la plus ancienne : numéro, forme canonique, résumé. -->
<script lang="ts">
	import { summaryText } from '#lib/describe.ts';
	import type { HandSummary } from '#lib/types/HandSummary.ts';

	let { hands, sessionId }: { hands: HandSummary[]; sessionId: number } = $props();
</script>

{#if hands.length > 0}
	<ol class="hands">
		{#each hands as h (h.id)}
			<li data-testid="hand-row">
				<a href={`/s/${sessionId}/h/${h.id}`}>
					<span class="seq">{h.seq}</span>
					<span class="canonical mono">{h.canonical}</span>
					<span class="summary" class:draft={h.is_draft}>{summaryText(h)}</span>
				</a>
			</li>
		{/each}
	</ol>
{/if}

<style>
	.hands {
		list-style: none;
		margin: 0.75rem 0 0;
		padding: 0;
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
	}
	li {
		border-bottom: 1px solid var(--border);
	}
	li:last-child {
		border-bottom: none;
	}
	a {
		display: grid;
		grid-template-columns: 2.5rem minmax(0, 1fr) auto;
		gap: 1rem;
		padding: 0.5rem 0.9rem;
		color: inherit;
		text-decoration: none;
	}
	a:hover {
		background: var(--bg);
	}
	.seq,
	.draft {
		color: var(--muted);
	}
	.canonical {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
