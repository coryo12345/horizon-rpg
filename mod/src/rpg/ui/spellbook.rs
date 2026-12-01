//! The spellbook's layout: schools down the left, the selected school's spells on the right.
use super::Rect;
use super::character::{PANEL_H, PANEL_W};
use crate::rpg::magic::School;

const PAD: f32 = 8.0;
const HEADER_H: f32 = 22.0;
pub const SCHOOL_ROW_H: f32 = 18.0;
const LIST_W: f32 = 110.0;
/// Height of one spell entry on the right.
pub const SPELL_ROW_H: f32 = 40.0;

#[derive(Clone, Debug, PartialEq)]
pub struct SpellbookLayout {
    pub panel: Rect,
    pub header: Rect,
    pub schools: Vec<Rect>,
    pub spells: Rect,
}

impl SpellbookLayout {
    pub fn new(size: [f32; 2]) -> Self {
        let w = PANEL_W.min(size[0] - 8.0).max(200.0);
        let h = PANEL_H.min(size[1] - 8.0).max(120.0);
        let panel = Rect::centered(size, w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let top = header.bottom() + 2.0;
        let schools = (0..School::ALL.len())
            .map(|i| Rect::new(inner.x, top + i as f32 * SCHOOL_ROW_H, LIST_W, SCHOOL_ROW_H - 2.0))
            .collect();
        let x = inner.x + LIST_W + PAD;
        let spells = Rect::new(x, top, inner.right() - x, inner.bottom() - top);
        Self { panel, header, schools, spells }
    }

    pub fn school_at(&self, p: [f32; 2]) -> Option<School> {
        self.schools.iter().position(|r| r.contains(p)).map(|i| School::ALL[i])
    }

    /// The rectangle of the `i`th spell entry on the right.
    pub fn spell_row(&self, i: usize) -> Rect {
        Rect::new(self.spells.x, self.spells.y + i as f32 * SPELL_ROW_H, self.spells.w, SPELL_ROW_H - 3.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        let l = SpellbookLayout::new([427.0, 240.0]);
        assert_eq!(l.schools.len(), 7);
        assert!(l.schools.last().unwrap().bottom() <= l.panel.bottom());
        let p = [l.schools[2].x + 3.0, l.schools[2].y + 3.0];
        assert_eq!(l.school_at(p), Some(School::Storm));
        // Three spells (the most a school has) fit.
        assert!(l.spell_row(2).bottom() <= l.panel.bottom());
    }
}
