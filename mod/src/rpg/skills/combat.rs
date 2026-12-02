//! Combat passives: how skill levels change damage dealt, taken and from falls. Pure functions:
//! the caller supplies the levels and the random rolls (`0.0..1.0`), so results are testable.
use super::{Skill, perks};

/// Vanilla weapon ids, for building the item → skill table at startup.
pub fn vanilla_weapon_ids() -> Vec<String> {
    const MATERIALS: [&str; 7] = ["wooden", "stone", "copper", "iron", "golden", "diamond", "netherite"];
    let mut ids = Vec::new();
    for m in MATERIALS {
        ids.push(format!("minecraft:{m}_sword"));
        ids.push(format!("minecraft:{m}_axe"));
    }
    ids.extend(["minecraft:bow".into(), "minecraft:crossbow".into()]);
    ids.extend(["dagger", "scimitar", "glaive", "greatsword", "battleaxe", "warhammer"].map(|w| format!("rpg:{w}")));
    ids
}

/// The outcome of the attacker's passives on one hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outgoing {
    pub damage: f32,
    pub critical: bool,
}

/// Applies the attacker's skill to a hit. `skill` is the skill the weapon trains (`Unarmed` for
/// an empty hand), `level` their level in it.
pub fn outgoing(skill: Skill, level: u32, damage: f32, crit_roll: f64) -> Outgoing {
    let mut damage = damage * perks::damage_multiplier(skill, level);
    let mut critical = false;
    match skill {
        Skill::Unarmed => damage += perks::unarmed_bonus(level),
        Skill::Axes => damage += perks::axe_armor_pierce(level),
        Skill::Swords if crit_roll < perks::sword_crit_chance(level) => {
            damage *= 1.5;
            critical = true;
        }
        _ => {}
    }
    Outgoing { damage, critical }
}

/// The outcome of the defender's passives on one hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Incoming {
    pub damage: f32,
    pub dodged: bool,
}

/// Applies the defender's Defense and Acrobatics (dodge) to an attack.
pub fn incoming(defense: u32, acrobatics: u32, damage: f32, dodge_roll: f64) -> Incoming {
    let mut damage = damage * (1.0 - perks::defense_reduction(defense));
    let dodged = dodge_roll < perks::dodge_chance(acrobatics);
    if dodged {
        damage *= 0.5;
    }
    Incoming { damage, dodged }
}

/// Whether an Acrobatics roll softens a fall, and the new damage multiplier.
pub fn fall(acrobatics: u32, sneaking: bool, multiplier: f32, roll: f64) -> Option<f32> {
    (roll < perks::roll_chance(acrobatics, sneaking)).then_some(multiplier * 0.5)
}

/// Damage types that count as an attack for Defense and dodging.
pub fn is_attack(damage_type: &str) -> bool {
    matches!(
        damage_type,
        "minecraft:mob_attack"
            | "minecraft:mob_attack_no_aggro"
            | "minecraft:player_attack"
            | "minecraft:arrow"
            | "minecraft:mob_projectile"
            | "minecraft:trident"
            | "minecraft:thrown"
            | "minecraft:sting"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_ids() {
        let ids = vanilla_weapon_ids();
        assert!(ids.contains(&"minecraft:netherite_sword".to_string()));
        assert!(ids.contains(&"minecraft:bow".to_string()));
        assert!(ids.iter().all(|id| super::super::sources::weapon_skill(Some(id)).is_some()));
    }

    #[test]
    fn outgoing_scales() {
        assert_eq!(outgoing(Skill::Swords, 0, 6.0, 0.99), Outgoing { damage: 6.0, critical: false });
        let crit = outgoing(Skill::Swords, 100, 6.0, 0.0);
        assert!(crit.critical);
        assert!((crit.damage - 6.0 * 1.25 * 1.5).abs() < 1e-4);
        assert!((outgoing(Skill::Unarmed, 100, 1.0, 0.5).damage - 5.0).abs() < 1e-4);
        assert!(outgoing(Skill::Axes, 99, 7.0, 0.5).damage > 7.0 * 1.2);
    }

    #[test]
    fn incoming_reduces() {
        let hit = incoming(100, 0, 10.0, 0.99);
        assert!((hit.damage - 8.5).abs() < 1e-4);
        assert!(!hit.dodged);
        let dodge = incoming(0, 100, 10.0, 0.0);
        assert!(dodge.dodged);
        assert!((dodge.damage - 5.0).abs() < 1e-4);
    }

    #[test]
    fn falls() {
        assert_eq!(fall(0, false, 1.0, 0.0), None);
        assert_eq!(fall(100, false, 1.0, 0.1), Some(0.5));
        assert_eq!(fall(100, false, 1.0, 0.9), None);
        assert_eq!(fall(50, true, 1.0, 0.3), Some(0.5)); // graceful roll doubles the chance
    }
}
