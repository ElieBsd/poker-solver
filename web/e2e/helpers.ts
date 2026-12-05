import { expect, type Page } from '@playwright/test';
import { createSession } from './session';

// `createSession` reste dans `session.ts` (importé par `parcours.spec.ts`, qu'on ne modifie pas) :
// réexporté ici pour que les parcours de la table n'aient qu'un module d'aides.
export { createSession };

/** Espace fine insécable (U+202F) : milliers et avant `%` dans les nombres affichés. */
export const NNBSP = ' ';

/**
 * Session de la main A (spec 1.1 § 5.7) : « Héros, Léa, Marc » au niveau 100/200, tapis 6 400,
 * 4 150 et 9 800. Le formulaire ne donne qu'un tapis de départ commun : ceux de Léa et de Marc
 * sont posés par l'API, puis la page est rechargée (comme le test « main A » de `parcours.spec.ts`).
 */
export async function createSessionA(page: Page) {
	await createSession(page, { name: 'Main A', players: 'Héros, Léa, Marc', stack: '6400', levels: '100/200' });
	const id = /\/s\/(\d+)$/.exec(page.url())![1];
	const patched = await page.request.patch(`/api/sessions/${id}`, { data: { stacks: [6400, 4150, 9800] } });
	expect(patched.ok()).toBe(true);
	await page.reload();
	await expect(page.getByTestId('ribbon')).toContainText(`4${NNBSP}150`);
	await expect(page.getByLabel('Ligne de saisie')).toBeFocused();
}
