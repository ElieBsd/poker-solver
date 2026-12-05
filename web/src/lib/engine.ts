// Notation de saisie dans le navigateur : la même `parse_line` que le serveur, compilée en
// WebAssembly par scripts/build-wasm.sh (dossier engine-pkg, non versionné).
import init, { initSync, parse_line } from '#lib/engine-pkg/engine_wasm.js';
import type { ParseResult } from '#lib/types/ParseResult.ts';
import type { SessionCtx } from '#lib/types/SessionCtx.ts';

let loaded = false;
let loading: Promise<void> | null = null;

/** Charge le module une fois. Sous Vitest, passer les octets du fichier `.wasm` (chargement synchrone). */
export async function initEngine(wasmBytes?: BufferSource): Promise<void> {
	if (loaded) return;
	if (wasmBytes) {
		initSync({ module: wasmBytes });
		loaded = true;
		return;
	}
	loading ??= init().then(() => {
		loaded = true;
	});
	await loading;
}

/** Analyse la ligne ; lève si le module n'est pas chargé ou si le contexte ne se lit pas. */
export function parseLine(ctx: SessionCtx, line: string): ParseResult {
	if (!loaded) throw new Error('Module de notation non chargé (initEngine).');
	const out = JSON.parse(parse_line(JSON.stringify(ctx), line)) as ParseResult | { error: string };
	if ('error' in out) throw new Error(out.error);
	return out;
}

/**
 * `parseLine` sans exception, pour la page : `error` porte le message (module non chargé,
 * contexte illisible) et `result` vaut alors `null`.
 */
export function parseOrError(
	ctx: SessionCtx,
	line: string
): { result: ParseResult | null; error: string } {
	try {
		return { result: parseLine(ctx, line), error: '' };
	} catch (e) {
		return { result: null, error: e instanceof Error ? e.message : String(e) };
	}
}
