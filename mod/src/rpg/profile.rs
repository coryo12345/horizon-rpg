//! Everything the mod saves about one player. Stored as a player attachment (copied on death,
//! synced to the owning client), encoded as a record so fields can be added over time.
use crate::rpg::abilities::{AbilityBar, Cooldowns};
use crate::rpg::magic::{Spell, Spellbook};
use crate::rpg::quest::QuestLog;
use crate::rpg::skills::SkillSet;
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};

/// Record field tags. Permanent: never reuse or renumber one.
mod field {
    pub const SKILLS: u32 = 1;
    pub const SETTINGS: u32 = 2;
    pub const BAR: u32 = 3;
    pub const COOLDOWNS: u32 = 4;
    pub const SPELLS: u32 = 5;
    pub const QUESTS: u32 = 6;
    pub const TRIALS: u32 = 7;
    pub const REPUTATION: u32 = 8;
    pub const STORY: u32 = 9;
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerProfile {
    pub skills: SkillSet,
    pub settings: Settings,
    pub bar: AbilityBar,
    pub cooldowns: Cooldowns,
    pub spells: Spellbook,
    pub quests: QuestLog,
    /// Shrines won, and the day each was last won.
    pub trials: std::collections::BTreeMap<u16, u32>,
    /// Standing with each kingdom.
    pub reputation: crate::rpg::faction::Reputation,
    /// How far into the main story.
    pub story: crate::rpg::story::StoryProgress,
}

impl Default for PlayerProfile {
    fn default() -> Self {
        // The starter kit: Leap, and Firebolt I.
        let mut bar = AbilityBar::default();
        bar.assign(crate::rpg::abilities::Ability::Leap.key());
        bar.assign(&Spell::Firebolt.action_key());
        let mut spells = Spellbook::default();
        spells.learn(Spell::Firebolt, 1);
        Self { skills: SkillSet::default(), settings: Settings::default(), bar, cooldowns: Cooldowns::default(), spells, quests: QuestLog::default(), trials: Default::default(), reputation: Default::default(), story: Default::default() }
    }
}

/// Per-player preferences the server needs to know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Show "+12 Mining" popups.
    pub xp_popups: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { xp_popups: true }
    }
}

impl Codec for PlayerProfile {
    fn encode(&self, w: &mut Writer) {
        w.field(field::SKILLS, |w| self.skills.encode(w));
        w.field(field::SETTINGS, |w| {
            w.field(1, |w| w.bool(self.settings.xp_popups));
        });
        w.field(field::BAR, |w| self.bar.encode(w));
        w.field(field::COOLDOWNS, |w| self.cooldowns.encode(w));
        w.field(field::SPELLS, |w| self.spells.encode(w));
        w.field(field::QUESTS, |w| self.quests.encode(w));
        w.field(field::TRIALS, |w| self.trials.encode(w));
        w.field(field::REPUTATION, |w| self.reputation.encode(w));
        w.field(field::STORY, |w| self.story.encode(w));
    }

    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut p = PlayerProfile::default();
        r.record(|tag, r| {
            match tag {
                field::SKILLS => p.skills = SkillSet::decode(r)?,
                field::SETTINGS => r.record(|tag, r| {
                    if tag == 1 {
                        p.settings.xp_popups = r.bool()?;
                    }
                    Ok(())
                })?,
                field::BAR => p.bar = AbilityBar::decode(r)?,
                field::COOLDOWNS => p.cooldowns = Cooldowns::decode(r)?,
                field::SPELLS => p.spells = Spellbook::decode(r)?,
                field::QUESTS => p.quests = QuestLog::decode(r)?,
                field::TRIALS => p.trials = Codec::decode(r)?,
                field::REPUTATION => p.reputation = Codec::decode(r)?,
                field::STORY => p.story = Codec::decode(r)?,
                _ => {}
            }
            Ok(())
        })?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::skills::Skill;

    #[test]
    fn roundtrip() {
        let mut p = PlayerProfile::default();
        p.skills.add_xp(Skill::Archery, 12_345);
        p.settings.xp_popups = false;
        p.bar.assign("dash");
        p.cooldowns.start("leap", 1234);
        let bytes = p.to_bytes();
        assert_eq!(PlayerProfile::from_bytes(&bytes).unwrap(), p);
    }

    #[test]
    fn empty_bytes_is_default() {
        assert_eq!(PlayerProfile::from_bytes(&[]).unwrap(), PlayerProfile::default());
    }
}
