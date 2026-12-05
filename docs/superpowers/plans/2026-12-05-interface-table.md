# Interface « table » de saisie : plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ajouter à l'écran de saisie `/s/{id}` une table de poker dessinée (rendu du résultat de `parse_line`), un sélecteur de cartes et une barre d'actions qui n'écrivent que du texte de notation dans la ligne, puis une table compacte en lecture seule sur l'écran de résultat.

**Architecture:** La ligne reste l'unique source de vérité. La page analyse la ligne une fois par frappe (`parseOrError`) et passe le résultat à `HandLine`, à la table (`tableView` → `PokerTable`) et à la zone de commande (`CommandZone` → `CardPicker` / `ActionBar`). Toute la logique est en fonctions pures (`table.ts`, `line.ts`, `presets.ts`) testées sans DOM contre le vrai module wasm ; les montants proposés sont calculés par `parse_line` (ligne + jeton), jamais recalculés en TypeScript. Aucun changement du moteur, du serveur ni des types `ts-rs`.

**Tech Stack:** SvelteKit 3 / Svelte 5 (runes), TypeScript 6, Vitest + jsdom + Testing Library, Playwright, module wasm `engine-pkg` (`parse_line`).

**Spec:** `docs/superpowers/specs/2026-12-05-interface-table-design.md` (fait foi ; maquette statique `docs/maquettes/2026-12-05-table.html` pour l'allure). Lire aussi `CLAUDE.md`, `docs/contexte/architecture.md` (sections Front, Écran de saisie, Écran de résultat) et `docs/contexte/pieges.md`.

## Global Constraints

- Préalable : la tâche 15 du jalon 1.2 (commit « feat(web): result screen for full preflop trees », `ece3d02` dans son arbre de travail) est sur `main` avant la tâche 1 (`git log --oneline | grep 'result screen for full preflop trees'`). Les tâches 2 et 3 relisent `web/src/routes/s/[id]/+page.svelte` et `web/src/lib/types/` juste avant de commencer (spec § 9.1) : les tâches 14 à 16 du jalon peuvent les avoir touchés.
- Imports par l'alias `#lib/…` avec extension (`#lib/table.ts`) ; pas de `svelte.config.js`, pas de `$lib` (pièges SvelteKit 3).
- Textes visibles en français, mot pour mot depuis la spec ; identifiants en anglais.
- Nombres au format français par `format.ts` seulement : `fmtChips` (U+202F des milliers), `fmtBb`, `fmtBbFixed`, `fmtDecimal`, `fmtPct` (U+202F avant `%`), U+2212 pour le moins. La spec écrit « 1 442 », « 33 % » avec des espaces ordinaires : le code et les tests utilisent U+202F (`'1 442'`, `'33 %'`). Les messages du moteur (« Relance sous le minimum (1 200) : acceptée ») contiennent déjà U+202F.
- Aucun appel au serveur depuis la table, le sélecteur ou la barre : tout vient de `parseLine` (wasm déjà chargé).
- Les règles de jeu ne sont jamais refaites en TypeScript : ce qui est permis vient de `expect.Action.legal` (la tâche 14 du jalon rend une relance illégale à 3 quand le seul adversaire qui peut encore agir ne peut pas dépasser la mise : `max_raise_to` vaut alors `null`) ; les montants viennent de `record` après analyse de `ligne + jeton`.
- Aucun conseil avant validation : aucun bouton ni montant mis en avant, aucune couleur d'action sur la barre (spec § 1 anti-objectifs, § 7).
- Le clavier ne ralentit jamais : pas de focus volé à la ligne, pas de modale, pas d'animation au-delà de 120 ms de survol/focus, coupée par `prefers-reduced-motion`.
- Bureau seulement : largeur minimale 1 280 px, défilement horizontal en dessous.
- Vérifications (depuis la racine, une fois par session et après tout changement Rust : `scripts/build-wasm.sh`), puis depuis `web/` : `npm test`, `npm run check` ; tâche 4 : `npm run build && npm run e2e`.
- Chaque tâche met à jour, dans le même commit que le code, `docs/contexte/etat.md` (section « Lot interface table : avancement », créée par la tâche 1 : fait / vérifié et comment / reste), `decisions.md` (écarts datés avec raison), `architecture.md` (section « Écran de saisie », ou « Écran de résultat » pour la tâche 5), `pieges.md` (pièges rencontrés). Commit `feat(web): …`, stagé par chemins explicites, jamais `git add -A`, jamais `prompt-fable-solveur-poker.md`.

## Review Focus

1. Main rappelée par `↑` (mode modification) : la table, le sélecteur et les montants doivent utiliser le contexte de la main rappelée (`editing.ctx`), pas celui de la session. Test : tâche 2, `a recalled hand is drawn with its own context`.
2. « Valider » cliqué deux fois de suite : une seule main enregistrée (même verrou que `Entrée`). Test : tâche 3, `Valider saves like Enter, once`.
3. Champ « autre montant » : le gestionnaire de focus permanent de la page (`svelte:window onclick`) ne doit pas lui reprendre le focus. Test : tâche 3, `the other-amount field keeps the focus`.
4. Session terminée ou contexte invalide (un seul joueur) : la table et la zone de commande ne doivent pas lever d'exception (`tableView` rend `null`). Test : tâche 1, `invalid context gives no table`.
5. Relance impossible (`max_raise_to === null`, cas élargi par la tâche 14 du jalon) : ni groupe « Relancer à », ni « Tapis ». Test : tâche 3, `no raise possible: no Tapis and no raise group`.

---

### Task 1: Logique pure (vue de table, édition de la ligne, montants prédéfinis)

**Files:**
- Create: `web/src/lib/table.ts`, `web/src/lib/table.test.ts`
- Create: `web/src/lib/presets.ts`, `web/src/lib/presets.test.ts`
- Modify: `web/src/lib/line.ts`, `web/src/lib/line.test.ts`
- Modify: `web/src/lib/engine.ts` (ajout de `parseOrError`)
- Modify: `web/src/lib/describe.ts`, `web/src/lib/describe.test.ts` (ajout de `speakerTitle`)
- Modify: `docs/contexte/etat.md`, `decisions.md`, `architecture.md`, `pieges.md`

**Interfaces:**
- Consumes: `parseLine(ctx, line): ParseResult` (`engine.ts`), `STREET_LABEL`, `positionLabel`, `guideText` (`describe.ts`), types générés `ParseResult`, `HandRecord`, `Expect`, `Legal`, `Diagnostic`, `SessionCtx`.
- Produces (utilisés par les tâches 2, 3, 5) :

```ts
// engine.ts
export function parseOrError(ctx: SessionCtx, line: string): { result: ParseResult | null; error: string };
// error = message de l'exception de parseLine (module non chargé, contexte illisible), sinon ''.

// describe.ts
export function speakerTitle(seat: number, ctx: SessionCtx, record: HandRecord | null): string;
// « À Léa de parler » ; guideText(Action) devient `${speakerTitle(…)} : ${parts}` (texte inchangé).

// table.ts
export type Slot = 'bottom' | 'top' | 'top-left' | 'top-right';
export type LastAction = 'Passe' | 'Check' | 'Paie' | 'Mise' | 'Relance' | 'Tapis';
export type TableCard = { card: string; assumed: boolean; pending: boolean };   // card « Kh »
export type TableSeat = {
	seat: number; slot: Slot; name: string; position: 'BTN' | 'SB' | 'BB';
	stack: number;               // tapis restant (final_stacks au stade 'done')
	bet: number;                 // engagé sur la street courante, 0 = rien devant le siège
	lastAction: LastAction | null;
	folded: boolean; allIn: boolean; toAct: boolean; hero: boolean; dealer: boolean;
	cards: (TableCard | null)[] | 'backs' | null; // héros : 2 emplacements (null = en creux) ;
	                                               // adversaire : cartes montrées, 'backs', null si couché
	outcome: 'Gagné' | 'Perdu' | 'Égalité' | null; // héros au stade 'done' seulement
};
export type TableView = {
	seats: TableSeat[];          // indexé par siège
	bb: number;
	stage: 'cards' | 'action' | 'board' | 'showdown' | 'done';
	streetLabel: string;         // STREET_LABEL ; street attendue au stade 'board'
	board: (TableCard | null)[]; // toujours 5
	boardTarget: number;         // nombre de cartes du board après la street attendue (3, 4, 5), sinon board connu
	pot: number | null;          // pot central ; null au préflop tant que la street est ouverte
	total: number;               // pot + mises de la street
	pots: number[];              // [principal, annexe…] s'il y en a plus d'un, sinon []
	centre: 'Abattage' | 'Main terminée' | null;
	beforeError: boolean;
	pending: string[];           // cartes en cours, dans l'ordre de la ligne
	used: string[];              // cartes utilisées pour le sélecteur (§ 4.2)
	assumed: string[];           // cartes aux couleurs supposées
};
export function tableView(ctx: SessionCtx, line: string, result: ParseResult | null): TableView | null;
export function pendingCards(line: string, expect: Expect): string[];
export function assumedSuits(canonical: string): { hero: boolean; flop: boolean };
export function sidePots(contributions: number[], live: boolean[]): number[];
export type PickState = 'available' | 'used' | 'pending' | 'assumed';
export function pickState(view: TableView | null, card: string): PickState;
export function heroPosition(canonical: string, ctx: SessionCtx): 'BTN' | 'SB' | 'BB';
export const PICKER_RANKS: string;                 // 'AKQJT98765432'
export const PICKER_SUITS: { suit: 's' | 'h' | 'd' | 'c'; symbol: string; row: string }[];
// [{s,'♠','Piques'}, {h,'♥','Cœurs'}, {d,'♦','Carreaux'}, {c,'♣','Trèfles'}]
export function cardName(card: string): string;    // 'As' → « As de pique », 'Th' → « Dix de cœur »

// line.ts
export type Glue = 'word' | 'attach' | 'street' | 'show';
export function appendToken(line: string, token: string, glue?: Glue): string; // défaut 'word'
export function cardGlue(line: string, expect: Expect): Glue;
export function dropLastToken(ctx: SessionCtx, line: string): string;
export function setHeadLetter(line: string, letter: 'b' | 's' | 'g'): string;

// presets.ts
export type Preset = { label: string; amount: number; text: string }; // text = `${label} · ${fmtChips(amount)}`
export function presets(ctx: SessionCtx, line: string, result: ParseResult): Preset[];
export type AmountPreview = { amount: number | null; detail: string; messages: Diagnostic[]; blocked: boolean };
export function previewAmount(ctx: SessionCtx, line: string, result: ParseResult, size: string): AmountPreview;
```

Règles que les signatures ne fixent pas (à appliquer telles quelles) :

- **`tableView`** : `null` si `result` est `null` ou si `ctx.players.length` n'est pas 2 ou 3. Si `result.diagnostics` contient une erreur, la vue se construit sur `prefix = Array.from(line).slice(0, d.start).join('')` (`d` = première erreur) et `parseLine(ctx, prefix)`, avec `beforeError: true` ; si le préfixe est encore en erreur, vue « contexte » ci-dessous. Sans `record` (cartes du héros pas saisies) : vue « contexte » (joueurs, `ctx.stacks`, bouton `ctx.default_button`, blindes du niveau `ctx.levels[ctx.level_index]` plafonnées au tapis ; à 3 joueurs SB = bouton + 1, BB = bouton + 2 ; à 2, SB = bouton), stade `'cards'`. Avec `record` : `start_stacks`, `button`, `sb`, `bb` du record.
- Actions `implicit` jamais prises en compte. Engagé d'un siège sur une street = `to` de sa dernière action ; au préflop, sa blinde tant qu'il n'a pas agi. `lastAction` : `Fold` → « Passe » (gardée jusqu'à la fin de la main), `Check`, `Call` → « Paie », `AllIn` → « Tapis », `RaiseTo` → « Mise » si la mise courante était 0 avant l'action, sinon « Relance » ; effacée au changement de street et quand la street courante est close.
- **Street close** (stade `'board'`, `'showdown'`, `'done'`, ou street antérieure du record) : la part de la plus forte mise au-delà de la deuxième plus forte (tous sièges confondus) revient à son auteur ; les mises sont ramassées : `bet` 0 partout, `pot` = somme des contributions après remboursement (décision § 9.1). Street ouverte : `pot = pot_before` de la street courante (null au préflop), `total = pot_before + Σ bets`.
- **`sidePots`** : paliers = contributions distinctes des sièges vivants, triées ; pot du palier = Σ sur tous les sièges de `clamp(c − palier précédent, 0, palier − palier précédent)` ; un palier où un seul siège vivant a contribué est exclu (mise non payée). `pots` de la vue = résultat s'il a plus d'un élément, sinon `[]`.
- **Stades** : `HeroCards` → `'cards'` ; `Action` → `'action'` (seul `seat` a `toAct`) ; `Board` → `'board'`, `streetLabel` = street attendue, `boardTarget` = 3, 4 ou 5 ; `Outcome` → `'showdown'`, `centre: 'Abattage'` ; `Done` → `'done'`, `centre: 'Main terminée'`, `stack = final_stacks[seat]` si connu, `outcome` du héros si tapé. Adversaires : `villain_cards` face visible, sinon `'backs'` s'ils sont dans le coup.
- **`pendingCards`** : lit la fin de la ligne en sautant les séparateurs (espace, `/`), cartes `[2-9tjqka][shdc]` insensibles à la casse, normalisées rang majuscule + couleur minuscule (`Th`). `Board{street, missing}` : les `(street === 'Flop' ? 3 : 1) − missing` dernières cartes ; `HeroCards` : la dernière carte si la ligne finit par une carte, sinon `[]` ; `Outcome` : la carte qui suit un `v` final (`… v qh` → `['Qh']`), sinon `[]` ; autres attentes : `[]`.
- **`assumedSuits(canonical)`** : `hero` si le jeton du héros (premier jeton après les entêtes `b|s|g`, `m…`, `v…`, `n…`) est une classe (`K9s`, `AJo`, `99`) ; `flop` si le segment après le premier ` / ` commence par `[2-9TJQKA]{3}[rm]`.
- **`used`** = cartes du héros non supposées, board non supposé, cartes montrées, cartes en cours. **`pickState`** : `'pending'` si dans `pending`, `'used'` si dans `used`, `'assumed'` si dans `assumed`, sinon `'available'` ; vue `null` → `'available'`.
- **`heroPosition`** : première lettre de `canonical` (3 joueurs : `b` BTN, `s` SB, `g` BB ; 2 joueurs : `s` SB, `g` BB) ; `canonical` vide → position du héros d'après `ctx.default_button`.
- **`appendToken`** : `'word'` : rien avant si la ligne est vide ou finit par un séparateur, sinon une espace ; `'attach'` : collé ; `'street'` : séparateurs finaux retirés puis ` / ` ; `'show'` : séparateurs finaux retirés puis ` v `.
- **`cardGlue`** : `HeroCards` → `'attach'` si `pendingCards` en rend une, sinon `'word'` ; `Board` → `'street'` si `missing` vaut 3 (flop) ou 1 (turn, river) sans carte en cours, sinon `'attach'` ; `Outcome` → `'attach'` si une carte adverse est en cours, `'word'` si la ligne finit par `v` (séparateurs compris), sinon `'show'`.
- **`dropLastToken`** (spec § 5.4) : si la ligne finit par `[2-9tjqka][shdc]` (casse ignorée) et que `parseLine(ctx, ligne sans ces deux caractères).expect` est `HeroCards`, `Board` ou `Outcome`, retirer ces deux caractères ; sinon si elle finit par un montant `/(?:p\d*|\d+(?:[.,]\d+)?[kb]?)$/i`, le retirer ; sinon un caractère ; puis retirer les séparateurs finaux.
- **`setHeadLetter`** : si le premier caractère non séparateur est `b`, `s` ou `g`, le remplacer ; sinon insérer la lettre en tête, suivie d'une espace si la ligne n'est pas vide.
- **`presets`** : `[]` si `result.expect` n'est pas `Action` ou si `max_raise_to === null`. Mise courante = plus grand `to` non implicite de la dernière street du record (au préflop, au moins `record.bb`). Jetons : préflop avec mise courante ≤ `bb` → « Min » (`String(min_raise_to)`), « 2 bb » `2b`, « 2,5 bb » `2,5b`, « 3 bb » `3b`, « 3,5 bb » `3,5b` (libellés `fmtBb`) ; préflop face à une relance → « Min », « ×2,5 », « ×3 », « ×3,5 » (libellé `×${fmtDecimal(m)}`, jeton `String(Math.round(m × mise courante))`) ; postflop → « Min », « 33 % » `p33`, « 50 % » `p50`, « 75 % » `p75`, « Pot » `p` (libellés `fmtPct`). Montant = `to` de la dernière action non implicite du record de `parseLine(ctx, appendToken(line, jeton))`, retenu seulement si cette action est un `RaiseTo` ou `AllIn` du siège qui doit parler et si `min_raise_to ≤ to < max_raise_to` ; doublons de montant retirés (le premier reste). Ligne en erreur : aucune analyse ne rend de record, donc aucun préréglage.
- **`previewAmount`** : même analyse avec `size.trim()` comme jeton (même condition `RaiseTo`/`AllIn` du siège qui parle, mais sans le filtre `min_raise_to ≤ to < max_raise_to` : une relance sous le minimum ou un tapis s'affichent) ; `messages` = diagnostics de l'aperçu dont `start ≥ Array.from(line).length` ; `blocked` = taille vide, montant introuvable, ou un message `Error` ; `detail` = `= ${fmtChips(to)} · ${fmtBb(to / bb)} · ${fmtPct((to − mise courante) / (expect.pot + (legal.call ?? 0)))} du pot` (pourcentage de la relecture), `''` si `amount` est `null`.

- [ ] **Step 1: Write the failing tests**

`table.test.ts` (`beforeAll(loadEngine)` ; aide `const view = (line: string, ctx = ctxA) => tableView(ctx, line, parseLine(ctx, line))!` ; `const N = ' '`) :

```ts
test('empty line: blinds posted from the session context', () => {
	const v = view('');
	expect(v.seats.map((s) => s.position)).toEqual(['BTN', 'SB', 'BB']);
	expect(v.seats.map((s) => s.slot)).toEqual(['bottom', 'top-left', 'top-right']);
	expect(v.seats.map((s) => s.bet)).toEqual([0, 100, 200]);
	expect(v.seats.map((s) => s.stack)).toEqual([6400, 4050, 9600]);
	expect(v.seats.filter((s) => s.dealer).map((s) => s.seat)).toEqual([0]);
	expect(v.pot).toBeNull();
	expect(v.total).toBe(300);
	expect(v.seats.some((s) => s.toAct)).toBe(false);
	expect(v.stage).toBe('cards');
	expect(v.seats[0].cards).toEqual([null, null]);
});
test('flop bet: implicit folds are not drawn', () => {
	const v = view('basjd450cckh7s2dx600');
	expect(v.seats.filter((s) => s.toAct).map((s) => s.seat)).toEqual([0]);
	expect(v.seats.map((s) => s.stack)).toEqual([5950, 3700, 8750]);
	expect(v.seats.map((s) => s.bet)).toEqual([0, 0, 600]);
	expect(v.seats.map((s) => s.lastAction)).toEqual([null, 'Check', 'Mise']);
	expect(v.seats.some((s) => s.folded)).toBe(false);
	expect([v.pot, v.total]).toEqual([1350, 1950]);
	expect(v.board.map((c) => c?.card ?? null)).toEqual(['Kh', '7s', '2d', null, null]);
	expect(v.streetLabel).toBe('Flop');
});
test('an error shows the state before the faulty token', () => {
	const v = view('basjd450cckh7s2dx600 x');
	expect(v.beforeError).toBe(true);
	expect({ ...v, beforeError: false }).toEqual(view('basjd450cckh7s2dx600'));
});
test('flop being typed: cards pending, third slot empty, nobody to act', () => {
	const v = view('basjd450cckh7s');
	expect(v.board).toEqual([
		{ card: 'Kh', assumed: false, pending: true },
		{ card: '7s', assumed: false, pending: true },
		null, null, null
	]);
	expect(v.pending).toEqual(['Kh', '7s']);
	expect([v.stage, v.boardTarget, v.pot, v.total]).toEqual(['board', 3, 1350, 1350]);
	expect(v.seats.some((s) => s.toAct)).toBe(false);
});
test('a street that has just closed gathers the bets', () => {           // spec § 9.1
	const v = view('basjd450cc');
	expect(v.seats.map((s) => s.bet)).toEqual([0, 0, 0]);
	expect(v.seats.map((s) => s.lastAction)).toEqual([null, null, null]);
	expect([v.pot, v.total, v.streetLabel]).toEqual([1350, 1350, 'Flop']);
});
test('assumed suits from a class and a short flop', () => {
	const v = view('b ajo 450 c c / K72r');
	expect(v.seats[0].cards).toEqual([
		{ card: 'As', assumed: true, pending: false },
		{ card: 'Jh', assumed: true, pending: false }
	]);
	expect(v.board.slice(0, 3).every((c) => c?.assumed)).toBe(true);
	expect(v.assumed).toEqual(['As', 'Jh', 'Ks', '7h', '2d']);
	expect(v.used).toEqual([]);
});
test('side pots by stack levels', () => {
	const v = view('b asjd a c c');
	expect([v.seats[0].allIn, v.seats[1].allIn, v.seats[2].allIn]).toEqual([true, true, false]);
	expect(v.pots).toEqual([12450, 4500]);
	expect(v.pot).toBe(16950);
});
test('the uncalled part of a bet goes back', () => {
	const v = view('b asjd a c f');
	expect(v.seats[0].stack).toBe(2250);
	expect([v.pot, v.pots]).toEqual([8500, []]);
	expect([v.seats[2].folded, v.seats[2].lastAction, v.seats[2].cards]).toEqual([true, 'Passe', null]);
});
test('showdown: shown cards face up', () => {
	const v = view('b asjd 450 c c / kh7s2d x x x / 9s x x x / jc x x x v qhqd');
	expect([v.stage, v.centre]).toEqual(['showdown', 'Abattage']);
	expect(v.seats[1].cards).toEqual([
		{ card: 'Qh', assumed: false, pending: false },
		{ card: 'Qd', assumed: false, pending: false }
	]);
	expect(v.seats[2].cards).toBe('backs');
	expect(v.used).toEqual(expect.arrayContaining(['As', 'Jd', 'Kh', '7s', '2d', '9s', 'Jc', 'Qh', 'Qd']));
});
test('hand over: final stacks and the hero outcome', () => {
	const v = view('basjd450fckh7s2dx350c9sxxjc900cg');
	expect([v.stage, v.centre]).toEqual(['done', 'Main terminée']);
	expect(v.seats.map((s) => s.stack)).toEqual([8200, 4050, 8100]);
	expect(v.seats[0].outcome).toBe('Gagné');
});
test('heads-up: hero at the bottom, opponent at the top', () => {
	const v = view('', ctxB);
	expect(v.seats.map((s) => [s.slot, s.position, s.bet])).toEqual([['bottom', 'SB', 200], ['top', 'BB', 400]]);
	expect(v.seats[0].dealer).toBe(true);
});
test('hero first card being typed', () => {
	const v = view('b As');
	expect(v.seats[0].cards).toEqual([{ card: 'As', assumed: false, pending: true }, null]);
	expect(v.pending).toEqual(['As']);
});
test('invalid context gives no table', () => {                               // Review Focus 4
	const ctx = { ...ctxB, players: ['Héros'], stacks: [11600] };
	expect(tableView(ctx, '', parseLine(ctx, ''))).toBeNull();
	expect(tableView(ctxA, 'x', null)).toBeNull();
});
```

Plus, dans le même fichier : `pendingCards('basjd450cc/kh 7s', { Board: { street: 'Flop', missing: 1 } })` → `['Kh', '7s']` ; `pendingCards('b td', 'HeroCards')` → `['Td']` ; `pendingCards('b', 'HeroCards')` → `[]` ; `pendingCards('… x x x v qh', 'Outcome')` → `['Qh']` ; `sidePots([6400, 4150, 6400], [true, true, true])` → `[12450, 4500]` ; `sidePots([6400, 4150, 200], [true, true, false])` → `[8500]` ; `assumedSuits('b AJo 450 c c / K72r')` → `{ hero: true, flop: true }`, `assumedSuits('b AsJd 450')` → `{ hero: false, flop: false }`, `assumedSuits('s 99 a')` → `{ hero: true, flop: false }` ; `heroPosition('', ctxA)` → `'BTN'`, `heroPosition('g', ctxA)` → `'BB'`, `heroPosition('s', ctxB)` → `'SB'` ; `pickState(view('basjd450cckh7s'), '7s')` → `'pending'`, `'As'` → `'used'`, `'Qh'` → `'available'` ; `pickState(view('b ajo 450 c c / K72r'), 'Ks')` → `'assumed'` ; `cardName('As')` → `'As de pique'`, `cardName('Kh')` → `'Roi de cœur'`, `cardName('Qd')` → `'Dame de carreau'`, `cardName('Jc')` → `'Valet de trèfle'`, `cardName('Ts')` → `'Dix de pique'`, `cardName('2c')` → `'Deux de trèfle'`.

`line.test.ts` (`describe('appendToken')`, `describe('cardGlue')`, `describe('dropLastToken')` avec `beforeAll(loadEngine)`, `describe('setHeadLetter')`) :

```ts
expect(appendToken('', 'As')).toBe('As');
expect(appendToken('b', 'As')).toBe('b As');
expect(appendToken('b As', 'Jd', 'attach')).toBe('b AsJd');
expect(appendToken('b AsJd 450 c c', 'Kh', 'street')).toBe('b AsJd 450 c c / Kh');
expect(appendToken('basjd450cc ', 'Kh', 'street')).toBe('basjd450cc / Kh');
expect(appendToken('b AsJd 450 c c / Kh', '7s', 'attach')).toBe('b AsJd 450 c c / Kh7s');
expect(appendToken('… c', 'Qh', 'show')).toBe('… c v Qh');
expect(appendToken('… c v Qh', 'Qd', 'attach')).toBe('… c v QhQd');
expect(appendToken('450', '1500')).toBe('450 1500');
expect(appendToken('basjd450cc ', 'x')).toBe('basjd450cc x');

expect(cardGlue('', 'HeroCards')).toBe('word');
expect(cardGlue('b As', 'HeroCards')).toBe('attach');
expect(cardGlue('basjd450cc', { Board: { street: 'Flop', missing: 3 } })).toBe('street');
expect(cardGlue('basjd450cc / Kh', { Board: { street: 'Flop', missing: 2 } })).toBe('attach');
expect(cardGlue('… x x', { Board: { street: 'Turn', missing: 1 } })).toBe('street');
expect(cardGlue('… x x x', 'Outcome')).toBe('show');
expect(cardGlue('… x x x v Qh', 'Outcome')).toBe('attach');

expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s2d')).toBe('b AsJd 450 c c / Kh7s');
expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s2d x 600')).toBe('b AsJd 450 c c / Kh7s2d x');
expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh7s2d x p50')).toBe('b AsJd 450 c c / Kh7s2d x');
expect(dropLastToken(ctxA, 'basjd450cckh7s2dx600 1875c')).toBe('basjd450cckh7s2dx600 1875');
expect(dropLastToken(ctxA, 'b AsJd 450 c c / Kh')).toBe('b AsJd 450 c c');
expect(dropLastToken(ctxA, 'b AsJd 1,2k')).toBe('b AsJd');
expect(dropLastToken(ctxA, 'b AsJd')).toBe('b As');

expect(setHeadLetter('', 'g')).toBe('g');
expect(setHeadLetter('b', 's')).toBe('s');
expect(setHeadLetter('As', 's')).toBe('s As');
expect(setHeadLetter('m5000', 'g')).toBe('g m5000');
```

`presets.test.ts` (`beforeAll(loadEngine)` ; `const texts = (line: string) => presets(ctxA, line, parseLine(ctxA, line)).map((p) => p.text)`) :

```ts
test('preflop, nobody has raised: bb sizes', () =>
	expect(texts('basjd')).toEqual(['Min · 400', '2,5 bb · 500', '3 bb · 600', '3,5 bb · 700']));
test('preflop facing a raise: multiples of the current bet', () =>
	expect(texts('basjd450')).toEqual([`Min · 700`, `×2,5 · 1${N}125`, `×3 · 1${N}350`, `×3,5 · 1${N}575`]));
test('postflop: pot fractions, amounts from the engine', () =>
	expect(texts('basjd450cckh7s2dx600')).toEqual([
		`Min · 1${N}200`, `33${N}% · 1${N}442`, `50${N}% · 1${N}875`, `75${N}% · 2${N}513`, `Pot · 3${N}150`
	]));
test('amounts at or above the all-in are not offered', () =>
	expect(texts('basjd450cckh7s2dx600 1875')).toEqual([`Min · 3${N}150`]));
test('no preset when no action is expected or on a line with an error', () => {
	expect(texts('basjd450cc')).toEqual([]);
	expect(texts('basjd450cckh7s2dx600 x')).toEqual([]);
});
test('other amount: preview, engine messages, blocking errors', () => {
	const line = 'basjd450cckh7s2dx600';
	const r = parseLine(ctxA, line);
	expect(previewAmount(ctxA, line, r, '1250')).toEqual({
		amount: 1250, detail: `= 1${N}250 · 6,25 bb · 25${N}% du pot`, messages: [], blocked: false
	});
	expect(previewAmount(ctxA, line, r, '1,2k').amount).toBe(1200);
	expect(previewAmount(ctxA, line, r, '6b').amount).toBe(1200);
	const low = previewAmount(ctxA, line, r, '500');
	expect([low.blocked, low.messages.map((d) => d.message)]).toEqual([true, ['La relance doit dépasser 600']]);
	const under = previewAmount(ctxA, line, r, '1000');
	expect([under.amount, under.blocked, under.messages[0].message])
		.toEqual([1000, false, `Relance sous le minimum (1${N}200) : acceptée`]);
	expect(previewAmount(ctxA, line, r, '9000').messages[0].message).toBe(`Montant ramené au tapis (5${N}950)`);
	expect(previewAmount(ctxA, line, r, '9000').amount).toBe(5950);
	expect(previewAmount(ctxA, line, r, '').blocked).toBe(true);
});
```

`describe.test.ts` : `speakerTitle(1, ctxA, null)` → `'À Léa de parler'` ; les tests existants de `guideText` restent inchangés et verts.

- [ ] **Step 2: Run the tests to verify they fail**

Run (racine puis `web/`) : `scripts/build-wasm.sh && cd web && npx vitest run src/lib/table.test.ts src/lib/line.test.ts src/lib/presets.test.ts src/lib/describe.test.ts`
Expected: FAIL (modules `table.ts`, `presets.ts` introuvables, fonctions non exportées).

- [ ] **Step 3: Implement** `parseOrError` (engine.ts), `speakerTitle` (describe.ts, `guideText` s'en sert), puis `table.ts`, les ajouts de `line.ts` et `presets.ts` selon les signatures et règles ci-dessus. `table.ts` n'importe pas `line.ts` ; `line.ts` importe `pendingCards` de `table.ts`.

- [ ] **Step 4: Run the tests to verify they pass**

Run (depuis `web/`) : `npm test && npm run check`
Expected: tous les tests verts (anciens compris), `svelte-check` sans erreur ni avertissement.

- [ ] **Step 5: Docs** : `etat.md` : créer la section « Lot interface table : avancement » (lignes Tâches 1 à 5, lien vers la spec et ce plan) et marquer la tâche 1 ; `decisions.md` : règles choisies par le constructeur (glu des cartes adverses, dernière action effacée à la clôture d'une street, cartes supposées du flop cliquables comme celles du héros, aucun préréglage sur une ligne en erreur) ; `architecture.md` : un paragraphe « Interface table : logique pure » (une analyse par frappe, préfixe avant l'erreur, montants par `parse_line`).

- [ ] **Step 6: Commit**

```bash
git add web/src/lib/table.ts web/src/lib/table.test.ts web/src/lib/presets.ts web/src/lib/presets.test.ts \
  web/src/lib/line.ts web/src/lib/line.test.ts web/src/lib/engine.ts web/src/lib/describe.ts \
  web/src/lib/describe.test.ts docs/contexte/etat.md docs/contexte/decisions.md docs/contexte/architecture.md docs/contexte/pieges.md
git commit -m "feat(web): table view, line editing and preset amounts for the table interface"
```

---

### Task 2: Table dessinée et disposition de l'écran de saisie

**Files:**
- Create: `web/src/lib/components/PlayingCard.svelte`, `web/src/lib/components/PokerTable.svelte`, `web/src/lib/components/PokerTable.test.ts`
- Create: `web/src/lib/components/HandLineHarness.svelte` (pour les tests seulement, jamais importé par l'application)
- Modify: `web/src/lib/components/HandLine.svelte`, `web/src/lib/components/HandLine.test.ts`
- Modify: `web/src/routes/s/[id]/+page.svelte`, `web/src/routes/s/[id]/page.test.ts`, `web/src/routes/+layout.svelte`, `web/src/app.css` (variables de la table)
- Modify: docs de contexte

**Interfaces:**
- Consumes: `parseOrError`, `tableView`, `TableView`, `TableSeat`, `TableCard`, `cardName` (tâche 1) ; `fmtChips`, `fmtBb`, `fmtBbFixed` ; `ReviewBand`, `GuideBand` (existants).
- Produces :
  - `PlayingCard.svelte` props `{ card: TableCard | null; back?: boolean; size?: 'sm' | 'md' | 'lg'; highlight?: boolean }` (`null` = emplacement en creux ; `assumed` → liseré pointillé et `title="Couleur supposée"` ; `pending` → bordure pointillée ; jeu à 4 couleurs ♠ `#1d2430`, ♥ `#d0393e`, ♦ `#2a6fd1`, ♣ `#1f8a4c` ; rang et symbole toujours présents).
  - `PokerTable.svelte` props `{ view: TableView; compact?: boolean; readonly?: boolean }` ; racine `data-testid="poker-table"` et `aria-hidden="true"` ; plaque `data-testid="seat-{n}"` ; mise `data-testid="bet-{n}"` (montant `fmtChips`, sans bb) ; bouton « D » `data-testid="dealer"` dans le siège ; pot `data-testid="pot"` (« Pot {fmtChips} · {fmtBb} »), total `data-testid="total"` (« Total {fmtChips} »), pots annexes `data-testid="side-pots"` (« Pot principal 12 450 · Pot annexe 4 500 »). `compact` : hauteur 180 px ; `readonly` : pas de surbrillance des emplacements attendus ni de pastille « État avant l'erreur ».
  - `HandLine.svelte` : nouvelles props requises `result: ParseResult | null` et `parseError: string` (la ligne n'analyse plus elle-même) ; elle ne rend plus `ReviewBand` ni `GuideBand` ; tout le reste (frappe, AZERTY, diagnostics, enregistrement, `focus()`) inchangé.
  - Page `/s/{id}` : `ctx = $derived(editing?.ctx ?? session.ctx)` ; `parsed = $derived(parseOrError(ctx, line))` ; `view = $derived(tableView(ctx, line, parsed.result))` ; ces trois valeurs sont celles que la tâche 3 passe à la zone de commande.

Contenu à construire (spec § 2, § 3, § 7) : grille `minmax(0, 1fr) 340px`, écart 24 px ; table à gauche (hauteur `clamp(280px, 42vh, 410px)`), à droite un panneau `<aside>` titré `<h2>Relecture</h2>` contenant `ReviewBand` (`record={parsed.result?.record ?? null}`) ; sous la grille, pleine largeur : `HandLine`, puis `GuideBand` (provisoire, remplacé à la tâche 3), l'erreur de page, l'aide, la liste. `+layout.svelte` : classe `entry` quand `page.route.id === '/s/[id]'` → `max-width: 76rem; min-width: 76rem` (l'écran de résultat garde 64 rem). Plaques : nom, position, tapis « 5 950 · 29,8 bb » (`fmtChips(stack)` · `fmtBbFixed(stack / bb, 1)`), « À parler » (anneau `#e8b84a`), dernière action, « Tapis » en pastille rouge quand le tapis restant est nul, couché à 45 % d'opacité ; héros bordure `--accent`. Feutre, rebord, jetons et cartes selon le tableau du § 7 (CSS seulement, aucune image). Pastille « État avant l'erreur » sur le tapis si `view.beforeError`. Board : étiquette `streetLabel`, 5 emplacements, surbrillance douce des emplacements `< boardTarget` vides au stade `'board'`. Centre : `view.centre`. Résultat du héros (« Gagné », « Perdu », « Égalité ») sous sa plaque.

- [ ] **Step 1: Adapt the HandLine tests to the page-owned analysis**

`HandLineHarness.svelte` : props `{ ctx; submit; onshortcut?; ended?; note?; browsing?; line?: string }` ; tient `let line = $state(props.line ?? '')`, `const parsed = $derived(parseOrError(ctx, line))` et rend `<HandLine bind:line {ctx} result={parsed.result} parseError={parsed.error} … />`. Dans `HandLine.test.ts`, remplacer `render(HandLine, …)` par `render(HandLineHarness, …)` (mêmes props) ; aucune assertion ne change.

- [ ] **Step 2: Write the failing component and page tests**

`PokerTable.test.ts` (`beforeAll(loadEngine)` ; `const viewOf = (l: string) => tableView(ctxA, l, parseLine(ctxA, l))!`) :

```ts
test('seats, stacks, bets, dealer and a single seat to act', () => {
	render(PokerTable, { props: { view: viewOf('basjd450cckh7s2dx600') } });
	const seat = (n: number) => screen.getByTestId(`seat-${n}`).textContent;
	expect(seat(0)).toContain('Héros'); expect(seat(0)).toContain('BTN');
	expect(seat(0)).toContain(`5${N}950 · 29,8 bb`); expect(seat(0)).toContain('À parler');
	expect(seat(1)).toContain(`3${N}700`); expect(seat(1)).toContain('Check');
	expect(seat(2)).toContain(`8${N}750`); expect(seat(2)).toContain('Mise');
	expect(screen.getByTestId('bet-2').textContent).toContain('600');
	expect(screen.getAllByText('À parler')).toHaveLength(1);
	expect(screen.getAllByTestId('dealer')).toHaveLength(1);
	expect(within(screen.getByTestId('seat-0')).getByTestId('dealer')).toBeTruthy();
	expect(screen.getByTestId('pot').textContent).toBe(`Pot 1${N}350 · 6,75 bb`);
	expect(screen.getByTestId('total').textContent).toBe(`Total 1${N}950`);
	expect(screen.getByTestId('poker-table').getAttribute('aria-hidden')).toBe('true');
});
test('state before an error is flagged', () => {
	render(PokerTable, { props: { view: viewOf('basjd450cckh7s2dx600 x') } });
	expect(screen.getByText("État avant l'erreur")).toBeTruthy();
});
test('side pots are shown when there is more than one', () => {
	render(PokerTable, { props: { view: viewOf('b asjd a c c') } });
	expect(screen.getByTestId('side-pots').textContent).toBe(`Pot principal 12${N}450 · Pot annexe 4${N}500`);
});
```

`page.test.ts` : ajouter une session `sessionA` (`ctx: ctxA`, sans main) et :

```ts
test('the table follows the line', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	await type(screen.getByRole('textbox') as HTMLInputElement, 'basjd450cckh7s2dx600');
	expect(screen.getByTestId('seat-0').textContent).toContain('À parler');
	expect(screen.getByTestId('bet-2').textContent).toContain('600');
	expect(screen.getByRole('heading', { name: 'Relecture' })).toBeTruthy();
});
test('a recalled hand is drawn with its own context', async () => {      // Review Focus 1
	await recall();                       // session HU : ctx 4 000 / 7 600, main rappelée en ctxB (3 600)
	expect(screen.getByTestId('bet-0').textContent).toContain(`3${N}600`);
	expect(screen.getByTestId('seat-0').textContent).toContain('Tapis');
});
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `npx vitest run src/lib/components src/routes/s/\[id\]/page.test.ts` (depuis `web/`)
Expected: FAIL (`PokerTable.svelte`, `HandLineHarness.svelte` absents ; `seat-0` introuvable).

- [ ] **Step 4: Implement** `PlayingCard.svelte`, `PokerTable.svelte`, la nouvelle forme de `HandLine.svelte`, la page et la mise en page selon le bloc Interfaces ; regarder la maquette pour l'allure (placement en ovale, plaques, piles de 1 à 3 jetons décoratifs).

- [ ] **Step 5: Run all front checks**

Run: `npm test && npm run check && npm run build`
Expected: tout vert ; contrôle visuel rapide (`npm run dev` avec le serveur en mode dev, CLAUDE.md) à 1 280 × 800 : ligne et guide visibles sans défilement.

- [ ] **Step 6: Docs** : `etat.md` (tâche 2, contrôle visuel fait ou non, avec la taille de fenêtre) ; `architecture.md` (« Écran de saisie » : la page analyse, `HandLine` reçoit `result`, panneau « Relecture », largeur 76 rem) ; `pieges.md` si un piège Svelte/jsdom apparaît (par exemple le harnais de test de `HandLine`) ; `decisions.md` (harnais de test plutôt qu'une double analyse dans `HandLine`).

- [ ] **Step 7: Commit**

```bash
git add web/src/lib/components/PlayingCard.svelte web/src/lib/components/PokerTable.svelte \
  web/src/lib/components/PokerTable.test.ts web/src/lib/components/HandLineHarness.svelte \
  web/src/lib/components/HandLine.svelte web/src/lib/components/HandLine.test.ts \
  "web/src/routes/s/[id]/+page.svelte" "web/src/routes/s/[id]/page.test.ts" web/src/routes/+layout.svelte \
  web/src/app.css docs/contexte/etat.md docs/contexte/decisions.md docs/contexte/architecture.md docs/contexte/pieges.md
git commit -m "feat(web): poker table drawn from the parsed line on the entry screen"
```

---

### Task 3: Zone de commande (sélecteur de cartes, barre d'actions, Retirer, Valider)

**Files:**
- Create: `web/src/lib/components/CardPicker.svelte`, `CardPicker.test.ts`, `ActionBar.svelte`, `ActionBar.test.ts`, `CommandZone.svelte` (tous dans `web/src/lib/components/`)
- Delete: `web/src/lib/components/GuideBand.svelte` (sa ligne `GUIDE_KEYS` passe dans `CommandZone`)
- Modify: `web/src/lib/components/HandLine.svelte`, `HandLine.test.ts`, `HandLineHarness.svelte` (expose les méthodes)
- Modify: `web/src/routes/s/[id]/+page.svelte`, `web/src/routes/s/[id]/page.test.ts`
- Modify: docs de contexte

**Interfaces:**
- Consumes: tâche 1 (`appendToken`, `cardGlue`, `Glue`, `dropLastToken`, `setHeadLetter`, `presets`, `previewAmount`, `pickState`, `heroPosition`, `cardName`, `PICKER_RANKS`, `PICKER_SUITS`, `speakerTitle`, `guideText`, `GUIDE_KEYS`) ; tâche 2 (`ctx`, `parsed`, `view` de la page).
- Produces :

```ts
// HandLine.svelte (méthodes appelées par la page via bind:this, comme focus())
export function append(text: string, glue?: Glue): void; // appendToken, input.value, curseur et défilement en fin, puis `line`, focus
export function setHead(letter: 'b' | 's' | 'g'): void;  // setHeadLetter, curseur en fin
export function dropLast(): void;                         // dropLastToken(ctx, line)
export function save(): Promise<void>;                    // exactement `Entrée` (même verrou, même premier Entrée révélateur)

type ActionExpect = Extract<Expect, { Action: unknown }>['Action'];
// ActionBar.svelte props
{ ctx: SessionCtx; line: string; result: ParseResult; act: ActionExpect; names: string[];
  onappend: (text: string, glue?: Glue) => void; onreturn: () => void }
// CardPicker.svelte props
{ view: TableView | null; title: string; onpick: (card: string) => void; onremove: () => void; onescape: () => void }
// CommandZone.svelte props
{ ctx: SessionCtx; line: string; result: ParseResult | null; view: TableView | null;
  onappend: (text: string, glue?: Glue) => void; onhead: (letter: 'b' | 's' | 'g') => void;
  ondrop: () => void; onsave: () => void; onreturn: () => void }
```

Contenu à construire (spec § 4, § 5) :
- `CommandZone` choisit selon `result.expect` : `HeroCards` → interrupteur de position (« BTN · SB · BB », à 2 joueurs « SB · BB » ; segment actif `heroPosition(result.canonical, ctx)` avec `aria-pressed` ; clic → `onhead` ; visible seulement si `view.pending` est vide) puis `CardPicker` titré `guideText(…)` ; `Board` → `CardPicker` titré `guideText` ; `Outcome` → boutons « Gagné » `G`, « Perdu » `P`, « Égalité » `E` (insèrent `g`, `p`, `e` ; désactivés tant qu'une carte adverse est en cours, `view.pending` non vide) et `CardPicker` titré « Cartes montrées (facultatif) » ; `Action` → `ActionBar` ; `Done` → « Main terminée ». À droite, toujours : « ⌫ Retirer » (`ondrop` ; `⌫` en `aria-hidden`, nom accessible « Retirer ») et « Valider » avec la touche « Entrée » (`onsave` ; nom accessible « Valider »), désactivés sur ligne vide. Dessous : `GUIDE_KEYS`. Rien d'autre que `GUIDE_KEYS` (et Retirer/Valider) si `result` est `null` ou `view` est `null`. `onpick(card)` de la zone → `onappend(card, cardGlue(line, result.expect))`.
- `CardPicker` : `role="grid"` `aria-label="Sélecteur de cartes"`, 4 rangées `role="row"` étiquetées « Piques », « Cœurs », « Carreaux », « Trèfles », symbole en tête ; 13 cartes `role="gridcell"` (ordre `PICKER_RANKS`), `aria-label={cardName(card)}`, 40 × 52 px, écart 4 px ; état `pickState` : utilisée → grisée 30 %, barrée, `title="Déjà utilisée"`, `aria-disabled="true"`, clic sans effet ; en cours → relevée de 4 px, bordure d'accent, clic → `onremove` seulement si c'est `view.pending.at(-1)` ; supposée → liseré pointillé, cliquable. Focus itinérant (une seule carte `tabindex="0"`), flèches, `Entrée`/`Espace` choisissent, `Échap` → `onescape`.
- `ActionBar` : racine `data-testid="action-bar"` ; titre `speakerTitle(act.seat, ctx, result.record)` ; rangée 1 : « Passer » `F` (si `legal.fold`, insère `f`), « Check » `X` (si `legal.check`, `x`), « Payer {fmtChips(call)} » `C` (si `call !== null`, `c`), « Tapis {fmtChips(max_raise_to)} » `A` (si `max_raise_to !== null`, `a`) ; rangée 2, si `max_raise_to !== null` : groupe `role="group"` `aria-label` « Relancer à » (« Miser » si `call === null`), boutons `presets(ctx, line, result)` (texte `p.text`, insèrent `String(p.amount)`), champ `placeholder="autre montant"` marqué `data-keeps-focus` avec l'aperçu `previewAmount` dessous (`detail` puis chaque message tel quel), bouton « Relancer » (« Miser »), désactivé si `blocked`. `Entrée` dans le champ ou le bouton → `onappend(String(amount))` puis vider le champ ; `Échap` → `onreturn()` sans rien insérer ; `digitFromKey` appliqué dans le champ. Les touches rappelées sont des `<kbd aria-hidden="true">` (nom accessible = libellé seul, plus `aria-keyshortcuts`). Tous les boutons de la barre ont la même classe, aucun `aria-pressed`.
- Tous les boutons et cartes : `onmousedown={(e) => e.preventDefault()}` (le focus reste dans la ligne). Page : `onclick` de `svelte:window` ne fait rien si `(e.target as Element).closest('[data-keeps-focus]')` ; `GuideBand` remplacé par `<CommandZone … onappend={(t, g) => handLine.append(t, g)} onhead={(l) => handLine.setHead(l)} ondrop={() => handLine.dropLast()} onsave={() => handLine.save()} onreturn={() => handLine.focus()} />` ; aucune insertion à la souris n'enregistre.

- [ ] **Step 1: Write the failing tests**

`CardPicker.test.ts` (`beforeAll(loadEngine)`) :

```ts
test('52 cards with accessible names, used cards disabled', () => {
	render(CardPicker, { props: { view: viewOf('basjd450cckh7s'), title: 'Flop ? (3 cartes)', onpick, onremove, onescape } });
	expect(screen.getAllByRole('gridcell')).toHaveLength(52);
	expect(screen.getByRole('gridcell', { name: 'As de pique' }).getAttribute('aria-disabled')).toBe('true');
	expect(screen.getByRole('row', { name: 'Cœurs' })).toBeTruthy();
});
test('clicking the last pending card removes it, an earlier one does nothing', async () => { /* 7s → onremove ; Kh → rien */ });
test('keyboard: arrows move, Enter picks, Escape returns to the line', async () => {
	// focus sur « As de pique » (vue vide), ArrowRight → « Roi de pique » a le focus, Enter → onpick('Ks'), Escape → onescape
});
```

`ActionBar.test.ts` (`const setup = (line, patch?) => …` rend la barre avec `act` tiré de `parseLine(ctxA, line).expect`) :

```ts
test('buttons from legal, call appends c', async () => {
	const { onappend } = setup('basjd450cckh7s2dx600');
	expect(screen.getByText('À Héros de parler')).toBeTruthy();
	await fireEvent.click(screen.getByRole('button', { name: 'Payer 600' }));
	expect(onappend).toHaveBeenCalledWith('c');
	expect(screen.getByRole('button', { name: `Tapis 5${N}950` })).toBeTruthy();
	expect(screen.getAllByRole('button').map((b) => b.textContent?.trim()).filter((t) => t?.includes(' · ')))
		.toEqual([`Min · 1${N}200`, `33${N}% · 1${N}442`, `50${N}% · 1${N}875`, `75${N}% · 2${N}513`, `Pot · 3${N}150`]);
});
test('free check: no Passer', () => {
	setup('b ajo 450 c c / K72r');
	expect(screen.queryByRole('button', { name: 'Passer' })).toBeNull();
	expect(screen.getByRole('button', { name: 'Check' })).toBeTruthy();
	expect(screen.getByRole('group', { name: 'Miser' })).toBeTruthy();
});
test('no button stands out', () => {
	setup('basjd450cckh7s2dx600');
	const buttons = within(screen.getByTestId('action-bar')).getAllByRole('button');
	expect(new Set(buttons.map((b) => b.className)).size).toBe(1);
	expect(buttons.some((b) => b.hasAttribute('aria-pressed'))).toBe(false);
});
test('no raise possible: no Tapis and no raise group', () => {               // Review Focus 5
	setup('basjd450cckh7s2dx600', { min_raise_to: null, max_raise_to: null });
	expect(screen.queryByRole('button', { name: /^Tapis/ })).toBeNull();
	expect(screen.queryByRole('group')).toBeNull();
});
test('other amount: preview, blocking error, Enter inserts, Escape inserts nothing', async () => {
	// saisir « 1250 » : texte `= 1${N}250 · 6,25 bb · 25${N}% du pot`, Entrée → onappend('1250') ;
	// « 500 » : « La relance doit dépasser 600 » et bouton « Relancer » désactivé ;
	// Échap → onreturn appelé, onappend non appelé.
});
```

`HandLine.test.ts` (méthodes via le harnais) : `append('As')` puis `append('Jd', 'attach')` → `input.value === 'AsJd'`, `selectionStart === 4` ; `dropLast()` sur `'b AsJd 450'` → `'b AsJd'` ; `setHead('g')` sur `'b'` → `'g'`.

`page.test.ts` :

```ts
test('mixed entry: cards and buttons keep the focus in the line', async () => {
	render(Page, { props: { data: { session: sessionA } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await type(input, 'basjd450cc');
	for (const name of ['Roi de cœur', 'Sept de pique', 'Deux de carreau']) {
		const cell = screen.getByRole('gridcell', { name });
		expect(await fireEvent.mouseDown(cell)).toBe(false);          // preventDefault
		await fireEvent.click(cell);
	}
	expect(input.value).toBe('basjd450cc / Kh7s2d');
	expect(screen.getByText('b AsJd 450 c c / Kh7s2d')).toBeTruthy();
	const check = screen.getByRole('button', { name: 'Check' });
	expect(await fireEvent.mouseDown(check)).toBe(false);
	await fireEvent.click(check);
	expect(input.value).toBe('basjd450cc / Kh7s2d x');
	expect(document.activeElement).toBe(input);
	expect(api.saveHand).not.toHaveBeenCalled();
});
test('Valider saves like Enter, once', async () => {                        // Review Focus 2
	// session HU : taper 's k9s a', cliquer deux fois « Valider » → saveHand appelé une fois avec { line: 's k9s a', draft: false }
});
test('the other-amount field keeps the focus', async () => {                // Review Focus 3
	// sessionA, taper 'basjd450cckh7s2dx600' ; field = getByPlaceholderText('autre montant') ; field.focus() ; click(field)
	// → document.activeElement === field
});
test('position switch writes the header letter', async () => {
	// sessionA, ligne vide : clic « SB » → input.value 's' ; clic « BB » → 'g'
});
test('Retirer drops the last token', async () => {
	// sessionA, taper 'basjd450cckh7s2d', clic « Retirer » → 'basjd450cckh7s'
});
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `npx vitest run src/lib/components src/routes/s/\[id\]/page.test.ts`
Expected: FAIL (composants absents, méthodes `append`… inexistantes).

- [ ] **Step 3: Implement** les trois composants, les méthodes de `HandLine` (l'ancienne fonction interne `save(draft)` devient `submitLine(draft)` ; `save()` exportée appelle `submitLine(false)`), le câblage de la page ; supprimer `GuideBand.svelte`.

- [ ] **Step 4: Run all front checks**

Run: `npm test && npm run check && npm run build`
Expected: tout vert.

- [ ] **Step 5: Docs** : `etat.md` (tâche 3) ; `architecture.md` (zone de commande : ce qui s'affiche selon `expect`, méthodes de `HandLine`, `data-keeps-focus`) ; `pieges.md` (`mousedown` empêché pour garder le focus ; `kbd aria-hidden` et noms accessibles ; tout piège jsdom rencontré) ; `decisions.md` (boutons de résultat désactivés pendant une carte adverse en cours, car `g` y est refusé par le moteur ; titre de la barre par `speakerTitle`).

- [ ] **Step 6: Commit**

```bash
git add web/src/lib/components/CardPicker.svelte web/src/lib/components/CardPicker.test.ts \
  web/src/lib/components/ActionBar.svelte web/src/lib/components/ActionBar.test.ts \
  web/src/lib/components/CommandZone.svelte web/src/lib/components/GuideBand.svelte \
  web/src/lib/components/HandLine.svelte web/src/lib/components/HandLine.test.ts \
  web/src/lib/components/HandLineHarness.svelte "web/src/routes/s/[id]/+page.svelte" "web/src/routes/s/[id]/page.test.ts" \
  docs/contexte/etat.md docs/contexte/decisions.md docs/contexte/architecture.md docs/contexte/pieges.md
git commit -m "feat(web): card picker, action bar and command zone on the entry screen"
```

---

### Task 4: Bouts en bout, mesure du coût par frappe, documentation

**Files:**
- Create: `web/e2e/helpers.ts` (`createSession`, `createSessionA` : session « Héros, Léa, Marc », 100/200, tapis posés par `PATCH /api/sessions/{id}` à `[6400, 4150, 9800]` puis rechargement, comme le test « main A » existant), `web/e2e/table.spec.ts`
- Modify: `docs/mesures-saisie.md` (colonne « Souris (s, facultatif) » dans le tableau, phrase d'explication), `CLAUDE.md` (Carte du dépôt : `table.ts`, `presets.ts`, `PokerTable`, `CardPicker`, `ActionBar`, `CommandZone`)
- Modify: docs de contexte
- Ne pas modifier : `web/e2e/parcours.spec.ts` (non-régression clavier, spec § 8.3 point 3)

**Interfaces:**
- Consumes: noms accessibles et `data-testid` des tâches 2 et 3 (`gridcell` « As de pique »…, boutons « Passer », « Check », « Payer 300 », `2,5 bb · 500`, « Gagné », « Valider », champ `autre montant`, `hand-row`, `ribbon`).
- Produces: rien pour les autres tâches.

- [ ] **Step 1: Write the end-to-end tests** (`table.spec.ts`, constante `NNBSP = ' '`) :
  1. `main entièrement à la souris` : `createSessionA`, puis uniquement des clics : cartes « As de pique », « Valet de carreau » ; boutons « 2,5 bb · 500 », « Passer », « Payer 300 » ; cartes « Roi de cœur », « Sept de pique », « Deux de carreau » ; « Check », « 50 % · 550 » (U+202F avant `%`), « Payer 550 » ; « Neuf de pique » ; « Check », « Check » ; « Valet de trèfle » ; « 75 % · 1 650 », « Payer 1 650 » (U+202F) ; « Gagné » ; « Valider ». Attendu : `hand-row` premier contient `b AsJd 500 f c / Kh7s2d x 550 c / 9s x x / Jc 1650 c g`. Aucun `page.keyboard` après `createSessionA`.
  2. `saisie mêlée` : `createSessionA` ; taper `basjd450fc` ; cliquer « Roi de cœur », « Sept de pique », « Deux de carreau » ; taper `x350c` ; cliquer « Neuf de pique » ; taper `xx` ; cliquer « Valet de trèfle » ; cliquer le champ `getByPlaceholder('autre montant')`, taper `900`, `Enter` ; cliquer « Payer 900 », « Gagné » ; `Enter` (la ligne a le focus). Attendu : `hand-row` contient `b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g` ; `ribbon` contient `8${NNBSP}200`, `4${NNBSP}050`, `8${NNBSP}100`.
  3. `coût par frappe` : `createSessionA` ; `page.evaluate` installe un écouteur `keydown` en capture sur `window` qui note `performance.now()` et, dans `requestAnimationFrame`, pousse la durée dans `window.__frameMs` ; taper `basjd450fckh7s2dx350c9sxxjc900cg` par `page.keyboard.type` ; lire le tableau, calculer le 95e centile ; `test.info().annotations.push({ type: 'Frappe → rendu p95 (ms)', description })`. Pas d'assertion sur la valeur (cible < 16 ms consignée dans `etat.md`) ; assertion seulement que 32 mesures ont été prises.

- [ ] **Step 2: Run the end-to-end suite**

Run (racine puis `web/`) : `scripts/build-wasm.sh && cd web && npm run build && npm run e2e`
Expected: les trois tests de `parcours.spec.ts` passent sans modification, annotation « Entrée → résumé (ms) » < 1 000 ; les trois nouveaux tests passent ; noter l'annotation « Frappe → rendu p95 (ms) ». Si un parcours échoue, corriger le composant fautif dans ce commit (pas le test, sauf erreur du test lui-même, consignée dans `decisions.md`).

- [ ] **Step 3: Docs** : `docs/mesures-saisie.md` (colonne souris, cibles clavier inchangées : préflop 8 frappes et 5 s, river 35 frappes et 20 s ; une régression au clavier bloque le lot) ; `etat.md` (tâche 4 : résultats e2e, p95 mesuré avec date, machine et navigateur ; reste : recette manuelle de l'utilisateur, spec § 8.4) ; `architecture.md` (parcours e2e de la table) ; `pieges.md` (noms accessibles avec U+202F dans Playwright, etc.) ; relire les quatre fichiers et retirer ce qui est périmé (par exemple les mentions de `GuideBand`) ; `CLAUDE.md` Carte du dépôt.

- [ ] **Step 4: Commit**

```bash
git add web/e2e/helpers.ts web/e2e/table.spec.ts docs/mesures-saisie.md CLAUDE.md \
  docs/contexte/etat.md docs/contexte/decisions.md docs/contexte/architecture.md docs/contexte/pieges.md
git commit -m "feat(web): end-to-end tests and keystroke cost for the table interface"
```

---

### Task 5: Table compacte sur l'écran de résultat

**Files:**
- Modify: `web/src/lib/table.ts`, `web/src/lib/table.test.ts` (ajout de `decisionView`)
- Modify: `web/src/routes/s/[id]/h/[hid]/+page.svelte`, `web/src/routes/s/[id]/h/[hid]/page.test.ts` (version de la tâche 15 du jalon : `data = { hand, session, solution, nodes }`, `index` = décision affichée, en-tête `where` « Main n/N · décision k/K · Street »)
- Modify: docs de contexte

**Interfaces:**
- Consumes: `TableView`, logique de construction de `tableView` (tâche 1), `PokerTable` avec `compact` et `readonly` (tâche 2).
- Produces:

```ts
// table.ts
export function decisionView(record: HandRecord, canonical: string, idx: number): TableView | null;
```

Règles : coupe juste avant la `idx`-ième action du héros dans `record` (toutes streets, actions implicites comptées, ordre de `engine::analysis`, donc `DecisionAnalysis.idx`) ; `null` si le héros a moins de `idx + 1` actions. Même construction que `tableView` (actions implicites jamais dessinées, mises de la street coupée devant les sièges, pot de la street, board connu à cette street, couleurs supposées d'après `canonical`), mais : stade `'action'`, héros `toAct`, adversaires `'backs'` s'ils sont dans le coup (jamais leurs cartes montrées), `centre: null`, `beforeError: false`, `outcome: null`. Sur la page : sous `<header class="head">`, si `record` et `decision` ne sont pas nuls et que `decisionView(record, hand.canonical, decision.idx)` rend une vue, `<PokerTable view={…} compact readonly />`. Aucun texte de la spec 1.2 § 11.1 ne change ; aucune nouvelle touche ni bouton.

- [ ] **Step 1: Write the failing tests**

`table.test.ts` (main A jouée, héros : préflop 450, flop 350, turn check, river paie) :

```ts
const handA = parseLine(ctxA, 'basjd450fckh7s2dx350c9sxxjc900cg');
test('decision view: preflop, before the hero opens', () => {
	const v = decisionView(handA.record!, handA.canonical, 0)!;
	expect(v.seats.map((s) => s.bet)).toEqual([0, 100, 200]);
	expect([v.pot, v.total, v.seats[0].toAct, v.seats[0].stack]).toEqual([null, 300, true, 6400]);
	expect([v.seats[1].cards, v.seats[2].cards]).toEqual(['backs', 'backs']);
});
test('decision view: flop, Marc has checked', () => {
	const v = decisionView(handA.record!, handA.canonical, 1)!;
	expect(v.board.map((c) => c?.card ?? null)).toEqual(['Kh', '7s', '2d', null, null]);
	expect([v.pot, v.seats[2].lastAction, v.seats[1].folded, v.seats[0].stack]).toEqual([1000, 'Check', true, 5950]);
});
test('decision view: river, facing 900; shown cards stay hidden', () => {
	const v = decisionView(handA.record!, handA.canonical, 3)!;
	expect([v.seats[2].bet, v.pot, v.total]).toEqual([900, 1700, 2600]);
	expect(v.centre).toBeNull();
	expect(decisionView(handA.record!, handA.canonical, 4)).toBeNull();
	const shown = parseLine(ctxA, 'b asjd 450 c c / kh7s2d x x x / 9s x x x / jc x x x v qhqd g');
	expect(decisionView(shown.record!, shown.canonical, 3)!.seats[1].cards).toBe('backs');
});
```

`h/[hid]/page.test.ts` : main A (`record`, `canonical` et `notation` de la ligne ci-dessus, `ctx: ctxA`), quatre décisions `NoReference` (`idx` 0 à 3, `street` Preflop, Flop, Turn, River, `node: null`, `actions: []`, `best: []`, autres champs nuls ou vides), `data = { hand, session, solution: null, nodes: [null, null, null, null] }` :

```ts
test('compact table shows the spot just before each decision', async () => {
	render(Page, { props: { data } });
	const table = () => screen.getByTestId('poker-table');
	expect(table().textContent).toContain('À parler');
	expect(screen.getByTestId('bet-2').textContent).toContain('200');
	await fireEvent.keyDown(window, { key: 'ArrowRight' });
	expect(screen.getByTestId('pot').textContent).toBe(`Pot 1${N}000 · 5 bb`);
	await fireEvent.keyDown(window, { key: 'ArrowRight' });
	await fireEvent.keyDown(window, { key: 'ArrowRight' });
	expect(screen.getByTestId('bet-2').textContent).toContain('900');
	expect(table().querySelectorAll('button')).toHaveLength(0);
});
```

Les tests existants de l'écran de résultat restent inchangés et verts.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `npx vitest run src/lib/table.test.ts "src/routes/s/[id]/h/[hid]/page.test.ts"`
Expected: FAIL (`decisionView` non exportée, `poker-table` absent).

- [ ] **Step 3: Implement** `decisionView` (réutiliser la construction interne de `tableView` à partir d'un record tronqué, sans dupliquer la logique des mises et des pots) et l'insertion dans la page.

- [ ] **Step 4: Run all front checks**

Run: `npm test && npm run check && npm run build`, puis `npm run e2e` (le parcours « main B » traverse l'écran de résultat).
Expected: tout vert.

- [ ] **Step 5: Docs** : `etat.md` (tâche 5, lot terminé côté code, reste : recette manuelle § 8.4) ; `architecture.md` (« Écran de résultat » : table compacte, coupe par `DecisionAnalysis.idx`) ; `decisions.md` (cartes adverses toujours en dos, même montrées, spec § 6) ; `pieges.md` si besoin.

- [ ] **Step 6: Commit**

```bash
git add web/src/lib/table.ts web/src/lib/table.test.ts "web/src/routes/s/[id]/h/[hid]/+page.svelte" \
  "web/src/routes/s/[id]/h/[hid]/page.test.ts" docs/contexte/etat.md docs/contexte/decisions.md \
  docs/contexte/architecture.md docs/contexte/pieges.md
git commit -m "feat(web): compact read-only table on the result screen"
```
