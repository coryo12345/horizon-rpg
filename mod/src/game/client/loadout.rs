//! The loadout page (`O`, or the tab): every ability and spell, and the bar's slots (a page at a time). Click a
//! tile to pick it up, then a slot to put it there; click a filled slot to pick its action up;
//! right-click a slot to empty it.
use super::draw::{self, GOLD, ROW_HOVER, TEXT, TEXT_DIM};
use super::state;
use crate::game::registry;
use crate::rpg::abilities::BAR_SLOTS;
use crate::rpg::actions::Action;
use crate::rpg::net::Request;
use crate::rpg::ui::loadout::LoadoutLayout;
use crate::rpg::ui::{Rect, argb, wrap};
use mod_api::{ClientHost, DrawContext};

/// The sections shown: abilities, then spells.
fn sections() -> [(&'static str, Vec<Action>); 2] {
    let all = Action::all();
    let (abilities, spells): (Vec<Action>, Vec<Action>) = all.into_iter().partition(|a| matches!(a, Action::Ability(_)));
    [("Abilities", abilities), ("Spells", spells)]
}

pub fn render(host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let layout = LoadoutLayout::new(draw.size(), BAR_SLOTS);
    let (profile, picked, page) = {
        let s = state::lock();
        (s.profile.clone().unwrap_or_default(), s.loadout_picked.clone(), s.page())
    };
    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x70000000);
    draw::panel(draw, layout.panel);
    let h = layout.header;
    draw::text(draw, "Ability Bar", [h.x + 2.0, h.y + 3.0], GOLD);
    let hint = if layout.pages.iter().any(|r| r.contains(mouse)) {
        let key = super::keys::label(host, super::keys::NEXT_PAGE).unwrap_or_else(|| "G".into());
        format!("Bar page {} of {}: {key} switches pages as you play", page + 1, crate::rpg::abilities::BAR_PAGES)
    } else if picked.is_some() {
        "Click a slot to place it (right-click empties a slot)".to_string()
    } else {
        "Pick an ability or spell, then a slot".to_string()
    };
    draw::text_right(draw, &hint, h.right() - 2.0, h.y + 4.0, TEXT_DIM);
    draw.fill([h.x, h.bottom() - 4.0, h.w, 1.0], argb(0x90, 0xB89B5E));

    let mut hovered: Option<Action> = None;
    // The bar's pages.
    for (p, r) in layout.pages.iter().enumerate() {
        let current = p == page;
        draw.fill(r.arr(), if current { 0xF0403018 } else if r.contains(mouse) { 0xE0201A10 } else { 0xC0101010 });
        draw::border(draw, *r, if current { 0xFFF2C14E } else { 0xFF4A3F2A });
        draw::text_centered(draw, ["I", "II", "III"].get(p).copied().unwrap_or("?"), r.x + r.w / 2.0, r.y + 4.0, if current { GOLD } else { TEXT_DIM });
    }
    // The bar (the showing page).
    for (i, r) in layout.slots.iter().enumerate() {
        let slot = page * BAR_SLOTS + i;
        let over = r.contains(mouse);
        draw.fill(r.arr(), if over { 0xC0302818 } else { 0xB0101010 });
        draw::border(draw, *r, if over && picked.is_some() { 0xFFF2C14E } else { 0xFF6B5A3A });
        if let Some(a) = profile.bar.get(slot).and_then(Action::parse) {
            if let Some(icon) = registry::action_icon(a) {
                draw.item(icon, [r.x + 5.0, r.y + 5.0], 16.0);
            }
            if over {
                hovered = Some(a);
            }
        }
        let label = super::keys::slot_label(host, i);
        draw.text(&label, [r.x + 2.0, r.y + 1.0], 0xFFB8AE90, true);
    }
    // Every action.
    let secs = sections();
    let placed = layout.sections(&secs.iter().map(|(_, v)| v.len()).collect::<Vec<_>>());
    let mut hits = Vec::new();
    for ((title, actions), (caption, tiles)) in secs.iter().zip(placed) {
        draw.text(title, caption, TEXT_DIM, false);
        for (a, r) in actions.iter().zip(tiles) {
            let ok = a.available(&profile);
            let key = a.key();
            let on_bar = profile.bar.contains(&key);
            let is_picked = picked.as_deref() == Some(key.as_str());
            let bg = if is_picked {
                0xC0806020
            } else if r.contains(mouse) && ok {
                ROW_HOVER
            } else {
                0x80101010
            };
            draw.fill(r.arr(), bg);
            draw::border(draw, r, if on_bar { 0xFFB89B5E } else { 0xFF3A3328 });
            // Not yet earned: a question mark, not a spoiler.
            if !ok {
                draw::text_centered(draw, "?", r.x + r.w / 2.0, r.y + 5.0, TEXT_DIM);
            } else if let Some(icon) = registry::action_icon(*a) {
                draw.item(icon, [r.x + 1.0, r.y + 1.0], 16.0);
            }
            if r.contains(mouse) {
                hovered = Some(*a);
            }
            hits.push((r, key));
        }
    }
    // Details of the hovered (or picked) one.
    let shown = hovered.or_else(|| picked.as_deref().and_then(Action::parse));
    let d = layout.detail;
    draw.fill([d.x, d.y - 2.0, d.w, 1.0], 0x40FFFFFF);
    if let Some(a) = shown {
        let ok = a.available(&profile);
        let color = match a {
            Action::Ability(ab) => argb(0xFF, ab.skill().color()),
            Action::Spell(sp) => argb(0xFF, sp.school().color()),
        };
        draw::text(draw, if ok { a.name() } else { "???" }, [d.x, d.y + 1.0], if ok { color } else { TEXT_DIM });
        let right = if ok { a.stats(&profile) } else { a.requirement() };
        draw::text_right(draw, &right, d.right(), d.y + 1.0, if ok { 0xFF8FB4FF } else { 0xFFB04A3A });
        let words = if ok { a.description() } else { "Not yet discovered." };
        let lines = wrap(words, d.w, |s: &str| draw.text_width(s));
        for (i, line) in lines.iter().take(3).enumerate() {
            draw.text(line, [d.x, d.y + 12.0 + i as f32 * 9.0], TEXT, false);
        }
    } else {
        draw.text("Hover over an ability or spell to read about it.", [d.x, d.y + 1.0], TEXT_DIM, false);
    }
    state::lock().action_hits = hits;
}

pub fn click(mouse: [f32; 2], right: bool) -> bool {
    let mut s = state::lock();
    let layout = LoadoutLayout::new(s.screen_size, BAR_SLOTS);
    let profile = s.profile.clone().unwrap_or_default();
    if let Some(p) = layout.page_at(mouse) {
        s.show_page(p);
        return true;
    }
    if let Some(key) = layout.slot_at(mouse) {
        let slot = s.page() * BAR_SLOTS + key;
        let current = profile.bar.get(slot).map(str::to_string);
        if right {
            s.outbox.push(Request::SetSlot { slot: slot as u8, action: None });
            return true;
        }
        match s.loadout_picked.take() {
            Some(key) => {
                // Place it; whatever was there goes where the picked one came from.
                let from = profile.bar.slots().iter().position(|k| k.as_deref() == Some(key.as_str()));
                s.outbox.push(Request::SetSlot { slot: slot as u8, action: Some(key) });
                if let (Some(from), Some(old)) = (from, current)
                    && from != slot
                {
                    s.outbox.push(Request::SetSlot { slot: from as u8, action: Some(old) });
                }
            }
            None => s.loadout_picked = current,
        }
        return true;
    }
    let hit = s.action_hits.iter().find(|(r, _)| r.contains(mouse)).map(|(_, k)| k.clone());
    if let Some(key) = hit {
        let ok = Action::parse(&key).is_some_and(|a| a.available(&profile));
        s.loadout_picked = if ok && s.loadout_picked.as_deref() != Some(key.as_str()) { Some(key) } else { None };
        return true;
    }
    false
}

/// The page tabs beside the panel, shared by the mod's pages.
pub const TABS: [(super::state::Page, &str, &str); 4] = [
    (super::state::Page::Character, "minecraft:experience_bottle", "Character (K)"),
    (super::state::Page::Loadout, "minecraft:blaze_powder", "Ability Bar (O)"),
    (super::state::Page::Spellbook, "minecraft:enchanted_book", "Spellbook (U)"),
    (super::state::Page::Journal, "minecraft:map", "Map & Journal (J / M)"),
];

/// Draws the tabs beside `panel`, the current page's highlighted; the hovered one's name.
pub fn draw_tabs(draw: &mut dyn DrawContext, panel: Rect, page: super::state::Page, mouse: [f32; 2]) {
    let rects = crate::rpg::ui::loadout::tabs(panel, TABS.len());
    for ((p, icon, name), r) in TABS.iter().zip(rects) {
        let current = *p == page;
        draw.fill(r.arr(), if current { 0xF0302818 } else if r.contains(mouse) { 0xE0201A10 } else { 0xD0101010 });
        draw::border(draw, r, if current { 0xFFB89B5E } else { 0xFF4A3F2A });
        if let Some(k) = registry::item(icon) {
            draw.item(k, [r.x + 3.0, r.y + 3.0], 16.0);
        }
        if r.contains(mouse) {
            let w = draw.text_width(name);
            // Beside the tab, so it doesn't cover the next one.
            let x = r.right() + 2.0;
            draw.fill([x, r.y + 5.0, w + 6.0, 12.0], 0xF0101010);
            draw::border(draw, Rect::new(x, r.y + 5.0, w + 6.0, 12.0), 0xFF4A3F2A);
            draw.text(name, [x + 3.0, r.y + 7.0], TEXT, false);
        }
    }
}

/// A click on a tab: the page it opens.
pub fn tab_at(panel: Rect, mouse: [f32; 2]) -> Option<super::state::Page> {
    let rects = crate::rpg::ui::loadout::tabs(panel, TABS.len());
    rects.iter().position(|r| r.contains(mouse)).map(|i| TABS[i].0)
}
