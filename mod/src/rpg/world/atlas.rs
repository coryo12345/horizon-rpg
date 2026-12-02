//! What a player's map knows: the realm in brief (sent to each client once), the parts a
//! player has explored, and the arithmetic of a zoomable view.
use super::plan::{Land, PoiKind, RoadTier, SettlementKind, WorldPlan, dist};
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};

/// A kingdom on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct AtlasKingdom {
    pub name: String,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AtlasSettlement {
    pub name: String,
    pub kind: SettlementKind,
    pub pos: [i32; 2],
    pub radius: i32,
    pub kingdom: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AtlasRoad {
    pub tier: RoadTier,
    pub path: Vec<[i32; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AtlasPlace {
    pub kind: PoiKind,
    pub pos: [i32; 2],
    pub name: String,
}

/// The realm in brief, for maps.
#[derive(Clone, Debug, PartialEq)]
pub struct Atlas {
    pub seed: u64,
    pub radius: i32,
    pub kingdoms: Vec<AtlasKingdom>,
    pub settlements: Vec<AtlasSettlement>,
    pub roads: Vec<AtlasRoad>,
    pub places: Vec<AtlasPlace>,
    pub land: Option<Land>,
}

/// Road points closer than this to the last kept one are dropped.
const ROAD_STEP: f64 = 20.0;

impl Atlas {
    pub fn of(plan: &WorldPlan) -> Atlas {
        let roads = plan
            .roads
            .iter()
            .map(|r| {
                let mut path: Vec<[i32; 2]> = Vec::new();
                for (i, p) in r.path.iter().enumerate() {
                    let last = i + 1 == r.path.len();
                    if path.last().is_none_or(|q| dist(*q, *p) >= ROAD_STEP) || last {
                        path.push(*p);
                    }
                }
                AtlasRoad { tier: r.tier, path }
            })
            .collect();
        let places = plan
            .pois
            .iter()
            .filter(|p| !matches!(p.kind, PoiKind::Signpost | PoiKind::Well))
            .map(|p| AtlasPlace { kind: p.kind, pos: p.pos, name: crate::rpg::quest::generate::poi_name(plan, p) })
            .collect();
        Atlas {
            seed: plan.seed,
            radius: plan.radius,
            kingdoms: plan.kingdoms.iter().map(|k| AtlasKingdom { name: k.full_name(), color: k.colors[0] }).collect(),
            settlements: plan
                .settlements
                .iter()
                .map(|s| AtlasSettlement { name: s.name.clone(), kind: s.kind, pos: s.center, radius: s.radius, kingdom: s.kingdom })
                .collect(),
            roads,
            places,
            land: plan.land.clone(),
        }
    }

    /// The settlement whose streets `p` is in.
    pub fn settlement_at(&self, p: [i32; 2]) -> Option<&AtlasSettlement> {
        self.settlements.iter().find(|s| dist(s.pos, p) <= s.radius as f64 + 6.0)
    }

    /// The kingdom whose land `p` is in: by the land map, or else the nearest settlement's
    /// within 300 blocks.
    pub fn kingdom_at(&self, p: [i32; 2]) -> Option<&AtlasKingdom> {
        self.kingdoms.get(self.kingdom_id_at(p)? as usize)
    }

    /// The id of the kingdom whose land `p` is in (as `kingdom_at`).
    pub fn kingdom_id_at(&self, p: [i32; 2]) -> Option<u16> {
        match &self.land {
            Some(l) => l.owner_at(p),
            None => self.settlements.iter().filter(|s| dist(s.pos, p) < 300.0).min_by(|a, b| dist(a.pos, p).total_cmp(&dist(b.pos, p))).map(|s| s.kingdom),
        }
    }

    /// "Viasena, a village of the Principality of Oraena", "The Principality of Oraena",
    /// "The Wilds".
    pub fn describe(&self, p: [i32; 2]) -> String {
        let the = |name: &str| if name.starts_with("The ") { name.to_string() } else { format!("the {name}") };
        match (self.settlement_at(p), self.kingdom_at(p)) {
            (Some(s), Some(k)) if s.kind == SettlementKind::Capital => format!("{}, capital of {}", s.name, the(&k.name)),
            (Some(s), Some(k)) => format!("{}, a {} of {}", s.name, s.kind.name(), the(&k.name)),
            (Some(s), None) => format!("{}, a {}", s.name, s.kind.name()),
            (None, Some(k)) => capitalise(&the(&k.name)),
            (None, None) if dist(p, [0, 0]) > self.radius as f64 * 1.45 => "Beyond the realm".into(),
            (None, None) => "The Wilds".into(),
        }
    }

    /// Whether `p` lies inside the planned area.
    pub fn inside(&self, p: [i32; 2]) -> bool {
        p[0].abs() <= self.radius && p[1].abs() <= self.radius
    }
}

impl Codec for Atlas {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.seed);
        w.varint_i(self.radius as i64);
        w.varint(self.kingdoms.len() as u64);
        for k in &self.kingdoms {
            w.str(&k.name);
            w.varint(k.color as u64);
        }
        w.varint(self.settlements.len() as u64);
        for s in &self.settlements {
            w.str(&s.name);
            w.u8(s.kind as u8);
            pos(w, s.pos);
            w.varint(s.radius as u64);
            w.varint(s.kingdom as u64);
        }
        w.varint(self.roads.len() as u64);
        for r in &self.roads {
            w.u8(r.tier as u8);
            w.varint(r.path.len() as u64);
            for p in &r.path {
                pos(w, *p);
            }
        }
        w.varint(self.places.len() as u64);
        for p in &self.places {
            w.u8(PoiKind::ALL.iter().position(|k| *k == p.kind).unwrap_or(0) as u8);
            pos(w, p.pos);
            w.str(&p.name);
        }
        self.land.as_ref().map(|l| l.to_bytes()).encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let seed = r.varint()?;
        let radius = r.varint_i()? as i32;
        let mut kingdoms = Vec::new();
        for _ in 0..r.varint()?.min(64) {
            kingdoms.push(AtlasKingdom { name: r.str()?, color: r.varint()? as u32 });
        }
        let mut settlements = Vec::new();
        for _ in 0..r.varint()?.min(4096) {
            let name = r.str()?;
            let kind = [SettlementKind::Capital, SettlementKind::Town, SettlementKind::Village, SettlementKind::Hamlet]
                .get(r.u8()? as usize)
                .copied()
                .ok_or(DecodeError::Invalid("settlement kind"))?;
            settlements.push(AtlasSettlement { name, kind, pos: get(r)?, radius: r.varint()? as i32, kingdom: r.varint()? as u16 });
        }
        let mut roads = Vec::new();
        for _ in 0..r.varint()?.min(4096) {
            let tier = [RoadTier::Highway, RoadTier::Road, RoadTier::Trail].get(r.u8()? as usize).copied().ok_or(DecodeError::Invalid("road tier"))?;
            let mut path = Vec::new();
            for _ in 0..r.varint()?.min(100_000) {
                path.push(get(r)?);
            }
            roads.push(AtlasRoad { tier, path });
        }
        let mut places = Vec::new();
        for _ in 0..r.varint()?.min(8192) {
            let kind = *PoiKind::ALL.get(r.u8()? as usize).ok_or(DecodeError::Invalid("place kind"))?;
            places.push(AtlasPlace { kind, pos: get(r)?, name: r.str()? });
        }
        let land = match Option::<Vec<u8>>::decode(r)? {
            Some(bytes) => Some(Land::from_bytes(&bytes)?),
            None => None,
        };
        Ok(Atlas { seed, radius, kingdoms, settlements, roads, places, land })
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn pos(w: &mut Writer, p: [i32; 2]) {
    w.varint_i(p[0] as i64);
    w.varint_i(p[1] as i64);
}

fn get(r: &mut Reader<'_>) -> DecodeResult<[i32; 2]> {
    Ok([r.varint_i()? as i32, r.varint_i()? as i32])
}

/// The parts of the world a player has seen, in 32-block cells (a set of cell keys).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Explored {
    cells: std::collections::BTreeSet<(i32, i32)>,
}

/// Explored cell size, in blocks.
pub const EXPLORE_CELL: i32 = 32;

impl Explored {
    pub const EMPTY: Explored = Explored { cells: std::collections::BTreeSet::new() };

    fn key(p: [i32; 2]) -> (i32, i32) {
        (p[0].div_euclid(EXPLORE_CELL), p[1].div_euclid(EXPLORE_CELL))
    }

    /// Marks everything within `radius` blocks of `p` explored; true if anything was new.
    pub fn mark(&mut self, p: [i32; 2], radius: i32) -> bool {
        let r = radius / EXPLORE_CELL + 1;
        let (cx, cz) = Self::key(p);
        let mut changed = false;
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r {
                    changed |= self.cells.insert((cx + dx, cz + dz));
                }
            }
        }
        changed
    }

    pub fn seen(&self, p: [i32; 2]) -> bool {
        self.cells.contains(&Self::key(p))
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Each explored cell's north-west corner, in blocks.
    pub fn corners(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        self.cells.iter().map(|(x, z)| [x * EXPLORE_CELL, z * EXPLORE_CELL])
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

impl Codec for Explored {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.cells.len() as u64);
        for (x, z) in &self.cells {
            w.varint_i(*x as i64);
            w.varint_i(*z as i64);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut cells = std::collections::BTreeSet::new();
        for _ in 0..r.varint()?.min(4_000_000) {
            cells.insert((r.varint_i()? as i32, r.varint_i()? as i32));
        }
        Ok(Explored { cells })
    }
}

/// A map view: the block position at its centre and how many blocks one GUI pixel spans.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub center: [f64; 2],
    pub scale: f64,
}

/// Zoom levels, in blocks per pixel.
pub const SCALES: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

impl MapView {
    /// Where block position `p` falls in a viewport `rect` (x, y, w, h).
    pub fn to_screen(&self, rect: [f32; 4], p: [f64; 2]) -> [f32; 2] {
        let cx = rect[0] as f64 + rect[2] as f64 / 2.0;
        let cy = rect[1] as f64 + rect[3] as f64 / 2.0;
        [(cx + (p[0] - self.center[0]) / self.scale) as f32, (cy + (p[1] - self.center[1]) / self.scale) as f32]
    }

    /// The block position under screen point `s`.
    pub fn to_world(&self, rect: [f32; 4], s: [f32; 2]) -> [f64; 2] {
        let cx = rect[0] as f64 + rect[2] as f64 / 2.0;
        let cy = rect[1] as f64 + rect[3] as f64 / 2.0;
        [self.center[0] + (s[0] as f64 - cx) * self.scale, self.center[1] + (s[1] as f64 - cy) * self.scale]
    }

    /// One zoom step in (`steps` < 0) or out, keeping the block under `anchor` in place.
    pub fn zoom(&mut self, rect: [f32; 4], anchor: [f32; 2], steps: i32) {
        let i = SCALES.iter().position(|s| *s >= self.scale).unwrap_or(SCALES.len() - 1) as i32;
        let next = SCALES[(i + steps).clamp(0, SCALES.len() as i32 - 1) as usize];
        let before = self.to_world(rect, anchor);
        self.scale = next;
        let after = self.to_world(rect, anchor);
        self.center = [self.center[0] + before[0] - after[0], self.center[1] + before[1] - after[1]];
    }

    /// Moves the view by a drag of `delta` GUI pixels.
    pub fn pan(&mut self, delta: [f32; 2]) {
        self.center = [self.center[0] - delta[0] as f64 * self.scale, self.center[1] - delta[1] as f64 * self.scale];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn the_atlas_is_small_and_roundtrips() {
        let plan = plan(21, &mut FakeTerrain { seed: 21 }, &PlanConfig::default());
        let atlas = Atlas::of(&plan);
        let bytes = atlas.to_bytes();
        assert!(bytes.len() < 60_000, "{} bytes", bytes.len());
        assert_eq!(Atlas::from_bytes(&bytes).unwrap(), atlas);
        let s = &plan.settlements[0];
        assert!(atlas.describe(s.center).starts_with(&s.name));
        let k = plan.kingdom(s.kingdom).unwrap();
        assert!(atlas.describe(s.center).ends_with(&k.full_name()), "{}", atlas.describe(s.center));
        assert_eq!(atlas.describe([9000, 9000]), "Beyond the realm");
    }

    #[test]
    fn exploring_and_views() {
        let mut e = Explored::default();
        assert!(e.mark([100, 100], 64));
        assert!(!e.mark([100, 100], 64));
        assert!(e.seen([130, 90]) && !e.seen([400, 100]));
        assert_eq!(Explored::from_bytes(&e.to_bytes()).unwrap(), e);
        let rect = [10.0, 10.0, 200.0, 100.0];
        let mut v = MapView { center: [50.0, -20.0], scale: 4.0 };
        let s = v.to_screen(rect, [90.0, 20.0]);
        assert_eq!(s, [120.0, 70.0]);
        let w = v.to_world(rect, s);
        assert!((w[0] - 90.0).abs() < 1e-9 && (w[1] - 20.0).abs() < 1e-9);
        let anchor = [150.0, 40.0];
        let under = v.to_world(rect, anchor);
        v.zoom(rect, anchor, 1);
        assert_eq!(v.scale, 8.0);
        let again = v.to_world(rect, anchor);
        assert!((again[0] - under[0]).abs() < 1e-6 && (again[1] - under[1]).abs() < 1e-6);
        v.pan([10.0, 0.0]);
        assert_eq!(v.center[0], under[0] - (anchor[0] as f64 - 110.0) * 8.0 - 80.0);
    }
}
