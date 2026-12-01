//! The spells a player knows, and at which tier.
use super::{MAX_TIER, School, Spell};
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::rng::Rng;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spellbook {
    /// Spell key → tier. Keys of spells that no longer exist are kept, so a downgrade and
    /// re-upgrade of the mod doesn't lose them.
    known: BTreeMap<String, u8>,
}

/// What reading a tome did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Learned {
    New { tier: u8 },
    Upgraded { from: u8, to: u8 },
    /// The book holds a tier the player already has (or lower).
    AlreadyKnown { tier: u8 },
}

impl Spellbook {
    pub fn tier(&self, spell: Spell) -> Option<u8> {
        self.known.get(spell.key()).copied()
    }

    pub fn knows(&self, spell: Spell) -> bool {
        self.tier(spell).is_some()
    }

    /// Learns `spell` at `tier`, or raises it to `tier`.
    pub fn learn(&mut self, spell: Spell, tier: u8) -> Learned {
        let tier = tier.clamp(1, MAX_TIER);
        match self.known.get(spell.key()).copied() {
            None => {
                self.known.insert(spell.key().to_string(), tier);
                Learned::New { tier }
            }
            Some(from) if tier > from => {
                self.known.insert(spell.key().to_string(), tier);
                Learned::Upgraded { from, to: tier }
            }
            Some(from) => Learned::AlreadyKnown { tier: from },
        }
    }

    /// Known spells, in catalogue order.
    pub fn spells(&self) -> impl Iterator<Item = (Spell, u8)> + '_ {
        Spell::ALL.into_iter().filter_map(|s| self.tier(s).map(|t| (s, t)))
    }

    pub fn count(&self) -> usize {
        self.spells().count()
    }
}

impl Codec for Spellbook {
    fn encode(&self, w: &mut Writer) {
        self.known.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(Self { known: BTreeMap::decode(r)? })
    }
}

/// A random tome's contents for loot: a spell and a tier, weighted toward low tiers.
pub fn random_tome(rng: &mut Rng, max_tier: u8) -> (Spell, u8) {
    let spell = Spell::ALL[rng.below(Spell::ALL.len() as u64) as usize];
    let weights: Vec<f64> = (1..=max_tier.clamp(1, MAX_TIER)).map(|t| 1.0 / (t as f64 * t as f64)).collect();
    let tier = rng.weighted_index(&weights).map_or(1, |i| i as u8 + 1);
    (spell, tier)
}

/// A random tome from one school.
pub fn random_tome_of(rng: &mut Rng, school: School, max_tier: u8) -> (Spell, u8) {
    let spells: Vec<Spell> = Spell::ALL.into_iter().filter(|s| s.school() == school).collect();
    let spell = *rng.pick(&spells).unwrap_or(&Spell::Firebolt);
    let (_, tier) = random_tome(rng, max_tier);
    (spell, tier)
}

/// Chance that a creature a player kills drops a spell tome, by kind.
pub fn tome_drop_chance(kind: &str) -> f64 {
    match kind {
        "minecraft:evoker" | "minecraft:witch" | "minecraft:illusioner" => 0.15,
        "minecraft:wither_skeleton" | "minecraft:blaze" | "minecraft:enderman" => 0.04,
        "minecraft:zombie" | "minecraft:skeleton" | "minecraft:spider" | "minecraft:creeper" | "minecraft:husk"
        | "minecraft:stray" | "minecraft:drowned" | "minecraft:pillager" | "minecraft:vindicator" => 0.015,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learning() {
        let mut book = Spellbook::default();
        assert_eq!(book.learn(Spell::Firebolt, 1), Learned::New { tier: 1 });
        assert_eq!(book.learn(Spell::Firebolt, 1), Learned::AlreadyKnown { tier: 1 });
        assert_eq!(book.learn(Spell::Firebolt, 3), Learned::Upgraded { from: 1, to: 3 });
        assert_eq!(book.learn(Spell::Firebolt, 2), Learned::AlreadyKnown { tier: 3 });
        assert_eq!(book.learn(Spell::Heal, 9), Learned::New { tier: MAX_TIER });
        assert_eq!(book.spells().collect::<Vec<_>>(), vec![(Spell::Firebolt, 3), (Spell::Heal, 5)]);
        assert_eq!(Spellbook::from_bytes(&book.to_bytes()).unwrap(), book);
    }

    #[test]
    fn random_tomes_favour_low_tiers() {
        let mut rng = Rng::new(9);
        let mut counts = [0u32; 6];
        for _ in 0..5000 {
            let (_, t) = random_tome(&mut rng, 5);
            counts[t as usize] += 1;
        }
        assert!(counts[1] > counts[2] && counts[2] > counts[3] && counts[3] > counts[5]);
        let (spell, _) = random_tome_of(&mut rng, School::Holy, 1);
        assert_eq!(spell.school(), School::Holy);
    }
}
