//! The mod's one screen (`mod_screen_open`), routed to the page the state names.
use super::{character, dialogue, journal, shop, spellbook};
use super::state::{self, Page};
use crate::rpg::MOD_ID;
use mod_api::{ClientHost, Flow, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent};

fn is_ours(host: &dyn ClientHost) -> bool {
    host.mod_screen() == Some(MOD_ID)
}

pub fn render(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if !is_ours(host) {
        return;
    }
    let size = event.draw.size();
    let page = {
        let mut s = state::lock();
        s.screen_size = size;
        s.page
    };
    match page {
        Page::Character => character::render(host, &mut *event.draw, event.screen.mouse),
        Page::Spellbook => spellbook::render(&mut *event.draw, event.screen.mouse),
        Page::Dialogue => dialogue::render(&mut *event.draw, event.screen.mouse),
        Page::Journal => journal::render(&mut *event.draw, event.screen.mouse),
        Page::Shop => shop::render(&mut *event.draw, event.screen.mouse),
    }
}

pub fn mouse_pressed(host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
    if !is_ours(host) || event.button > 1 {
        return Flow::Continue;
    }
    let page = state::lock().page;
    let right = event.button == 1;
    let handled = match page {
        Page::Shop => shop::click(event.screen.mouse, right),
        _ if right => false,
        Page::Character => character::click(event.screen.mouse),
        Page::Spellbook => spellbook::click(event.screen.mouse),
        Page::Dialogue => dialogue::click(event.screen.mouse),
        Page::Journal => journal::click(event.screen.mouse),
    };
    if handled { Flow::Cancel } else { Flow::Continue }
}

/// Each client tick: closes the screen when a page asked to.
pub fn tick(host: &mut dyn ClientHost) {
    if std::mem::take(&mut state::lock().close_requested) {
        host.mod_screen_close(MOD_ID);
    }
    if std::mem::take(&mut state::lock().open_requested) {
        state::lock().page = Page::Dialogue;
        host.mod_screen_open(MOD_ID);
    }
    if std::mem::take(&mut state::lock().open_shop_requested) {
        state::lock().page = Page::Shop;
        host.mod_screen_open(MOD_ID);
    }
    // A conversation ends when its screen closes (Esc).
    let mut s = state::lock();
    if s.page == Page::Dialogue && host.mod_screen() != Some(MOD_ID) && !s.open_requested
        && let Some(view) = s.dialogue.take()
    {
        // Let the NPC go about their day.
        s.outbox.push(crate::rpg::net::Request::Dialogue { entity: view.entity, choice: crate::rpg::npc::dialogue::Choice::Farewell.tag() });
    }
    if s.page == Page::Shop && host.mod_screen() != Some(MOD_ID) && !s.open_shop_requested {
        s.shop = None;
    }
}
