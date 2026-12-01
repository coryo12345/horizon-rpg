//! Drawing helpers shared by the mod's screens and HUD.
use crate::rpg::ui::{Rect, argb};
use mod_api::DrawContext;

pub const PANEL_BG: u32 = 0xE012_1018;
pub const PANEL_EDGE: u32 = 0xFF6B5A3A;
pub const PANEL_EDGE_LIGHT: u32 = 0xFFB89B5E;
pub const ROW_HOVER: u32 = 0x40FF_FFFF;
pub const ROW_SELECTED: u32 = 0x60C8A35A;
pub const TEXT: u32 = 0xFFE8E2D0;
pub const TEXT_DIM: u32 = 0xFF9A927E;
pub const GOLD: u32 = 0xFFF2C14E;

/// A framed panel: dark fill, a two-tone border.
pub fn panel(draw: &mut dyn DrawContext, r: Rect) {
    draw.fill_gradient(r.arr(), PANEL_BG, 0xE80A_080C);
    border(draw, r, PANEL_EDGE);
    border(draw, r.inset(1.0), 0x80000000);
    // Corner studs.
    for (x, y) in [(r.x, r.y), (r.right() - 3.0, r.y), (r.x, r.bottom() - 3.0), (r.right() - 3.0, r.bottom() - 3.0)] {
        draw.fill([x, y, 3.0, 3.0], PANEL_EDGE_LIGHT);
    }
}

/// A one-pixel border.
pub fn border(draw: &mut dyn DrawContext, r: Rect, color: u32) {
    draw.fill([r.x, r.y, r.w, 1.0], color);
    draw.fill([r.x, r.bottom() - 1.0, r.w, 1.0], color);
    draw.fill([r.x, r.y, 1.0, r.h], color);
    draw.fill([r.right() - 1.0, r.y, 1.0, r.h], color);
}

/// A horizontal progress bar filled to `fraction` in `rgb`.
pub fn progress_bar(draw: &mut dyn DrawContext, r: Rect, fraction: f64, rgb: u32) {
    draw.fill(r.arr(), 0xFF1E1A14);
    let filled = (r.w * fraction.clamp(0.0, 1.0) as f32).round();
    if filled > 0.0 {
        draw.fill_gradient([r.x, r.y, filled, r.h], argb(0xFF, lighten(rgb)), argb(0xFF, rgb));
    }
    border(draw, r, 0xFF000000);
}

/// Text with a shadow.
pub fn text(draw: &mut dyn DrawContext, s: &str, at: [f32; 2], color: u32) {
    draw.text(s, at, color, true);
}

/// Text right-aligned so it ends at `right`.
pub fn text_right(draw: &mut dyn DrawContext, s: &str, right: f32, y: f32, color: u32) {
    let w = draw.text_width(s);
    draw.text(s, [right - w, y], color, true);
}

/// Text centred on `cx`.
pub fn text_centered(draw: &mut dyn DrawContext, s: &str, cx: f32, y: f32, color: u32) {
    let w = draw.text_width(s);
    draw.text(s, [(cx - w / 2.0).floor(), y], color, true);
}

fn lighten(rgb: u32) -> u32 {
    let ch = |shift: u32| (((rgb >> shift) & 0xFF) + 0x30).min(0xFF) << shift;
    ch(16) | ch(8) | ch(0)
}
