//! Mounts: a player's own steed, called with a riding whistle. A mount is its breed, its tier
//! of training (1–5), a name and a coat; everything else (speed, jump, health, what training
//! costs) follows from those. Stablemasters and innkeepers sell donkeys, horses and camels and
//! train them up; nightmares come only from the crypts.
use crate::rpg::util::rng::Rng;

pub const MAX_TIER: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Breed {
    Donkey,
    Horse,
    Camel,
    /// A skeleton horse from the crypts: fast, and it swims.
    Nightmare,
}

impl Breed {
    pub const ALL: [Breed; 4] = [Breed::Donkey, Breed::Horse, Breed::Camel, Breed::Nightmare];

    pub const fn key(self) -> &'static str {
        match self {
            Breed::Donkey => "donkey",
            Breed::Horse => "horse",
            Breed::Camel => "camel",
            Breed::Nightmare => "nightmare",
        }
    }

    pub fn from_key(key: &str) -> Option<Breed> {
        Self::ALL.into_iter().find(|b| b.key() == key)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Breed::Donkey => "Donkey",
            Breed::Horse => "Horse",
            Breed::Camel => "Camel",
            Breed::Nightmare => "Nightmare",
        }
    }

    /// The entity it rides as.
    pub const fn entity(self) -> &'static str {
        match self {
            Breed::Donkey => "minecraft:donkey",
            Breed::Horse => "minecraft:horse",
            Breed::Camel => "minecraft:camel",
            Breed::Nightmare => "minecraft:skeleton_horse",
        }
    }

    /// What one costs at tier I (copper), or None if it can't be bought.
    pub const fn price(self) -> Option<u32> {
        match self {
            Breed::Donkey => Some(150),
            Breed::Horse => Some(320),
            Breed::Camel => Some(560),
            Breed::Nightmare => None,
        }
    }

    /// How it compares with a horse: speed, jump and health factors.
    const fn build(self) -> (f64, f64, f64) {
        match self {
            Breed::Donkey => (0.82, 0.8, 1.1),
            Breed::Horse => (1.0, 1.0, 1.0),
            Breed::Camel => (0.9, 0.0, 1.6),
            Breed::Nightmare => (1.1, 1.05, 0.9),
        }
    }

    /// What each tier is called.
    pub const fn titles(self) -> [&'static str; 5] {
        match self {
            Breed::Donkey => ["Donkey", "Trusty Donkey", "Sturdy Donkey", "Stalwart Donkey", "Legendary Donkey"],
            Breed::Horse => ["Pony", "Courser", "Charger", "Destrier", "Legendary Steed"],
            Breed::Camel => ["Camel", "Caravan Camel", "Dune Strider", "Sandstorm Runner", "Legendary Camel"],
            Breed::Nightmare => ["Nightmare", "Grave Steed", "Dread Charger", "Bone Destrier", "Legendary Nightmare"],
        }
    }

    /// Something it does that others don't.
    pub const fn perk(self) -> &'static str {
        match self {
            Breed::Donkey => "Cheap and steady.",
            Breed::Horse => "Fast and a fine jumper.",
            Breed::Camel => "Tough; carries two, and dashes.",
            Breed::Nightmare => "Fastest of all; rides underwater. Never tires of the dark.",
        }
    }

    /// Horse coats (vanilla's seven colours) a horse may have; other breeds have one look.
    pub const fn coats(self) -> u8 {
        if matches!(self, Breed::Horse) { 7 } else { 1 }
    }
}

/// A mount's numbers, in the game's attribute units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountStats {
    /// `minecraft:movement_speed` (a horse's 0.1125–0.3375).
    pub speed: f64,
    /// `minecraft:jump_strength` (a horse's 0.4–1.0); 0 for camels, who dash instead.
    pub jump: f64,
    pub health: f64,
}

impl MountStats {
    /// Top speed in blocks a second (a horse's speed attribute times about 42).
    pub fn blocks_per_second(&self) -> f64 {
        self.speed * 42.16
    }

    /// About how high it jumps, in blocks (vanilla's fit for horse jump strength).
    pub fn jump_blocks(&self) -> f64 {
        let j = self.jump;
        (-0.1817584952 * j.powi(3) + 3.689713992 * j.powi(2) + 2.128599134 * j - 0.343930367).max(0.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub breed: Breed,
    pub tier: u8,
    pub name: String,
    pub coat: u8,
    /// Tells one whistle's mount from another's.
    pub id: u64,
}

const SPEED: [f64; 5] = [0.20, 0.24, 0.28, 0.31, 0.34];
const JUMP: [f64; 5] = [0.55, 0.65, 0.76, 0.87, 1.0];
const HEALTH: [f64; 5] = [20.0, 24.0, 28.0, 34.0, 40.0];
/// Copper to train from tier n to n + 1 (a horse; other breeds scale by their price).
const TRAINING: [u32; 4] = [240, 480, 900, 1500];

const NAMES: &[&str] = &[
    "Biscuit", "Clover", "Thunder", "Bramble", "Pepper", "Juniper", "Ser Trots", "Comet", "Hazel", "Duchess", "Rook",
    "Barley", "Whisper", "Maple", "Bluebell", "Old Tom", "Nutmeg", "Storm", "Pippin", "Ember", "Ghost", "Marigold",
    "Bolt", "Sorrel", "Winnow", "Flint", "Honey", "Sir Neighs-a-Lot", "Dapple", "Gale",
];
const DARK_NAMES: &[&str] = &["Ashfall", "Grimm", "Hollow", "Mourn", "Rattlebones", "Cinder", "Vesper", "Wraith", "Nocturne", "Dread"];

impl Mount {
    /// A new mount of `breed` at tier I, named and coated at random.
    pub fn new(breed: Breed, rng: &mut Rng) -> Mount {
        let names = if breed == Breed::Nightmare { DARK_NAMES } else { NAMES };
        Mount {
            breed,
            tier: 1,
            name: rng.pick(names).copied().unwrap_or("Biscuit").to_string(),
            coat: rng.below(breed.coats() as u64) as u8,
            id: rng.next_u64(),
        }
    }

    pub fn tier_index(&self) -> usize {
        (self.tier.clamp(1, MAX_TIER) - 1) as usize
    }

    pub fn stats(&self) -> MountStats {
        let (s, j, h) = self.breed.build();
        let t = self.tier_index();
        MountStats { speed: SPEED[t] * s, jump: JUMP[t] * j, health: (HEALTH[t] * h).round() }
    }

    /// "Courser", "Dread Charger"...
    pub fn title(&self) -> &'static str {
        self.breed.titles()[self.tier_index()]
    }

    /// What training to the next tier costs (copper), or None at the top.
    pub fn training_cost(&self) -> Option<u32> {
        if self.tier >= MAX_TIER {
            return None;
        }
        let scale = self.breed.price().unwrap_or(400) as f64 / 320.0;
        Some((TRAINING[self.tier_index()] as f64 * scale).round() as u32)
    }

    /// One line of numbers for a tooltip.
    pub fn describe(&self) -> String {
        let s = self.stats();
        let jump = if s.jump > 0.0 { format!("jumps {:.1} blocks", s.jump_blocks()) } else { "dashes".to_string() };
        format!("{:.1} blocks/s, {jump}, {:.0} health", s.blocks_per_second(), s.health)
    }
}

/// How long a mount that died needs before it can be called again (ticks).
pub const REST_TICKS: u64 = 20 * 120;
/// How long a mount waits unridden, with its rider away, before it goes home (ticks).
pub const WAIT_TICKS: u64 = 20 * 60;
/// Riding XP: Taming XP per block ridden on your own mount.
pub const XP_PER_BLOCK: f64 = 0.4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_improve_and_cost_more() {
        let mut rng = Rng::new(3);
        for breed in Breed::ALL {
            let mut m = Mount::new(breed, &mut rng);
            assert_eq!(Breed::from_key(breed.key()), Some(breed));
            let mut last = m.stats();
            let mut last_cost = 0;
            while let Some(cost) = m.training_cost() {
                assert!(cost > last_cost);
                last_cost = cost;
                m.tier += 1;
                let s = m.stats();
                assert!(s.speed > last.speed && s.health >= last.health);
                last = s;
            }
            assert_eq!(m.tier, MAX_TIER);
            // Within what the game allows for horses.
            assert!(last.speed <= 0.3375 * 1.12 && last.jump <= 1.06 && last.health <= 64.0);
            assert!(!m.describe().is_empty());
        }
        let pony = Mount::new(Breed::Horse, &mut rng);
        assert_eq!(pony.title(), "Pony");
        assert!((pony.stats().blocks_per_second() - 8.4).abs() < 0.2);
        let j = MountStats { speed: 0.0, jump: 1.0, health: 0.0 }.jump_blocks();
        assert!((j - 5.3).abs() < 0.1, "{j}");
        assert!(Breed::Nightmare.price().is_none());
        assert!(Mount::new(Breed::Nightmare, &mut rng).id != Mount::new(Breed::Nightmare, &mut rng).id);
    }
}
