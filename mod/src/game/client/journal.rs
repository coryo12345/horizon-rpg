//! Quest directions and the HUD tracker for the pinned quest (the journal itself is part of the
//! map page, `atlas.rs`).
use super::draw::{GOLD, TEXT, TEXT_DIM};
use super::state;
use crate::rpg::npc::dialogue::compass;
use crate::rpg::quest::{ActiveQuest, Objective};
use mod_api::DrawContext;
use std::sync::Mutex;

/// The main story's colour.
pub const STORY: u32 = 0xFFB48CFF;

/// The story chapter last seen (None before the first look) and when its banner went up.
static CHAPTER: Mutex<(Option<String>, u64)> = Mutex::new((None, 0));

/// "230 blocks north-east" from the player to a quest's next stop, or "here".
pub fn heading(a: &ActiveQuest, carried: &[(String, u32)], pos: [f64; 3]) -> (String, String) {
    let have = |id: &str| state::carried(carried, id);
    let done = a.done(&have);
    let p = a.quest.waypoint(done);
    let me = [pos[0].floor() as i32, pos[2].floor() as i32];
    let d = crate::rpg::world::plan::dist(me, p.pos);
    let what = if done {
        match &a.quest.objective {
            Objective::Deliver { to_name, .. } => format!("Give the letter to {to_name}"),
            Objective::Meet { to_name, .. } => format!("Speak with {to_name}"),
            _ => format!("Return to {}", a.quest.giver_name),
        }
    } else {
        a.status(&have)
    };
    let dir = if d <= p.radius as f64 { format!("{} — you're here", p.name) } else { format!("{}: {:.0} blocks {}", p.name, d, compass(me, p.pos)) };
    (what, dir)
}

/// A new chapter of the main story: its heading across the screen for a few seconds.
pub fn chapter_banner(draw: &mut dyn DrawContext, profile: &crate::rpg::profile::PlayerProfile, now: u64) {
    let story = &profile.story;
    let (heading, shown) = {
        let mut c = CHAPTER.lock().unwrap_or_else(|p| p.into_inner());
        if c.0.as_deref() != Some(story.chapter.as_str()) {
            // Joining mid-story shows nothing; a chapter begun now does (the prologue included).
            let fresh = c.0.is_some() || (story.started && story.step == 0);
            c.1 = if fresh && !story.chapter.is_empty() { now } else { 0 };
            c.0 = Some(story.chapter.clone());
        }
        (story.chapter.clone(), c.1)
    };
    let age = now.saturating_sub(shown);
    if shown == 0 || age > 140 || heading.is_empty() {
        return;
    }
    let alpha = if age < 20 { age * 12 } else if age < 110 { 0xF0 } else { 0xF0u64.saturating_sub((age - 110) * 8) }.min(0xF0) as u32;
    let [w, h] = draw.size();
    let (label, title) = heading.split_once(": ").unwrap_or(("", heading.as_str()));
    let top = crate::rpg::story::TITLE;
    let y = (h * 0.26).floor();
    let wide = [top, label, title].iter().map(|s| draw.text_width(s)).fold(0.0, f32::max) + 40.0;
    draw.fill([(w - wide) / 2.0, y - 6.0, wide, 40.0], (alpha * 2 / 3) << 24);
    draw.fill([(w - wide) / 2.0 + 10.0, y + 10.0, wide - 20.0, 1.0], (alpha << 24) | 0x8A6ACF);
    let centred = |draw: &mut dyn DrawContext, s: &str, y: f32, color: u32| {
        let tw = draw.text_width(s);
        draw.text(s, [(w - tw) / 2.0, y], (alpha << 24) | (color & 0xFF_FFFF), true);
    };
    centred(draw, top, y, 0xB48CFF);
    if !label.is_empty() {
        centred(draw, label, y + 14.0, 0xE8E2D0);
    }
    centred(draw, title, y + 24.0, 0xF2C14E);
}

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
    draw.text(&a.quest.title, [x + 4.0, y + 3.0], if a.quest.story.is_some() { STORY } else { GOLD }, true);
    draw.text(&what, [x + 4.0, y + 13.0], TEXT, true);
    draw.text(&dir, [x + 4.0, y + 23.0], TEXT_DIM, true);
}
