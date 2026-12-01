//! The in-game HUD: the ability bar beside the hotbar.
use super::draw::{self, TEXT};
use super::state;
use crate::game::registry;
use crate::rpg::abilities::{Ability, BAR_SLOTS, TPS};
use crate::rpg::ui::Rect;
use mod_api::{ClientHost, GuiRenderPostEvent};

const SLOT: f32 = 20.0;

pub fn render(host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
    if event.gui_hidden || host.mod_screen().is_some() {
        return;
    }
    let (profile, now) = {
        let s = state::lock();
        (s.profile.clone(), s.now)
    };
    let Some(profile) = profile else { return };
    let draw = &mut *event.batch;
    let [w, h] = draw.size();
    // Right of the vanilla hotbar (182 wide, centred, 22 tall at the bottom).
    let x0 = (w / 2.0 + 91.0 + 6.0).floor();
    let y0 = h - 22.0;
    if x0 + SLOT * BAR_SLOTS as f32 > w {
        return; // too narrow; the character sheet still shows the bar
    }
    for slot in 0..BAR_SLOTS {
        let r = Rect::new(x0 + slot as f32 * SLOT, y0, SLOT, SLOT + 2.0);
        draw.fill(r.arr(), 0xB0101010);
        draw::border(draw, r, 0xFF3A3328);
        let ability = profile.bar.get(slot).and_then(Ability::from_key);
        if let Some(ability) = ability {
            if let Some(icon) = registry::ability_icon(ability) {
                draw.item(icon, [r.x + 2.0, r.y + 3.0], 16.0);
            }
            let remaining = profile.cooldowns.remaining(ability.key(), now);
            if remaining > 0 {
                let total = ability.cooldown_ticks(profile.skills.level(ability.skill())).max(1);
                let frac = (remaining as f32 / total as f32).min(1.0);
                let fill_h = ((r.h - 2.0) * frac).ceil();
                draw.fill([r.x + 1.0, r.bottom() - 1.0 - fill_h, r.w - 2.0, fill_h], 0xA0000000);
                let secs = remaining.div_ceil(TPS);
                draw::text_centered(draw, &secs.to_string(), r.x + r.w / 2.0 + 2.0, r.y + 11.0, TEXT);
            }
        }
        draw.text(&(slot + 1).to_string(), [r.x + 2.0, r.y + 1.0], 0xFFB8AE90, true);
    }
}
