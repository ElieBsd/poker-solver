<!--
	Pour les tests seulement (jamais importé par l'application) : tient la ligne et l'analyse comme
	la page `/s/{id}`, pour éprouver `HandLine` seule.
-->
<script lang="ts">
	import { parseOrError } from '#lib/engine.ts';
	import type { Shortcut } from '#lib/keys.ts';
	import type { Glue } from '#lib/line.ts';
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
	let handLine: HandLine;

	// Méthodes de `HandLine`, comme la page les appelle.
	export const append = (text: string, glue?: Glue) => handLine.append(text, glue);
	export const setHead = (letter: 'b' | 's' | 'g') => handLine.setHead(letter);
	export const dropLast = () => handLine.dropLast(props.ctx);
	export const save = () => handLine.save();
</script>

<HandLine
	bind:this={handLine}
	bind:line
	result={parsed.result}
	parseError={parsed.error}
	submit={props.submit}
	onshortcut={props.onshortcut}
	ended={props.ended}
	note={props.note}
	browsing={props.browsing}
/>
