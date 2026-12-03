-- Champs de `DecisionAnalysis` absents du schéma de la spec § 8, pour relire une décision
-- sans perte (voir docs/contexte/decisions.md, tâche 9).
ALTER TABLE decisions ADD COLUMN seat INTEGER NOT NULL DEFAULT 0;
ALTER TABLE decisions ADD COLUMN sb_post_bb REAL;
ALTER TABLE decisions ADD COLUMN hero_class TEXT NOT NULL DEFAULT '';
ALTER TABLE decisions ADD COLUMN note TEXT;
