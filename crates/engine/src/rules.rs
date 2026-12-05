//! Moteur de règles d'une main de NLHE à 2 ou 3 joueurs (spec § 4) : blindes, ordre de parole,
//! relance minimale, mises non suivies, pots annexes et tapis finaux. Sans dépendance au solveur :
//! destiné à être compilé aussi en WebAssembly (tâche 10).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Position {
    Btn,
    Sb,
    Bb,
}

/// `RaiseTo(n)` : mise ou relance à `n`, total engagé sur la street (comme `cbr` en PHH).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Action {
    Fold,
    Check,
    Call,
    RaiseTo(u32),
    AllIn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandSetup {
    pub stacks: Vec<u32>,
    pub button: usize,
    pub sb: u32,
    pub bb: u32,
}

/// Actions régulières du joueur qui doit parler. `call` est le montant à ajouter (plafonné au
/// tapis) ; `fold` est faux quand le check est gratuit (passer reste accepté, avec avertissement) ;
/// `min_raise_to`/`max_raise_to` valent `None` quand le joueur ne peut pas relancer (tapis
/// insuffisant pour dépasser la mise courante, ou plus aucun adversaire ne peut répondre).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Legal {
    pub fold: bool,
    pub check: bool,
    pub call: Option<u32>,
    pub min_raise_to: Option<u32>,
    pub max_raise_to: Option<u32>,
}

/// `Board { street, cards }` : la street `street` attend ses `cards` cartes (3, 1, 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Betting { seat: usize },
    Board { street: Street, cards: u8 },
    Showdown,
    Finished,
}

/// Action appliquée. `action` est normalisée : un montant ramené au tapis devient `AllIn`, un
/// tapis ou une relance qui ne dépasse pas ce qu'il y a à payer (ou que personne ne peut suivre)
/// devient `Call`. `to` : total engagé sur la street après l'action ; `added` : jetons ajoutés ;
/// `pot_before` : pot avant l'action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    pub seat: usize,
    pub action: Action,
    pub to: u32,
    pub added: u32,
    pub pot_before: u32,
    pub warnings: Vec<RuleWarning>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleWarning {
    RaiseBelowMinimum { min_to: u32 },
    ClippedToAllIn { to: u32 },
    FoldInsteadOfCheck,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum RuleError {
    #[error("main invalide : {0}")]
    BadSetup(String),
    #[error("aucune action attendue")]
    NotBetting,
    #[error("aucune carte attendue")]
    NotDealing,
    #[error("check impossible : {to_call} à payer")]
    CannotCheck { to_call: u32 },
    #[error("rien à payer")]
    NothingToCall,
    #[error("la relance doit dépasser {current}")]
    RaiseTooSmall { current: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pot {
    pub amount: u32,
    pub eligible: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum HeroOutcome {
    Won,
    Lost,
    Tie,
}

/// État d'une main. Invariant : `stacks + pot == somme des tapis de départ` à tout instant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandState {
    button: usize,
    bb: u32,
    stacks: Vec<u32>,
    /// Engagé sur la street en cours.
    street_bet: Vec<u32>,
    /// Engagé sur la main (mises non suivies déjà rendues déduites).
    total: Vec<u32>,
    folded: Vec<bool>,
    /// Doit encore parler sur cette street.
    to_act: Vec<bool>,
    street: Street,
    phase: Phase,
    current_bet: u32,
    /// Taille de la dernière relance complète de la street (au moins la grosse blinde).
    last_raise: u32,
}

impl HandState {
    /// Poste les blindes (à tapis si le tapis est inférieur à la blinde) et place la main sur le
    /// premier joueur à parler, ou directement sur les cartes si personne ne peut agir.
    pub fn new(setup: HandSetup) -> Result<HandState, RuleError> {
        let n = setup.stacks.len();
        let bad = |m: &str| Err(RuleError::BadSetup(m.to_string()));
        if !(2..=3).contains(&n) {
            return bad("2 ou 3 joueurs");
        }
        if setup.stacks.contains(&0) {
            return bad("tapis nul");
        }
        if setup
            .stacks
            .iter()
            .try_fold(0u32, |acc, &s| acc.checked_add(s))
            .is_none()
        {
            return bad("somme des tapis trop grande");
        }
        if setup.bb == 0 || setup.sb > setup.bb {
            return bad("blindes invalides");
        }
        if setup.button >= n {
            return bad("bouton hors bornes");
        }
        let mut st = HandState {
            button: setup.button,
            bb: setup.bb,
            stacks: setup.stacks,
            street_bet: vec![0; n],
            total: vec![0; n],
            folded: vec![false; n],
            to_act: vec![false; n],
            street: Street::Preflop,
            phase: Phase::Finished,
            current_bet: 0,
            last_raise: setup.bb,
        };
        let sb_seat = st.seat_at(if n == 2 { 0 } else { 1 });
        let bb_seat = st.seat_at(if n == 2 { 1 } else { 2 });
        st.put(sb_seat, setup.sb);
        st.put(bb_seat, setup.bb);
        st.current_bet = st.street_bet.iter().copied().max().unwrap_or(0);
        st.start_round((bb_seat + 1) % n);
        Ok(st)
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Street des dernières enchères (en phase `Board`, la street précédant les cartes attendues).
    pub fn street(&self) -> Street {
        self.street
    }

    /// `None` hors phase `Betting`.
    pub fn legal(&self) -> Option<Legal> {
        let Phase::Betting { seat } = self.phase else {
            return None;
        };
        let to_call = self.current_bet - self.street_bet[seat];
        let (min_raise_to, max_raise_to) = match self.raise_cap(seat) {
            Some(max) => {
                let min = self
                    .current_bet
                    .saturating_add(self.last_raise.max(self.bb));
                (Some(min.min(max)), Some(max))
            }
            None => (None, None),
        };
        Some(Legal {
            fold: to_call > 0,
            check: to_call == 0,
            call: (to_call > 0).then(|| to_call.min(self.stacks[seat])),
            min_raise_to,
            max_raise_to,
        })
    }

    pub fn apply(&mut self, action: Action) -> Result<Applied, RuleError> {
        let Phase::Betting { seat } = self.phase else {
            return Err(RuleError::NotBetting);
        };
        let legal = self.legal().expect("phase Betting");
        let to_call = self.current_bet - self.street_bet[seat];
        let pot_before = self.pot();
        let mut warnings = Vec::new();
        let normalized = match action {
            Action::Fold => {
                if to_call == 0 {
                    warnings.push(RuleWarning::FoldInsteadOfCheck);
                }
                Action::Fold
            }
            Action::Check if to_call > 0 => return Err(RuleError::CannotCheck { to_call }),
            Action::Check => Action::Check,
            Action::Call if to_call == 0 => return Err(RuleError::NothingToCall),
            Action::Call => Action::Call,
            Action::AllIn => match legal.max_raise_to {
                Some(_) => Action::AllIn,
                None => Action::Call,
            },
            Action::RaiseTo(n) if n <= self.current_bet => {
                return Err(RuleError::RaiseTooSmall {
                    current: self.current_bet,
                });
            }
            Action::RaiseTo(n) => {
                let all_in_to = self.street_bet[seat] + self.stacks[seat];
                // Montant au-delà du tapis : avertir seulement si le joueur finit bien à tapis (un
                // simple call qui lui laisse des jetons n'est pas « ramené au tapis »).
                if n > all_in_to && (legal.max_raise_to.is_some() || to_call >= self.stacks[seat]) {
                    warnings.push(RuleWarning::ClippedToAllIn { to: all_in_to });
                }
                match legal.min_raise_to.zip(legal.max_raise_to) {
                    None => Action::Call,
                    Some((_, max)) if n >= max => Action::AllIn,
                    Some((min, _)) => {
                        if n < min {
                            warnings.push(RuleWarning::RaiseBelowMinimum { min_to: min });
                        }
                        Action::RaiseTo(n)
                    }
                }
            }
        };
        let added = match normalized {
            Action::Fold => {
                self.folded[seat] = true;
                0
            }
            Action::Check => 0,
            Action::Call => self.put(seat, to_call),
            Action::AllIn => self.raise(seat, self.street_bet[seat] + self.stacks[seat]),
            Action::RaiseTo(n) => self.raise(seat, n),
        };
        self.to_act[seat] = false;
        let applied = Applied {
            seat,
            action: normalized,
            to: self.street_bet[seat],
            added,
            pot_before,
            warnings,
        };
        self.advance(seat);
        Ok(applied)
    }

    /// Phase `Board` → street suivante : ses enchères, ou directement les cartes suivantes (ou
    /// l'abattage) si au plus un joueur peut encore miser.
    pub fn deal(&mut self) -> Result<(), RuleError> {
        let Phase::Board { street, .. } = self.phase else {
            return Err(RuleError::NotDealing);
        };
        self.street = street;
        self.street_bet.iter_mut().for_each(|b| *b = 0);
        self.current_bet = 0;
        self.last_raise = self.bb;
        self.start_round((self.button + 1) % self.n());
        Ok(())
    }

    /// Mise à égaliser sur la street en cours.
    pub fn current_bet(&self) -> u32 {
        self.current_bet
    }

    /// Engagé par chaque siège sur la street en cours.
    pub fn street_bets(&self) -> &[u32] {
        &self.street_bet
    }

    /// Total des contributions non rendues.
    pub fn pot(&self) -> u32 {
        self.total.iter().sum()
    }

    pub fn stacks(&self) -> &[u32] {
        &self.stacks
    }

    /// Sièges non couchés, dans l'ordre des sièges.
    pub fn live_seats(&self) -> Vec<usize> {
        (0..self.n()).filter(|&s| !self.folded[s]).collect()
    }

    /// À 2 joueurs, le bouton est `Sb`.
    pub fn position_of(&self, seat: usize) -> Position {
        let n = self.n();
        match ((seat + n - self.button) % n, n) {
            (0, 2) => Position::Sb,
            (0, _) => Position::Btn,
            (1, 3) => Position::Sb,
            _ => Position::Bb,
        }
    }

    /// Pot principal puis pots annexes, par paliers de contribution des joueurs à tapis. La part
    /// non suivie de la plus grosse contribution est exclue (elle revient à son auteur).
    pub fn pots(&self) -> Vec<Pot> {
        let contrib = self.matched_contributions();
        let live = self.live_seats();
        let top = live.iter().map(|&s| contrib[s]).max().unwrap_or(0);
        let mut levels: Vec<u32> = live
            .iter()
            .filter(|&&s| self.stacks[s] == 0)
            .map(|&s| contrib[s])
            .chain([top])
            .collect();
        levels.sort_unstable();
        levels.dedup();
        let mut pots = Vec::new();
        let mut prev = 0;
        for level in levels {
            let amount: u32 = contrib.iter().map(|&c| c.min(level) - c.min(prev)).sum();
            let eligible: Vec<usize> = live
                .iter()
                .copied()
                .filter(|&s| self.stacks[s] > 0 || contrib[s] >= level)
                .collect();
            if amount > 0 {
                pots.push(Pot { amount, eligible });
            }
            prev = level;
        }
        pots
    }

    /// Tapis finaux, s'ils sont déterminés (spec § 4) : main finie par abandons (`outcome`
    /// ignoré), ou plus aucune enchère possible et chaque pot attribuable avec le résultat du
    /// héros (seul éligible ; héros gagnant ; à deux éligibles, perdant ou égalité). Égalité :
    /// partage, jeton impair au premier siège après le bouton.
    pub fn final_stacks(&self, hero: usize, outcome: Option<HeroOutcome>) -> Option<Vec<u32>> {
        let mut fin = self.stacks.clone();
        if self.phase == Phase::Finished {
            let winner = self.live_seats()[0];
            fin[winner] += self.pot();
            return Some(fin);
        }
        let betting_over = match self.phase {
            Phase::Showdown => true,
            Phase::Board { .. } => self.can_bet_count() <= 1,
            _ => false,
        };
        if !betting_over {
            return None;
        }
        // La part non suivie (s'il en reste) revient à son auteur.
        let matched = self.matched_contributions();
        for s in 0..self.n() {
            fin[s] += self.total[s] - matched[s];
        }
        for pot in self.pots() {
            let winners: Vec<usize> = match (pot.eligible.as_slice(), outcome?) {
                ([only], _) => vec![*only],
                (e, _) if !e.contains(&hero) => return None,
                (_, HeroOutcome::Won) => vec![hero],
                ([a, b], HeroOutcome::Lost) => vec![if *a == hero { *b } else { *a }],
                ([a, b], HeroOutcome::Tie) => vec![*a, *b],
                _ => return None,
            };
            let share = pot.amount / winners.len() as u32;
            for &w in &winners {
                fin[w] += share;
            }
            let odd = pot.amount - share * winners.len() as u32;
            if odd > 0 {
                let first = *winners
                    .iter()
                    .min_by_key(|&&w| self.after_button(w))
                    .unwrap();
                fin[first] += odd;
            }
        }
        Some(fin)
    }

    fn n(&self) -> usize {
        self.stacks.len()
    }

    /// Siège à `offset` places après le bouton.
    fn seat_at(&self, offset: usize) -> usize {
        (self.button + offset) % self.n()
    }

    /// Rang dans l'ordre « premier siège après le bouton » (le bouton est dernier).
    fn after_button(&self, seat: usize) -> usize {
        let n = self.n();
        (seat + n - self.button - 1) % n
    }

    fn can_bet(&self, seat: usize) -> bool {
        !self.folded[seat] && self.stacks[seat] > 0
    }

    fn can_bet_count(&self) -> usize {
        (0..self.n()).filter(|&s| self.can_bet(s)).count()
    }

    /// Total que `seat` peut atteindre en relançant, ou `None` s'il ne peut pas relancer. Un
    /// adversaire ne peut répondre à une relance que s'il peut dépasser la mise courante : un
    /// joueur qui ne peut que payer à tapis pour moins ne compte pas (comme pokerkit).
    fn raise_cap(&self, seat: usize) -> Option<u32> {
        let max = self.street_bet[seat] + self.stacks[seat];
        let someone_can_answer = (0..self.n()).any(|s| {
            s != seat && self.can_bet(s) && self.street_bet[s] + self.stacks[s] > self.current_bet
        });
        (max > self.current_bet && someone_can_answer).then_some(max)
    }

    /// Engage jusqu'à `amount` jetons de `seat` (plafonné au tapis) ; rend le montant engagé.
    fn put(&mut self, seat: usize, amount: u32) -> u32 {
        let added = amount.min(self.stacks[seat]);
        self.stacks[seat] -= added;
        self.street_bet[seat] += added;
        self.total[seat] += added;
        added
    }

    /// Relance à `to` (au-dessus de la mise courante, dans le tapis). Toute relance, même
    /// incomplète, rouvre les enchères (simplification de la spec § 4) ; seule une relance
    /// complète change la taille de référence de la relance minimale.
    fn raise(&mut self, seat: usize, to: u32) -> u32 {
        let added = self.put(seat, to - self.street_bet[seat]);
        let size = to - self.current_bet;
        if size >= self.last_raise {
            self.last_raise = size;
        }
        self.current_bet = to;
        for s in 0..self.n() {
            self.to_act[s] = s != seat && self.can_bet(s);
        }
        added
    }

    fn start_round(&mut self, first: usize) {
        for s in 0..self.n() {
            self.to_act[s] = self.can_bet(s);
        }
        self.advance_from(first);
    }

    fn advance(&mut self, seat: usize) {
        if self.live_seats().len() == 1 {
            self.return_uncalled();
            self.phase = Phase::Finished;
            return;
        }
        self.advance_from((seat + 1) % self.n());
    }

    /// Donne la parole au prochain joueur qui doit parler à partir de `from`, ou clôt la street.
    fn advance_from(&mut self, from: usize) {
        let n = self.n();
        let sole_bettor_matched = self.can_bet_count() <= 1
            && (0..n).all(|s| !self.can_bet(s) || self.street_bet[s] >= self.current_bet);
        if !sole_bettor_matched {
            let next = (0..n)
                .map(|i| (from + i) % n)
                .find(|&s| self.to_act[s] && self.can_bet(s));
            if let Some(seat) = next {
                self.phase = Phase::Betting { seat };
                return;
            }
        }
        self.end_round();
    }

    fn end_round(&mut self) {
        self.return_uncalled();
        self.to_act.iter_mut().for_each(|t| *t = false);
        self.phase = match self.street {
            Street::Preflop => Phase::Board {
                street: Street::Flop,
                cards: 3,
            },
            Street::Flop => Phase::Board {
                street: Street::Turn,
                cards: 1,
            },
            Street::Turn => Phase::Board {
                street: Street::River,
                cards: 1,
            },
            Street::River => Phase::Showdown,
        };
    }

    /// Contributions après retrait de la part non suivie de la plus grosse.
    fn matched_contributions(&self) -> Vec<u32> {
        let mut contrib = self.total.clone();
        let mut sorted = contrib.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let (first, second) = (sorted[0], sorted[1]);
        if first > second {
            let top = contrib.iter().position(|&c| c == first).unwrap();
            contrib[top] = second;
        }
        contrib
    }

    fn return_uncalled(&mut self) {
        let matched = self.matched_contributions();
        for s in 0..self.n() {
            let excess = self.total[s] - matched[s];
            if excess > 0 {
                self.total[s] -= excess;
                self.street_bet[s] -= excess;
                self.stacks[s] += excess;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn setup(stacks: &[u32], button: usize, sb: u32, bb: u32) -> HandSetup {
        HandSetup {
            stacks: stacks.to_vec(),
            button,
            sb,
            bb,
        }
    }

    fn hand(stacks: &[u32], button: usize, sb: u32, bb: u32) -> HandState {
        HandState::new(setup(stacks, button, sb, bb)).unwrap()
    }

    fn play(st: &mut HandState, actions: &[Action]) -> Vec<Applied> {
        actions.iter().map(|&a| st.apply(a).unwrap()).collect()
    }

    fn pot(amount: u32, eligible: &[usize]) -> Pot {
        Pot {
            amount,
            eligible: eligible.to_vec(),
        }
    }

    #[test]
    fn hu_blinds_and_order() {
        let st = hand(&[3600, 8000], 0, 200, 400);
        assert_eq!(st.phase(), Phase::Betting { seat: 0 });
        assert_eq!(st.stacks(), &[3400, 7600]);
        assert_eq!(
            st.legal(),
            Some(Legal {
                fold: true,
                check: false,
                call: Some(200),
                min_raise_to: Some(800),
                max_raise_to: Some(3600),
            })
        );
        assert_eq!(st.position_of(0), Position::Sb);
        assert_eq!(st.position_of(1), Position::Bb);
    }

    #[test]
    fn hu_jam_fold() {
        let mut st = hand(&[3600, 8000], 0, 200, 400);
        let applied = play(&mut st, &[Action::AllIn, Action::Fold]);
        assert_eq!(
            (applied[0].action, applied[0].to, applied[0].added),
            (Action::AllIn, 3600, 3400)
        );
        assert_eq!(st.phase(), Phase::Finished);
        assert_eq!(st.final_stacks(0, None), Some(vec![4000, 7600]));
    }

    #[test]
    fn hu_unequal_allin_call() {
        let mut st = hand(&[8000, 3600], 0, 200, 400);
        play(&mut st, &[Action::AllIn, Action::Call]);
        assert_eq!(st.pots(), vec![pot(7200, &[0, 1])]);
        assert_eq!(
            st.phase(),
            Phase::Board {
                street: Street::Flop,
                cards: 3
            }
        );
        assert_eq!(
            st.final_stacks(0, Some(HeroOutcome::Won)),
            Some(vec![11600, 0])
        );
        assert_eq!(
            st.final_stacks(0, Some(HeroOutcome::Lost)),
            Some(vec![4400, 7200])
        );
        assert_eq!(
            st.final_stacks(0, Some(HeroOutcome::Tie)),
            Some(vec![8000, 3600])
        );
        assert_eq!(st.final_stacks(0, None), None);
    }

    #[test]
    fn three_way_order() {
        let mut st = hand(&[5000; 3], 0, 50, 100);
        let preflop = play(&mut st, &[Action::Call, Action::Call, Action::Check]);
        assert_eq!(
            preflop.iter().map(|a| a.seat).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(
            st.phase(),
            Phase::Board {
                street: Street::Flop,
                cards: 3
            }
        );
        st.deal().unwrap();
        assert_eq!(st.street(), Street::Flop);
        let flop = play(&mut st, &[Action::Check, Action::Check, Action::Check]);
        assert_eq!(
            flop.iter().map(|a| a.seat).collect::<Vec<_>>(),
            vec![1, 2, 0]
        );
        assert_eq!(
            [st.position_of(0), st.position_of(1), st.position_of(2)],
            [Position::Btn, Position::Sb, Position::Bb]
        );
    }

    #[test]
    fn main_a() {
        use Action::*;
        let mut st = hand(&[6400, 4150, 9800], 0, 100, 200);
        let mut pots_before = Vec::new();
        play(&mut st, &[RaiseTo(450), Fold, Call]);
        for (street, actions) in [
            (Street::Flop, vec![Check, RaiseTo(350), Call]),
            (Street::Turn, vec![Check, Check]),
            (Street::River, vec![RaiseTo(900), Call]),
        ] {
            assert!(matches!(st.phase(), Phase::Board { street: s, .. } if s == street));
            st.deal().unwrap();
            let applied = play(&mut st, &actions);
            assert_eq!(applied[0].seat, 2, "Marc parle en premier au {street:?}");
            pots_before.push(applied[0].pot_before);
        }
        assert_eq!(pots_before, vec![1000, 1700, 1700]);
        assert_eq!(st.phase(), Phase::Showdown);
        assert_eq!(st.pot(), 3500);
        assert_eq!(st.live_seats(), vec![0, 2]);
        assert_eq!(
            st.final_stacks(0, Some(HeroOutcome::Won)),
            Some(vec![8200, 4050, 8100])
        );
    }

    #[test]
    fn side_pots() {
        let mut st = hand(&[1000, 3000, 5000], 0, 50, 100);
        play(&mut st, &[Action::AllIn, Action::AllIn, Action::Call]);
        assert_eq!(st.pots(), vec![pot(3000, &[0, 1, 2]), pot(4000, &[1, 2])]);
        assert_eq!(st.final_stacks(0, Some(HeroOutcome::Won)), None);
        assert_eq!(
            st.final_stacks(2, Some(HeroOutcome::Won)),
            Some(vec![0, 0, 9000])
        );
    }

    #[test]
    fn short_small_blind() {
        let st = hand(&[150, 8000], 0, 200, 400);
        assert_eq!(
            st.phase(),
            Phase::Board {
                street: Street::Flop,
                cards: 3
            }
        );
        assert_eq!(st.stacks(), &[0, 7850]);
        assert_eq!(st.pot(), 300);
    }

    #[test]
    fn short_big_blind() {
        let st = hand(&[8000, 300], 0, 200, 400);
        assert_eq!(st.stacks(), &[7800, 0]);
        assert_eq!(st.legal().unwrap().call, Some(100));
    }

    #[test]
    fn min_raise_tracking() {
        let mut st = hand(&[10000; 2], 0, 100, 200);
        st.apply(Action::RaiseTo(600)).unwrap();
        assert_eq!(st.legal().unwrap().min_raise_to, Some(1000));
    }

    #[test]
    fn warnings() {
        let mut st = hand(&[10000; 2], 0, 200, 400);
        let a = st.apply(Action::RaiseTo(500)).unwrap();
        assert_eq!(
            a.warnings,
            vec![RuleWarning::RaiseBelowMinimum { min_to: 800 }]
        );
        assert_eq!((a.action, a.to), (Action::RaiseTo(500), 500));

        let mut st = hand(&[10000; 2], 0, 200, 400);
        let a = st.apply(Action::RaiseTo(99999)).unwrap();
        assert_eq!(a.warnings, vec![RuleWarning::ClippedToAllIn { to: 10000 }]);
        assert_eq!((a.action, a.to, a.added), (Action::AllIn, 10000, 9800));

        let mut st = hand(&[10000; 2], 0, 200, 400);
        play(&mut st, &[Action::Call]);
        assert!(!st.legal().unwrap().fold);
        let a = st.apply(Action::Fold).unwrap();
        assert_eq!(a.warnings, vec![RuleWarning::FoldInsteadOfCheck]);
        assert_eq!(st.phase(), Phase::Finished);
        assert_eq!(st.final_stacks(0, None), Some(vec![10400, 9600]));
    }

    #[test]
    fn errors() {
        let mut st = hand(&[10000; 2], 0, 200, 400);
        assert_eq!(
            st.apply(Action::Check),
            Err(RuleError::CannotCheck { to_call: 200 })
        );
        assert_eq!(
            st.apply(Action::RaiseTo(400)),
            Err(RuleError::RaiseTooSmall { current: 400 })
        );
        st.apply(Action::Call).unwrap();
        assert_eq!(st.apply(Action::Call), Err(RuleError::NothingToCall));
        st.apply(Action::Check).unwrap();
        assert_eq!(st.apply(Action::Check), Err(RuleError::NotBetting));
        assert_eq!(
            st.phase(),
            Phase::Board {
                street: Street::Flop,
                cards: 3
            }
        );
        st.deal().unwrap();
        assert_eq!(st.deal(), Err(RuleError::NotDealing));
        assert_eq!(
            st.apply(Action::RaiseTo(0)),
            Err(RuleError::RaiseTooSmall { current: 0 })
        );
    }

    #[test]
    fn bad_setup() {
        for s in [
            setup(&[1000], 0, 50, 100),
            setup(&[1000; 4], 0, 50, 100),
            setup(&[1000, 0], 0, 50, 100),
            setup(&[1000, 1000], 0, 200, 100),
            setup(&[1000, 1000], 2, 50, 100),
            setup(&[1000, 1000], 0, 0, 0),
            setup(&[u32::MAX, 1], 0, 50, 100),
        ] {
            assert!(
                matches!(HandState::new(s.clone()), Err(RuleError::BadSetup(_))),
                "{s:?}"
            );
        }
    }

    #[test]
    fn all_in_players_skip_betting() {
        let mut st = hand(&[1000, 1000, 5000], 0, 50, 100);
        play(&mut st, &[Action::AllIn, Action::AllIn, Action::Call]);
        for street in [Street::Flop, Street::Turn, Street::River] {
            let cards = if street == Street::Flop { 3 } else { 1 };
            assert_eq!(st.phase(), Phase::Board { street, cards });
            assert_eq!(st.legal(), None);
            st.deal().unwrap();
        }
        assert_eq!(st.phase(), Phase::Showdown);
        assert_eq!(st.stacks(), &[0, 0, 4000]);
        assert_eq!(st.pots(), vec![pot(3000, &[0, 1, 2])]);
        assert_eq!(
            st.final_stacks(1, Some(HeroOutcome::Won)),
            Some(vec![0, 3000, 4000])
        );
        assert_eq!(st.final_stacks(1, Some(HeroOutcome::Lost)), None);
    }

    #[test]
    fn call_or_jam_that_cannot_raise_is_a_call() {
        // Siège 1 n'a que 300 face à un tapis de 3 600 : son tapis est un call.
        let mut st = hand(&[3600, 700], 0, 200, 400);
        st.apply(Action::AllIn).unwrap();
        let a = st.apply(Action::AllIn).unwrap();
        assert_eq!((a.action, a.to, a.added), (Action::Call, 700, 300));
        assert_eq!(st.stacks(), &[2900, 0]);
        // La grosse blinde est à tapis pour moins : le petit blindeur ne peut que payer ou passer.
        let mut st = hand(&[8000, 300], 0, 200, 400);
        let legal = st.legal().unwrap();
        assert_eq!((legal.min_raise_to, legal.max_raise_to), (None, None));
        let a = st.apply(Action::AllIn).unwrap();
        assert_eq!((a.action, a.to, a.added), (Action::Call, 300, 100));
        assert_eq!(
            st.phase(),
            Phase::Board {
                street: Street::Flop,
                cards: 3
            }
        );
    }

    #[test]
    fn no_raise_when_the_only_opponent_left_cannot_cover_the_bet() {
        // Différentiel pokerkit (main 250) : le bouton relance à 42 et garde 6 jetons, la SB fait
        // tapis à 498. La BB ne peut que payer : le seul adversaire qui peut encore miser n'a pas
        // de quoi dépasser 498, il ne pourrait pas répondre à une relance.
        let mut st = hand(&[48, 498, 750], 0, 6, 12);
        play(&mut st, &[Action::RaiseTo(42), Action::AllIn]);
        assert_eq!(st.phase(), Phase::Betting { seat: 2 });
        let legal = st.legal().unwrap();
        assert_eq!(legal.call, Some(486));
        assert_eq!((legal.min_raise_to, legal.max_raise_to), (None, None));
        let a = st.apply(Action::AllIn).unwrap();
        assert_eq!((a.action, a.to, a.added), (Action::Call, 498, 486));
        let a = st.apply(Action::Call).unwrap();
        assert_eq!((a.seat, a.to, a.added), (0, 48, 6));
        assert_eq!(st.stacks(), &[0, 0, 252]);
        assert_eq!(
            st.phase(),
            Phase::Board {
                street: Street::Flop,
                cards: 3
            }
        );
    }

    #[test]
    fn raise_that_becomes_a_call_reports_a_true_amount() {
        // Personne ne peut répondre et le joueur garde des jetons : simple call, sans avertissement.
        let mut st = hand(&[8000, 300], 0, 200, 400);
        let a = st.apply(Action::RaiseTo(9000)).unwrap();
        assert_eq!((a.action, a.to, a.added), (Action::Call, 300, 100));
        assert_eq!(a.warnings, vec![]);
        // Le call le met à tapis : le montant signalé est celui réellement atteint.
        let mut st = hand(&[3600, 700], 0, 200, 400);
        st.apply(Action::AllIn).unwrap();
        let a = st.apply(Action::RaiseTo(5000)).unwrap();
        assert_eq!((a.action, a.to, a.added), (Action::Call, 700, 300));
        assert_eq!(a.warnings, vec![RuleWarning::ClippedToAllIn { to: 700 }]);
    }

    #[test]
    fn hand_state_serde_round_trip() {
        let mut st = hand(&[6400, 4150, 9800], 0, 100, 200);
        st.apply(Action::RaiseTo(450)).unwrap();
        let json = serde_json::to_string(&st).unwrap();
        assert_eq!(serde_json::from_str::<HandState>(&json).unwrap(), st);
        assert_eq!(
            (st.current_bet(), st.street_bets()),
            (450, &[450, 100, 200][..])
        );
    }

    #[test]
    fn incomplete_all_in_reopens_without_changing_min_raise() {
        let mut st = hand(&[10000, 800, 10000], 0, 50, 100);
        st.apply(Action::RaiseTo(600)).unwrap(); // relance de 500
        let a = st.apply(Action::AllIn).unwrap(); // tapis incomplet à 800
        assert_eq!((a.action, a.to, a.warnings.len()), (Action::AllIn, 800, 0));
        st.apply(Action::Call).unwrap();
        // Le bouton doit reparler ; relance minimale : 800 + 500.
        assert_eq!(st.phase(), Phase::Betting { seat: 0 });
        assert_eq!(st.legal().unwrap().min_raise_to, Some(1300));
    }

    #[test]
    fn two_way_showdown_after_fold_three_handed() {
        // Main A, héros perdant : le pot entier va à Marc.
        use Action::*;
        let mut st = hand(&[6400, 4150, 9800], 0, 100, 200);
        play(&mut st, &[RaiseTo(450), Fold, Call]);
        for actions in [
            vec![Check, RaiseTo(350), Call],
            vec![Check, Check],
            vec![RaiseTo(900), Call],
        ] {
            st.deal().unwrap();
            play(&mut st, &actions);
        }
        assert_eq!(
            st.final_stacks(0, Some(HeroOutcome::Lost)),
            Some(vec![4700, 4050, 11600])
        );
        assert_eq!(
            st.final_stacks(0, Some(HeroOutcome::Tie)),
            Some(vec![6450, 4050, 9850])
        );
        assert_eq!(st.final_stacks(1, Some(HeroOutcome::Lost)), None);
    }

    #[test]
    fn tie_odd_chip_goes_first_after_button() {
        // Le bouton paie, la SB passe (pot impair de 5), la BB checke, puis tout le monde checke.
        let tie = |button: usize, hero: usize| {
            let mut st = hand(&[1000; 3], button, 1, 2);
            play(&mut st, &[Action::Call, Action::Fold, Action::Check]);
            for _ in 0..3 {
                st.deal().unwrap();
                play(&mut st, &[Action::Check, Action::Check]);
            }
            assert_eq!(st.phase(), Phase::Showdown);
            assert_eq!(st.pot(), 5);
            st.final_stacks(hero, Some(HeroOutcome::Tie))
        };
        // Bouton 0 : sièges 0 et 2 à l'abattage, le premier après le bouton est le siège 2.
        assert_eq!(tie(0, 0), Some(vec![1000, 999, 1001]));
        // Bouton 2 : sièges 2 et 1 à l'abattage, le premier après le bouton est le siège 1.
        assert_eq!(tie(2, 2), Some(vec![999, 1001, 1000]));
    }

    #[test]
    fn serde_round_trip() {
        let a = Applied {
            seat: 1,
            action: Action::RaiseTo(450),
            to: 450,
            added: 450,
            pot_before: 300,
            warnings: vec![RuleWarning::ClippedToAllIn { to: 450 }],
        };
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Applied>(&json).unwrap(), a);
    }

    /// Choisit une action légale d'après `c` : passer, checker, payer, relancer entre min et max, tapis.
    fn pick_legal(legal: &Legal, c: u32) -> Action {
        let mut options = Vec::new();
        if legal.fold {
            options.push(Action::Fold);
        }
        if legal.check {
            options.push(Action::Check);
        }
        if legal.call.is_some() {
            options.push(Action::Call);
        }
        if let (Some(min), Some(max)) = (legal.min_raise_to, legal.max_raise_to) {
            let span = max - min + 1;
            options.push(Action::RaiseTo(min + (c / 8) % span));
            options.push(Action::AllIn);
        }
        options[c as usize % options.len()]
    }

    fn arb_setup() -> impl Strategy<Value = HandSetup> {
        (
            prop::collection::vec(1u32..=20_000, 2..=3),
            0usize..3,
            prop::sample::select(vec![(25u32, 50u32), (100, 200), (200, 400), (100, 300)]),
        )
            .prop_map(|(stacks, button, (sb, bb))| HandSetup {
                button: button % stacks.len(),
                stacks,
                sb,
                bb,
            })
    }

    proptest! {
        #[test]
        fn chips_are_conserved(setup in arb_setup(), choices in proptest::collection::vec(any::<u32>(), 0..40)) {
            let total: u32 = setup.stacks.iter().sum();
            let mut st = HandState::new(setup).unwrap();
            for c in choices {
                match st.phase() {
                    Phase::Betting { .. } => { st.apply(pick_legal(&st.legal().unwrap(), c)).unwrap(); }
                    Phase::Board { .. } => st.deal().unwrap(),
                    _ => break,
                }
                prop_assert_eq!(st.stacks().iter().sum::<u32>() + st.pot(), total);
            }
            // Hors enchères, les mises non suivies sont rendues : les pots couvrent tout le pot.
            let in_pots: u32 = st.pots().iter().map(|p| p.amount).sum();
            if matches!(st.phase(), Phase::Betting { .. }) {
                prop_assert!(in_pots <= st.pot());
            } else {
                prop_assert_eq!(in_pots, st.pot());
            }
            for hero in 0..st.stacks().len() {
                for outcome in [HeroOutcome::Won, HeroOutcome::Lost, HeroOutcome::Tie] {
                    if let Some(fin) = st.final_stacks(hero, Some(outcome)) {
                        prop_assert_eq!(fin.iter().sum::<u32>(), total);
                    }
                }
            }
        }
    }
}
