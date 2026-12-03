<!-- Bandeau-guide : ce que l'automate attend, puis le rappel constant des touches. -->
<script lang="ts">
	import { GUIDE_KEYS, guideText } from '#lib/describe.ts';
	import type { Expect } from '#lib/types/Expect.ts';
	import type { HandRecord } from '#lib/types/HandRecord.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';

	let {
		expect,
		ctx,
		record
	}: { expect: Expect | null; ctx: SessionCtx; record: HandRecord | null } = $props();
</script>

<div class="guide">
	{#if expect}
		<div class="next">{guideText(expect, ctx, record)}</div>
	{/if}
	<div class="keys">{GUIDE_KEYS}</div>
</div>

<style>
	.guide {
		padding: 0.5rem 0.9rem;
	}
	.keys {
		color: var(--muted);
		font-size: 0.85rem;
	}
</style>
