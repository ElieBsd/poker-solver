// Parcours de l'interface « table » (spec interface table § 8.3, points 1, 2 et 4) sur la main A
// (spec 1.1 § 5.7). La non-régression au clavier (point 3) est `parcours.spec.ts`, inchangé.
import { expect, test, type Page } from '@playwright/test';
import { createSessionA, NNBSP } from './helpers';

/** Ligne de la main A tapée d'un trait (32 caractères). */
const LINE_A = 'basjd450fckh7s2dx350c9sxxjc900cg';

const card = (page: Page, name: string) => page.getByRole('gridcell', { name, exact: true });
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });

/** Clique les cartes nommées, dans l'ordre (« As de pique »…). */
async function clickCards(page: Page, ...names: string[]) {
	for (const name of names) await card(page, name).click();
}

/** Clique les boutons nommés, dans l'ordre (nom accessible exact, sans le raccourci). */
async function clickButtons(page: Page, ...names: string[]) {
	for (const name of names) await button(page, name).click();
}

test('main entièrement à la souris', async ({ page }) => {
	await createSessionA(page);
	// Plus aucun appui clavier à partir d'ici.
	await clickCards(page, 'As de pique', 'Valet de carreau');
	await clickButtons(page, '2,5 bb · 500', 'Passer', 'Payer 300');
	await clickCards(page, 'Roi de cœur', 'Sept de pique', 'Deux de carreau');
	await clickButtons(page, 'Check', `50${NNBSP}% · 550`, 'Payer 550');
	await clickCards(page, 'Neuf de pique');
	await clickButtons(page, 'Check', 'Check');
	await clickCards(page, 'Valet de trèfle');
	await clickButtons(page, `75${NNBSP}% · 1${NNBSP}650`, `Payer 1${NNBSP}650`, 'Gagné', 'Valider');
	await expect(page.getByTestId('hand-row').first()).toContainText(
		'b AsJd 500 f c / Kh7s2d x 550 c / 9s x x / Jc 1650 c g'
	);
});

test('saisie mêlée', async ({ page }) => {
	await createSessionA(page);
	await page.keyboard.type('basjd450fc');
	await clickCards(page, 'Roi de cœur', 'Sept de pique', 'Deux de carreau');
	await page.keyboard.type('x350c');
	await clickCards(page, 'Neuf de pique');
	await page.keyboard.type('xx');
	await clickCards(page, 'Valet de trèfle');
	// Mise de Marc à la river par le champ « autre montant ».
	await page.getByPlaceholder('autre montant').click();
	await page.keyboard.type('900');
	await page.keyboard.press('Enter');
	await clickButtons(page, 'Payer 900', 'Gagné');
	await expect(page.getByLabel('Ligne de saisie')).toBeFocused();
	await page.keyboard.press('Enter');
	await expect(page.getByTestId('hand-row').first()).toContainText(
		'b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g'
	);
	// Tapis finaux de la main A (spec 1.1 § 5.7).
	const ribbon = page.getByTestId('ribbon');
	await expect(ribbon).toContainText(`8${NNBSP}200`);
	await expect(ribbon).toContainText(`4${NNBSP}050`);
	await expect(ribbon).toContainText(`8${NNBSP}100`);
});

declare global {
	interface Window {
		__frameMs: number[];
	}
}

test('coût par frappe', async ({ page }) => {
	await createSessionA(page);
	// Durée entre chaque `keydown` (capture, avant tout gestionnaire de la page) et le rendu
	// suivant : le rappel de `requestAnimationFrame` passe après la mise à jour de Svelte et juste
	// avant que le navigateur peigne l'image.
	await page.evaluate(() => {
		window.__frameMs = [];
		window.addEventListener(
			'keydown',
			() => {
				const t0 = performance.now();
				requestAnimationFrame(() => window.__frameMs.push(performance.now() - t0));
			},
			{ capture: true }
		);
	});
	await page.keyboard.type(LINE_A);
	await expect.poll(() => page.evaluate(() => window.__frameMs.length)).toBe(LINE_A.length);
	const ms = await page.evaluate(() => window.__frameMs);
	expect(ms).toHaveLength(32);
	const sorted = [...ms].sort((a, b) => a - b);
	// 95e centile par rang le plus proche : 31e mesure sur 32.
	const p95 = sorted[Math.ceil(0.95 * sorted.length) - 1];
	// Cible (spec § 8.3, point 4) : moins de 16 ms, consignée dans etat.md, sans assertion ici.
	test.info().annotations.push({ type: 'Frappe → rendu p95 (ms)', description: p95.toFixed(1) });
});
