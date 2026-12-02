//! The world plan in the world: one structure type, `rpg:realm`, asked about every overworld
//! chunk (a structure set with spacing 1). The first ask plans the world from the seed and the
//! generator's terrain; each chunk then gets the road columns and features anchored in it.
//!
//! Worldgen runs on worker threads with no `Host`: everything here is `Send + Sync`,
//! deterministic, and keeps no mutable state but the per-seed plan cache.
use super::attachments::{REALM, StoredPlan};
use super::log::rpg_warn;
use crate::rpg::util::blockstate::ParsedState;
use crate::rpg::world::build::buildings::BuildingSpec;
use crate::rpg::world::build::features::{self, Feature, FeatureKind};
use crate::rpg::world::index::{Anchor, PlanIndex, RoadColumn, chunk_of};
use crate::rpg::world::placement;
use crate::rpg::world::plan::{PoiKind, RoadTier, SettlementKind, WorldPlan};
use crate::rpg::world::planner::{self, PlanConfig};
use crate::rpg::world::terrain::TerrainSampler;
use mod_api::{
    Holder, LevelRef, ServerHost, BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceBeardifier, PieceContext, Registrar, StateConstraint, StructureError, StructurePiece, StructureType, Tag,
    TerrainAdjustment,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// A planned world and its chunk index.
pub struct Realm {
    pub plan: WorldPlan,
    pub index: PlanIndex,
    atlas: std::sync::OnceLock<crate::rpg::world::atlas::Atlas>,
    saga: std::sync::OnceLock<Option<crate::rpg::story::Saga>>,
}

impl Realm {
    pub fn new(plan: WorldPlan, index: PlanIndex) -> Self {
        Realm { plan, index, atlas: std::sync::OnceLock::new(), saga: std::sync::OnceLock::new() }
    }

    /// The world's main story (composed once).
    pub fn saga(&self) -> Option<&crate::rpg::story::Saga> {
        self.saga.get_or_init(|| crate::rpg::story::Saga::of(&self.plan, &self.index)).as_ref()
    }

    /// The realm in brief, for players' maps (built once).
    pub fn atlas(&self) -> &crate::rpg::world::atlas::Atlas {
        self.atlas.get_or_init(|| crate::rpg::world::atlas::Atlas::of(&self.plan))
    }
}

/// Plans by seed. Usually one entry; single player can open several worlds in one process.
static PLANS: Mutex<Vec<(i64, Arc<Realm>)>> = Mutex::new(Vec::new());

/// Block keys for every block the generators use, resolved at startup.
static BLOCKS: OnceLock<HashMap<&'static str, BlockKey>> = OnceLock::new();

pub fn register(r: &mut dyn Registrar) {
    let mut keys = HashMap::new();
    for id in features::block_ids().into_iter().chain(placement::paving_block_ids()) {
        keys.insert(id, r.block_key(id));
    }
    let _ = BLOCKS.set(keys);
    r.register_structure_type("realm", RealmType);
}

/// The plan for a seed, if it has been made in this process.
pub fn realm_for(seed: i64) -> Option<Arc<Realm>> {
    PLANS.lock().ok()?.iter().find(|(s, _)| *s == seed).map(|(_, r)| r.clone())
}

/// Seeds whose plan is known to be in the level's saved data (or was just read from it).
static SYNCED: Mutex<Vec<i64>> = Mutex::new(Vec::new());

fn insert_realm(seed: i64, plan: WorldPlan) -> Arc<Realm> {
    let mut plans = PLANS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((_, r)) = plans.iter().find(|(s, _)| *s == seed) {
        return r.clone();
    }
    let index = PlanIndex::build(&plan);
    let realm = Arc::new(Realm::new(plan, index));
    plans.push((seed, realm.clone()));
    realm
}

/// Keeps the plan and the overworld's saved copy in step (call with the overworld in place):
/// saves a freshly planned world, or loads the saved plan after a restart. Cheap once done.
pub fn sync_saved_plan(host: &mut dyn ServerHost, level: LevelRef) {
    if level.dimension().id(host).as_deref() != Some("minecraft:overworld") {
        return;
    }
    let Some(seed) = level.seed(host) else { return };
    if SYNCED.lock().map_or(true, |s| s.contains(&seed)) {
        return;
    }
    let planned = realm_for(seed);
    let saved = match REALM.get_existing(host, Holder::Level) {
        Ok(saved) => saved.and_then(|s| s.0),
        Err(e) => {
            rpg_warn!("could not read the saved realm: {e:?}");
            None
        }
    };
    match (planned, saved) {
        (Some(realm), None) => {
            if let Err(e) = REALM.set(host, Holder::Level, StoredPlan(Some(realm.plan.clone()))) {
                rpg_warn!("could not save the realm: {e:?}");
                return;
            }
        }
        (None, Some(plan)) => {
            insert_realm(seed, plan);
        }
        // Planned afresh before the saved plan was read: the saved one decides what the world
        // has (an older world has no Great Delves, and its delves must match what was built).
        (Some(realm), Some(plan))
            if realm.plan.great_delves != plan.great_delves || realm.plan.citadel().is_some() != plan.citadel().is_some() =>
        {
            if let Ok(mut plans) = PLANS.lock() {
                plans.retain(|(s, _)| *s != seed);
            }
            insert_realm(seed, plan);
        }
        (Some(_), Some(_)) => {}
        // Not planned yet (no new terrain since the world was made): try again later.
        (None, None) => return,
    }
    if let Ok(mut s) = SYNCED.lock() {
        s.push(seed);
    }
}

/// Terrain queries through the generator: deterministic for the seed, valid anywhere.
struct GenTerrain<'a> {
    ctx: &'a mut dyn GenerationContext,
}

impl TerrainSampler for GenTerrain<'_> {
    fn surface(&mut self, x: i32, z: i32) -> i32 {
        self.ctx.base_height(x, z, HeightmapType::WorldSurfaceWg)
    }
    fn is_water(&mut self, x: i32, z: i32) -> bool {
        // The water surface stands above the sea floor where there's water.
        self.ctx.base_height(x, z, HeightmapType::WorldSurfaceWg) > self.ctx.base_height(x, z, HeightmapType::OceanFloorWg)
    }
    fn sea_level(&self) -> i32 {
        self.ctx.sea_level()
    }
}

/// The realm for this generation context's world, planning it on first use.
fn realm(ctx: &mut dyn GenerationContext) -> Option<Arc<Realm>> {
    let seed = ctx.seed();
    let mut plans = PLANS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((_, r)) = plans.iter().find(|(s, _)| *s == seed) {
        return Some(r.clone());
    }
    // Plan while holding the lock: other workers wait once, rather than all planning.
    let started = std::time::Instant::now();
    let plan = planner::plan(seed as u64, &mut GenTerrain { ctx }, &PlanConfig::default());
    let index = PlanIndex::build(&plan);
    eprintln!(
        "[rpg] planned the realm in {:?}: {} kingdoms, {} settlements, {} roads, {} places",
        started.elapsed(),
        plan.kingdoms.len(),
        plan.settlements.len(),
        plan.roads.len(),
        plan.pois.len()
    );
    let realm = Arc::new(Realm::new(plan, index));
    plans.push((seed, realm.clone()));
    Some(realm)
}

struct RealmType;

impl StructureType for RealmType {
    fn find_generation_point(&self, ctx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        // The overworld only (other dimensions have other shapes and no plan).
        if ctx.min_y() != -64 || ctx.sea_level() != 63 {
            return None;
        }
        let chunk = ctx.chunk();
        let reach = PlanConfig::default().radius + 160;
        if (chunk.x * 16).abs() > reach || (chunk.z * 16).abs() > reach {
            return None;
        }
        let realm = realm(ctx)?;
        let key = [chunk.x, chunk.z];
        let mut pieces: Vec<Arc<dyn StructurePiece>> = Vec::new();
        let roads = realm.index.roads_in(key);
        if !roads.is_empty() {
            pieces.push(Arc::new(RoadPiece::new(key, roads.to_vec(), ctx.min_y(), ctx.max_y())));
        }
        let walls = realm.index.walls_in(key);
        if !walls.is_empty() {
            pieces.push(Arc::new(WallPiece { chunk: key, columns: walls.to_vec(), min_y: ctx.min_y(), max_y: ctx.max_y(), states: States::default() }));
        }
        for &anchor in realm.index.anchors_in(key) {
            let Some(feature) = placement::feature(&realm.plan, &realm.index, anchor) else { continue };
            let at = match anchor {
                Anchor::Settlement(id) => realm.plan.settlement(id).map(|s| s.center),
                Anchor::Poi(id) => realm.plan.pois.get(id as usize).map(|p| p.pos),
                Anchor::Building(sid, pid) => realm.index.layout(sid).and_then(|l| l.plots.get(pid as usize)).map(|p| p.center),
            };
            let Some(at) = at else { continue };
            let [x, z] = if let FeatureKind::Building(spec) = feature.kind {
                // Buildings stay on their plot, and aren't built in water.
                let [ex, ez] = spec.half_extents();
                let wet = [[0, 0], [-ex, -ez], [ex, -ez], [-ex, ez], [ex, ez]]
                    .iter()
                    .any(|d| is_water(ctx, at[0] + d[0], at[1] + d[1]));
                if wet {
                    continue;
                }
                at
            } else {
                // The plan's grid is coarse: if the exact spot is water, use the nearest dry ground.
                let Some(p) = dry_ground(ctx, at, 16) else { continue };
                p
            };
            // The floor replaces the ground's top block.
            let y = ctx.base_height(x, z, HeightmapType::WorldSurfaceWg) - 1;
            if let Some(piece) = FeaturePiece::new(feature, [x, y, z]) {
                pieces.push(Arc::new(piece));
            }
        }
        if pieces.is_empty() {
            return None;
        }
        let position = [chunk.x * 16 + 8, ctx.sea_level(), chunk.z * 16 + 8];
        Some(FoundStructure { position, pieces })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        match get_int(tag, "k")? {
            0 => Ok(Arc::new(RoadPiece::load(tag)?)),
            1 => Ok(Arc::new(FeaturePiece::load(tag)?)),
            2 => Ok(Arc::new(WallPiece::load(tag)?)),
            other => Err(StructureError(format!("unknown realm piece kind {other}"))),
        }
    }
}

fn is_water(ctx: &mut dyn GenerationContext, x: i32, z: i32) -> bool {
    ctx.base_height(x, z, HeightmapType::WorldSurfaceWg) > ctx.base_height(x, z, HeightmapType::OceanFloorWg)
}

/// The nearest column within `reach` blocks whose surface isn't water, searching outwards.
fn dry_ground(ctx: &mut dyn GenerationContext, at: [i32; 2], reach: i32) -> Option<[i32; 2]> {
    let mut is_dry = |x: i32, z: i32| !is_water(ctx, x, z);
    if is_dry(at[0], at[1]) {
        return Some(at);
    }
    for r in (4..=reach).step_by(4) {
        for i in 0..8 {
            let a = i as f64 * std::f64::consts::FRAC_PI_4;
            let p = [at[0] + (a.cos() * r as f64) as i32, at[1] + (a.sin() * r as f64) as i32];
            if is_dry(p[0], p[1]) {
                return Some(p);
            }
        }
    }
    None
}

// ---- block resolution ----

/// Resolves block-state strings to states, caching per piece (a piece uses a few dozen).
#[derive(Default)]
struct States {
    cache: Mutex<HashMap<&'static str, Option<BlockState>>>,
}

impl States {
    fn get(&self, meta: &dyn BlockMetadata, s: &'static str) -> Option<BlockState> {
        let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(found) = cache.get(s) {
            return *found;
        }
        let parsed = ParsedState::parse(s);
        let key = BLOCKS.get().and_then(|b| b.get(parsed.block)).copied();
        let state = key.and_then(|key| {
            let props: Vec<StateConstraint> = s
                .split_once('[')
                .map(|(_, rest)| rest.trim_end_matches(']'))
                .into_iter()
                .flat_map(|p| p.split(','))
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| StateConstraint::new(k, v))
                .collect();
            BlockState::of(meta, key, &props).ok()
        });
        if state.is_none() {
            rpg_warn!("unknown block state {s}");
        }
        cache.insert(s, state);
        state
    }
}

impl States {
    /// Resolves every string up front, so writing needn't hold the metadata borrow.
    fn resolve_all(&self, ctx: &dyn PieceContext, strings: impl IntoIterator<Item = &'static str>) -> HashMap<&'static str, BlockState> {
        let meta = ctx.metadata();
        strings.into_iter().filter_map(|s| self.get(meta, s).map(|st| (s, st))).collect()
    }
}

impl std::fmt::Debug for States {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("States")
    }
}

// ---- roads ----

#[derive(Debug)]
struct RoadPiece {
    chunk: [i32; 2],
    columns: Vec<RoadColumn>,
    min_y: i32,
    max_y: i32,
    states: States,
}

impl RoadPiece {
    fn new(chunk: [i32; 2], columns: Vec<RoadColumn>, min_y: i32, max_y: i32) -> Self {
        Self { chunk, columns, min_y, max_y, states: States::default() }
    }

    fn load(tag: &Compound) -> Result<Self, StructureError> {
        let chunk = [get_int(tag, "cx")?, get_int(tag, "cz")?];
        let packed = get_ints(tag, "cols")?;
        let columns = packed
            .chunks_exact(3)
            .map(|c| RoadColumn {
                x: chunk[0] * 16 + (c[0] & 15),
                z: chunk[1] * 16 + (c[0] >> 4 & 15),
                tier: match c[1] {
                    0 => RoadTier::Highway,
                    1 => RoadTier::Road,
                    _ => RoadTier::Trail,
                },
                offset: c[2] as u8,
            })
            .collect();
        Ok(Self::new(chunk, columns, get_int(tag, "y0")?, get_int(tag, "y1")?))
    }
}

impl StructurePiece for RoadPiece {
    fn bounding_box(&self) -> BoundingBox {
        let (x, z) = (self.chunk[0] * 16, self.chunk[1] * 16);
        BoundingBox::new([x, self.min_y, z], [x + 15, self.max_y, z + 15])
    }

    fn post_process(&self, ctx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let mut wanted: Vec<&'static str> = vec!["minecraft:air", "minecraft:spruce_fence", "minecraft:lantern[hanging=false]"];
        for col in &self.columns {
            let p = placement::paving(col);
            wanted.extend([p.surface, p.deck]);
            wanted.extend(p.rail);
        }
        let states = self.states.resolve_all(&*ctx, wanted);
        let state = |s: &'static str| states.get(s).copied();
        let air = state("minecraft:air");
        let water = BLOCKS.get().and_then(|b| b.get("minecraft:water")).map(|k| ctx.state(*k));
        for col in &self.columns {
            let Some(top) = ctx.height(HeightmapType::WorldSurfaceWg, col.x, col.z) else { continue };
            let ground = top - 1;
            let paving = placement::paving(col);
            let below = ctx.block([col.x, ground, col.z]);
            let is_water = below.is_some() && below == water;
            if is_water {
                // A bridge: the deck one above the water, rails at the edges.
                if let Some(deck) = state(paving.deck) {
                    ctx.set_block([col.x, ground + 1, col.z], deck);
                }
                if let Some(rail) = paving.rail.and_then(state) {
                    ctx.set_block([col.x, ground + 2, col.z], rail);
                }
                continue;
            }
            if let Some(surface) = state(paving.surface) {
                ctx.set_block([col.x, ground, col.z], surface);
            }
            // Clear plants standing on the road.
            if let Some(air) = air {
                for y in [top, top + 1] {
                    if let Some(b) = ctx.block([col.x, y, col.z])
                        && !ctx.is_air(b)
                        && !ctx.solid_render(b)
                    {
                        ctx.set_block([col.x, y, col.z], air);
                    }
                }
            }
            if paving.lamp {
                for y in 1..=3 {
                    if let Some(post) = state("minecraft:spruce_fence") {
                        ctx.set_block([col.x, ground + y, col.z], post);
                    }
                }
                if let Some(lamp) = state("minecraft:lantern[hanging=false]") {
                    ctx.set_block([col.x, ground + 4, col.z], lamp);
                }
            }
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("k".into(), Tag::Int(0));
        tag.insert("cx".into(), Tag::Int(self.chunk[0]));
        tag.insert("cz".into(), Tag::Int(self.chunk[1]));
        tag.insert("y0".into(), Tag::Int(self.min_y));
        tag.insert("y1".into(), Tag::Int(self.max_y));
        let packed: Vec<i32> = self
            .columns
            .iter()
            .flat_map(|c| [(c.x & 15) | ((c.z & 15) << 4), c.tier as i32, c.offset as i32])
            .collect();
        tag.insert("cols".into(), Tag::IntArray(packed));
    }
}

// ---- features ----

#[derive(Debug)]
struct FeaturePiece {
    feature: Feature,
    origin: [i32; 3],
    /// The built blocks, rebuilt from `feature` when loaded.
    build: crate::rpg::world::build::Build,
    bounds: BoundingBox,
    states: States,
}

impl FeaturePiece {
    fn new(feature: Feature, origin: [i32; 3]) -> Option<Self> {
        let mut build = match feature.kind {
            FeatureKind::Poi(PoiKind::Dungeon) => {
                let big = feature.texts.get(1).is_some_and(|t| t == "great");
                crate::rpg::world::build::dungeon::build(feature.seed, big, origin[1], feature.texts.first().map_or("", |s| s.as_str()))
            }
            _ => features::build(&feature),
        };
        build.translate(origin);
        let (lo, hi) = build.bounds()?;
        Some(Self { feature, origin, build, bounds: BoundingBox::new(lo, hi), states: States::default() })
    }

    fn load(tag: &Compound) -> Result<Self, StructureError> {
        let kind = if let Ok(spec) = get_ints(tag, "b") {
            FeatureKind::Building(BuildingSpec::from_ints(&spec).ok_or_else(|| StructureError("bad building spec".into()))?)
        } else {
            let kind_tag = get_int(tag, "f")?;
            features::all_kinds()
                .get(kind_tag as usize)
                .copied()
                .ok_or_else(|| StructureError(format!("unknown feature {kind_tag}")))?
        };
        let seed = get_long(tag, "seed")? as u64;
        let banner = get_int(tag, "banner")? as u32;
        let texts = match tag.get(&"texts".into()) {
            Some(Tag::List(list)) => list
                .iter()
                .filter_map(|t| match t {
                    Tag::String(s) => s.to_string().ok(),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let origin = [get_int(tag, "x")?, get_int(tag, "y")?, get_int(tag, "z")?];
        Self::new(Feature { kind, seed, banner, texts }, origin).ok_or_else(|| StructureError("empty feature".into()))
    }
}

impl StructurePiece for FeaturePiece {
    fn bounding_box(&self) -> BoundingBox {
        self.bounds
    }

    fn beardifier(&self) -> Option<PieceBeardifier> {
        // Settle the ground under the footprint to the floor's level.
        let mut ground = self.bounds;
        ground.min[1] = self.origin[1];
        ground.max[1] = self.origin[1];
        if self.feature.kind == FeatureKind::Poi(PoiKind::Dungeon) {
            // Only the gatehouse sits on the ground; the rest is deep below.
            let [x, y, z] = self.origin;
            ground = BoundingBox::new([x - 3, y, z - 2], [x + 3, y, z + 4]);
        }
        let adjust = match self.feature.kind {
            FeatureKind::Plaza(SettlementKind::Hamlet) | FeatureKind::Poi(PoiKind::Signpost | PoiKind::Waystone) => {
                TerrainAdjustment::None
            }
            _ => TerrainAdjustment::BeardThin,
        };
        Some(PieceBeardifier::new(ground, adjust, 0))
    }

    fn post_process(&self, ctx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let area = ctx.chunk_box();
        let states = self.states.resolve_all(&*ctx, self.build.blocks.iter().map(|(_, b)| *b));
        for (pos, block) in &self.build.blocks {
            if !area.is_inside(*pos) {
                continue;
            }
            if let Some(state) = states.get(block) {
                ctx.set_block(*pos, *state);
            }
        }
        for sign in &self.build.signs {
            if area.is_inside(sign.pos) {
                ctx.block_entity(sign.pos, sign_nbt(&sign.lines));
            }
        }
        for chest in &self.build.chests {
            if area.is_inside(chest.pos) {
                let nbt: Compound = [
                    ("id".into(), Tag::String(chest.block_entity.into())),
                    ("LootTable".into(), Tag::String(chest.loot_table.into())),
                    ("LootTableSeed".into(), Tag::Long(self.feature.seed as i64 ^ chest.pos[0] as i64)),
                ]
                .into();
                ctx.block_entity(chest.pos, nbt);
            }
        }
        for spawn in &self.build.spawns {
            let block = [spawn.pos[0].floor() as i32, spawn.pos[1] as i32, spawn.pos[2].floor() as i32];
            if area.is_inside(block) {
                let pos = Tag::List(spawn.pos.iter().map(|v| Tag::Double(v.to_bits())).collect());
                let mut nbt: Compound = [
                    ("id".into(), Tag::String(spawn.kind.into())),
                    ("Pos".into(), pos),
                    ("PersistenceRequired".into(), Tag::Byte(1)),
                    ("horizon:finalize".into(), Tag::Byte(1)),
                ]
                .into();
                if spawn.elite {
                    for (k, v) in super::delves::elite_nbt(spawn.kind).iter() {
                        nbt.insert(k.clone(), v.clone());
                    }
                }
                ctx.entity(nbt);
            }
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("k".into(), Tag::Int(1));
        if let FeatureKind::Building(spec) = self.feature.kind {
            tag.insert("b".into(), Tag::IntArray(spec.to_ints()));
        } else {
            let kind = features::all_kinds().iter().position(|k| *k == self.feature.kind).unwrap_or(0);
            tag.insert("f".into(), Tag::Int(kind as i32));
        }
        tag.insert("seed".into(), Tag::Long(self.feature.seed as i64));
        tag.insert("banner".into(), Tag::Int(self.feature.banner as i32));
        tag.insert("texts".into(), Tag::List(self.feature.texts.iter().map(|t| Tag::String(t.as_str().into())).collect()));
        tag.insert("x".into(), Tag::Int(self.origin[0]));
        tag.insert("y".into(), Tag::Int(self.origin[1]));
        tag.insert("z".into(), Tag::Int(self.origin[2]));
    }
}

/// A sign's block entity: the same text on both faces.
fn sign_nbt(lines: &[String]) -> Compound {
    let messages = || {
        Tag::List((0..4).map(|i| Tag::String(lines.get(i).map(String::as_str).unwrap_or("").into())).collect())
    };
    let face = || Tag::Compound([("messages".into(), messages())].into());
    [
        ("id".into(), Tag::String("minecraft:sign".into())),
        ("front_text".into(), face()),
        ("back_text".into(), face()),
    ]
    .into()
}

fn get_int(tag: &Compound, key: &str) -> Result<i32, StructureError> {
    match tag.get(&key.into()) {
        Some(Tag::Int(v)) => Ok(*v),
        _ => Err(StructureError(format!("missing {key}"))),
    }
}

fn get_long(tag: &Compound, key: &str) -> Result<i64, StructureError> {
    match tag.get(&key.into()) {
        Some(Tag::Long(v)) => Ok(*v),
        _ => Err(StructureError(format!("missing {key}"))),
    }
}

fn get_ints(tag: &Compound, key: &str) -> Result<Vec<i32>, StructureError> {
    match tag.get(&key.into()) {
        Some(Tag::IntArray(v)) => Ok(v.clone()),
        _ => Err(StructureError(format!("missing {key}"))),
    }
}

/// Where a block position's chunk is (for callers outside worldgen).
pub fn chunk_key(x: i32, z: i32) -> [i32; 2] {
    chunk_of(x, z)
}

// ---- clearing trees off roads ----

/// New chunks with road or street columns, waiting for their trees to be cleared. Vegetation
/// generates after structures, so trees can grow on roads; this takes them off again.
static NEW_CHUNKS: Mutex<Vec<[i32; 2]>> = Mutex::new(Vec::new());

/// A chunk generated: remember it if the realm paves anything in it.
pub fn on_chunk_load(event: &mod_api::ChunkLoadEvent<'_>) {
    if event.new && event.dimension == "minecraft:overworld" {
        NEW_CHUNKS.lock().unwrap_or_else(|p| p.into_inner()).push(event.chunk);
    }
}

fn is_tree(s: &str) -> bool {
    s.contains("_log[") || s.contains("_leaves[") || s.contains("vine") || s.starts_with("minecraft:bee_nest") || s.contains("_wood[")
}

/// The columns of a chunk to clear of trees: its roads, and inside settlements everything but
/// the buildings.
fn clearing_columns(realm: &Realm, chunk: [i32; 2]) -> Vec<(i32, i32)> {
    let mut cols: Vec<(i32, i32)> = realm.index.roads_in(chunk).iter().map(|c| (c.x, c.z)).collect();
    let (x0, z0) = (chunk[0] * 16, chunk[1] * 16);
    for s in &realm.plan.settlements {
        let reach = s.radius as f64 + 4.0;
        let nearest = [s.center[0].clamp(x0, x0 + 15), s.center[1].clamp(z0, z0 + 15)];
        if crate::rpg::world::plan::dist(nearest, s.center) > reach {
            continue;
        }
        let Some(layout) = realm.index.layout(s.id) else { continue };
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                if crate::rpg::world::plan::dist([x, z], s.center) > reach {
                    continue;
                }
                let in_building = layout.plots.iter().any(|p| {
                    let [ex, ez] = p.spec.half_extents();
                    (x - p.center[0]).abs() <= ex + 1 && (z - p.center[1]).abs() <= ez + 1
                });
                if !in_building {
                    cols.push((x, z));
                }
            }
        }
    }
    cols.sort_unstable();
    cols.dedup();
    cols
}

/// Each overworld tick: clear the trees off a few new chunks' roads and settlements.
pub fn clear_road_trees(host: &mut dyn mod_api::ServerHost, level: mod_api::LevelRef) {
    let Some(realm) = level.seed(host).and_then(realm_for) else { return };
    let Some(air) = host.block_state_id("minecraft:air") else { return };
    // About a chunk's worth of columns per tick, so a town's chunks don't stall the server.
    let mut budget = 300usize;
    while budget > 0 {
        let Some(chunk) = NEW_CHUNKS.lock().unwrap_or_else(|p| p.into_inner()).pop() else { return };
        let columns = clearing_columns(&realm, chunk);
        budget = budget.saturating_sub(columns.len().max(16));
        if columns.is_empty() {
            continue;
        }
        let tops = host.surface_heights("minecraft:overworld", &columns, mod_api::Heightmap::MotionBlocking).unwrap_or_default();
        for ((x, z), top) in columns.iter().zip(tops) {
            let Some(top) = top else { continue };
            // From the top down, while it's tree: logs, leaves, vines.
            for y in (top - 24..top).rev() {
                let s = level.block_state(host, [*x, y, *z]).and_then(|st| host.block_state_string(st)).unwrap_or_default();
                if s == "minecraft:air" {
                    continue;
                }
                if !is_tree(&s) {
                    break;
                }
                let _ = level.set_block(host, [*x, y, *z], air, mod_api::BlockUpdateFlags::CLIENTS);
            }
        }
    }
}

// ---- settlement walls ----

/// One chunk's share of a settlement wall, built on the ground as it is (like roads).
#[derive(Debug)]
struct WallPiece {
    chunk: [i32; 2],
    columns: Vec<crate::rpg::world::settlement::WallColumn>,
    min_y: i32,
    max_y: i32,
    states: States,
}

impl WallPiece {
    fn load(tag: &Compound) -> Result<Self, StructureError> {
        use crate::rpg::world::settlement::{WallColumn, WallPart};
        let chunk = [get_int(tag, "cx")?, get_int(tag, "cz")?];
        let columns = get_ints(tag, "cols")?
            .chunks_exact(2)
            .map(|c| WallColumn {
                x: chunk[0] * 16 + (c[0] & 15),
                z: chunk[1] * 16 + (c[0] >> 4 & 15),
                part: match c[1] {
                    1 => WallPart::Tower,
                    2 => WallPart::Arch,
                    _ => WallPart::Wall,
                },
            })
            .collect();
        Ok(Self { chunk, columns, min_y: get_int(tag, "y0")?, max_y: get_int(tag, "y1")?, states: States::default() })
    }
}

const WALL_STONE: [&str; 3] = ["minecraft:stone_bricks", "minecraft:mossy_stone_bricks", "minecraft:cracked_stone_bricks"];

impl StructurePiece for WallPiece {
    fn bounding_box(&self) -> BoundingBox {
        let (x, z) = (self.chunk[0] * 16, self.chunk[1] * 16);
        BoundingBox::new([x, self.min_y, z], [x + 15, self.max_y, z + 15])
    }

    fn post_process(&self, ctx: &mut dyn PieceContext) -> Result<(), StructureError> {
        use crate::rpg::world::settlement::WallPart;
        let wanted = WALL_STONE.iter().copied().chain(["minecraft:air", "minecraft:chiseled_stone_bricks", "minecraft:lantern[hanging=false]"]);
        let states = self.states.resolve_all(&*ctx, wanted);
        let state = |s: &'static str| states.get(s).copied();
        let air = state("minecraft:air");
        for col in &self.columns {
            let Some(top) = ctx.height(HeightmapType::WorldSurfaceWg, col.x, col.z) else { continue };
            let ground = top - 1;
            let h = (col.x.wrapping_mul(73_856_093) ^ col.z.wrapping_mul(19_349_663)).unsigned_abs();
            let stone = state(WALL_STONE[if h % 7 == 0 { 1 } else if h % 11 == 0 { 2 } else { 0 }]);
            let merlon = (col.x + col.z).rem_euclid(2) == 0;
            let (height, open) = match col.part {
                WallPart::Wall => (5, 0),
                WallPart::Tower => (8, 0),
                WallPart::Arch => (6, 4),
            };
            for y in 0..=height {
                let p = [col.x, ground + y, col.z];
                if y >= 1 && y <= open {
                    if let Some(a) = air {
                        ctx.set_block(p, a);
                    }
                } else if let Some(s) = if col.part == WallPart::Arch && y == open + 1 { state("minecraft:chiseled_stone_bricks") } else { stone } {
                    ctx.set_block(p, s);
                }
            }
            // Battlements: every other block along the top.
            if merlon && let Some(s) = stone {
                ctx.set_block([col.x, ground + height + 1, col.z], s);
            }
            // Clear anything standing in an opening above it (trees, grass).
            if col.part != WallPart::Arch
                && let Some(a) = air
            {
                for y in height + 2..height + 4 {
                    if let Some(b) = ctx.block([col.x, ground + y, col.z])
                        && !ctx.is_air(b)
                        && !ctx.solid_render(b)
                    {
                        ctx.set_block([col.x, ground + y, col.z], a);
                    }
                }
            }
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        use crate::rpg::world::settlement::WallPart;
        tag.insert("k".into(), Tag::Int(2));
        tag.insert("cx".into(), Tag::Int(self.chunk[0]));
        tag.insert("cz".into(), Tag::Int(self.chunk[1]));
        tag.insert("y0".into(), Tag::Int(self.min_y));
        tag.insert("y1".into(), Tag::Int(self.max_y));
        let packed: Vec<i32> = self
            .columns
            .iter()
            .flat_map(|c| {
                let part = match c.part {
                    WallPart::Wall => 0,
                    WallPart::Tower => 1,
                    WallPart::Arch => 2,
                };
                [(c.x & 15) | ((c.z & 15) << 4), part]
            })
            .collect();
        tag.insert("cols".into(), Tag::IntArray(packed));
    }
}
