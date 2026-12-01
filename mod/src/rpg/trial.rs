//! Shrine trials: right-click a wayside shrine to call down waves of foes. Survive them all
//! and the shrine grants a blessing (a long buff), coins and sometimes gear. Each shrine can be
//! won once a day per player.
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;

/// What a shrine grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blessing {
    /// Regeneration and extra hearts.
    Vigor,
    /// Haste and luck.
    Fortune,
    /// Strength.
    Might,
    /// Speed and jump.
    Swiftness,
}

impl Blessing {
    pub const ALL: [Blessing; 4] = [Blessing::Vigor, Blessing::Fortune, Blessing::Might, Blessing::Swiftness];

    pub const fn name(self) -> &'static str {
        match self {
            Blessing::Vigor => "Blessing of Vigor",
            Blessing::Fortune => "Blessing of Fortune",
            Blessing::Might => "Blessing of Might",
            Blessing::Swiftness => "Blessing of Swiftness",
        }
    }

    /// The status effects it gives: (effect id, amplifier).
    pub const fn effects(self) -> &'static [(&'static str, u8)] {
        match self {
            Blessing::Vigor => &[("minecraft:regeneration", 0), ("minecraft:health_boost", 1)],
            Blessing::Fortune => &[("minecraft:haste", 1), ("minecraft:luck", 1)],
            Blessing::Might => &[("minecraft:strength", 0), ("minecraft:resistance", 0)],
            Blessing::Swiftness => &[("minecraft:speed", 1), ("minecraft:jump_boost", 1)],
        }
    }

    /// How long it lasts, in ticks (ten minutes).
    pub const DURATION: i32 = 20 * 60 * 10;
}

/// One trial: its waves (each a list of creatures) and what it pays.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub waves: Vec<Vec<&'static str>>,
    pub blessing: Blessing,
    pub coins: u32,
    /// Chance of a piece of gear on success.
    pub gear_chance: f64,
}

const FOES: [&[&str]; 3] = [
    &["minecraft:zombie", "minecraft:skeleton", "minecraft:spider"],
    &["minecraft:zombie", "minecraft:skeleton", "minecraft:husk", "minecraft:stray", "minecraft:creeper"],
    &["minecraft:vindicator", "minecraft:pillager", "minecraft:witch", "minecraft:skeleton"],
];

/// The trial a shrine sets on `day`; `level` (the item level of the area) makes it harder.
pub fn of(shrine_seed: u64, day: u32, level: u32) -> Trial {
    let mut rng = Rng::new(combine(shrine_seed ^ 0x7121A1, day as u64));
    let n_waves = 3 + (level >= 15) as usize;
    let waves = (0..n_waves)
        .map(|w| {
            let pool = FOES[w.min(FOES.len() - 1)];
            let count = 2 + w + (level / 12) as usize;
            (0..count).map(|_| *rng.pick(pool).unwrap_or(&"minecraft:zombie")).collect()
        })
        .collect();
    let blessing = *rng.pick(&Blessing::ALL).unwrap_or(&Blessing::Vigor);
    Trial { waves, blessing, coins: 20 + level * 4, gear_chance: 0.35 }
}

/// Whether a player may try a shrine today (`won` is the day they last won it).
pub fn available(won: Option<u32>, today: u32) -> bool {
    won.is_none_or(|d| d < today)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trials_escalate_and_change_daily() {
        let t = of(42, 3, 5);
        assert_eq!(t.waves.len(), 3);
        assert!(t.waves.windows(2).all(|w| w[1].len() > w[0].len()));
        assert_eq!(t, of(42, 3, 5));
        assert!((0..10).any(|d| of(42, d, 5) != t));
        assert_eq!(of(42, 3, 20).waves.len(), 4);
        assert!(available(None, 0) && available(Some(2), 3) && !available(Some(3), 3));
    }
}
