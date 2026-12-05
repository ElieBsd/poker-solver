<!--
	Pour les tests seulement (jamais importé par l'application) : tient la ligne et l'analyse comme
	la page `/s/{id}`, pour éprouver `HandLine` seule.
-->
<script lang="ts">
	import { parseOrError } from '#lib/engine.ts';
	import type { Shortcut } from '#lib/keys.ts';
	import type { HandInput } from '#lib/types/HandInput.ts';
	import type { SessionCtx } from '#lib/types/SessionCtx.ts';
	import HandLine from './HandLine.svelte';

	type Props = {
		ctx: SessionCtx;
		submit: (input: HandInput) => Promise<unknown>;
		onshortcut?: (s: Shortcut) => void;
		ended?: string;
		note?: string;
		browsing?: boolean;
		line?: string;
	};

	let props: Props = $props();

	// Valeur initiale seulement, comme la page.
	// svelte-ignore state_referenced_locally
	let line = $state(props.line ?? '');
	const parsed = $derived(parseOrError(props.ctx, line));
</script>

<HandLine
	bind:line
	result={parsed.result}
	parseError={parsed.error}
	submit={props.submit}
	onshortcut={props.onshortcut}
	ended={props.ended}
	note={props.note}
	browsing={props.browsing}
/>
