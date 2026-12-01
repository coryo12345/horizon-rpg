//! The quest journal's layout: active quests down the left, the selected one's details on the
//! right, with Pin and Abandon buttons beneath.
use super::Rect;
use super::character::{PANEL_H, PANEL_W};
use crate::rpg::quest::MAX_ACTIVE;

const PAD: f32 = 8.0;
pub const HEADER_H: f32 = 22.0;
pub const ROW_H: f32 = 22.0;
const LIST_W: f32 = 120.0;
const BUTTON_W: f32 = 56.0;
const BUTTON_H: f32 = 14.0;

#[derive(Clone, Debug, PartialEq)]
pub struct JournalLayout {
    pub panel: Rect,
    pub header: Rect,
    pub rows: Vec<Rect>,
    pub details: Rect,
    pub pin: Rect,
    pub abandon: Rect,
}

impl JournalLayout {
    pub fn new(size: [f32; 2]) -> Self {
        let w = PANEL_W.min(size[0] - 8.0).max(220.0);
        let h = PANEL_H.min(size[1] - 8.0).max(150.0);
        let panel = Rect::centered(size, w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let top = header.bottom() + 2.0;
        let rows = (0..MAX_ACTIVE).map(|i| Rect::new(inner.x, top + i as f32 * ROW_H, LIST_W, ROW_H - 2.0)).collect();
        let x = inner.x + LIST_W + PAD;
        let details = Rect::new(x, top, inner.right() - x, inner.bottom() - top - BUTTON_H - 4.0);
        let by = inner.bottom() - BUTTON_H;
        let abandon = Rect::new(inner.right() - BUTTON_W, by, BUTTON_W, BUTTON_H);
        let pin = Rect::new(abandon.x - BUTTON_W - 4.0, by, BUTTON_W, BUTTON_H);
        Self { panel, header, rows, details, pin, abandon }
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
        let l = JournalLayout::new([427.0, 240.0]);
        assert!(l.rows.last().unwrap().bottom() <= l.panel.bottom());
        assert!(l.pin.right() < l.abandon.x && l.abandon.right() <= l.panel.right());
        assert!(l.details.bottom() < l.pin.y);
        let r = l.rows[3];
        assert_eq!(l.row_at([r.x + 2.0, r.y + 2.0]), Some(3));
    }
}
