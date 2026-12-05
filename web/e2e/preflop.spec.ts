// Mains de référence du jalon 1.2 (spec § 14.4, lignes de la tâche 9) contre la bibliothèque des
// bouts en bout (`library-setup.ts` : 5, 9, 13, 14, 20, 30 et 40 bb, abstraction triviale). Les
// solutions sont grossières : on contrôle la qualité, la structure des nœuds, la traduction, les
// textes et le délai d'affichage, pas les fréquences.
import { expect, test, type Page } from '@playwright/test';
import { createSession } from './session';

const HU = 'Héros, Marc';
const THREE = 'Héros, Léa, Marc';
const TREE = '≈ Approché (arbre préflop)';
const MODEL = 'Approché (modèle tapis/passe)';
/** Délai maximal entre `Entrée` et l'affichage (spec § 14.4). */
const MAX_MS = 1000;

/** EV affichée : « +1,52 bb », « −0,50 bb » ou « 0,00 bb ». */
const EV = /^([+−]\d+,\d\d|0,00) bb$/;

/**
 * Saisit `line` au clavier dans une session neuve au niveau 200/400, l'enregistre par `Entrée`
 * (résumé dans la liste), puis ouvre le résultat par `Entrée` sur la ligne vide. Chaque délai est
 * mesuré depuis l'appui sur `Entrée`, annoté et borné à une seconde.
 */
async function playHand(page: Page, players: string, stack: number, line: string, summary: string) {
	await createSession(page, { name: line, players, stack: String(stack), levels: '200/400' });
	await page.keyboard.type(line);
	let t = Date.now();
	await page.keyboard.press('Enter');
	await expect(page.getByTestId('hand-row')).toHaveCount(1);
	await expect(page.getByTestId('hand-row')).toContainText(summary);
	const saved = Date.now() - t;
	t = Date.now();
	await page.keyboard.press('Enter');
	await expect(page).toHaveURL(/\/s\/\d+\/h\/\d+$/);
	await expect(page.getByTestId('badge')).toBeVisible();
	const shown = Date.now() - t;
	const info = test.info();
	info.annotations.push({ type: 'Entrée → résumé (ms)', description: String(saved) });
	info.annotations.push({ type: 'Entrée → résultat (ms)', description: String(shown) });
	expect(saved, 'Entrée → résumé').toBeLessThan(MAX_MS);
	expect(shown, 'Entrée → résultat').toBeLessThan(MAX_MS);
}

/** En-têtes du tableau des EV (une colonne par action du nœud) et leurs EV. */
async function evColumns(page: Page) {
	const table = page.getByTestId('ev-table');
	const heads = await table.locator('thead th').allTextContents();
	const evs = await table.locator('tbody tr').first().locator('td').allTextContents();
	return { heads: heads.slice(1), evs };
}

const tooltip = (page: Page) => page.getByTestId('badge').getAttribute('title');

test('HU 9 bb, main B : arbre préflop, plus de modèle tapis/passe', async ({ page }) => {
	await playHand(page, HU, 3600, 's k9s a', TREE);
	await expect(page.getByTestId('badge')).toHaveText(TREE);
	await expect(page.locator('body')).not.toContainText(MODEL);
	const { heads, evs } = await evColumns(page);
	expect(heads).toEqual(['Passer', 'Limp', 'Relance 2', 'Tapis']);
	expect(heads.length).toBeLessThanOrEqual(5);
	for (const ev of evs) expect(ev).toMatch(EV);
	await expect(page.getByTestId('verdict')).toContainText('Ton coup : tapis');
	await expect(page.locator('.hero-line')).toContainText('tapis effectif 9,0 bb');
	expect(await tooltip(page)).toMatch(/^Arbre préflop complet, postflop simplifié/);
	// Grille de l'arbre : la case du héros (K9s) est marquée.
	await expect(page.getByTestId('cell-18')).toHaveClass(/hero/);
});

test('HU 20 bb, la SB ouvre à 2 bb : SbOpen, EV de chaque action, EV perdue', async ({ page }) => {
	await playHand(page, HU, 8000, 's k9s 800', TREE);
	const { heads, evs } = await evColumns(page);
	expect(heads).toEqual(['Passer', 'Limp', 'Relance 2', 'Relance 3', 'Tapis']);
	expect(evs).toHaveLength(5);
	for (const ev of evs) expect(ev).toMatch(EV);
	await expect(page.getByTestId('verdict')).toHaveText(/^Ton coup : relance à 2 bb · (✓ Meilleur coup · )?EV perdue \d+,\d\d bb$/);
	await expect(page.getByTestId('recommended')).toHaveText(/^(PASSER|LIMP|RELANCER À [23] BB|TAPIS)/);
});

test('HU 30 bb, héros BB face à un limp : BbVsLimp', async ({ page }) => {
	await playHand(page, HU, 12000, 'g aqo c 1400', TREE);
	await expect(page.locator('.hero-line')).toContainText('Héros (BB)');
	await expect(page.locator('.hero-line')).toContainText('SB : limp');
	const { heads } = await evColumns(page);
	expect(heads).toEqual(['Check', 'Relance 3,5', 'Tapis']);
	await expect(page.getByTestId('verdict')).toContainText('Ton coup : relance à 3,5 bb');
});

test('HU 40 bb, la SB ouvre à 2,5 bb : traduction entre 2 et 3 bb, infobulle', async ({ page }) => {
	await playHand(page, HU, 16000, 'g ajo 1000 c', TREE);
	await expect(page.locator('.hero-line')).toContainText('SB : relance à 2,5 bb');
	expect(await tooltip(page)).toContain("Relance de 2,5 bb rapprochée des tailles 2 et 3 bb de l'arbre.");
	const { heads } = await evColumns(page);
	expect(heads).toEqual(['Passer', 'Payer', 'Relance 10,5', 'Tapis']);
	await expect(page.getByTestId('verdict')).toContainText('Ton coup : payer');
});

test('HU 13,4 bb : EV interpolées entre 13 et 14 bb', async ({ page }) => {
	await playHand(page, HU, 5360, 's k9s c', TREE);
	await expect(page.locator('.hero-line')).toContainText('tapis effectif 13,4 bb');
	expect(await tooltip(page)).toContain(
		'Tapis effectif entre deux profondeurs calculées (13 et 14 bb) : EV interpolées.'
	);
	await expect(page.getByTestId('verdict')).toContainText('Ton coup : limp');
});

test('3 joueurs, le bouton passe, héros SB : analysée comme un tête-à-tête', async ({ page }) => {
	await playHand(page, THREE, 3600, 's k9s f a', TREE);
	await expect(page.getByTestId('badge')).toHaveText(TREE);
	await expect(page.locator('.hero-line')).toContainText('tapis effectif 9,0 bb');
	const { heads } = await evColumns(page);
	expect(heads).toEqual(['Passer', 'Limp', 'Relance 2', 'Tapis']);
});

test('3 joueurs, le bouton ouvre : pas de référence, analyse prévue en V2', async ({ page }) => {
	await playHand(page, THREE, 8000, 's k9s 800 f', 'Pas de référence');
	await expect(page.getByTestId('reason')).toHaveText(
		'Main à 3 joueurs où le bouton entre dans le coup : analyse prévue en V2.'
	);
	await expect(page.getByTestId('badge')).toHaveText('Pas de référence');
});

test('HU 3 bb, héros BB face à un limp : arbre de 5 bb et sa note', async ({ page }) => {
	await playHand(page, HU, 1200, 'g k9s c x', TREE);
	await expect(page.locator('.hero-line')).toContainText('tapis effectif 3,0 bb');
	expect(await tooltip(page)).toContain('Tapis effectif sous 5 bb : arbre de 5 bb.');
	// À 5 bb, la relance à 3,5 bb dépasse 40 % du tapis (spec § 5.2) : retirée de l'arbre.
	const { heads } = await evColumns(page);
	expect(heads).toEqual(['Check', 'Tapis']);
});

test('page « État » : lien de l’entête, 7 profondeurs calculées, file et annulation', async ({ page }) => {
	await page.goto('/');
	await page.getByRole('link', { name: 'État' }).click();
	await expect(page).toHaveURL(/\/etat$/);
	await expect(page.getByRole('heading', { name: 'Bibliothèque préflop (7 / 46)' })).toBeVisible();
	const depths = page.getByTestId('depth');
	await expect(depths).toHaveCount(46);
	await expect(depths.filter({ hasText: 'calculée' })).toHaveCount(7);
	for (const d of ['5 bb', '9 bb', '13 bb', '14 bb', '20 bb', '30 bb', '40 bb']) {
		await expect(page.getByTitle(`${d} : calculée`)).toBeVisible();
	}
	await expect(page.getByText('solveur pf1 · trivial')).toBeVisible();
	// Les 39 profondeurs manquantes mises en file, puis la première annulée.
	await page.getByRole('button', { name: 'Calculer les profondeurs manquantes' }).click();
	const jobs = page.getByTestId('job');
	await expect(jobs).toHaveCount(39);
	await expect(jobs.filter({ hasText: 'en attente' })).toHaveCount(39);
	await expect(jobs.first()).toContainText('6 bb');
	await jobs.first().getByRole('button', { name: 'Annuler' }).click();
	await expect(jobs.filter({ hasText: 'en attente' })).toHaveCount(38);
	await expect(jobs.filter({ hasText: 'annulé' })).toHaveCount(1);
	await page.getByRole('button', { name: 'Ré-analyser toutes les mains' }).click();
	await expect(page.getByRole('status')).toHaveText('Ré-analyse demandée.');
});
