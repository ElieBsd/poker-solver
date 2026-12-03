//! État d'une session après l'enregistrement d'une main (spec § 8).

use engine::notation::{HandRecord, Level};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionState {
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
/// - Bouton suivant : siège après le bouton de la main.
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
    SessionState {
        level_index,
        levels: current.levels.clone(),
        stacks_estimated: vec![estimated; stacks.len()],
        stacks,
        next_button: (record.button + 1) % record.players.len().max(1),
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
            level_index: c.level_index,
            levels: c.levels.clone(),
            stacks: c.stacks.clone(),
            stacks_estimated: vec![false; c.players.len()],
            next_button: c.default_button,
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
}
