//! État d'une session après l'enregistrement d'une main (spec § 8).

use engine::notation::{HandRecord, Level, SessionCtx};

/// Textes hors spec (arbitrage du contrôleur, 2026-12-05) : session qui ne peut plus continuer.
pub const END_HERO_BUSTED: &str = "Session terminée : le héros est éliminé.";
pub const END_ONE_PLAYER: &str = "Session terminée : il reste un seul joueur.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionState {
    pub players: Vec<String>,
    pub hero: usize,
    pub level_index: usize,
    pub levels: Vec<Level>,
    pub stacks: Vec<u32>,
    pub stacks_estimated: Vec<bool>,
    pub next_button: usize,
}

/// - Niveau : celui de la main si `n…` a été tapé et qu'il figure parmi les niveaux de la
///   session ; un niveau ponctuel absent de la session laisse le niveau courant.
/// - Tapis : tapis finaux s'ils sont déterminés (non estimés), sinon tapis de départ de la main
///   (estimés).
/// - Bouton suivant : premier siège encore pourvu de jetons après le bouton de la main.
/// - Joueurs : ceux de la main (pas ceux de l'état courant : corriger la dernière main peut
///   rendre sa place à un joueur). Un siège à 0 jeton quitte la table si le héros en a encore et
///   qu'il reste au moins deux joueurs ; sinon rien n'est retiré et la session est terminée
///   (`session_end`).
pub fn next_state(current: &SessionState, record: &HandRecord) -> SessionState {
    let level_index = match record.level_override {
        // Niveau courant déjà égal : on le garde (utile si deux niveaux sont identiques).
        Some(l) if current.levels.get(current.level_index) == Some(&l) => current.level_index,
        Some(l) => current
            .levels
            .iter()
            .position(|x| *x == l)
            .unwrap_or(current.level_index),
        None => current.level_index,
    };
    let (stacks, estimated) = match &record.final_stacks {
        Some(f) => (f.clone(), false),
        None => (record.start_stacks.clone(), true),
    };
    let n = stacks.len();
    let button = (1..=n)
        .map(|k| (record.button + k) % n)
        .find(|&i| stacks[i] > 0)
        .unwrap_or((record.button + 1) % n.max(1));
    let alive: Vec<usize> = (0..n).filter(|&i| stacks[i] > 0).collect();
    let keep: Vec<usize> = if stacks[record.hero] > 0 && alive.len() >= 2 {
        alive
    } else {
        (0..n).collect()
    };
    let new_index = |seat: usize| keep.iter().position(|&k| k == seat).unwrap_or(0);
    SessionState {
        players: keep.iter().map(|&i| record.players[i].clone()).collect(),
        hero: new_index(record.hero),
        level_index,
        levels: current.levels.clone(),
        stacks: keep.iter().map(|&i| stacks[i]).collect(),
        stacks_estimated: vec![estimated; keep.len()],
        next_button: new_index(button),
    }
}

/// Raison pour laquelle aucune nouvelle main ne peut se jouer dans ce contexte, s'il y en a une.
pub fn session_end(ctx: &SessionCtx) -> Option<&'static str> {
    if ctx.stacks.get(ctx.hero) == Some(&0) {
        Some(END_HERO_BUSTED)
    } else if ctx.stacks.iter().filter(|&&s| s > 0).count() < 2 {
        Some(END_ONE_PLAYER)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::notation::{SessionCtx, parse_line};

    fn ctx(n: usize) -> SessionCtx {
        SessionCtx {
            players: (0..n).map(|i| format!("J{i}")).collect(),
            hero: 0,
            stacks: vec![5000; n],
            levels: vec![Level { sb: 100, bb: 200 }, Level { sb: 200, bb: 400 }],
            level_index: 0,
            default_button: 0,
        }
    }

    fn state(c: &SessionCtx) -> SessionState {
        SessionState {
            players: c.players.clone(),
            hero: c.hero,
            level_index: c.level_index,
            levels: c.levels.clone(),
            stacks: c.stacks.clone(),
            stacks_estimated: vec![false; c.players.len()],
            next_button: c.default_button,
        }
    }

    fn ctx_after(s: &SessionState) -> SessionCtx {
        SessionCtx {
            players: s.players.clone(),
            hero: s.hero,
            stacks: s.stacks.clone(),
            levels: s.levels.clone(),
            level_index: s.level_index,
            default_button: s.next_button,
        }
    }

    fn after(c: &SessionCtx, line: &str) -> SessionState {
        let p = parse_line(c, line);
        assert!(p.can_save, "{line} {:?}", p.diagnostics);
        next_state(&state(c), p.record.as_ref().unwrap())
    }

    #[test]
    fn determined_stacks_and_button() {
        let s = after(&ctx(2), "s k9s a");
        assert_eq!(s.stacks, [5200, 4800]);
        assert_eq!(s.stacks_estimated, [false, false]);
        assert_eq!(s.next_button, 1);
        assert_eq!(s.level_index, 0);
    }

    #[test]
    fn undetermined_stacks_keep_the_start_stacks() {
        let s = after(&ctx(2), "m3000 s asks a c");
        assert_eq!(s.stacks, [3000, 5000]);
        assert_eq!(s.stacks_estimated, [true, true]);
    }

    #[test]
    fn button_wraps_at_three() {
        // Héros (siège 0) au bouton, en grosse blinde (bouton au siège 1), en petite blinde
        // (bouton au siège 2) : le bouton suivant est le siège d'après.
        assert_eq!(after(&ctx(3), "b asjd").next_button, 1);
        assert_eq!(after(&ctx(3), "g asjd").next_button, 2);
        assert_eq!(after(&ctx(3), "s asjd").next_button, 0);
    }

    #[test]
    fn level_override() {
        assert_eq!(after(&ctx(2), "n400 s k9s a").level_index, 1);
        // Niveau ponctuel absent de la session : le niveau courant reste.
        assert_eq!(after(&ctx(2), "n1000 s k9s a").level_index, 0);
    }

    // Héros (siège 0) au bouton à 3, 200/400, tapis 5 000 : il fait tapis, la SB (siège 1)
    // paie, la BB passe. `g` : le héros gagne, la SB est éliminée.
    const SB_BUSTS: &str = "b asks a c f ad kd 2c 3h 4s g";

    fn ctx3(hero: usize) -> SessionCtx {
        SessionCtx {
            hero,
            levels: vec![Level { sb: 200, bb: 400 }],
            ..ctx(3)
        }
    }

    #[test]
    fn busted_villain_leaves_the_table() {
        let s = after(&ctx3(0), SB_BUSTS);
        assert_eq!(s.players, ["J0", "J2"]);
        assert_eq!(s.hero, 0);
        assert_eq!(s.stacks, [10400, 4600]);
        assert_eq!(s.stacks_estimated, [false, false]);
        // Bouton suivant : J1 (siège d'après) est éliminé, c'est donc J2, bouton et petite
        // blinde du tête-à-tête.
        assert_eq!(s.next_button, 1);
        assert_eq!(session_end(&ctx_after(&s)), None);
        // La main suivante se joue à 2.
        assert!(parse_line(&ctx_after(&s), "g k9s a c").can_save);
    }

    #[test]
    fn hero_index_follows_the_removed_seat() {
        // Héros au siège 2 et au bouton : la SB est le siège 0.
        let s = after(&ctx3(2), SB_BUSTS);
        assert_eq!(s.players, ["J1", "J2"]);
        assert_eq!(s.hero, 1);
        assert_eq!(s.stacks, [4600, 10400]);
        // Après le bouton (siège 2) : siège 0 éliminé, puis siège 1, devenu le siège 0.
        assert_eq!(s.next_button, 0);
    }

    #[test]
    fn busted_hero_ends_the_session() {
        let s = after(&ctx3(0), "b asks a c f ad kd 2c 3h 4s p");
        assert_eq!(s.players.len(), 3);
        assert_eq!(s.stacks, [0, 10400, 4600]);
        assert_eq!(session_end(&ctx_after(&s)), Some(END_HERO_BUSTED));
    }

    #[test]
    fn last_player_standing_ends_the_session() {
        // Tête-à-tête : l'adversaire est éliminé.
        let hu = SessionCtx {
            levels: vec![Level { sb: 200, bb: 400 }],
            ..ctx(2)
        };
        let s = after(&hu, "s asks a c ad kd 2c 3h 4s g");
        assert_eq!(s.players.len(), 2);
        assert_eq!(s.stacks, [10000, 0]);
        assert_eq!(session_end(&ctx_after(&s)), Some(END_ONE_PLAYER));
        // À 3, deux adversaires éliminés dans la même main.
        let s = after(&ctx3(0), "b asks a c c ad kd 2c 3h 4s g");
        assert_eq!(s.players.len(), 3);
        assert_eq!(s.stacks, [15000, 0, 0]);
        assert_eq!(session_end(&ctx_after(&s)), Some(END_ONE_PLAYER));
    }

    #[test]
    fn editing_the_last_hand_restores_the_table() {
        // État déjà réduit à 2 joueurs, puis la main qui a éliminé J1 est corrigée (la SB
        // passe) : l'état repart des joueurs de la main, pas de l'état courant.
        let c = ctx3(0);
        let reduced = after(&c, SB_BUSTS);
        let p = parse_line(&c, "b asks a f f");
        let s = next_state(&reduced, p.record.as_ref().unwrap());
        assert_eq!(s.players, ["J0", "J1", "J2"]);
        assert_eq!(s.stacks, [5600, 4800, 4600]);
        assert_eq!(s.next_button, 1);
    }
}
