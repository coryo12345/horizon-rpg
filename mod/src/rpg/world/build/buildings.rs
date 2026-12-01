//! The building composer. A building is a footprint × storeys × wall style × roof × function
//! (what's inside), in a culture's palette. Every building is composed facing south (door on the
//! `+z` side) around its footprint's centre, then turned to face its street.
//!
//! Composed buildings are a pure function of a [`BuildingSpec`] and a seed, so a structure piece
//! saves only those.
use super::{Build, BlockStr};
use crate::rpg::util::intern::intern;
use crate::rpg::util::rng::Rng;

/// What a building is for: its interior, and later its NPCs and services.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Function {
    House,
    Tavern,
    Smithy,
    Temple,
    Shop,
    Stall,
    Barracks,
    Library,
    Keep,
    Farm,
    Storehouse,
}

impl Function {
    pub const ALL: [Function; 11] = [
        Function::House,
        Function::Tavern,
        Function::Smithy,
        Function::Temple,
        Function::Shop,
        Function::Stall,
        Function::Barracks,
        Function::Library,
        Function::Keep,
        Function::Farm,
        Function::Storehouse,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Function::House => "house",
            Function::Tavern => "tavern",
            Function::Smithy => "smithy",
            Function::Temple => "temple",
            Function::Shop => "shop",
            Function::Stall => "market stall",
            Function::Barracks => "barracks",
            Function::Library => "library",
            Function::Keep => "keep",
            Function::Farm => "farm",
            Function::Storehouse => "storehouse",
        }
    }

    fn from_tag(t: i32) -> Option<Self> {
        Self::ALL.get(usize::try_from(t).ok()?).copied()
    }

    fn tag(self) -> i32 {
        Self::ALL.iter().position(|f| *f == self).unwrap_or(0) as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Walls {
    /// The palette's wall block throughout.
    Plain,
    /// Light infill between timber beams on the upper storeys.
    Timbered,
    /// A stone ground storey under wooden upper ones.
    StoneBase,
    /// Stone throughout (temples, keeps, barracks).
    Stone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Roof {
    /// Two slopes meeting at a ridge along the building's width.
    Gable,
    /// A flat roof with a crenellated parapet.
    Flat,
}

/// One culture's materials. Block ids without properties; wood and roof names are prefixes
/// (`spruce` makes `minecraft:spruce_door`, `minecraft:brick` makes `minecraft:brick_stairs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub foundation: &'static str,
    pub floor: &'static str,
    pub wall: &'static str,
    pub plaster: &'static str,
    pub frame: &'static str,
    pub stone: &'static str,
    pub roof: &'static str,
    pub roof_block: &'static str,
    pub wood: &'static str,
    /// Flat roofs are the custom (hot, dry lands).
    pub flat: bool,
}

/// Palettes by culture, in [`crate::rpg::world::names::Family`] order.
pub const PALETTES: [Palette; 5] = [
    // Northern: dark timber and slate.
    Palette {
        foundation: "minecraft:cobblestone",
        floor: "minecraft:spruce_planks",
        wall: "minecraft:spruce_planks",
        plaster: "minecraft:calcite",
        frame: "minecraft:dark_oak_log",
        stone: "minecraft:cobblestone",
        roof: "minecraft:deepslate_tile",
        roof_block: "minecraft:deepslate_tiles",
        wood: "spruce",
        flat: false,
    },
    // Sylvan: pale birch under dark, mossy roofs.
    Palette {
        foundation: "minecraft:mossy_cobblestone",
        floor: "minecraft:birch_planks",
        wall: "minecraft:birch_planks",
        plaster: "minecraft:stripped_birch_wood",
        frame: "minecraft:oak_log",
        stone: "minecraft:mossy_stone_bricks",
        roof: "minecraft:dark_oak",
        roof_block: "minecraft:dark_oak_planks",
        wood: "birch",
        flat: false,
    },
    // Highland: rough stone and heavy dark wood.
    Palette {
        foundation: "minecraft:stone_bricks",
        floor: "minecraft:dark_oak_planks",
        wall: "minecraft:cobblestone",
        plaster: "minecraft:packed_mud",
        frame: "minecraft:dark_oak_log",
        stone: "minecraft:stone_bricks",
        roof: "minecraft:spruce",
        roof_block: "minecraft:spruce_planks",
        wood: "dark_oak",
        flat: false,
    },
    // Southern: whitewash and red tile.
    Palette {
        foundation: "minecraft:stone_bricks",
        floor: "minecraft:oak_planks",
        wall: "minecraft:white_terracotta",
        plaster: "minecraft:white_terracotta",
        frame: "minecraft:stripped_oak_log",
        stone: "minecraft:stone_bricks",
        roof: "minecraft:brick",
        roof_block: "minecraft:bricks",
        wood: "oak",
        flat: false,
    },
    // Dune: sandstone and flat roofs.
    Palette {
        foundation: "minecraft:cut_sandstone",
        floor: "minecraft:smooth_sandstone",
        wall: "minecraft:sandstone",
        plaster: "minecraft:smooth_sandstone",
        frame: "minecraft:stripped_acacia_log",
        stone: "minecraft:cut_sandstone",
        roof: "minecraft:smooth_sandstone",
        roof_block: "minecraft:cut_sandstone",
        wood: "acacia",
        flat: true,
    },
];

/// Everything that decides a building's shape. Small and saveable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BuildingSpec {
    pub function: Function,
    /// Footprint along x (the ridge) and z, before turning. Odd, so the door is centred.
    pub w: u8,
    pub d: u8,
    pub floors: u8,
    /// Index into [`PALETTES`].
    pub palette: u8,
    pub walls: Walls,
    pub roof: Roof,
    /// Quarter turns clockwise from facing south: 0 south, 1 west, 2 north, 3 east.
    pub turns: u8,
}

impl BuildingSpec {
    /// A spec for a function in a culture's palette, sized and styled at random.
    pub fn random(function: Function, palette: u8, rng: &mut Rng) -> Self {
        let pal = &PALETTES[palette as usize % PALETTES.len()];
        let odd = |rng: &mut Rng, lo: i32, hi: i32| (rng.range_i32(lo / 2, hi / 2) * 2 + 1) as u8;
        let (w, d, floors) = match function {
            Function::House => (odd(rng, 7, 9), odd(rng, 5, 7), rng.range_i32(1, 2) as u8),
            Function::Tavern => (odd(rng, 11, 13), 9, 2),
            Function::Smithy => (9, 7, 1),
            Function::Temple => (odd(rng, 13, 15), 9, 1),
            Function::Shop => (odd(rng, 7, 9), 7, rng.range_i32(1, 2) as u8),
            Function::Stall => (5, 3, 1),
            Function::Barracks => (11, 7, 1),
            Function::Library => (9, 7, 2),
            Function::Keep => (15, 13, 3),
            Function::Farm => (odd(rng, 9, 11), odd(rng, 7, 9), 1),
            Function::Storehouse => (9, 5, 1),
        };
        let walls = match function {
            Function::Temple | Function::Keep | Function::Barracks => Walls::Stone,
            Function::Smithy => Walls::StoneBase,
            _ if floors > 1 && rng.chance(0.6) => Walls::Timbered,
            _ if rng.chance(0.25) => Walls::StoneBase,
            _ => Walls::Plain,
        };
        let roof = if function == Function::Keep || (pal.flat && rng.chance(0.85)) { Roof::Flat } else { Roof::Gable };
        BuildingSpec { function, w, d, floors, palette, walls, roof, turns: 0 }
    }

    /// Half extents on x and z once turned, including the roof's overhang and the door step.
    pub fn half_extents(&self) -> [i32; 2] {
        let (hx, hz) = (self.w as i32 / 2 + 1, self.d as i32 / 2 + 1);
        if self.turns % 2 == 0 { [hx, hz] } else { [hz, hx] }
    }

    /// The door's offset from the centre once turned (the block just outside it).
    pub fn door(&self) -> [i32; 2] {
        let mut p = [0, self.d as i32 / 2 + 1];
        for _ in 0..self.turns % 4 {
            p = [-p[1], p[0]];
        }
        p
    }

    pub fn to_ints(&self) -> Vec<i32> {
        vec![
            self.function.tag(),
            self.w as i32,
            self.d as i32,
            self.floors as i32,
            self.palette as i32,
            self.walls as i32,
            self.roof as i32,
            self.turns as i32,
        ]
    }

    pub fn from_ints(v: &[i32]) -> Option<Self> {
        let [f, w, d, floors, palette, walls, roof, turns] = v.get(..8)?.try_into().ok()?;
        Some(BuildingSpec {
            function: Function::from_tag(f)?,
            w: u8::try_from(w).ok()?,
            d: u8::try_from(d).ok()?,
            floors: u8::try_from(floors).ok()?.clamp(1, 4),
            palette: u8::try_from(palette).ok()?,
            walls: match walls {
                0 => Walls::Plain,
                1 => Walls::Timbered,
                2 => Walls::StoneBase,
                _ => Walls::Stone,
            },
            roof: if roof == 1 { Roof::Flat } else { Roof::Gable },
            turns: (turns & 3) as u8,
        })
    }
}

const AIR: &str = "minecraft:air";

fn s(text: String) -> BlockStr {
    intern(&text)
}

/// Composes a building, turned to face its way. `texts[0]` names it (a tavern's sign).
pub fn compose(spec: &BuildingSpec, seed: u64, texts: &[String]) -> Build {
    let mut rng = Rng::new(seed);
    let pal = &PALETTES[spec.palette as usize % PALETTES.len()];
    let mut b = Build::default();
    match spec.function {
        Function::Farm => farm(&mut b, spec, pal, &mut rng),
        Function::Stall => stall(&mut b, pal, &mut rng),
        _ => {
            let shell = shell(&mut b, spec, pal);
            let name = texts.first().map(String::as_str).unwrap_or("");
            furnish(&mut b, spec, pal, &shell, &mut rng, name);
        }
    }
    b.rotate(spec.turns);
    b
}

/// The inside of a composed shell: interior bounds and the standing height of each storey.
struct Shell {
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
    /// `y` of the first air layer on each storey.
    storeys: Vec<i32>,
    /// Height of the walls' top layer + 1 (where the roof starts).
    top: i32,
    storey_h: i32,
}

fn storey_height(f: Function) -> i32 {
    match f {
        Function::Temple => 6,
        Function::Keep => 5,
        _ => 4,
    }
}

fn log(frame: &str, axis: &str) -> BlockStr {
    s(format!("{frame}[axis={axis}]"))
}

fn shell(b: &mut Build, spec: &BuildingSpec, pal: &Palette) -> Shell {
    let (hx, hz) = (spec.w as i32 / 2, spec.d as i32 / 2);
    let sh = storey_height(spec.function);
    let floors = spec.floors.max(1) as i32;
    let top = sh * floors;
    let roof_h = if spec.roof == Roof::Gable { hz + 2 } else { 2 };
    // Clear the plot (trees, grass) and lay the foundation; two layers down covers small slopes.
    b.fill([-hx - 1, 1, -hz - 1], [hx + 1, top + roof_h, hz + 1], AIR);
    b.fill([-hx, -2, -hz], [hx, 0, hz], pal.foundation);
    b.fill([-hx + 1, 0, -hz + 1], [hx - 1, 0, hz - 1], pal.floor);
    let wall_for = |k: i32| -> &'static str {
        match spec.walls {
            Walls::Plain => pal.wall,
            Walls::Timbered if k == 0 => pal.wall,
            Walls::Timbered => pal.plaster,
            Walls::StoneBase if k == 0 => pal.stone,
            Walls::StoneBase => pal.wall,
            Walls::Stone => pal.stone,
        }
    };
    let corner = if spec.walls == Walls::Stone { pal.stone } else { log(pal.frame, "y") };
    for k in 0..floors {
        let fy = k * sh;
        b.walls([-hx, fy + 1, -hz], [hx, fy + sh - 1, hz], wall_for(k));
        if k > 0 {
            // The floor between storeys, ringed by beams on timbered walls.
            b.fill([-hx + 1, fy, -hz + 1], [hx - 1, fy, hz - 1], pal.floor);
            let (bx, bz) = if spec.walls == Walls::Stone {
                (pal.stone, pal.stone)
            } else if spec.walls == Walls::Timbered {
                (log(pal.frame, "x"), log(pal.frame, "z"))
            } else {
                (wall_for(k), wall_for(k))
            };
            for x in -hx..=hx {
                b.set([x, fy, -hz], bx);
                b.set([x, fy, hz], bx);
            }
            for z in -hz + 1..hz {
                b.set([-hx, fy, z], bz);
                b.set([hx, fy, z], bz);
            }
        }
        // Windows: glass panes joined to the wall on both sides.
        let rows: Vec<i32> = if spec.function == Function::Temple { vec![2, 3, 4] } else { vec![2] };
        for &dy in &rows {
            let y = fy + dy;
            for x in -hx + 1..hx {
                if x.abs() % 2 == 1 && x.abs() <= hx - 2 {
                    b.set([x, y, -hz], "minecraft:glass_pane[east=true,west=true]");
                    b.set([x, y, hz], "minecraft:glass_pane[east=true,west=true]");
                }
            }
            for z in -hz + 1..hz {
                if z.abs() % 2 == 1 {
                    b.set([-hx, y, z], "minecraft:glass_pane[north=true,south=true]");
                    b.set([hx, y, z], "minecraft:glass_pane[north=true,south=true]");
                }
            }
        }
        // A lantern from each ceiling.
        b.set([0, fy + sh - 1, 0], "minecraft:lantern[hanging=true]");
    }
    for (x, z) in [(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)] {
        b.fill([x, 1, z], [x, top - 1, z], corner);
    }
    // The door, south, with a step outside it.
    let door = |half: &str| s(format!("minecraft:{}_door[facing=south,half={half},hinge=left,open=false]", pal.wood));
    b.set([0, 1, hz], door("lower"));
    b.set([0, 2, hz], door("upper"));
    b.set([0, 0, hz + 1], pal.foundation);
    // Ladders up through each floor, against the north wall in the west corner.
    let (x0, z0) = (-hx + 1, -hz + 1);
    let ladder_top = if spec.roof == Roof::Flat && floors > 1 { top } else { (floors - 1) * sh };
    for y in 1..=ladder_top {
        b.set([x0, y, z0], "minecraft:ladder[facing=south]");
    }
    match spec.roof {
        Roof::Gable => gable(b, hx, hz, top, pal, wall_for(floors - 1), spec.walls),
        Roof::Flat => flat_roof(b, hx, hz, top, pal, ladder_top >= top),
    }
    Shell { x0, x1: hx - 1, z0, z1: hz - 1, storeys: (0..floors).map(|k| k * sh + 1).collect(), top, storey_h: sh }
}

fn gable(b: &mut Build, hx: i32, hz: i32, top: i32, pal: &Palette, gable_wall: &'static str, walls: Walls) {
    let stair = |facing: &str| s(format!("{}_stairs[facing={facing},half=bottom]", pal.roof));
    let slab = s(format!("{}_slab[type=bottom]", pal.roof));
    // The wall plate the rafters sit on, and a tie beam to hang the top lantern from.
    let plate = if walls == Walls::Stone { pal.stone } else { log(pal.frame, "x") };
    for x in -hx..=hx {
        b.set([x, top, -hz], plate);
        b.set([x, top, hz], plate);
        b.set([x, top, 0], plate);
    }
    for step in 0..=hz + 1 {
        let y = top + step;
        let (zn, zs) = (-hz - 1 + step, hz + 1 - step);
        if zn > zs {
            break;
        }
        if zn == zs {
            b.fill([-hx - 1, y, zn], [hx + 1, y, zn], slab);
            break;
        }
        b.fill([-hx - 1, y, zn], [hx + 1, y, zn], stair("south"));
        b.fill([-hx - 1, y, zs], [hx + 1, y, zs], stair("north"));
        // The gable ends, filled up under the slopes.
        if zn + 1 <= zs - 1 {
            b.fill([-hx, y, zn + 1], [-hx, y, zs - 1], gable_wall);
            b.fill([hx, y, zn + 1], [hx, y, zs - 1], gable_wall);
        }
    }
    // A round window high in each gable.
    if hz >= 3 {
        b.set([-hx, top + 2, 0], "minecraft:glass_pane[north=true,south=true]");
        b.set([hx, top + 2, 0], "minecraft:glass_pane[north=true,south=true]");
    }
}

fn flat_roof(b: &mut Build, hx: i32, hz: i32, top: i32, pal: &Palette, hatch: bool) {
    b.fill([-hx, top, -hz], [hx, top, hz], pal.roof_block);
    let slab = s(format!("{}_slab[type=bottom]", pal.roof));
    for x in -hx..=hx {
        for z in -hz..=hz {
            if x.abs() == hx || z.abs() == hz {
                b.set([x, top + 1, z], if (x + z) % 2 == 0 { pal.roof_block } else { slab });
            }
        }
    }
    if hatch {
        b.set([-hx + 1, top, -hz + 1], "minecraft:ladder[facing=south]");
    }
}

const BEDS: [&str; 6] = ["red", "blue", "white", "green", "yellow", "cyan"];

/// A bed with its head at `head`, lying towards `toward` (the foot's side).
fn bed(b: &mut Build, head: [i32; 3], foot_dir: [i32; 2], color: &str) {
    // A bed's `facing` points from foot to head.
    let facing = match foot_dir {
        [0, 1] => "north",
        [0, -1] => "south",
        [1, 0] => "west",
        _ => "east",
    };
    b.set(head, s(format!("minecraft:{color}_bed[facing={facing},part=head]")));
    b.set([head[0] + foot_dir[0], head[1], head[2] + foot_dir[1]], s(format!("minecraft:{color}_bed[facing={facing},part=foot]")));
}

fn wall_sign(b: &mut Build, pal: &Palette, pos: [i32; 3], lines: &[&str]) {
    b.sign(pos, s(format!("minecraft:{}_wall_sign[facing=south]", pal.wood)), lines);
}

fn table(b: &mut Build, pal: &Palette, x: i32, y: i32, z: i32) {
    b.set([x, y, z], s(format!("minecraft:{}_fence", pal.wood)));
    b.set([x, y + 1, z], s(format!("minecraft:{}_pressure_plate", pal.wood)));
}

/// A stair as a seat; `back` is the side its backrest is on (the sitter faces away from it).
fn chair(b: &mut Build, pal: &Palette, x: i32, y: i32, z: i32, back: &str) {
    let facing = back;
    b.set([x, y, z], s(format!("minecraft:{}_stairs[facing={facing},half=bottom]", pal.wood)));
}

fn furnish(b: &mut Build, spec: &BuildingSpec, pal: &Palette, sh: &Shell, rng: &mut Rng, name: &str) {
    let (x0, x1, z0, z1) = (sh.x0, sh.x1, sh.z0, sh.z1);
    let ground = sh.storeys[0];
    let upper = *sh.storeys.last().unwrap_or(&ground);
    let color = *rng.pick(&BEDS).unwrap_or(&"red");
    let sign_y = 3;
    // Signs hang on the front wall, outside.
    let door_z = z1 + 2;
    match spec.function {
        Function::House | Function::Shop => {
            b.set([x1, ground, z0], "minecraft:crafting_table");
            b.set([x1 - 1, ground, z0], "minecraft:furnace[facing=south]");
            b.chest([x1, ground, z1], "minecraft:chest[facing=west]", "minecraft:chests/village/village_plains_house");
            if spec.function == Function::Shop {
                // A counter across the room with barrels behind it.
                for x in x0 + 1..=x1 {
                    if x != x1 {
                        b.set([x, ground, z0 + 1], s(format!("minecraft:{}_slab[type=top]", pal.wood)));
                    }
                }
                b.set([x0 + 1, ground, z0], "minecraft:barrel[facing=up]");
                wall_sign(b, pal, [1, sign_y, door_z], &["", name, "Goods", ""]);
            }
            if sh.storeys.len() == 1 {
                if spec.function == Function::House {
                    bed(b, [x0, ground, z0], [0, 1], color);
                }
            } else {
                bed(b, [x1, upper, z0], [0, 1], color);
                if x1 - x0 >= 5 {
                    bed(b, [x1 - 2, upper, z0], [0, 1], *rng.pick(&BEDS).unwrap_or(&"blue"));
                }
                b.chest([x0, upper, z1], "minecraft:chest[facing=east]", "minecraft:chests/village/village_plains_house");
            }
            if rng.chance(0.6) {
                b.set([x0, ground, z1], "minecraft:potted_red_tulip");
            }
            if x1 - x0 >= 4 && z1 - z0 >= 2 && spec.function == Function::House {
                table(b, pal, x0 + 2, ground, z0 + 1);
                chair(b, pal, x0 + 3, ground, z0 + 1, "east");
            }
        }
        Function::Tavern => {
            for x in x0 + 2..=x1 {
                b.set([x, ground, z0 + 1], s(format!("minecraft:{}_slab[type=top]", pal.wood)));
                if x % 2 == 0 {
                    b.set([x, ground, z0], "minecraft:barrel[facing=up]");
                }
            }
            b.chest([x1, ground, z0], "minecraft:chest[facing=south]", "minecraft:chests/village/village_plains_house");
            for tx in [x0 + 1, x1 - 1] {
                table(b, pal, tx, ground, z1 - 1);
                chair(b, pal, tx - 1, ground, z1 - 1, "west");
                chair(b, pal, tx + 1, ground, z1 - 1, "east");
            }
            // Rooms upstairs: beds along both long walls.
            let mut x = x0 + 2;
            while x <= x1 {
                bed(b, [x, upper, z0], [0, 1], *rng.pick(&BEDS).unwrap_or(&"red"));
                bed(b, [x, upper, z1], [0, -1], *rng.pick(&BEDS).unwrap_or(&"blue"));
                x += 3;
            }
            wall_sign(b, pal, [1, sign_y, door_z], &["The", name, "Tavern", ""]);
        }
        Function::Smithy => {
            b.set([0, ground, 0], "minecraft:anvil[facing=west]");
            b.set([x1, ground, z1], "minecraft:blast_furnace[facing=west]");
            b.set([x1 - 1, ground, z0], "minecraft:smithing_table");
            b.set([x0 + 1, ground, z0], "minecraft:grindstone[face=floor,facing=north]");
            b.set([x0, ground, z1], "minecraft:lava_cauldron");
            b.chest([x0 + 2, ground, z0], "minecraft:chest[facing=south]", "minecraft:chests/village/village_weaponsmith");
            // A chimney over the forge corner.
            for y in 1..=sh.top + spec.d as i32 / 2 + 2 {
                b.set([x1, y, z0], pal.stone);
            }
            b.set([x1, sh.top + spec.d as i32 / 2 + 3, z0], "minecraft:campfire[lit=true,signal_fire=false]");
            wall_sign(b, pal, [1, sign_y, door_z], &["", "Smithy", "", ""]);
        }
        Function::Temple => {
            // An altar at the north wall, pews facing it, an aisle up the middle.
            b.set([0, ground, z0], "minecraft:chiseled_stone_bricks");
            b.set([0, ground + 1, z0], "minecraft:white_candle[candles=3,lit=true]");
            b.set([-1, ground, z0], "minecraft:white_candle[candles=2,lit=true]");
            b.set([1, ground, z0], "minecraft:white_candle[candles=2,lit=true]");
            b.set([2, ground, z0], "minecraft:bell[attachment=floor,facing=north]");
            let mut z = z0 + 2;
            while z <= z1 - 1 {
                for x in x0 + 1..=x1 - 1 {
                    if x.abs() > 1 {
                        chair(b, pal, x, ground, z, "south");
                    }
                }
                z += 2;
            }
            for x in [x0, x1] {
                b.set([x, ground, z0], "minecraft:potted_white_tulip");
            }
        }
        Function::Barracks => {
            let mut x = x0 + 1;
            while x <= x1 {
                bed(b, [x, ground, z0], [0, 1], "red");
                x += 2;
            }
            b.chest([x1, ground, z1], "minecraft:chest[facing=west]", "minecraft:chests/village/village_weaponsmith");
            b.set([x0, ground, z1], "minecraft:smithing_table");
            b.set([x0 + 1, ground, z1], "minecraft:target");
        }
        Function::Library => {
            for &y in &sh.storeys {
                for x in x0..=x1 {
                    for dy in 0..2 {
                        if !(x == x0) {
                            b.set([x, y + dy, z0], "minecraft:bookshelf");
                        }
                    }
                }
                for z in z0 + 1..=z1 {
                    for dy in 0..2 {
                        b.set([x1, y + dy, z], "minecraft:bookshelf");
                    }
                }
            }
            b.set([0, ground, 0], "minecraft:lectern[facing=south]");
            table(b, pal, x0 + 1, upper, z1);
            chair(b, pal, x0 + 2, upper, z1, "east");
            wall_sign(b, pal, [1, sign_y, door_z], &["", "Library", "", ""]);
        }
        Function::Keep => {
            // A hall with a carpet up to the throne.
            for z in z0 + 1..=z1 {
                b.set([0, ground, z], "minecraft:red_carpet");
            }
            chair(b, pal, 0, ground, z0, "north");
            for x in [-2, 2] {
                b.set([x, ground, z0], "minecraft:gold_block");
                b.set([x, ground + 1, z0], "minecraft:lantern[hanging=false]");
            }
            b.chest([x1, ground, z0], "minecraft:chest[facing=south]", "minecraft:chests/village/village_weaponsmith");
            for &y in sh.storeys.iter().skip(1) {
                let mut x = x0 + 2;
                while x <= x1 {
                    bed(b, [x, y, z0], [0, 1], "red");
                    x += 2;
                }
                b.chest([x1, y, z1], "minecraft:chest[facing=west]", "minecraft:chests/village/village_plains_house");
            }
            let _ = sh.storey_h;
        }
        Function::Storehouse => {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if (x + z) % 2 == 0 && x != 0 && !(x == x0 && z == z0) {
                        b.set([x, ground, z], if rng.chance(0.5) { "minecraft:barrel[facing=up]" } else { "minecraft:hay_block[axis=y]" });
                    }
                }
            }
            b.chest([x1, ground, z0], "minecraft:chest[facing=south]", "minecraft:chests/village/village_plains_house");
        }
        Function::Farm | Function::Stall => {}
    }
}

/// A fenced field with a water channel and a gate on the south side.
fn farm(b: &mut Build, spec: &BuildingSpec, pal: &Palette, rng: &mut Rng) {
    let (hx, hz) = (spec.w as i32 / 2, spec.d as i32 / 2);
    let crop: fn(i32) -> String = match rng.below(4) {
        0 => |a| format!("minecraft:carrots[age={}]", a),
        1 => |a| format!("minecraft:potatoes[age={}]", a),
        2 => |a| format!("minecraft:beetroots[age={}]", a.min(3)),
        _ => |a| format!("minecraft:wheat[age={}]", a),
    };
    let fence = |props: &str| s(format!("minecraft:{}_fence[{props}]", pal.wood));
    for x in -hx..=hx {
        for z in -hz..=hz {
            b.set([x, 1, z], AIR);
            b.set([x, 2, z], AIR);
            let edge_x = x.abs() == hx;
            let edge_z = z.abs() == hz;
            if edge_x || edge_z {
                b.set([x, 0, z], "minecraft:coarse_dirt");
                let props = match (edge_x, edge_z) {
                    (true, true) => {
                        let ew = if x < 0 { "east" } else { "west" };
                        let ns = if z < 0 { "south" } else { "north" };
                        format!("{ew}=true,{ns}=true")
                    }
                    (true, false) => "north=true,south=true".to_string(),
                    _ => "east=true,west=true".to_string(),
                };
                b.set([x, 1, z], fence(&props));
            } else if z == 0 {
                b.set([x, 0, z], "minecraft:water");
            } else {
                b.set([x, 0, z], "minecraft:farmland[moisture=7]");
                b.set([x, 1, z], s(crop(rng.range_i32(2, 7))));
            }
            b.set([x, -1, z], "minecraft:dirt");
        }
    }
    b.set([0, 1, hz], s(format!("minecraft:{}_fence_gate[facing=south,open=false]", pal.wood)));
    b.set([hx - 1, 1, hz - 1], "minecraft:composter[level=3]");
    b.set([hx - 1, 0, hz - 1], "minecraft:coarse_dirt");
}

/// An open market stall: posts, an awning, a counter in front.
fn stall(b: &mut Build, pal: &Palette, rng: &mut Rng) {
    const AWNINGS: [&str; 6] = ["red", "yellow", "lime", "light_blue", "orange", "white"];
    let awning = s(format!("minecraft:{}_wool", rng.pick(&AWNINGS).unwrap_or(&"red")));
    b.fill([-3, 1, -2], [3, 4, 2], AIR);
    b.fill([-2, 0, -1], [2, 0, 1], pal.foundation);
    let post = s(format!("minecraft:{}_fence", pal.wood));
    for (x, z) in [(-2, -1), (2, -1), (-2, 1), (2, 1)] {
        b.set([x, 1, z], post);
        b.set([x, 2, z], post);
    }
    b.fill([-2, 3, -1], [2, 3, 1], awning);
    for x in -1..=1 {
        b.set([x, 1, 1], s(format!("minecraft:{}_slab[type=top]", pal.wood)));
    }
    let goods = ["minecraft:barrel[facing=up]", "minecraft:hay_block[axis=y]", "minecraft:pumpkin", "minecraft:melon", "minecraft:composter[level=0]"];
    b.set([-1, 1, -1], *rng.pick(&goods).unwrap_or(&goods[0]));
    b.set([1, 1, -1], *rng.pick(&goods).unwrap_or(&goods[0]));
}

/// Every block id the composer may place, for resolving keys up front.
pub fn block_ids() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let mut push = |id: &'static str| {
        let id = id.split('[').next().unwrap_or(id);
        if !out.contains(&id) {
            out.push(id);
        }
    };
    for function in Function::ALL {
        for palette in 0..PALETTES.len() as u8 {
            for seed in 0..8u64 {
                let mut spec = BuildingSpec::random(function, palette, &mut Rng::new(seed));
                for walls in [Walls::Plain, Walls::Timbered, Walls::StoneBase, Walls::Stone] {
                    for roof in [Roof::Gable, Roof::Flat] {
                        spec.walls = walls;
                        spec.roof = roof;
                        for (_, block) in compose(&spec, seed, &["A".into()]).blocks {
                            push(block);
                        }
                    }
                }
            }
        }
    }
    for color in BEDS {
        push(intern(&format!("minecraft:{color}_bed")));
    }
    for crop in ["minecraft:carrots", "minecraft:potatoes", "minecraft:beetroots", "minecraft:wheat"] {
        push(crop);
    }
    for wool in ["red", "yellow", "lime", "light_blue", "orange", "white"] {
        push(intern(&format!("minecraft:{wool}_wool")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_function_composes_in_every_palette() {
        for function in Function::ALL {
            for palette in 0..PALETTES.len() as u8 {
                let mut spec = BuildingSpec::random(function, palette, &mut Rng::new(palette as u64 + 3));
                let a = compose(&spec, 7, &["Golden Stag".into()]);
                assert!(a.blocks.len() > 20, "{function:?} is tiny");
                assert_eq!(a, compose(&spec, 7, &["Golden Stag".into()]), "{function:?} isn't deterministic");
                // The composed footprint stays within the spec's extents, turned or not.
                for turns in 0..4 {
                    spec.turns = turns;
                    let built = compose(&spec, 7, &[]);
                    let [ex, ez] = spec.half_extents();
                    let (lo, hi) = built.bounds().unwrap();
                    assert!(lo[0] >= -ex && hi[0] <= ex && lo[2] >= -ez && hi[2] <= ez, "{function:?} turned {turns} overflows");
                }
                for (_, block) in &a.blocks {
                    assert!(block.starts_with("minecraft:") && !block.contains("__"), "{block}");
                }
            }
        }
    }

    #[test]
    fn doors_face_the_way_turned() {
        let mut spec = BuildingSpec::random(Function::House, 0, &mut Rng::new(1));
        for (turns, facing) in [(0, "south"), (1, "west"), (2, "north"), (3, "east")] {
            spec.turns = turns;
            let b = compose(&spec, 1, &[]);
            let door = b.blocks.iter().find(|(_, s)| s.contains("_door[") && s.contains("half=lower")).unwrap();
            assert!(door.1.contains(&format!("facing={facing}")), "{turns}: {}", door.1);
            // The door step is just outside the door.
            let [dx, dz] = spec.door();
            assert_eq!([door.0[0] + (dx - door.0[0]).signum(), door.0[2] + (dz - door.0[2]).signum()], [dx, dz]);
        }
    }

    #[test]
    fn spec_round_trips_and_signs_name() {
        let mut spec = BuildingSpec::random(Function::Tavern, 3, &mut Rng::new(5));
        spec.turns = 3;
        assert_eq!(BuildingSpec::from_ints(&spec.to_ints()), Some(spec));
        let b = compose(&spec, 2, &["Rusty Anchor".into()]);
        assert!(b.signs.iter().any(|s| s.lines.iter().any(|l| l == "Rusty Anchor")));
        assert!(b.blocks.iter().any(|(_, s)| s.contains("_bed[")));
        let ids = block_ids();
        assert!(ids.contains(&"minecraft:deepslate_tile_stairs"));
        assert!(ids.contains(&"minecraft:acacia_door"));
        assert!(ids.iter().all(|id| !id.contains('[')));
    }
}
