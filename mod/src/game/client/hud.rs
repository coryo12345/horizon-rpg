//! The in-game HUD: the ability bar beside the hotbar.
use super::draw::{self, TEXT};
use super::state;
use crate::game::registry;
use crate::rpg::abilities::{BAR_PAGES, BAR_SLOTS, TPS};
use crate::rpg::actions::Action;
use crate::rpg::ui::Rect;
use mod_api::{ClientHost, GuiRenderPostEvent};

const SLOT: f32 = 20.0;

pub fn render(host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
    // Only over the world: not under the pause menu, the inventory, chat or our own screens.
    if event.gui_hidden || !host.playing() {
        return;
    }
    let (profile, now, mana, page) = {
        let s = state::lock();
        (s.profile.clone(), s.now, s.mana, s.page())
    };
    let Some(profile) = profile else { return };
    let draw = &mut *event.batch;
    super::journal::tracker(draw);
    super::atlas::banner(draw, now);
    super::journal::chapter_banner(draw, &profile, now);
    let [w, h] = draw.size();
    if let Some(mana) = mana {
        mana_bar(draw, w, h, mana);
    }
    // Right of the vanilla hotbar (182 wide, centred, 22 tall at the bottom).
    let x0 = (w / 2.0 + 91.0 + 6.0).floor();
    let y0 = h - 22.0;
    if x0 + SLOT * BAR_SLOTS as f32 > w {
        return; // too narrow; the character sheet still shows the bar
    }
    // Which page is showing: a pip per page above the bar, the showing one lit.
    for p in 0..BAR_PAGES {
        let lit = p == page;
        draw.fill([x0 + 1.0 + p as f32 * 6.0, y0 - 4.0, 4.0, 2.0], if lit { 0xFFF2C14E } else { 0xA0505050 });
    }
    for key in 0..BAR_SLOTS {
        let slot = page * BAR_SLOTS + key;
        let r = Rect::new(x0 + key as f32 * SLOT, y0, SLOT, SLOT + 2.0);
        draw.fill(r.arr(), 0xB0101010);
        draw::border(draw, r, 0xFF3A3328);
        let action = profile.bar.get(slot).and_then(Action::parse);
        if let Some(action) = action {
            if let Some(icon) = registry::action_icon(action) {
                draw.item(icon, [r.x + 2.0, r.y + 3.0], 16.0);
            }
            let remaining = profile.cooldowns.remaining(&action.key(), now);
            if remaining > 0 {
                let total = action.cooldown_ticks(&profile).max(1);
                let frac = (remaining as f32 / total as f32).min(1.0);
                let fill_h = ((r.h - 2.0) * frac).ceil();
                draw.fill([r.x + 1.0, r.bottom() - 1.0 - fill_h, r.w - 2.0, fill_h], 0xA0000000);
                let secs = remaining.div_ceil(TPS);
                draw::text_centered(draw, &secs.to_string(), r.x + r.w / 2.0 + 2.0, r.y + 11.0, TEXT);
            }
        }
        let label = super::keys::slot_label(host, key);
        draw.text(&label, [r.x + 2.0, r.y + 1.0], 0xFFB8AE90, true);
    }
}

/// A slim mana bar above the hunger bar.
fn mana_bar(draw: &mut dyn mod_api::DrawContext, w: f32, h: f32, mana: crate::rpg::magic::Mana) {
    let r = Rect::new((w / 2.0 + 10.0).floor(), h - 46.0, 81.0, 5.0);
    draw::progress_bar(draw, r, mana.fraction() as f64, 0x4A7CF0);
    let label = format!("{:.0}", mana.current.floor());
    draw.text(&label, [r.right() + 3.0, r.y - 2.0], 0xFF8FB4FF, true);
}
