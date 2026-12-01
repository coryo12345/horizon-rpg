//! The character sheet's layout: a list of skills on the left, the selected skill's details on
//! the right.
use super::Rect;
use crate::rpg::skills::Skill;

pub const PANEL_W: f32 = 340.0;
pub const PANEL_H: f32 = 232.0;
const PAD: f32 = 8.0;
const HEADER_H: f32 = 22.0;
pub const ROW_H: f32 = 13.0;
const LIST_W: f32 = 150.0;

#[derive(Clone, Debug, PartialEq)]
pub struct CharacterLayout {
    pub panel: Rect,
    pub header: Rect,
    /// One row per skill, in [`Skill::ALL`] order.
    pub rows: Vec<Rect>,
    pub detail: Rect,
}

impl CharacterLayout {
    /// Lays the sheet out in a screen of `size` GUI pixels. Small screens shrink the panel to
    /// fit; rows keep their height.
    pub fn new(size: [f32; 2]) -> Self {
        let w = PANEL_W.min(size[0] - 8.0).max(200.0);
        let h = PANEL_H.min(size[1] - 8.0).max(120.0);
        let panel = Rect::centered(size, w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let list_top = header.bottom() + 2.0;
        let rows = (0..Skill::COUNT)
            .map(|i| Rect::new(inner.x, list_top + i as f32 * ROW_H, LIST_W, ROW_H - 1.0))
            .collect();
        let detail_x = inner.x + LIST_W + PAD;
        let detail = Rect::new(detail_x, list_top, inner.right() - detail_x, inner.bottom() - list_top);
        Self { panel, header, rows, detail }
    }

    /// The skill row under a point.
    pub fn skill_at(&self, p: [f32; 2]) -> Option<Skill> {
        self.rows.iter().position(|r| r.contains(p)).map(|i| Skill::ALL[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fits_and_hits() {
        let l = CharacterLayout::new([480.0, 270.0]);
        assert_eq!(l.rows.len(), Skill::COUNT);
        assert!(l.rows.last().unwrap().bottom() <= l.panel.bottom());
        assert!(l.detail.x > l.rows[0].right());
        let mid = [l.rows[3].x + 5.0, l.rows[3].y + 5.0];
        assert_eq!(l.skill_at(mid), Some(Skill::ALL[3]));
        assert_eq!(l.skill_at([0.0, 0.0]), None);
    }
}
