use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

const RANKS: &[u8; 13] = b"23456789TJQKA";
const SUITS: &[u8; 4] = b"shdc";

/// Une carte : `id = 4 × rang + couleur` (rang 0 = « 2 » … 12 = « A » ; couleur 0 = s, 1 = h, 2 = d, 3 = c).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
pub struct Card(pub u8);

impl Card {
    pub fn new(rank: u8, suit: u8) -> Card {
        debug_assert!(rank < 13 && suit < 4);
        Card(4 * rank + suit)
    }

    pub fn rank(self) -> u8 {
        self.0 / 4
    }

    pub fn suit(self) -> u8 {
        self.0 % 4
    }

    /// Lit « As », « td », « 9C »… (insensible à la casse). Exactement deux caractères.
    pub fn parse(s: &str) -> Option<Card> {
        let b = s.as_bytes();
        if b.len() != 2 {
            return None;
        }
        let r = RANKS.iter().position(|&c| c == b[0].to_ascii_uppercase())?;
        let su = SUITS.iter().position(|&c| c == b[1].to_ascii_lowercase())?;
        Some(Card::new(r as u8, su as u8))
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}",
            RANKS[self.rank() as usize] as char,
            SUITS[self.suit() as usize] as char
        )
    }
}

impl Serialize for Card {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Card {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Card, D::Error> {
        let s = String::deserialize(d)?;
        Card::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("carte invalide : {s}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_any_case() {
        assert_eq!(Card::parse("as"), Card::parse("As"));
        assert_eq!(Card::parse("AS"), Card::parse("As"));
        assert!(Card::parse("Td").is_some());
        assert_eq!(Card::parse("As"), Some(Card::new(12, 0)));
    }

    #[test]
    fn parse_rejects_garbage() {
        for s in ["1s", "Ax", "A", "", "Asd"] {
            assert_eq!(Card::parse(s), None, "{s}");
        }
    }

    #[test]
    fn display_roundtrip() {
        assert_eq!(Card::parse("Kh").unwrap().to_string(), "Kh");
        for id in 0..52 {
            let c = Card(id);
            assert_eq!(Card::parse(&c.to_string()), Some(c));
        }
    }

    #[test]
    fn serde_as_string() {
        let c = Card::parse("As").unwrap();
        assert_eq!(serde_json::to_string(&c).unwrap(), "\"As\"");
        assert_eq!(serde_json::from_str::<Card>("\"as\"").unwrap(), c);
        assert!(serde_json::from_str::<Card>("\"zz\"").is_err());
    }
}
