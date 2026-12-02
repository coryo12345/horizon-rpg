//! Armour sets: the mod's own armour, each set with its own look (a base armour, a dye and a
//! trim) and a bonus for wearing all four pieces.

/// One of the mod's armour sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmourSet {
    /// Dark steel plate with sea-green seams, worn by the delve wardens.
    Warden,
    /// Violet robes stitched with gold stars.
    Arcanist,
    /// Black leathers and a green half-mask.
    Nightstalker,
    /// Crimson scale and gold, cut from a wyrm.
    Dragonscale,
}

/// A set's look over its base armour (leather for the dyed sets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub dye: Option<u32>,
    pub trim_pattern: &'static str,
    pub trim_material: &'static str,
}

/// What a full set gives.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SetBonus {
    /// A vanilla effect kept up while the set is worn (by `Effects` field name), and its level.
    pub effect: Option<(&'static str, i32)>,
    pub spell_power: f32,
    pub mana: f32,
    pub mana_regen: f32,
}

impl ArmourSet {
    pub const ALL: [ArmourSet; 4] = [ArmourSet::Warden, ArmourSet::Arcanist, ArmourSet::Nightstalker, ArmourSet::Dragonscale];

    /// The id stem of its pieces (`rpg:<key>_helmet` ...) and of its equipment asset.
    pub const fn key(self) -> &'static str {
        match self {
            ArmourSet::Warden => "warden",
            ArmourSet::Arcanist => "arcanist",
            ArmourSet::Nightstalker => "nightstalker",
            ArmourSet::Dragonscale => "dragonscale",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            ArmourSet::Warden => "Wardenplate",
            ArmourSet::Arcanist => "Arcanist's Regalia",
            ArmourSet::Nightstalker => "Nightstalker's Garb",
            ArmourSet::Dragonscale => "Dragonscale",
        }
    }

    /// The set a base item belongs to.
    pub fn of(base_id: &str) -> Option<ArmourSet> {
        let path = base_id.strip_prefix("rpg:")?;
        let (stem, piece) = path.rsplit_once('_')?;
        if !matches!(piece, "helmet" | "chestplate" | "leggings" | "boots") {
            return None;
        }
        ArmourSet::ALL.into_iter().find(|s| s.key() == stem)
    }

    pub const fn bonus(self) -> SetBonus {
        let none = SetBonus { effect: None, spell_power: 0.0, mana: 0.0, mana_regen: 0.0 };
        match self {
            ArmourSet::Warden => SetBonus { effect: Some(("resistance", 0)), ..none },
            ArmourSet::Arcanist => SetBonus { spell_power: 0.25, mana: 40.0, mana_regen: 0.5, ..none },
            ArmourSet::Nightstalker => SetBonus { effect: Some(("speed", 0)), ..none },
            ArmourSet::Dragonscale => SetBonus { effect: Some(("fire_resistance", 0)), ..none },
        }
    }

    /// How it looks when worn: its base armour (the item's template), a dye, and a trim.
    pub const fn look(self) -> Look {
        match self {
            ArmourSet::Warden => Look { dye: None, trim_pattern: "minecraft:silence", trim_material: "minecraft:diamond" },
            ArmourSet::Arcanist => Look { dye: Some(0x5A2E90), trim_pattern: "minecraft:spire", trim_material: "minecraft:gold" },
            ArmourSet::Nightstalker => Look { dye: Some(0x2A2A30), trim_pattern: "minecraft:eye", trim_material: "minecraft:emerald" },
            ArmourSet::Dragonscale => Look { dye: None, trim_pattern: "minecraft:rib", trim_material: "minecraft:redstone" },
        }
    }

    /// The tooltip line for its bonus.
    pub const fn describe(self) -> &'static str {
        match self {
            ArmourSet::Warden => "Set (4): Resistance I",
            ArmourSet::Arcanist => "Set (4): +25% Spell Power, +40 Mana, faster mana",
            ArmourSet::Nightstalker => "Set (4): Speed I",
            ArmourSet::Dragonscale => "Set (4): immune to fire and lava",
        }
    }
}

/// The sets worn in full, given the base ids of the worn armour.
pub fn full_sets<'a>(worn: impl IntoIterator<Item = &'a str>) -> Vec<ArmourSet> {
    let mut counts = [0u8; ArmourSet::ALL.len()];
    for id in worn {
        if let Some(s) = ArmourSet::of(id) {
            counts[s as usize] += 1;
        }
    }
    ArmourSet::ALL.into_iter().filter(|s| counts[*s as usize] >= 4).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::loot::{BASES, Class, Slot, base};

    #[test]
    fn every_set_has_four_pieces() {
        for set in ArmourSet::ALL {
            for (piece, slot) in [("helmet", Slot::Head), ("chestplate", Slot::Chest), ("leggings", Slot::Legs), ("boots", Slot::Feet)] {
                let id = format!("rpg:{}_{piece}", set.key());
                let b = base(&id).unwrap_or_else(|| panic!("missing {id}"));
                assert_eq!((b.class, b.slot), (Class::Armor, slot), "{id}");
                assert_eq!(ArmourSet::of(b.id), Some(set));
            }
        }
        assert_eq!(BASES.iter().filter(|b| ArmourSet::of(b.id).is_some()).count(), 16);
        assert_eq!(ArmourSet::of("minecraft:iron_helmet"), None);
        assert_eq!(ArmourSet::of("rpg:warden_sword"), None);
    }

    #[test]
    fn full_sets_need_all_four() {
        let three = ["rpg:warden_helmet", "rpg:warden_chestplate", "rpg:warden_leggings", "rpg:arcanist_boots"];
        assert!(full_sets(three).is_empty());
        let four = ["rpg:warden_helmet", "rpg:warden_chestplate", "rpg:warden_leggings", "rpg:warden_boots"];
        assert_eq!(full_sets(four), vec![ArmourSet::Warden]);
    }
}
