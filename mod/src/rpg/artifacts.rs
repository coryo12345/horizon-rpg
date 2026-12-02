//! Artifacts: one-of-a-kind items with powers of their own. Each exists once in a world: the
//! [`Ledger`] remembers which have been found, by whom, and who bears each now. Whoever holds an
//! artifact wields it; it can be given away, and the ledger follows it.
//!
//! - **Thunderfall**, a storm-forged hammer: thrown, it flies, smites what it passes and comes
//!   back; its bearer can call it home from anywhere; struck down, it calls the lightning.
//! - **Dawnstring**, a bow strung with sunlight: its arrows burn the undead; drawn at the sky it
//!   brings down Sunfall.
//! - **The Verdant Lantern**: its bearer's will made light: bridges, walls and a great fist.
//! - **The Hourglass of Echoes**: turn it and step back three seconds, whole again.
//! - **Wyrmhook**, a chained hook from a sea-serpent's jaw: fling yourself where it bites, or
//!   drag a foe to you.
//! - **The Midas Coin**: flip it for fortune or a hail of gold; touch a foe with it and it turns
//!   to gold, worth a fortune if it dies so.
//! - **The Wildheart Horn**: a stampede of spirit beasts, or a monster charmed to your side.
//! - **The Veil of the Unseen**: vanish from every hunting eye, or dance through the shadows of
//!   three foes.
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::world::build::dungeon::Theme;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Artifact {
    Thunderfall,
    Dawnstring,
    VerdantLantern,
    Hourglass,
    Wyrmhook,
    MidasCoin,
    WildheartHorn,
    Veil,
}

/// What an artifact does when used: on a right-click, or a sneaking right-click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub name: &'static str,
    pub describe: &'static str,
    pub cooldown_ticks: u64,
}

impl Artifact {
    pub const ALL: [Artifact; 8] = [
        Artifact::Thunderfall,
        Artifact::Dawnstring,
        Artifact::VerdantLantern,
        Artifact::Hourglass,
        Artifact::Wyrmhook,
        Artifact::MidasCoin,
        Artifact::WildheartHorn,
        Artifact::Veil,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Artifact::Thunderfall => "thunderfall",
            Artifact::Dawnstring => "dawnstring",
            Artifact::VerdantLantern => "verdant_lantern",
            Artifact::Hourglass => "hourglass",
            Artifact::Wyrmhook => "wyrmhook",
            Artifact::MidasCoin => "midas_coin",
            Artifact::WildheartHorn => "wildheart_horn",
            Artifact::Veil => "veil",
        }
    }

    pub fn from_key(k: &str) -> Option<Artifact> {
        Self::ALL.into_iter().find(|a| a.key() == k)
    }

    pub const fn tag(self) -> u8 {
        match self {
            Artifact::Thunderfall => 0,
            Artifact::Dawnstring => 1,
            Artifact::VerdantLantern => 2,
            Artifact::Hourglass => 3,
            Artifact::Wyrmhook => 4,
            Artifact::MidasCoin => 5,
            Artifact::WildheartHorn => 6,
            Artifact::Veil => 7,
        }
    }

    pub fn from_tag(t: u8) -> Option<Artifact> {
        Self::ALL.into_iter().find(|a| a.tag() == t)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Artifact::Thunderfall => "Thunderfall",
            Artifact::Dawnstring => "Dawnstring",
            Artifact::VerdantLantern => "The Verdant Lantern",
            Artifact::Hourglass => "The Hourglass of Echoes",
            Artifact::Wyrmhook => "Wyrmhook",
            Artifact::MidasCoin => "The Midas Coin",
            Artifact::WildheartHorn => "The Wildheart Horn",
            Artifact::Veil => "The Veil of the Unseen",
        }
    }

    /// The item (the mod's own, with its own texture).
    pub fn item(self) -> String {
        format!("rpg:{}", self.key())
    }

    pub const fn color(self) -> u32 {
        match self {
            Artifact::Thunderfall => 0x8AB8FF,
            Artifact::Dawnstring => 0xFFD860,
            Artifact::VerdantLantern => 0x5AF07A,
            Artifact::Hourglass => 0xD8A8FF,
            Artifact::Wyrmhook => 0x4AC8B8,
            Artifact::MidasCoin => 0xFFC830,
            Artifact::WildheartHorn => 0x9AD050,
            Artifact::Veil => 0x8A7AA8,
        }
    }

    /// A line of legend for the tooltip.
    pub const fn legend(self) -> &'static str {
        match self {
            Artifact::Thunderfall => "Forged in the heart of a storm by a smith who was never seen again.",
            Artifact::Dawnstring => "Strung with the first light of the first morning. The dead remember it.",
            Artifact::VerdantLantern => "It burns with whatever its bearer is sure of.",
            Artifact::Hourglass => "Its sand falls upward, if you watch it long enough.",
            Artifact::Wyrmhook => "Cut from the jaw of the last sea-wyrm. It still wants to bite.",
            Artifact::MidasCoin => "Both its faces are the same king's, and he is smiling on only one.",
            Artifact::WildheartHorn => "The herds that answer it ran on these plains before there were roads.",
            Artifact::Veil => "Woven from the hour between dusk and dark.",
        }
    }

    /// Right-click.
    pub const fn power(self) -> Power {
        match self {
            Artifact::Thunderfall => Power { name: "Hurl", describe: "Throw it: it smites everything it passes and flies back to your hand.", cooldown_ticks: 30 },
            Artifact::Dawnstring => Power { name: "Sunfire", describe: "Its arrows burn, and strike the undead three times as hard (passive).", cooldown_ticks: 0 },
            Artifact::VerdantLantern => Power { name: "Construct", describe: "Shape your will into light: a bridge, a wall, a great fist that slams down where you aim, or a cage around a foe.", cooldown_ticks: 40 },
            Artifact::Hourglass => Power { name: "Rewind", describe: "Step back to where you were three seconds ago, with the health you had then.", cooldown_ticks: 400 },
            Artifact::Wyrmhook => Power { name: "Grapple", describe: "The hook bites where you aim (up to 32 blocks) and flings you after it.", cooldown_ticks: 50 },
            Artifact::MidasCoin => Power { name: "Flip", describe: "Heads: fortune smiles (strength, speed, luck). Tails: gold hails on the foes around you.", cooldown_ticks: 600 },
            Artifact::WildheartHorn => Power { name: "Stampede", describe: "Spirit beasts thunder ahead, trampling and tossing every foe in their path.", cooldown_ticks: 400 },
            Artifact::Veil => Power { name: "Vanish", describe: "You fade from sight, and every monster hunting you loses the trail.", cooldown_ticks: 600 },
        }
    }

    /// Sneaking right-click.
    pub const fn sneak_power(self) -> Power {
        match self {
            Artifact::Thunderfall => Power { name: "Stormcall", describe: "Raise it high: lightning strikes every foe around you.", cooldown_ticks: 400 },
            Artifact::Dawnstring => Power { name: "Sunfall", describe: "A column of sunlight falls where you aim, searing all foes in it.", cooldown_ticks: 600 },
            Artifact::VerdantLantern => Power { name: "Shape", describe: "Choose the next construct: bridge, wall, fist or cage.", cooldown_ticks: 0 },
            Artifact::Hourglass => Power { name: "Stillness", describe: "Foes around you freeze in time for a few seconds.", cooldown_ticks: 900 },
            Artifact::Wyrmhook => Power { name: "Reel", describe: "Hook the foe you aim at and drag it to your feet.", cooldown_ticks: 120 },
            Artifact::MidasCoin => Power { name: "Golden Touch", describe: "The foe you aim at turns to gold for a while: frozen, and worth a fortune if it dies so.", cooldown_ticks: 900 },
            Artifact::WildheartHorn => Power { name: "Charm", describe: "The monster you aim at fights for you for half a minute.", cooldown_ticks: 900 },
            Artifact::Veil => Power { name: "Shadow Dance", describe: "Step from shadow to shadow behind up to three foes, striking each.", cooldown_ticks: 500 },
        }
    }

    /// Where it may be found: which delve themes' bosses can carry it, and whether a shrine's
    /// blessing may grant it.
    pub const fn sources(self) -> (&'static [Theme], bool) {
        match self {
            Artifact::Thunderfall => (&[Theme::Mine], false),
            Artifact::Dawnstring => (&[Theme::Crypt], false),
            Artifact::VerdantLantern => (&[], true),
            Artifact::Hourglass => (&[Theme::Hideout, Theme::Crypt], true),
            Artifact::Wyrmhook => (&[Theme::Mine, Theme::Hideout], false),
            Artifact::MidasCoin => (&[Theme::Hideout], true),
            Artifact::WildheartHorn => (&[], true),
            Artifact::Veil => (&[Theme::Crypt, Theme::Hideout], false),
        }
    }
}

/// The Verdant Lantern's constructs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Construct {
    Bridge,
    Wall,
    /// A giant fist of light that rises over where you aim and slams down.
    Fist,
    /// A cage of light around the foe you aim at.
    Cage,
}

impl Construct {
    pub const ALL: [Construct; 4] = [Construct::Bridge, Construct::Wall, Construct::Fist, Construct::Cage];
    pub const fn name(self) -> &'static str {
        match self {
            Construct::Bridge => "Bridge",
            Construct::Wall => "Wall",
            Construct::Fist => "Fist",
            Construct::Cage => "Cage",
        }
    }
    pub fn next(self) -> Construct {
        let i = Self::ALL.iter().position(|c| *c == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// What the Midas Coin's flip lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip {
    Heads,
    Tails,
}

pub fn flip(roll: f64) -> Flip {
    if roll < 0.5 { Flip::Heads } else { Flip::Tails }
}

/// What a gilded foe is worth when it dies (copper), from a roll in [0, 1).
pub fn gilded_worth(roll: f64) -> u32 {
    40 + (roll * 80.0) as u32
}

/// How long a charmed monster fights for you, and a gilded foe stays gold (ticks).
pub const CHARM_TICKS: u64 = 20 * 30;
pub const GILDED_TICKS: i32 = 20 * 8;

/// The Wyrmhook's pull: a velocity that carries the player from `from` toward `to`, arcing up
/// a little so they clear the lip of whatever they hooked.
pub fn grapple_velocity(from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.001);
    let speed = (len * 0.16).clamp(0.8, 3.2);
    [d[0] / len * speed, d[1] / len * speed + 0.45, d[2] / len * speed]
}

/// How long the lantern's blocks last (ticks).
pub const CONSTRUCT_TICKS: u64 = 20 * 15;

/// The blocks of a construct, relative to the player's feet, facing `dir` (a unit step along x
/// or z). A bridge runs 12 blocks ahead one block below the feet; a wall stands 3 ahead, 5 wide
/// and 3 high.
pub fn construct_blocks(c: Construct, dir: [i32; 2]) -> Vec<[i32; 3]> {
    let side = [-dir[1], dir[0]];
    match c {
        Construct::Bridge => (1..=12)
            .flat_map(|i| (-1..=1).map(move |w| [dir[0] * i + side[0] * w, -1, dir[1] * i + side[1] * w]))
            .collect(),
        Construct::Wall => (-2..=2)
            .flat_map(|w| (0..3).map(move |h| [dir[0] * 3 + side[0] * w, h, dir[1] * 3 + side[1] * w]))
            .collect(),
        Construct::Fist => Vec::new(),
        // Around a foe's feet: three high, a block of room inside (two tall), a lid on top.
        Construct::Cage => (-1..=1)
            .flat_map(|dx| (-1..=1).flat_map(move |dz| (0..=2).map(move |dy| [dx, dy, dz])))
            .filter(|[dx, dy, dz]| !(*dx == 0 && *dz == 0 && *dy < 2))
            .collect(),
    }
}

/// The step along x or z closest to a look direction.
pub fn cardinal(look: [f64; 3]) -> [i32; 2] {
    if look[0].abs() >= look[2].abs() { [look[0].signum() as i32, 0] } else { [0, look[2].signum() as i32] }
}

/// Where the hourglass takes you: the oldest of the last few seconds' positions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Echoes {
    /// (tick, position, health), oldest first.
    marks: Vec<(u64, [f64; 3], f32)>,
}

/// How far back the hourglass reaches.
pub const ECHO_TICKS: u64 = 60;

impl Echoes {
    pub fn mark(&mut self, tick: u64, pos: [f64; 3], health: f32) {
        self.marks.push((tick, pos, health));
        self.marks.retain(|(t, _, _)| tick.saturating_sub(*t) <= ECHO_TICKS);
    }

    /// The echo to return to: the oldest kept.
    pub fn back(&self) -> Option<([f64; 3], f32)> {
        self.marks.first().map(|(_, p, h)| (*p, *h))
    }
}

/// What the world knows of an artifact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Who first found it, and the day.
    pub found_by: String,
    pub day: u64,
    /// Who bears it now (UUID and name), if known.
    pub bearer: Option<(u128, String)>,
}

/// Every artifact found in this world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    pub found: BTreeMap<u8, Record>,
}

impl Ledger {
    pub fn is_found(&self, a: Artifact) -> bool {
        self.found.contains_key(&a.tag())
    }

    pub fn record(&self, a: Artifact) -> Option<&Record> {
        self.found.get(&a.tag())
    }

    /// Artifacts not yet found that a boss of `theme` could carry.
    pub fn unfound_for_theme(&self, theme: Theme) -> Vec<Artifact> {
        Artifact::ALL.into_iter().filter(|a| !self.is_found(*a) && a.sources().0.contains(&theme)).collect()
    }

    /// Artifacts not yet found that a shrine could grant.
    pub fn unfound_for_shrines(&self) -> Vec<Artifact> {
        Artifact::ALL.into_iter().filter(|a| !self.is_found(*a) && a.sources().1).collect()
    }

    /// Marks an artifact found (once): true if it wasn't before.
    pub fn find(&mut self, a: Artifact, by: (u128, &str), day: u64) -> bool {
        if self.is_found(a) {
            return false;
        }
        self.found.insert(a.tag(), Record { found_by: by.1.to_string(), day, bearer: Some((by.0, by.1.to_string())) });
        true
    }

    /// Someone holds it now. True if that changed who bears it.
    pub fn bear(&mut self, a: Artifact, who: (u128, &str)) -> bool {
        let Some(r) = self.found.get_mut(&a.tag()) else { return false };
        if r.bearer.as_ref().map(|b| b.0) == Some(who.0) {
            return false;
        }
        r.bearer = Some((who.0, who.1.to_string()));
        true
    }
}

impl Codec for Ledger {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.found.len() as u64);
        for (tag, r) in &self.found {
            w.u8(*tag);
            w.str(&r.found_by);
            w.varint(r.day);
            match &r.bearer {
                Some((uuid, name)) => {
                    w.bool(true);
                    w.varint((uuid >> 64) as u64);
                    w.varint(*uuid as u64);
                    w.str(name);
                }
                None => w.bool(false),
            }
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let n = r.varint()?.min(64);
        let mut found = BTreeMap::new();
        for _ in 0..n {
            let tag = r.u8()?;
            let found_by = r.str()?;
            let day = r.varint()?;
            let bearer = if r.bool()? {
                let hi = r.varint()? as u128;
                let lo = r.varint()? as u128;
                Some(((hi << 64) | lo, r.str()?))
            } else {
                None
            };
            found.insert(tag, Record { found_by, day, bearer });
        }
        Ok(Ledger { found })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_artifact_is_found_once_and_changes_hands() {
        let mut l = Ledger::default();
        assert_eq!(l.unfound_for_theme(Theme::Mine), vec![Artifact::Thunderfall, Artifact::Wyrmhook]);
        assert!(l.unfound_for_shrines().contains(&Artifact::VerdantLantern));
        assert!(l.find(Artifact::Thunderfall, (7, "Alex"), 3));
        assert!(!l.find(Artifact::Thunderfall, (8, "Steve"), 4));
        assert_eq!(l.unfound_for_theme(Theme::Mine), vec![Artifact::Wyrmhook]);
        assert!(!l.bear(Artifact::Thunderfall, (7, "Alex")));
        assert!(l.bear(Artifact::Thunderfall, (u128::MAX - 3, "Steve")));
        assert!(!l.bear(Artifact::Dawnstring, (1, "x")), "not found yet");
        let back = Ledger::from_bytes(&l.to_bytes()).unwrap();
        assert_eq!(back, l);
        assert_eq!(back.record(Artifact::Thunderfall).unwrap().bearer.as_ref().unwrap().0, u128::MAX - 3);
        for a in Artifact::ALL {
            assert_eq!(Artifact::from_key(a.key()), Some(a));
            assert_eq!(Artifact::from_tag(a.tag()), Some(a));
            let (themes, shrines) = a.sources();
            assert!(!themes.is_empty() || shrines, "{a:?} can be found somewhere");
        }
    }

    #[test]
    fn constructs_and_echoes() {
        assert_eq!(cardinal([0.2, 0.0, -0.9]), [0, -1]);
        assert_eq!(cardinal([-0.9, 0.5, 0.1]), [-1, 0]);
        let bridge = construct_blocks(Construct::Bridge, [1, 0]);
        assert_eq!(bridge.len(), 36);
        assert!(bridge.iter().all(|b| b[1] == -1 && b[0] >= 1));
        let wall = construct_blocks(Construct::Wall, [0, 1]);
        assert_eq!(wall.len(), 15);
        assert!(wall.iter().all(|b| b[2] == 3));
        assert_eq!(Construct::Cage.next(), Construct::Bridge);
        let cage = construct_blocks(Construct::Cage, [1, 0]);
        assert_eq!(cage.len(), 25);
        assert!(!cage.contains(&[0, 0, 0]) && !cage.contains(&[0, 1, 0]) && cage.contains(&[0, 2, 0]));
        let mut e = Echoes::default();
        for t in 0..200 {
            e.mark(t * 10, [t as f64, 64.0, 0.0], 20.0 - t as f32 * 0.05);
        }
        let v = grapple_velocity([0.0, 64.0, 0.0], [20.0, 70.0, 0.0]);
        assert!(v[0] > 1.0 && v[1] > 0.45 && v[2].abs() < 1e-9);
        let near = grapple_velocity([0.0, 64.0, 0.0], [1.0, 64.0, 0.0]);
        assert!((near[0] - 0.8).abs() < 1e-9, "a short pull still moves you");
        assert_eq!((flip(0.2), flip(0.7)), (Flip::Heads, Flip::Tails));
        assert!((40..120).contains(&gilded_worth(0.99)));
        let (pos, _) = e.back().unwrap();
        // The oldest kept is ECHO_TICKS back from the last mark (tick 1990).
        assert_eq!(pos[0], (1990 - ECHO_TICKS) as f64 / 10.0);
    }
}
