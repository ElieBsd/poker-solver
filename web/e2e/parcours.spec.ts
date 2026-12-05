import { expect, test, type Page } from '@playwright/test';

/** Espace fine insécable des milliers (U+202F). */
const NNBSP = '\u202f';

type NewSession = { name: string; players: string; stack: string; levels: string };

/** Remplit le formulaire « Nouvelle session » et l'envoie par `Entrée` ; attend la ligne de saisie. */
async function createSession(page: Page, s: NewSession) {
	await page.goto('/');
	await page.getByLabel('Nom', { exact: true }).fill(s.name);
	await page.getByLabel('Joueurs', { exact: true }).fill(s.players);
	await page.getByLabel('Tapis de départ', { exact: true }).fill(s.stack);
	await page.getByLabel('Niveaux', { exact: true }).fill(s.levels);
	await page.keyboard.press('Enter');
	await expect(page).toHaveURL(/\/s\/\d+$/);
	await expect(page.getByLabel('Ligne de saisie')).toBeFocused();
}

test('main B : de la saisie au résultat', async ({ page }) => {
	await createSession(page, { name: 'HU test', players: 'Héros, Marc', stack: '3600', levels: '200/400' });
	const t0 = Date.now();
	await page.keyboard.type('s k9s a');
	await expect(page.getByTestId('hand-row')).toHaveCount(0); // aucun résultat avant validation
	await expect(page.getByTestId('recommended')).toHaveCount(0);
	const tEnter = Date.now();
	await page.keyboard.press('Enter');
	await expect(page.getByTestId('hand-row').first()).toContainText('Tapis');
	const tRow = Date.now();
	expect(tRow - t0).toBeLessThan(3000);
	// Mesure consignée dans etat.md (spec § 12, point 1 : moins d'une seconde) ; lisible dans le
	// rapport HTML ou par `--reporter=json`.
	test.info().annotations.push({ type: 'Entrée → résumé (ms)', description: String(tRow - tEnter) });
	await page.keyboard.press('Enter'); // ligne vide → résultat
	await expect(page).toHaveURL(/\/s\/\d+\/h\/\d+$/);
	await expect(page.getByTestId('recommended')).toHaveText('TAPIS');
	await expect(page.getByTestId('ev-table')).toContainText('+0,56 bb');
	await expect(page.getByTestId('ev-table')).toContainText('−0,50 bb');
	await expect(page.getByTestId('verdict')).toContainText('EV perdue 0,00 bb');
	await expect(page.getByTestId('badge')).toContainText('Approché');
	await expect(page.getByTestId('cell-18')).toHaveClass(/hero/);
	await page.keyboard.press('Escape');
	await expect(page).toHaveURL(/\/s\/\d+$/);
	await expect(page.getByLabel('Ligne de saisie')).toBeFocused();
});

test('main A : forme canonique et tapis finaux', async ({ page }) => {
	// Le formulaire ne donne qu'un tapis de départ commun : ceux de Léa et de Marc (spec § 5.7)
	// sont posés par l'API, pour taper la ligne de 32 caractères de la spec (§ 12, point 2).
	await createSession(page, { name: 'Vendredi', players: 'Héros, Léa, Marc', stack: '6400', levels: '100/200' });
	const id = /\/s\/(\d+)$/.exec(page.url())![1];
	const patched = await page.request.patch(`/api/sessions/${id}`, { data: { stacks: [6400, 4150, 9800] } });
	expect(patched.ok()).toBe(true);
	await page.reload();
	await expect(page.getByTestId('ribbon')).toContainText(`4${NNBSP}150`);
	await expect(page.getByLabel('Ligne de saisie')).toBeFocused();
	const line = 'basjd450fckh7s2dx350c9sxxjc900cg';
	expect(line).toHaveLength(32);
	await page.keyboard.type(line);
	await page.keyboard.press('Enter');
	await expect(page.getByTestId('hand-row').first()).toContainText(
		'b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g'
	);
	await expect(page.getByTestId('ribbon')).toContainText(`8${NNBSP}200`);
	await expect(page.getByTestId('ribbon')).toContainText(`4${NNBSP}050`);
	await expect(page.getByTestId('ribbon')).toContainText(`8${NNBSP}100`);
	await expect(page.getByTestId('hand-row').first()).toContainText('Pas de référence');
});

test('élimination, tête-à-tête, puis correction d’une main plus ancienne', async ({ page }) => {
	await createSession(page, { name: 'Élimination', players: 'Héros, Léa, Marc', stack: '5000', levels: '200/400' });
	const ribbon = page.getByTestId('ribbon');
	const field = page.getByLabel('Ligne de saisie');
	// Héros au bouton fait tapis, Léa paie et perd : la session continue à 2.
	await page.keyboard.type('b asks a c f ad kd 2c 3h 4s g');
	await page.keyboard.press('Enter');
	await expect(ribbon).toContainText('2 joueurs');
	await expect(ribbon).not.toContainText('Léa');
	await expect(ribbon).toContainText(`10${NNBSP}400`);
	// Main suivante en tête-à-tête, analysée (tapis effectif 11,5 bb).
	await page.keyboard.type('g k9s a c');
	await page.keyboard.press('Enter');
	await expect(page.getByTestId('hand-row')).toHaveCount(2);
	await expect(page.getByTestId('hand-row').first()).toContainText('Approché');
	// ↑ rappelle la main 2, ↑ encore la main 1 (à 3 joueurs), corrigée puis enregistrée.
	await page.keyboard.press('ArrowUp');
	await expect(page.getByText('Modification de la main 2')).toBeVisible();
	await page.keyboard.press('ArrowUp');
	await expect(page.getByText('Modification de la main 1')).toBeVisible();
	await expect(field).toHaveValue('b asks a c f ad kd 2c 3h 4s g');
	await page.keyboard.press('End');
	await page.keyboard.press('Backspace');
	await page.keyboard.type('p');
	await expect(page.getByText('Contexte de session invalide')).toHaveCount(0);
	await page.keyboard.press('Enter');
	await expect(field).toHaveValue('');
	await expect(page.getByTestId('hand-row').nth(1)).toContainText('4s p');
	// Pas la dernière main : l'état de session ne bouge pas (spec § 8).
	await expect(ribbon).toContainText('2 joueurs');
});
