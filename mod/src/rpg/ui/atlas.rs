//! The Map & Journal page: quests down the left with the selected one's details, the map on the
//! right with zoom buttons, as a modern RPG's quest log and map in one.
use super::Rect;
use super::character::{PANEL_H, PANEL_W};
use crate::rpg::quest::MAX_ACTIVE;

const PAD: f32 = 8.0;
pub const HEADER_H: f32 = 22.0;
pub const ROW_H: f32 = 19.0;
pub const LIST_W: f32 = 112.0;
const BUTTON_H: f32 = 13.0;

#[derive(Clone, Debug, PartialEq)]
pub struct AtlasLayout {
    pub panel: Rect,
    pub header: Rect,
    pub rows: Vec<Rect>,
    pub detail: Rect,
    pub track: Rect,
    pub abandon: Rect,
    pub map: Rect,
    pub zoom_in: Rect,
    pub zoom_out: Rect,
    pub recenter: Rect,
}

impl AtlasLayout {
    pub fn new(size: [f32; 2]) -> Self {
        let w = PANEL_W.min(size[0] - 8.0).max(240.0);
        let h = PANEL_H.min(size[1] - 8.0).max(160.0);
        let panel = Rect::centered(size, w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let top = header.bottom() + 2.0;
        let rows: Vec<Rect> = (0..MAX_ACTIVE).map(|i| Rect::new(inner.x, top + i as f32 * ROW_H, LIST_W, ROW_H - 1.0)).collect();
        let list_bottom = top + MAX_ACTIVE as f32 * ROW_H;
        let bw = (LIST_W - 4.0) / 2.0;
        let by = inner.bottom() - BUTTON_H;
        let track = Rect::new(inner.x, by, bw, BUTTON_H);
        let abandon = Rect::new(inner.x + bw + 4.0, by, bw, BUTTON_H);
        let detail = Rect::new(inner.x, list_bottom + 2.0, LIST_W, by - 3.0 - (list_bottom + 2.0));
        let mx = inner.x + LIST_W + PAD;
        let map = Rect::new(mx, top, inner.right() - mx, inner.bottom() - top);
        let b = |i: f32| Rect::new(map.right() - 14.0, map.y + 2.0 + i * 14.0, 12.0, 12.0);
        Self { panel, header, rows, detail, track, abandon, map, zoom_in: b(0.0), zoom_out: b(1.0), recenter: b(2.0) }
    }

    pub fn row_at(&self, p: [f32; 2]) -> Option<usize> {
        self.rows.iter().position(|r| r.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits() {
        let l = AtlasLayout::new([427.0, 240.0]);
        assert!(l.map.w > 180.0 && l.map.h > 180.0, "{:?}", l.map);
        assert!(l.detail.h > 30.0, "{:?}", l.detail);
        assert!(l.rows.last().unwrap().bottom() <= l.detail.y);
        assert!(l.track.bottom() <= l.panel.bottom() && l.map.right() <= l.panel.right());
        assert!(l.map.contains([l.zoom_in.x, l.zoom_in.y]));
    }
}
