//! Horizon RPG: skills, abilities, magic, quests and procedural kingdoms for Horizon.
//!
//! - `rpg`: the engine-free core (all game logic, unit tested, no `mod_api`).
//! - `game`: the Horizon adapter (hooks, registries, networking, UI).
//!
//! This file only routes hooks; keep logic out of it.
pub mod rpg;

use mod_api::{self, Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        let line = format!("[{}] Welcome, {}!", rpg::MOD_ID, event.name);
        if let Some(player) = host.player(event.player) {
            let _ = player.tell(host, Text::literal(line));
        }
    }
}
