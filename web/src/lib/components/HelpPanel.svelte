<!-- Aide (touche ?) : tableau des jetons de la spec § 5.2 et touches de la spec § 10.2. -->
<script lang="ts">
	const TOKENS: [string, string][] = [
		['b, s, g (en tête seulement)', 'Position du héros : bouton, petite blinde, grosse blinde. À 2 joueurs, b et s sont synonymes'],
		['m6400', 'Tapis du héros pour cette main'],
		['v4150', 'Tapis du joueur suivant le héros ; un second v vise le joueur d\'après'],
		['n200', 'Niveau dont la grosse blinde vaut 200 ; s\'il n\'existe pas dans la session, niveau ad hoc avec SB = BB/2 et avertissement'],
		['asjd', 'Cartes du héros A♠ J♦'],
		['ajo, ajs, 99', 'Forme abrégée ; s ou o obligatoire hors paire ; couleurs supposées'],
		['f x c a', 'Passer, check, payer, tapis'],
		['450', 'Mise ou relance à 450 jetons (total sur la street)'],
		['2,5b', 'Mise ou relance à 2,5 bb, arrondie au jeton le plus proche'],
		['1,2k', '1 200 jetons'],
		['p, p66', 'Mise de 100 % ou 66 % du pot. Face à une mise : relance à mise_courante + pct × (pot + montant_à_payer)'],
		['kh7s2d, 9s', 'Board'],
		['k72r, k72m', 'Flop arc-en-ciel ou monochrome, couleurs supposées'],
		['v + 2 cartes', 'Cartes montrées par un adversaire, dans l\'ordre de parole à l\'abattage'],
		['g, p, e', 'Résultat pour le héros']
	];
	const KEYS: [string, string][] = [
		['Entrée', 'Ligne enregistrable : enregistre, analyse, vide la ligne. Ligne vide : ouvre le résultat de la dernière main'],
		['Ctrl+Entrée', 'Enregistre un brouillon'],
		['↑ (ligne vide)', 'Rappelle la ligne de la main précédente pour la modifier'],
		['Ctrl+D', 'Recopie la dernière ligne comme nouvelle main'],
		['Ctrl+↑ / Ctrl+↓', 'Niveau de blindes suivant / précédent'],
		['?', 'Aide : tableau des jetons du § 5.2'],
		['Échap', 'Vide la ligne']
	];
</script>

<section class="help" aria-label="Aide">
	<table>
		<thead><tr><th>Jeton</th><th>Sens</th></tr></thead>
		<tbody>
			{#each TOKENS as [token, meaning] (token)}
				<tr><td class="mono">{token}</td><td>{meaning}</td></tr>
			{/each}
		</tbody>
	</table>
	<table>
		<thead><tr><th>Touche</th><th>Effet</th></tr></thead>
		<tbody>
			{#each KEYS as [key, effect] (key)}
				<tr><td class="mono">{key}</td><td>{effect}</td></tr>
			{/each}
		</tbody>
	</table>
	<p class="muted">Sur macOS, Cmd remplace Ctrl. Les espaces et / sont de simples séparateurs.</p>
</section>

<style>
	.help {
		margin-top: 0.75rem;
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--panel);
		padding: 0.6rem 0.9rem;
		font-size: 0.9rem;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		margin-bottom: 0.75rem;
	}
	th {
		text-align: left;
		color: var(--muted);
		font-weight: normal;
	}
	td,
	th {
		padding: 0.2rem 0.5rem 0.2rem 0;
		vertical-align: top;
	}
	td.mono {
		white-space: nowrap;
	}
	.muted {
		color: var(--muted);
		margin: 0;
	}
</style>
