//! Generators for the plan's places: settlement plazas and every roadside place. Each is a pure
//! function of a [`Feature`]: same feature, same blocks.
use super::buildings::{self, BuildingSpec};
use super::{Build, nearest_dye, wool};
use crate::rpg::util::rng::Rng;
use crate::rpg::world::plan::{PoiKind, SettlementKind};

/// What to build, with everything it needs. Small and saveable.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub kind: FeatureKind,
    pub seed: u64,
    /// The owning kingdom's banner colour (0xRRGGBB).
    pub banner: u32,
    /// Names for signs: the place itself, or a signpost's destinations.
    pub texts: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureKind {
    Plaza(SettlementKind),
    Poi(PoiKind),
    /// A composed building on a settlement plot.
    Building(BuildingSpec),
}

/// Builds a feature around the origin.
pub fn build(f: &Feature) -> Build {
    let mut rng = Rng::new(f.seed);
    let mut b = Build::default();
    let text = |i: usize| f.texts.get(i).map(String::as_str).unwrap_or("");
    match f.kind {
        FeatureKind::Plaza(kind) => plaza(&mut b, &mut rng, kind, f.banner, text(0), text(1)),
        FeatureKind::Building(spec) => return buildings::compose(&spec, f.seed, &f.texts),
        FeatureKind::Poi(kind) => match kind {
            PoiKind::Waystone => waystone(&mut b, &mut rng),
            PoiKind::Signpost => signpost(&mut b, &f.texts),
            PoiKind::Well => well(&mut b),
            PoiKind::Inn => inn(&mut b, &mut rng, text(0)),
            PoiKind::Watchtower => watchtower(&mut b, &mut rng, f.banner),
            PoiKind::BanditCamp => camp(&mut b, &mut rng, true),
            PoiKind::MerchantCamp => camp(&mut b, &mut rng, false),
            PoiKind::Shrine => shrine(&mut b, &mut rng),
            PoiKind::Ruin => ruin(&mut b, &mut rng),
            PoiKind::Farmstead => farmstead(&mut b, &mut rng),
            // Previews only: worldgen builds delves knowing the surface height.
            PoiKind::Citadel => return super::citadel::build(f.seed),
            PoiKind::Dungeon => return super::dungeon::build(f.seed, f.texts.get(1).is_some_and(|t| t == "great"), super::dungeon::FLOOR_Y + 60, text(0)),
        },
    }
    b
}

const AIR: &str = "minecraft:air";

/// A lamp post: fence posts with a lantern on top.
fn lamp_post(b: &mut Build, x: i32, z: i32, height: i32) {
    b.set([x, 0, z], "minecraft:stone_bricks");
    for y in 1..=height {
        b.set([x, y, z], "minecraft:spruce_fence");
    }
    b.set([x, height + 1, z], "minecraft:lantern[hanging=false]");
}

/// A flag on a pole in the kingdom's colour.
fn flag(b: &mut Build, x: i32, z: i32, height: i32, banner: u32) {
    for y in 1..=height {
        b.set([x, y, z], "minecraft:spruce_fence");
    }
    let cloth = wool(nearest_dye(banner));
    for y in (height - 2)..=height {
        b.set([x + 1, y, z], cloth);
        b.set([x + 2, y, z], cloth);
    }
}

fn plaza(b: &mut Build, rng: &mut Rng, kind: SettlementKind, banner: u32, name: &str, realm: &str) {
    let r = crate::rpg::world::settlement::plaza_radius(kind);
    let paving: &[&str] = match kind {
        SettlementKind::Capital => &["minecraft:stone_bricks", "minecraft:stone_bricks", "minecraft:polished_andesite", "minecraft:cracked_stone_bricks"],
        SettlementKind::Town => &["minecraft:stone_bricks", "minecraft:cobblestone", "minecraft:polished_andesite"],
        _ => &["minecraft:cobblestone", "minecraft:gravel", "minecraft:dirt_path", "minecraft:mossy_cobblestone"],
    };
    let ri = r.ceil() as i32;
    for dz in -ri..=ri {
        for dx in -ri..=ri {
            if ((dx * dx + dz * dz) as f64) <= r * r + 0.5 {
                b.set([dx, 0, dz], *rng.pick(paving).unwrap_or(&"minecraft:cobblestone"));
                // Clear the space above (grass, flowers, the odd tree trunk).
                for y in 1..=4 {
                    b.set([dx, y, dz], AIR);
                }
            }
        }
    }
    match kind {
        SettlementKind::Capital | SettlementKind::Town => {
            // A fountain: a ring of stone bricks with water and a spout.
            let fr: i32 = if kind == SettlementKind::Capital { 3 } else { 2 };
            for dz in -fr..=fr {
                for dx in -fr..=fr {
                    let edge = dx.abs() == fr || dz.abs() == fr;
                    if edge {
                        b.set([dx, 1, dz], "minecraft:stone_brick_slab[type=bottom]");
                        b.set([dx, 0, dz], "minecraft:stone_bricks");
                    } else {
                        b.set([dx, 0, dz], "minecraft:water");
                        b.set([dx, -1, dz], "minecraft:stone_bricks");
                    }
                }
            }
            b.set([0, 0, 0], "minecraft:chiseled_stone_bricks");
            b.set([0, 1, 0], "minecraft:stone_brick_wall");
            b.set([0, 2, 0], "minecraft:stone_brick_wall");
            b.set([0, 3, 0], "minecraft:water");
        }
        SettlementKind::Village => well(b),
        SettlementKind::Hamlet => lamp_post(b, 0, 0, 2),
    }
    // Lamp posts around the edge.
    let lamps = if kind == SettlementKind::Hamlet { 0 } else { 4 };
    for i in 0..lamps {
        let a = std::f64::consts::FRAC_PI_4 + i as f64 * std::f64::consts::FRAC_PI_2;
        let (x, z) = ((a.cos() * (r - 1.0)).round() as i32, (a.sin() * (r - 1.0)).round() as i32);
        lamp_post(b, x, z, 3);
    }
    // The kingdom's flag and a sign of welcome.
    let fx = -(r as i32) + 1;
    flag(b, fx, 0, if kind == SettlementKind::Capital { 7 } else { 5 }, banner);
    b.set([fx, 0, 1], "minecraft:stone_bricks");
    b.set([fx, 1, 1], "minecraft:spruce_fence");
    b.sign([fx, 2, 1], "minecraft:spruce_sign[rotation=8]", &["Welcome to", name, "", realm]);
}

fn waystone(b: &mut Build, rng: &mut Rng) {
    b.fill([-1, 0, -1], [1, 0, 1], "minecraft:polished_andesite");
    for (x, z) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        b.set([x, 0, z], "minecraft:chiseled_stone_bricks");
    }
    b.fill([-1, 1, -1], [1, 4, 1], AIR);
    b.set([0, 1, 0], "minecraft:chiseled_stone_bricks");
    b.set([0, 2, 0], if rng.chance(0.5) { "minecraft:stone_bricks" } else { "minecraft:mossy_stone_bricks" });
    b.set([0, 3, 0], "minecraft:lodestone");
    for (x, z) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        b.set([x, 1, z], "minecraft:soul_lantern[hanging=false]");
    }
}

fn signpost(b: &mut Build, destinations: &[String]) {
    b.set([0, 0, 0], "minecraft:coarse_dirt");
    for y in 1..=3 {
        b.set([0, y, 0], "minecraft:spruce_fence");
    }
    let first = destinations.first().map(String::as_str).unwrap_or("");
    let second = destinations.get(1).map(String::as_str).unwrap_or("");
    b.sign([0, 2, -1], "minecraft:spruce_wall_sign[facing=north]", &["", "<-", first, ""]);
    b.sign([0, 2, 1], "minecraft:spruce_wall_sign[facing=south]", &["", "->", second, ""]);
}

fn well(b: &mut Build) {
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let edge = dx.abs() == 2 || dz.abs() == 2;
            if edge {
                b.set([dx, 0, dz], "minecraft:cobblestone");
                b.set([dx, 1, dz], "minecraft:cobblestone_wall");
            } else {
                b.set([dx, 0, dz], "minecraft:water");
                b.set([dx, -1, dz], "minecraft:water");
                b.set([dx, -2, dz], "minecraft:cobblestone");
                b.set([dx, 1, dz], AIR);
            }
        }
    }
    for (x, z) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
        b.set([x, 1, z], "minecraft:oak_fence");
        b.set([x, 2, z], "minecraft:oak_fence");
    }
    b.fill([-2, 3, -2], [2, 3, 2], "minecraft:oak_slab[type=bottom]");
    b.set([0, 3, 0], "minecraft:oak_planks");
    b.set([0, 2, 0], "minecraft:lantern[hanging=true]");
}

/// A gabled timber building of `w`×`d` (odd sizes), door to the south. Returns the interior
/// floor's corners.
fn cottage(b: &mut Build, w: i32, d: i32, walls: &'static str, corner: &'static str, roof: &'static str, rng: &mut Rng) -> ([i32; 2], [i32; 2]) {
    let (hx, hz) = (w / 2, d / 2);
    // Foundation and floor.
    b.fill([-hx, 0, -hz], [hx, 0, hz], "minecraft:cobblestone");
    b.fill([-hx + 1, 0, -hz + 1], [hx - 1, 0, hz - 1], "minecraft:spruce_planks");
    // Clear inside and above.
    b.fill([-hx - 1, 1, -hz - 1], [hx + 1, 8, hz + 1], AIR);
    // Walls with log corners and windows.
    b.walls([-hx, 1, -hz], [hx, 3, hz], walls);
    for (x, z) in [(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)] {
        b.fill([x, 1, z], [x, 3, z], corner);
    }
    for x in ((-hx + 2)..=(hx - 2)).step_by(2) {
        if x != 0 {
            b.set([x, 2, -hz], "minecraft:glass_pane");
            b.set([x, 2, hz], "minecraft:glass_pane");
        }
    }
    for z in ((-hz + 2)..=(hz - 2)).step_by(2) {
        b.set([-hx, 2, z], "minecraft:glass_pane");
        b.set([hx, 2, z], "minecraft:glass_pane");
    }
    // Door, south side.
    b.set([0, 1, hz], "minecraft:oak_door[facing=south,half=lower,hinge=left,open=false]");
    b.set([0, 2, hz], "minecraft:oak_door[facing=south,half=upper,hinge=left,open=false]");
    b.set([0, 0, hz + 1], "minecraft:cobblestone_slab[type=top]");
    // Gable roof along x: stairs climbing from both long sides.
    let stair = |facing: &str| -> &'static str {
        match (roof, facing) {
            ("spruce", "south") => "minecraft:spruce_stairs[facing=south,half=bottom]",
            ("spruce", _) => "minecraft:spruce_stairs[facing=north,half=bottom]",
            ("dark_oak", "south") => "minecraft:dark_oak_stairs[facing=south,half=bottom]",
            ("dark_oak", _) => "minecraft:dark_oak_stairs[facing=north,half=bottom]",
            (_, "south") => "minecraft:oak_stairs[facing=south,half=bottom]",
            _ => "minecraft:oak_stairs[facing=north,half=bottom]",
        }
    };
    let slab = match roof {
        "spruce" => "minecraft:spruce_slab[type=bottom]",
        "dark_oak" => "minecraft:dark_oak_slab[type=bottom]",
        _ => "minecraft:oak_slab[type=bottom]",
    };
    for step in 0..=hz {
        let y = 4 + step;
        let (zn, zs) = (-hz - 1 + step, hz + 1 - step);
        if zn >= zs {
            b.fill([-hx - 1, y, zn], [hx + 1, y, zn], slab);
            break;
        }
        b.fill([-hx - 1, y, zn], [hx + 1, y, zn], stair("south"));
        b.fill([-hx - 1, y, zs], [hx + 1, y, zs], stair("north"));
        // Gable ends.
        if zn + 1 <= zs - 1 {
            b.fill([-hx, y, zn + 1], [-hx, y, zs - 1], walls);
            b.fill([hx, y, zn + 1], [hx, y, zs - 1], walls);
        }
    }
    b.set([0, 3, hz - 1], "minecraft:lantern[hanging=true]");
    let _ = rng;
    ([-hx + 1, -hz + 1], [hx - 1, hz - 1])
}

fn inn(b: &mut Build, rng: &mut Rng, name: &str) {
    let ([x0, z0], [x1, _z1]) = cottage(b, 11, 9, "minecraft:spruce_planks", "minecraft:stripped_oak_log[axis=y]", "dark_oak", rng);
    // The bar along the back wall, with barrels behind it.
    for x in x0..=x1 {
        b.set([x, 1, z0 + 1], "minecraft:spruce_slab[type=top]");
        if x % 2 == 0 {
            b.set([x, 1, z0], "minecraft:barrel[facing=up]");
        }
    }
    b.chest([x1, 1, z0], "minecraft:chest[facing=south]", "minecraft:chests/village/village_plains_house");
    // Two tables with stools.
    for tx in [x0 + 1, x1 - 1] {
        b.set([tx, 1, 1], "minecraft:oak_fence");
        b.set([tx, 2, 1], "minecraft:oak_pressure_plate");
        b.set([tx - 1, 1, 1], "minecraft:spruce_stairs[facing=east,half=bottom]");
        b.set([tx + 1, 1, 1], "minecraft:spruce_stairs[facing=west,half=bottom]");
    }
    // Beds for travellers.
    b.set([x0, 1, 2], "minecraft:red_bed[facing=west,part=head]");
    b.set([x0 + 1, 1, 2], "minecraft:red_bed[facing=west,part=foot]");
    b.set([x1, 1, 2], "minecraft:blue_bed[facing=east,part=head]");
    b.set([x1 - 1, 1, 2], "minecraft:blue_bed[facing=east,part=foot]");
    b.set([0, 3, 0], "minecraft:lantern[hanging=true]");
    // A sign over the door and a hitching post.
    b.sign([1, 3, 5], "minecraft:spruce_wall_sign[facing=south]", &["The", name, "Inn", ""]);
    b.set([-3, 1, 6], "minecraft:oak_fence");
    b.set([-3, 0, 6], "minecraft:coarse_dirt");
    b.set([3, 1, 6], "minecraft:hay_block[axis=y]");
}

fn watchtower(b: &mut Build, rng: &mut Rng, banner: u32) {
    let h = 10;
    b.fill([-3, 1, -3], [3, h + 4, 3], AIR);
    b.fill([-2, 0, -2], [2, 0, 2], "minecraft:stone_bricks");
    for y in 1..=h {
        for (x, z) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
            b.set([x, y, z], "minecraft:stone_bricks");
        }
        for i in -1..=1 {
            let block = if rng.chance(0.15) { "minecraft:cracked_stone_bricks" } else if rng.chance(0.15) { "minecraft:mossy_stone_bricks" } else { "minecraft:stone_bricks" };
            b.set([i, y, -2], block);
            b.set([-2, y, i], block);
            b.set([2, y, i], block);
            if !(i == 0 && y <= 2) {
                b.set([i, y, 2], block);
            }
        }
        b.set([0, y, -1], "minecraft:ladder[facing=south]");
    }
    // Arrow slits.
    for y in [4, 8] {
        b.set([0, y, 2], "minecraft:iron_bars");
        b.set([-2, y, 0], "minecraft:iron_bars");
        b.set([2, y, 0], "minecraft:iron_bars");
    }
    // Platform with crenellations.
    b.fill([-3, h + 1, -3], [3, h + 1, 3], "minecraft:spruce_planks");
    b.set([0, h + 1, -1], "minecraft:spruce_trapdoor[facing=south,half=top,open=false]");
    for x in -3..=3i32 {
        for z in -3..=3i32 {
            if x.abs() == 3 || z.abs() == 3 {
                b.set([x, h + 2, z], if (x + z) % 2 == 0 { "minecraft:stone_bricks" } else { "minecraft:stone_brick_wall" });
            }
        }
    }
    b.set([1, h + 2, 1], "minecraft:lantern[hanging=false]");
    flag(b, -1, h + 1, 4, banner);
    // Translate the flag pole up onto the platform (it was built from y=1).
    let mut flagb = Build::default();
    flag(&mut flagb, -1, 0, 4, banner);
    flagb.translate([0, h + 1, 0]);
    b.blocks.extend(flagb.blocks);
}

fn tent(b: &mut Build, cx: i32, cz: i32, cloth: &'static str) {
    for dz in -1..=1 {
        b.set([cx - 1, 1, cz + dz], cloth);
        b.set([cx + 1, 1, cz + dz], cloth);
        b.set([cx, 2, cz + dz], cloth);
        b.set([cx, 1, cz + dz], AIR);
    }
}

fn camp(b: &mut Build, rng: &mut Rng, bandits: bool) {
    let r = 8;
    for dz in -r..=r {
        for dx in -r..=r {
            if dx * dx + dz * dz <= r * r {
                // Trodden ground: path and gravel, which trees can't root in.
                b.set([dx, 0, dz], if rng.chance(0.7) { "minecraft:dirt_path" } else { "minecraft:gravel" });
                for y in 1..=3 {
                    b.set([dx, y, dz], AIR);
                }
            }
        }
    }
    b.set([0, 1, 0], "minecraft:campfire[lit=true]");
    for (x, z) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        b.set([x, 1, z], "minecraft:spruce_slab[type=bottom]");
    }
    let cloths: &[&str] = if bandits {
        &["minecraft:black_wool", "minecraft:gray_wool", "minecraft:brown_wool"]
    } else {
        &["minecraft:orange_wool", "minecraft:yellow_wool", "minecraft:light_blue_wool", "minecraft:lime_wool"]
    };
    for (i, (x, z)) in [(-5, -2), (4, -4), (0, 5)].into_iter().enumerate() {
        tent(b, x, z, cloths[i % cloths.len()]);
    }
    for (x, z) in [(5, 2), (-4, 4), (-6, -5)] {
        b.set([x, 1, z], if rng.chance(0.5) { "minecraft:barrel[facing=up]" } else { "minecraft:hay_block[axis=y]" });
    }
    if bandits {
        b.chest([3, 1, 4], "minecraft:chest[facing=west]", "minecraft:chests/pillager_outpost");
        b.set([-2, 1, 3], "minecraft:crafting_table");
        b.spawn([2, 1, -2], "minecraft:pillager");
        b.spawn([-3, 1, 1], "minecraft:vindicator");
        if rng.chance(0.5) {
            b.spawn([1, 1, 3], "minecraft:pillager");
        }
    } else {
        b.chest([3, 1, 4], "minecraft:chest[facing=west]", "minecraft:chests/village/village_plains_house");
        b.spawn([2, 1, -2], "minecraft:wandering_trader");
        b.spawn([4, 1, 1], "minecraft:trader_llama");
    }
}

fn shrine(b: &mut Build, rng: &mut Rng) {
    b.fill([-3, 1, -3], [3, 5, 3], AIR);
    b.fill([-2, 0, -2], [2, 0, 2], "minecraft:smooth_quartz");
    for (x, z) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
        b.fill([x, 1, z], [x, 3, z], "minecraft:quartz_pillar[axis=y]");
        b.set([x, 4, z], "minecraft:quartz_slab[type=bottom]");
    }
    b.set([0, 1, 0], "minecraft:chiseled_quartz_block");
    b.set([0, 2, 0], "minecraft:white_candle[candles=4,lit=true]");
    for (x, z) in [(-3, 0), (3, 0), (0, -3), (0, 3)] {
        let flower = *rng.pick(&["minecraft:poppy", "minecraft:oxeye_daisy", "minecraft:cornflower", "minecraft:allium"]).unwrap_or(&"minecraft:poppy");
        b.set([x, 0, z], "minecraft:grass_block");
        b.set([x, 1, z], flower);
    }
}

fn ruin(b: &mut Build, rng: &mut Rng) {
    let (hx, hz) = (rng.range_i32(3, 5), rng.range_i32(3, 4));
    let stones = ["minecraft:mossy_cobblestone", "minecraft:cobblestone", "minecraft:mossy_stone_bricks", "minecraft:cracked_stone_bricks"];
    for x in -hx..=hx {
        for z in -hz..=hz {
            let edge = x.abs() == hx || z.abs() == hz;
            if !edge {
                if rng.chance(0.6) {
                    b.set([x, 0, z], *rng.pick(&stones).unwrap_or(&stones[0]));
                }
                continue;
            }
            let height = rng.range_i32(0, 4);
            for y in 0..=height {
                b.set([x, y, z], *rng.pick(&stones).unwrap_or(&stones[0]));
            }
        }
    }
    b.chest([0, 1, 0], "minecraft:chest[facing=south]", "minecraft:chests/simple_dungeon");
    b.set([1, 1, 1], "minecraft:cobweb");
}

fn farmstead(b: &mut Build, rng: &mut Rng) {
    let mut house = Build::default();
    cottage(&mut house, 7, 7, "minecraft:oak_planks", "minecraft:oak_log[axis=y]", "spruce", rng);
    house.set([-2, 1, -2], "minecraft:white_bed[facing=north,part=head]");
    house.set([-2, 1, -1], "minecraft:white_bed[facing=north,part=foot]");
    house.chest([2, 1, -2], "minecraft:chest[facing=south]", "minecraft:chests/village/village_plains_house");
    house.translate([-5, 0, 0]);
    b.blocks.extend(house.blocks);
    b.chests.extend(house.chests);
    // A fenced field of wheat with a water channel.
    let (fx0, fx1, fz0, fz1) = (1, 9, -3, 3);
    for x in fx0..=fx1 {
        for z in fz0..=fz1 {
            b.set([x, 1, z], AIR);
            b.set([x, 2, z], AIR);
            if x == fx0 || x == fx1 || z == fz0 || z == fz1 {
                b.set([x, 0, z], "minecraft:dirt");
                b.set([x, 1, z], "minecraft:oak_fence");
            } else if z == 0 {
                b.set([x, 0, z], "minecraft:water");
            } else {
                b.set([x, 0, z], "minecraft:farmland[moisture=7]");
                let age = rng.range_i32(2, 7);
                b.set([x, 1, z], wheat(age));
            }
        }
    }
    b.set([5, 1, fz1], "minecraft:oak_fence_gate[facing=south,open=false]");
    b.set([0, 1, 4], "minecraft:hay_block[axis=y]");
    b.set([-1, 1, 4], "minecraft:hay_block[axis=y]");
    b.set([0, 2, 4], "minecraft:hay_block[axis=y]");
}

fn wheat(age: i32) -> &'static str {
    match age {
        0 => "minecraft:wheat[age=0]",
        1 => "minecraft:wheat[age=1]",
        2 => "minecraft:wheat[age=2]",
        3 => "minecraft:wheat[age=3]",
        4 => "minecraft:wheat[age=4]",
        5 => "minecraft:wheat[age=5]",
        6 => "minecraft:wheat[age=6]",
        _ => "minecraft:wheat[age=7]",
    }
}

/// Every block id (without properties) the generators may place, for resolving block keys
/// once at startup.
pub fn block_ids() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = Vec::new();
    let mut push = |s: &'static str| {
        let id = s.split('[').next().unwrap_or(s);
        if !ids.contains(&id) {
            ids.push(id);
        }
    };
    for kind in all_kinds() {
        for seed in 0..4 {
            let f = Feature { kind, seed, banner: 0xA12722, texts: vec!["A".into(), "B".into()] };
            for (_, block) in build(&f).blocks {
                push(block);
            }
        }
    }
    for id in buildings::block_ids() {
        push(id);
    }
    push("minecraft:water");
    for dye in ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black"] {
        push(wool(dye));
    }
    ids
}

/// Every feature kind without parameters (buildings carry a spec instead).
pub fn all_kinds() -> Vec<FeatureKind> {
    let mut kinds: Vec<FeatureKind> = [SettlementKind::Capital, SettlementKind::Town, SettlementKind::Village, SettlementKind::Hamlet]
        .into_iter()
        .map(FeatureKind::Plaza)
        .collect();
    kinds.extend(PoiKind::ALL.into_iter().map(FeatureKind::Poi));
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_feature_builds_something_deterministically() {
        for kind in all_kinds() {
            let f = Feature { kind, seed: 9, banner: 0x1B3A8E, texts: vec!["Thorvik".into(), "Mealin".into()] };
            let a = build(&f);
            assert!(a.blocks.len() > 4, "{kind:?} is tiny");
            assert_eq!(a, build(&f), "{kind:?} isn't deterministic");
            let (lo, hi) = a.bounds().unwrap();
            // Delves spread out underground; only their gatehouse is on the surface.
            if !matches!(kind, FeatureKind::Poi(PoiKind::Dungeon | PoiKind::Citadel)) {
                assert!(hi[0] - lo[0] < 32 && hi[2] - lo[2] < 32, "{kind:?} is too big for a roadside place");
            }
            for (_, block) in &a.blocks {
                assert!(block.starts_with("minecraft:"), "{block}");
            }
        }
    }

    #[test]
    fn signs_and_chests_are_listed() {
        let f = Feature { kind: FeatureKind::Poi(PoiKind::Inn), seed: 1, banner: 0, texts: vec!["Prancing".into()] };
        let b = build(&f);
        assert!(b.signs.iter().any(|s| s.lines.iter().any(|l| l == "Prancing")));
        assert!(!b.chests.is_empty());
        let camp = build(&Feature { kind: FeatureKind::Poi(PoiKind::BanditCamp), seed: 1, banner: 0, texts: vec![] });
        assert!(camp.spawns.iter().any(|s| s.kind == "minecraft:pillager"));
        let ids = block_ids();
        assert!(ids.contains(&"minecraft:lodestone"));
        assert!(ids.contains(&"minecraft:red_wool"));
        assert!(ids.iter().all(|id| !id.contains('[')));
    }
}
