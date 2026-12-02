//! Planning a world: kingdoms, settlements, roads and roadside places, from the seed and a
//! coarse look at the terrain. Deterministic: the same seed and terrain give the same plan.
use super::names::{Family, Language};
use super::plan::{
    Kingdom, Poi, PoiKind, Road, RoadTier, Settlement, SettlementKind, Temperament, WorldPlan, dist,
};
use super::roads::{self, RouteCosts};
use super::terrain::{TerrainGrid, TerrainSampler};
use crate::rpg::util::hash::{hash_str, mix64};
use crate::rpg::util::rng::Rng;

/// Planner settings.
#[derive(Clone, Debug)]
pub struct PlanConfig {
    /// Half-width of the planned area, in blocks.
    pub radius: i32,
    /// Terrain sample spacing, in blocks.
    pub cell: i32,
    /// Range for the number of kingdoms.
    pub kingdoms: (usize, usize),
}

impl Default for PlanConfig {
    fn default() -> Self {
        Self { radius: 1536, cell: 32, kingdoms: (3, 5) }
    }
}

/// Plans a world. Samples the terrain once, then works on the grid.
pub fn plan(seed: u64, sampler: &mut dyn TerrainSampler, config: &PlanConfig) -> WorldPlan {
    let grid = TerrainGrid::sample(sampler, config.radius, config.cell);
    plan_on_grid(seed, &grid, config)
}

/// Plans on an already-sampled grid.
pub fn plan_on_grid(seed: u64, grid: &TerrainGrid, config: &PlanConfig) -> WorldPlan {
    let root = Rng::new(mix64(seed ^ hash_str("horizon-rpg/world-plan")));
    let mut p = Planner { grid, config, rng: root.fork("sites"), sites: Vec::new() };

    let capitals = p.place_capitals(root.fork("kingdoms"));
    let mut kingdoms = Vec::new();
    let mut settlements: Vec<Settlement> = Vec::new();
    let mut krng = root.fork("cultures");
    let mut families = Family::ALL.to_vec();
    krng.shuffle(&mut families);
    let mut fields = FIELDS.to_vec();
    krng.shuffle(&mut fields);
    for (k, &cell) in capitals.iter().enumerate() {
        let family = families[k % families.len()];
        let language_seed = krng.next_u64();
        let lang = Language::new(family, &mut Rng::new(language_seed));
        let mut nrng = krng.fork_n(k as u64);
        let name = lang.place_name(&mut nrng);
        let title = *nrng.pick(&TITLES).unwrap_or(&"Kingdom of");
        let temperament = Temperament::ALL[nrng.below(Temperament::ALL.len() as u64) as usize];
        let colors = [fields[k % fields.len()], *nrng.pick(&CHARGES).unwrap_or(&CHARGES[0])];
        let capital = settlements.len() as u16;
        settlements.push(p.settlement(k as u16, SettlementKind::Capital, cell, &lang, &mut nrng, false));
        kingdoms.push(Kingdom {
            id: k as u16,
            name,
            title: title.to_string(),
            family,
            language_seed,
            colors,
            temperament,
            capital,
        });
    }

    // Territory: every land cell belongs to the nearest capital within reach.
    let owner = territory(grid, &capitals, config.radius as f64 * 0.6);

    // The starter village, near spawn, belonging to whichever kingdom owns that land.
    let mut srng = root.fork("starter");
    if let Some(cell) = p.find_site(&mut srng, [0, 0], 48.0, 220.0, 120.0, |_| true)
        && !kingdoms.is_empty()
    {
        let k = owner[grid.idx(cell)].unwrap_or_else(|| nearest(&capitals, grid, cell));
        let lang = kingdoms[k as usize].language();
        settlements.push(p.settlement(k, SettlementKind::Village, cell, &lang, &mut srng, true));
    }

    // Towns, villages and hamlets inside each kingdom.
    for k in 0..kingdoms.len() {
        let lang = kingdoms[k].language();
        let mut r = root.fork("settlements").fork_n(k as u64);
        let capital = grid.center(capitals[k]);
        let mine = |c: [usize; 2]| owner[grid.idx(c)] == Some(k as u16);
        for (kind, count, min_gap, near, far) in [
            (SettlementKind::Town, r.range_usize(2, 4), 230.0, 180.0, 620.0),
            (SettlementKind::Village, r.range_usize(3, 6), 150.0, 120.0, 820.0),
            (SettlementKind::Hamlet, r.range_usize(2, 4), 100.0, 90.0, 900.0),
        ] {
            for _ in 0..count {
                if let Some(cell) = p.find_site(&mut r, capital, near, far, min_gap, mine) {
                    settlements.push(p.settlement(k as u16, kind, cell, &lang, &mut r, false));
                }
            }
        }
    }
    for (i, s) in settlements.iter_mut().enumerate() {
        s.id = i as u16;
    }

    let roads = plan_roads(grid, &kingdoms, &settlements);
    let mut pois = plan_pois(&root, grid, &owner, &kingdoms, &settlements, &roads);
    if let Some(pos) = place_citadel(&root, grid, &settlements, &roads, &pois) {
        let kingdom = grid.cell_of(pos).and_then(|c| owner[grid.idx(c)]);
        pois.push(Poi { id: pois.len() as u16, kind: PoiKind::Citadel, pos, road: None, kingdom });
    }
    let land = super::plan::Land {
        origin: grid.origin,
        cell: grid.cell,
        size: grid.size,
        height: (0..grid.size * grid.size).map(|i| if grid.water[i] { 0 } else { grid.height[i].clamp(1, 255) as u8 }).collect(),
        owner: owner.iter().map(|o| o.map_or(0, |k| (k + 1).min(255) as u8)).collect(),
    };
    WorldPlan { seed, radius: config.radius, kingdoms, settlements, roads, pois, land: Some(land), great_delves: true }
}

const TITLES: [&str; 6] = ["Kingdom of", "Duchy of", "Realm of", "Principality of", "March of", "Free Cities of"];

/// Heraldic field colours; each kingdom of a world gets a different one.
const FIELDS: [u32; 10] =
    [0x8E1B1B, 0x1B3A8E, 0x1E6B2E, 0x5A1E78, 0x1A1A1A, 0xB86A12, 0x0F6E6E, 0x7A2E12, 0x2E4A6E, 0x6E0F3A];
/// Heraldic charge (emblem) colours.
const CHARGES: [u32; 4] = [0xE8C040, 0xF0F0F0, 0xC8C8D0, 0xE8E0C0];

struct Planner<'a> {
    grid: &'a TerrainGrid,
    config: &'a PlanConfig,
    rng: Rng,
    /// Settlement sites chosen so far: centre and radius.
    sites: Vec<([i32; 2], i32)>,
}

impl Planner<'_> {
    /// How good a cell is to build on: flat, solidly on land, a little water nearby.
    fn site_score(&self, c: [usize; 2]) -> f64 {
        let g = self.grid;
        if g.is_water(c) || g.land_fraction(c, 1) < 0.9 {
            return f64::NEG_INFINITY;
        }
        let rough = g.roughness(c, 2);
        let mut score = 10.0 - rough;
        if g.near_water(c, 3) {
            score += 2.0;
        }
        if g.h(c) > g.sea_level + 50 {
            score -= 4.0; // mountaintops are poor homes
        }
        score
    }

    /// Whether a site keeps `gap` blocks (plus both radii) from every chosen site.
    fn clear_of_sites(&self, p: [i32; 2], radius: i32, gap: f64) -> bool {
        self.sites.iter().all(|(c, r)| dist(*c, p) >= gap + (*r + radius) as f64 * 0.5)
    }

    /// The best of a random sample of candidate cells between `near` and `far` blocks from
    /// `around`, keeping `gap` from other sites and satisfying `ok`.
    fn find_site(
        &mut self,
        rng: &mut Rng,
        around: [i32; 2],
        near: f64,
        far: f64,
        gap: f64,
        ok: impl Fn([usize; 2]) -> bool,
    ) -> Option<[usize; 2]> {
        let g = self.grid;
        let mut best: Option<([usize; 2], f64)> = None;
        for _ in 0..160 {
            let angle = rng.range_f64(0.0, std::f64::consts::TAU);
            let d = rng.range_f64(near, far);
            let p = [around[0] + (angle.cos() * d) as i32, around[1] + (angle.sin() * d) as i32];
            let Some(c) = g.cell_of(p) else { continue };
            if !ok(c) || !self.clear_of_sites(g.center(c), 40, gap) {
                continue;
            }
            let score = self.site_score(c) + rng.range_f64(0.0, 2.5);
            if score.is_finite() && best.is_none_or(|(_, b)| score > b) {
                best = Some((c, score));
            }
        }
        let (c, _) = best?;
        Some(c)
    }

    fn place_capitals(&mut self, mut rng: Rng) -> Vec<[usize; 2]> {
        let (lo, hi) = self.config.kingdoms;
        let want = rng.range_usize(lo, hi);
        let r = self.config.radius as f64;
        let mut capitals = Vec::new();
        let mut spacing = r * 0.75;
        while capitals.len() < want && spacing > r * 0.25 {
            let Some(c) = self.find_site(&mut rng.clone(), [0, 0], r * 0.25, r * 0.85, spacing, |_| true) else {
                spacing *= 0.85;
                rng = rng.fork("retry");
                continue;
            };
            rng = rng.fork_n(capitals.len() as u64 + 1);
            self.sites.push((self.grid.center(c), SettlementKind::Capital.radius()));
            capitals.push(c);
        }
        capitals
    }

    fn settlement(
        &mut self,
        kingdom: u16,
        kind: SettlementKind,
        cell: [usize; 2],
        lang: &Language,
        rng: &mut Rng,
        starter: bool,
    ) -> Settlement {
        let g = self.grid;
        let center = g.center(cell);
        let radius = kind.radius();
        if !self.sites.iter().any(|(c, _)| *c == center) {
            self.sites.push((center, radius));
        }
        let _ = &mut self.rng;
        Settlement {
            id: 0,
            kingdom,
            kind,
            name: lang.place_name(rng),
            center,
            radius,
            ground: g.h(cell),
            coastal: g.near_water(cell, 3),
            starter,
        }
    }
}

/// For each cell, the index of the nearest capital within `reach` blocks (land only).
fn territory(grid: &TerrainGrid, capitals: &[[usize; 2]], reach: f64) -> Vec<Option<u16>> {
    grid.cells()
        .map(|c| {
            if grid.is_water(c) {
                return None;
            }
            let p = grid.center(c);
            capitals
                .iter()
                .enumerate()
                .map(|(i, cap)| (i, dist(p, grid.center(*cap))))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i as u16)
        })
        .collect()
}

fn nearest(capitals: &[[usize; 2]], grid: &TerrainGrid, c: [usize; 2]) -> u16 {
    capitals
        .iter()
        .enumerate()
        .min_by(|a, b| dist(grid.center(*a.1), grid.center(c)).total_cmp(&dist(grid.center(*b.1), grid.center(c))))
        .map_or(0, |(i, _)| i as u16)
}

/// The road network: highways between capitals, roads and trails within each kingdom, and a
/// road from the starter village into the network.
fn plan_roads(grid: &TerrainGrid, kingdoms: &[Kingdom], settlements: &[Settlement]) -> Vec<Road> {
    let mut edges: Vec<(u16, u16, RoadTier)> = Vec::new();

    // Highways: a spanning tree over the capitals.
    let caps: Vec<u16> = kingdoms.iter().map(|k| k.capital).collect();
    let cap_pts: Vec<[i32; 2]> = caps.iter().map(|&i| settlements[i as usize].center).collect();
    for (a, b) in roads::spanning_tree(&cap_pts) {
        edges.push((caps[a], caps[b], RoadTier::Highway));
    }

    // Within each kingdom: a spanning tree plus a few loops.
    for k in kingdoms {
        let members: Vec<u16> =
            settlements.iter().filter(|s| s.kingdom == k.id && !s.starter).map(|s| s.id).collect();
        let pts: Vec<[i32; 2]> = members.iter().map(|&i| settlements[i as usize].center).collect();
        let tree = roads::spanning_tree(&pts);
        let loops = roads::loop_edges(&pts, &tree, 520.0, 1.7, 2);
        for (a, b) in tree.into_iter().chain(loops) {
            let (sa, sb) = (&settlements[members[a] as usize], &settlements[members[b] as usize]);
            let tier = if matches!(sa.kind, SettlementKind::Hamlet | SettlementKind::Village)
                || matches!(sb.kind, SettlementKind::Hamlet | SettlementKind::Village)
            {
                RoadTier::Trail
            } else {
                RoadTier::Road
            };
            edges.push((sa.id, sb.id, tier));
        }
    }

    // The starter village joins the nearest other settlement by road.
    if let Some(start) = settlements.iter().find(|s| s.starter)
        && let Some(other) = settlements
            .iter()
            .filter(|s| !s.starter)
            .min_by(|a, b| dist(a.center, start.center).total_cmp(&dist(b.center, start.center)))
    {
        edges.push((start.id, other.id, RoadTier::Road));
    }

    // Route the most important roads first so lesser ones merge into them.
    edges.sort_by_key(|e| e.2);
    let mut on_road = vec![false; grid.size * grid.size];
    let mut blocked = vec![false; grid.size * grid.size];
    for s in settlements {
        if let Some(c) = grid.cell_of(s.center) {
            blocked[grid.idx(c)] = true;
        }
    }
    let mut out = Vec::new();
    for (a, b, tier) in edges {
        let (sa, sb) = (&settlements[a as usize], &settlements[b as usize]);
        let (Some(ca), Some(cb)) = (grid.cell_of(sa.center), grid.cell_of(sb.center)) else { continue };
        let cells = {
            let costs = RouteCosts { grid, roads: &on_road, blocked: &blocked };
            roads::route(&costs, ca, cb)
        };
        let Some(cells) = cells else { continue };
        for c in &cells {
            on_road[grid.idx(*c)] = true;
        }
        let points: Vec<[i32; 2]> = cells.iter().map(|c| grid.center(*c)).collect();
        let path = roads::densify(&roads::smooth(&roads::simplify(&points), 3), 4.0);
        out.push(Road { id: out.len() as u16, ends: [a, b], tier, path });
    }
    out
}

/// Places along the roads: inns, waystones, camps, towers, shrines and more.
fn plan_pois(
    root: &Rng,
    grid: &TerrainGrid,
    owner: &[Option<u16>],
    kingdoms: &[Kingdom],
    settlements: &[Settlement],
    roads: &[Road],
) -> Vec<Poi> {
    let mut pois: Vec<Poi> = Vec::new();
    let mut rng = root.fork("pois");
    for road in roads {
        let mut next_at = rng.range_f64(60.0, 140.0);
        let mut walked = 0.0;
        for w in road.path.windows(2) {
            walked += dist(w[0], w[1]);
            if walked < next_at {
                continue;
            }
            next_at = walked
                + match road.tier {
                    RoadTier::Highway => rng.range_f64(130.0, 220.0),
                    RoadTier::Road => rng.range_f64(160.0, 260.0),
                    RoadTier::Trail => rng.range_f64(200.0, 330.0),
                };
            let at = w[1];
            let Some(cell) = grid.cell_of(at) else { continue };
            let kingdom = owner[grid.idx(cell)];
            let temperament = kingdom.and_then(|k| kingdoms.get(k as usize)).map(|k| k.temperament);
            let border = owner_changes_near(grid, owner, cell);
            let kind = choose_poi(&mut rng, road.tier, temperament, border);
            // Off to one side of the road, further for camps that hide from it.
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = ((dx * dx + dz * dz) as f64).sqrt().max(1.0);
            let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
            let off = match kind {
                PoiKind::BanditCamp => rng.range_f64(26.0, 42.0),
                PoiKind::Farmstead | PoiKind::Ruin => rng.range_f64(14.0, 24.0),
                PoiKind::Dungeon => rng.range_f64(18.0, 30.0),
                PoiKind::Signpost => (road.tier.width() / 2 + 2) as f64,
                _ => rng.range_f64(7.0, 11.0) + kind.radius() as f64,
            };
            let pos = [
                at[0] + (-(dz as f64) / len * off * side) as i32,
                at[1] + (dx as f64 / len * off * side) as i32,
            ];
            // Keep clear of settlements, water and each other.
            let Some(pc) = grid.cell_of(pos) else { continue };
            if grid.is_water(pc) || grid.slope(pc) > 12 {
                continue;
            }
            if settlements.iter().any(|s| dist(s.center, pos) < (s.radius + 24) as f64) {
                continue;
            }
            if pois.iter().any(|p| dist(p.pos, pos) < 70.0) {
                continue;
            }
            pois.push(Poi { id: pois.len() as u16, kind, pos, road: Some(road.id), kingdom });
        }
    }
    pois
}

/// Where the Hollow Citadel stands: dry, level ground in the wilds, as far from every
/// settlement as the realm allows, away from the roads and well inside the planned area.
fn place_citadel(root: &Rng, grid: &TerrainGrid, settlements: &[Settlement], roads: &[Road], pois: &[Poi]) -> Option<[i32; 2]> {
    let mut rng = root.fork("citadel");
    let reach = grid.origin[0].unsigned_abs() as f64;
    let road_points: Vec<[i32; 2]> = roads.iter().flat_map(|r| r.path.iter().step_by(4).copied()).collect();
    let mut best: Option<([i32; 2], f64)> = None;
    for z in 0..grid.size {
        for x in 0..grid.size {
            let c = [x, z];
            let pos = grid.center(c);
            let from_origin = dist(pos, [0, 0]);
            if from_origin < reach * 0.35 || from_origin > reach * 0.8 {
                continue;
            }
            // Level and dry all around (the walls span three cells).
            if grid.is_water(c) || grid.slope(c) > 6 || grid.neighbours(c).any(|n| grid.is_water(n) || grid.slope(n) > 10) {
                continue;
            }
            let lonely = settlements.iter().map(|s| dist(s.center, pos) - s.radius as f64).fold(f64::MAX, f64::min);
            if lonely < 200.0 {
                continue;
            }
            if road_points.iter().any(|p| dist(*p, pos) < 70.0) || pois.iter().any(|p| dist(p.pos, pos) < 110.0) {
                continue;
            }
            let score = lonely.min(700.0) - grid.slope(c) as f64 * 8.0 + rng.range_f64(0.0, 40.0);
            if best.is_none_or(|(_, b)| score > b) {
                best = Some((pos, score));
            }
        }
    }
    best.map(|(p, _)| p)
}

fn owner_changes_near(grid: &TerrainGrid, owner: &[Option<u16>], c: [usize; 2]) -> bool {
    let mine = owner[grid.idx(c)];
    grid.neighbours(c).any(|n| owner[grid.idx(n)] != mine && owner[grid.idx(n)].is_some() && mine.is_some())
}

fn choose_poi(rng: &mut Rng, tier: RoadTier, temperament: Option<Temperament>, border: bool) -> PoiKind {
    if border && rng.chance(0.7) {
        return PoiKind::Watchtower;
    }
    let mut weights: Vec<(PoiKind, f64)> = match tier {
        RoadTier::Highway => vec![
            (PoiKind::Inn, 3.0),
            (PoiKind::Waystone, 3.0),
            (PoiKind::Signpost, 2.0),
            (PoiKind::MerchantCamp, 2.0),
            (PoiKind::Watchtower, 1.5),
            (PoiKind::Shrine, 1.0),
            (PoiKind::Well, 1.0),
            (PoiKind::BanditCamp, 0.7),
            (PoiKind::Ruin, 0.5),
            (PoiKind::Dungeon, 0.4),
        ],
        RoadTier::Road => vec![
            (PoiKind::Waystone, 2.0),
            (PoiKind::Signpost, 2.0),
            (PoiKind::Inn, 1.5),
            (PoiKind::Farmstead, 2.0),
            (PoiKind::Shrine, 1.5),
            (PoiKind::Well, 1.5),
            (PoiKind::BanditCamp, 1.2),
            (PoiKind::MerchantCamp, 1.0),
            (PoiKind::Ruin, 1.0),
            (PoiKind::Dungeon, 1.0),
        ],
        RoadTier::Trail => vec![
            (PoiKind::Farmstead, 3.0),
            (PoiKind::BanditCamp, 2.0),
            (PoiKind::Ruin, 2.0),
            (PoiKind::Shrine, 1.5),
            (PoiKind::Well, 1.0),
            (PoiKind::Waystone, 1.0),
            (PoiKind::Signpost, 1.0),
            (PoiKind::Dungeon, 1.8),
        ],
    };
    for (kind, w) in &mut weights {
        match (temperament, kind) {
            (Some(Temperament::Militant), PoiKind::Watchtower) => *w *= 3.0,
            (Some(Temperament::Militant), PoiKind::BanditCamp) => *w *= 0.5,
            (Some(Temperament::Pious), PoiKind::Shrine) => *w *= 3.0,
            (Some(Temperament::Mercantile), PoiKind::MerchantCamp | PoiKind::Inn) => *w *= 2.0,
            (Some(Temperament::Agrarian), PoiKind::Farmstead | PoiKind::Well) => *w *= 2.0,
            (Some(Temperament::Scholarly), PoiKind::Ruin | PoiKind::Waystone) => *w *= 2.0,
            _ => {}
        }
    }
    rng.weighted(&weights, |(_, w)| *w).map_or(PoiKind::Waystone, |(k, _)| *k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::util::codec::Codec;
    use crate::rpg::world::terrain::FakeTerrain;

    fn test_plan(seed: u64) -> WorldPlan {
        let mut t = FakeTerrain { seed };
        plan(seed, &mut t, &PlanConfig::default())
    }

    #[test]
    fn plans_are_deterministic_and_seed_dependent() {
        let a = test_plan(7);
        let b = test_plan(7);
        assert_eq!(a, b);
        let c = test_plan(8);
        assert_ne!(a.kingdoms.iter().map(|k| &k.name).collect::<Vec<_>>(), c.kingdoms.iter().map(|k| &k.name).collect::<Vec<_>>());
    }

    #[test]
    fn plans_are_populated_and_sane() {
        for seed in [1, 2, 3, 4, 5] {
            let plan = test_plan(seed);
            assert!(plan.kingdoms.len() >= 2, "seed {seed}: {} kingdoms", plan.kingdoms.len());
            for k in &plan.kingdoms {
                let cap = &plan.settlements[k.capital as usize];
                assert_eq!(cap.kind, SettlementKind::Capital);
                assert_eq!(cap.kingdom, k.id);
            }
            assert!(plan.settlements.len() >= plan.kingdoms.len() * 3, "seed {seed}: few settlements");
            assert!(plan.starter().is_some(), "seed {seed}: no starter village");
            // Settlements don't overlap.
            for (i, a) in plan.settlements.iter().enumerate() {
                for b in &plan.settlements[i + 1..] {
                    assert!(dist(a.center, b.center) >= (a.radius + b.radius) as f64 * 0.9, "seed {seed}: {} overlaps {}", a.name, b.name);
                }
            }
            // Every road starts and ends near its settlements.
            for r in &plan.roads {
                let (a, b) = (&plan.settlements[r.ends[0] as usize], &plan.settlements[r.ends[1] as usize]);
                assert!(dist(r.path[0], a.center) < 40.0);
                assert!(dist(*r.path.last().unwrap(), b.center) < 40.0);
            }
            assert!(!plan.roads.is_empty());
            assert!(!plan.pois.is_empty(), "seed {seed}: no roadside places");
            let mut fields: Vec<u32> = plan.kingdoms.iter().map(|k| k.colors[0]).collect();
            fields.sort();
            fields.dedup();
            assert_eq!(fields.len(), plan.kingdoms.len(), "seed {seed}: kingdoms share a banner colour");
        }
    }

    #[test]
    fn plan_roundtrips() {
        let plan = test_plan(12);
        let bytes = plan.to_bytes();
        assert_eq!(WorldPlan::from_bytes(&bytes).unwrap(), plan);
        assert!(bytes.len() < 200_000, "plan is {} bytes", bytes.len());
    }
}
