//! Quest directions and the HUD tracker for the pinned quest (the journal itself is part of the
//! map page, `atlas.rs`).
use super::draw::{GOLD, TEXT, TEXT_DIM};
use super::state;
use crate::rpg::npc::dialogue::compass;
use crate::rpg::quest::{ActiveQuest, Objective};
use mod_api::DrawContext;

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
            _ => format!("Return to {}", a.quest.giver_name),
        }
    } else {
        a.status(&have)
    };
    let dir = if d <= p.radius as f64 { format!("{} — you're here", p.name) } else { format!("{}: {:.0} blocks {}", p.name, d, compass(me, p.pos)) };
    (what, dir)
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
    draw.text(&a.quest.title, [x + 4.0, y + 3.0], GOLD, true);
    draw.text(&what, [x + 4.0, y + 13.0], TEXT, true);
    draw.text(&dir, [x + 4.0, y + 23.0], TEXT_DIM, true);
}
