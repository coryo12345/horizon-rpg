//! A chunk-keyed index of the plan, so world generation can ask "what's in this chunk?" in O(1):
//! the road columns to pave, and the features (settlements, roadside places) anchored there.
use super::plan::{RoadTier, WorldPlan, dist};
use super::settlement::{Layout, layout};
use std::collections::HashMap;

/// One column of road surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadColumn {
    pub x: i32,
    pub z: i32,
    pub tier: RoadTier,
    /// Distance from the road's centre line, in whole blocks (0 = centre).
    pub offset: u8,
}

/// Something anchored in a chunk, built from its own parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Settlement(u16),
    Poi(u16),
    /// A building plot: (settlement, plot).
    Building(u16, u16),
}

#[derive(Debug, Default)]
pub struct PlanIndex {
    roads: HashMap<[i32; 2], Vec<RoadColumn>>,
    walls: HashMap<[i32; 2], Vec<super::settlement::WallColumn>>,
    anchors: HashMap<[i32; 2], Vec<Anchor>>,
    layouts: HashMap<u16, Layout>,
}

pub fn chunk_of(x: i32, z: i32) -> [i32; 2] {
    [x.div_euclid(16), z.div_euclid(16)]
}

/// Where roads overlap, the more important tier and the closer centre win.
fn merge(best: &mut HashMap<[i32; 2], RoadColumn>, col: RoadColumn) {
    best.entry([col.x, col.z])
        .and_modify(|c| {
            if (col.tier, col.offset) < (c.tier, c.offset) {
                *c = col;
            }
        })
        .or_insert(col);
}

/// Calls `f(x, z, offset)` for every column within `width / 2` of a polyline (a column may be
/// visited more than once), `offset` being its rounded distance from the centre line.
pub fn rasterize(path: &[[i32; 2]], width: i32, mut f: impl FnMut(i32, i32, u8)) {
    let half = width as f64 / 2.0;
    let r = half.ceil() as i32;
    let mut visit = |cx: f64, cz: f64| {
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (cx.round() as i32 + dx, cz.round() as i32 + dz);
                let d = ((x as f64 - cx).powi(2) + (z as f64 - cz).powi(2)).sqrt();
                if d <= half {
                    f(x, z, d.round() as u8);
                }
            }
        }
    };
    if let [only] = path {
        visit(only[0] as f64, only[1] as f64);
    }
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let steps = (dist(a, b).max(1.0) * 2.0).ceil() as i32;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            visit(a[0] as f64 + (b[0] - a[0]) as f64 * t, a[1] as f64 + (b[1] - a[1]) as f64 * t);
        }
    }
}

impl PlanIndex {
    pub fn build(plan: &WorldPlan) -> Self {
        let mut index = PlanIndex::default();
        let mut best: HashMap<[i32; 2], RoadColumn> = HashMap::new();
        for road in &plan.roads {
            rasterize(&road.path, road.tier.width(), |x, z, offset| {
                merge(&mut best, RoadColumn { x, z, tier: road.tier, offset });
            });
        }
        // Settlements pave their own streets: drop road columns inside them.
        best.retain(|pos, _| !plan.settlements.iter().any(|s| dist(s.center, *pos) < s.radius as f64 * 0.8));
        for s in &plan.settlements {
            let Some(layout) = layout(plan, s.id) else { continue };
            for street in &layout.streets {
                rasterize(&street.path, street.width, |x, z, offset| {
                    merge(&mut best, RoadColumn { x, z, tier: street.tier, offset });
                });
            }
            for &[x, z] in &layout.paths {
                best.entry([x, z]).or_insert(RoadColumn { x, z, tier: RoadTier::Trail, offset: 0 });
            }
            for plot in &layout.plots {
                index.anchors.entry(chunk_of(plot.center[0], plot.center[1])).or_default().push(Anchor::Building(s.id, plot.id));
            }
            if let Some(w) = &layout.walls {
                for col in w.columns() {
                    index.walls.entry(chunk_of(col.x, col.z)).or_default().push(col);
                }
            }
            index.layouts.insert(s.id, layout);
        }
        for (_, col) in best {
            index.roads.entry(chunk_of(col.x, col.z)).or_default().push(col);
        }
        for cols in index.roads.values_mut() {
            cols.sort_by_key(|c| (c.z, c.x));
        }
        for s in &plan.settlements {
            index.anchors.entry(chunk_of(s.center[0], s.center[1])).or_default().push(Anchor::Settlement(s.id));
        }
        for p in &plan.pois {
            index.anchors.entry(chunk_of(p.pos[0], p.pos[1])).or_default().push(Anchor::Poi(p.id));
        }
        index
    }

    /// A settlement's layout.
    pub fn layout(&self, settlement: u16) -> Option<&Layout> {
        self.layouts.get(&settlement)
    }

    pub fn roads_in(&self, chunk: [i32; 2]) -> &[RoadColumn] {
        self.roads.get(&chunk).map_or(&[], Vec::as_slice)
    }

    /// The settlement wall columns in a chunk.
    pub fn walls_in(&self, chunk: [i32; 2]) -> &[super::settlement::WallColumn] {
        self.walls.get(&chunk).map_or(&[], Vec::as_slice)
    }

    pub fn anchors_in(&self, chunk: [i32; 2]) -> &[Anchor] {
        self.anchors.get(&chunk).map_or(&[], Vec::as_slice)
    }

    pub fn road_chunks(&self) -> usize {
        self.roads.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn index_covers_roads_and_anchors() {
        let plan = plan(5, &mut FakeTerrain { seed: 5 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        assert!(index.road_chunks() > 50);
        // A point in the middle of a road has a column in its chunk.
        let road = &plan.roads[0];
        let mid = road.path[road.path.len() / 2];
        let inside = plan.settlements.iter().any(|s| dist(s.center, mid) < s.radius as f64);
        if !inside {
            let cols = index.roads_in(chunk_of(mid[0], mid[1]));
            assert!(cols.iter().any(|c| (c.x - mid[0]).abs() <= 2 && (c.z - mid[1]).abs() <= 2));
        }
        for s in &plan.settlements {
            assert!(index.anchors_in(chunk_of(s.center[0], s.center[1])).contains(&Anchor::Settlement(s.id)));
        }
        // Columns are unique.
        for cols in index.roads.values() {
            let mut keys: Vec<_> = cols.iter().map(|c| (c.x, c.z)).collect();
            keys.dedup();
            assert_eq!(keys.len(), cols.len());
        }
    }
}
