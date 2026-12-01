//! A player's mana pool.
use crate::rpg::skills::perks;
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};

/// Mana everyone starts with.
pub const BASE_MAX: f32 = 100.0;
/// Mana regained per second at Magic level 0.
pub const BASE_REGEN_PER_SEC: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mana {
    pub current: f32,
    pub max: f32,
}

impl Default for Mana {
    fn default() -> Self {
        Self { current: BASE_MAX, max: BASE_MAX }
    }
}

impl Mana {
    /// Maximum mana for a Magic level plus gear bonuses.
    pub fn max_for(magic_level: u32, gear_bonus: f32) -> f32 {
        BASE_MAX + perks::magic_max_mana(magic_level) + gear_bonus.max(0.0)
    }

    /// Regeneration per second for a Magic level and gear multiplier.
    pub fn regen_for(magic_level: u32, gear_multiplier: f32) -> f32 {
        BASE_REGEN_PER_SEC * perks::magic_regen_multiplier(magic_level) * gear_multiplier.max(0.0)
    }

    /// Sets the maximum, keeping `current` within it.
    pub fn set_max(&mut self, max: f32) {
        self.max = max.max(1.0);
        self.current = self.current.min(self.max);
    }

    /// Regenerates over `seconds`. Returns whether the value changed.
    pub fn regen(&mut self, per_second: f32, seconds: f32) -> bool {
        if self.current >= self.max {
            return false;
        }
        self.current = (self.current + per_second * seconds).min(self.max);
        true
    }

    /// Spends `cost` if there's enough.
    pub fn spend(&mut self, cost: f32) -> bool {
        if self.current + 1e-3 < cost {
            return false;
        }
        self.current = (self.current - cost).max(0.0);
        true
    }

    pub fn fraction(&self) -> f32 {
        (self.current / self.max).clamp(0.0, 1.0)
    }
}

impl Codec for Mana {
    fn encode(&self, w: &mut Writer) {
        w.f32(self.current);
        w.f32(self.max);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let current = r.f32()?;
        let max = r.f32()?;
        Ok(Self { current: if current.is_finite() { current } else { 0.0 }, max: if max.is_finite() { max } else { BASE_MAX } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spend_and_regen() {
        let mut m = Mana::default();
        assert!(m.spend(30.0));
        assert_eq!(m.current, 70.0);
        assert!(!m.spend(80.0));
        assert!(m.regen(10.0, 1.0));
        assert_eq!(m.current, 80.0);
        m.regen(100.0, 1.0);
        assert_eq!(m.current, 100.0);
        assert!(!m.regen(1.0, 1.0));
        m.set_max(50.0);
        assert_eq!(m.current, 50.0);
        assert_eq!(Mana::from_bytes(&m.to_bytes()).unwrap(), m);
    }

    #[test]
    fn scaling_with_skill() {
        assert_eq!(Mana::max_for(0, 0.0), 100.0);
        assert_eq!(Mana::max_for(100, 20.0), 270.0);
        assert!(Mana::regen_for(100, 1.0) > Mana::regen_for(0, 1.0));
    }
}
