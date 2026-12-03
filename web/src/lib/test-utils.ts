// Aides des tests (jamais importées par l'application) : moteur réel, frappe au clavier.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fireEvent } from '@testing-library/svelte';
import { initEngine } from './engine';
import type { SessionCtx } from './types/SessionCtx';

/** Charge le vrai module (scripts/build-wasm.sh d'abord). */
export function loadEngine(): Promise<void> {
	return initEngine(readFileSync(join(import.meta.dirname, 'engine-pkg/engine_wasm_bg.wasm')));
}

/** Contexte de la main A (spec § 5.7). */
export const ctxA: SessionCtx = {
	players: ['Héros', 'Léa', 'Marc'],
	hero: 0,
	stacks: [6400, 4150, 9800],
	levels: [{ sb: 100, bb: 200 }],
	level_index: 0,
	default_button: 0
};

/** Contexte de la main B. */
export const ctxB: SessionCtx = {
	players: ['Héros', 'Marc'],
	hero: 0,
	stacks: [3600, 8000],
	levels: [{ sb: 200, bb: 400 }],
	level_index: 0,
	default_button: 0
};

function codeOf(ch: string): string {
	if (/[0-9]/.test(ch)) return `Digit${ch}`;
	if (/[a-z]/i.test(ch)) return `Key${ch.toUpperCase()}`;
	return ch === ' ' ? 'Space' : '';
}

/** Frappe comme un navigateur : `keydown`, puis insertion et `input` si rien ne l'a empêché. */
export async function type(input: HTMLInputElement, text: string) {
	for (const ch of text) {
		const notPrevented = await fireEvent.keyDown(input, { key: ch, code: codeOf(ch) });
		if (notPrevented) {
			const s = input.selectionStart ?? input.value.length;
			const e = input.selectionEnd ?? s;
			input.value = input.value.slice(0, s) + ch + input.value.slice(e);
			input.setSelectionRange(s + 1, s + 1);
			await fireEvent.input(input);
		}
	}
}

/** Vide le champ comme une sélection effacée au clavier. */
export async function erase(input: HTMLInputElement) {
	input.value = '';
	await fireEvent.input(input);
}

export const press = (input: HTMLInputElement, key: string, mods: Partial<KeyboardEventInit> = {}) =>
	fireEvent.keyDown(input, { key, code: key, ...mods });
