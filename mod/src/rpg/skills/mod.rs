//! mcMMO-style skills: doing things earns XP in the matching skill; levels grant passives,
//! ranks and active abilities.
pub mod combat;
pub mod curve;
pub mod perks;
pub mod placed;
pub mod progress;
pub mod sources;

pub use curve::{MAX_LEVEL, Rank};
pub use progress::{LevelUp, SkillProgress, SkillSet};

/// Every skill. The discriminant order is the display order; saves use [`Skill::key`], never
/// the discriminant, so skills can be added or reordered safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Skill {
    Mining,
    Woodcutting,
    Excavation,
    Farming,
    Fishing,
    Swords,
    Axes,
    Archery,
    Unarmed,
    Defense,
    Acrobatics,
    Magic,
    Taming,
    Smithing,
    Alchemy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Gathering,
    Combat,
    Movement,
    Arcane,
    Craft,
}

impl Category {
    pub const fn name(self) -> &'static str {
        match self {
            Category::Gathering => "Gathering",
            Category::Combat => "Combat",
            Category::Movement => "Movement",
            Category::Arcane => "Arcane",
            Category::Craft => "Crafting",
        }
    }
}

impl Skill {
    pub const COUNT: usize = 15;
    pub const ALL: [Skill; Skill::COUNT] = [
        Skill::Mining,
        Skill::Woodcutting,
        Skill::Excavation,
        Skill::Farming,
        Skill::Fishing,
        Skill::Swords,
        Skill::Axes,
        Skill::Archery,
        Skill::Unarmed,
        Skill::Defense,
        Skill::Acrobatics,
        Skill::Magic,
        Skill::Taming,
        Skill::Smithing,
        Skill::Alchemy,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// The permanent save key.
    pub const fn key(self) -> &'static str {
        match self {
            Skill::Mining => "mining",
            Skill::Woodcutting => "woodcutting",
            Skill::Excavation => "excavation",
            Skill::Farming => "farming",
            Skill::Fishing => "fishing",
            Skill::Swords => "swords",
            Skill::Axes => "axes",
            Skill::Archery => "archery",
            Skill::Unarmed => "unarmed",
            Skill::Defense => "defense",
            Skill::Acrobatics => "acrobatics",
            Skill::Magic => "magic",
            Skill::Taming => "taming",
            Skill::Smithing => "smithing",
            Skill::Alchemy => "alchemy",
        }
    }

    pub fn from_key(key: &str) -> Option<Skill> {
        Skill::ALL.into_iter().find(|s| s.key() == key)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Skill::Mining => "Mining",
            Skill::Woodcutting => "Woodcutting",
            Skill::Excavation => "Excavation",
            Skill::Farming => "Farming",
            Skill::Fishing => "Fishing",
            Skill::Swords => "Swords",
            Skill::Axes => "Axes",
            Skill::Archery => "Archery",
            Skill::Unarmed => "Unarmed",
            Skill::Defense => "Defense",
            Skill::Acrobatics => "Acrobatics",
            Skill::Magic => "Magic",
            Skill::Taming => "Taming",
            Skill::Smithing => "Smithing",
            Skill::Alchemy => "Alchemy",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Skill::Mining => "Break stone and ores. More drops, faster digging.",
            Skill::Woodcutting => "Fell trees. More logs, and in time, whole trees at once.",
            Skill::Excavation => "Dig dirt, sand and gravel. Unearth buried treasure.",
            Skill::Farming => "Harvest grown crops. Bigger harvests and replanting.",
            Skill::Fishing => "Catch fish. Better treasure and quicker bites.",
            Skill::Swords => "Fight with swords. Critical strikes and bleeding wounds.",
            Skill::Axes => "Fight with axes. Armor-piercing blows and cleaves.",
            Skill::Archery => "Hit with bows and crossbows. Longer shots earn more.",
            Skill::Unarmed => "Fight barehanded. Heavier fists and berserk fury.",
            Skill::Defense => "Take hits and live. Shrug off damage and knockback.",
            Skill::Acrobatics => "Fall and run. Roll out of falls, dodge, leap and dash.",
            Skill::Magic => "Spend mana on spells. More mana, faster regeneration.",
            Skill::Taming => "Tame and fight beside animals. Stronger companions.",
            Skill::Smithing => "Repair and smelt. Better repairs, salvage gear.",
            Skill::Alchemy => "Brew potions. Longer effects and extra potions.",
        }
    }

    pub const fn category(self) -> Category {
        match self {
            Skill::Mining | Skill::Woodcutting | Skill::Excavation | Skill::Farming | Skill::Fishing => {
                Category::Gathering
            }
            Skill::Swords | Skill::Axes | Skill::Archery | Skill::Unarmed | Skill::Defense | Skill::Taming => {
                Category::Combat
            }
            Skill::Acrobatics => Category::Movement,
            Skill::Magic => Category::Arcane,
            Skill::Smithing | Skill::Alchemy => Category::Craft,
        }
    }

    /// A vanilla item that represents the skill in menus.
    pub const fn icon_item(self) -> &'static str {
        match self {
            Skill::Mining => "minecraft:iron_pickaxe",
            Skill::Woodcutting => "minecraft:iron_axe",
            Skill::Excavation => "minecraft:iron_shovel",
            Skill::Farming => "minecraft:iron_hoe",
            Skill::Fishing => "minecraft:fishing_rod",
            Skill::Swords => "minecraft:iron_sword",
            Skill::Axes => "minecraft:golden_axe",
            Skill::Archery => "minecraft:bow",
            Skill::Unarmed => "minecraft:leather",
            Skill::Defense => "minecraft:shield",
            Skill::Acrobatics => "minecraft:feather",
            Skill::Magic => "minecraft:amethyst_shard",
            Skill::Taming => "minecraft:bone",
            Skill::Smithing => "minecraft:anvil",
            Skill::Alchemy => "minecraft:brewing_stand",
        }
    }

    /// The text colour used for this skill's name and XP popups (0xRRGGBB).
    pub const fn color(self) -> u32 {
        match self.category() {
            Category::Gathering => 0x7FD46A,
            Category::Combat => 0xE8664A,
            Category::Movement => 0x7BC8F0,
            Category::Arcane => 0xB77CF2,
            Category::Craft => 0xE8C25A,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_complete_and_ordered() {
        for (i, s) in Skill::ALL.iter().enumerate() {
            assert_eq!(s.index(), i);
        }
    }

    #[test]
    fn keys_roundtrip_and_unique() {
        for s in Skill::ALL {
            assert_eq!(Skill::from_key(s.key()), Some(s));
        }
        let mut keys: Vec<_> = Skill::ALL.iter().map(|s| s.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), Skill::COUNT);
        assert_eq!(Skill::from_key("nope"), None);
    }
}
