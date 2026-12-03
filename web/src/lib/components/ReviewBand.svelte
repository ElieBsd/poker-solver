<!-- Bandeau de relecture : une ligne par street, reconstruite à chaque frappe (jamais de conseil). -->
<script lang="ts">
	import { reviewLines } from '#lib/describe.ts';
	import type { HandRecord } from '#lib/types/HandRecord.ts';

	let { record }: { record: HandRecord | null } = $props();

	const lines = $derived(record ? reviewLines(record) : []);
</script>

<div class="review" aria-live="polite">
	{#each lines as l (l.label)}
		<div class="row">
			<span class="label">{l.label}</span>
			<span class="text">{l.text}</span>
		</div>
	{/each}
</div>

<style>
	.review {
		min-height: 1.5rem;
		padding: 0.5rem 0.9rem;
		border-bottom: 1px solid var(--border);
	}
	.row {
		display: grid;
		grid-template-columns: 5rem 1fr;
		gap: 0.5rem;
	}
	.label {
		color: var(--muted);
	}
</style>
