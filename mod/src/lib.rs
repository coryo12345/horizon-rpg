//! Horizon RPG: skills, abilities, magic, quests and procedural kingdoms for Horizon.
//!
//! - `rpg`: the engine-free core (all game logic, unit tested, no `mod_api`).
//! - `game`: the Horizon adapter (hooks, registries, networking, UI).
//!
//! This file only routes hooks to the adapter; keep logic out of it.
pub mod game;
pub mod rpg;

use mod_api::{
    BlockDropsEvent, BreakBlockEvent, EntityPlaceEvent, Flow, Hooks, LevelHost, LevelRandomHost,
    LivingDamagePostEvent, PlayerLoggedInEvent, PlayerLoggedOutEvent, RegisterCommandsEvent,
    RunModCommandEvent, ServerHost, ServerStoppedEvent, ServerTickEvent, ServerTickPhase,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        game::players::on_login(host, event);
    }

    fn player_logged_out(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        game::players::on_logout(host, event);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickEnd { .. } = event.phase {
            game::players::on_tick_end(host);
        }
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        game::players::on_server_stopped();
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        game::skills::on_break_block(host, event)
    }

    fn block_drops(&self, _host: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        game::skills::on_block_drops(event)
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
        game::skills::on_entity_place(host, event)
    }

    fn living_damage_post(&self, _host: &mut dyn LevelRandomHost, event: &mut LivingDamagePostEvent<'_>) {
        game::skills::on_damage_post(event);
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        game::commands::register(event);
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        game::commands::run(host, event)
    }
}
