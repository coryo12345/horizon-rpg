//! Magic: schools, spells, the spellbook of what a player knows, and mana.
//!
//! Spells sit on the same bar as abilities (as `spell:<key>` actions) and share cooldowns and
//! requests. They cost mana, scale with their tier (I–V, raised by reading higher tomes) and
//! the Magic skill, and their world effects live in the adapter (`game/spells.rs`).
pub mod book;
pub mod mana;

pub use book::{Learned, Spellbook};
pub use mana::Mana;

use crate::rpg::abilities::TPS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum School {
    Pyromancy,
    Cryomancy,
    Storm,
    Nature,
    Arcane,
    Shadow,
    Holy,
}

impl School {
    pub const ALL: [School; 7] = [
        School::Pyromancy,
        School::Cryomancy,
        School::Storm,
        School::Nature,
        School::Arcane,
        School::Shadow,
        School::Holy,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            School::Pyromancy => "pyromancy",
            School::Cryomancy => "cryomancy",
            School::Storm => "storm",
            School::Nature => "nature",
            School::Arcane => "arcane",
            School::Shadow => "shadow",
            School::Holy => "holy",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            School::Pyromancy => "Pyromancy",
            School::Cryomancy => "Cryomancy",
            School::Storm => "Storm",
            School::Nature => "Nature",
            School::Arcane => "Arcane",
            School::Shadow => "Shadow",
            School::Holy => "Holy",
        }
    }

    pub const fn color(self) -> u32 {
        match self {
            School::Pyromancy => 0xF2643A,
            School::Cryomancy => 0x7FD8F5,
            School::Storm => 0xE8E06A,
            School::Nature => 0x6CCB5F,
            School::Arcane => 0xB77CF2,
            School::Shadow => 0x8A6AA8,
            School::Holy => 0xFFE9A8,
        }
    }

    /// The tome item for this school's spells (`rpg:tome_<school>`).
    pub fn tome_item(self) -> String {
        format!("rpg:tome_{}", self.key())
    }

    pub fn from_key(key: &str) -> Option<School> {
        School::ALL.into_iter().find(|s| s.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Spell {
    Firebolt,
    Fireball,
    FlameWave,
    IceShard,
    FrostNova,
    Gust,
    ChainLightning,
    Heal,
    Entangle,
    Blink,
    ManaShield,
    LifeDrain,
    WitherBolt,
    Smite,
    Sanctuary,
    Blizzard,
    Tempest,
    Rejuvenate,
    ArcaneBarrage,
    ShadowStep,
    Radiance,
    Meteor,
    GlacialSpike,
    BallLightning,
    CallOfTheWild,
    GravityWell,
    SoulSwap,
    Consecrate,
    SpectralSteed,
}

/// The highest tier a spell reaches.
pub const MAX_TIER: u8 = 5;

impl Spell {
    pub const ALL: [Spell; 29] = [
        Spell::Firebolt,
        Spell::Fireball,
        Spell::FlameWave,
        Spell::IceShard,
        Spell::FrostNova,
        Spell::Gust,
        Spell::ChainLightning,
        Spell::Heal,
        Spell::Entangle,
        Spell::Blink,
        Spell::ManaShield,
        Spell::LifeDrain,
        Spell::WitherBolt,
        Spell::Smite,
        Spell::Sanctuary,
        Spell::Blizzard,
        Spell::Tempest,
        Spell::Rejuvenate,
        Spell::ArcaneBarrage,
        Spell::ShadowStep,
        Spell::Radiance,
        Spell::Meteor,
        Spell::GlacialSpike,
        Spell::BallLightning,
        Spell::CallOfTheWild,
        Spell::GravityWell,
        Spell::SoulSwap,
        Spell::Consecrate,
        Spell::SpectralSteed,
    ];

    /// The permanent key, as saved in spellbooks and tomes.
    pub const fn key(self) -> &'static str {
        match self {
            Spell::Firebolt => "firebolt",
            Spell::Fireball => "fireball",
            Spell::FlameWave => "flame_wave",
            Spell::IceShard => "ice_shard",
            Spell::FrostNova => "frost_nova",
            Spell::Gust => "gust",
            Spell::ChainLightning => "chain_lightning",
            Spell::Heal => "heal",
            Spell::Entangle => "entangle",
            Spell::Blink => "blink",
            Spell::ManaShield => "mana_shield",
            Spell::LifeDrain => "life_drain",
            Spell::WitherBolt => "wither_bolt",
            Spell::Smite => "smite",
            Spell::Sanctuary => "sanctuary",
            Spell::Blizzard => "blizzard",
            Spell::Tempest => "tempest",
            Spell::Rejuvenate => "rejuvenate",
            Spell::ArcaneBarrage => "arcane_barrage",
            Spell::ShadowStep => "shadow_step",
            Spell::Radiance => "radiance",
            Spell::Meteor => "meteor",
            Spell::GlacialSpike => "glacial_spike",
            Spell::BallLightning => "ball_lightning",
            Spell::CallOfTheWild => "call_of_the_wild",
            Spell::GravityWell => "gravity_well",
            Spell::SoulSwap => "soul_swap",
            Spell::SpectralSteed => "spectral_steed",
            Spell::Consecrate => "consecrate",
        }
    }

    pub fn from_key(key: &str) -> Option<Spell> {
        Spell::ALL.into_iter().find(|s| s.key() == key)
    }

    /// The bar action key: `spell:<key>`.
    pub fn action_key(self) -> String {
        format!("spell:{}", self.key())
    }

    pub const fn name(self) -> &'static str {
        match self {
            Spell::Firebolt => "Firebolt",
            Spell::Fireball => "Fireball",
            Spell::FlameWave => "Flame Wave",
            Spell::IceShard => "Ice Shard",
            Spell::FrostNova => "Frost Nova",
            Spell::Gust => "Gust",
            Spell::ChainLightning => "Chain Lightning",
            Spell::Heal => "Heal",
            Spell::Entangle => "Entangle",
            Spell::Blink => "Blink",
            Spell::ManaShield => "Mana Shield",
            Spell::LifeDrain => "Life Drain",
            Spell::WitherBolt => "Wither Bolt",
            Spell::Smite => "Smite",
            Spell::Sanctuary => "Sanctuary",
            Spell::Blizzard => "Blizzard",
            Spell::Tempest => "Tempest",
            Spell::Rejuvenate => "Rejuvenate",
            Spell::ArcaneBarrage => "Arcane Barrage",
            Spell::ShadowStep => "Shadow Step",
            Spell::Radiance => "Radiance",
            Spell::Meteor => "Meteor",
            Spell::GlacialSpike => "Glacial Spike",
            Spell::BallLightning => "Ball Lightning",
            Spell::CallOfTheWild => "Call of the Wild",
            Spell::GravityWell => "Gravity Well",
            Spell::SoulSwap => "Soul Swap",
            Spell::SpectralSteed => "Spectral Steed",
            Spell::Consecrate => "Consecrate",
        }
    }

    pub const fn school(self) -> School {
        match self {
            Spell::Firebolt | Spell::Fireball | Spell::FlameWave | Spell::Meteor => School::Pyromancy,
            Spell::IceShard | Spell::FrostNova | Spell::Blizzard | Spell::GlacialSpike => School::Cryomancy,
            Spell::Gust | Spell::ChainLightning | Spell::Tempest | Spell::BallLightning => School::Storm,
            Spell::Heal | Spell::Entangle | Spell::Rejuvenate | Spell::CallOfTheWild => School::Nature,
            Spell::Blink | Spell::ManaShield | Spell::ArcaneBarrage | Spell::GravityWell => School::Arcane,
            Spell::LifeDrain | Spell::WitherBolt | Spell::ShadowStep | Spell::SoulSwap | Spell::SpectralSteed => School::Shadow,
            Spell::Smite | Spell::Sanctuary | Spell::Radiance | Spell::Consecrate => School::Holy,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Spell::Firebolt => "Hurl a bolt of flame that sets its target alight.",
            Spell::Fireball => "A searing blast where you aim. Spares the ground.",
            Spell::FlameWave => "Fire washes over everything in front of you.",
            Spell::IceShard => "A shard of ice that wounds, chills and slows.",
            Spell::FrostNova => "Frost bursts out from you, freezing all around.",
            Spell::Gust => "A howling wind charge that hurls foes back.",
            Spell::ChainLightning => "Lightning strikes your target and leaps to others.",
            Spell::Heal => "Mend your wounds.",
            Spell::Entangle => "Roots seize your target in place.",
            Spell::Blink => "Vanish and reappear where you look.",
            Spell::ManaShield => "A barrier of mana absorbs incoming harm.",
            Spell::LifeDrain => "Draw life from your target into yourself.",
            Spell::WitherBolt => "Curse your target to wither away.",
            Spell::Smite => "Holy lightning. Undead suffer double.",
            Spell::Sanctuary => "Bless yourself and nearby allies with recovery.",
            Spell::Blizzard => "Call down a storm of ice where you aim, freezing all caught in it.",
            Spell::Tempest => "Lightning strikes every foe around you.",
            Spell::Rejuvenate => "Lasting renewal for you and the players near you.",
            Spell::ArcaneBarrage => "Bolts of force seek out several foes in front of you.",
            Spell::ShadowStep => "Step through the shadows behind your target and strike, unseen.",
            Spell::Radiance => "Holy light bursts from you, searing foes (undead most) and mending you.",
            Spell::Meteor => "Call a burning star down where you aim. It lands a moment later.",
            Spell::GlacialSpike => "A line of ice spikes bursts from the ground, tossing foes into the air.",
            Spell::BallLightning => "A crackling orb drifts ahead, zapping every foe it passes.",
            Spell::CallOfTheWild => "Wolves answer your call and fight at your side for a while.",
            Spell::GravityWell => "A rift where you aim drags foes into it, then bursts.",
            Spell::SoulSwap => "Trade places with your target, leaving it dazed and blind.",
            Spell::SpectralSteed => "A ghostly nightmare rises beneath you and runs where you will, until the spell fades.",
            Spell::Consecrate => "Hallow the ground at your feet: foes on it burn, allies on it mend.",
        }
    }

    /// A vanilla item that stands for the spell in menus.
    pub const fn icon_item(self) -> &'static str {
        match self {
            Spell::Firebolt => "minecraft:fire_charge",
            Spell::Fireball => "minecraft:magma_cream",
            Spell::FlameWave => "minecraft:blaze_powder",
            Spell::IceShard => "minecraft:prismarine_shard",
            Spell::FrostNova => "minecraft:blue_ice",
            Spell::Gust => "minecraft:wind_charge",
            Spell::ChainLightning => "minecraft:lightning_rod",
            Spell::Heal => "minecraft:glistering_melon_slice",
            Spell::Entangle => "minecraft:vine",
            Spell::Blink => "minecraft:ender_pearl",
            Spell::ManaShield => "minecraft:amethyst_shard",
            Spell::LifeDrain => "minecraft:fermented_spider_eye",
            Spell::WitherBolt => "minecraft:wither_rose",
            Spell::Smite => "minecraft:golden_sword",
            Spell::Sanctuary => "minecraft:totem_of_undying",
            Spell::Blizzard => "minecraft:snowball",
            Spell::Tempest => "minecraft:trident",
            Spell::Rejuvenate => "minecraft:golden_carrot",
            Spell::ArcaneBarrage => "minecraft:echo_shard",
            Spell::ShadowStep => "minecraft:ink_sac",
            Spell::Radiance => "minecraft:glowstone_dust",
            Spell::Meteor => "minecraft:fire_coral",
            Spell::GlacialSpike => "minecraft:packed_ice",
            Spell::BallLightning => "minecraft:heart_of_the_sea",
            Spell::CallOfTheWild => "minecraft:bone",
            Spell::GravityWell => "minecraft:ender_eye",
            Spell::SoulSwap => "minecraft:soul_lantern",
            Spell::SpectralSteed => "minecraft:phantom_membrane",
            Spell::Consecrate => "minecraft:bell",
        }
    }

    /// Mana cost at tier I; higher tiers cost a little more.
    pub fn mana_cost(self, tier: u8) -> f32 {
        let base = match self {
            Spell::Firebolt | Spell::IceShard => 12.0,
            Spell::Gust | Spell::Blink | Spell::Entangle => 15.0,
            Spell::SoulSwap => 20.0,
            Spell::SpectralSteed => 35.0,
            Spell::GlacialSpike => 25.0,
            Spell::BallLightning | Spell::GravityWell => 40.0,
            Spell::Meteor | Spell::Consecrate => 45.0,
            Spell::CallOfTheWild => 50.0,
            Spell::Heal | Spell::LifeDrain | Spell::ShadowStep => 20.0,
            Spell::FlameWave | Spell::FrostNova | Spell::WitherBolt | Spell::Smite | Spell::ArcaneBarrage => 25.0,
            Spell::Fireball | Spell::ChainLightning | Spell::ManaShield | Spell::Radiance | Spell::Rejuvenate => 30.0,
            Spell::Blizzard | Spell::Tempest => 35.0,
            Spell::Sanctuary => 40.0,
        };
        base * (1.0 + 0.1 * (tier.clamp(1, MAX_TIER) - 1) as f32)
    }

    pub fn cooldown_ticks(self) -> u64 {
        let secs: f64 = match self {
            Spell::Firebolt | Spell::IceShard => 1.0,
            Spell::LifeDrain | Spell::Gust => 2.0,
            Spell::Blink | Spell::Entangle | Spell::WitherBolt | Spell::ArcaneBarrage => 4.0,
            Spell::Smite | Spell::FlameWave => 5.0,
            Spell::Fireball | Spell::ChainLightning | Spell::FrostNova | Spell::Heal | Spell::ShadowStep => 6.0,
            Spell::Radiance | Spell::SoulSwap => 8.0,
            Spell::GlacialSpike => 6.0,
            Spell::Blizzard | Spell::Tempest => 10.0,
            Spell::Meteor | Spell::BallLightning => 12.0,
            Spell::GravityWell => 15.0,
            Spell::Consecrate => 20.0,
            Spell::CallOfTheWild | Spell::SpectralSteed => 60.0,
            Spell::Rejuvenate => 15.0,
            Spell::ManaShield => 20.0,
            Spell::Sanctuary => 30.0,
        };
        (secs * TPS as f64) as u64
    }

    /// Base power at tier I (damage for attacks, health for heals).
    fn base_power(self) -> f32 {
        match self {
            Spell::Firebolt => 5.0,
            Spell::Fireball => 7.0,
            Spell::FlameWave => 4.0,
            Spell::IceShard => 5.0,
            Spell::FrostNova => 4.0,
            Spell::Gust => 2.0,
            Spell::ChainLightning => 6.0,
            Spell::Heal => 6.0,
            Spell::Entangle => 2.0,
            Spell::Blink => 0.0,
            Spell::ManaShield => 4.0,
            Spell::LifeDrain => 4.0,
            Spell::WitherBolt => 3.0,
            Spell::Smite => 6.0,
            Spell::Sanctuary => 0.0,
            Spell::Blizzard => 5.0,
            Spell::Tempest => 5.0,
            Spell::Rejuvenate => 3.0,
            Spell::ArcaneBarrage => 3.5,
            Spell::ShadowStep => 6.0,
            Spell::Radiance => 4.0,
            Spell::Meteor => 10.0,
            Spell::GlacialSpike => 6.0,
            Spell::BallLightning => 2.5,
            Spell::CallOfTheWild => 0.0,
            Spell::GravityWell => 1.5,
            Spell::SoulSwap => 4.0,
            Spell::Consecrate => 2.0,
            Spell::SpectralSteed => 0.0,
        }
    }

    /// How hard the spell hits (or heals): +25% per tier above I, +0.5% per Magic level.
    pub fn power(self, tier: u8, magic_level: u32) -> f32 {
        let tier_mult = 1.0 + 0.25 * (tier.clamp(1, MAX_TIER) - 1) as f32;
        self.base_power() * tier_mult * (1.0 + magic_level.min(100) as f32 * 0.005)
    }

    /// How far a targeted spell reaches, in blocks.
    pub fn range(self, tier: u8) -> f64 {
        match self {
            Spell::Blink => 8.0 + 2.0 * tier as f64,
            Spell::FlameWave | Spell::FrostNova | Spell::Sanctuary | Spell::Radiance | Spell::Rejuvenate => 4.0 + 0.5 * tier as f64,
            Spell::Tempest => 8.0 + tier as f64,
            Spell::GlacialSpike => 10.0 + tier as f64,
            Spell::ArcaneBarrage | Spell::ShadowStep => 16.0,
            _ => 24.0,
        }
    }

    /// Effect duration for spells that apply one.
    pub fn duration_ticks(self, tier: u8) -> i32 {
        let t = tier.clamp(1, MAX_TIER) as i32;
        match self {
            Spell::Entangle => 40 + 20 * t,
            Spell::WitherBolt => 80 + 20 * t,
            Spell::ManaShield => 200 + 40 * t,
            Spell::Sanctuary => 100 + 40 * t,
            Spell::Rejuvenate => 160 + 40 * t,
            Spell::Blizzard => 60 + 20 * t,
            Spell::ShadowStep => 40 + 10 * t,
            Spell::SoulSwap => 40 + 10 * t,
            Spell::GlacialSpike => 40 + 10 * t,
            Spell::CallOfTheWild => 400 + 100 * t,
            Spell::SpectralSteed => 600 + 300 * t,
            Spell::IceShard | Spell::FrostNova => 60 + 20 * t,
            Spell::Firebolt | Spell::FlameWave => 60 + 20 * t,
            _ => 0,
        }
    }

    /// How many foes Tempest strikes and Arcane Barrage seeks.
    pub fn max_targets(self, tier: u8) -> usize {
        let t = tier.clamp(1, MAX_TIER) as usize;
        match self {
            Spell::Tempest => 1 + t,
            Spell::ArcaneBarrage => 2 + t,
            _ => 1,
        }
    }

    /// The reach of spells that work an area away from the caster: Meteor's blast, Gravity
    /// Well's pull, Consecrate's hallowed ground.
    pub fn area_radius(self, tier: u8) -> f64 {
        let t = tier.clamp(1, MAX_TIER) as f64;
        match self {
            Spell::Meteor => 3.0 + 0.5 * t,
            Spell::GravityWell => 5.0 + 0.5 * t,
            Spell::Consecrate => 4.0 + 0.5 * t,
            _ => 0.0,
        }
    }

    /// Steps of spells that play out over time: Ball Lightning's drift (two ticks each),
    /// Gravity Well's pulls and Consecrate's pulses (half a second each).
    pub fn pulses(self, tier: u8) -> u32 {
        let t = tier.clamp(1, MAX_TIER) as u32;
        match self {
            Spell::BallLightning => 20 + 5 * t,
            Spell::GravityWell => 8,
            Spell::Consecrate => 6 + t,
            _ => 1,
        }
    }

    /// Wolves Call of the Wild brings: one, two at tier III, three at tier V.
    pub fn wolves(tier: u8) -> u32 {
        1 + (tier.clamp(1, MAX_TIER) as u32 - 1) / 2
    }

    /// Blizzard's radius where it lands.
    pub fn blizzard_radius(tier: u8) -> f64 {
        2.5 + 0.5 * tier.clamp(1, MAX_TIER) as f64
    }

    /// Lightning jumps for Chain Lightning.
    pub fn chain_jumps(tier: u8) -> u32 {
        1 + tier.clamp(1, MAX_TIER) as u32
    }
}

/// Roman numerals for tiers.
pub fn tier_numeral(tier: u8) -> &'static str {
    match tier {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_unique_and_roundtrip() {
        for s in Spell::ALL {
            assert_eq!(Spell::from_key(s.key()), Some(s));
            assert!(s.mana_cost(1) > 0.0);
        }
        let mut keys: Vec<_> = Spell::ALL.iter().map(|s| s.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), Spell::ALL.len());
        for school in School::ALL {
            assert!(Spell::ALL.iter().filter(|s| s.school() == school).count() >= 3, "{school:?} needs three spells");
            assert_eq!(School::from_key(school.key()), Some(school));
        }
    }

    #[test]
    fn scaling() {
        assert_eq!(Spell::Firebolt.power(1, 0), 5.0);
        assert!((Spell::Firebolt.power(5, 0) - 10.0).abs() < 1e-5);
        assert!((Spell::Firebolt.power(1, 100) - 7.5).abs() < 1e-5);
        assert!(Spell::Firebolt.mana_cost(5) > Spell::Firebolt.mana_cost(1));
        assert_eq!(Spell::Firebolt.action_key(), "spell:firebolt");
        assert_eq!(tier_numeral(3), "III");
        assert_eq!(School::Pyromancy.tome_item(), "rpg:tome_pyromancy");
        assert_eq!((Spell::wolves(1), Spell::wolves(3), Spell::wolves(5)), (1, 2, 3));
        assert_eq!(Spell::BallLightning.pulses(1), 25);
        assert!(Spell::Meteor.area_radius(5) > Spell::Meteor.area_radius(1));
        for school in School::ALL {
            assert!(Spell::ALL.iter().filter(|s| s.school() == school).count() >= 4, "{school:?}");
        }
    }
}
