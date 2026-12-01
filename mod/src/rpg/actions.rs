//! What can sit on the ability bar: skill abilities and spells, behind one activation rule.
use crate::rpg::abilities::{Ability, UseError};
use crate::rpg::magic::{Mana, Spell};
use crate::rpg::profile::PlayerProfile;
use crate::rpg::skills::Skill;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Ability(Ability),
    Spell(Spell),
}

const SPELL_PREFIX: &str = "spell:";

impl Action {
    /// Parses a bar key: an ability key, or `spell:<key>`.
    pub fn parse(key: &str) -> Option<Action> {
        match key.strip_prefix(SPELL_PREFIX) {
            Some(spell) => Spell::from_key(spell).map(Action::Spell),
            None => Ability::from_key(key).map(Action::Ability),
        }
    }

    pub fn key(self) -> String {
        match self {
            Action::Ability(a) => a.key().to_string(),
            Action::Spell(s) => s.action_key(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Action::Ability(a) => a.name(),
            Action::Spell(s) => s.name(),
        }
    }

    pub fn icon_item(self) -> &'static str {
        match self {
            Action::Ability(a) => a.icon_item(),
            Action::Spell(s) => s.icon_item(),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Action::Ability(a) => a.description(),
            Action::Spell(s) => s.description(),
        }
    }

    /// Every ability (by skill) then every spell (by school).
    pub fn all() -> Vec<Action> {
        Ability::ALL.iter().map(|a| Action::Ability(*a)).chain(crate::rpg::magic::Spell::ALL.iter().map(|s| Action::Spell(*s))).collect()
    }

    /// How to get it, when the player hasn't: "Swords level 50", "Find a tome".
    pub fn requirement(self) -> String {
        match self {
            Action::Ability(a) => format!("Unlocks at {} level {}", a.skill().name(), a.unlock_level()),
            Action::Spell(_) => "Learn it from a spell tome".into(),
        }
    }

    /// Cost and cooldown, for this player: "12 mana, 4s cooldown".
    pub fn stats(self, profile: &PlayerProfile) -> String {
        let cd = self.cooldown_ticks(profile) as f64 / 20.0;
        match self {
            Action::Spell(s) => {
                let tier = profile.spells.tier(s).unwrap_or(1);
                format!("{:.0} mana, {cd:.0}s cooldown", s.mana_cost(tier))
            }
            Action::Ability(_) => format!("{cd:.0}s cooldown"),
        }
    }

    /// Whether the player may put it on the bar.
    pub fn available(self, profile: &PlayerProfile) -> bool {
        match self {
            Action::Ability(a) => a.unlocked(&profile.skills),
            Action::Spell(s) => profile.spells.knows(s),
        }
    }

    /// The cooldown it starts, for this player.
    pub fn cooldown_ticks(self, profile: &PlayerProfile) -> u64 {
        match self {
            Action::Ability(a) => a.cooldown_ticks(profile.skills.level(a.skill())),
            Action::Spell(s) => s.cooldown_ticks(),
        }
    }
}

/// A successful use of a bar slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Activated {
    Ability { ability: Ability, level: u32, until: u64 },
    Spell { spell: Spell, tier: u8, magic_level: u32, mana_spent: f32 },
}

/// Validates using `slot` at game time `now`: availability, cooldown and (for spells) mana.
/// On success the cooldown starts and the mana is spent.
pub fn activate(profile: &mut PlayerProfile, mana: &mut Mana, slot: usize, now: u64) -> Result<Activated, UseError> {
    let key = profile.bar.get(slot).ok_or(UseError::EmptySlot)?.to_string();
    let action = Action::parse(&key).ok_or(UseError::Unknown)?;
    match action {
        Action::Ability(_) => {
            let a = crate::rpg::abilities::activate(&profile.skills, &profile.bar, &mut profile.cooldowns, slot, now)?;
            Ok(Activated::Ability { ability: a.ability, level: a.level, until: a.until })
        }
        Action::Spell(spell) => {
            let tier = profile.spells.tier(spell).ok_or(UseError::NotLearned)?;
            let remaining = profile.cooldowns.remaining(&key, now);
            if remaining > 0 {
                return Err(UseError::Cooldown { remaining_ticks: remaining });
            }
            let cost = spell.mana_cost(tier);
            if !mana.spend(cost) {
                return Err(UseError::NoMana { need: cost.ceil() as u32 });
            }
            profile.cooldowns.start(&key, now + spell.cooldown_ticks());
            Ok(Activated::Spell { spell, tier, magic_level: profile.skills.level(Skill::Magic), mana_spent: cost })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keys() {
        assert_eq!(Action::parse("leap"), Some(Action::Ability(Ability::Leap)));
        assert_eq!(Action::parse("spell:heal"), Some(Action::Spell(Spell::Heal)));
        assert_eq!(Action::parse("spell:nope"), None);
        assert_eq!(Action::Spell(Spell::Heal).key(), "spell:heal");
    }

    #[test]
    fn spells_cost_mana_and_cool_down() {
        let mut p = PlayerProfile::default();
        let mut mana = Mana::default();
        p.bar.set(2, Some(Spell::Fireball.action_key()));
        assert_eq!(activate(&mut p, &mut mana, 2, 0), Err(UseError::NotLearned));
        p.spells.learn(Spell::Fireball, 1);
        let used = activate(&mut p, &mut mana, 2, 0).unwrap();
        assert!(matches!(used, Activated::Spell { spell: Spell::Fireball, tier: 1, .. }));
        assert_eq!(mana.current, 70.0);
        assert!(matches!(activate(&mut p, &mut mana, 2, 1), Err(UseError::Cooldown { .. })));
        mana.current = 5.0;
        let later = Spell::Fireball.cooldown_ticks();
        assert_eq!(activate(&mut p, &mut mana, 2, later), Err(UseError::NoMana { need: 30 }));
    }

    #[test]
    fn starter_kit() {
        let p = PlayerProfile::default();
        assert!(p.spells.knows(Spell::Firebolt));
        assert_eq!(Action::parse(p.bar.get(1).unwrap()), Some(Action::Spell(Spell::Firebolt)));
    }
}
