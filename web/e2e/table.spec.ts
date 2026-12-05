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
		/** Mesures prises seulement quand vrai (pas pendant l'`Échap` entre deux tours). */
		__keyRec: boolean;
		/** `keydown` → rappel de `requestAnimationFrame` (méthode de la spec § 8.3 point 4). */
		__frameMs: number[];
		/** Par frappe : durée cumulée des écouteurs de ses événements (ms). */
		__work: number[];
	}
}

/** Tours de la ligne A (vidée par `Échap` entre deux) : 96 frappes, le p95 n'est plus le 2e maximum. */
const ROUNDS = 3;

/** 95e centile par rang le plus proche (`ceil(0,95 × n)`-ième valeur triée). */
function p95(values: number[]) {
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.ceil(0.95 * sorted.length) - 1];
}

test('coût par frappe', async ({ page }) => {
	await createSessionA(page);
	await page.evaluate(() => {
		window.__keyRec = false;
		window.__frameMs = [];
		window.__work = [];
		window.addEventListener(
			'keydown',
			() => {
				if (!window.__keyRec) return;
				window.__work.push(0);
				const t0 = performance.now();
				// Méthode de la spec : le rappel passe après la mise à jour, mais avant le style, la
				// mise en page et la peinture de l'image ; il attend aussi le début de l'image
				// suivante (jusqu'à 16,7 ms à 60 Hz), même sans aucun travail.
				requestAnimationFrame(() => window.__frameMs.push(performance.now() - t0));
			},
			{ capture: true }
		);
		// Travail de la page : pour chaque événement de la frappe, de son premier écouteur (capture
		// sur `window`) à la fin de son dernier (remontée jusqu'à `window`, ajouté après ceux de la
		// page ; aucun `stopPropagation` dans le front), mise à jour de Svelte comprise (microtâche
		// passée avant la nôtre). Les attentes entre les tâches d'une même frappe et le rendu ne
		// sont pas comptés. Un message ou un `setTimeout` ne convient pas : sous une rafale de
		// frappes, Chromium fait passer les entrées avant eux (p95 de 30 à 65 ms mesuré ainsi).
		let start = 0;
		for (const type of ['keydown', 'keypress', 'beforeinput', 'input', 'keyup']) {
			window.addEventListener(type, () => (start = performance.now()), { capture: true });
			window.addEventListener(type, () => {
				if (!window.__keyRec || window.__work.length === 0) return;
				const from = start;
				const i = window.__work.length - 1;
				queueMicrotask(() => (window.__work[i] += performance.now() - from));
			});
		}
	});
	const field = page.getByLabel('Ligne de saisie');
	for (let round = 1; round <= ROUNDS; round++) {
		await page.evaluate(() => (window.__keyRec = true));
		await page.keyboard.type(LINE_A);
		const n = round * LINE_A.length;
		await expect.poll(() => page.evaluate(() => window.__frameMs.length)).toBe(n);
		await page.evaluate(() => (window.__keyRec = false));
		await page.keyboard.press('Escape');
		await expect(field).toHaveValue('');
	}
	const frame = await page.evaluate(() => window.__frameMs);
	const work = await page.evaluate(() => window.__work);
	expect(frame).toHaveLength(96);
	expect(work).toHaveLength(96);
	const frameP95 = p95(frame);
	const workP95 = p95(work);
	const info = test.info();
	info.annotations.push({ type: 'Frappe → rendu p95 (ms)', description: frameP95.toFixed(1) });
	info.annotations.push({ type: 'Frappe → travail p95 (ms)', description: workP95.toFixed(1) });
	// La cible de 16 ms (spec § 5.5, § 8.3 point 4 : la mise à jour tient dans l'image suivante) se
	// juge sur le travail : la méthode `requestAnimationFrame` a un plancher d'environ 15,5 ms au
	// p95 à 60 Hz sans aucun travail (decisions.md, 2026-12-05). Aucune assertion sur celle-là.
	expect(workP95, 'Frappe → travail p95 (ms)').toBeLessThan(16);
});
