//! The Map & Journal page (`J` or `M`): your quests on the left, the realm's map on the right.
//! The map shows the land you've explored (kingdom borders, water, roads, settlements and the
//! places along the roads), where you are, and where each quest wants you. Scroll to zoom,
//! drag to pan. Also the client's record of what it has explored, and the banner shown on
//! entering a new region.
use super::draw::{self, GOLD, ROW_HOVER, ROW_SELECTED, TEXT, TEXT_DIM};
use super::state;
use crate::rpg::net::Request;
use crate::rpg::quest::ActiveQuest;
use crate::rpg::ui::atlas::AtlasLayout;
use crate::rpg::ui::{Rect, argb, wrap};
use crate::rpg::world::atlas::{Atlas, Explored, MapView};
use crate::rpg::world::plan::{PoiKind, RoadTier, SettlementKind};
use mod_api::{ClientHost, ConfigPath, DrawContext};
use std::sync::{Arc, Mutex};

/// The map's own state: the realm (from the server), what's explored, the view.
pub struct MapState {
    pub atlas: Option<Arc<Atlas>>,
    pub explored: Explored,
    pub dirty: bool,
    pub saved_at: u64,
    pub view: Option<MapView>,
    /// The region last described, and the banner announcing a new one (text, tick shown).
    pub region: String,
    pub banner: Option<(String, u64)>,
    /// A realm just received, waiting for the next client tick (which can read files).
    pub pending: Option<Atlas>,
}

static MAP: Mutex<MapState> = Mutex::new(MapState {
    atlas: None,
    explored: Explored::EMPTY,
    pending: None,
    dirty: false,
    saved_at: 0,
    view: None,
    region: String::new(),
    banner: None,
});

pub fn lock() -> std::sync::MutexGuard<'static, MapState> {
    MAP.lock().unwrap_or_else(|p| p.into_inner())
}

fn explored_path(seed: u64) -> Option<ConfigPath> {
    ConfigPath::new(&format!("explored/{seed:016x}.bin")).ok()
}

/// The server sent the realm (from the payload handler): keep it for the next tick.
pub fn receive(atlas: Atlas) {
    lock().pending = Some(atlas);
}

/// Takes a received realm in, with what this client explored of it before.
fn adopt(host: &dyn ClientHost, atlas: Atlas) {
    let explored = explored_path(atlas.seed)
        .and_then(|p| host.data_files().read(&p).ok())
        .and_then(|b| <Explored as crate::rpg::util::codec::Codec>::from_bytes(&b).ok())
        .unwrap_or_default();
    let mut m = lock();
    m.explored = explored;
    m.atlas = Some(Arc::new(atlas));
    m.region.clear();
    m.view = None;
}

/// Once a second: explore around the player, announce new regions, save now and then.
pub fn tick(host: &mut dyn ClientHost, now: u64) {
    let pending = lock().pending.take();
    if let Some(a) = pending {
        adopt(host, a);
    }
    if now % 20 != 9 {
        return;
    }
    let (pos, reputation) = {
        let s = state::lock();
        (s.position, s.profile.as_ref().map(|p| p.reputation.clone()))
    };
    let here = [pos[0].floor() as i32, pos[2].floor() as i32];
    let mut m = lock();
    let Some(atlas) = m.atlas.clone() else { return };
    if m.explored.mark(here, 96) {
        m.dirty = true;
    }
    let region = atlas.describe(here);
    if region != m.region {
        if !m.region.is_empty() {
            // With how the kingdom regards you, unless that's nothing in particular.
            let standing = atlas.kingdom_id_at(here).zip(reputation.as_ref()).map(|(k, r)| r.standing(k));
            let shown = match standing {
                Some(s) if s != crate::rpg::faction::Standing::Neutral => format!("{region} · {}", s.name()),
                _ => region.clone(),
            };
            m.banner = Some((shown, now));
        }
        m.region = region;
    }
    if m.dirty && now.saturating_sub(m.saved_at) >= 200 {
        m.dirty = false;
        m.saved_at = now;
        let bytes = crate::rpg::util::codec::Codec::to_bytes(&m.explored);
        if let Some(p) = explored_path(atlas.seed) {
            let _ = host.data_files().write(&p, &bytes);
        }
    }
}

/// The region banner, top centre, for a few seconds after entering somewhere new.
pub fn banner(draw: &mut dyn DrawContext, now: u64) {
    let Some((text, at)) = lock().banner.clone() else { return };
    let age = now.saturating_sub(at);
    if age > 80 {
        return;
    }
    let alpha = if age < 60 { 0xFF } else { (0xFF - (age - 60) * 12).max(0x20) } as u32;
    let w = draw.size()[0];
    let tw = draw.text_width(&text);
    let y = 34.0;
    draw.fill([(w - tw) / 2.0 - 8.0, y - 4.0, tw + 16.0, 16.0], (alpha / 2) << 24);
    draw.text(&text, [(w - tw) / 2.0, y], (alpha << 24) | 0xF2D28A, true);
}

fn land_color(height: u8, kingdom: Option<u32>) -> u32 {
    if height == 0 {
        return 0x2E4E7E;
    }
    let base = match height {
        0..=68 => 0x5E8A44,
        69..=85 => 0x6E8E4E,
        86..=105 => 0x7E8A5E,
        106..=135 => 0x8C887A,
        _ => 0xD8D8D8,
    };
    match kingdom {
        Some(k) => mix(base, k, 0.22),
        None => base,
    }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32);
        ((x + (y - x) * t) as u32 & 0xFF) << s
    };
    ch(16) | ch(8) | ch(0)
}

fn place_color(k: PoiKind) -> u32 {
    match k {
        PoiKind::Inn => 0xF0A030,
        PoiKind::Waystone => 0x60D0F0,
        PoiKind::BanditCamp => 0xE03030,
        PoiKind::Watchtower => 0xA0A0A0,
        PoiKind::Shrine => 0xF0F0A0,
        PoiKind::MerchantCamp => 0x30C060,
        PoiKind::Ruin => 0x9A7A9A,
        PoiKind::Farmstead => 0xC0E060,
        PoiKind::Dungeon => 0xB040F0,
        PoiKind::Citadel => 0x8A1010,
        _ => 0xFFFFFF,
    }
}

fn quest_place(a: &ActiveQuest, carried: &[(String, u32)]) -> [i32; 2] {
    let have = |id: &str| state::carried(carried, id);
    a.quest.waypoint(a.done(&have)).pos
}

pub fn render(draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let layout = AtlasLayout::new(draw.size());
    let (profile, selected, carried, pos) = {
        let s = state::lock();
        (s.profile.clone().unwrap_or_default(), s.journal_selected, s.carried.clone(), s.position)
    };
    let log = &profile.quests;
    let here = [pos[0], pos[2]];
    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x70000000);
    draw::panel(draw, layout.panel);
    let h = layout.header;
    draw::text(draw, "Map & Journal", [h.x + 2.0, h.y + 3.0], GOLD);
    let (atlas, region) = {
        let m = lock();
        (m.atlas.clone(), m.region.clone())
    };
    draw::text_right(draw, &region, h.right() - 2.0, h.y + 3.0, TEXT_DIM);
    draw.fill([h.x, h.bottom() - 4.0, h.w, 1.0], argb(0x90, 0xB89B5E));

    // Quests.
    let have = |id: &str| state::carried(&carried, id);
    if log.active.is_empty() {
        let lines = wrap("No quests yet. Ask people in towns if they need a hand.", layout.detail.w, |s: &str| draw.text_width(s));
        for (i, line) in lines.iter().enumerate() {
            draw.text(line, [layout.rows[0].x, layout.rows[0].y + 2.0 + i as f32 * 9.0], TEXT_DIM, false);
        }
    }
    let selected = selected.min(log.active.len().saturating_sub(1));
    for (i, a) in log.active.iter().enumerate() {
        let r = layout.rows[i];
        if i == selected {
            draw.fill(r.arr(), ROW_SELECTED);
        } else if r.contains(mouse) {
            draw.fill(r.arr(), ROW_HOVER);
        }
        // A letter or a meeting is "done" only once its person is found: not ready before.
        let errand = matches!(a.quest.objective, crate::rpg::quest::Objective::Deliver { .. } | crate::rpg::quest::Objective::Meet { .. });
        let done = a.done(&have) && !errand;
        let title = fit(draw, &a.quest.title, r.w - 4.0);
        let story = a.quest.story.is_some();
        draw.text(&title, [r.x + 2.0, r.y + 1.0], if done && !story { 0xFF7FE07F } else if story { super::journal::STORY } else { TEXT }, true);
        let sub = if story {
            profile.story.chapter.clone()
        } else if done {
            "Ready to hand in".to_string()
        } else if log.pinned == Some(i as u8) {
            "Tracked".into()
        } else {
            a.quest.giver_at.name.clone()
        };
        let sub = fit(draw, &sub, r.w - 4.0);
        draw.text(&sub, [r.x + 2.0, r.y + 10.0], if log.pinned == Some(i as u8) && !done { GOLD } else { TEXT_DIM }, false);
    }
    if let Some(a) = log.active.get(selected) {
        let d = layout.detail;
        let (what, dir) = super::journal::heading(a, &carried, pos);
        let mut y = d.y + 1.0;
        let body = format!("{what}. {dir}. Reward: {}.", a.quest.reward.describe());
        for line in wrap(&body, d.w, |s: &str| draw.text_width(s)).iter().take(((d.h - 2.0) / 9.0) as usize) {
            draw.text(line, [d.x, y], TEXT, false);
            y += 9.0;
        }
        button(draw, layout.track, if log.pinned == Some(selected as u8) { "Tracked" } else { "Track" }, mouse);
        button(draw, layout.abandon, "Abandon", mouse);
    }

    // The map.
    let m = layout.map;
    draw.fill(m.arr(), 0xFF1A1610);
    let Some(atlas) = atlas else {
        draw::text(draw, "The map is still being drawn...", [m.x + 6.0, m.y + 6.0], TEXT_DIM);
        return;
    };
    let view = {
        let mut ms = lock();
        *ms.view.get_or_insert(MapView { center: here, scale: 8.0 })
    };
    let rect = m.arr();
    let explored = lock().explored.clone();
    let mut tooltip: Option<String> = None;
    if draw.push_clip(rect).is_ok() {
        // Land, cell by cell, where explored.
        if let Some(land) = &atlas.land {
            let cell = land.cell as f64;
            let px = (cell / view.scale) as f32 + 0.5;
            for z in 0..land.size {
                for x in 0..land.size {
                    let world = [(land.origin[0] + x as i32 * land.cell) as f64, (land.origin[1] + z as i32 * land.cell) as f64];
                    let s = view.to_screen(rect, world);
                    if s[0] < m.x - px || s[1] < m.y - px || s[0] > m.right() + px || s[1] > m.bottom() + px {
                        continue;
                    }
                    if !explored.seen([world[0] as i32, world[1] as i32]) {
                        continue;
                    }
                    let i = z * land.size + x;
                    let k = land.owner.get(i).filter(|o| **o > 0).and_then(|o| atlas.kingdoms.get(*o as usize - 1)).map(|k| k.color);
                    let c = land_color(land.height[i], k);
                    draw.fill([s[0] - px / 2.0, s[1] - px / 2.0, px, px], 0xFF00_0000 | c);
                }
            }
        }
        if atlas.land.is_none() {
            // A realm planned before maps kept the land: show explored ground plainly.
            let px = (crate::rpg::world::atlas::EXPLORE_CELL as f64 / view.scale) as f32 + 0.5;
            for c in explored.corners() {
                let s = view.to_screen(rect, [c[0] as f64, c[1] as f64]);
                if s[0] > m.right() || s[1] > m.bottom() || s[0] + px < m.x || s[1] + px < m.y {
                    continue;
                }
                let k = atlas.kingdom_at(c).map(|k| k.color);
                draw.fill([s[0], s[1], px, px], 0xFF00_0000 | land_color(80, k));
            }
        }
        // Roads.
        for road in &atlas.roads {
            let (color, size) = match road.tier {
                RoadTier::Highway => (0xFFE0D0A8, 2.0),
                RoadTier::Road => (0xFFC0B088, 1.5),
                RoadTier::Trail => (0xFF9A8460, 1.0),
            };
            for seg in road.path.windows(2) {
                if !explored.seen(seg[0]) && !explored.seen(seg[1]) {
                    continue;
                }
                let a = view.to_screen(rect, [seg[0][0] as f64, seg[0][1] as f64]);
                let b = view.to_screen(rect, [seg[1][0] as f64, seg[1][1] as f64]);
                let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                let steps = (len / 1.5).ceil().max(1.0) as usize;
                for t in 0..=steps {
                    let f = t as f32 / steps as f32;
                    draw.fill([a[0] + (b[0] - a[0]) * f - size / 2.0, a[1] + (b[1] - a[1]) * f - size / 2.0, size, size], color);
                }
            }
        }
        // Places along the roads, once seen.
        for p in &atlas.places {
            if !explored.seen(p.pos) {
                continue;
            }
            let s = view.to_screen(rect, [p.pos[0] as f64, p.pos[1] as f64]);
            draw.fill([s[0] - 2.0, s[1] - 2.0, 4.0, 4.0], 0xFF000000);
            draw.fill([s[0] - 1.0, s[1] - 1.0, 2.0, 2.0], 0xFF00_0000 | place_color(p.kind));
            if (mouse[0] - s[0]).abs() <= 3.0 && (mouse[1] - s[1]).abs() <= 3.0 && m.contains(mouse) {
                tooltip = Some(capital_first(&p.name));
            }
        }
        // Town and capital walls, once seen.
        for s in atlas.settlements.iter().filter(|s| matches!(s.kind, SettlementKind::Capital | SettlementKind::Town)) {
            if !explored.seen(s.pos) || view.scale > 8.0 {
                continue;
            }
            let wr = s.radius as f64 + 4.0;
            let steps = ((wr * std::f64::consts::TAU / view.scale) / 2.0).ceil().max(12.0) as usize;
            for i in 0..steps {
                let a = i as f64 / steps as f64 * std::f64::consts::TAU;
                let p = view.to_screen(rect, [s.pos[0] as f64 + a.cos() * wr, s.pos[1] as f64 + a.sin() * wr]);
                draw.fill([p[0] - 0.75, p[1] - 0.75, 1.5, 1.5], 0xFFA8A8A0);
            }
        }
        // Settlements: capitals are known to all; the rest once seen.
        for s in &atlas.settlements {
            let known = explored.seen(s.pos) || s.kind == SettlementKind::Capital;
            if !known {
                continue;
            }
            let p = view.to_screen(rect, [s.pos[0] as f64, s.pos[1] as f64]);
            let size = match s.kind {
                SettlementKind::Capital => 7.0,
                SettlementKind::Town => 5.0,
                SettlementKind::Village => 4.0,
                SettlementKind::Hamlet => 3.0,
            };
            let kc = atlas.kingdoms.get(s.kingdom as usize).map_or(0xFFFFFF, |k| k.color);
            draw.fill([p[0] - size / 2.0 - 1.0, p[1] - size / 2.0 - 1.0, size + 2.0, size + 2.0], 0xFF000000);
            draw.fill([p[0] - size / 2.0, p[1] - size / 2.0, size, size], 0xFF00_0000 | mix(kc, 0xFFFFFF, 0.35));
            let named = matches!(s.kind, SettlementKind::Capital | SettlementKind::Town) || view.scale <= 4.0;
            if named {
                let tw = draw.text_width(&s.name);
                draw.text(&s.name, [p[0] - tw / 2.0, p[1] + size / 2.0 + 1.0], 0xFFF0E8D0, true);
            }
            if (mouse[0] - p[0]).abs() <= size && (mouse[1] - p[1]).abs() <= size && m.contains(mouse) {
                tooltip = Some(atlas.describe(s.pos));
            }
        }
        // Quests: markers (kept at the edge when off the map).
        for (i, a) in log.active.iter().enumerate() {
            let at = quest_place(a, &carried);
            let s = view.to_screen(rect, [at[0] as f64, at[1] as f64]);
            let s = [s[0].clamp(m.x + 4.0, m.right() - 5.0), s[1].clamp(m.y + 4.0, m.bottom() - 9.0)];
            let big = i == selected;
            let size = if big { 6.0 } else { 4.0 };
            draw.fill([s[0] - size / 2.0 - 1.0, s[1] - size / 2.0 - 1.0, size + 2.0, size + 2.0], 0xFF000000);
            let color = if a.quest.story.is_some() { super::journal::STORY } else if a.done(&have) { 0xFF7FE07F } else { 0xFFF2C14E };
            draw.fill([s[0] - size / 2.0, s[1] - size / 2.0, size, size], color);
            if big {
                draw.text("!", [s[0] - 1.0, s[1] - 12.0], 0xFFF2C14E, true);
            }
            if (mouse[0] - s[0]).abs() <= 4.0 && (mouse[1] - s[1]).abs() <= 4.0 && m.contains(mouse) {
                tooltip = Some(a.quest.title.clone());
            }
        }
        // You.
        let me = view.to_screen(rect, here);
        draw.fill([me[0] - 3.0, me[1] - 3.0, 6.0, 6.0], 0xFF000000);
        draw.fill([me[0] - 2.0, me[1] - 2.0, 4.0, 4.0], 0xFFFFFFFF);
        let _ = draw.pop_clip();
    }
    draw::border(draw, m, 0xFF6B5A3A);
    button(draw, layout.zoom_in, "+", mouse);
    button(draw, layout.zoom_out, "-", mouse);
    button(draw, layout.recenter, "o", mouse);
    // Scale and the land under the cursor.
    let scale_label = format!("{} blocks/px", view.scale as i32);
    draw.text(&scale_label, [m.x + 3.0, m.bottom() - 9.0], TEXT_DIM, true);
    if tooltip.is_none() && m.contains(mouse) {
        let w = view.to_world(rect, mouse);
        let p = [w[0] as i32, w[1] as i32];
        if explored.seen(p) {
            tooltip = Some(format!("{} ({}, {})", atlas.describe(p), p[0], p[1]));
        }
    }
    if let Some(t) = tooltip {
        let _ = draw.gui_tooltip(&[crate::game::text::colored(t, 0xF0E8D0)], mouse);
    }
}

fn capital_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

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
    let tw = draw.text_width(label);
    draw.text(label, [r.x + (r.w - tw) / 2.0, r.y + (r.h - 8.0) / 2.0], if r.contains(mouse) { GOLD } else { TEXT }, true);
}

pub fn click(mouse: [f32; 2]) -> bool {
    let mut s = state::lock();
    let layout = AtlasLayout::new(s.screen_size);
    let rect = layout.map.arr();
    let n = s.profile.as_ref().map_or(0, |p| p.quests.active.len());
    if let Some(i) = layout.row_at(mouse).filter(|i| *i < n) {
        s.journal_selected = i;
        // Show where it is.
        let carried = s.carried.clone();
        if let Some(a) = s.profile.as_ref().and_then(|p| p.quests.active.get(i)) {
            let at = quest_place(a, &carried);
            if let Some(v) = lock().view.as_mut() {
                v.center = [at[0] as f64, at[1] as f64];
            }
        }
        return true;
    }
    if layout.zoom_in.contains(mouse) || layout.zoom_out.contains(mouse) {
        let steps = if layout.zoom_in.contains(mouse) { -1 } else { 1 };
        let centre = [layout.map.x + layout.map.w / 2.0, layout.map.y + layout.map.h / 2.0];
        if let Some(v) = lock().view.as_mut() {
            v.zoom(rect, centre, steps);
        }
        return true;
    }
    if layout.recenter.contains(mouse) {
        let p = s.position;
        if let Some(v) = lock().view.as_mut() {
            v.center = [p[0], p[2]];
        }
        return true;
    }
    if layout.map.contains(mouse) {
        return true;
    }
    if n == 0 {
        return false;
    }
    let i = s.journal_selected.min(n - 1) as u8;
    if layout.track.contains(mouse) {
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

/// Scrolling over the map zooms it.
pub fn scroll(mouse: [f32; 2], amount: f64) -> bool {
    let size = state::lock().screen_size;
    let layout = AtlasLayout::new(size);
    if !layout.map.contains(mouse) || amount == 0.0 {
        return false;
    }
    if let Some(v) = lock().view.as_mut() {
        v.zoom(layout.map.arr(), mouse, if amount > 0.0 { -1 } else { 1 });
    }
    true
}

/// Dragging on the map pans it.
pub fn drag(mouse: [f32; 2], delta: [f32; 2]) {
    let size = state::lock().screen_size;
    let layout = AtlasLayout::new(size);
    if !layout.map.contains(mouse) {
        return;
    }
    if let Some(v) = lock().view.as_mut() {
        v.pan(delta);
    }
}
