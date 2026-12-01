//! What the planner knows about the land: a coarse grid of heights and water, sampled once
//! through a [`TerrainSampler`] (the game's noise in play, fake terrain in tests).
use crate::rpg::util::noise::fbm2;

/// A source of terrain facts at any column. In game this wraps the chunk generator's
/// `base_height` queries, which are deterministic for the seed.
pub trait TerrainSampler {
    /// The first free block above the surface (heightmap `WORLD_SURFACE`).
    fn surface(&mut self, x: i32, z: i32) -> i32;
    /// Whether the column's surface is water (ocean, river, lake).
    fn is_water(&mut self, x: i32, z: i32) -> bool;
    fn sea_level(&self) -> i32;
}

/// Heights and water on a square grid of cells, centred on the origin.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainGrid {
    /// Block coordinate of cell (0, 0)'s centre.
    pub origin: [i32; 2],
    /// Cell size in blocks.
    pub cell: i32,
    /// Cells per side.
    pub size: usize,
    pub height: Vec<i32>,
    pub water: Vec<bool>,
    pub sea_level: i32,
}

impl TerrainGrid {
    /// Samples a `(2·radius / cell + 1)²` grid around the origin.
    pub fn sample(sampler: &mut dyn TerrainSampler, radius: i32, cell: i32) -> Self {
        let size = (2 * radius / cell + 1) as usize;
        let origin = [-radius, -radius];
        let mut height = Vec::with_capacity(size * size);
        let mut water = Vec::with_capacity(size * size);
        for cz in 0..size {
            for cx in 0..size {
                let x = origin[0] + cx as i32 * cell;
                let z = origin[1] + cz as i32 * cell;
                height.push(sampler.surface(x, z));
                water.push(sampler.is_water(x, z));
            }
        }
        Self { origin, cell, size, height, water, sea_level: sampler.sea_level() }
    }

    pub fn idx(&self, c: [usize; 2]) -> usize {
        c[1] * self.size + c[0]
    }

    pub fn in_bounds(&self, c: [i64; 2]) -> bool {
        c[0] >= 0 && c[1] >= 0 && (c[0] as usize) < self.size && (c[1] as usize) < self.size
    }

    /// The block position of a cell's centre.
    pub fn center(&self, c: [usize; 2]) -> [i32; 2] {
        [self.origin[0] + c[0] as i32 * self.cell, self.origin[1] + c[1] as i32 * self.cell]
    }

    /// The cell nearest a block position.
    pub fn cell_of(&self, p: [i32; 2]) -> Option<[usize; 2]> {
        let cx = ((p[0] - self.origin[0]) as f64 / self.cell as f64).round() as i64;
        let cz = ((p[1] - self.origin[1]) as f64 / self.cell as f64).round() as i64;
        self.in_bounds([cx, cz]).then_some([cx as usize, cz as usize])
    }

    pub fn h(&self, c: [usize; 2]) -> i32 {
        self.height[self.idx(c)]
    }

    pub fn is_water(&self, c: [usize; 2]) -> bool {
        self.water[self.idx(c)]
    }

    pub fn is_land(&self, c: [usize; 2]) -> bool {
        !self.is_water(c)
    }

    /// The largest height step from a cell to its 8 neighbours.
    pub fn slope(&self, c: [usize; 2]) -> i32 {
        let h = self.h(c);
        self.neighbours(c).map(|n| (self.h(n) - h).abs()).max().unwrap_or(0)
    }

    /// In-bounds 8-neighbours of a cell.
    pub fn neighbours(&self, c: [usize; 2]) -> impl Iterator<Item = [usize; 2]> + '_ {
        let (x, z) = (c[0] as i64, c[1] as i64);
        [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]
            .into_iter()
            .map(move |(dx, dz)| [x + dx, z + dz])
            .filter(|n| self.in_bounds(*n))
            .map(|n| [n[0] as usize, n[1] as usize])
    }

    /// Fraction of land among the cells within `r` cells of `c` (a square).
    pub fn land_fraction(&self, c: [usize; 2], r: i64) -> f64 {
        let (mut land, mut total) = (0, 0);
        for dz in -r..=r {
            for dx in -r..=r {
                let n = [c[0] as i64 + dx, c[1] as i64 + dz];
                if self.in_bounds(n) {
                    total += 1;
                    if self.is_land([n[0] as usize, n[1] as usize]) {
                        land += 1;
                    }
                }
            }
        }
        if total == 0 { 0.0 } else { land as f64 / total as f64 }
    }

    /// Whether any water lies within `r` cells.
    pub fn near_water(&self, c: [usize; 2], r: i64) -> bool {
        self.land_fraction(c, r) < 1.0
    }

    /// Mean absolute height deviation in a `(2r+1)²` window: low means flat ground.
    pub fn roughness(&self, c: [usize; 2], r: i64) -> f64 {
        let h0 = self.h(c) as f64;
        let mut sum = 0.0;
        let mut n: f64 = 0.0;
        for dz in -r..=r {
            for dx in -r..=r {
                let p = [c[0] as i64 + dx, c[1] as i64 + dz];
                if self.in_bounds(p) {
                    sum += (self.h([p[0] as usize, p[1] as usize]) as f64 - h0).abs();
                    n += 1.0;
                }
            }
        }
        sum / n.max(1.0)
    }

    /// Every cell, row by row.
    pub fn cells(&self) -> impl Iterator<Item = [usize; 2]> + '_ {
        (0..self.size).flat_map(move |z| (0..self.size).map(move |x| [x, z]))
    }
}

/// Noise terrain for tests and the map preview: continents, hills and a few rivers' worth of
/// lowlands, sea level 63.
pub struct FakeTerrain {
    pub seed: u64,
}

impl FakeTerrain {
    fn height_f(&self, x: i32, z: i32) -> f64 {
        let (x, z) = (x as f64, z as f64);
        let continent = fbm2(self.seed, x, z, 1400.0, 3, 0.5);
        let hills = fbm2(self.seed ^ 0xA5A5, x, z, 220.0, 4, 0.5);
        let ridges = 1.0 - fbm2(self.seed ^ 0x5151, x, z, 500.0, 2, 0.5).abs() * 2.0;
        64.0 + continent * 55.0 + 4.0 + hills * 14.0 + ridges.max(0.0) * 18.0 * continent.max(0.0)
    }
}

impl TerrainSampler for FakeTerrain {
    fn surface(&mut self, x: i32, z: i32) -> i32 {
        (self.height_f(x, z).round() as i32).max(self.sea_level())
    }
    fn is_water(&mut self, x: i32, z: i32) -> bool {
        self.height_f(x, z) < self.sea_level() as f64
    }
    fn sea_level(&self) -> i32 {
        63
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_geometry() {
        let mut t = FakeTerrain { seed: 3 };
        let g = TerrainGrid::sample(&mut t, 256, 32);
        assert_eq!(g.size, 17);
        assert_eq!(g.center([0, 0]), [-256, -256]);
        assert_eq!(g.center([8, 8]), [0, 0]);
        assert_eq!(g.cell_of([0, 0]), Some([8, 8]));
        assert_eq!(g.cell_of([15, -17]), Some([8, 7]));
        assert_eq!(g.cell_of([9999, 0]), None);
        assert_eq!(g.neighbours([0, 0]).count(), 3);
        assert_eq!(g.neighbours([5, 5]).count(), 8);
    }

    #[test]
    fn fake_terrain_has_land_and_sea() {
        let mut t = FakeTerrain { seed: 11 };
        let g = TerrainGrid::sample(&mut t, 1536, 32);
        let land = g.cells().filter(|c| g.is_land(*c)).count() as f64 / (g.size * g.size) as f64;
        assert!((0.3..0.95).contains(&land), "land fraction {land}");
    }
}
