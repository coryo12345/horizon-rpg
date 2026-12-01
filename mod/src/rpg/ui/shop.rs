//! The shop screen's layout: what the trader sells on the left, what they'd buy from you on
//! the right, your purse in the header.
use super::Rect;
use super::character::{PANEL_H, PANEL_W};
use crate::rpg::economy::shop::MAX_STOCK;

const PAD: f32 = 8.0;
pub const HEADER_H: f32 = 22.0;
/// The column captions under the header.
pub const CAPTION_H: f32 = 12.0;
pub const ROW_H: f32 = 18.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ShopLayout {
    pub panel: Rect,
    pub header: Rect,
    pub buy_caption: Rect,
    pub sell_caption: Rect,
    pub buy: Vec<Rect>,
    pub sell: Vec<Rect>,
}

impl ShopLayout {
    pub fn new(size: [f32; 2]) -> Self {
        let w = PANEL_W.min(size[0] - 8.0).max(240.0);
        let h = PANEL_H.min(size[1] - 8.0).max(150.0);
        let panel = Rect::centered(size, w, h);
        let inner = panel.inset(PAD);
        let header = Rect::new(inner.x, inner.y, inner.w, HEADER_H);
        let col_w = ((inner.w - PAD) / 2.0).floor();
        let top = header.bottom() + 2.0;
        let buy_caption = Rect::new(inner.x, top, col_w, CAPTION_H);
        let sell_caption = Rect::new(inner.x + col_w + PAD, top, col_w, CAPTION_H);
        let rows_top = top + CAPTION_H;
        let fit = (((inner.bottom() - rows_top) / ROW_H).floor() as usize).min(MAX_STOCK);
        let col = |x: f32| (0..fit).map(|i| Rect::new(x, rows_top + i as f32 * ROW_H, col_w, ROW_H - 1.0)).collect();
        Self { panel, header, buy_caption, sell_caption, buy: col(buy_caption.x), sell: col(sell_caption.x) }
    }

    pub fn buy_at(&self, p: [f32; 2]) -> Option<usize> {
        self.buy.iter().position(|r| r.contains(p))
    }

    pub fn sell_at(&self, p: [f32; 2]) -> Option<usize> {
        self.sell.iter().position(|r| r.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits() {
        let l = ShopLayout::new([427.0, 240.0]);
        assert!(l.buy.len() >= 9, "{}", l.buy.len());
        assert!(l.buy.last().unwrap().bottom() <= l.panel.bottom());
        assert!(l.buy[0].right() < l.sell[0].x);
        let r = l.sell[2];
        assert_eq!(l.sell_at([r.x + 1.0, r.y + 1.0]), Some(2));
        assert_eq!(l.buy_at([r.x + 1.0, r.y + 1.0]), None);
    }
}
