//! Everything the mod saves about one player. Stored as a player attachment (copied on death,
//! synced to the owning client), encoded as a record so fields can be added over time.
use crate::rpg::skills::SkillSet;
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};

/// Record field tags. Permanent: never reuse or renumber one.
mod field {
    pub const SKILLS: u32 = 1;
    pub const SETTINGS: u32 = 2;
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerProfile {
    pub skills: SkillSet,
    pub settings: Settings,
}

impl Default for PlayerProfile {
    fn default() -> Self {
        Self { skills: SkillSet::default(), settings: Settings::default() }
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
        let bytes = p.to_bytes();
        assert_eq!(PlayerProfile::from_bytes(&bytes).unwrap(), p);
    }

    #[test]
    fn empty_bytes_is_default() {
        assert_eq!(PlayerProfile::from_bytes(&[]).unwrap(), PlayerProfile::default());
    }
}
