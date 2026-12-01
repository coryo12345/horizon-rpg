//! The mod's Controls bindings, listed under the mod in Options > Controls.
use super::state::{self, Page};
use crate::rpg::MOD_ID;
use mod_api::{ClientHost, KeyConflictContext, KeyRegistration, Registrar};

pub const CHARACTER: &str = "character";

const CATEGORY: &str = "Horizon RPG";

pub fn register(registrar: &mut dyn Registrar) {
    let key = |id: &str, label: &str, key: &str| {
        KeyRegistration::new(id, key).label(label).category(CATEGORY).context(KeyConflictContext::InGame)
    };
    registrar.register_key_mapping(key(CHARACTER, "Character sheet", "key.keyboard.k"));
}

/// Acts on key presses, each client tick.
pub fn poll(host: &mut dyn ClientHost) {
    if host.consume_click(MOD_ID, CHARACTER) && host.playing() {
        state::lock().page = Page::Character;
        host.mod_screen_open(MOD_ID);
    }
}
