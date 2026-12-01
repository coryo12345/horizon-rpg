//! The mod's Controls bindings, listed under the mod in Options > Controls.
use super::state::{self, Page};
use crate::game::net;
use crate::rpg::MOD_ID;
use crate::rpg::abilities::BAR_SLOTS;
use crate::rpg::net::Request;
use mod_api::{ClientHost, KeyConflictContext, KeyRegistration, Registrar};

pub const CHARACTER: &str = "character";
pub const SPELLBOOK: &str = "spellbook";
pub const JOURNAL: &str = "journal";
/// Ability bar slots, in order.
pub const SLOTS: [&str; BAR_SLOTS] = ["ability_1", "ability_2", "ability_3", "ability_4", "ability_5"];
const SLOT_KEYS: [&str; BAR_SLOTS] = ["z", "x", "c", "v", "b"];

const CATEGORY: &str = "Horizon RPG";

pub fn register(registrar: &mut dyn Registrar) {
    let key = |id: &str, label: &str, key: &str| {
        KeyRegistration::new(id, &format!("key.keyboard.{key}"))
            .label(label)
            .category(CATEGORY)
            .context(KeyConflictContext::InGame)
    };
    registrar.register_key_mapping(key(CHARACTER, "Character sheet", "k"));
    registrar.register_key_mapping(key(SPELLBOOK, "Spellbook", "p"));
    registrar.register_key_mapping(key(JOURNAL, "Quest journal", "j"));
    for (i, id) in SLOTS.iter().enumerate() {
        registrar.register_key_mapping(key(id, &format!("Ability slot {}", i + 1), SLOT_KEYS[i]));
    }
}

/// Acts on key presses, each client tick.
pub fn poll(host: &mut dyn ClientHost) {
    if host.consume_click(MOD_ID, CHARACTER) && host.playing() {
        state::lock().page = Page::Character;
        host.mod_screen_open(MOD_ID);
    }
    if host.consume_click(MOD_ID, SPELLBOOK) && host.playing() {
        state::lock().page = Page::Spellbook;
        host.mod_screen_open(MOD_ID);
    }
    if host.consume_click(MOD_ID, JOURNAL) && host.playing() {
        state::lock().page = Page::Journal;
        host.mod_screen_open(MOD_ID);
    }
    for (slot, id) in SLOTS.iter().enumerate() {
        // Drain every queued press so a held key doesn't fire a burst later.
        let mut pressed = false;
        while host.consume_click(MOD_ID, id) {
            pressed = true;
        }
        if pressed && host.playing() {
            net::send(host, &Request::UseSlot { slot: slot as u8 });
        }
    }
}
