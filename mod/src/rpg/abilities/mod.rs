//! Active abilities: skill-granted moves the player triggers from the ability bar.
//!
//! An ability's *definition* (what it is, when it unlocks, how it scales) lives here; its
//! *effects* in the world are applied by the adapter (`game/abilities.rs`). Spells join the same
//! bar later as another kind of [`Action`].
pub mod bar;

pub use bar::{AbilityBar, BAR_SLOTS, Cooldowns};

use crate::rpg::skills::{Skill, SkillSet};

/// Ticks per second.
pub const TPS: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ability {
    Leap,
    Dash,
    SuperBreaker,
    TreeFeller,
    GigaDrill,
    BountifulHarvest,
    BladeFlurry,
    SkullSplitter,
    Volley,
    Berserk,
    ShieldWall,
    Lunge,
    HurlAxe,
    PiercingShot,
    Shockwave,
    SecondWind,
    BlastMining,
    GreenThumb,
    AnglersFortune,
}

/// How an ability plays out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Happens at once.
    Instant,
    /// Lasts [`Ability::duration_ticks`].
    Buff,
}

impl Ability {
    pub const ALL: [Ability; 19] = [
        Ability::Leap,
        Ability::Dash,
        Ability::SuperBreaker,
        Ability::TreeFeller,
        Ability::GigaDrill,
        Ability::BountifulHarvest,
        Ability::BladeFlurry,
        Ability::SkullSplitter,
        Ability::Volley,
        Ability::Berserk,
        Ability::ShieldWall,
        Ability::Lunge,
        Ability::HurlAxe,
        Ability::PiercingShot,
        Ability::Shockwave,
        Ability::SecondWind,
        Ability::BlastMining,
        Ability::GreenThumb,
        Ability::AnglersFortune,
    ];

    /// The permanent key, as saved on the ability bar and in cooldowns.
    pub const fn key(self) -> &'static str {
        match self {
            Ability::Leap => "leap",
            Ability::Dash => "dash",
            Ability::SuperBreaker => "super_breaker",
            Ability::TreeFeller => "tree_feller",
            Ability::GigaDrill => "giga_drill",
            Ability::BountifulHarvest => "bountiful_harvest",
            Ability::BladeFlurry => "blade_flurry",
            Ability::SkullSplitter => "skull_splitter",
            Ability::Volley => "volley",
            Ability::Berserk => "berserk",
            Ability::ShieldWall => "shield_wall",
            Ability::Lunge => "lunge",
            Ability::HurlAxe => "hurl_axe",
            Ability::PiercingShot => "piercing_shot",
            Ability::Shockwave => "shockwave",
            Ability::SecondWind => "second_wind",
            Ability::BlastMining => "blast_mining",
            Ability::GreenThumb => "green_thumb",
            Ability::AnglersFortune => "anglers_fortune",
        }
    }

    pub fn from_key(key: &str) -> Option<Ability> {
        Ability::ALL.into_iter().find(|a| a.key() == key)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Ability::Leap => "Leap",
            Ability::Dash => "Dash",
            Ability::SuperBreaker => "Super Breaker",
            Ability::TreeFeller => "Tree Feller",
            Ability::GigaDrill => "Giga Drill",
            Ability::BountifulHarvest => "Bountiful Harvest",
            Ability::BladeFlurry => "Blade Flurry",
            Ability::SkullSplitter => "Skull Splitter",
            Ability::Volley => "Volley",
            Ability::Berserk => "Berserk",
            Ability::ShieldWall => "Shield Wall",
            Ability::Lunge => "Lunge",
            Ability::HurlAxe => "Hurl Axe",
            Ability::PiercingShot => "Piercing Shot",
            Ability::Shockwave => "Shockwave",
            Ability::SecondWind => "Second Wind",
            Ability::BlastMining => "Blast Mining",
            Ability::GreenThumb => "Green Thumb",
            Ability::AnglersFortune => "Angler's Fortune",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Ability::Leap => "Spring forward and up where you look.",
            Ability::Dash => "Burst a short distance along the ground.",
            Ability::SuperBreaker => "Mine at blistering speed, every ore drops triple.",
            Ability::TreeFeller => "The next log you chop brings down the whole tree.",
            Ability::GigaDrill => "Dig at blistering speed, every block drops triple.",
            Ability::BountifulHarvest => "Harvest and replant every grown crop around you.",
            Ability::BladeFlurry => "A sweeping cut that strikes everything in front of you.",
            Ability::SkullSplitter => "A heavy cleave that strikes all around and slows.",
            Ability::Volley => "Loose a fan of arrows where you aim.",
            Ability::Berserk => "Fight with fury: more strength and speed.",
            Ability::ShieldWall => "Brace: resist and absorb incoming damage.",
            Ability::Lunge => "Dart forward and cut down whatever is ahead of you.",
            Ability::HurlAxe => "Throw a spinning axe at your target, knocking it back.",
            Ability::PiercingShot => "An arrow that passes through every foe in a line.",
            Ability::Shockwave => "Pound the ground: foes around you are hurled away and slowed.",
            Ability::SecondWind => "Catch your breath: recover health at once and regenerate.",
            Ability::BlastMining => "Blow open the rock where you look. You're spared the blast.",
            Ability::GreenThumb => "Crops around you shoot up several stages of growth.",
            Ability::AnglersFortune => "For a while, luck favours your line and catches teach twice as much.",
        }
    }

    /// The skill that grants the ability.
    pub const fn skill(self) -> Skill {
        match self {
            Ability::Leap | Ability::Dash => Skill::Acrobatics,
            Ability::SuperBreaker => Skill::Mining,
            Ability::TreeFeller => Skill::Woodcutting,
            Ability::GigaDrill => Skill::Excavation,
            Ability::BountifulHarvest => Skill::Farming,
            Ability::BladeFlurry => Skill::Swords,
            Ability::SkullSplitter => Skill::Axes,
            Ability::Volley => Skill::Archery,
            Ability::Berserk => Skill::Unarmed,
            Ability::ShieldWall | Ability::SecondWind => Skill::Defense,
            Ability::Lunge => Skill::Swords,
            Ability::HurlAxe => Skill::Axes,
            Ability::PiercingShot => Skill::Archery,
            Ability::Shockwave => Skill::Unarmed,
            Ability::BlastMining => Skill::Mining,
            Ability::GreenThumb => Skill::Farming,
            Ability::AnglersFortune => Skill::Fishing,
        }
    }

    /// The skill level that unlocks the ability.
    pub const fn unlock_level(self) -> u32 {
        match self {
            Ability::Leap => 0,
            Ability::Dash => 20,
            Ability::Lunge
            | Ability::HurlAxe
            | Ability::PiercingShot
            | Ability::Shockwave
            | Ability::SecondWind
            | Ability::BlastMining
            | Ability::GreenThumb => 25,
            _ => 5,
        }
    }

    pub const fn kind(self) -> Kind {
        match self {
            Ability::SuperBreaker
            | Ability::TreeFeller
            | Ability::GigaDrill
            | Ability::Berserk
            | Ability::ShieldWall
            | Ability::AnglersFortune => Kind::Buff,
            _ => Kind::Instant,
        }
    }

    pub const fn icon_item(self) -> &'static str {
        match self {
            Ability::Leap => "minecraft:rabbit_foot",
            Ability::Dash => "minecraft:feather",
            Ability::SuperBreaker => "minecraft:diamond_pickaxe",
            Ability::TreeFeller => "minecraft:diamond_axe",
            Ability::GigaDrill => "minecraft:diamond_shovel",
            Ability::BountifulHarvest => "minecraft:golden_hoe",
            Ability::BladeFlurry => "minecraft:diamond_sword",
            Ability::SkullSplitter => "minecraft:netherite_axe",
            Ability::Volley => "minecraft:crossbow",
            Ability::Berserk => "minecraft:blaze_powder",
            Ability::ShieldWall => "minecraft:shield",
            Ability::Lunge => "minecraft:iron_sword",
            Ability::HurlAxe => "minecraft:iron_axe",
            Ability::PiercingShot => "minecraft:spectral_arrow",
            Ability::Shockwave => "minecraft:heavy_core",
            Ability::SecondWind => "minecraft:golden_apple",
            Ability::BlastMining => "minecraft:tnt",
            Ability::GreenThumb => "minecraft:bone_meal",
            Ability::AnglersFortune => "minecraft:tropical_fish",
        }
    }

    /// Cooldown after use, shortened by up to a quarter at level 100.
    pub fn cooldown_ticks(self, level: u32) -> u64 {
        let base_secs: u64 = match self {
            Ability::Leap => 6,
            Ability::Dash => 5,
            Ability::HurlAxe => 8,
            Ability::Lunge => 10,
            Ability::PiercingShot | Ability::Shockwave => 15,
            Ability::GreenThumb => 45,
            Ability::BlastMining => 60,
            Ability::SecondWind => 120,
            Ability::AnglersFortune => 300,
            Ability::BladeFlurry | Ability::SkullSplitter => 12,
            Ability::Volley => 15,
            Ability::BountifulHarvest => 60,
            Ability::Berserk | Ability::ShieldWall => 90,
            Ability::SuperBreaker | Ability::TreeFeller | Ability::GigaDrill => 120,
        };
        let base = base_secs * TPS;
        base - base * level.min(100) as u64 / 400
    }

    /// How long a buff lasts: 3 s plus 1 s per 8 levels (Angler's Fortune: a minute plus
    /// a second per level).
    pub fn duration_ticks(self, level: u32) -> u64 {
        match self.kind() {
            Kind::Instant => 0,
            Kind::Buff if matches!(self, Ability::AnglersFortune) => (60 + level.min(100) as u64) * TPS,
            Kind::Buff => (3 + level.min(100) as u64 / 8) * TPS,
        }
    }

    /// Health Second Wind restores.
    pub fn second_wind_heal(level: u32) -> f32 {
        6.0 + level.min(100) as f32 / 8.0
    }

    /// Blast Mining's explosion power (TNT is 4).
    pub fn blast_power(level: u32) -> f32 {
        2.0 + level.min(100) as f32 / 50.0
    }

    /// Growth stages Green Thumb adds to each crop.
    pub fn growth_stages(level: u32) -> u32 {
        2 + level.min(100) / 40
    }

    /// Damage dealt by striking abilities.
    pub fn damage(self, level: u32) -> f32 {
        match self {
            Ability::BladeFlurry => 5.0 + level as f32 / 12.0,
            Ability::SkullSplitter => 7.0 + level as f32 / 10.0,
            Ability::Volley => 4.0 + level as f32 / 20.0,
            Ability::Lunge => 6.0 + level as f32 / 10.0,
            Ability::HurlAxe => 7.0 + level as f32 / 10.0,
            Ability::PiercingShot => 8.0 + level as f32 / 10.0,
            Ability::Shockwave => 4.0 + level as f32 / 15.0,
            _ => 0.0,
        }
    }

    /// Arrows loosed by Volley.
    pub fn volley_arrows(level: u32) -> u32 {
        3 + level.min(100) / 25
    }

    /// Whether `skills` meet the unlock requirement.
    pub fn unlocked(self, skills: &SkillSet) -> bool {
        skills.level(self.skill()) >= self.unlock_level()
    }

    /// Abilities a skill grants, in unlock order.
    pub fn of_skill(skill: Skill) -> impl Iterator<Item = Ability> {
        Ability::ALL.into_iter().filter(move |a| a.skill() == skill)
    }

    /// Abilities that unlock between two levels of a skill (exclusive `from`, inclusive `to`).
    pub fn unlocked_between(skill: Skill, from: u32, to: u32) -> Vec<Ability> {
        Ability::of_skill(skill).filter(|a| a.unlock_level() > from && a.unlock_level() <= to).collect()
    }
}

/// Why an ability can't be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseError {
    EmptySlot,
    Unknown,
    Locked { skill: Skill, level: u32 },
    Cooldown { remaining_ticks: u64 },
    /// A spell the player hasn't learned.
    NotLearned,
    /// Not enough mana for the spell.
    NoMana { need: u32 },
}

impl UseError {
    pub fn message(self) -> String {
        match self {
            UseError::EmptySlot => "Nothing in that slot. Assign abilities on the Character sheet (K).".into(),
            UseError::Unknown => "That ability no longer exists.".into(),
            UseError::Locked { skill, level } => format!("Needs {} level {level}.", skill.name()),
            UseError::Cooldown { remaining_ticks } => {
                format!("Ready in {:.1}s", remaining_ticks as f64 / TPS as f64)
            }
            UseError::NotLearned => "You haven't learned that spell.".into(),
            UseError::NoMana { need } => format!("Not enough mana ({need} needed)."),
        }
    }
}

/// A successful activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activation {
    pub ability: Ability,
    /// The player's level in the ability's skill.
    pub level: u32,
    /// When a buff ends (game tick); `now` for instant abilities.
    pub until: u64,
}

/// Validates using the ability in `slot` at game time `now` and starts its cooldown.
pub fn activate(
    skills: &SkillSet,
    bar: &AbilityBar,
    cooldowns: &mut Cooldowns,
    slot: usize,
    now: u64,
) -> Result<Activation, UseError> {
    let key = bar.get(slot).ok_or(UseError::EmptySlot)?;
    let ability = Ability::from_key(key).ok_or(UseError::Unknown)?;
    if !ability.unlocked(skills) {
        return Err(UseError::Locked { skill: ability.skill(), level: ability.unlock_level() });
    }
    let remaining = cooldowns.remaining(key, now);
    if remaining > 0 {
        return Err(UseError::Cooldown { remaining_ticks: remaining });
    }
    let level = skills.level(ability.skill());
    cooldowns.start(key, now + ability.cooldown_ticks(level));
    Ok(Activation { ability, level, until: now + ability.duration_ticks(level) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_unique_and_roundtrip() {
        for a in Ability::ALL {
            assert_eq!(Ability::from_key(a.key()), Some(a));
        }
        let mut keys: Vec<_> = Ability::ALL.iter().map(|a| a.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), Ability::ALL.len());
    }

    #[test]
    fn scaling() {
        assert_eq!(Ability::Leap.cooldown_ticks(0), 120);
        assert_eq!(Ability::Leap.cooldown_ticks(100), 90);
        assert_eq!(Ability::SuperBreaker.duration_ticks(0), 60);
        assert_eq!(Ability::SuperBreaker.duration_ticks(100), 300);
        assert_eq!(Ability::Leap.duration_ticks(100), 0);
        assert!(Ability::BladeFlurry.damage(100) > Ability::BladeFlurry.damage(0));
        assert_eq!(Ability::volley_arrows(100), 7);
    }

    #[test]
    fn unlocks() {
        assert_eq!(Ability::unlocked_between(Skill::Acrobatics, 0, 25), vec![Ability::Dash]);
        assert_eq!(Ability::unlocked_between(Skill::Mining, 4, 5), vec![Ability::SuperBreaker]);
        assert_eq!(Ability::unlocked_between(Skill::Mining, 5, 50), vec![Ability::BlastMining]);
        assert!(Ability::unlocked_between(Skill::Mining, 25, 100).is_empty());
        // Most combat and gathering skills have a path of two abilities.
        for skill in [Skill::Mining, Skill::Farming, Skill::Swords, Skill::Axes, Skill::Archery, Skill::Unarmed, Skill::Defense, Skill::Acrobatics] {
            assert_eq!(Ability::of_skill(skill).count(), 2, "{skill:?}");
        }
        assert_eq!(Ability::AnglersFortune.duration_ticks(0), 1200);
        assert!(Ability::Leap.unlocked(&SkillSet::default()));
    }

    #[test]
    fn activation_rules() {
        let mut skills = SkillSet::default();
        let mut bar = AbilityBar::default();
        let mut cds = Cooldowns::default();
        assert_eq!(activate(&skills, &bar, &mut cds, 0, 100), Err(UseError::EmptySlot));

        bar.set(0, Some(Ability::SuperBreaker.key().into()));
        assert_eq!(
            activate(&skills, &bar, &mut cds, 0, 100),
            Err(UseError::Locked { skill: Skill::Mining, level: 5 })
        );

        skills.set_level(Skill::Mining, 10);
        let a = activate(&skills, &bar, &mut cds, 0, 100).unwrap();
        assert_eq!(a.ability, Ability::SuperBreaker);
        assert_eq!(a.until, 100 + Ability::SuperBreaker.duration_ticks(10));
        let cd = Ability::SuperBreaker.cooldown_ticks(10);
        assert_eq!(
            activate(&skills, &bar, &mut cds, 0, 110),
            Err(UseError::Cooldown { remaining_ticks: cd - 10 })
        );
        assert!(activate(&skills, &bar, &mut cds, 0, 100 + cd).is_ok());

        bar.set(1, Some("gone".into()));
        assert_eq!(activate(&skills, &bar, &mut cds, 1, 0), Err(UseError::Unknown));
    }
}
