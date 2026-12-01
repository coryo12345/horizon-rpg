//! What the client knows: its own synced profile (refreshed each client tick, since draw hooks
//! get a read-only host that can't reach attachments) and the UI's state.
use crate::game::attachments::PROFILE;
use crate::rpg::profile::PlayerProfile;
use crate::rpg::skills::Skill;
use mod_api::{ClientHost, Holder};
use std::sync::{Mutex, MutexGuard};

/// Which page of the mod's screen is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Character,
}

pub struct ClientState {
    /// The local player's profile, as last synced from the server.
    pub profile: Option<PlayerProfile>,
    /// The page to show when the mod's screen is open.
    pub page: Page,
    pub selected_skill: Skill,
    /// Close the screen at the next client tick (input hooks can't close it themselves).
    pub close_requested: bool,
    /// The GUI size at the last draw, for input hooks (which aren't told it).
    pub screen_size: [f32; 2],
}

static STATE: Mutex<ClientState> = Mutex::new(ClientState {
    profile: None,
    page: Page::Character,
    selected_skill: Skill::Mining,
    close_requested: false,
    screen_size: [0.0, 0.0],
});

pub fn lock() -> MutexGuard<'static, ClientState> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Copies the local player's synced profile into the client state.
pub fn refresh_profile(host: &mut dyn ClientHost) {
    let Some(player) = host.local_player() else {
        lock().profile = None;
        return;
    };
    let profile = PROFILE.get_existing(host.attachments(), Holder::Player(player.uuid())).ok().flatten();
    lock().profile = profile;
}
