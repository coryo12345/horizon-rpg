//! The spellbook: schools and their spells, what you know at which tier, and equipping.
use super::draw::{self, GOLD, ROW_HOVER, ROW_SELECTED, TEXT, TEXT_DIM};
use super::state;
use crate::game::registry;
use crate::rpg::magic::{Spell, tier_numeral};
use crate::rpg::net::Request;
use crate::rpg::profile::PlayerProfile;
use crate::rpg::ui::spellbook::SpellbookLayout;
use crate::rpg::ui::{Rect, argb, wrap};
use mod_api::DrawContext;

pub fn render(draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let layout = SpellbookLayout::new(draw.size());
    let (profile, school, mana) = {
        let s = state::lock();
        (s.profile.clone().unwrap_or_default(), s.selected_school, s.mana)
    };
    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x70000000);
    draw::panel(draw, layout.panel);
    let h = layout.header;
    draw::text(draw, "Spellbook", [h.x + 2.0, h.y + 3.0], GOLD);
    let mana_text = mana.map_or(String::new(), |m| format!("Mana {:.0} / {:.0}", m.current.floor(), m.max));
    draw::text_right(draw, &mana_text, h.right() - 2.0, h.y + 3.0, 0xFF8FB4FF);
    draw.fill([h.x, h.bottom() - 4.0, h.w, 1.0], argb(0x90, 0xB89B5E));

    for (i, s) in crate::rpg::magic::School::ALL.into_iter().enumerate() {
        let r = layout.schools[i];
        if s == school {
            draw.fill(r.arr(), ROW_SELECTED);
        } else if r.contains(mouse) {
            draw.fill(r.arr(), ROW_HOVER);
        }
        draw.fill([r.x + 2.0, r.y + 4.0, 8.0, 8.0], argb(0xFF, s.color()));
        draw::text(draw, s.name(), [r.x + 14.0, r.y + 4.0], argb(0xFF, s.color()));
        let known = Spell::ALL.iter().filter(|sp| sp.school() == s && profile.spells.knows(**sp)).count();
        let total = Spell::ALL.iter().filter(|sp| sp.school() == s).count();
        draw::text_right(draw, &format!("{known}/{total}"), r.right() - 3.0, r.y + 4.0, TEXT_DIM);
    }

    let mut hits = Vec::new();
    let spells: Vec<Spell> = Spell::ALL.into_iter().filter(|s| s.school() == school).collect();
    for (i, spell) in spells.into_iter().enumerate() {
        let row = layout.spell_row(i);
        if let Some(key) = spell_row(draw, row, &profile, spell, mouse) {
            hits.push((row, key));
        }
    }
    if profile.spells.count() == 0 {
        draw::text(draw, "Find tomes to learn spells.", [layout.spells.x, layout.spells.bottom() - 10.0], TEXT_DIM);
    }
    state::lock().action_hits = hits;
}

/// Draws one spell; returns its action key when it can be clicked (it's known).
fn spell_row(draw: &mut dyn DrawContext, r: Rect, profile: &PlayerProfile, spell: Spell, mouse: [f32; 2]) -> Option<String> {
    let tier = profile.spells.tier(spell);
    let known = tier.is_some();
    if known && r.contains(mouse) {
        draw.fill(r.arr(), ROW_HOVER);
    }
    draw.fill([r.x, r.y, r.w, 1.0], 0x30FFFFFF);
    // Spells not yet learned stay a mystery: no icon, name or words, until a tome is read.
    if !known {
        draw::text_centered(draw, "?", r.x + 9.0, r.y + 7.0, TEXT_DIM);
    } else if let Some(icon) = registry::spell_icon(spell) {
        draw.item(icon, [r.x + 1.0, r.y + 3.0], 16.0);
    }
    let color = if known { argb(0xFF, spell.school().color()) } else { TEXT_DIM };
    let title = match tier {
        Some(t) => format!("{} {}", spell.name(), tier_numeral(t)),
        None => "???".to_string(),
    };
    draw::text(draw, &title, [r.x + 20.0, r.y + 3.0], color);
    let t = tier.unwrap_or(1);
    if known {
        let stats = format!("{:.0} mana · {:.0}s", spell.mana_cost(t), spell.cooldown_ticks() as f64 / 20.0);
        draw.text(&stats, [r.x + 20.0, r.y + 12.0], 0xFF8FB4FF, false);
    }
    let key = spell.action_key();
    let slot = profile.bar.slots().iter().position(|s| s.as_deref() == Some(key.as_str()));
    let status = match (known, slot) {
        (false, _) => "Find a tome".to_string(),
        (true, Some(i)) => format!("Bar {}, slot {}", crate::rpg::abilities::page_name(i), i % crate::rpg::abilities::BAR_SLOTS + 1),
        (true, None) => "Click to equip".to_string(),
    };
    draw::text_right(draw, &status, r.right() - 2.0, r.y + 3.0, if slot.is_some() { GOLD } else { TEXT_DIM });
    let measure = |s: &str| draw.text_width(s);
    let words = if known { spell.description() } else { "Somewhere, a tome holds this spell." };
    for (i, line) in wrap(words, r.w - 22.0, measure).into_iter().take(2).enumerate() {
        draw.text(&line, [r.x + 20.0, r.y + 21.0 + i as f32 * 8.0], if known { TEXT } else { TEXT_DIM }, false);
    }
    known.then_some(key)
}

pub fn click(mouse: [f32; 2]) -> bool {
    let mut s = state::lock();
    let layout = SpellbookLayout::new(s.screen_size);
    if let Some(school) = layout.school_at(mouse) {
        s.selected_school = school;
        return true;
    }
    let hit = s.action_hits.iter().find(|(r, _)| r.contains(mouse)).map(|(_, k)| k.clone());
    if let Some(action) = hit {
        s.outbox.push(Request::ToggleAction { action });
        return true;
    }
    false
}
