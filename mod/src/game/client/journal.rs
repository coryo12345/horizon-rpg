//! The quest journal (J): what you've taken on, where to go, and what it pays. Also the HUD
//! tracker for the pinned quest.
use super::draw::{self, GOLD, ROW_HOVER, ROW_SELECTED, TEXT, TEXT_DIM};
use super::state;
use crate::game::registry;
use crate::rpg::net::Request;
use crate::rpg::npc::dialogue::compass;
use crate::rpg::quest::{ActiveQuest, Objective};
use crate::rpg::ui::journal::JournalLayout;
use crate::rpg::ui::{Rect, argb, wrap};
use mod_api::DrawContext;

/// "230 blocks north-east" from the player to a quest's next stop, or "here".
fn heading(a: &ActiveQuest, carried: &[(String, u32)], pos: [f64; 3]) -> (String, String) {
    let have = |id: &str| state::carried(carried, id);
    let done = a.done(&have);
    let p = a.quest.waypoint(done);
    let me = [pos[0].floor() as i32, pos[2].floor() as i32];
    let d = crate::rpg::world::plan::dist(me, p.pos);
    let what = if done {
        match &a.quest.objective {
            Objective::Deliver { to_name, .. } => format!("Give the letter to {to_name}"),
            _ => format!("Return to {}", a.quest.giver_name),
        }
    } else {
        a.status(&have)
    };
    let dir = if d <= p.radius as f64 { format!("{} — you're here", p.name) } else { format!("{}: {:.0} blocks {}", p.name, d, compass(me, p.pos)) };
    (what, dir)
}

pub fn render(draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let layout = JournalLayout::new(draw.size());
    let (profile, selected, carried, pos) = {
        let s = state::lock();
        (s.profile.clone().unwrap_or_default(), s.journal_selected, s.carried.clone(), s.position)
    };
    let log = &profile.quests;
    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x70000000);
    draw::panel(draw, layout.panel);
    let h = layout.header;
    draw::text(draw, "Journal", [h.x + 2.0, h.y + 3.0], GOLD);
    let purse: u32 = crate::rpg::economy::COINS.iter().map(|(id, v)| state::carried(&carried, id) * v).sum();
    draw::text_right(draw, &format!("{} done · {}", if log.completed == 1 { "1 quest".to_string() } else { format!("{} quests", log.completed) }, crate::rpg::economy::price_short(purse)), h.right() - 2.0, h.y + 3.0, TEXT_DIM);
    draw.fill([h.x, h.bottom() - 4.0, h.w, 1.0], argb(0x90, 0xB89B5E));

    if log.active.is_empty() {
        let msg = "No quests yet. Talk to people in towns and villages (right-click) and ask if they need a hand.";
        let lines = wrap(msg, layout.details.w, |s: &str| draw.text_width(s));
        for (i, line) in lines.into_iter().enumerate() {
            draw::text(draw, &line, [layout.details.x, layout.details.y + 4.0 + i as f32 * 10.0], TEXT_DIM);
        }
        return;
    }
    let selected = selected.min(log.active.len() - 1);
    let have = |id: &str| state::carried(&carried, id);
    for (i, a) in log.active.iter().enumerate() {
        let r = layout.rows[i];
        if i == selected {
            draw.fill(r.arr(), ROW_SELECTED);
        } else if r.contains(mouse) {
            draw.fill(r.arr(), ROW_HOVER);
        }
        let done = a.done(&have);
        let pinned = log.pinned == Some(i as u8);
        let icon = if done { "minecraft:writable_book" } else { "minecraft:paper" };
        if let Some(k) = registry::item(icon) {
            draw.item(k, [r.x + 1.0, r.y + 2.0], 16.0);
        }
        let title = fit(draw, &a.quest.title, r.w - 22.0);
        draw::text(draw, &title, [r.x + 19.0, r.y + 2.0], if done { 0xFF7FE07F } else { TEXT });
        let sub = if done { "Ready to hand in".to_string() } else if pinned { "Tracked".into() } else { a.quest.giver_at.name.clone() };
        draw.text(&sub, [r.x + 19.0, r.y + 11.0], if pinned && !done { GOLD } else { TEXT_DIM }, false);
    }

    let a = &log.active[selected];
    let d = layout.details;
    let mut y = d.y + 2.0;
    draw::text(draw, &a.quest.title, [d.x, y], GOLD);
    y += 11.0;
    draw.text(&format!("From {} of {}", a.quest.giver_name, a.quest.giver_at.name), [d.x, y], TEXT_DIM, false);
    y += 11.0;
    let lines = wrap(&format!("\"{}\"", a.quest.text), d.w, |s: &str| draw.text_width(s));
    for line in lines.into_iter().take(6) {
        draw.text(&line, [d.x, y], TEXT, false);
        y += 9.0;
    }
    y += 4.0;
    let (what, dir) = heading(a, &carried, pos);
    draw::text(draw, &format!("> {what}"), [d.x, y], if a.done(&have) { 0xFF7FE07F } else { 0xFFFFE08A });
    y += 11.0;
    draw.text(&dir, [d.x + 8.0, y], TEXT_DIM, false);
    y += 12.0;
    let lines = wrap(&format!("Reward: {}", a.quest.reward.describe()), d.w, |s: &str| draw.text_width(s));
    for line in lines.into_iter().take(2) {
        draw.text(&line, [d.x, y], 0xFFE8C36A, false);
        y += 9.0;
    }
    button(draw, layout.pin, if log.pinned == Some(selected as u8) { "Tracked" } else { "Track" }, mouse);
    button(draw, layout.abandon, "Abandon", mouse);
}

/// Cuts `s` with an ellipsis to fit `w`.
fn fit(draw: &dyn DrawContext, s: &str, w: f32) -> String {
    if draw.text_width(s) <= w {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() && draw.text_width(&format!("{out}...")) > w {
        out.pop();
    }
    format!("{}...", out.trim_end())
}

fn button(draw: &mut dyn DrawContext, r: Rect, label: &str, mouse: [f32; 2]) {
    draw.fill(r.arr(), if r.contains(mouse) { 0xFF4A3F2A } else { 0xFF2A2418 });
    draw::border(draw, r, 0xFF6B5A3A);
    draw::text_centered(draw, label, r.x + r.w / 2.0, r.y + 3.0, if r.contains(mouse) { GOLD } else { TEXT });
}

pub fn click(mouse: [f32; 2]) -> bool {
    let mut s = state::lock();
    let layout = JournalLayout::new(s.screen_size);
    let n = s.profile.as_ref().map_or(0, |p| p.quests.active.len());
    if let Some(i) = layout.row_at(mouse).filter(|i| *i < n) {
        s.journal_selected = i;
        return true;
    }
    if n == 0 {
        return false;
    }
    let i = s.journal_selected.min(n - 1) as u8;
    if layout.pin.contains(mouse) {
        s.outbox.push(Request::PinQuest { index: i });
        return true;
    }
    if layout.abandon.contains(mouse) {
        s.outbox.push(Request::AbandonQuest { index: i });
        s.journal_selected = 0;
        return true;
    }
    false
}

/// The HUD tracker: the pinned quest's title, what's next and which way, top right.
pub fn tracker(draw: &mut dyn DrawContext) {
    let (profile, carried, pos) = {
        let s = state::lock();
        (s.profile.clone(), s.carried.clone(), s.position)
    };
    let Some(profile) = profile else { return };
    let Some(a) = profile.quests.pinned() else { return };
    let (what, dir) = heading(a, &carried, pos);
    let w = draw.size()[0];
    let width = [a.quest.title.as_str(), what.as_str(), dir.as_str()].iter().map(|s| draw.text_width(s)).fold(0.0, f32::max) + 8.0;
    // Top left: toasts take the top right.
    let _ = w;
    let x = 4.0;
    let y = 4.0;
    draw.fill([x, y, width, 33.0], 0x80000000);
    draw.text(&a.quest.title, [x + 4.0, y + 3.0], GOLD, true);
    draw.text(&what, [x + 4.0, y + 13.0], TEXT, true);
    draw.text(&dir, [x + 4.0, y + 23.0], TEXT_DIM, true);
}
