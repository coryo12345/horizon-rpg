//! What the world generator places for each part of the plan: the feature an anchor builds and
//! the blocks a road column is paved with. Pure decisions; the adapter does the writing.
use super::build::features::{Feature, FeatureKind};
use super::index::{Anchor, RoadColumn};
use super::plan::{PoiKind, RoadTier, WorldPlan, dist};
use crate::rpg::util::hash::{combine, hash2, hash_str};
use crate::rpg::util::rng::Rng;

/// The feature an anchor builds.
pub fn feature(plan: &WorldPlan, anchor: Anchor) -> Option<Feature> {
    match anchor {
        Anchor::Settlement(id) => {
            let s = plan.settlement(id)?;
            let k = plan.kingdom(s.kingdom)?;
            Some(Feature {
                kind: FeatureKind::Plaza(s.kind),
                seed: combine(plan.seed, hash_str(&format!("settlement/{id}"))),
                banner: k.colors[0],
                texts: vec![s.name.clone(), k.full_name()],
            })
        }
        Anchor::Poi(id) => {
            let p = plan.pois.get(id as usize)?;
            let seed = combine(plan.seed, hash_str(&format!("poi/{id}")));
            let banner = p.kingdom.and_then(|k| plan.kingdom(k)).map_or(0x8E8E86, |k| k.colors[0]);
            let texts = match p.kind {
                PoiKind::Inn => vec![inn_name(&mut Rng::new(seed))],
                PoiKind::Signpost => signpost_texts(plan, p.road, p.pos),
                _ => Vec::new(),
            };
            Some(Feature { kind: FeatureKind::Poi(p.kind), seed, banner, texts })
        }
    }
}

/// "Golden Stag", "Sleeping Goose"...
pub fn inn_name(rng: &mut Rng) -> String {
    const FIRST: [&str; 14] = [
        "Golden", "Prancing", "Sleeping", "Rusty", "Silver", "Drunken", "Laughing", "Wandering", "Crooked", "Jolly",
        "Weary", "Red", "Green", "Howling",
    ];
    const SECOND: [&str; 14] = [
        "Stag", "Pony", "Dragon", "Anchor", "Goose", "Lantern", "Barrel", "Boar", "Crown", "Fox", "Griffin", "Kettle",
        "Wolf", "Owl",
    ];
    format!("{} {}", rng.pick(&FIRST).unwrap_or(&"Golden"), rng.pick(&SECOND).unwrap_or(&"Stag"))
}

/// The names a signpost points to: the two ends of its road, nearest-end first.
fn signpost_texts(plan: &WorldPlan, road: Option<u16>, at: [i32; 2]) -> Vec<String> {
    let Some(road) = road.and_then(|r| plan.roads.get(r as usize)) else { return Vec::new() };
    let mut ends: Vec<_> = road.ends.iter().filter_map(|&e| plan.settlement(e)).collect();
    ends.sort_by(|a, b| dist(a.center, at).total_cmp(&dist(b.center, at)));
    ends.iter().map(|s| s.name.clone()).collect()
}

/// How a road column is paved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paving {
    /// The surface block (replaces the ground's top block).
    pub surface: &'static str,
    /// Over water: a bridge deck instead, and whether this column carries a rail.
    pub deck: &'static str,
    pub rail: Option<&'static str>,
    /// A lamp post beside this column (highways only, now and then).
    pub lamp: bool,
}

/// The paving for a column, varied per position so roads look worn rather than striped.
pub fn paving(col: &RoadColumn) -> Paving {
    let h = hash2(0x80AD, col.x, col.z);
    let roll = (h % 100) as u32;
    let half = (col.tier.width() / 2) as u8;
    let edge = col.offset >= half.max(1);
    let surface = match col.tier {
        RoadTier::Highway => match (edge, roll) {
            (true, r) if r < 60 => "minecraft:cobblestone",
            (true, _) => "minecraft:mossy_cobblestone",
            (false, r) if r < 55 => "minecraft:stone_bricks",
            (false, r) if r < 75 => "minecraft:polished_andesite",
            (false, r) if r < 90 => "minecraft:cracked_stone_bricks",
            (false, _) => "minecraft:andesite",
        },
        RoadTier::Road => match roll {
            r if r < 50 => "minecraft:dirt_path",
            r if r < 72 => "minecraft:coarse_dirt",
            r if r < 90 => "minecraft:cobblestone",
            _ => "minecraft:gravel",
        },
        RoadTier::Trail => match roll {
            r if r < 75 => "minecraft:dirt_path",
            _ => "minecraft:coarse_dirt",
        },
    };
    let deck = if col.tier == RoadTier::Highway { "minecraft:stone_brick_slab[type=top]" } else { "minecraft:spruce_slab[type=top]" };
    let rail = edge.then_some(if col.tier == RoadTier::Highway { "minecraft:stone_brick_wall" } else { "minecraft:spruce_fence" });
    let lamp = col.tier == RoadTier::Highway && edge && (h >> 20) % 23 == 0;
    Paving { surface, deck, rail, lamp }
}

/// Every block id the paving may use (without properties).
pub fn paving_block_ids() -> Vec<&'static str> {
    vec![
        "minecraft:cobblestone",
        "minecraft:mossy_cobblestone",
        "minecraft:stone_bricks",
        "minecraft:polished_andesite",
        "minecraft:cracked_stone_bricks",
        "minecraft:andesite",
        "minecraft:dirt_path",
        "minecraft:coarse_dirt",
        "minecraft:gravel",
        "minecraft:stone_brick_slab",
        "minecraft:spruce_slab",
        "minecraft:stone_brick_wall",
        "minecraft:spruce_fence",
        "minecraft:lantern",
        "minecraft:air",
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::index::PlanIndex;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn features_for_every_anchor() {
        let plan = plan(3, &mut FakeTerrain { seed: 3 }, &PlanConfig::default());
        for s in &plan.settlements {
            let f = feature(&plan, Anchor::Settlement(s.id)).unwrap();
            assert_eq!(f.texts[0], s.name);
        }
        for p in &plan.pois {
            let f = feature(&plan, Anchor::Poi(p.id)).unwrap();
            if p.kind == PoiKind::Inn {
                assert!(!f.texts[0].is_empty());
            }
        }
        let _ = PlanIndex::build(&plan);
    }

    #[test]
    fn paving_varies_and_edges_rail() {
        let centre = RoadColumn { x: 0, z: 0, tier: RoadTier::Highway, offset: 0 };
        let edge = RoadColumn { x: 0, z: 2, tier: RoadTier::Highway, offset: 2 };
        assert!(paving(&centre).rail.is_none());
        assert!(paving(&edge).rail.is_some());
        let kinds: std::collections::HashSet<_> =
            (0..200).map(|x| paving(&RoadColumn { x, z: 7, tier: RoadTier::Road, offset: 0 }).surface).collect();
        assert!(kinds.len() >= 3);
        for x in 0..50 {
            let p = paving(&RoadColumn { x, z: 1, tier: RoadTier::Trail, offset: 1 });
            assert!(paving_block_ids().contains(&p.surface.split('[').next().unwrap()));
        }
    }
}
