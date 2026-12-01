//! A player's progress in every skill.
use super::Skill;
use super::curve::{MAX_LEVEL, xp_to_next};
use crate::rpg::util::codec::{DecodeResult, Reader, Writer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillProgress {
    pub level: u32,
    /// XP into the current level.
    pub xp: u64,
}

impl SkillProgress {
    /// Fraction of the way to the next level, `0.0..=1.0`.
    pub fn fraction(&self) -> f64 {
        if self.level >= MAX_LEVEL {
            return 1.0;
        }
        self.xp as f64 / xp_to_next(self.level) as f64
    }

    /// Progress toward the next level as players read it: `48%`, or `MAX` at the cap.
    pub fn progress_label(&self) -> String {
        if self.level >= MAX_LEVEL {
            "MAX".into()
        } else {
            format!("{:.0}%", (self.fraction() * 100.0).floor())
        }
    }
}

/// A level gained (possibly several at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelUp {
    pub skill: Skill,
    pub from: u32,
    pub to: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillSet {
    skills: [SkillProgress; Skill::COUNT],
}

impl SkillSet {
    pub fn get(&self, skill: Skill) -> SkillProgress {
        self.skills[skill.index()]
    }

    pub fn level(&self, skill: Skill) -> u32 {
        self.skills[skill.index()].level
    }

    /// The sum of every skill's level.
    pub fn power_level(&self) -> u32 {
        self.skills.iter().map(|p| p.level).sum()
    }

    /// Adds XP, carrying over into as many levels as it pays for.
    pub fn add_xp(&mut self, skill: Skill, amount: u64) -> Option<LevelUp> {
        let p = &mut self.skills[skill.index()];
        if p.level >= MAX_LEVEL || amount == 0 {
            return None;
        }
        let from = p.level;
        p.xp = p.xp.saturating_add(amount);
        while p.level < MAX_LEVEL && p.xp >= xp_to_next(p.level) {
            p.xp -= xp_to_next(p.level);
            p.level += 1;
        }
        if p.level >= MAX_LEVEL {
            p.xp = 0;
        }
        (p.level > from).then_some(LevelUp { skill, from, to: p.level })
    }

    /// Sets a skill directly (admin commands). XP into the level is reset.
    pub fn set_level(&mut self, skill: Skill, level: u32) {
        self.skills[skill.index()] = SkillProgress { level: level.min(MAX_LEVEL), xp: 0 };
    }

    /// Writes each skill under its key, so the set survives skills being added or reordered.
    pub fn encode(&self, w: &mut Writer) {
        let stored: Vec<_> = Skill::ALL
            .iter()
            .filter(|s| self.get(**s) != SkillProgress::default())
            .collect();
        w.varint(stored.len() as u64);
        for s in stored {
            let p = self.get(*s);
            w.str(s.key());
            w.varint(p.level as u64);
            w.varint(p.xp);
        }
    }

    /// Reads a set written by [`SkillSet::encode`]; unknown skill keys are dropped.
    pub fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut set = SkillSet::default();
        let n = r.varint()?;
        for _ in 0..n {
            let key = r.str()?;
            let level = r.varint()?.min(MAX_LEVEL as u64) as u32;
            let xp = r.varint()?;
            if let Some(skill) = Skill::from_key(&key) {
                set.skills[skill.index()] = SkillProgress { level, xp };
            }
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::skills::curve::total_xp_for;

    #[test]
    fn xp_carries_into_levels() {
        let mut s = SkillSet::default();
        assert_eq!(s.add_xp(Skill::Mining, 149), None);
        assert_eq!(s.add_xp(Skill::Mining, 1), Some(LevelUp { skill: Skill::Mining, from: 0, to: 1 }));
        assert_eq!(s.get(Skill::Mining), SkillProgress { level: 1, xp: 0 });

        let up = s.add_xp(Skill::Woodcutting, total_xp_for(5) + 3).unwrap();
        assert_eq!((up.from, up.to), (0, 5));
        assert_eq!(s.get(Skill::Woodcutting).xp, 3);
        assert_eq!(s.power_level(), 6);
    }

    #[test]
    fn caps_at_max() {
        let mut s = SkillSet::default();
        let up = s.add_xp(Skill::Magic, u64::MAX).unwrap();
        assert_eq!(up.to, MAX_LEVEL);
        assert_eq!(s.get(Skill::Magic).xp, 0);
        assert_eq!(s.add_xp(Skill::Magic, 1000), None);
        assert_eq!(s.get(Skill::Magic).fraction(), 1.0);
        assert_eq!(s.get(Skill::Magic).progress_label(), "MAX");
        s.add_xp(Skill::Mining, 75);
        assert_eq!(s.get(Skill::Mining).progress_label(), "50%");
    }

    #[test]
    fn codec_roundtrip_and_unknown_keys() {
        let mut s = SkillSet::default();
        s.add_xp(Skill::Mining, 5_000);
        s.add_xp(Skill::Alchemy, 50);
        let mut w = Writer::new();
        s.encode(&mut w);
        let bytes = w.into_bytes();
        assert_eq!(SkillSet::decode(&mut Reader::new(&bytes)).unwrap(), s);

        // A save from a future version with a skill we don't know.
        let mut w = Writer::new();
        w.varint(2);
        w.str("sailing");
        w.varint(9);
        w.varint(1);
        w.str("mining");
        w.varint(3);
        w.varint(4);
        let bytes = w.into_bytes();
        let decoded = SkillSet::decode(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(decoded.get(Skill::Mining), SkillProgress { level: 3, xp: 4 });
        assert_eq!(decoded.power_level(), 3);
    }
}
