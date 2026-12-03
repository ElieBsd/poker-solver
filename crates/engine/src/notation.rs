//! Notation de saisie d'une main au clavier (spec § 5). `parse_line` lit la ligne caractère par
//! caractère en pilotant le moteur de règles : l'état de la main décide du sens de chaque
//! caractère (§ 5.3). Elle rend les diagnostics (messages de la spec § 5.5), la forme canonique
//! (§ 5.6), ce qui est attendu ensuite et l'enregistrement de la main, complété en fin de ligne
//! (§ 5.4). Sans feature : sert au serveur et est destinée au navigateur (WebAssembly, tâche 10),
//! où elle tourne à chaque frappe.

use serde::{Deserialize, Serialize};

use crate::cards::Card;
use crate::classes::{class_combos, class_from_label};
use crate::rules::{
    Action, HandSetup, HandState, HeroOutcome, Legal, Phase, Position, RuleError, RuleWarning,
    Street,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Level {
    pub sb: u32,
    pub bb: u32,
}

/// Contexte de session pour la main à saisir : joueurs dans l'ordre des sièges, tapis courants,
/// niveaux et bouton par défaut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionCtx {
    pub players: Vec<String>,
    pub hero: usize,
    pub stacks: Vec<u32>,
    pub levels: Vec<Level>,
    pub level_index: usize,
    pub default_button: usize,
}

/// Action d'un siège. `action` est l'action normalisée par le moteur de règles ; `to` : total
/// engagé sur la street après l'action ; `added` : jetons ajoutés ; `implicit` : complétion de fin
/// de ligne (absente de la forme canonique).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ActionRecord {
    pub seat: usize,
    pub action: Action,
    pub to: u32,
    pub added: u32,
    pub implicit: bool,
}

/// Une street : `board` ne contient que les cartes nouvelles de cette street (vide au préflop) ;
/// `pot_before` : pot avant la première action (au préflop, la somme des blindes postées).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StreetRecord {
    pub street: Street,
    pub board: Vec<Card>,
    pub pot_before: u32,
    pub actions: Vec<ActionRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VillainCards {
    pub seat: usize,
    pub cards: [Card; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HandRecord {
    pub players: Vec<String>,
    pub hero: usize,
    pub button: usize,
    pub sb: u32,
    pub bb: u32,
    pub start_stacks: Vec<u32>,
    pub hero_cards: [Card; 2],
    pub suits_assumed: bool,
    pub streets: Vec<StreetRecord>,
    pub villain_cards: Vec<VillainCards>,
    pub outcome: Option<HeroOutcome>,
    pub final_stacks: Option<Vec<u32>>,
    pub truncated: bool,
    pub saw_flop_3way: bool,
    pub level_override: Option<Level>,
}

/// Ce que l'automate attend à la fin du texte tapé (avant les complétions implicites).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Expect {
    HeroCards,
    Action { seat: usize, legal: Legal, pot: u32 },
    Board { street: Street, missing: u8 },
    Outcome,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Severity {
    Error,
    Warning,
}

/// `start..end` : plage d'indices de caractères (pas d'octets) dans la ligne tapée.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Diagnostic {
    pub severity: Severity,
    pub start: usize,
    pub end: usize,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ParseResult {
    pub can_save: bool,
    pub canonical: String,
    pub record: Option<HandRecord>,
    pub expect: Expect,
    pub diagnostics: Vec<Diagnostic>,
}

/// Analyse une ligne. L'analyse s'arrête à la première erreur (`record` vaut alors `None`,
/// `expect` décrit l'état où l'erreur s'est produite). Une ligne qui finit au milieu d'un jeton
/// (carte incomplète…) n'a pas d'erreur mais n'est pas enregistrable.
pub fn parse_line(ctx: &SessionCtx, line: &str) -> ParseResult {
    let mut p = Parser::new(ctx, line);
    p.run();
    p.finish()
}

const RANKS: &str = "23456789tjqka";
const SUITS: &str = "shdc";
/// Caractères qui ont un sens dans au moins un état (hors séparateurs).
const KNOWN: &str = "0123456789tjqkashdcfxpbgmvnore,.";
/// Plafond des montants d'entête (la somme des tapis doit tenir dans un `u32`).
const MAX_HEADER_AMOUNT: u32 = 1_000_000_000;

fn rank_of(c: char) -> Option<u8> {
    RANKS.find(c).map(|i| i as u8)
}

fn suit_of(c: char) -> Option<u8> {
    SUITS.find(c).map(|i| i as u8)
}

fn is_separator(c: char) -> bool {
    c.is_whitespace() || c == '/'
}

fn rank_text(rank: u8) -> char {
    RANKS.as_bytes()[rank as usize].to_ascii_uppercase() as char
}

/// Jetons au format français : espace fine insécable (U+202F) pour les milliers.
fn chips(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(ch);
    }
    out
}

fn action_text(a: Action) -> String {
    match a {
        Action::Fold => "f".into(),
        Action::Check => "x".into(),
        Action::Call => "c".into(),
        Action::AllIn => "a".into(),
        Action::RaiseTo(n) => n.to_string(),
    }
}

/// `num / den × mult`, arrondi au jeton le plus proche (moitié vers le haut), saturé à `u32`.
fn round_chips(num: u128, den: u128, mult: u128) -> u32 {
    let scaled = num
        .saturating_mul(mult)
        .saturating_mul(2)
        .saturating_add(den);
    (scaled / den.saturating_mul(2)).min(u32::MAX as u128) as u32
}

/// Cartes du héros : explicites, ou classe abrégée (`ajo`, `k9s`, `99`) aux couleurs supposées.
enum HeroHand {
    Cards([Card; 2]),
    Class {
        class: usize,
        label: String,
        start: usize,
        end: usize,
    },
}

/// Flop abrégé (`k72r`, `k72m`) aux couleurs supposées.
struct FlopShape {
    ranks: [u8; 3],
    mono: bool,
    label: String,
    start: usize,
    end: usize,
}

struct Parser<'a> {
    ctx: &'a SessionCtx,
    /// Ligne telle que tapée (pour citer un caractère) et en minuscules (pour la lire).
    typed: Vec<char>,
    chars: Vec<char>,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
    failed: bool,
    /// La ligne finit au milieu d'un jeton.
    partial: bool,
    any_token: bool,
    // Entête.
    header_done: bool,
    position: Option<Position>,
    hero_stack: Option<u32>,
    villain_stacks: Vec<u32>,
    level_override: Option<Level>,
    // Main.
    setup: Option<HandSetup>,
    st: Option<HandState>,
    hero_first: Option<Card>,
    hero: Option<HeroHand>,
    /// Cartes tapées explicitement (contrôle des doublons).
    explicit: Vec<Card>,
    streets: Vec<StreetRecord>,
    flop_shape: Option<FlopShape>,
    /// Cartes déjà lues de la street attendue.
    pending: Vec<Card>,
    villain_cards: Vec<VillainCards>,
    villain_pending: Option<(usize, Vec<Card>)>,
    /// Un jeton d'abattage a été lu (plus de cartes de board ensuite).
    showdown: bool,
    outcome: Option<HeroOutcome>,
    /// Joueurs non couchés à la clôture du préflop.
    preflop_live: Option<usize>,
    /// Forme canonique par segment : `[0]` = héros et actions préflop, puis une entrée par street
    /// (board puis actions).
    canon: Vec<Vec<String>>,
}

impl<'a> Parser<'a> {
    fn new(ctx: &'a SessionCtx, line: &str) -> Parser<'a> {
        let typed: Vec<char> = line.chars().collect();
        Parser {
            ctx,
            chars: typed.iter().map(|c| c.to_ascii_lowercase()).collect(),
            typed,
            pos: 0,
            diagnostics: Vec::new(),
            failed: false,
            partial: false,
            any_token: false,
            header_done: false,
            position: None,
            hero_stack: None,
            villain_stacks: Vec::new(),
            level_override: None,
            setup: None,
            st: None,
            hero_first: None,
            hero: None,
            explicit: Vec::new(),
            streets: Vec::new(),
            flop_shape: None,
            pending: Vec::new(),
            villain_cards: Vec::new(),
            villain_pending: None,
            showdown: false,
            outcome: None,
            preflop_live: None,
            canon: vec![Vec::new()],
        }
    }

    fn n(&self) -> usize {
        self.ctx.players.len()
    }

    fn st(&self) -> &HandState {
        self.st.as_ref().expect("main commencée")
    }

    fn get(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    /// Indice du premier caractère non séparateur à partir de `i` : les séparateurs sont ignorés
    /// à l'intérieur des jetons de cartes et d'entête (spec § 5.1). Seuls les nombres (et un `p`
    /// nu) s'arrêtent à un séparateur.
    fn next_sig(&self, i: usize) -> Option<usize> {
        (i..self.chars.len()).find(|&k| !is_separator(self.chars[k]))
    }

    /// Caractère significatif suivant `i` exclu, avec son indice.
    fn sig_after(&self, i: usize) -> Option<(usize, char)> {
        self.next_sig(i + 1).map(|k| (k, self.chars[k]))
    }

    fn ctx_is_valid(&self) -> bool {
        let c = self.ctx;
        let n = c.players.len();
        (2..=3).contains(&n)
            && c.stacks.len() == n
            && c.hero < n
            && c.default_button < n
            && c.level_index < c.levels.len()
    }

    fn run(&mut self) {
        if !self.ctx_is_valid() {
            self.fail(
                0,
                0,
                "contexte_invalide",
                "Contexte de session invalide".into(),
            );
            return;
        }
        while !self.failed && !self.partial {
            while self.get(self.pos).is_some_and(is_separator) {
                self.pos += 1;
            }
            if self.pos >= self.chars.len() {
                break;
            }
            if !self.header_done {
                self.header_token();
            } else if self.hero.is_none() {
                self.any_token = true;
                self.hero_token();
            } else {
                self.play_token();
            }
        }
    }

    // --- Diagnostics -----------------------------------------------------------------------

    fn push(&mut self, severity: Severity, start: usize, end: usize, code: &str, message: String) {
        self.diagnostics.push(Diagnostic {
            severity,
            start,
            end,
            code: code.into(),
            message,
        });
    }

    fn fail(&mut self, start: usize, end: usize, code: &str, message: String) {
        self.push(Severity::Error, start, end, code, message);
        self.failed = true;
    }

    /// Erreur `code` sur le jeton `start..=at`, `at` étant le caractère fautif. Un caractère qui
    /// n'a de sens nulle part donne `jeton_inconnu` sur lui seul ; un séparateur est exclu de la
    /// plage.
    fn bad(&mut self, start: usize, at: usize, code: &str) {
        let c = self.chars[at];
        if !is_separator(c) && !KNOWN.contains(c) {
            return self.unknown(at);
        }
        let end = if is_separator(c) { at } else { at + 1 };
        let message = match code {
            "carte_invalide" => "Carte attendue (ex. as, kh)",
            "action_inattendue" => "Plus aucune action possible ici",
            "montant_invalide" => "Montant invalide",
            _ => return self.unknown(at),
        };
        self.fail(start, end, code, message.into());
    }

    fn unknown(&mut self, at: usize) {
        let message = format!("Caractère non reconnu : {}", self.typed[at]);
        self.fail(at, at + 1, "jeton_inconnu", message);
    }

    // --- Entête ------------------------------------------------------------------------------

    fn header_token(&mut self) {
        let start = self.pos;
        let c = self.chars[start];
        match c {
            'b' | 's' | 'g' => {
                self.any_token = true;
                self.position = Some(match c {
                    'b' => Position::Btn,
                    's' => Position::Sb,
                    _ => Position::Bb,
                });
                self.pos += 1;
            }
            'm' | 'v' | 'n' => {
                self.any_token = true;
                if c == 'v' && self.villain_stacks.len() + 1 >= self.n() {
                    return self.unknown(start);
                }
                let Some((digits, d0)) = self.sig_after(start) else {
                    self.partial = true;
                    return;
                };
                if !d0.is_ascii_digit() {
                    return self.bad(start, start, "montant_invalide");
                }
                self.pos = digits;
                let mut value: Option<u32> = Some(0);
                while let Some(d) = self.get(self.pos).and_then(|ch| ch.to_digit(10)) {
                    value = value.and_then(|v| v.checked_mul(10)?.checked_add(d));
                    self.pos += 1;
                }
                let Some(v) = value.filter(|&v| (1..=MAX_HEADER_AMOUNT).contains(&v)) else {
                    return self.fail(
                        start,
                        self.pos,
                        "montant_invalide",
                        "Montant invalide".into(),
                    );
                };
                match c {
                    'm' => self.hero_stack = Some(v),
                    'v' => self.villain_stacks.push(v),
                    _ => {
                        let known = self.ctx.levels.iter().find(|l| l.bb == v).copied();
                        let level = known.unwrap_or(Level { sb: v / 2, bb: v });
                        if known.is_none() {
                            let message = format!(
                                "Niveau {}/{} absent de la session : utilisé pour cette main",
                                chips(level.sb),
                                chips(level.bb)
                            );
                            self.push(
                                Severity::Warning,
                                start,
                                self.pos,
                                "niveau_inconnu",
                                message,
                            );
                        }
                        self.level_override = Some(level);
                    }
                }
            }
            _ => {
                self.header_done = true;
                self.start_hand();
            }
        }
    }

    /// Siège du bouton : d'après la position tapée, sinon le bouton par défaut de la session.
    fn button(&self) -> usize {
        let (hero, n) = (self.ctx.hero, self.n());
        match self.position {
            None => self.ctx.default_button,
            Some(Position::Btn) => hero,
            Some(Position::Sb) if n == 2 => hero,
            Some(Position::Sb) => (hero + n - 1) % n,
            Some(Position::Bb) => (hero + 1) % n,
        }
    }

    fn start_hand(&mut self) {
        let (hero, n) = (self.ctx.hero, self.n());
        let level = self
            .level_override
            .unwrap_or(self.ctx.levels[self.ctx.level_index]);
        let mut stacks = self.ctx.stacks.clone();
        if let Some(m) = self.hero_stack {
            stacks[hero] = m;
        }
        for (i, &v) in self.villain_stacks.iter().enumerate() {
            stacks[(hero + 1 + i) % n] = v;
        }
        let setup = HandSetup {
            stacks,
            button: self.button(),
            sb: level.sb,
            bb: level.bb,
        };
        match HandState::new(setup.clone()) {
            Ok(st) => {
                self.streets.push(StreetRecord {
                    street: Street::Preflop,
                    board: Vec::new(),
                    pot_before: st.pot(),
                    actions: Vec::new(),
                });
                self.st = Some(st);
                self.setup = Some(setup);
                self.note_phase();
            }
            Err(_) => self.fail(
                0,
                self.pos,
                "contexte_invalide",
                "Contexte de session invalide".into(),
            ),
        }
    }

    // --- Cartes ------------------------------------------------------------------------------

    /// Carte explicite (rang + couleur) à la position courante ; `None` si la ligne finit au
    /// milieu ou en cas d'erreur (drapeaux posés).
    fn read_card(&mut self) -> Option<Card> {
        let start = self.pos;
        let Some(rank) = rank_of(self.chars[start]) else {
            self.bad(start, start, "carte_invalide");
            return None;
        };
        let Some((at, c2)) = self.sig_after(start) else {
            self.partial = true;
            return None;
        };
        let Some(suit) = suit_of(c2) else {
            self.bad(start, at, "carte_invalide");
            return None;
        };
        let card = Card::new(rank, suit);
        if self.explicit.contains(&card) {
            let message = format!("Carte déjà utilisée : {card}");
            self.fail(start, at + 1, "carte_double", message);
            return None;
        }
        self.explicit.push(card);
        self.pos = at + 1;
        Some(card)
    }

    fn hero_token(&mut self) {
        let start = self.pos;
        if let Some(first) = self.hero_first {
            if let Some(second) = self.read_card() {
                self.hero = Some(HeroHand::Cards([first, second]));
                self.canon[0].push(format!("{first}{second}"));
            }
            return;
        }
        let Some(r1) = rank_of(self.chars[start]) else {
            return self.bad(start, start, "carte_invalide");
        };
        let Some((i2, c2)) = self.sig_after(start) else {
            self.partial = true;
            return;
        };
        if suit_of(c2).is_some() {
            self.hero_first = self.read_card();
            return;
        }
        let Some(r2) = rank_of(c2) else {
            return self.bad(start, i2, "carte_invalide");
        };
        let (hi, lo) = (r1.max(r2), r1.min(r2));
        let (suffix, end) = if hi == lo {
            ("", i2 + 1)
        } else {
            match self.sig_after(i2) {
                None => {
                    self.partial = true;
                    return;
                }
                Some((i3, 's')) => ("s", i3 + 1),
                Some((i3, 'o')) => ("o", i3 + 1),
                Some(_) => {
                    return self.fail(
                        start,
                        i2 + 1,
                        "suited_manquant",
                        "Précise s (assorties) ou o (dépareillées)".into(),
                    );
                }
            }
        };
        let label = format!("{}{}{suffix}", rank_text(hi), rank_text(lo));
        let class = class_from_label(&label).expect("étiquette de classe valide");
        self.pos = end;
        self.canon[0].push(label.clone());
        self.hero = Some(HeroHand::Class {
            class,
            label,
            start,
            end,
        });
    }

    // --- Jeu ---------------------------------------------------------------------------------

    fn play_token(&mut self) {
        if self.villain_pending.is_some() {
            return self.villain_card();
        }
        let phase = self.st().phase();
        if self.outcome.is_some() || phase == Phase::Finished {
            return self.bad(self.pos, self.pos, "action_inattendue");
        }
        if self.showdown || phase == Phase::Showdown {
            return self.showdown_token();
        }
        match phase {
            Phase::Betting { seat } => self.betting_token(seat),
            Phase::Board { street, cards } => self.board_token(street, cards),
            Phase::Showdown | Phase::Finished => unreachable!(),
        }
    }

    fn betting_token(&mut self, seat: usize) {
        let start = self.pos;
        let simple = match self.chars[start] {
            'f' => Some(Action::Fold),
            'x' => Some(Action::Check),
            'c' => Some(Action::Call),
            'a' => Some(Action::AllIn),
            _ => None,
        };
        let parsed = match (simple, self.chars[start]) {
            (Some(a), _) => Some((a, start + 1)),
            (None, '0'..='9') => self.read_amount(),
            (None, 'p') => Some(self.read_pot(seat)),
            _ => return self.unknown(start),
        };
        let Some((action, end)) = parsed else {
            return;
        };
        self.pos = end;
        self.apply(action, start, end);
    }

    /// `nombre [k | b]` : jetons, milliers ou grosses blindes, arrondi au jeton le plus proche.
    fn read_amount(&mut self) -> Option<(Action, usize)> {
        let mut i = self.pos;
        let (mut num, mut den): (u128, u128) = (0, 1);
        while let Some(d) = self.get(i).and_then(|c| c.to_digit(10)) {
            num = num.saturating_mul(10).saturating_add(d as u128);
            i += 1;
        }
        if matches!(self.get(i), Some(',' | '.')) {
            match self.get(i + 1) {
                None => {
                    self.partial = true;
                    return None;
                }
                Some(c) if c.is_ascii_digit() => {
                    i += 1;
                    while let Some(d) = self.get(i).and_then(|c| c.to_digit(10)) {
                        if den < 1_000_000_000_000 {
                            num = num.saturating_mul(10).saturating_add(d as u128);
                            den *= 10;
                        }
                        i += 1;
                    }
                }
                Some(_) => {}
            }
        }
        let mult = match self.get(i) {
            Some('k') => 1000,
            Some('b') => self.setup.as_ref().expect("main commencée").bb as u128,
            _ => 1,
        };
        if mult != 1 {
            i += 1;
        }
        Some((Action::RaiseTo(round_chips(num, den, mult)), i))
    }

    /// `p [entier]` : mise de `pct` % du pot ; face à une mise, relance à
    /// `mise_courante + pct × (pot + montant_à_payer)`.
    fn read_pot(&self, seat: usize) -> (Action, usize) {
        let mut i = self.pos + 1;
        let mut pct: Option<u128> = None;
        while let Some(d) = self.get(i).and_then(|c| c.to_digit(10)) {
            pct = Some(
                pct.unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(d as u128),
            );
            i += 1;
        }
        let st = self.st();
        let to_call = st.current_bet() - st.street_bets()[seat];
        let base = st.pot() as u128 + to_call as u128;
        let to = (st.current_bet() as u128)
            .saturating_add(round_chips(pct.unwrap_or(100).saturating_mul(base), 100, 1) as u128)
            .min(u32::MAX as u128) as u32;
        (Action::RaiseTo(to), i)
    }

    fn apply(&mut self, action: Action, start: usize, end: usize) {
        let result = self.st.as_mut().expect("main commencée").apply(action);
        let applied = match result {
            Ok(a) => a,
            Err(e) => {
                let (code, message) = match e {
                    RuleError::CannotCheck { to_call } => (
                        "check_impossible",
                        format!("Check impossible : {} à payer", chips(to_call)),
                    ),
                    RuleError::NothingToCall => (
                        "rien_a_payer",
                        "Rien à payer : tape x pour checker".to_string(),
                    ),
                    RuleError::RaiseTooSmall { current } => (
                        "relance_trop_petite",
                        format!("La relance doit dépasser {}", chips(current)),
                    ),
                    RuleError::NotBetting | RuleError::NotDealing | RuleError::BadSetup(_) => (
                        "action_inattendue",
                        "Plus aucune action possible ici".to_string(),
                    ),
                };
                return self.fail(start, end, code, message);
            }
        };
        for w in &applied.warnings {
            let (code, message) = match *w {
                RuleWarning::RaiseBelowMinimum { min_to } => (
                    "relance_sous_minimum",
                    format!("Relance sous le minimum ({}) : acceptée", chips(min_to)),
                ),
                RuleWarning::ClippedToAllIn { to } => (
                    "ramene_au_tapis",
                    format!("Montant ramené au tapis ({})", chips(to)),
                ),
                RuleWarning::FoldInsteadOfCheck => (
                    "fold_gratuit",
                    "Passe alors que le check était gratuit".to_string(),
                ),
            };
            self.push(Severity::Warning, start, end, code, message);
        }
        self.record_action(
            applied.seat,
            applied.action,
            applied.to,
            applied.added,
            false,
        );
        self.canon
            .last_mut()
            .expect("segment préflop")
            .push(action_text(applied.action));
        self.note_phase();
    }

    fn record_action(&mut self, seat: usize, action: Action, to: u32, added: u32, implicit: bool) {
        self.streets
            .last_mut()
            .expect("street préflop")
            .actions
            .push(ActionRecord {
                seat,
                action,
                to,
                added,
                implicit,
            });
    }

    /// Retient le nombre de joueurs non couchés à la clôture du préflop.
    fn note_phase(&mut self) {
        let st = self.st();
        if self.preflop_live.is_none()
            && matches!(st.phase(), Phase::Board { .. } | Phase::Showdown)
        {
            self.preflop_live = Some(st.live_seats().len());
        }
    }

    fn hero_live(&self) -> bool {
        self.st().live_seats().contains(&self.ctx.hero)
    }

    /// Plus aucune enchère possible : au plus un joueur non couché a encore des jetons.
    fn betting_over(&self) -> bool {
        let st = self.st();
        st.live_seats()
            .iter()
            .filter(|&&s| st.stacks()[s] > 0)
            .count()
            <= 1
    }

    fn board_token(&mut self, street: Street, cards: u8) {
        let start = self.pos;
        let c = self.chars[start];
        if rank_of(c).is_some() {
            let next_is_rank = self
                .sig_after(start)
                .is_some_and(|(_, c2)| rank_of(c2).is_some());
            if street == Street::Flop && self.pending.is_empty() && next_is_rank {
                return self.flop_shape_token();
            }
            if let Some(card) = self.read_card() {
                self.pending.push(card);
                if self.pending.len() == cards as usize {
                    let text: String = self.pending.iter().map(|c| c.to_string()).collect();
                    self.deal(text);
                }
            }
            return;
        }
        if self.pending.is_empty() && self.betting_over() && matches!(c, 'v' | 'g' | 'p' | 'e') {
            return self.showdown_token();
        }
        let code = if self.pending.is_empty() && matches!(c, 'f' | 'x' | 'c' | 'p') {
            "action_inattendue"
        } else {
            "carte_invalide"
        };
        self.bad(start, start, code)
    }

    /// `rang rang rang (r | m)` : flop arc-en-ciel ou monochrome.
    fn flop_shape_token(&mut self) {
        let start = self.pos;
        let mut ranks = [0u8; 3];
        let mut at = start;
        for (k, rank) in ranks.iter_mut().enumerate() {
            let next = if k == 0 {
                Some(start)
            } else {
                self.next_sig(at + 1)
            };
            let Some(i) = next else {
                self.partial = true;
                return;
            };
            let Some(r) = rank_of(self.chars[i]) else {
                return self.bad(start, i, "carte_invalide");
            };
            (*rank, at) = (r, i);
        }
        let Some((at, shape)) = self.sig_after(at) else {
            self.partial = true;
            return;
        };
        let mono = match shape {
            'r' => false,
            'm' => true,
            _ => return self.bad(start, at, "carte_invalide"),
        };
        let label = format!(
            "{}{}{}{}",
            rank_text(ranks[0]),
            rank_text(ranks[1]),
            rank_text(ranks[2]),
            if mono { 'm' } else { 'r' }
        );
        self.pos = at + 1;
        self.flop_shape = Some(FlopShape {
            ranks,
            mono,
            label: label.clone(),
            start,
            end: at + 1,
        });
        self.deal(label);
    }

    fn deal(&mut self, board_text: String) {
        let st = self.st.as_mut().expect("main commencée");
        let Phase::Board { street, .. } = st.phase() else {
            unreachable!("cartes lues hors phase Board");
        };
        let pot_before = st.pot();
        st.deal().expect("phase Board");
        self.streets.push(StreetRecord {
            street,
            board: std::mem::take(&mut self.pending),
            pot_before,
            actions: Vec::new(),
        });
        self.canon.push(vec![board_text]);
        self.note_phase();
    }

    /// Adversaires non couchés dans l'ordre de parole à l'abattage (à partir du siège après le
    /// bouton).
    fn showdown_villains(&self) -> Vec<usize> {
        let st = self.st();
        let (n, button) = (
            self.n(),
            self.setup.as_ref().expect("main commencée").button,
        );
        let live = st.live_seats();
        (1..=n)
            .map(|i| (button + i) % n)
            .filter(|s| *s != self.ctx.hero && live.contains(s))
            .collect()
    }

    fn showdown_token(&mut self) {
        let start = self.pos;
        match self.chars[start] {
            'v' => {
                let next = self
                    .showdown_villains()
                    .into_iter()
                    .find(|s| !self.villain_cards.iter().any(|v| v.seat == *s));
                let Some(seat) = next else {
                    return self.bad(start, start, "action_inattendue");
                };
                self.showdown = true;
                self.villain_pending = Some((seat, Vec::new()));
                self.pos += 1;
            }
            // Un résultat n'a de sens que si le héros est encore dans le coup.
            'g' | 'p' | 'e' if !self.hero_live() => self.bad(start, start, "action_inattendue"),
            c @ ('g' | 'p' | 'e') => {
                self.showdown = true;
                self.outcome = Some(match c {
                    'g' => HeroOutcome::Won,
                    'p' => HeroOutcome::Lost,
                    _ => HeroOutcome::Tie,
                });
                self.canon.last_mut().expect("segment").push(c.to_string());
                self.pos += 1;
            }
            _ => self.bad(start, start, "action_inattendue"),
        }
    }

    fn villain_card(&mut self) {
        let Some(card) = self.read_card() else {
            return;
        };
        let (seat, cards) = self
            .villain_pending
            .as_mut()
            .expect("cartes adverses attendues");
        cards.push(card);
        if cards.len() == 2 {
            let (seat, cards) = (*seat, [cards[0], cards[1]]);
            self.villain_pending = None;
            self.villain_cards.push(VillainCards { seat, cards });
            self.canon
                .last_mut()
                .expect("segment")
                .push(format!("v {}{}", cards[0], cards[1]));
        }
    }

    // --- Fin de ligne ------------------------------------------------------------------------

    fn expect(&self) -> Expect {
        if self.hero.is_none() || self.st.is_none() {
            return Expect::HeroCards;
        }
        let st = self.st();
        if self.outcome.is_some() || st.phase() == Phase::Finished {
            return Expect::Done;
        }
        if self.villain_pending.is_some() {
            return Expect::Outcome;
        }
        if self.showdown || st.phase() == Phase::Showdown {
            // Abattage sans le héros : aucun résultat à taper.
            return if self.hero_live() {
                Expect::Outcome
            } else {
                Expect::Done
            };
        }
        match st.phase() {
            Phase::Betting { seat } => Expect::Action {
                seat,
                legal: st.legal().expect("phase Betting"),
                pot: st.pot(),
            },
            Phase::Board { street, cards } => Expect::Board {
                street,
                missing: cards - self.pending.len() as u8,
            },
            Phase::Showdown | Phase::Finished => unreachable!(),
        }
    }

    /// Fin de ligne avec une mise en attente : chaque joueur qui doit y répondre passe.
    fn complete(&mut self) {
        loop {
            let st = self.st.as_mut().expect("main commencée");
            let pending_bet = st.legal().is_some_and(|l| l.call.is_some());
            if !pending_bet {
                break;
            }
            let a = st.apply(Action::Fold).expect("passer est toujours accepté");
            self.record_action(a.seat, a.action, a.to, a.added, true);
        }
        self.note_phase();
    }

    /// Couleurs supposées : première affectation (ordre s, h, d, c) qui respecte la forme sans
    /// toucher une carte tapée. Rend les cartes du héros et le flop abrégé éventuel.
    fn resolve_suits(&mut self) -> Option<([Card; 2], Option<[Card; 3]>)> {
        let explicit = &self.explicit;
        let hero_options: Vec<[Card; 2]> = match self.hero.as_ref().expect("cartes du héros") {
            HeroHand::Cards(c) => vec![*c],
            HeroHand::Class { class, .. } => class_combos(*class)
                .into_iter()
                .filter(|(a, b)| !explicit.contains(a) && !explicit.contains(b))
                .map(|(a, b)| [a, b])
                .collect(),
        };
        let flop_for = |hero: &[Card; 2]| -> Option<Option<[Card; 3]>> {
            let Some(shape) = &self.flop_shape else {
                return Some(None);
            };
            (0..64u8)
                .map(|k| {
                    let suits = [k / 16, (k / 4) % 4, k % 4];
                    std::array::from_fn(|i| Card::new(shape.ranks[i], suits[i]))
                })
                .find(|f: &[Card; 3]| {
                    let suits_ok = if shape.mono {
                        f[0].suit() == f[1].suit() && f[1].suit() == f[2].suit()
                    } else {
                        f[0].suit() != f[1].suit()
                            && f[0].suit() != f[2].suit()
                            && f[1].suit() != f[2].suit()
                    };
                    suits_ok
                        && f[0] != f[1]
                        && f[0] != f[2]
                        && f[1] != f[2]
                        && f.iter().all(|c| !explicit.contains(c) && !hero.contains(c))
                })
                .map(Some)
        };
        let found = hero_options
            .iter()
            .find_map(|h| flop_for(h).map(|f| (*h, f)));
        if found.is_none() {
            // Aucune affectation : on désigne la classe du héros si elle n'a plus aucun combo
            // (ou s'il n'y a pas de flop abrégé), sinon le flop abrégé.
            let (label, start, end) = match (&self.hero, &self.flop_shape) {
                (
                    Some(HeroHand::Class {
                        label, start, end, ..
                    }),
                    shape,
                ) if hero_options.is_empty() || shape.is_none() => (label.clone(), *start, *end),
                (_, Some(f)) => (f.label.clone(), f.start, f.end),
                _ => unreachable!(
                    "des cartes explicites sans flop abrégé ont toujours une affectation"
                ),
            };
            let message = format!("Carte déjà utilisée : {label}");
            self.fail(start, end, "carte_double", message);
        }
        found
    }

    fn canonical(&self) -> String {
        if !self.any_token {
            return String::new();
        }
        let n = self.n();
        let letter = match (n, (self.ctx.hero + n - self.button()) % n) {
            (2, 0) => "s",
            (2, _) => "g",
            (_, 0) => "b",
            (_, 1) => "s",
            _ => "g",
        };
        let mut head = vec![letter.to_string()];
        if let Some(m) = self.hero_stack {
            head.push(format!("m{m}"));
        }
        head.extend(self.villain_stacks.iter().map(|v| format!("v{v}")));
        if let Some(level) = self.level_override {
            head.push(format!("n{}", level.bb));
        }
        head.extend(self.canon[0].iter().cloned());
        std::iter::once(head.join(" "))
            .chain(self.canon[1..].iter().map(|seg| seg.join(" ")))
            .collect::<Vec<_>>()
            .join(" / ")
    }

    fn finish(mut self) -> ParseResult {
        let expect = self.expect();
        let mut record = None;
        if !self.failed && self.hero.is_some() {
            self.complete();
            if let Some((hero_cards, flop)) = self.resolve_suits() {
                if let Some(flop) = flop {
                    self.streets[1].board = flop.to_vec();
                }
                let st = self.st();
                let setup = self.setup.as_ref().expect("main commencée");
                let phase = st.phase();
                record = Some(HandRecord {
                    players: self.ctx.players.clone(),
                    hero: self.ctx.hero,
                    button: setup.button,
                    sb: setup.sb,
                    bb: setup.bb,
                    start_stacks: setup.stacks.clone(),
                    hero_cards,
                    suits_assumed: matches!(self.hero, Some(HeroHand::Class { .. }))
                        || self.flop_shape.is_some(),
                    streets: self.streets.clone(),
                    villain_cards: self.villain_cards.clone(),
                    outcome: self.outcome,
                    final_stacks: st.final_stacks(self.ctx.hero, self.outcome),
                    // Tronquée : une décision d'enchère reste à taper. Un résultat absent ou des
                    // cartes de board non tapées après un tapis ne tronquent pas la main.
                    truncated: match phase {
                        Phase::Betting { .. } => true,
                        Phase::Board { .. } => !self.betting_over(),
                        Phase::Showdown | Phase::Finished => false,
                    },
                    saw_flop_3way: self.preflop_live == Some(3),
                    level_override: self.level_override,
                });
            }
        }
        // Cartes de board ou cartes adverses commencées mais incomplètes : rien n'est perdu en
        // silence, la ligne n'est pas enregistrable.
        let incomplete = self.partial || !self.pending.is_empty() || self.villain_pending.is_some();
        ParseResult {
            can_save: record.is_some() && !incomplete,
            canonical: self.canonical(),
            record,
            expect,
            diagnostics: self.diagnostics,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{HandSetup, HandState, Legal, Phase};
    use proptest::prelude::*;

    fn ctx_a() -> SessionCtx {
        SessionCtx {
            players: vec!["Héros".into(), "Léa".into(), "Marc".into()],
            hero: 0,
            stacks: vec![6400, 4150, 9800],
            levels: vec![Level { sb: 100, bb: 200 }],
            level_index: 0,
            default_button: 0,
        }
    }

    fn ctx_b() -> SessionCtx {
        SessionCtx {
            players: vec!["Héros".into(), "Marc".into()],
            hero: 0,
            stacks: vec![3600, 8000],
            levels: vec![Level { sb: 200, bb: 400 }],
            level_index: 0,
            default_button: 0,
        }
    }

    fn card(s: &str) -> Card {
        Card::parse(s).unwrap()
    }

    fn cards(s: &[&str]) -> Vec<Card> {
        s.iter().map(|c| card(c)).collect()
    }

    /// Enregistrement d'une ligne sans erreur.
    fn rec(ctx: &SessionCtx, line: &str) -> HandRecord {
        let r = parse_line(ctx, line);
        assert!(
            r.diagnostics
                .iter()
                .all(|d| d.severity == Severity::Warning),
            "{line} : {:?}",
            r.diagnostics
        );
        r.record.unwrap()
    }

    /// Actions tapées (non implicites) d'une street : (siège, action).
    fn typed(rec: &HandRecord, street: usize) -> Vec<(usize, Action)> {
        rec.streets[street]
            .actions
            .iter()
            .filter(|a| !a.implicit)
            .map(|a| (a.seat, a.action))
            .collect()
    }

    /// Le seul diagnostic de la ligne.
    fn single_diag(ctx: &SessionCtx, line: &str) -> (ParseResult, Diagnostic) {
        let r = parse_line(ctx, line);
        assert_eq!(r.diagnostics.len(), 1, "{line} : {:?}", r.diagnostics);
        let d = r.diagnostics[0].clone();
        (r, d)
    }

    #[test]
    fn main_a() {
        let r = parse_line(&ctx_a(), "basjd450fckh7s2dx350c9sxxjc900cg");
        assert!(r.can_save && r.diagnostics.is_empty());
        assert_eq!(
            r.canonical,
            "b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g"
        );
        assert_eq!(r.expect, Expect::Done);
        let rec = r.record.unwrap();
        assert_eq!(
            rec.streets.iter().map(|s| s.pot_before).collect::<Vec<_>>(),
            vec![300, 1000, 1700, 1700]
        );
        assert_eq!(rec.final_stacks, Some(vec![8200, 4050, 8100]));
        assert!(!rec.saw_flop_3way && !rec.truncated && !rec.suits_assumed);
        assert_eq!(rec.outcome, Some(HeroOutcome::Won));
    }

    #[test]
    fn main_b() {
        let r = parse_line(&ctx_b(), "s k9s a");
        assert!(r.can_save);
        assert_eq!(r.canonical, "s K9s a");
        assert!(matches!(r.expect, Expect::Action { seat: 1, .. }));
        let rec = r.record.unwrap();
        let acts = &rec.streets[0].actions;
        assert_eq!(
            (acts[0].seat, &acts[0].action, acts[0].implicit),
            (0, &Action::AllIn, false)
        );
        assert_eq!(
            (acts[1].seat, &acts[1].action, acts[1].implicit),
            (1, &Action::Fold, true)
        );
        assert_eq!(rec.final_stacks, Some(vec![4000, 7600]));
        assert!(rec.suits_assumed);
    }

    #[test]
    fn canonical_form_round_trips() {
        for (ctx, line) in [
            (ctx_a(), "basjd450fckh7s2dx350c9sxxjc900cg"),
            (ctx_b(), "s k9s a"),
            (ctx_b(), "g ajo a c"),
            (ctx_a(), "m5000 v3000 n400 s 99 c c x k72r"),
        ] {
            let first = parse_line(&ctx, line);
            let second = parse_line(&ctx, &first.canonical);
            assert_eq!(first.record, second.record, "{line}");
            assert_eq!(first.canonical, second.canonical);
        }
    }

    #[test]
    fn amount_spellings() {
        for (line, to) in [
            ("b asjd 1,2k", 1200),
            ("b asjd 1.2k", 1200),
            ("b asjd 6b", 1200),
            ("b asjd 2,25b", 450),
        ] {
            assert_eq!(
                typed(&rec(&ctx_a(), line), 0),
                vec![(0, Action::RaiseTo(to))],
                "{line}"
            );
        }
    }

    #[test]
    fn pot_sized_bets() {
        for (line, to) in [
            ("basjd450fc kh7s2d x p", 1000),
            ("basjd450fc kh7s2d x p66", 660),
            ("basjd450fc kh7s2d x p50", 500),
        ] {
            assert_eq!(
                typed(&rec(&ctx_a(), line), 1),
                vec![(2, Action::Check), (0, Action::RaiseTo(to))],
                "{line}"
            );
        }
    }

    #[test]
    fn pot_sized_raise() {
        assert_eq!(
            typed(&rec(&ctx_a(), "basjd450fc kh7s2d 400 p"), 1),
            vec![(2, Action::RaiseTo(400)), (0, Action::RaiseTo(2200))]
        );
    }

    #[test]
    fn two_numbers_need_a_space() {
        assert_eq!(
            typed(&rec(&ctx_a(), "b asjd 450 1500"), 0),
            vec![(0, Action::RaiseTo(450)), (1, Action::RaiseTo(1500))]
        );
    }

    #[test]
    fn header_amount_then_king() {
        let rec = rec(&ctx_b(), "m3600k9sa");
        assert_eq!(rec.start_stacks[0], 3600);
        let [a, b] = rec.hero_cards;
        assert_eq!((a.rank(), b.rank()), (11, 7));
        assert_eq!(a.suit(), b.suit());
        assert_eq!(typed(&rec, 0), vec![(0, Action::AllIn)]);
    }

    #[test]
    fn pot_then_amount_needs_a_space() {
        assert_eq!(
            typed(&rec(&ctx_a(), "basjd450fc kh7s2d p 2500"), 1),
            vec![(2, Action::RaiseTo(1000)), (0, Action::RaiseTo(2500))]
        );
    }

    #[test]
    fn state_disambiguation() {
        let r = rec(&ctx_b(), "s asac a");
        assert_eq!(r.hero_cards.to_vec(), cards(&["As", "Ac"]));
        assert_eq!(typed(&r, 0), vec![(0, Action::AllIn)]);
        let r = rec(&ctx_a(), "basjd450fc ac2c3c");
        assert_eq!(r.streets[1].board, cards(&["Ac", "2c", "3c"]));
    }

    #[test]
    fn default_position() {
        let ctx = SessionCtx {
            default_button: 2,
            ..ctx_a()
        };
        assert_eq!(rec(&ctx, "asjd").button, 2);
    }

    #[test]
    fn position_tokens() {
        for (line, button) in [("b asjd", 0), ("s asjd", 2), ("g asjd", 1)] {
            assert_eq!(rec(&ctx_a(), line).button, button, "{line}");
        }
        for (line, button) in [("b asjd", 0), ("s asjd", 0), ("g asjd", 1)] {
            assert_eq!(rec(&ctx_b(), line).button, button, "{line}");
        }
    }

    #[test]
    fn header_overrides() {
        let (r, d) = single_diag(&ctx_a(), "m5000 v3000 v7000 n400 b asjd");
        let rec = r.record.unwrap();
        assert_eq!(rec.start_stacks, vec![5000, 3000, 7000]);
        assert_eq!((rec.sb, rec.bb), (200, 400));
        assert_eq!(rec.level_override, Some(Level { sb: 200, bb: 400 }));
        assert_eq!(
            (d.severity, d.code.as_str(), d.message.as_str()),
            (
                Severity::Warning,
                "niveau_inconnu",
                "Niveau 200/400 absent de la session : utilisé pour cette main"
            )
        );
        assert!(r.can_save);
    }

    #[test]
    fn known_level_no_warning() {
        let ctx = SessionCtx {
            levels: vec![Level { sb: 100, bb: 200 }, Level { sb: 200, bb: 400 }],
            ..ctx_a()
        };
        let r = parse_line(&ctx, "n400 b asjd");
        assert!(r.diagnostics.is_empty());
        let rec = r.record.unwrap();
        assert_eq!(rec.level_override, Some(Level { sb: 200, bb: 400 }));
        assert_eq!((rec.sb, rec.bb), (200, 400));
    }

    #[test]
    fn duplicate_card() {
        let (r, d) = single_diag(&ctx_a(), "basjd450fc as7s2d");
        assert_eq!(
            (d.severity, d.code.as_str(), d.start, d.end),
            (Severity::Error, "carte_double", 11, 13)
        );
        assert_eq!(d.message, "Carte déjà utilisée : As");
        assert!(!r.can_save);
        assert_eq!(r.record, None);
    }

    #[test]
    fn assumed_suits_avoid_collisions() {
        let rec = rec(&ctx_a(), "b ajo 450 f c asjh2d");
        assert!(rec.suits_assumed);
        let [a, j] = rec.hero_cards;
        assert_eq!((a.rank(), j.rank()), (12, 9));
        assert_ne!(a.suit(), j.suit());
        assert!(![card("As"), card("Jh")].contains(&a));
        assert!(![card("As"), card("Jh")].contains(&j));
        // Première affectation valide dans l'ordre s, h, d, c.
        assert_eq!(rec.hero_cards.to_vec(), cards(&["Ah", "Js"]));
    }

    #[test]
    fn abbreviated_flop() {
        let r = rec(&ctx_a(), "basjd450fc k72r");
        let flop = &r.streets[1].board;
        assert_eq!(
            flop.iter().map(|c| c.rank()).collect::<Vec<_>>(),
            vec![11, 5, 0]
        );
        let mut suits: Vec<u8> = flop.iter().map(|c| c.suit()).collect();
        suits.dedup();
        assert_eq!(suits.len(), 3);
        assert!(flop.iter().all(|c| !r.hero_cards.contains(c)));
        assert!(r.suits_assumed);
        assert_eq!(flop, &cards(&["Ks", "7h", "2d"]));

        let r = rec(&ctx_a(), "basjd450fc k72m");
        let flop = &r.streets[1].board;
        assert!(flop.iter().all(|c| c.suit() == flop[0].suit()));
        assert!(flop.iter().all(|c| !r.hero_cards.contains(c)));
        assert!(r.suits_assumed);
    }

    #[test]
    fn suitedness_required() {
        let (r, d) = single_diag(&ctx_b(), "s aj a");
        assert_eq!(
            (d.severity, d.code.as_str(), d.message.as_str()),
            (
                Severity::Error,
                "suited_manquant",
                "Précise s (assorties) ou o (dépareillées)"
            )
        );
        assert!(!r.can_save);
    }

    #[test]
    fn implicit_folds_three_way() {
        let rec = rec(&ctx_a(), "b asjd 450");
        let acts: Vec<_> = rec.streets[0]
            .actions
            .iter()
            .map(|a| (a.seat, a.action, a.implicit))
            .collect();
        assert_eq!(
            acts,
            vec![
                (0, Action::RaiseTo(450), false),
                (1, Action::Fold, true),
                (2, Action::Fold, true)
            ]
        );
        assert_eq!(rec.final_stacks, Some(vec![6700, 4050, 9600]));
    }

    #[test]
    fn truncated_hand() {
        let r = parse_line(&ctx_a(), "basjd450fc kh7s2d x 350 c");
        assert!(r.can_save);
        assert_eq!(
            r.expect,
            Expect::Board {
                street: Street::Turn,
                missing: 1
            }
        );
        let rec = r.record.unwrap();
        assert!(rec.truncated);
        assert_eq!(rec.final_stacks, None);
    }

    #[test]
    fn saw_flop_three_way() {
        assert!(rec(&ctx_a(), "b asjd 450 c c kh7s2d").saw_flop_3way);
    }

    #[test]
    fn showdown_cards_and_result() {
        let r = parse_line(&ctx_b(), "s asks a c 2h7d9cjsqd v kdkc g");
        assert!(r.can_save && r.diagnostics.is_empty());
        let rec = r.record.unwrap();
        assert_eq!(
            rec.villain_cards,
            vec![VillainCards {
                seat: 1,
                cards: [card("Kd"), card("Kc")]
            }]
        );
        assert_eq!(rec.outcome, Some(HeroOutcome::Won));
        assert_eq!(rec.final_stacks, Some(vec![7200, 4400]));
    }

    #[test]
    fn showdown_without_result() {
        let r = parse_line(&ctx_b(), "s asks a c 2h7d9cjsqd v kdkc");
        assert!(r.can_save && r.diagnostics.is_empty());
        assert_eq!(r.expect, Expect::Outcome);
        assert_eq!(r.record.unwrap().final_stacks, None);
    }

    #[test]
    fn rule_errors_are_diagnostics() {
        let (r, d) = single_diag(&ctx_a(), "basjd450fc kh7s2d c");
        assert_eq!(
            (d.severity, d.code.as_str(), d.message.as_str()),
            (
                Severity::Error,
                "rien_a_payer",
                "Rien à payer : tape x pour checker"
            )
        );
        assert_eq!((d.start, d.end), (18, 19));
        assert!(!r.can_save && r.record.is_none());
    }

    #[test]
    fn warnings_do_not_block() {
        let (r, d) = single_diag(&ctx_a(), "b asjd 300");
        assert_eq!(
            (d.severity, d.code.as_str(), d.message.as_str()),
            (
                Severity::Warning,
                "relance_sous_minimum",
                "Relance sous le minimum (400) : acceptée"
            )
        );
        assert!(r.can_save);
    }

    #[test]
    fn unknown_character() {
        let (r, d) = single_diag(&ctx_a(), "b asjd 450 z");
        assert_eq!(
            (d.severity, d.code.as_str(), d.start, d.end),
            (Severity::Error, "jeton_inconnu", 11, 12)
        );
        assert_eq!(d.message, "Caractère non reconnu : z");
        assert!(!r.can_save);
    }

    #[test]
    fn no_hero_decision_when_blind_all_in() {
        let ctx = SessionCtx {
            stacks: vec![150, 8000],
            ..ctx_b()
        };
        let r = parse_line(&ctx, "s k9s");
        assert!(r.can_save);
        assert_eq!(
            r.expect,
            Expect::Board {
                street: Street::Flop,
                missing: 3
            }
        );
        let rec = r.record.unwrap();
        assert!(
            rec.streets
                .iter()
                .flat_map(|s| &s.actions)
                .all(|a| a.seat != 0)
        );
    }

    #[test]
    fn empty_and_partial_lines() {
        for line in ["", "b", "b a"] {
            let r = parse_line(&ctx_a(), line);
            assert!(!r.can_save, "{line}");
            assert_eq!(r.expect, Expect::HeroCards, "{line}");
            assert!(r.diagnostics.is_empty(), "{line}");
        }
    }

    #[test]
    fn case_and_separators() {
        assert_eq!(
            rec(&ctx_a(), "B ASJD 450 F C / KH7S2D"),
            rec(&ctx_a(), "b asjd 450 f c kh7s2d")
        );
    }

    // Tests complémentaires (au-delà du brief).

    #[test]
    fn chip_amounts_in_messages_use_narrow_spaces() {
        let (_, d) = single_diag(&ctx_a(), "basjd450fc kh7s2d 1000 x");
        assert_eq!(
            (d.code.as_str(), d.message.as_str()),
            (
                "check_impossible",
                "Check impossible : 1\u{202F}000 à payer"
            )
        );
        let (r, d) = single_diag(&ctx_a(), "b asjd 9000");
        assert_eq!(
            (d.code.as_str(), d.message.as_str()),
            ("ramene_au_tapis", "Montant ramené au tapis (6\u{202F}400)")
        );
        assert_eq!(typed(&r.record.unwrap(), 0), vec![(0, Action::AllIn)]);
        assert_eq!(parse_line(&ctx_a(), "b asjd 9000").canonical, "b AsJd a");
        let (_, d) = single_diag(&ctx_a(), "basjd450fc kh7s2d 1000 900");
        assert_eq!(
            (d.code.as_str(), d.message.as_str()),
            (
                "relance_trop_petite",
                "La relance doit dépasser 1\u{202F}000"
            )
        );
    }

    #[test]
    fn free_fold_is_a_warning() {
        let (r, d) = single_diag(&ctx_a(), "basjd450fc kh7s2d f");
        assert_eq!(
            (d.severity, d.code.as_str(), d.message.as_str()),
            (
                Severity::Warning,
                "fold_gratuit",
                "Passe alors que le check était gratuit"
            )
        );
        assert_eq!(r.expect, Expect::Done);
        assert_eq!(r.record.unwrap().final_stacks, Some(vec![6950, 4050, 9350]));
    }

    #[test]
    fn action_after_the_end() {
        let (r, d) = single_diag(&ctx_b(), "s k9s a f c");
        assert_eq!(
            (d.code.as_str(), d.message.as_str(), d.start, d.end),
            (
                "action_inattendue",
                "Plus aucune action possible ici",
                10,
                11
            )
        );
        assert_eq!(r.expect, Expect::Done);
        // Une action quand des cartes de board sont attendues.
        let (_, d) = single_diag(&ctx_a(), "basjd450fc x");
        assert_eq!(d.code, "action_inattendue");
    }

    #[test]
    fn result_without_board_after_all_in() {
        let r = parse_line(&ctx_b(), "s asks a c g");
        assert!(r.can_save && r.diagnostics.is_empty());
        assert_eq!(r.canonical, "s AsKs a c g");
        assert_eq!(r.expect, Expect::Done);
        let rec = r.record.unwrap();
        assert!(!rec.truncated);
        assert_eq!(rec.final_stacks, Some(vec![7200, 4400]));
        // Tant que des enchères restent possibles, `g` n'est pas un résultat.
        let (_, d) = single_diag(&ctx_b(), "s asks c x g");
        assert_eq!(d.code, "carte_invalide");
    }

    #[test]
    fn partial_token_blocks_saving() {
        let r = parse_line(&ctx_a(), "basjd450fc kh7");
        assert!(r.diagnostics.is_empty() && !r.can_save);
        assert_eq!(r.canonical, "b AsJd 450 f c");
        assert!(r.record.is_some());
        assert_eq!(
            r.expect,
            Expect::Board {
                street: Street::Flop,
                missing: 2
            }
        );
        let r = parse_line(&ctx_a(), "basjd450fc khjc");
        assert!(r.diagnostics.is_empty() && !r.can_save);
        assert_eq!(
            r.expect,
            Expect::Board {
                street: Street::Flop,
                missing: 1
            }
        );
    }

    #[test]
    fn unfinished_villain_cards_block_saving() {
        for line in ["s k9s a c v", "s k9s a c v kd"] {
            let r = parse_line(&ctx_b(), line);
            assert!(r.diagnostics.is_empty() && !r.can_save, "{line}");
            assert_eq!(r.expect, Expect::Outcome, "{line}");
        }
    }

    #[test]
    fn separators_are_ignored_inside_cards_and_headers() {
        // Spec § 5.1 : espaces et `/` ignorés, sauf qu'ils terminent un nombre (et un `p` nu).
        assert_eq!(
            rec(&ctx_a(), "b a s j d 450 f c k h 7 s 2 d"),
            rec(&ctx_a(), "basjd450fckh7s2d")
        );
        assert_eq!(
            rec(&ctx_a(), "b as jd 450 f c / kh 7s 2d"),
            rec(&ctx_a(), "basjd450fckh7s2d")
        );
        let r = parse_line(&ctx_b(), "s k9 s a");
        assert!(r.can_save && r.diagnostics.is_empty());
        assert_eq!(r.canonical, "s K9s a");
        assert_eq!(
            rec(&ctx_b(), "s a s a c a").hero_cards.to_vec(),
            cards(&["As", "Ac"])
        );
        let r = rec(&ctx_a(), "m 5000 v 4150 b asjd");
        assert_eq!(r.start_stacks, vec![5000, 4150, 9800]);
        assert_eq!(
            parse_line(&ctx_a(), "m 5000 v 4150 b asjd").canonical,
            "b m5000 v4150 AsJd"
        );
        let r = parse_line(&ctx_a(), "basjd450fc k 7 2 r");
        assert_eq!(r.canonical, "b AsJd 450 f c / K72r");
        assert!(r.record.unwrap().suits_assumed);
        // Un séparateur termine un montant : `4 50` fait deux montants, `p 66` est « pot puis 66 ».
        assert_eq!(
            typed(&rec(&ctx_a(), "b asjd 450 1500"), 0),
            vec![(0, Action::RaiseTo(450)), (1, Action::RaiseTo(1500))]
        );
        let (_, d) = single_diag(&ctx_a(), "b asjd 4 50");
        assert_eq!(
            (d.code.as_str(), d.start, d.end),
            ("relance_trop_petite", 7, 8)
        );
        let (_, d) = single_diag(&ctx_a(), "basjd450fc kh7s2d p 66");
        assert_eq!(
            (d.code.as_str(), d.message.as_str(), d.start, d.end),
            (
                "relance_trop_petite",
                "La relance doit dépasser 1\u{202F}000",
                20,
                22
            )
        );
        // Un jeton de carte suivi seulement de séparateurs reste inachevé, sans erreur.
        for line in ["b a ", "b k9 ", "m "] {
            let r = parse_line(&ctx_a(), line);
            assert!(r.diagnostics.is_empty() && !r.can_save, "{line}");
        }
    }

    #[test]
    fn no_result_when_the_hero_folded() {
        let line = "b asjd f 450 c kh7s2d x x 2c x x 3d x x g";
        let (r, d) = single_diag(&ctx_a(), line);
        assert_eq!(
            (d.code.as_str(), d.start, d.end),
            ("action_inattendue", line.len() - 1, line.len())
        );
        assert!(!r.can_save);
        let r = parse_line(&ctx_a(), &line[..line.len() - 2]);
        assert!(r.can_save && r.diagnostics.is_empty());
        assert_eq!(r.expect, Expect::Done);
        let rec = r.record.unwrap();
        assert!(!rec.truncated);
        assert_eq!(rec.final_stacks, None);
    }

    #[test]
    fn missing_result_is_not_truncation() {
        // Une décision d'enchère non tapée tronque la main ; un résultat absent ou un board non
        // tapé après un tapis, non.
        for (ctx, line, truncated, expect) in [
            (ctx_b(), "s asks a c v kdkc", false, Expect::Outcome),
            (
                ctx_b(),
                "s asks a c",
                false,
                Expect::Board {
                    street: Street::Flop,
                    missing: 3,
                },
            ),
            (ctx_b(), "s asks a c 2h7d9cjsqd", false, Expect::Outcome),
            (
                ctx_b(),
                "s asks c x 2h7d9c",
                true,
                Expect::Action {
                    seat: 1,
                    legal: Legal {
                        fold: false,
                        check: true,
                        call: None,
                        min_raise_to: Some(400),
                        max_raise_to: Some(7600),
                    },
                    pot: 800,
                },
            ),
            (
                ctx_a(),
                "basjd450fc kh7s2d x 350 c",
                true,
                Expect::Board {
                    street: Street::Turn,
                    missing: 1,
                },
            ),
        ] {
            let r = parse_line(&ctx, line);
            assert_eq!(r.expect, expect, "{line}");
            assert_eq!(r.record.unwrap().truncated, truncated, "{line}");
        }
    }

    #[test]
    fn impossible_assumed_suits() {
        let (r, d) = single_diag(&ctx_a(), "b aa 450 f c asahad");
        assert_eq!(
            (d.code.as_str(), d.message.as_str(), d.start, d.end),
            ("carte_double", "Carte déjà utilisée : AA", 2, 4)
        );
        assert!(r.record.is_none() && !r.can_save);
    }

    #[test]
    fn invalid_amounts_and_context() {
        let (_, d) = single_diag(&ctx_a(), "m0 b asjd");
        assert_eq!(
            (d.code.as_str(), d.message.as_str(), d.start, d.end),
            ("montant_invalide", "Montant invalide", 0, 2)
        );
        let (_, d) = single_diag(&ctx_b(), "v100 v100 asjd");
        assert_eq!((d.code.as_str(), d.start, d.end), ("jeton_inconnu", 5, 6));
        let ctx = SessionCtx { hero: 5, ..ctx_a() };
        let (_, d) = single_diag(&ctx, "b asjd");
        assert_eq!(
            (d.code.as_str(), d.message.as_str()),
            ("contexte_invalide", "Contexte de session invalide")
        );
    }

    #[test]
    fn ten_and_lowercase_suffixes() {
        let r = rec(&ctx_b(), "s tt c x 2h3h4h x x 5c 400 c 6c x x g");
        assert_eq!(r.hero_cards.to_vec(), cards(&["Ts", "Th"]));
        assert_eq!(
            parse_line(&ctx_b(), "s tt c x 2h3h4h x x 5c 400 c 6c x x g").canonical,
            "s TT c x / 2h3h4h x x / 5c 400 c / 6c x x g"
        );
        assert_eq!(r.final_stacks, Some(vec![4400, 7200]));
    }

    #[test]
    fn serde_round_trip() {
        let r = parse_line(&ctx_b(), "s asks a c 2h7d9cjsqd v kdkc g");
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<ParseResult>(&json).unwrap(), r);
    }

    /// Choisit une action légale d'après `c` (comme dans les tests de `rules`).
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

    fn action_text(a: Action) -> String {
        match a {
            Action::Fold => "f".into(),
            Action::Check => "x".into(),
            Action::Call => "c".into(),
            Action::AllIn => "a".into(),
            Action::RaiseTo(n) => n.to_string(),
        }
    }

    proptest! {
        /// Une suite aléatoire d'actions légales, rendue en forme canonique, se relit à
        /// l'identique et sans erreur.
        #[test]
        fn canonical_is_stable(
            setup in arb_setup(),
            hero in 0usize..3,
            choices in proptest::collection::vec(any::<u32>(), 0..40),
            outcome in 0usize..4,
        ) {
            let n = setup.stacks.len();
            let hero = hero % n;
            let ctx = SessionCtx {
                players: (0..n).map(|i| format!("J{i}")).collect(),
                hero,
                stacks: setup.stacks.clone(),
                levels: vec![Level { sb: setup.sb, bb: setup.bb }],
                level_index: 0,
                default_button: setup.button,
            };
            let position = match (n, (hero + n - setup.button) % n) {
                (2, 0) => "s",
                (2, _) => "g",
                (_, 0) => "b",
                (_, 1) => "s",
                _ => "g",
            };
            let mut line = format!("{position} AsKd");
            let mut boards = ["2h3h4h", "5c", "6c"].into_iter();
            let mut st = HandState::new(setup).unwrap();
            for c in choices {
                match st.phase() {
                    Phase::Betting { .. } => {
                        let a = st.apply(pick_legal(&st.legal().unwrap(), c)).unwrap();
                        line += " ";
                        line += &action_text(a.action);
                    }
                    Phase::Board { .. } => {
                        st.deal().unwrap();
                        line += " / ";
                        line += boards.next().unwrap();
                    }
                    _ => break,
                }
            }
            if st.phase() == Phase::Showdown && st.live_seats().contains(&hero) && outcome > 0 {
                line += [" g", " p", " e"][outcome - 1];
            }
            let r = parse_line(&ctx, &line);
            prop_assert!(r.diagnostics.is_empty(), "{} : {:?}", line, r.diagnostics);
            prop_assert_eq!(&r.canonical, &line);
            prop_assert!(r.can_save);
            prop_assert_eq!(parse_line(&ctx, &r.canonical).record, r.record);
        }
    }
}
