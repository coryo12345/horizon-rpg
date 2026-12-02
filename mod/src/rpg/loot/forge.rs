//! The forge: what a blacksmith can do to a piece of gear. **Honing** (+1 to +5) strengthens
//! its base stats and affixes, for coin and the metal it's made of. **Reforging** rerolls its
//! affixes. **Imbuing** gives a weapon an element that acts on every hit, for a catalyst.
use super::{Base, Class, Gear, Rarity};
use crate::rpg::util::rng::Rng;

/// The most a piece can be honed.
pub const MAX_HONE: u8 = 5;

/// How much each step of honing adds to base stats and to affixes.
pub const HONE_BASE: f32 = 0.08;
pub const HONE_AFFIX: f32 = 0.06;

/// An element a weapon can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Imbue {
    /// Sets foes alight.
    Flame,
    /// Slows foes.
    Frost,
    /// Poisons foes.
    Venom,
    /// Now and then arcs to another foe nearby.
    Storm,
    /// Hits the undead much harder.
    Radiant,
    /// Heals the wielder for part of each hit.
    Vampiric,
}

impl Imbue {
    pub const ALL: [Imbue; 6] = [Imbue::Flame, Imbue::Frost, Imbue::Venom, Imbue::Storm, Imbue::Radiant, Imbue::Vampiric];

    pub const fn tag(self) -> u8 {
        match self {
            Imbue::Flame => 0,
            Imbue::Frost => 1,
            Imbue::Venom => 2,
            Imbue::Storm => 3,
            Imbue::Radiant => 4,
            Imbue::Vampiric => 5,
        }
    }

    pub fn from_tag(t: u8) -> Option<Imbue> {
        Self::ALL.into_iter().find(|i| i.tag() == t)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Imbue::Flame => "Flame",
            Imbue::Frost => "Frost",
            Imbue::Venom => "Venom",
            Imbue::Storm => "Storm",
            Imbue::Radiant => "Radiant",
            Imbue::Vampiric => "Vampiric",
        }
    }

    pub const fn describe(self) -> &'static str {
        match self {
            Imbue::Flame => "sets foes alight",
            Imbue::Frost => "chills foes, slowing them",
            Imbue::Venom => "poisons foes",
            Imbue::Storm => "1 hit in 4 arcs to another foe",
            Imbue::Radiant => "+50% damage to the undead",
            Imbue::Vampiric => "heals you for 15% of each hit",
        }
    }

    /// What it takes to imbue: an item and how many.
    pub const fn catalyst(self) -> (&'static str, u32) {
        match self {
            Imbue::Flame => ("minecraft:blaze_powder", 4),
            Imbue::Frost => ("minecraft:packed_ice", 8),
            Imbue::Venom => ("minecraft:spider_eye", 8),
            Imbue::Storm => ("minecraft:copper_ingot", 16),
            Imbue::Radiant => ("minecraft:glowstone_dust", 12),
            Imbue::Vampiric => ("minecraft:fermented_spider_eye", 4),
        }
    }

    pub const fn color(self) -> u32 {
        match self {
            Imbue::Flame => 0xF07A2A,
            Imbue::Frost => 0x8AD8F0,
            Imbue::Venom => 0x6AC84A,
            Imbue::Storm => 0xA0A8FF,
            Imbue::Radiant => 0xF8E070,
            Imbue::Vampiric => 0xC8304A,
        }
    }
}

/// What an imbued hit does besides its damage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OnHit {
    /// Multiplies the hit's damage.
    pub damage_mult: f32,
    pub fire_ticks: i32,
    pub slow_ticks: i32,
    pub poison_ticks: i32,
    /// Health back to the wielder.
    pub heal: f32,
    /// Damage arcing to one other foe nearby.
    pub arc: f32,
}

/// What a hit of `damage` with `imbue` does. `undead` is the target; `roll` in [0, 1).
pub fn on_hit(imbue: Imbue, damage: f32, undead: bool, roll: f64) -> OnHit {
    let mut h = OnHit { damage_mult: 1.0, ..OnHit::default() };
    match imbue {
        Imbue::Flame => h.fire_ticks = 60,
        Imbue::Frost => h.slow_ticks = 50,
        Imbue::Venom => h.poison_ticks = 60,
        Imbue::Storm if roll < 0.25 => h.arc = (damage * 0.6).max(2.0),
        Imbue::Storm => {}
        Imbue::Radiant if undead => h.damage_mult = 1.5,
        Imbue::Radiant => {}
        Imbue::Vampiric => h.heal = damage * 0.15,
    }
    h
}

/// The metal (or other stuff) a base is made of, for honing.
pub fn material(base: &Base) -> &'static str {
    let id = base.id;
    if id.contains("netherite") {
        "minecraft:netherite_scrap"
    } else if id.contains("diamond") {
        "minecraft:diamond"
    } else if id.contains("golden") {
        "minecraft:gold_ingot"
    } else if id.contains("iron") || id.contains("chainmail") {
        "minecraft:iron_ingot"
    } else if id.contains("stone") {
        "minecraft:cobblestone"
    } else if id.contains("leather") {
        "minecraft:leather"
    } else if base.class == Class::Ranged {
        "minecraft:string"
    } else if base.class == Class::Focus {
        "minecraft:amethyst_shard"
    } else {
        "minecraft:iron_ingot"
    }
}

/// What honing `gear` one step costs: coins (copper) and a material. None at the top.
pub fn hone_cost(gear: &Gear) -> Option<(u32, &'static str, u32)> {
    if gear.honed >= MAX_HONE {
        return None;
    }
    let base = gear.base_info()?;
    let step = gear.honed as u32 + 1;
    let coins = (20 + gear.level * 3) * step * step;
    let mat = material(base);
    let n = match mat {
        "minecraft:netherite_scrap" | "minecraft:diamond" => step,
        "minecraft:cobblestone" | "minecraft:string" => step * 8,
        _ => step * 3,
    };
    Some((coins, mat, n))
}

/// What a reforge costs (copper): more for rarer, higher gear.
pub fn reforge_cost(gear: &Gear) -> Option<u32> {
    (gear.rarity > Rarity::Common).then(|| (40 + gear.level * 6) * (1 + gear.rarity.tag() as u32))
}

/// What imbuing costs in coin (the catalyst besides).
pub fn imbue_cost(gear: &Gear) -> u32 {
    80 + gear.level * 4
}

/// Whether `gear` can carry an element: weapons only.
pub fn can_imbue(gear: &Gear) -> bool {
    gear.base_info().is_some_and(|b| matches!(b.class, Class::Melee | Class::Ranged))
}

/// One step of honing.
pub fn hone(gear: &mut Gear) -> bool {
    if gear.honed >= MAX_HONE {
        return false;
    }
    gear.honed += 1;
    true
}

/// New affixes, same base, rarity, level, honing and element. Keeps a legendary's title.
pub fn reforge(gear: &mut Gear, rng: &mut Rng) -> bool {
    let Some(base) = gear.base_info() else { return false };
    if gear.rarity == Rarity::Common {
        return false;
    }
    let fresh = Gear::roll(base, gear.rarity, gear.level, rng);
    gear.affixes = fresh.affixes;
    gear.name = fresh.name;
    true
}

pub fn imbue(gear: &mut Gear, element: Imbue) -> bool {
    if !can_imbue(gear) {
        return false;
    }
    gear.imbue = Some(element);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::loot::{BASES, base};

    #[test]
    fn honing_strengthens_and_costs_more() {
        let mut rng = Rng::new(4);
        let b = base("minecraft:iron_sword").unwrap();
        let mut g = Gear::roll(b, Rarity::Rare, 12, &mut rng);
        let damage = |g: &Gear| g.modifiers().iter().find(|m| m.attribute == "minecraft:attack_damage" && m.id.contains("base")).map(|m| m.amount).unwrap();
        let before = damage(&g);
        let mut last_cost = 0;
        while let Some((coins, mat, n)) = hone_cost(&g) {
            assert_eq!(mat, "minecraft:iron_ingot");
            assert!(coins > last_cost && n > 0);
            last_cost = coins;
            assert!(hone(&mut g));
        }
        assert_eq!(g.honed, MAX_HONE);
        assert!(!hone(&mut g));
        assert!((damage(&g) - before * (1.0 + HONE_BASE as f64 * 5.0)).abs() < 1e-4);
        assert!(g.display_name().ends_with("+5"), "{}", g.display_name());
        for b in BASES {
            let _ = material(b);
        }
        assert_eq!(material(base("minecraft:diamond_helmet").unwrap()), "minecraft:diamond");
    }

    #[test]
    fn reforging_and_imbuing() {
        let mut rng = Rng::new(9);
        let sword = base("minecraft:diamond_sword").unwrap();
        let mut g = Gear::roll(sword, Rarity::Epic, 25, &mut rng);
        g.honed = 2;
        let old = g.affixes.clone();
        let mut changed = false;
        for _ in 0..5 {
            reforge(&mut g, &mut rng);
            changed |= g.affixes != old;
        }
        assert!(changed && g.honed == 2 && g.rarity == Rarity::Epic && g.affixes.len() == old.len());
        assert!(imbue(&mut g, Imbue::Flame));
        assert_eq!(g.imbue, Some(Imbue::Flame));
        let helm = base("minecraft:iron_helmet").unwrap();
        let mut h = Gear::roll(helm, Rarity::Rare, 12, &mut rng);
        assert!(!imbue(&mut h, Imbue::Frost));
        let plain = Gear::plain(sword);
        assert_eq!(reforge_cost(&plain), None);
        // Every element round-trips and does something.
        for i in Imbue::ALL {
            assert_eq!(Imbue::from_tag(i.tag()), Some(i));
            let hit = on_hit(i, 8.0, true, 0.1);
            assert!(hit != OnHit { damage_mult: 1.0, ..OnHit::default() }, "{i:?}");
        }
        assert_eq!(on_hit(Imbue::Radiant, 8.0, false, 0.1).damage_mult, 1.0);
    }
}
