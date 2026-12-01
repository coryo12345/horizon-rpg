//! Daily routines: where a resident wants to be at each time of day. The adapter walks them
//! there; this only decides.
use super::{Npc, Profession};
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;
use crate::rpg::world::build::buildings::Function;
use crate::rpg::world::settlement::Layout;

/// Ticks in a Minecraft day; 0 is sunrise (06:00), 6000 noon, 18000 midnight.
pub const DAY: u64 = 24000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Sleep,
    Morning,
    Work,
    Evening,
}

/// The part of the day a time falls in.
pub fn activity(day_time: u64) -> Activity {
    match day_time % DAY {
        t if t < 1000 => Activity::Morning,
        t if t < 11000 => Activity::Work,
        t if t < 12800 => Activity::Evening,
        t if t < 23500 => Activity::Sleep,
        _ => Activity::Morning,
    }
}

/// Where to be: a spot, and how far to roam around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub pos: [i32; 2],
    /// Inside a building (its centre) rather than out on the street.
    pub inside: bool,
    pub roam: i32,
}

/// Where a resident wants to be at `day_time`. `day` (the day number) varies the routine, so
/// they don't do exactly the same thing every evening.
pub fn target(layout: &Layout, plaza: [i32; 2], npc: &Npc, day_time: u64) -> Target {
    let day = day_time / DAY;
    let mut rng = Rng::new(combine(npc.seed, day));
    let home = layout.plots.get(npc.home as usize);
    let at_plot = |id: u16, inside: bool, roam: i32| {
        layout.plots.get(id as usize).map(|p| Target { pos: if inside { p.center } else { p.front() }, inside, roam })
    };
    let fallback = Target { pos: plaza, inside: false, roam: 10 };
    // Gate guards keep their post, day and night.
    if npc.id.is_gate_guard() {
        return super::post(layout, npc.id).map_or(fallback, |pos| Target { pos, inside: false, roam: 1 });
    }
    match activity(day_time) {
        Activity::Sleep => home.map(|p| Target { pos: p.center, inside: true, roam: 1 }),
        Activity::Morning => home.map(|p| Target { pos: p.front(), inside: false, roam: 4 }),
        Activity::Work => match npc.profession {
            Profession::Townsfolk => Some(Target { pos: plaza, inside: false, roam: 14 }),
            Profession::Guard => {
                // Patrol: a different street door each day.
                let pick = rng.range_usize(0, layout.plots.len().saturating_sub(1));
                at_plot(pick as u16, false, 6).or(Some(fallback))
            }
            Profession::Farmer => match npc.work {
                Some(w) => at_plot(w, true, 4),
                None => Some(Target { pos: plaza, inside: false, roam: 12 }),
            },
            Profession::Stallkeeper => npc.work.and_then(|w| at_plot(w, true, 1)),
            _ => npc.work.and_then(|w| at_plot(w, true, 2)),
        },
        Activity::Evening => {
            // Some head to the tavern, the rest gather in the plaza.
            let tavern = layout.plots.iter().find(|p| p.spec.function == Function::Tavern);
            match tavern {
                Some(t) if npc.profession == Profession::Innkeeper || rng.chance(0.4) => {
                    Some(Target { pos: t.center, inside: true, roam: 3 })
                }
                _ => Some(Target { pos: plaza, inside: false, roam: 10 }),
            }
        }
    }
    .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::npc::{npc, residents};
    use crate::rpg::world::index::PlanIndex;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::plan::dist;
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn routines_follow_the_day() {
        assert_eq!(activity(500), Activity::Morning);
        assert_eq!(activity(6000), Activity::Work);
        assert_eq!(activity(12000), Activity::Evening);
        assert_eq!(activity(18000), Activity::Sleep);
        assert_eq!(activity(24000 * 3 + 23800), Activity::Morning);
        let plan = plan(8, &mut FakeTerrain { seed: 8 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let s = &plan.settlements[0];
        let layout = index.layout(s.id).unwrap();
        for id in residents(&plan, layout) {
            let n = npc(&plan, layout, id).unwrap();
            if id.is_gate_guard() {
                // Always at their post, which is inside the wall.
                let post = crate::rpg::npc::post(layout, id).unwrap();
                assert_eq!(target(layout, s.center, &n, 18000).pos, post);
                assert_eq!(target(layout, s.center, &n, 6000).pos, post);
                assert!(dist(post, s.center) < s.radius as f64 + 4.0);
                continue;
            }
            let home = &layout.plots[n.home as usize];
            let night = target(layout, s.center, &n, 18000);
            assert!(night.inside && night.pos == home.center);
            let day = target(layout, s.center, &n, 6000);
            assert!(dist(day.pos, s.center) <= s.radius as f64 + 12.0);
            if n.profession == Profession::Blacksmith {
                assert!(day.inside && day.pos == home.center);
            }
        }
    }
}
