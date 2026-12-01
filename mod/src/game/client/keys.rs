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
pub const LOADOUT: &str = "loadout";
pub const MAP: &str = "map";
/// Ability bar slots, in order.
pub const SLOTS: [&str; BAR_SLOTS] = ["ability_1", "ability_2", "ability_3", "ability_4", "ability_5"];
// Slot 5 was B, which Horizon itself uses for its emote wheel.
const SLOT_KEYS: [&str; BAR_SLOTS] = ["z", "x", "c", "v", "r"];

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
    registrar.register_key_mapping(key(LOADOUT, "Ability bar setup", "l"));
    registrar.register_key_mapping(key(MAP, "Map", "m"));
    for (i, id) in SLOTS.iter().enumerate() {
        registrar.register_key_mapping(key(id, &format!("Ability slot {}", i + 1), SLOT_KEYS[i]));
    }
}

/// The key bound to ability slot `slot`, as a short label ("Z", "M4", "S-X").
pub fn slot_label(host: &dyn ClientHost, slot: usize) -> String {
    let Some(id) = SLOTS.get(slot) else { return String::new() };
    match host.mod_key(MOD_ID, id) {
        Some((key, mods)) => {
            let name = key_label(&key);
            let prefix = [(1, "S-"), (2, "C-"), (4, "A-")].iter().filter(|(b, _)| mods.bits & b != 0).map(|(_, p)| *p).collect::<String>();
            format!("{prefix}{name}")
        }
        None => (slot + 1).to_string(),
    }
}

/// "key.keyboard.z" → "Z", "key.mouse.4" → "M4", "key.keyboard.left.alt" → "LALT".
pub fn key_label(key: &str) -> String {
    if let Some(rest) = key.strip_prefix("key.mouse.") {
        return format!("M{rest}");
    }
    let rest = key.strip_prefix("key.keyboard.").unwrap_or(key);
    if rest == "unknown" {
        return "-".into();
    }
    let parts: Vec<&str> = rest.split('.').collect();
    let label = match parts.as_slice() {
        ["left", k] => format!("L{}", k.chars().take(3).collect::<String>()),
        ["right", k] => format!("R{}", k.chars().take(3).collect::<String>()),
        ["keypad", k] => format!("N{k}"),
        _ => rest.chars().take(4).collect(),
    };
    label.to_uppercase()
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
        super::atlas::lock().view = None;
        host.mod_screen_open(MOD_ID);
    }
    if host.consume_click(MOD_ID, LOADOUT) && host.playing() {
        state::lock().page = Page::Loadout;
        host.mod_screen_open(MOD_ID);
    }
    if host.consume_click(MOD_ID, MAP) && host.playing() {
        state::lock().page = Page::Journal;
        super::atlas::lock().view = None;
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
