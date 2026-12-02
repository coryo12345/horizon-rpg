//! The loadout page: the five bar slots across the top, every ability and spell below as tiles
//! (pick one, then a slot), and the hovered or picked one's details at the bottom.
use super::Rect;
use super::character::{PANEL_H, PANEL_W};

const PAD: f32 = 8.0;
pub const HEADER_H: f32 = 22.0;
pub const SLOT: f32 = 26.0;
const SLOT_GAP: f32 = 8.0;
pub const TILE: f32 = 18.0;
const TILE_GAP: f32 = 2.0;
const DETAIL_H: f32 = 40.0;

#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutLayout {
    pub panel: Rect,
    pub header: Rect,
    pub slots: Vec<Rect>,
    /// The bar's page tabs (I, II, III), in a row left of the slots.
    pub pages: Vec<Rect>,
    /// Where tiles go (each section's caption takes a line).
    pub grid: Rect,
    pub detail: Rect,
}

impl LoadoutLayout {
    pub fn new(size: [f32; 2], slots: usize) -> Self {
        let w = PANEL_W.min(size[0] - 8.0).max(220.0);
        let h = PANEL_H.min(size[1] - 8.0).max(160.0);
        let panel = Rect::centered(size, w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let row_w = slots as f32 * SLOT + (slots.saturating_sub(1)) as f32 * SLOT_GAP;
        let x0 = (inner.x + (inner.w - row_w) / 2.0).floor();
        let top = header.bottom() + 2.0;
        let slots = (0..slots).map(|i| Rect::new(x0 + i as f32 * (SLOT + SLOT_GAP), top, SLOT, SLOT)).collect();
        let n = crate::rpg::abilities::BAR_PAGES;
        let pages = (0..n).map(|i| Rect::new(x0 - 2.0 * SLOT_GAP - 18.0 * (n - i) as f32 + 2.0, top + 5.0, 16.0, 16.0)).collect();
        let detail = Rect::new(inner.x, inner.bottom() - DETAIL_H, inner.w, DETAIL_H);
        let grid_top = top + SLOT + 6.0;
        let grid = Rect::new(inner.x, grid_top, inner.w, detail.y - 4.0 - grid_top);
        Self { panel, header, slots, pages, grid, detail }
    }

    /// Tiles per row.
    pub fn columns(&self) -> usize {
        ((self.grid.w + TILE_GAP) / (TILE + TILE_GAP)).floor().max(1.0) as usize
    }

    /// Lays out sections of `counts` tiles each, each under a 10-pixel caption. Returns each
    /// section's caption position and its tiles.
    pub fn sections(&self, counts: &[usize]) -> Vec<([f32; 2], Vec<Rect>)> {
        let cols = self.columns();
        let mut y = self.grid.y;
        let mut out = Vec::new();
        for &n in counts {
            let caption = [self.grid.x, y];
            y += 10.0;
            let tiles = (0..n)
                .map(|i| Rect::new(self.grid.x + (i % cols) as f32 * (TILE + TILE_GAP), y + (i / cols) as f32 * (TILE + TILE_GAP), TILE, TILE))
                .collect();
            y += n.div_ceil(cols) as f32 * (TILE + TILE_GAP) + 2.0;
            out.push((caption, tiles));
        }
        out
    }

    pub fn slot_at(&self, p: [f32; 2]) -> Option<usize> {
        self.slots.iter().position(|r| r.contains(p))
    }

    pub fn page_at(&self, p: [f32; 2]) -> Option<usize> {
        self.pages.iter().position(|r| r.contains(p))
    }
}

/// The side tabs that switch between the mod's pages: a column left of the panel.
pub fn tabs(panel: Rect, n: usize) -> Vec<Rect> {
    (0..n).map(|i| Rect::new(panel.x - 24.0, panel.y + 4.0 + i as f32 * 24.0, 22.0, 22.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_everything() {
        let l = LoadoutLayout::new([427.0, 240.0], 5);
        assert_eq!(l.slots.len(), 5);
        assert!(l.slots[4].right() <= l.panel.right() && l.slots[0].x >= l.panel.x);
        let secs = l.sections(&[crate::rpg::abilities::Ability::ALL.len(), crate::rpg::magic::Spell::ALL.len()]);
        let last = secs[1].1.last().unwrap();
        assert!(last.bottom() <= l.detail.y, "{} > {}", last.bottom(), l.detail.y);
        assert_eq!(l.slot_at([l.slots[2].x + 1.0, l.slots[2].y + 1.0]), Some(2));
        assert_eq!(l.page_at([l.pages[1].x + 1.0, l.pages[1].y + 1.0]), Some(1));
        assert!(l.pages[0].x > l.panel.x && l.pages.last().unwrap().right() < l.slots[0].x);
        let t = tabs(l.panel, 4);
        assert!(t[0].x >= 0.0 && t[3].bottom() <= 240.0);
    }
}
