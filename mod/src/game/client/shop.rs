//! A trader's shop: click a line on the left to buy it; click one of your goods on the right to
//! sell one (right-click sells them all). The server checks and carries out every trade and
//! sends the shop back.
use super::draw::{self, GOLD, ROW_HOVER, TEXT, TEXT_DIM};
use super::state;
use crate::game::registry;
use crate::rpg::economy::{item_label, item_label_one, price_short};
use crate::rpg::net::Request;
use crate::rpg::ui::shop::ShopLayout;
use crate::rpg::ui::{Rect, argb};
use mod_api::DrawContext;

pub fn render(draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let Some(view) = state::lock().shop.clone() else { return };
    let layout = ShopLayout::new(draw.size());
    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x70000000);
    draw::panel(draw, layout.panel);
    let h = layout.header;
    draw::text(draw, &view.name, [h.x + 2.0, h.y + 2.0], GOLD);
    draw.text(&view.title, [h.x + 2.0, h.y + 12.0], TEXT_DIM, false);
    if let Some(k) = registry::item(crate::rpg::economy::GOLD) {
        draw.item(k, [h.right() - 18.0, h.y + 1.0], 16.0);
    }
    draw::text_right(draw, &format!("Purse: {}", price_short(view.purse)), h.right() - 20.0, h.y + 6.0, 0xFFE8C36A);
    draw.fill([h.x, h.bottom() - 2.0, h.w, 1.0], argb(0x90, 0xB89B5E));
    draw.text("For sale (click to buy)", [layout.buy_caption.x + 2.0, layout.buy_caption.y + 2.0], TEXT_DIM, false);
    draw.text("They'll buy (click: 1, right: all)", [layout.sell_caption.x + 2.0, layout.sell_caption.y + 2.0], TEXT_DIM, false);
    for (line, r) in view.sells.iter().zip(&layout.buy) {
        let label = if line.count == 1 { item_label_one(&line.item) } else { format!("{} x{}", item_label(&line.item), line.count) };
        let afford = view.purse >= line.price;
        row(draw, *r, &line.item, &label, &price_short(line.price), if afford { 0xFFE8C36A } else { 0xFFB04A3A }, mouse);
    }
    if view.buys.is_empty() {
        draw.text("Nothing of yours interests them.", [layout.sell_caption.x + 2.0, layout.sell_caption.bottom() + 4.0], TEXT_DIM, false);
    }
    for (line, r) in view.buys.iter().zip(&layout.sell) {
        let label = format!("{} ({})", item_label(&line.item), line.count);
        row(draw, *r, &line.item, &label, &format!("{} ea", price_short(line.price)), 0xFF7FE07F, mouse);
    }
}

fn row(draw: &mut dyn DrawContext, r: Rect, item: &str, label: &str, price: &str, price_color: u32, mouse: [f32; 2]) {
    if r.contains(mouse) {
        draw.fill(r.arr(), ROW_HOVER);
    }
    draw.fill([r.x, r.bottom(), r.w, 1.0], 0x20FFFFFF);
    if let Some(k) = registry::item(item) {
        draw.item(k, [r.x + 1.0, r.y + 1.0], 16.0);
    }
    let pw = draw.text_width(price);
    let mut l = label.to_string();
    while !l.is_empty() && draw.text_width(&l) > r.w - pw - 26.0 {
        l.pop();
    }
    draw.text(&l, [r.x + 19.0, r.y + 5.0], if r.contains(mouse) { GOLD } else { TEXT }, false);
    draw::text_right(draw, price, r.right() - 2.0, r.y + 5.0, price_color);
}

pub fn click(mouse: [f32; 2], right: bool) -> bool {
    let mut s = state::lock();
    let Some(view) = s.shop.clone() else { return false };
    let layout = ShopLayout::new(s.screen_size);
    if !right && let Some(i) = layout.buy_at(mouse).filter(|i| *i < view.sells.len()) {
        s.outbox.push(Request::Buy { entity: view.entity, line: i as u8 });
        return true;
    }
    if let Some(i) = layout.sell_at(mouse).filter(|i| *i < view.buys.len()) {
        s.outbox.push(Request::Sell { entity: view.entity, item: view.buys[i].item.clone(), all: right });
        return true;
    }
    false
}
