//! Passive bonuses granted by skill levels. Pure formulas, so balancing happens in one place and
//! the UI can show exactly what a level gives.
use super::Skill;

/// Chance (0..1) that a gathering break drops double. 0.5% per level, 50% at 100.
pub fn double_drop_chance(level: u32) -> f64 {
    (level as f64 * 0.005).min(0.5)
}

/// Multiplier on block break speed for the skill's tool. +0.4% per level, +40% at 100.
pub fn break_speed_multiplier(level: u32) -> f32 {
    1.0 + level as f32 * 0.004
}

/// Multiplier on damage dealt with the skill's weapon. +0.25% per level, +25% at 100.
pub fn damage_multiplier(skill: Skill, level: u32) -> f32 {
    match skill {
        Skill::Swords | Skill::Axes | Skill::Archery => 1.0 + level as f32 * 0.0025,
        _ => 1.0,
    }
}

/// Flat bonus damage for unarmed hits: up to +4 at level 100.
pub fn unarmed_bonus(level: u32) -> f32 {
    (level as f32 / 25.0).min(4.0)
}

/// Chance of a critical hit (×1.5) with swords: 0.12% per level, 12% at 100.
pub fn sword_crit_chance(level: u32) -> f64 {
    level as f64 * 0.0012
}

/// Bonus damage that ignores armor with axes: up to +3 at level 100.
pub fn axe_armor_pierce(level: u32) -> f32 {
    (level as f32 / 33.0).min(3.0)
}

/// Fraction of incoming damage removed by Defense: 0.15% per level, 15% at 100.
pub fn defense_reduction(level: u32) -> f32 {
    (level as f32 * 0.0015).min(0.15)
}

/// Chance to roll out of a fall, halving its damage. Doubled while sneaking (a graceful roll).
pub fn roll_chance(level: u32, sneaking: bool) -> f64 {
    let base = level as f64 * 0.004;
    (if sneaking { base * 2.0 } else { base }).min(0.8)
}

/// Chance to dodge an attack, halving its damage: 0.08% per level, 8% at 100.
pub fn dodge_chance(level: u32) -> f64 {
    level as f64 * 0.0008
}

/// Chance to get an arrow back after a hit: 0.3% per level.
pub fn arrow_retrieval_chance(level: u32) -> f64 {
    (level as f64 * 0.003).min(0.3)
}

/// Bonus maximum mana from the Magic skill.
pub fn magic_max_mana(level: u32) -> f32 {
    level as f32 * 1.5
}

/// Multiplier on mana regeneration from the Magic skill.
pub fn magic_regen_multiplier(level: u32) -> f32 {
    1.0 + level as f32 * 0.01
}

/// Level at which farming replants harvested crops automatically.
pub const AUTO_REPLANT_LEVEL: u32 = 25;

/// A passive as the UI lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct PerkLine {
    pub name: &'static str,
    pub value: String,
}

fn pct(f: f64) -> String {
    format!("{:.1}%", f * 100.0)
}

/// The passives a skill gives at `level`, for the character screen.
pub fn describe(skill: Skill, level: u32) -> Vec<PerkLine> {
    let line = |name, value| PerkLine { name, value };
    match skill {
        Skill::Mining | Skill::Woodcutting | Skill::Excavation => vec![
            line("Double Drops", pct(double_drop_chance(level))),
            line("Tool Speed", format!("+{}", pct(break_speed_multiplier(level) as f64 - 1.0))),
        ],
        Skill::Farming => vec![
            line("Double Harvest", pct(double_drop_chance(level))),
            line(
                "Auto-Replant",
                if level >= AUTO_REPLANT_LEVEL { "Yes".into() } else { format!("at level {AUTO_REPLANT_LEVEL}") },
            ),
        ],
        Skill::Swords => vec![
            line("Damage", format!("+{}", pct(damage_multiplier(skill, level) as f64 - 1.0))),
            line("Critical Strike", pct(sword_crit_chance(level))),
        ],
        Skill::Axes => vec![
            line("Damage", format!("+{}", pct(damage_multiplier(skill, level) as f64 - 1.0))),
            line("Armor Pierce", format!("+{:.1}", axe_armor_pierce(level))),
        ],
        Skill::Archery => vec![
            line("Damage", format!("+{}", pct(damage_multiplier(skill, level) as f64 - 1.0))),
            line("Arrow Retrieval", pct(arrow_retrieval_chance(level))),
        ],
        Skill::Unarmed => vec![line("Bonus Damage", format!("+{:.1}", unarmed_bonus(level)))],
        Skill::Defense => vec![line("Damage Reduction", pct(defense_reduction(level) as f64))],
        Skill::Acrobatics => vec![
            line("Roll Chance", pct(roll_chance(level, false))),
            line("Graceful Roll", pct(roll_chance(level, true))),
            line("Dodge", pct(dodge_chance(level))),
        ],
        Skill::Magic => vec![
            line("Bonus Mana", format!("+{:.0}", magic_max_mana(level))),
            line("Mana Regen", format!("+{}", pct(magic_regen_multiplier(level) as f64 - 1.0))),
        ],
        Skill::Fishing => vec![line("Treasure Chance", pct(double_drop_chance(level) * 0.6))],
        Skill::Taming | Skill::Smithing | Skill::Alchemy => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps() {
        assert_eq!(double_drop_chance(0), 0.0);
        assert_eq!(double_drop_chance(100), 0.5);
        assert_eq!(double_drop_chance(1000), 0.5);
        assert!(roll_chance(100, true) <= 0.8);
        assert!((defense_reduction(100) - 0.15).abs() < 1e-6);
    }

    #[test]
    fn every_skill_describes() {
        for s in Skill::ALL {
            let _ = describe(s, 50);
        }
        assert_eq!(describe(Skill::Mining, 20)[0].value, "10.0%");
        assert_eq!(describe(Skill::Farming, 30)[1].value, "Yes");
    }
}
