//! Travellers on the roads: where one can appear near a player (on a road, out of sight, away
//! from towns), and where they walk next along their road.
use crate::rpg::util::rng::Rng;
use crate::rpg::world::plan::{WorldPlan, dist};

/// Travellers appear this far from a player: far enough not to pop in under their nose.
pub const APPEAR: (f64, f64) = (40.0, 90.0);
/// How far ahead along the road a traveller aims each step.
pub const STEP: f64 = 14.0;

/// Where a traveller starts: a road, a point on it, and which way they walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub road: u16,
    pub at: usize,
    pub forward: bool,
}

/// Picks a road point between [`APPEAR`] distances of `player`, outside every settlement.
pub fn start_near(plan: &WorldPlan, player: [i32; 2], rng: &mut Rng) -> Option<Start> {
    let mut options: Vec<(u16, usize)> = Vec::new();
    for road in &plan.roads {
        for (i, p) in road.path.iter().enumerate() {
            let d = dist(*p, player);
            if d < APPEAR.0 || d > APPEAR.1 {
                continue;
            }
            if plan.settlements.iter().any(|s| dist(s.center, *p) < (s.radius + 12) as f64) {
                continue;
            }
            options.push((road.id, i));
        }
    }
    let (road, at) = *rng.pick(&options)?;
    Some(Start { road, at, forward: rng.chance(0.5) })
}

/// The point to walk to next, `STEP` along the road from where the traveller is; None when
/// they've reached the road's end.
pub fn next_waypoint(plan: &WorldPlan, road: u16, forward: bool, pos: [i32; 2]) -> Option<[i32; 2]> {
    let path = &plan.roads.get(road as usize)?.path;
    let nearest = (0..path.len()).min_by(|a, b| dist(path[*a], pos).total_cmp(&dist(path[*b], pos)))?;
    let mut walked = 0.0;
    let mut i = nearest;
    loop {
        let next = if forward { i + 1 } else { i.checked_sub(1)? };
        if next >= path.len() {
            // At the end: done if close, else head for the last point.
            return (dist(path[i], pos) > 4.0).then_some(path[i]);
        }
        walked += dist(path[i], path[next]);
        i = next;
        if walked >= STEP {
            return Some(path[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn travellers_walk_their_road_to_the_end() {
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let road = plan.roads.iter().max_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
        let mid = road.path[road.path.len() / 2];
        let start = start_near(&plan, [mid[0] + 60, mid[1]], &mut Rng::new(4)).expect("a road nearby");
        let r = &plan.roads[start.road as usize];
        let d = dist(r.path[start.at], [mid[0] + 60, mid[1]]);
        assert!((APPEAR.0..=APPEAR.1).contains(&d));
        // Walk it.
        let mut pos = road.path[0];
        let mut steps = 0;
        while let Some(next) = next_waypoint(&plan, road.id, true, pos) {
            assert!(dist(next, pos) <= STEP + 12.0);
            pos = next;
            steps += 1;
            assert!(steps < 10_000);
        }
        assert!(dist(pos, *road.path.last().unwrap()) <= 4.0);
        assert!(next_waypoint(&plan, road.id, false, road.path[0]).is_none());
    }
}
