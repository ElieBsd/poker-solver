-- Champs de `DecisionAnalysis` ajoutés par l'arbre préflop (spec 1.2 § 9.6) : lignes d'infobulle,
-- stabilité de la solution lue et chemin du nœud. Nuls pour les décisions du jalon 1.1.
ALTER TABLE decisions ADD COLUMN details_json TEXT;
ALTER TABLE decisions ADD COLUMN stability_bb REAL;
ALTER TABLE decisions ADD COLUMN tree_path TEXT;
