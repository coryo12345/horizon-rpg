//! The XP curve and rank titles.

/// The highest level a skill can reach.
pub const MAX_LEVEL: u32 = 100;

/// XP needed to go from `level` to `level + 1`: `150 + 24·L^1.5`. Early levels come in an
/// evening, the late game is long (≈4k total XP to reach 10, ≈170k to 50, ≈960k to 100).
pub fn xp_to_next(level: u32) -> u64 {
    if level >= MAX_LEVEL {
        return u64::MAX;
    }
    (150.0 + 24.0 * (level as f64).powf(1.5)).floor() as u64
}

/// Total XP needed to reach `level` from zero.
pub fn total_xp_for(level: u32) -> u64 {
    (0..level.min(MAX_LEVEL)).map(xp_to_next).sum()
}

/// A named band of ten levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank(pub u8);

const RANK_NAMES: [&str; 11] = [
    "Novice",
    "Apprentice",
    "Journeyman",
    "Adept",
    "Expert",
    "Veteran",
    "Master",
    "Grandmaster",
    "Legend",
    "Mythic",
    "Ascendant",
];

impl Rank {
    pub fn of(level: u32) -> Rank {
        Rank((level / 10).min(10) as u8)
    }
    pub fn name(self) -> &'static str {
        RANK_NAMES[self.0 as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_is_increasing() {
        assert_eq!(xp_to_next(0), 150);
        for l in 1..MAX_LEVEL {
            assert!(xp_to_next(l) > xp_to_next(l - 1));
        }
        assert_eq!(xp_to_next(MAX_LEVEL), u64::MAX);
    }

    #[test]
    fn totals_are_in_designed_range() {
        let to50 = total_xp_for(50);
        let to100 = total_xp_for(100);
        assert!((3_500..5_000).contains(&total_xp_for(10)));
        assert!((150_000..200_000).contains(&to50), "{to50}");
        assert!((850_000..1_100_000).contains(&to100), "{to100}");
    }

    #[test]
    fn ranks() {
        assert_eq!(Rank::of(0).name(), "Novice");
        assert_eq!(Rank::of(9).name(), "Novice");
        assert_eq!(Rank::of(10).name(), "Apprentice");
        assert_eq!(Rank::of(99).name(), "Mythic");
        assert_eq!(Rank::of(100).name(), "Ascendant");
    }
}
