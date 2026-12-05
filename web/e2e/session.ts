import { expect, type Page } from '@playwright/test';

export type NewSession = { name: string; players: string; stack: string; levels: string };

/** Remplit le formulaire « Nouvelle session » et l'envoie par `Entrée` ; attend la ligne de saisie. */
export async function createSession(page: Page, s: NewSession) {
	await page.goto('/');
	await page.getByLabel('Nom', { exact: true }).fill(s.name);
	await page.getByLabel('Joueurs', { exact: true }).fill(s.players);
	await page.getByLabel('Tapis de départ', { exact: true }).fill(s.stack);
	await page.getByLabel('Niveaux', { exact: true }).fill(s.levels);
	await page.keyboard.press('Enter');
	await expect(page).toHaveURL(/\/s\/\d+$/);
	await expect(page.getByLabel('Ligne de saisie')).toBeFocused();
}
