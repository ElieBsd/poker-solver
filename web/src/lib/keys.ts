// Touches de l'écran de saisie (spec § 10.2). Sur macOS, Cmd vaut Ctrl : Ctrl+↑/↓ y est pris par
// le système (Mission Control).

export type KeyLike = { code: string; key: string; ctrlKey: boolean; altKey: boolean; metaKey: boolean };

export type Shortcut =
	| 'save'
	| 'draft'
	| 'recall'
	| 'duplicate'
	| 'levelUp'
	| 'levelDown'
	| 'help'
	| 'clear'
	| 'openLast';

/** "0".."9" pour Digit0..Digit9 sans Ctrl/Alt/Méta (AZERTY : avec ou sans Maj), sinon null. */
export function digitFromKey(e: KeyLike): string | null {
	if (e.ctrlKey || e.altKey || e.metaKey) return null;
	const m = /^Digit([0-9])$/.exec(e.code);
	return m ? m[1] : null;
}

export function shortcutFromKey(e: KeyLike, lineIsEmpty: boolean): Shortcut | null {
	const mod = e.ctrlKey || e.metaKey;
	if (e.altKey) return null;
	switch (e.key) {
		case 'Enter':
			if (mod) return 'draft';
			return lineIsEmpty ? 'openLast' : 'save';
		case 'ArrowUp':
			if (mod) return 'levelUp';
			return lineIsEmpty ? 'recall' : null;
		case 'ArrowDown':
			return mod ? 'levelDown' : null;
		case 'Escape':
			return 'clear';
		case '?':
			return mod ? null : 'help';
	}
	if (mod && e.key.toLowerCase() === 'd') return 'duplicate';
	return null;
}
