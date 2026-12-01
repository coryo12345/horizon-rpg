//! Settlement layouts: streets from the plaza out to the roads that arrive (and a few more),
//! ring streets in towns and capitals, and building plots along them, each with a function.
//!
//! A layout is a pure function of the plan, so worldgen, NPCs and quests all derive the same
//! one without saving it.
use super::build::buildings::{BuildingSpec, Function};
use super::index::rasterize;
use super::plan::{RoadTier, Settlement, SettlementKind, Temperament, WorldPlan, dist};
use crate::rpg::util::hash::{combine, hash_str};
use crate::rpg::util::rng::Rng;
use std::collections::HashSet;
use std::f64::consts::TAU;

#[derive(Clone, Debug, PartialEq)]
pub struct Street {
    pub path: Vec<[i32; 2]>,
    /// The paving style (streets borrow the road tiers' paving).
    pub tier: RoadTier,
    pub width: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    pub id: u16,
    /// The footprint's centre, in blocks.
    pub center: [i32; 2],
    pub spec: BuildingSpec,
}

impl Plot {
    /// The block just outside the door.
    pub fn door(&self) -> [i32; 2] {
        let d = self.spec.door();
        [self.center[0] + d[0], self.center[1] + d[1]]
    }

    /// The door itself (in the front wall), as a column.
    pub fn doorway(&self) -> [i32; 2] {
        let d = self.spec.door();
        [self.center[0] + d[0] - d[0].signum(), self.center[1] + d[1] - d[1].signum()]
    }

    /// Open ground in front of the door, clear of the roof's eaves (the door step is under
    /// them, so a heightmap there reads the roof).
    pub fn front(&self) -> [i32; 2] {
        let d = self.spec.door();
        let out = [d[0].signum(), d[1].signum()];
        [self.center[0] + d[0] + out[0], self.center[1] + d[1] + out[1]]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub settlement: u16,
    pub streets: Vec<Street>,
    pub plots: Vec<Plot>,
    /// Footpaths from doors to their street.
    pub paths: Vec<[i32; 2]>,
    /// Towns and capitals are walled.
    pub walls: Option<Walls>,
}

/// A gate in a settlement's wall, where a street or road leaves.
#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    /// The middle of the opening.
    pub at: [i32; 2],
    /// Direction from the centre, in radians.
    pub angle: f64,
    /// Half the opening's width, in blocks.
    pub half: f64,
    /// Where its guards stand: inside the wall, beside the way through.
    pub posts: [[i32; 2]; 2],
}

/// What a wall column is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallPart {
    Wall,
    Tower,
    /// Over a gate: open below, a lintel above.
    Arch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallColumn {
    pub x: i32,
    pub z: i32,
    pub part: WallPart,
}

/// A ring wall with gates and towers.
#[derive(Clone, Debug, PartialEq)]
pub struct Walls {
    pub center: [i32; 2],
    pub radius: f64,
    pub gates: Vec<Gate>,
    /// Tower centres.
    pub towers: Vec<[i32; 2]>,
}

impl Walls {
    fn gate_at(&self, a: f64) -> Option<&Gate> {
        self.gates.iter().find(|g| {
            let d = (a - g.angle).rem_euclid(TAU);
            d.min(TAU - d) * self.radius <= g.half
        })
    }

    /// Every column of the wall, two blocks thick, with its towers and arches.
    pub fn columns(&self) -> Vec<WallColumn> {
        let n = (self.radius * TAU / 1.5).ceil() as usize;
        let mut ring: Vec<[i32; 2]> = (0..=n)
            .map(|i| {
                let a = i as f64 / n as f64 * TAU;
                [self.center[0] + (a.cos() * self.radius).round() as i32, self.center[1] + (a.sin() * self.radius).round() as i32]
            })
            .collect();
        ring.dedup();
        let mut out: std::collections::HashMap<[i32; 2], WallPart> = std::collections::HashMap::new();
        rasterize(&ring, 2, |x, z, _| {
            let a = angle(self.center, [x, z]);
            let part = if self.gate_at(a).is_some() { WallPart::Arch } else { WallPart::Wall };
            out.insert([x, z], part);
        });
        for t in &self.towers {
            for dz in -2..=2 {
                for dx in -2..=2 {
                    if dx * dx + dz * dz <= 5 {
                        out.insert([t[0] + dx, t[1] + dz], WallPart::Tower);
                    }
                }
            }
        }
        let mut cols: Vec<WallColumn> = out.into_iter().map(|([x, z], part)| WallColumn { x, z, part }).collect();
        cols.sort_by_key(|c| (c.z, c.x));
        cols
    }
}

/// Walls for a town or capital: a ring just outside the buildings, a gate wherever a street or
/// an arriving road crosses it, towers beside each gate and along the ring.
fn walls(plan: &WorldPlan, s: &Settlement, streets: &[Street], radial: usize) -> Option<Walls> {
    if !matches!(s.kind, SettlementKind::Capital | SettlementKind::Town) {
        return None;
    }
    let c = s.center;
    let radius = s.radius as f64 + 4.0;
    let half = if s.kind == SettlementKind::Capital { 4.0 } else { 3.0 };
    let mut angles: Vec<f64> = streets.iter().take(radial).filter_map(|st| st.path.last()).map(|p| angle(c, *p)).collect();
    for p in arrivals(plan, s, radius) {
        angles.push(angle(c, p));
    }
    angles.sort_by(f64::total_cmp);
    let mut gates: Vec<Gate> = Vec::new();
    for a in angles {
        if gates.iter().any(|g| {
            let d = (a - g.angle).rem_euclid(TAU);
            d.min(TAU - d) * radius < half * 2.0 + 6.0
        }) {
            continue;
        }
        let at = [c[0] + (a.cos() * radius).round() as i32, c[1] + (a.sin() * radius).round() as i32];
        // Posts: three blocks inside, either side of the opening.
        let inner = radius - 3.0;
        let side = (half + 1.5) / inner;
        let post = |da: f64| [c[0] + ((a + da).cos() * inner).round() as i32, c[1] + ((a + da).sin() * inner).round() as i32];
        gates.push(Gate { at, angle: a, half, posts: [post(-side), post(side)] });
    }
    let mut towers = Vec::new();
    for g in &gates {
        for da in [-1.0, 1.0] {
            let a = g.angle + da * (g.half + 2.5) / radius;
            towers.push([c[0] + (a.cos() * radius).round() as i32, c[1] + (a.sin() * radius).round() as i32]);
        }
    }
    let spacing = if s.kind == SettlementKind::Capital { 36.0 } else { 30.0 };
    let n = (radius * TAU / spacing).round() as usize;
    for i in 0..n {
        let a = i as f64 / n as f64 * TAU;
        let p = [c[0] + (a.cos() * radius).round() as i32, c[1] + (a.sin() * radius).round() as i32];
        let near_gate = gates.iter().any(|g| {
            let d = (a - g.angle).rem_euclid(TAU);
            d.min(TAU - d) * radius < g.half + 8.0
        });
        if !near_gate && towers.iter().all(|t: &[i32; 2]| dist(*t, p) > 12.0) {
            towers.push(p);
        }
    }
    Some(Walls { center: c, radius, gates, towers })
}

/// The plaza's radius at the centre.
pub const fn plaza_radius(kind: SettlementKind) -> f64 {
    match kind {
        SettlementKind::Capital => 11.0,
        SettlementKind::Town => 8.0,
        SettlementKind::Village => 6.0,
        SettlementKind::Hamlet => 3.5,
    }
}

/// How many buildings at most (worldgen cost and walking distances).
const fn max_plots(kind: SettlementKind) -> usize {
    match kind {
        SettlementKind::Capital => 90,
        SettlementKind::Town => 45,
        SettlementKind::Village => 18,
        SettlementKind::Hamlet => 6,
    }
}

/// The buildings a settlement must have, most important first.
fn required(s: &Settlement, temperament: Temperament, rng: &mut Rng) -> Vec<Function> {
    use Function::*;
    let mut out = match s.kind {
        SettlementKind::Capital => vec![Keep, Temple, Tavern, Smithy, Shop, Barracks, Tavern, Smithy, Shop, Storehouse],
        SettlementKind::Town => vec![Temple, Tavern, Smithy, Shop],
        SettlementKind::Village => {
            let mut v = vec![Smithy, Farm, Farm];
            if s.starter || rng.chance(0.6) {
                v.insert(0, Tavern);
            }
            v
        }
        SettlementKind::Hamlet => vec![Farm],
    };
    if matches!(s.kind, SettlementKind::Capital | SettlementKind::Town) {
        match temperament {
            Temperament::Militant => out.push(Barracks),
            Temperament::Mercantile => out.extend([Shop, Storehouse]),
            Temperament::Pious => out.push(Temple),
            Temperament::Scholarly => out.push(Library),
            Temperament::Agrarian => out.extend([Farm, Farm]),
        }
    }
    if s.kind == SettlementKind::Capital && temperament == Temperament::Scholarly {
        out.push(Library);
    }
    out
}

/// Street sizes: (radial tier, radial width, ring tier, ring width, ring radii as fractions).
fn street_style(kind: SettlementKind) -> (RoadTier, i32, RoadTier, i32, &'static [f64]) {
    match kind {
        SettlementKind::Capital => (RoadTier::Highway, 5, RoadTier::Highway, 3, &[0.42, 0.72]),
        SettlementKind::Town => (RoadTier::Highway, 3, RoadTier::Road, 3, &[0.55]),
        SettlementKind::Village => (RoadTier::Road, 3, RoadTier::Road, 3, &[]),
        SettlementKind::Hamlet => (RoadTier::Trail, 2, RoadTier::Trail, 2, &[]),
    }
}

/// Where the roads that end here cross into the settlement (at `reach` from the centre).
fn arrivals(plan: &WorldPlan, s: &Settlement, reach: f64) -> Vec<[i32; 2]> {
    let mut out = Vec::new();
    for road in plan.roads.iter().filter(|r| r.ends.contains(&s.id)) {
        let near_start = road.path.first().is_some_and(|p| dist(*p, s.center) < dist(*road.path.last().unwrap_or(p), s.center));
        let mut points: Vec<[i32; 2]> = road.path.clone();
        if !near_start {
            points.reverse();
        }
        if let Some(p) = points.iter().find(|p| dist(**p, s.center) >= reach) {
            out.push(*p);
        }
    }
    out
}

fn angle(c: [i32; 2], p: [i32; 2]) -> f64 {
    ((p[1] - c[1]) as f64).atan2((p[0] - c[0]) as f64).rem_euclid(TAU)
}

/// A wobbly line from `a` to `b`.
fn wobble(a: [i32; 2], b: [i32; 2], rng: &mut Rng) -> Vec<[i32; 2]> {
    let len = dist(a, b);
    let n = ((len / 14.0).ceil() as usize).max(2);
    let (dx, dz) = ((b[0] - a[0]) as f64 / len.max(1.0), (b[1] - a[1]) as f64 / len.max(1.0));
    let mut out = vec![a];
    for i in 1..n {
        let t = i as f64 / n as f64;
        let off = rng.range_f64(-1.0, 1.0) * len * 0.05;
        out.push([
            (a[0] as f64 + (b[0] - a[0]) as f64 * t - dz * off).round() as i32,
            (a[1] as f64 + (b[1] - a[1]) as f64 * t + dx * off).round() as i32,
        ]);
    }
    out.push(b);
    out
}

/// The layout of one settlement.
pub fn layout(plan: &WorldPlan, id: u16) -> Option<Layout> {
    let s = plan.settlement(id)?;
    let kingdom = plan.kingdom(s.kingdom)?;
    let mut rng = Rng::new(combine(plan.seed, hash_str(&format!("layout/{id}"))));
    let palette = super::names::Family::ALL.iter().position(|f| *f == kingdom.family).unwrap_or(0) as u8;
    let r = s.radius as f64;
    let c = s.center;
    let plaza = plaza_radius(s.kind);
    let (radial_tier, radial_w, ring_tier, ring_w, rings) = street_style(s.kind);

    // Radial streets: one per arriving road, then more into the widest gaps.
    let reach = r * 0.85;
    let mut exits = arrivals(plan, s, reach);
    let want = match s.kind {
        SettlementKind::Capital => 6,
        SettlementKind::Town => 4,
        SettlementKind::Village => 3,
        SettlementKind::Hamlet => 2,
    } + rng.range_usize(0, 1);
    while exits.len() < want {
        let mut angles: Vec<f64> = exits.iter().map(|p| angle(c, *p)).collect();
        angles.sort_by(f64::total_cmp);
        let a = if angles.is_empty() {
            rng.range_f64(0.0, TAU)
        } else {
            // The middle of the widest gap.
            let mut best = (0.0, 0.0);
            for i in 0..angles.len() {
                let from = angles[i];
                let to = if i + 1 < angles.len() { angles[i + 1] } else { angles[0] + TAU };
                if to - from > best.1 {
                    best = (from + (to - from) / 2.0, to - from);
                }
            }
            best.0 + rng.range_f64(-0.15, 0.15)
        };
        exits.push([c[0] + (a.cos() * reach).round() as i32, c[1] + (a.sin() * reach).round() as i32]);
    }
    let mut streets = Vec::new();
    for exit in &exits {
        let a = angle(c, *exit);
        let start = [c[0] + (a.cos() * (plaza - 1.0)).round() as i32, c[1] + (a.sin() * (plaza - 1.0)).round() as i32];
        streets.push(Street { path: wobble(start, *exit, &mut rng), tier: radial_tier, width: radial_w });
    }
    for &frac in rings {
        let n = 24;
        let mut path: Vec<[i32; 2]> = (0..n)
            .map(|i| {
                let a = i as f64 / n as f64 * TAU;
                let rr = r * frac * rng.range_f64(0.96, 1.04);
                [c[0] + (a.cos() * rr).round() as i32, c[1] + (a.sin() * rr).round() as i32]
            })
            .collect();
        path.push(path[0]);
        streets.push(Street { path, tier: ring_tier, width: ring_w });
    }

    // What's taken: streets, the plaza, and roads where they're paved.
    let mut taken: HashSet<[i32; 2]> = HashSet::new();
    for st in &streets {
        rasterize(&st.path, st.width + 2, |x, z, _| {
            taken.insert([x, z]);
        });
    }
    let pr = plaza.ceil() as i32 + 1;
    for dz in -pr..=pr {
        for dx in -pr..=pr {
            if ((dx * dx + dz * dz) as f64) <= (plaza + 1.0).powi(2) {
                taken.insert([c[0] + dx, c[1] + dz]);
            }
        }
    }
    for road in &plan.roads {
        if road.path.iter().any(|p| dist(*p, c) < r + 16.0) {
            rasterize(&road.path, road.tier.width() + 2, |x, z, _| {
                // Roads aren't paved inside 0.8 r (the streets take over there).
                let d = dist([x, z], c);
                if d <= r + 2.0 && d >= r * 0.8 - 2.0 {
                    taken.insert([x, z]);
                }
            });
        }
    }

    // Plot candidates: both sides of every street, every 2 blocks, nearest the centre first.
    struct Candidate {
        at: [f64; 2],
        /// Outward from the street (unit), and the half width of the street.
        n: [f64; 2],
        half: f64,
        d: f64,
    }
    let mut cands: Vec<Candidate> = Vec::new();
    // Market stalls ring the plaza in towns and capitals, facing in.
    let mut stalls = 0;
    if matches!(s.kind, SettlementKind::Capital | SettlementKind::Town) {
        stalls = if s.kind == SettlementKind::Capital { 6 } else { 3 };
    }
    for st in &streets {
        let half = st.width as f64 / 2.0;
        for w in st.path.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = dist(a, b);
            if len < 1.0 {
                continue;
            }
            let (tx, tz) = ((b[0] - a[0]) as f64 / len, (b[1] - a[1]) as f64 / len);
            let mut t = 0.0;
            while t < len {
                let p = [a[0] as f64 + tx * t, a[1] as f64 + tz * t];
                for side in [-1.0, 1.0] {
                    cands.push(Candidate { at: p, n: [-tz * side, tx * side], half, d: dist([p[0] as i32, p[1] as i32], c) });
                }
                t += 1.0;
            }
        }
    }
    // Facing the plaza, around its rim.
    for i in 0..16 {
        let a = i as f64 / 16.0 * TAU;
        let rim = plaza + 1.5;
        cands.push(Candidate { at: [c[0] as f64 + a.cos() * rim, c[1] as f64 + a.sin() * rim], n: [a.cos(), a.sin()], half: 0.5, d: rim });
    }
    cands.sort_by(|a, b| a.d.total_cmp(&b.d));

    let mut queue: Vec<Function> = required(s, kingdom.temperament, &mut rng);
    let mut plots: Vec<Plot> = Vec::new();
    let mut paths: Vec<[i32; 2]> = Vec::new();
    // Small places may spill a little past their nominal radius.
    let edge = match s.kind {
        SettlementKind::Capital | SettlementKind::Town => r - 1.0,
        SettlementKind::Village => r + 6.0,
        SettlementKind::Hamlet => r + 8.0,
    };
    let try_place = |function: Function,
                     at: [f64; 2],
                     n: [f64; 2],
                     half: f64,
                     rng: &mut Rng,
                     taken: &mut HashSet<[i32; 2]>,
                     plots: &mut Vec<Plot>,
                     paths: &mut Vec<[i32; 2]>|
     -> bool {
        let mut spec = BuildingSpec::random(function, palette, rng);
        // The door faces back toward the street: the cardinal direction nearest `-n`.
        spec.turns = if n[0].abs() > n[1].abs() {
            if n[0] > 0.0 { 1 } else { 3 } // east of the street: door west; west of it: door east
        } else if n[1] > 0.0 {
            2 // south of the street: door north
        } else {
            0 // north of it: door south
        };
        let [ex, ez] = spec.half_extents();
        // Clear of the street's buffer (half + 1) and the plot's own margin (1), with a short
        // footpath between, measured along the street's normal.
        let depth = ex as f64 * n[0].abs() + ez as f64 * n[1].abs();
        let gap = half + 2.5 + depth;
        let center = [(at[0] + n[0] * gap).round() as i32, (at[1] + n[1] * gap).round() as i32];
        for x in center[0] - ex - 1..=center[0] + ex + 1 {
            for z in center[1] - ez - 1..=center[1] + ez + 1 {
                if taken.contains(&[x, z]) {
                    return false;
                }
            }
        }
        for corner in [[-ex, -ez], [ex, -ez], [-ex, ez], [ex, ez]] {
            if dist([center[0] + corner[0], center[1] + corner[1]], c) > edge {
                return false;
            }
        }
        // Only the footprint is taken: neighbours' margins keep a gap between them.
        for x in center[0] - ex..=center[0] + ex {
            for z in center[1] - ez..=center[1] + ez {
                taken.insert([x, z]);
            }
        }
        // A footpath from the door step back to the street.
        let d = spec.door();
        let mut p = [center[0] + d[0], center[1] + d[1]];
        let goal = [at[0].round() as i32, at[1].round() as i32];
        for _ in 0..12 {
            paths.push(p);
            taken.insert(p);
            let (dx, dz) = (goal[0] - p[0], goal[1] - p[1]);
            if dx.abs() > dz.abs() {
                p[0] += dx.signum();
            } else {
                p[1] += dz.signum();
            }
            if dist(p, goal) <= half {
                break;
            }
        }
        plots.push(Plot { id: plots.len() as u16, center, spec });
        true
    };

    // Stalls first, around the plaza.
    for i in 0..stalls {
        let a = (i as f64 + 0.5) / stalls as f64 * TAU + rng.range_f64(-0.2, 0.2);
        let at = [c[0] as f64 + a.cos() * (plaza + 1.5), c[1] as f64 + a.sin() * (plaza + 1.5)];
        try_place(Function::Stall, at, [a.cos(), a.sin()], 0.5, &mut rng, &mut taken, &mut plots, &mut paths);
    }
    // Then the buildings it must have, nearest the centre each can fit...
    for cand in &cands {
        if queue.is_empty() {
            break;
        }
        // Farms belong on the outskirts.
        let outskirts = cand.d >= r * 0.45;
        if let Some(i) = (0..queue.len()).find(|&i| {
            (queue[i] != Function::Farm || outskirts)
                && try_place(queue[i], cand.at, cand.n, cand.half, &mut rng, &mut taken, &mut plots, &mut paths)
        })
        {
            queue.remove(i);
        }
    }
    // ...then houses, farms on the outskirts, the odd shop and storehouse.
    let cap = max_plots(s.kind);
    for cand in &cands {
        if plots.len() >= cap {
            break;
        }
        let function = if cand.d > r * 0.6 && s.kind != SettlementKind::Capital && rng.chance(0.4) {
            Function::Farm
        } else if rng.chance(0.06) {
            Function::Storehouse
        } else if matches!(s.kind, SettlementKind::Capital | SettlementKind::Town) && rng.chance(0.08) {
            Function::Shop
        } else {
            Function::House
        };
        try_place(function, cand.at, cand.n, cand.half, &mut rng, &mut taken, &mut plots, &mut paths);
    }
    let walls = walls(plan, s, &streets, exits.len());
    Some(Layout { settlement: id, streets, plots, paths, walls })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn layouts_fit_and_have_their_essentials() {
        let plan = plan(11, &mut FakeTerrain { seed: 11 }, &PlanConfig::default());
        for s in &plan.settlements {
            let l = layout(&plan, s.id).unwrap();
            assert_eq!(l, layout(&plan, s.id).unwrap(), "layouts are deterministic");
            assert!(!l.streets.is_empty());
            assert!(!l.plots.is_empty(), "{} {} has no buildings", s.kind.name(), s.name);
            // Plots stay inside the settlement and never overlap.
            for (i, a) in l.plots.iter().enumerate() {
                let [ax, az] = a.spec.half_extents();
                // (Villages and hamlets may spill a few blocks past their radius.)
                assert!(dist(a.center, s.center) < s.radius as f64 + 10.0);
                let _ = (ax, az);
                for b in &l.plots[i + 1..] {
                    let [bx, bz] = b.spec.half_extents();
                    let apart = (a.center[0] - b.center[0]).abs() > ax + bx || (a.center[1] - b.center[1]).abs() > az + bz;
                    assert!(apart, "plots {} and {} overlap in {}", a.id, b.id, s.name);
                }
            }
            let has = |f: Function| l.plots.iter().any(|p| p.spec.function == f);
            match s.kind {
                SettlementKind::Capital => assert!(has(Function::Keep) && has(Function::Temple) && has(Function::Tavern)),
                SettlementKind::Town => assert!(has(Function::Temple) || has(Function::Tavern)),
                _ => {}
            }
            if s.starter {
                assert!(has(Function::Tavern), "the starter village has a tavern");
            }
        }
    }

    #[test]
    fn towns_are_walled_with_gates_where_streets_leave() {
        let plan = plan(11, &mut FakeTerrain { seed: 11 }, &PlanConfig::default());
        let mut walled = 0;
        for s in &plan.settlements {
            let l = layout(&plan, s.id).unwrap();
            let Some(w) = &l.walls else {
                assert!(matches!(s.kind, SettlementKind::Village | SettlementKind::Hamlet));
                continue;
            };
            walled += 1;
            assert!(!w.gates.is_empty());
            let cols = w.columns();
            assert!(cols.iter().any(|c| c.part == WallPart::Arch) && cols.iter().any(|c| c.part == WallPart::Tower));
            // The wall stays clear of every building.
            for p in &l.plots {
                let [ex, ez] = p.spec.half_extents();
                assert!(
                    !cols.iter().any(|c| (c.x - p.center[0]).abs() <= ex && (c.z - p.center[1]).abs() <= ez),
                    "wall through a building in {}",
                    s.name
                );
            }
            // Every radial street leaves through a gate.
            for st in l.streets.iter().filter(|st| st.path.first() != st.path.last()) {
                let end = *st.path.last().unwrap();
                if dist(end, s.center) < s.radius as f64 * 0.8 {
                    continue;
                }
                let a = angle(s.center, end);
                assert!(w.gate_at(a).is_some() || w.gates.iter().any(|g| { let d = (a - g.angle).rem_euclid(TAU); d.min(TAU - d) * w.radius < 12.0 }), "street without a gate in {}", s.name);
            }
            for g in &w.gates {
                for p in g.posts {
                    assert!(dist(p, s.center) < w.radius);
                }
            }
        }
        assert!(walled >= 3);
    }

    #[test]
    fn doors_face_their_street() {
        let plan = plan(4, &mut FakeTerrain { seed: 4 }, &PlanConfig::default());
        let s = plan.settlements.iter().find(|s| s.kind == SettlementKind::Town).unwrap();
        let l = layout(&plan, s.id).unwrap();
        let mut street_cols = HashSet::new();
        for st in &l.streets {
            rasterize(&st.path, st.width, |x, z, _| {
                street_cols.insert([x, z]);
            });
        }
        // Doors open within a few blocks of a street or onto the plaza.
        let near = l
            .plots
            .iter()
            .filter(|p| {
                let d = p.door();
                dist(d, s.center) <= plaza_radius(s.kind) + 6.0
                    || (-6..=6).any(|dx| (-6..=6).any(|dz| street_cols.contains(&[d[0] + dx, d[1] + dz])))
            })
            .count();
        assert_eq!(near, l.plots.len(), "{near} of {} doors reach a street", l.plots.len());
    }
}
