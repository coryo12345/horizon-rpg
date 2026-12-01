//! The dialogue screen's layout: a wide panel in the lower half of the screen with the
//! speaker's name and title, what they say, and the answers below.
use super::Rect;

const PAD: f32 = 8.0;
const W: f32 = 320.0;
pub const HEADER_H: f32 = 22.0;
pub const LINE_H: f32 = 10.0;
pub const CHOICE_H: f32 = 14.0;
/// How many lines of speech fit.
pub const MAX_LINES: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct DialogueLayout {
    pub panel: Rect,
    pub header: Rect,
    pub text: Rect,
    pub choices: Vec<Rect>,
}

impl DialogueLayout {
    pub fn new(size: [f32; 2], choices: usize) -> Self {
        let w = W.min(size[0] - 8.0).max(160.0);
        let text_h = LINE_H * MAX_LINES as f32;
        let h = PAD * 2.0 + HEADER_H + text_h + 6.0 + CHOICE_H * choices as f32;
        let panel = Rect::new((size[0] - w) / 2.0, (size[1] - h - 12.0).max(4.0), w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let text = Rect::new(inner.x, header.bottom(), inner.w, text_h);
        let top = text.bottom() + 6.0;
        let choices = (0..choices).map(|i| Rect::new(inner.x, top + i as f32 * CHOICE_H, inner.w, CHOICE_H - 1.0)).collect();
        Self { panel, header, text, choices }
    }

    pub fn choice_at(&self, p: [f32; 2]) -> Option<usize> {
        self.choices.iter().position(|r| r.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_and_hits() {
        let l = DialogueLayout::new([480.0, 270.0], 5);
        assert!(l.panel.bottom() <= 270.0 && l.panel.y >= 0.0);
        assert!(l.choices.last().unwrap().bottom() <= l.panel.bottom());
        let c = l.choices[2];
        assert_eq!(l.choice_at([c.x + 5.0, c.y + 5.0]), Some(2));
        assert_eq!(l.choice_at([0.0, 0.0]), None);
    }
}
