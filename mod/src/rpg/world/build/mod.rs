//! Building blocks: a tiny voxel builder whose output is a list of block-state strings at
//! positions relative to an origin. Generators are pure functions of small parameters, so a
//! structure piece can rebuild its blocks exactly from what it saved.
//!
//! Local coordinates: `y = 0` is the floor layer (it replaces the ground's top block), `y = 1`
//! is the first air above it. `+z` is "south", `+x` is "east".
pub mod features;

use crate::rpg::util::rng::Rng;

/// A block-state string: `minecraft:oak_stairs[facing=north,half=bottom]`.
pub type BlockStr = &'static str;

/// Text for a sign at a position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignText {
    pub pos: [i32; 3],
    pub lines: Vec<String>,
}

/// A chest to fill from a loot table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LootChest {
    pub pos: [i32; 3],
    pub loot_table: &'static str,
}

/// A mob placed with the structure (persistent, so it stays).
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub pos: [f64; 3],
    pub kind: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Build {
    pub blocks: Vec<([i32; 3], BlockStr)>,
    pub signs: Vec<SignText>,
    pub chests: Vec<LootChest>,
    pub spawns: Vec<Spawn>,
}

impl Build {
    pub fn set(&mut self, p: [i32; 3], b: BlockStr) {
        self.blocks.push((p, b));
    }

    /// Fills the box between two corners (inclusive).
    pub fn fill(&mut self, a: [i32; 3], b: [i32; 3], block: BlockStr) {
        for y in a[1].min(b[1])..=a[1].max(b[1]) {
            for z in a[2].min(b[2])..=a[2].max(b[2]) {
                for x in a[0].min(b[0])..=a[0].max(b[0]) {
                    self.set([x, y, z], block);
                }
            }
        }
    }

    /// The walls of a box (no floor or ceiling).
    pub fn walls(&mut self, a: [i32; 3], b: [i32; 3], block: BlockStr) {
        let (x0, x1, z0, z1) = (a[0].min(b[0]), a[0].max(b[0]), a[2].min(b[2]), a[2].max(b[2]));
        for y in a[1].min(b[1])..=a[1].max(b[1]) {
            for x in x0..=x1 {
                self.set([x, y, z0], block);
                self.set([x, y, z1], block);
            }
            for z in z0..=z1 {
                self.set([x0, y, z], block);
                self.set([x1, y, z], block);
            }
        }
    }

    /// A filled disc on one layer.
    pub fn disc(&mut self, c: [i32; 3], r: f64, block: BlockStr) {
        let ri = r.ceil() as i32;
        for dz in -ri..=ri {
            for dx in -ri..=ri {
                if ((dx * dx + dz * dz) as f64) <= r * r + 0.5 {
                    self.set([c[0] + dx, c[1], c[2] + dz], block);
                }
            }
        }
    }

    /// Places blocks from `choices` at random per position (weathered stone, mixed paving).
    pub fn fill_mixed(&mut self, a: [i32; 3], b: [i32; 3], choices: &[BlockStr], rng: &mut Rng) {
        for y in a[1].min(b[1])..=a[1].max(b[1]) {
            for z in a[2].min(b[2])..=a[2].max(b[2]) {
                for x in a[0].min(b[0])..=a[0].max(b[0]) {
                    let block = *rng.pick(choices).unwrap_or(&"minecraft:stone");
                    self.set([x, y, z], block);
                }
            }
        }
    }

    pub fn sign(&mut self, pos: [i32; 3], block: BlockStr, lines: &[&str]) {
        self.set(pos, block);
        self.signs.push(SignText { pos, lines: lines.iter().map(|l| l.to_string()).collect() });
    }

    pub fn chest(&mut self, pos: [i32; 3], block: BlockStr, loot_table: &'static str) {
        self.set(pos, block);
        self.chests.push(LootChest { pos, loot_table });
    }

    /// A mob standing on the block at `pos` (its feet at `pos.y`).
    pub fn spawn(&mut self, pos: [i32; 3], kind: &'static str) {
        self.spawns.push(Spawn { pos: [pos[0] as f64 + 0.5, pos[1] as f64, pos[2] as f64 + 0.5], kind });
    }

    /// The inclusive bounds of everything placed.
    pub fn bounds(&self) -> Option<([i32; 3], [i32; 3])> {
        let first = self.blocks.first()?.0;
        let (mut lo, mut hi) = (first, first);
        for (p, _) in &self.blocks {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        Some((lo, hi))
    }

    /// Moves everything by `d`.
    pub fn translate(&mut self, d: [i32; 3]) {
        let mv = |p: &mut [i32; 3]| {
            for i in 0..3 {
                p[i] += d[i];
            }
        };
        for (p, _) in &mut self.blocks {
            mv(p);
        }
        for s in &mut self.signs {
            mv(&mut s.pos);
        }
        for c in &mut self.chests {
            mv(&mut c.pos);
        }
        for s in &mut self.spawns {
            for i in 0..3 {
                s.pos[i] += d[i] as f64;
            }
        }
    }
}

/// The dye colour name closest to an RGB colour, for wool, banners and candles.
pub fn nearest_dye(rgb: u32) -> &'static str {
    const DYES: [(&str, u32); 16] = [
        ("white", 0xE9ECEC),
        ("orange", 0xF07613),
        ("magenta", 0xBD44B3),
        ("light_blue", 0x3AAFD9),
        ("yellow", 0xF8C627),
        ("lime", 0x70B919),
        ("pink", 0xED8DAC),
        ("gray", 0x3E4447),
        ("light_gray", 0x8E8E86),
        ("cyan", 0x158991),
        ("purple", 0x792AAC),
        ("blue", 0x35399D),
        ("brown", 0x724728),
        ("green", 0x546D1B),
        ("red", 0xA12722),
        ("black", 0x141519),
    ];
    let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as i32;
    DYES.iter()
        .min_by_key(|(_, d)| {
            (ch(rgb, 16) - ch(*d, 16)).pow(2) + (ch(rgb, 8) - ch(*d, 8)).pow(2) + (ch(rgb, 0) - ch(*d, 0)).pow(2)
        })
        .map_or("white", |(n, _)| n)
}

/// Wool of a dye colour, as a static block string.
pub fn wool(dye: &str) -> BlockStr {
    match dye {
        "orange" => "minecraft:orange_wool",
        "magenta" => "minecraft:magenta_wool",
        "light_blue" => "minecraft:light_blue_wool",
        "yellow" => "minecraft:yellow_wool",
        "lime" => "minecraft:lime_wool",
        "pink" => "minecraft:pink_wool",
        "gray" => "minecraft:gray_wool",
        "light_gray" => "minecraft:light_gray_wool",
        "cyan" => "minecraft:cyan_wool",
        "purple" => "minecraft:purple_wool",
        "blue" => "minecraft:blue_wool",
        "brown" => "minecraft:brown_wool",
        "green" => "minecraft:green_wool",
        "red" => "minecraft:red_wool",
        "black" => "minecraft:black_wool",
        _ => "minecraft:white_wool",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_shapes() {
        let mut b = Build::default();
        b.fill([0, 0, 0], [2, 1, 2], "minecraft:stone");
        assert_eq!(b.blocks.len(), 18);
        b.translate([10, 0, 0]);
        assert_eq!(b.bounds(), Some(([10, 0, 0], [12, 1, 2])));
        let mut w = Build::default();
        w.walls([0, 0, 0], [4, 0, 4], "minecraft:stone");
        assert_eq!(w.blocks.len(), 20); // corners counted twice, harmless
        assert_eq!(nearest_dye(0xA12722), "red");
        assert_eq!(nearest_dye(0x1B3A8E), "blue");
        assert_eq!(wool("green"), "minecraft:green_wool");
    }
}
