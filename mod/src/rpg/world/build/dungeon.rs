//! Delves: dungeons under a small surface entrance. A room graph on a grid at a fixed depth
//! ([`FLOOR_Y`]), joined by corridors, reached by a ladder shaft; the room farthest from the
//! entrance holds the boss. Three themes (crypt, mine, bandit hideout) set the blocks, the
//! creatures and the loot.
//!
//! The layout is a pure function of the seed, so the server can find the boss room of any
//! delve without looking at blocks.
use super::Build;
use crate::rpg::util::rng::Rng;

/// The absolute height of every delve's room floors (deepslate begins below 8).
pub const FLOOR_Y: i32 = 12;
/// Grid cell size: a room and its walls fit in one.
const CELL: i32 = 16;
const GRID: i32 = 5;
const ROOM_H: i32 = 5;
const BOSS_H: i32 = 7;
/// Where the start room's centre sits relative to the entrance: the shaft comes down by the
/// room's north wall.
const START: [i32; 2] = [0, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Crypt,
    Mine,
    Hideout,
}

impl Theme {
    pub fn of(seed: u64) -> Theme {
        [Theme::Crypt, Theme::Mine, Theme::Hideout][(seed % 3) as usize]
    }

    fn walls(self) -> &'static [&'static str] {
        match self {
            Theme::Crypt => &["minecraft:stone_bricks", "minecraft:stone_bricks", "minecraft:cracked_stone_bricks", "minecraft:mossy_stone_bricks"],
            Theme::Mine => &["minecraft:deepslate", "minecraft:cobbled_deepslate", "minecraft:tuff", "minecraft:deepslate_iron_ore"],
            Theme::Hideout => &["minecraft:cobblestone", "minecraft:mossy_cobblestone", "minecraft:spruce_planks"],
        }
    }

    fn floor(self) -> &'static [&'static str] {
        match self {
            Theme::Crypt => &["minecraft:polished_andesite", "minecraft:andesite", "minecraft:cracked_stone_bricks"],
            Theme::Mine => &["minecraft:tuff", "minecraft:cobbled_deepslate", "minecraft:coarse_dirt"],
            Theme::Hideout => &["minecraft:spruce_planks", "minecraft:dark_oak_planks"],
        }
    }

    fn light(self) -> &'static str {
        match self {
            Theme::Crypt => "minecraft:soul_lantern[hanging=false]",
            Theme::Mine | Theme::Hideout => "minecraft:lantern[hanging=false]",
        }
    }

    /// The creatures guarding its rooms.
    pub fn mobs(self) -> &'static [&'static str] {
        match self {
            Theme::Crypt => &["minecraft:zombie", "minecraft:skeleton", "minecraft:zombie", "minecraft:stray"],
            Theme::Mine => &["minecraft:zombie", "minecraft:cave_spider", "minecraft:skeleton", "minecraft:husk"],
            Theme::Hideout => &["minecraft:pillager", "minecraft:vindicator", "minecraft:pillager"],
        }
    }

    /// The boss's body.
    pub fn boss(self) -> &'static str {
        match self {
            Theme::Crypt => "minecraft:wither_skeleton",
            Theme::Mine => "minecraft:husk",
            Theme::Hideout => "minecraft:vindicator",
        }
    }

    /// The boss's title ("the Bone King").
    pub fn boss_titles(self) -> &'static [&'static str] {
        match self {
            Theme::Crypt => &["the Bone King", "the Hollow Lord", "the Grave Warden", "the Deathless"],
            Theme::Mine => &["the Tunnel Horror", "the Deep Hunger", "the Collapsed", "the Pit Tyrant"],
            Theme::Hideout => &["the Cutthroat", "the Bandit Chief", "Red-Hand", "the Road Wolf"],
        }
    }

    fn room_loot(self) -> &'static str {
        match self {
            Theme::Crypt => "minecraft:chests/simple_dungeon",
            Theme::Mine => "minecraft:chests/abandoned_mineshaft",
            Theme::Hideout => "minecraft:chests/pillager_outpost",
        }
    }

    fn boss_loot(self) -> &'static str {
        match self {
            Theme::Crypt => "minecraft:chests/stronghold_corridor",
            Theme::Mine => "minecraft:chests/buried_treasure",
            Theme::Hideout => "minecraft:chests/woodland_mansion",
        }
    }

    /// "Crypt", for the delve's name.
    pub fn noun(self) -> &'static str {
        match self {
            Theme::Crypt => "Crypt",
            Theme::Mine => "Mine",
            Theme::Hideout => "Den",
        }
    }

    fn adjectives(self) -> &'static [&'static str] {
        match self {
            Theme::Crypt => &["Hollow", "Silent", "Weeping", "Forgotten", "Ashen"],
            Theme::Mine => &["Blackrock", "Deepvein", "Collapsed", "Iron", "Echoing"],
            Theme::Hideout => &["Cutthroat", "Rat's", "Smugglers'", "Wolf's", "Crooked"],
        }
    }
}

/// A delve's name: "the Hollow Crypt", "the Blackrock Mine".
pub fn name(seed: u64) -> String {
    let theme = Theme::of(seed);
    let mut rng = Rng::new(seed ^ 0xDE17E);
    format!("the {} {}", rng.pick(theme.adjectives()).copied().unwrap_or("Old"), theme.noun())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub cell: [i32; 2],
    /// Centre, relative to the entrance (x, z).
    pub center: [i32; 2],
    /// Half the interior width.
    pub half: i32,
    pub boss: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub theme: Theme,
    pub rooms: Vec<Room>,
    /// Corridors, as pairs of room indices (always grid neighbours).
    pub corridors: Vec<(usize, usize)>,
}

impl Layout {
    pub fn boss_room(&self) -> &Room {
        self.rooms.iter().find(|r| r.boss).unwrap_or(&self.rooms[0])
    }
}

/// The room graph of a delve.
pub fn layout(seed: u64) -> Layout {
    let mut rng = Rng::new(seed ^ 0xD31E);
    let theme = Theme::of(seed);
    let target = rng.range_usize(7, 10);
    let start = [GRID / 2, 0];
    let mut cells: Vec<[i32; 2]> = vec![start];
    let mut parent: Vec<Option<usize>> = vec![None];
    let mut tries = 0;
    while cells.len() < target && tries < 500 {
        tries += 1;
        let from = rng.range_usize(0, cells.len() - 1);
        let [cx, cz] = cells[from];
        let [dx, dz] = *rng.pick(&[[1, 0], [-1, 0], [0, 1], [0, -1]]).unwrap_or(&[0, 1]);
        let next = [cx + dx, cz + dz];
        // Stay on the grid and south of the entrance row (the shaft is at the north edge).
        if next[0] < 0 || next[0] >= GRID || next[1] < 0 || next[1] >= GRID || cells.contains(&next) {
            continue;
        }
        cells.push(next);
        parent.push(Some(from));
    }
    // The boss waits in the room farthest from the entrance.
    let depth = |mut i: usize| {
        let mut d = 0;
        while let Some(p) = parent[i] {
            d += 1;
            i = p;
        }
        d
    };
    let boss = (1..cells.len()).max_by_key(|i| (depth(*i), *i)).unwrap_or(0);
    let rooms = cells
        .iter()
        .enumerate()
        .map(|(i, c)| Room {
            cell: *c,
            center: [START[0] + (c[0] - start[0]) * CELL, START[1] + (c[1] - start[1]) * CELL],
            half: if i == boss { 6 } else { 4 },
            boss: i == boss,
        })
        .collect();
    let corridors = parent.iter().enumerate().filter_map(|(i, p)| p.map(|p| (p, i))).collect();
    Layout { theme, rooms, corridors }
}

/// The boss room's centre, relative to the entrance, at floor level (absolute y).
pub fn boss_spot(seed: u64) -> [i32; 3] {
    let l = layout(seed);
    let r = l.boss_room();
    [r.center[0], FLOOR_Y, r.center[1]]
}

/// Builds a delve whose entrance floor is at `surface` (absolute y), relative to the entrance.
pub fn build(seed: u64, surface: i32, title: &str) -> Build {
    let mut b = Build::default();
    let mut rng = Rng::new(seed ^ 0xB11D);
    let l = layout(seed);
    let theme = l.theme;
    let y0 = FLOOR_Y - surface;
    // Shells first, then the hollows, so corridors cut cleanly through room walls.
    for r in &l.rooms {
        let (h, top) = (r.half, if r.boss { BOSS_H } else { ROOM_H });
        let [cx, cz] = r.center;
        b.fill_mixed([cx - h - 1, y0 - 1, cz - h - 1], [cx + h + 1, y0 + top, cz + h + 1], theme.walls(), &mut rng);
    }
    let corridor_boxes: Vec<([i32; 3], [i32; 3])> = l
        .corridors
        .iter()
        .map(|(a, c)| {
            let (a, c) = (l.rooms[*a].center, l.rooms[*c].center);
            ([a[0].min(c[0]), y0, a[1].min(c[1])], [a[0].max(c[0]), y0, a[1].max(c[1])])
        })
        .collect();
    for (lo, hi) in &corridor_boxes {
        b.fill_mixed([lo[0] - 2, y0 - 1, lo[2] - 2], [hi[0] + 2, y0 + 3, hi[2] + 2], theme.walls(), &mut rng);
    }
    for r in &l.rooms {
        let (h, top) = (r.half, if r.boss { BOSS_H } else { ROOM_H });
        let [cx, cz] = r.center;
        b.fill([cx - h, y0, cz - h], [cx + h, y0 + top - 1, cz + h], AIR);
        b.fill_mixed([cx - h, y0 - 1, cz - h], [cx + h, y0 - 1, cz + h], theme.floor(), &mut rng);
    }
    for (lo, hi) in &corridor_boxes {
        b.fill([lo[0] - 1, y0, lo[2] - 1], [hi[0] + 1, y0 + 2, hi[2] + 1], AIR);
        b.fill_mixed([lo[0] - 1, y0 - 1, lo[2] - 1], [hi[0] + 1, y0 - 1, hi[2] + 1], theme.floor(), &mut rng);
    }
    // Furnish each room.
    for (i, r) in l.rooms.iter().enumerate() {
        let [cx, cz] = r.center;
        let h = r.half;
        for (x, z) in [(cx - h, cz - h), (cx + h, cz - h), (cx - h, cz + h), (cx + h, cz + h)] {
            b.set([x, y0, z], theme.light());
        }
        decorate(&mut b, theme, *r, y0, &mut rng);
        if r.boss {
            b.chest([cx, y0, cz + h], "minecraft:chest[facing=north]", theme.boss_loot());
            b.chest([cx - 2, y0, cz + h], "minecraft:chest[facing=north]", theme.room_loot());
            b.chest([cx + 2, y0, cz + h], "minecraft:chest[facing=north]", theme.room_loot());
        } else if i > 0 {
            for _ in 0..rng.range_usize(2, 3) {
                let p = [cx + rng.range_i32(-h + 1, h - 1), y0, cz + rng.range_i32(-h + 1, h - 1)];
                b.spawn(p, rng.pick(theme.mobs()).copied().unwrap_or("minecraft:zombie"));
            }
            if rng.chance(0.4) {
                b.chest([cx + h, y0, cz], "minecraft:chest[facing=west]", theme.room_loot());
            }
        }
    }
    shaft(&mut b, y0, theme, title, &mut rng);
    b
}

const AIR: &str = "minecraft:air";

/// A delve's chests, relative to its entrance in x and z, at their absolute height: the block
/// to place and the loot table to fill it from. Used to restock the delve when it resets.
pub fn chests(seed: u64) -> Vec<([i32; 3], &'static str, &'static str)> {
    // Built with its surface at the floor, so relative heights are absolute heights minus FLOOR_Y.
    let b = build(seed, FLOOR_Y, "");
    b.chests
        .iter()
        .map(|c| {
            let block = b.blocks.iter().rev().find(|(p, _)| *p == c.pos).map_or("minecraft:chest", |(_, s)| *s);
            ([c.pos[0], c.pos[1] + FLOOR_Y, c.pos[2]], block, c.loot_table)
        })
        .collect()
}

fn decorate(b: &mut Build, theme: Theme, r: Room, y0: i32, rng: &mut Rng) {
    let [cx, cz] = r.center;
    let h = r.half;
    let spot = |rng: &mut Rng| [cx + rng.range_i32(-h + 1, h - 1), y0, cz + rng.range_i32(-h + 1, h - 1)];
    match theme {
        Theme::Crypt => {
            for _ in 0..3 {
                let p = spot(rng);
                b.set([p[0], y0 + if r.boss { BOSS_H } else { ROOM_H } - 1, p[2]], "minecraft:cobweb");
            }
            if !r.boss {
                // A sarcophagus.
                let z = cz - h + 1;
                b.fill([cx - 1, y0, z], [cx + 1, y0, z], "minecraft:polished_deepslate");
                b.set([cx, y0 + 1, z], "minecraft:skeleton_skull[rotation=0]");
            } else {
                for x in [cx - 3, cx + 3] {
                    b.fill([x, y0, cz - 3], [x, y0 + 4, cz - 3], "minecraft:chiseled_stone_bricks");
                    b.set([x, y0 + 5, cz - 3], "minecraft:soul_lantern[hanging=false]");
                }
            }
        }
        Theme::Mine => {
            // Timber supports along the walls.
            for x in [cx - h, cx + h] {
                b.fill([x, y0, cz], [x, y0 + 3, cz], "minecraft:spruce_log[axis=y]");
            }
            b.fill([cx - h, y0 + 4, cz], [cx + h, y0 + 4, cz], "minecraft:spruce_log[axis=x]");
            for _ in 0..2 {
                let p = spot(rng);
                b.set(p, *rng.pick(&["minecraft:rail[shape=north_south]", "minecraft:cobweb", "minecraft:barrel[facing=up]"]).unwrap_or(&AIR));
            }
        }
        Theme::Hideout => {
            for _ in 0..3 {
                let p = spot(rng);
                b.set(p, *rng.pick(&["minecraft:barrel[facing=up]", "minecraft:hay_block[axis=y]", "minecraft:crafting_table", "minecraft:red_carpet"]).unwrap_or(&AIR));
            }
            if r.boss {
                b.fill([cx - 2, y0, cz + h - 2], [cx + 2, y0, cz + h - 2], "minecraft:red_carpet");
            }
        }
    }
}

/// The entrance: a little stone gatehouse over a ladder shaft down to the start room.
fn shaft(b: &mut Build, y0: i32, theme: Theme, title: &str, rng: &mut Rng) {
    let stone: &[&str] = &["minecraft:stone_bricks", "minecraft:mossy_stone_bricks", "minecraft:cracked_stone_bricks"];
    // Gatehouse floor at 0, walls 1..3, a slab roof.
    b.fill([-3, 1, -2], [3, 4, 4], AIR);
    b.fill_mixed([-2, 0, -1], [2, 0, 3], stone, rng);
    for (x, z) in [(-2, -1), (2, -1), (-2, 3), (2, 3)] {
        b.fill_mixed([x, 1, z], [x, 3, z], stone, rng);
    }
    b.fill_mixed([-2, 1, -1], [2, 3, -1], stone, rng);
    b.fill([-2, 4, -1], [2, 4, 3], "minecraft:stone_brick_slab[type=bottom]");
    b.set([0, 3, 2], "minecraft:lantern[hanging=true]");
    b.sign([0, 2, 0], "minecraft:oak_wall_sign[facing=south]", &["", title, "Beware", ""]);
    // The shaft: a 3×3 column of stone around a ladder at (0, 1), from the room up to the floor.
    for y in y0..=0 {
        for (x, z) in [(-1, 0), (0, 0), (1, 0), (-1, 1), (1, 1), (-1, 2), (0, 2), (1, 2)] {
            if y > y0 + ROOM_H - 1 || z == 0 {
                b.set([x, y, z], *rng.pick(theme.walls()).unwrap_or(&"minecraft:stone"));
            }
        }
        b.set([0, y, 1], "minecraft:ladder[facing=south]");
    }
    // Open the hole in the gatehouse floor and over the start room.
    b.set([0, 0, 1], "minecraft:ladder[facing=south]");
    b.set([0, 1, 1], AIR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delves_have_a_boss_room_far_from_the_start() {
        for seed in 0..40u64 {
            let l = layout(seed);
            assert!(l.rooms.len() >= 5, "{seed}: {} rooms", l.rooms.len());
            assert_eq!(l.rooms.iter().filter(|r| r.boss).count(), 1);
            assert_eq!(l.corridors.len(), l.rooms.len() - 1, "a tree");
            let boss = l.boss_room();
            assert!(boss.center != l.rooms[0].center);
            // Rooms don't overlap.
            for (i, a) in l.rooms.iter().enumerate() {
                for b in &l.rooms[i + 1..] {
                    let gap = (a.center[0] - b.center[0]).abs().max((a.center[1] - b.center[1]).abs());
                    assert!(gap >= a.half + b.half + 3, "{seed}: rooms too close");
                }
            }
            assert_eq!(boss_spot(seed), [boss.center[0], FLOOR_Y, boss.center[1]]);
        }
    }

    #[test]
    fn builds_reach_from_the_surface_to_the_rooms() {
        let b = build(7, 70, "the Hollow Crypt");
        let (lo, hi) = b.bounds().unwrap();
        assert_eq!(lo[1], FLOOR_Y - 70 - 1);
        assert!(hi[1] >= 4);
        // A ladder all the way down.
        for y in (FLOOR_Y - 70)..=0 {
            assert!(b.blocks.iter().any(|(p, s)| *p == [0, y, 1] && s.starts_with("minecraft:ladder")), "no ladder at {y}");
        }
        assert!(!b.chests.is_empty() && !b.spawns.is_empty());
        assert!(name(7).starts_with("the "));
        // The chest list matches where the build puts them, at absolute heights.
        let listed = chests(7);
        assert_eq!(listed.len(), b.chests.len());
        assert!(listed.iter().all(|(p, block, _)| p[1] == FLOOR_Y && block.starts_with("minecraft:chest")));
        let b2 = build(7, 90, "x");
        for (p, _, table) in &listed {
            assert!(b2.chests.iter().any(|c| c.pos == [p[0], p[1] - 90, p[2]] && c.loot_table == *table));
        }
    }
}
