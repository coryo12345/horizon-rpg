//! The client side: the synced profile, keybinds, the mod's screen and HUD.
pub mod atlas;
pub mod character;
pub mod dialogue;
pub mod draw;
pub mod hud;
pub mod journal;
pub mod keys;
pub mod loadout;
pub mod npc_render;
pub mod screen;
pub mod shop;
pub mod spellbook;
pub mod state;

use mod_api::ClientHost;

/// Runs at the end of every client tick.
pub fn tick(host: &mut dyn ClientHost) {
    state::refresh_profile(host);
    keys::poll(host);
    screen::tick(host);
    let tick = super::client::state::lock().now;
    npc_render::refresh(host, tick);
    atlas::tick(host, tick);
    let outbox = std::mem::take(&mut state::lock().outbox);
    for request in outbox {
        crate::game::net::send(host, &request);
    }
}
