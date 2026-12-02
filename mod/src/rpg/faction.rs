//! Factions: every kingdom remembers how a player has treated it. Reputation runs from −1000
//! to 1000 in standings (Hated … Exalted); it moves with deeds (quests, slain bosses, won
//! trials, murdered residents), and spills over to the kingdom's allies and rivals. Standing
//! sets prices, quest rewards, how people greet you, and whether they'll deal with you at all.
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::combine;
use crate::rpg::world::plan::{Temperament, WorldPlan};
use std::collections::BTreeMap;

pub const MIN: i32 = -1000;
pub const MAX: i32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Standing {
    Hated,
    Hostile,
    Unfriendly,
    Neutral,
    Friendly,
    Honored,
    Exalted,
}

impl Standing {
    pub const ALL: [Standing; 7] =
        [Standing::Hated, Standing::Hostile, Standing::Unfriendly, Standing::Neutral, Standing::Friendly, Standing::Honored, Standing::Exalted];

    /// The standing a reputation falls in.
    pub fn of(rep: i32) -> Standing {
        match rep {
            i32::MIN..=-600 => Standing::Hated,
            -599..=-250 => Standing::Hostile,
            -249..=-60 => Standing::Unfriendly,
            -59..=99 => Standing::Neutral,
            100..=349 => Standing::Friendly,
            350..=749 => Standing::Honored,
            _ => Standing::Exalted,
        }
    }

    /// The reputation a standing starts at.
    pub const fn floor(self) -> i32 {
        match self {
            Standing::Hated => MIN,
            Standing::Hostile => -599,
            Standing::Unfriendly => -249,
            Standing::Neutral => -59,
            Standing::Friendly => 100,
            Standing::Honored => 350,
            Standing::Exalted => 750,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Standing::Hated => "Hated",
            Standing::Hostile => "Hostile",
            Standing::Unfriendly => "Unfriendly",
            Standing::Neutral => "Neutral",
            Standing::Friendly => "Friendly",
            Standing::Honored => "Honored",
            Standing::Exalted => "Exalted",
        }
    }

    pub const fn color(self) -> u32 {
        match self {
            Standing::Hated => 0xC02020,
            Standing::Hostile => 0xE05A47,
            Standing::Unfriendly => 0xE0A040,
            Standing::Neutral => 0xC8C8C8,
            Standing::Friendly => 0x8AD86A,
            Standing::Honored => 0x5AC8E0,
            Standing::Exalted => 0xF2C14E,
        }
    }

    /// What traders charge (multiplies their prices).
    pub const fn price_factor(self) -> f64 {
        match self {
            Standing::Hated | Standing::Hostile => 1.5,
            Standing::Unfriendly => 1.2,
            Standing::Neutral => 1.0,
            Standing::Friendly => 0.95,
            Standing::Honored => 0.9,
            Standing::Exalted => 0.85,
        }
    }

    /// What quest rewards are worth (multiplies coin).
    pub const fn reward_factor(self) -> f64 {
        match self {
            Standing::Hated | Standing::Hostile | Standing::Unfriendly => 0.8,
            Standing::Neutral | Standing::Friendly => 1.0,
            Standing::Honored => 1.1,
            Standing::Exalted => 1.25,
        }
    }

    /// Whether people will talk business (trade, work) with you.
    pub const fn will_deal(self) -> bool {
        !matches!(self, Standing::Hated | Standing::Hostile)
    }

    /// What someone says first, by how they regard you (None: their usual greeting).
    pub const fn greeting(self) -> Option<&'static str> {
        match self {
            Standing::Hated => Some("You! Get out of my sight before I call the guard."),
            Standing::Hostile => Some("We know what you've done. We've nothing for you here."),
            Standing::Unfriendly => Some("Hm. You again."),
            Standing::Neutral | Standing::Friendly => None,
            Standing::Honored => Some("An honour, truly. Folk speak well of you here."),
            Standing::Exalted => Some("Champion! Whatever you need, it's yours."),
        }
    }
}

/// How two kingdoms regard each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Allied,
    Neutral,
    Rival,
}

/// How kingdoms `a` and `b` regard each other: from their temperaments (militant realms clash,
/// merchants trade, the pious and the scholarly mistrust each other) and a roll of the world's
/// seed. The same both ways.
pub fn relation(plan: &WorldPlan, a: u16, b: u16) -> Relation {
    if a == b {
        return Relation::Allied;
    }
    let (Some(ka), Some(kb)) = (plan.kingdom(a), plan.kingdom(b)) else { return Relation::Neutral };
    let (lo, hi) = (a.min(b), a.max(b));
    let roll = combine(plan.seed as u64, ((lo as u64) << 16) | hi as u64) % 100;
    use Temperament::*;
    let lean: i32 = match (ka.temperament, kb.temperament) {
        (Militant, Militant) => -40,
        (Mercantile, Mercantile) | (Agrarian, Agrarian) | (Pious, Pious) => 30,
        (Pious, Scholarly) | (Scholarly, Pious) => -25,
        (Militant, Mercantile) | (Mercantile, Militant) => -15,
        (Mercantile, _) | (_, Mercantile) => 15,
        _ => 0,
    };
    match roll as i32 + lean {
        i32::MIN..=29 => Relation::Rival,
        30..=79 => Relation::Neutral,
        _ => Relation::Allied,
    }
}

/// Deeds and what they're worth to the kingdom they're done for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    /// A quest handed in, worth this many copper.
    Quest(u32),
    /// A delve's boss slain in the kingdom's lands.
    Boss,
    /// A shrine's trial won.
    Trial,
    /// One of its people killed.
    Murder,
}

impl Deed {
    pub fn worth(self) -> i32 {
        match self {
            Deed::Quest(coins) => (10 + coins as i32 / 6).min(60),
            Deed::Boss => 60,
            Deed::Trial => 15,
            Deed::Murder => -150,
        }
    }
}

/// A player's reputation with each kingdom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reputation {
    pub with: BTreeMap<u16, i32>,
}

impl Reputation {
    pub fn get(&self, kingdom: u16) -> i32 {
        self.with.get(&kingdom).copied().unwrap_or(0)
    }

    pub fn standing(&self, kingdom: u16) -> Standing {
        Standing::of(self.get(kingdom))
    }

    fn add(&mut self, kingdom: u16, amount: i32) {
        let v = (self.get(kingdom) + amount).clamp(MIN, MAX);
        self.with.insert(kingdom, v);
    }

    /// A deed for `kingdom`: its full worth there, a third to its allies; rivals lose a third
    /// of what it gains (and gain nothing from its losses). Returns the changes in standing.
    pub fn record(&mut self, plan: &WorldPlan, kingdom: u16, deed: Deed) -> Vec<(u16, Standing, Standing)> {
        let worth = deed.worth();
        let mut changes = Vec::new();
        for k in &plan.kingdoms {
            let amount = if k.id == kingdom {
                worth
            } else {
                match relation(plan, kingdom, k.id) {
                    Relation::Allied => worth / 3,
                    Relation::Rival if worth > 0 => -worth / 3,
                    _ => 0,
                }
            };
            if amount == 0 {
                continue;
            }
            let before = self.standing(k.id);
            self.add(k.id, amount);
            let after = self.standing(k.id);
            if before != after {
                changes.push((k.id, before, after));
            }
        }
        changes
    }
}

impl Codec for Reputation {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.with.len() as u64);
        for (k, v) in &self.with {
            w.varint(*k as u64);
            w.varint_i(*v as i64);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let n = r.varint()?.min(256);
        let mut with = BTreeMap::new();
        for _ in 0..n {
            let k = r.varint()? as u16;
            with.insert(k, (r.varint_i()? as i32).clamp(MIN, MAX));
        }
        Ok(Reputation { with })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn standings_cover_the_range_in_order() {
        let mut last = Standing::Hated;
        for rep in MIN..=MAX {
            let s = Standing::of(rep);
            assert!(s >= last);
            last = s;
        }
        for s in Standing::ALL {
            assert_eq!(Standing::of(s.floor()), s);
        }
        assert!(Standing::Exalted.price_factor() < Standing::Neutral.price_factor());
        assert!(!Standing::Hostile.will_deal() && Standing::Unfriendly.will_deal());
    }

    #[test]
    fn deeds_spread_to_allies_and_rivals() {
        let plan = plan(31, &mut FakeTerrain { seed: 31 }, &PlanConfig::default());
        assert!(plan.kingdoms.len() >= 3);
        for a in &plan.kingdoms {
            for b in &plan.kingdoms {
                assert_eq!(relation(&plan, a.id, b.id), relation(&plan, b.id, a.id));
            }
        }
        let k = plan.kingdoms[0].id;
        let mut rep = Reputation::default();
        for _ in 0..3 {
            rep.record(&plan, k, Deed::Boss);
        }
        assert_eq!(rep.get(k), 180);
        assert_eq!(rep.standing(k), Standing::Friendly);
        for other in plan.kingdoms.iter().skip(1) {
            match relation(&plan, k, other.id) {
                Relation::Allied => assert_eq!(rep.get(other.id), 60),
                Relation::Rival => assert_eq!(rep.get(other.id), -60),
                Relation::Neutral => assert_eq!(rep.get(other.id), 0),
            }
        }
        // Murder sinks a kingdom's regard fast, and never raises a rival's.
        let mut bad = Reputation::default();
        for _ in 0..5 {
            bad.record(&plan, k, Deed::Murder);
        }
        assert_eq!(bad.standing(k), Standing::Hated);
        assert!(plan.kingdoms.iter().all(|o| o.id == k || bad.get(o.id) <= 0));
        assert_eq!(Reputation::from_bytes(&rep.to_bytes()).unwrap(), rep);
        assert!(Deed::Quest(10_000).worth() <= 60 && Deed::Quest(0).worth() > 0);
    }
}
