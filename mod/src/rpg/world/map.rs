//! Renders a plan to an RGB image: terrain, territories, roads, settlements and places. Used by
//! the map preview tool now and an in-game map later.
use super::plan::{PoiKind, RoadTier, SettlementKind, WorldPlan, dist};
use super::terrain::TerrainGrid;

pub struct Image {
    pub width: usize,
    pub height: usize,
    /// RGB, row by row.
    pub pixels: Vec<u8>,
}

impl Image {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![0; width * height * 3] }
    }

    fn set(&mut self, x: i64, y: i64, rgb: u32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let i = (y as usize * self.width + x as usize) * 3;
        self.pixels[i] = (rgb >> 16) as u8;
        self.pixels[i + 1] = (rgb >> 8) as u8;
        self.pixels[i + 2] = rgb as u8;
    }

    fn get(&self, x: usize, y: usize) -> u32 {
        let i = (y * self.width + x) * 3;
        ((self.pixels[i] as u32) << 16) | ((self.pixels[i + 1] as u32) << 8) | self.pixels[i + 2] as u32
    }

    fn disc(&mut self, cx: f64, cy: f64, r: f64, rgb: u32) {
        let ri = r.ceil() as i64;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                if (dx * dx + dy * dy) as f64 <= r * r {
                    self.set(cx as i64 + dx, cy as i64 + dy, rgb);
                }
            }
        }
    }

    /// Writes a binary PPM (P6).
    pub fn to_ppm(&self) -> Vec<u8> {
        let mut out = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        out.extend_from_slice(&self.pixels);
        out
    }
}

fn mix(a: u32, b: u32, t: f64) -> u32 {
    let ch = |s: u32| {
        let x = ((a >> s) & 0xFF) as f64;
        let y = ((b >> s) & 0xFF) as f64;
        ((x + (y - x) * t).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

/// Renders the plan at `blocks_per_px` blocks per pixel.
pub fn render(plan: &WorldPlan, grid: &TerrainGrid, blocks_per_px: i32) -> Image {
    let size = (2 * plan.radius / blocks_per_px) as usize;
    let mut img = Image::new(size, size);
    let to_px = |p: [i32; 2]| (((p[0] + plan.radius) / blocks_per_px) as f64, ((p[1] + plan.radius) / blocks_per_px) as f64);

    // Terrain, shaded by height, tinted by territory.
    for y in 0..size {
        for x in 0..size {
            let p = [x as i32 * blocks_per_px - plan.radius, y as i32 * blocks_per_px - plan.radius];
            let Some(c) = grid.cell_of(p) else { continue };
            let rgb = if grid.is_water(c) {
                0x2D5C9A
            } else {
                let h = (grid.h(c) - grid.sea_level).clamp(0, 80) as f64 / 80.0;
                let base = if h < 0.5 { mix(0x5E9A48, 0x8A9A58, h * 2.0) } else { mix(0x8A9A58, 0xD8D8D0, (h - 0.5) * 2.0) };
                let owner = plan
                    .kingdoms
                    .iter()
                    .map(|k| (k, dist(plan.settlements[k.capital as usize].center, p)))
                    .filter(|(_, d)| *d < plan.radius as f64 * 0.6)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                match owner {
                    Some((k, _)) => mix(base, k.colors[0], 0.18),
                    None => base,
                }
            };
            img.set(x as i64, y as i64, rgb);
        }
    }

    // Roads: lesser first, so highways draw on top.
    let mut roads: Vec<_> = plan.roads.iter().collect();
    roads.sort_by_key(|r| std::cmp::Reverse(r.tier));
    for road in roads {
        let (color, r) = match road.tier {
            RoadTier::Highway => (0x3A3A3A, 1.6),
            RoadTier::Road => (0x8A6A3A, 1.1),
            RoadTier::Trail => (0xC8A870, 0.7),
        };
        for w in road.path.windows(2) {
            let (a, b) = (to_px(w[0]), to_px(w[1]));
            let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * 2.0).ceil().max(1.0) as i32;
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                img.disc(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, color);
            }
        }
    }

    // Places along the roads.
    for poi in &plan.pois {
        let (x, y) = to_px(poi.pos);
        let color = match poi.kind {
            PoiKind::Inn => 0xF0A030,
            PoiKind::Waystone => 0x60D0F0,
            PoiKind::BanditCamp => 0xE03030,
            PoiKind::Watchtower => 0x707070,
            PoiKind::Shrine => 0xF0F0A0,
            PoiKind::MerchantCamp => 0x30C060,
            PoiKind::Ruin => 0x9A7A9A,
            PoiKind::Farmstead => 0xC0E060,
            PoiKind::Signpost | PoiKind::Well => 0xFFFFFF,
        };
        img.disc(x, y, 2.2, 0x000000);
        img.disc(x, y, 1.5, color);
    }

    // Settlements: a ring in the kingdom's colours, sized by kind.
    for s in &plan.settlements {
        let k = &plan.kingdoms[s.kingdom as usize];
        let (x, y) = to_px(s.center);
        let r = (s.radius / blocks_per_px) as f64;
        img.disc(x, y, r + 1.5, 0x101010);
        img.disc(x, y, r, mix(k.colors[0], 0xFFFFFF, 0.35));
        if s.kind == SettlementKind::Capital {
            img.disc(x, y, r * 0.45, k.colors[1]);
        }
        if s.starter {
            img.disc(x, y, r * 0.4, 0xFFFFFF);
        }
    }

    // Spawn: a small white cross.
    let (sx, sy) = to_px([0, 0]);
    for d in -4..=4 {
        img.set(sx as i64 + d, sy as i64, 0xFFFFFF);
        img.set(sx as i64, sy as i64 + d, 0xFFFFFF);
    }
    let _ = img.get(0, 0);
    img
}
