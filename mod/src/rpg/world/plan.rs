//! The world plan's data: kingdoms, settlements, roads and roadside places. Built once per
//! world by the planner and saved, so server systems (NPCs, quests) can read it at any time.
use super::names::{Family, Language};
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};
use crate::rpg::util::rng::Rng;

/// How a kingdom tends to behave; it biases professions, buildings and quests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Temperament {
    Militant,
    Mercantile,
    Pious,
    Scholarly,
    Agrarian,
}

impl Temperament {
    pub const ALL: [Temperament; 5] =
        [Temperament::Militant, Temperament::Mercantile, Temperament::Pious, Temperament::Scholarly, Temperament::Agrarian];

    pub const fn name(self) -> &'static str {
        match self {
            Temperament::Militant => "militant",
            Temperament::Mercantile => "mercantile",
            Temperament::Pious => "pious",
            Temperament::Scholarly => "scholarly",
            Temperament::Agrarian => "agrarian",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kingdom {
    pub id: u16,
    pub name: String,
    /// The title the kingdom goes by ("Kingdom of", "Duchy of"...).
    pub title: String,
    pub family: Family,
    /// Seed of the kingdom's [`Language`]; rebuild it with [`Kingdom::language`].
    pub language_seed: u64,
    /// Heraldic colours: field and charge (0xRRGGBB).
    pub colors: [u32; 2],
    pub temperament: Temperament,
    /// Index of the capital in [`WorldPlan::settlements`].
    pub capital: u16,
}

impl Kingdom {
    pub fn language(&self) -> Language {
        Language::new(self.family, &mut Rng::new(self.language_seed))
    }

    pub fn full_name(&self) -> String {
        format!("{} {}", self.title, self.name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettlementKind {
    Capital,
    Town,
    Village,
    Hamlet,
}

impl SettlementKind {
    /// The settlement's radius in blocks.
    pub const fn radius(self) -> i32 {
        match self {
            SettlementKind::Capital => 88,
            SettlementKind::Town => 52,
            SettlementKind::Village => 30,
            SettlementKind::Hamlet => 16,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            SettlementKind::Capital => "capital",
            SettlementKind::Town => "town",
            SettlementKind::Village => "village",
            SettlementKind::Hamlet => "hamlet",
        }
    }

    fn tag(self) -> u8 {
        self as u8
    }

    fn from_tag(t: u8) -> DecodeResult<Self> {
        Ok(match t {
            0 => SettlementKind::Capital,
            1 => SettlementKind::Town,
            2 => SettlementKind::Village,
            3 => SettlementKind::Hamlet,
            _ => return Err(DecodeError::Invalid("settlement kind")),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settlement {
    pub id: u16,
    pub kingdom: u16,
    pub kind: SettlementKind,
    pub name: String,
    /// Centre, in blocks.
    pub center: [i32; 2],
    pub radius: i32,
    /// Typical ground height around the centre.
    pub ground: i32,
    /// Water within reach: docks and fishers.
    pub coastal: bool,
    /// Whether this is the village players start beside.
    pub starter: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RoadTier {
    /// Between capitals: 5 wide, paved, lit.
    Highway,
    /// Capitals and towns: 3 wide, gravel and path.
    Road,
    /// Villages and hamlets: 2 wide, dirt path.
    Trail,
}

impl RoadTier {
    pub const fn width(self) -> i32 {
        match self {
            RoadTier::Highway => 5,
            RoadTier::Road => 3,
            RoadTier::Trail => 2,
        }
    }

    fn from_tag(t: u8) -> DecodeResult<Self> {
        Ok(match t {
            0 => RoadTier::Highway,
            1 => RoadTier::Road,
            2 => RoadTier::Trail,
            _ => return Err(DecodeError::Invalid("road tier")),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub id: u16,
    /// The settlements it joins.
    pub ends: [u16; 2],
    pub tier: RoadTier,
    /// The route as block positions, smooth and dense enough to rasterise segment by segment.
    pub path: Vec<[i32; 2]>,
}

impl Road {
    /// Length in blocks.
    pub fn length(&self) -> f64 {
        self.path.windows(2).map(|w| dist(w[0], w[1])).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PoiKind {
    /// A fast-travel stone, attuned by visiting.
    Waystone,
    /// A roadside inn.
    Inn,
    /// A signpost naming where the road leads.
    Signpost,
    /// A guard tower, often at borders.
    Watchtower,
    /// Bandits camped off the road: clear it, it comes back.
    BanditCamp,
    /// Travelling merchants resting.
    MerchantCamp,
    /// A wayside shrine: trials and blessings.
    Shrine,
    /// Old ruins to poke around.
    Ruin,
    /// A well.
    Well,
    /// A lone farm.
    Farmstead,
    /// A delve: a dungeon under a small gatehouse, with a boss at the bottom.
    Dungeon,
    /// The Hollow Citadel: the main story's last stronghold, alone in the wilds (one a world).
    Citadel,
}

impl PoiKind {
    pub const ALL: [PoiKind; 12] = [
        PoiKind::Waystone,
        PoiKind::Inn,
        PoiKind::Signpost,
        PoiKind::Watchtower,
        PoiKind::BanditCamp,
        PoiKind::MerchantCamp,
        PoiKind::Shrine,
        PoiKind::Ruin,
        PoiKind::Well,
        PoiKind::Farmstead,
        PoiKind::Dungeon,
        PoiKind::Citadel,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            PoiKind::Waystone => "waystone",
            PoiKind::Inn => "inn",
            PoiKind::Signpost => "signpost",
            PoiKind::Watchtower => "watchtower",
            PoiKind::BanditCamp => "bandit camp",
            PoiKind::MerchantCamp => "merchant camp",
            PoiKind::Shrine => "shrine",
            PoiKind::Ruin => "ruin",
            PoiKind::Well => "well",
            PoiKind::Farmstead => "farmstead",
            PoiKind::Dungeon => "delve",
            PoiKind::Citadel => "citadel",
        }
    }

    /// Footprint radius in blocks.
    pub const fn radius(self) -> i32 {
        match self {
            PoiKind::Inn | PoiKind::BanditCamp | PoiKind::Farmstead => 9,
            PoiKind::MerchantCamp | PoiKind::Ruin | PoiKind::Watchtower => 6,
            PoiKind::Shrine | PoiKind::Dungeon => 4,
            PoiKind::Waystone | PoiKind::Signpost | PoiKind::Well => 2,
            PoiKind::Citadel => 30,
        }
    }

    fn from_tag(t: u8) -> DecodeResult<Self> {
        PoiKind::ALL.get(t as usize).copied().ok_or(DecodeError::Invalid("poi kind"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Poi {
    pub id: u16,
    pub kind: PoiKind,
    pub pos: [i32; 2],
    /// The road it sits by, if any.
    pub road: Option<u16>,
    /// The kingdom whose land it's in, if any.
    pub kingdom: Option<u16>,
}

/// Everything planned for one world.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldPlan {
    pub seed: u64,
    /// The planned area's half-width, in blocks around the origin.
    pub radius: i32,
    pub kingdoms: Vec<Kingdom>,
    pub settlements: Vec<Settlement>,
    pub roads: Vec<Road>,
    pub pois: Vec<Poi>,
    /// The land as planned: a coarse grid of heights, water and kingdom borders, for maps.
    /// None for plans saved before it was kept.
    pub land: Option<Land>,
    /// Whether its delves may be Great Delves (plans made since there were any; an older
    /// world's delves were all built small, and must stay as built).
    pub great_delves: bool,
}

/// A coarse picture of the planned area, one cell per terrain sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Land {
    /// Block coordinate of cell (0, 0)'s centre.
    pub origin: [i32; 2],
    pub cell: i32,
    pub size: usize,
    /// Per cell: 0 for water, else the height above y=0 (clamped to 1..=255).
    pub height: Vec<u8>,
    /// Per cell: the owning kingdom's id + 1, or 0 for wild land.
    pub owner: Vec<u8>,
}

impl Land {
    /// The cell holding block position `p`, if inside.
    pub fn cell_of(&self, p: [i32; 2]) -> Option<usize> {
        let fx = ((p[0] - self.origin[0]) as f64 / self.cell as f64).round();
        let fz = ((p[1] - self.origin[1]) as f64 / self.cell as f64).round();
        if fx < 0.0 || fz < 0.0 || fx >= self.size as f64 || fz >= self.size as f64 {
            return None;
        }
        Some(fz as usize * self.size + fx as usize)
    }

    /// The kingdom owning the land at `p`, if any.
    pub fn owner_at(&self, p: [i32; 2]) -> Option<u16> {
        let o = *self.owner.get(self.cell_of(p)?)?;
        (o > 0).then(|| o as u16 - 1)
    }

    /// Whether `p` is water (false outside the map).
    pub fn water_at(&self, p: [i32; 2]) -> bool {
        self.cell_of(p).and_then(|i| self.height.get(i)).is_some_and(|h| *h == 0)
    }
}

impl Codec for Land {
    fn encode(&self, w: &mut Writer) {
        put_pos(w, self.origin);
        w.varint(self.cell as u64);
        w.varint(self.size as u64);
        w.bytes(&self.height);
        w.bytes(&self.owner);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let origin = get_pos(r)?;
        let cell = r.varint()? as i32;
        let size = r.varint()? as usize;
        let height = r.bytes()?.to_vec();
        let owner = r.bytes()?.to_vec();
        if height.len() != size * size || owner.len() != size * size {
            return Err(DecodeError::Invalid("land size"));
        }
        Ok(Land { origin, cell, size, height, owner })
    }
}

impl WorldPlan {
    pub fn settlement(&self, id: u16) -> Option<&Settlement> {
        self.settlements.get(id as usize)
    }

    pub fn kingdom(&self, id: u16) -> Option<&Kingdom> {
        self.kingdoms.get(id as usize)
    }

    /// The settlement whose area contains a point, if any.
    pub fn settlement_at(&self, p: [i32; 2]) -> Option<&Settlement> {
        self.settlements.iter().find(|s| dist(s.center, p) <= s.radius as f64)
    }

    /// The nearest settlement to a point.
    pub fn nearest_settlement(&self, p: [i32; 2]) -> Option<&Settlement> {
        self.settlements.iter().min_by(|a, b| dist(a.center, p).total_cmp(&dist(b.center, p)))
    }

    /// The Hollow Citadel, if this world has one (worlds planned before the main story don't).
    pub fn citadel(&self) -> Option<&Poi> {
        self.pois.iter().find(|p| p.kind == PoiKind::Citadel)
    }

    /// The starter village, if one was planned.
    pub fn starter(&self) -> Option<&Settlement> {
        self.settlements.iter().find(|s| s.starter)
    }
}

pub fn dist(a: [i32; 2], b: [i32; 2]) -> f64 {
    let dx = (a[0] - b[0]) as f64;
    let dz = (a[1] - b[1]) as f64;
    (dx * dx + dz * dz).sqrt()
}

// ---- encoding ----

fn put_pos(w: &mut Writer, p: [i32; 2]) {
    w.varint_i(p[0] as i64);
    w.varint_i(p[1] as i64);
}

fn get_pos(r: &mut Reader<'_>) -> DecodeResult<[i32; 2]> {
    Ok([r.varint_i()? as i32, r.varint_i()? as i32])
}

fn family_from(t: u8) -> DecodeResult<Family> {
    Family::ALL.get(t as usize).copied().ok_or(DecodeError::Invalid("language family"))
}

fn temperament_from(t: u8) -> DecodeResult<Temperament> {
    Temperament::ALL.get(t as usize).copied().ok_or(DecodeError::Invalid("temperament"))
}

/// Bumped when the layout below changes incompatibly; a saved plan of another version is
/// replanned from the seed.
pub const PLAN_FORMAT: u32 = 1;

impl Codec for WorldPlan {
    fn encode(&self, w: &mut Writer) {
        w.varint(PLAN_FORMAT as u64);
        w.varint(self.seed);
        w.varint_i(self.radius as i64);
        w.varint(self.kingdoms.len() as u64);
        for k in &self.kingdoms {
            w.str(&k.name);
            w.str(&k.title);
            w.u8(Family::ALL.iter().position(|f| *f == k.family).unwrap_or(0) as u8);
            w.varint(k.language_seed);
            w.varint(k.colors[0] as u64);
            w.varint(k.colors[1] as u64);
            w.u8(Temperament::ALL.iter().position(|t| *t == k.temperament).unwrap_or(0) as u8);
            w.varint(k.capital as u64);
        }
        w.varint(self.settlements.len() as u64);
        for s in &self.settlements {
            w.varint(s.kingdom as u64);
            w.u8(s.kind.tag());
            w.str(&s.name);
            put_pos(w, s.center);
            w.varint_i(s.radius as i64);
            w.varint_i(s.ground as i64);
            w.bool(s.coastal);
            w.bool(s.starter);
        }
        w.varint(self.roads.len() as u64);
        for r in &self.roads {
            w.varint(r.ends[0] as u64);
            w.varint(r.ends[1] as u64);
            w.u8(r.tier as u8);
            w.varint(r.path.len() as u64);
            for p in &r.path {
                put_pos(w, *p);
            }
        }
        w.varint(self.pois.len() as u64);
        for p in &self.pois {
            w.u8(p.kind as u8);
            put_pos(w, p.pos);
            p.road.map(|r| r as u32).encode(w);
            p.kingdom.map(|k| k as u32).encode(w);
        }
        // Added later: plans saved before have nothing after the places.
        if let Some(land) = &self.land {
            land.encode(w);
            // Added later still (always after a land map).
            w.bool(self.great_delves);
        }
    }

    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        if r.varint()? != PLAN_FORMAT as u64 {
            return Err(DecodeError::Invalid("plan format"));
        }
        let seed = r.varint()?;
        let radius = r.varint_i()? as i32;
        let n = r.varint()?;
        let mut kingdoms = Vec::new();
        for id in 0..n {
            kingdoms.push(Kingdom {
                id: id as u16,
                name: r.str()?,
                title: r.str()?,
                family: family_from(r.u8()?)?,
                language_seed: r.varint()?,
                colors: [r.varint()? as u32, r.varint()? as u32],
                temperament: temperament_from(r.u8()?)?,
                capital: r.varint()? as u16,
            });
        }
        let n = r.varint()?;
        let mut settlements = Vec::new();
        for id in 0..n {
            settlements.push(Settlement {
                id: id as u16,
                kingdom: r.varint()? as u16,
                kind: SettlementKind::from_tag(r.u8()?)?,
                name: r.str()?,
                center: get_pos(r)?,
                radius: r.varint_i()? as i32,
                ground: r.varint_i()? as i32,
                coastal: r.bool()?,
                starter: r.bool()?,
            });
        }
        let n = r.varint()?;
        let mut roads = Vec::new();
        for id in 0..n {
            let ends = [r.varint()? as u16, r.varint()? as u16];
            let tier = RoadTier::from_tag(r.u8()?)?;
            let len = r.varint()?;
            let mut path = Vec::new();
            for _ in 0..len {
                path.push(get_pos(r)?);
            }
            roads.push(Road { id: id as u16, ends, tier, path });
        }
        let n = r.varint()?;
        let mut pois = Vec::new();
        for id in 0..n {
            pois.push(Poi {
                id: id as u16,
                kind: PoiKind::from_tag(r.u8()?)?,
                pos: get_pos(r)?,
                road: Option::<u32>::decode(r)?.map(|v| v as u16),
                kingdom: Option::<u32>::decode(r)?.map(|v| v as u16),
            });
        }
        let land = if r.is_empty() { None } else { Some(Land::decode(r)?) };
        let great_delves = if r.is_empty() { false } else { r.bool()? };
        Ok(WorldPlan { seed, radius, kingdoms, settlements, roads, pois, land, great_delves })
    }
}
