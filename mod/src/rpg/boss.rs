//! Bosses: who waits at the bottom of a delve, how strong they are, and what they do in a
//! fight. The adapter spawns the body, runs the boss bar and carries out each [`Move`].
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;
use crate::rpg::world::build::dungeon::{self, Theme};
use crate::rpg::world::plan::{Poi, WorldPlan, dist};

/// Days before a cleared delve fills up again.
pub const RESET_DAYS: u32 = 3;

/// A boss's identity and stats.
#[derive(Clone, Debug, PartialEq)]
pub struct Boss {
    pub poi: u16,
    pub theme: Theme,
    pub name: String,
    pub level: u32,
    pub kind: &'static str,
    pub max_health: f64,
    pub attack: f64,
    pub armor: f64,
}

impl Boss {
    /// The boss of delve `poi`.
    pub fn of(plan: &WorldPlan, poi: &Poi) -> Boss {
        let seed = combine(plan.seed, crate::rpg::util::hash::hash_str(&format!("poi/{}", poi.id)));
        let theme = Theme::of(seed);
        let mut rng = Rng::new(seed ^ 0xB055);
        let first = poi
            .kingdom
            .and_then(|k| plan.kingdom(k))
            .map(|k| k.language().person_name(&mut rng))
            .unwrap_or_else(|| "Vorgath".into());
        let title = rng.pick(theme.boss_titles()).copied().unwrap_or("the Dread");
        let level = crate::rpg::loot::level_at(dist(poi.pos, [0, 0])) + 5;
        let l = level as f64;
        Boss {
            poi: poi.id,
            theme,
            name: format!("{first} {title}"),
            level,
            kind: theme.boss(),
            max_health: 120.0 + l * 6.0,
            attack: 6.0 + l * 0.25,
            armor: 4.0 + l * 0.15,
        }
    }

    /// The delve's seed (as placement uses it).
    pub fn seed(plan: &WorldPlan, poi: u16) -> u64 {
        combine(plan.seed, crate::rpg::util::hash::hash_str(&format!("poi/{poi}")))
    }

    /// Where the boss waits (absolute block position), from the delve's entrance.
    pub fn lair(plan: &WorldPlan, poi: &Poi) -> [i32; 3] {
        let s = dungeon::boss_spot(Self::seed(plan, poi.id));
        [poi.pos[0] + s[0], s[1], poi.pos[1] + s[2]]
    }
}

/// Something a boss does in a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Call creatures of its theme to its side.
    Summon,
    /// Hurt and throw back everyone close.
    Shockwave,
    /// Afflict everyone nearby (wither, slowness).
    Curse,
    /// Leap to the farthest fighter.
    Pounce,
    /// Grow stronger and faster (once, under half health).
    Enrage,
}

impl Move {
    /// What players are told.
    pub fn callout(self, boss: &str) -> String {
        match self {
            Move::Summon => format!("{boss} calls for help!"),
            Move::Shockwave => format!("{boss} strikes the ground!"),
            Move::Curse => format!("{boss} lays a curse!"),
            Move::Pounce => format!("{boss} leaps!"),
            Move::Enrage => format!("{boss} flies into a rage!"),
        }
    }
}

/// The next move: `health` is the boss's health fraction, `enraged` whether it already has.
pub fn choose(theme: Theme, health: f64, enraged: bool, rng: &mut Rng) -> Move {
    if health < 0.5 && !enraged {
        return Move::Enrage;
    }
    let table: &[(Move, f64)] = match theme {
        Theme::Crypt => &[(Move::Summon, 3.0), (Move::Curse, 3.0), (Move::Shockwave, 1.0)],
        Theme::Mine => &[(Move::Shockwave, 3.0), (Move::Pounce, 2.0), (Move::Summon, 1.5)],
        Theme::Hideout => &[(Move::Summon, 2.5), (Move::Pounce, 2.0), (Move::Shockwave, 1.5)],
    };
    rng.weighted(table, |(_, w)| *w).map_or(Move::Shockwave, |(m, _)| *m)
}

/// Ticks between moves; faster when hurt.
pub fn cooldown(health: f64) -> u64 {
    (120.0 + health.clamp(0.0, 1.0) * 80.0) as u64
}

/// Coins a boss drops, in copper.
pub fn coin_reward(level: u32, rng: &mut Rng) -> u32 {
    (40 + level * 8) + rng.range_i32(0, 40) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::plan::PoiKind;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn every_delve_has_a_boss() {
        let mut seen = 0;
        for seed in [3u64, 11, 29] {
            let plan = plan(seed, &mut FakeTerrain { seed }, &PlanConfig::default());
            for p in plan.pois.iter().filter(|p| p.kind == PoiKind::Dungeon) {
                seen += 1;
                let b = Boss::of(&plan, p);
                assert_eq!(b, Boss::of(&plan, p));
                assert!(b.max_health >= 120.0 && b.name.contains(' '));
                let lair = Boss::lair(&plan, p);
                assert_eq!(lair[1], dungeon::FLOOR_Y);
                assert!(dist([lair[0], lair[2]], p.pos) < 90.0);
            }
        }
        assert!(seen >= 3, "only {seen} delves in three worlds");
    }

    #[test]
    fn bosses_enrage_once() {
        let mut rng = Rng::new(1);
        assert_eq!(choose(Theme::Crypt, 0.4, false, &mut rng), Move::Enrage);
        for _ in 0..50 {
            assert_ne!(choose(Theme::Mine, 0.4, true, &mut rng), Move::Enrage);
        }
        assert!(cooldown(0.1) < cooldown(1.0));
    }
}
