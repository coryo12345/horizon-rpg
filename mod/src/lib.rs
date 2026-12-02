//! Horizon RPG: skills, abilities, magic, quests and procedural kingdoms for Horizon.
//!
//! - `rpg`: the engine-free core (all game logic, unit tested, no `mod_api`).
//! - `game`: the Horizon adapter (hooks, registries, networking, UI).
//!
//! This file only routes hooks to the adapter; keep logic out of it.
pub mod game;
pub mod rpg;

use mod_api::{
    EffectApplicable, EntityInteractSpecificEvent, EntityMountEvent, ItemExpireEvent, PlayLevelSoundAtPositionEvent, EntityJoinLevelEvent, LivingDeathEvent, MobEffectApplicableEvent,
    ClientHost, ClientTickPostEvent, GuiRenderPostEvent, HostSide, LevelTickPostEvent, LivingDropsEvent, RightClickItemEvent, RightClickBlockEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenMouseDraggedPostEvent, ScreenRenderPostEvent,
    BlockDropsEvent, BreakBlockEvent, EntityPlaceEvent, EntityTameEvent, Flow, FurnaceExtractEvent, ItemFishedEvent, Hooks, LevelHost, LevelRandomHost,
    LivingDamagePostEvent, LivingFallEvent, LivingIncomingDamageEvent, LoopContext, Registrar,
    RegistrationContext, PlayerBrewedPotionEvent, PlayerLoggedInEvent, PlayerLoggedOutEvent, RegisterCommandsEvent,
    RunModCommandEvent, PlayerBreakSpeedEvent, ChunkLoadEvent, RegisterConfigsEvent, ConfigLoadingEvent, ConfigReloadingEvent, RegisterEntityRenderersEvent, ServerHost, ServerStoppedEvent, ServerTickEvent, ServerTickPhase,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _context: &RegistrationContext) {
        game::registry::register(registrar);
        game::client::keys::register(registrar);
        game::net::register(registrar);
        game::worldgen::register(registrar);
        game::npc::register(registrar);
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        game::client::hud::render(host, event);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        game::client::tick(host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        game::client::screen::render(host, event);
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        game::client::screen::mouse_scrolled(host, event)
    }

    fn screen_mouse_dragged_post(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPostEvent<'_>) {
        game::client::screen::mouse_dragged(host, event);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        game::client::screen::mouse_pressed(host, event)
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        game::players::on_login(host, event);
    }

    fn player_logged_out(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        game::mounts::on_logout(host, event.player);
        game::players::on_logout(host, event);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickEnd { .. } = event.phase {
            game::players::on_tick_end(host);
            game::mounts::on_server_tick(host);
            game::artifacts::on_server_tick(host);
        }
    }

    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = host {
            game::abilities::on_level_tick(host, event.level);
            game::pulses::on_level_tick(host, event.level);
            game::worldgen::sync_saved_plan(host, event.level);
            game::npc::on_level_tick(host, event.level);
            if event.level.dimension().id(host).as_deref() == Some("minecraft:overworld") {
                game::worldgen::clear_road_trees(host, event.level);
            }
        }
    }

    fn chunk_load(&self, _host: &mut dyn ServerHost, event: &mut ChunkLoadEvent<'_>) {
        game::worldgen::on_chunk_load(event);
    }

    fn server_stopped(&self, host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        game::artifacts::clear_constructs(host);
        game::artifacts::on_server_stopped();
        game::players::on_server_stopped();
        game::npc::on_server_stopped();
        game::delves::on_server_stopped();
        game::story::on_server_stopped();
        game::trials::on_server_stopped();
        game::pulses::on_server_stopped();
        game::mounts::on_server_stopped();
    }

    fn play_level_sound_at_position(&self, _host: HostSide<'_>, event: &mut PlayLevelSoundAtPositionEvent<'_>) -> Flow {
        game::npc::on_sound(event);
        Flow::Continue
    }

    fn item_expire(&self, _host: &mut dyn ServerHost, event: &mut ItemExpireEvent<'_>) {
        game::artifacts::on_item_expire(event);
    }

    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        game::npc::on_join(event);
        if event.kind == "minecraft:item" {
            game::artifacts::on_join_item(host, event.entity);
        }
        if matches!(event.kind, "minecraft:wolf" | "minecraft:horse" | "minecraft:donkey" | "minecraft:camel" | "minecraft:skeleton_horse") {
            game::pulses::on_join(host, event.entity);
        }
        Flow::Continue
    }

    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        game::npc::on_death(host, event);
        game::quests::on_death(host, event);
        game::delves::on_death(host, event);
        game::story::on_death(host, event);
        game::mounts::on_death(host, event.entity);
        Flow::Continue
    }

    fn entity_mount(&self, host: &mut dyn ServerHost, event: &mut EntityMountEvent<'_>) -> Flow {
        game::mounts::on_mount(host, event);
        if event.cancelled { Flow::Cancel } else { Flow::Continue }
    }

    fn mob_effect_applicable(&self, host: &mut dyn ServerHost, event: &mut MobEffectApplicableEvent) -> Option<EffectApplicable> {
        game::npc::effect_applicable(host, event)
    }

    fn entity_interact_specific(&self, host: &mut dyn ServerHost, event: &mut EntityInteractSpecificEvent<'_>) -> Flow {
        game::npc::on_interact(host, event)
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        game::skills::on_break_block(host, event)
    }

    fn player_break_speed(&self, host: HostSide<'_>, event: &mut PlayerBreakSpeedEvent) -> Flow {
        game::skills::on_break_speed(host, event)
    }

    fn block_drops(&self, _host: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        game::skills::on_block_drops(event)
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
        game::skills::on_entity_place(host, event)
    }

    fn living_incoming_damage(
        &self,
        _host: &mut dyn LevelRandomHost,
        event: &mut LivingIncomingDamageEvent<'_>,
    ) -> Flow {
        game::skills::on_incoming_damage(event)
    }

    fn living_fall(&self, _context: &dyn LoopContext, event: &mut LivingFallEvent<'_>) -> Flow {
        game::skills::on_fall(event)
    }

    fn living_damage_post(&self, _host: &mut dyn LevelRandomHost, event: &mut LivingDamagePostEvent<'_>) {
        game::skills::on_damage_post(event);
    }

    fn item_fished(&self, host: &mut dyn ServerHost, event: &mut ItemFishedEvent<'_>) -> Flow {
        game::skills::on_item_fished(host, event)
    }

    fn furnace_extract(&self, host: &mut dyn ServerHost, event: &mut FurnaceExtractEvent<'_>) {
        game::skills::on_furnace_extract(host, event);
    }

    fn player_brewed_potion(&self, host: &mut dyn ServerHost, event: &mut PlayerBrewedPotionEvent<'_>) {
        game::skills::on_brewed_potion(host, event);
    }

    fn entity_tame(&self, host: &mut dyn ServerHost, event: &mut EntityTameEvent<'_>) {
        game::skills::on_entity_tame(host, event);
    }

    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        game::trials::on_right_click_block(host, event)
    }

    fn right_click_item(&self, mut host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
        if matches!(game::artifacts::on_right_click_item(host.reborrow(), event), Flow::Cancel) {
            return Flow::Cancel;
        }
        if game::mounts::is_whistle(event) {
            return game::mounts::on_right_click_item(host, event);
        }
        game::magic::on_right_click_item(host, event)
    }

    fn living_drops(&self, host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
        game::mounts::on_living_drops(host, event);
        game::artifacts::on_living_drops(host, event);
        game::gear::on_living_drops(host, event);
        game::delves::on_living_drops(host, event);
        game::magic::on_living_drops(host, event)
    }

    fn register_entity_renderers(&self, _context: &RegistrationContext, event: &mut RegisterEntityRenderersEvent<'_>) {
        game::client::npc_render::register(event);
    }

    fn register_configs(&self, _host: HostSide<'_>, event: &mut RegisterConfigsEvent<'_>) {
        game::config::register(event);
    }

    fn config_loading(&self, _host: HostSide<'_>, event: &mut ConfigLoadingEvent<'_>) {
        game::config::load(event.config);
    }

    fn config_reloading(&self, _host: HostSide<'_>, event: &mut ConfigReloadingEvent<'_>) {
        game::config::load(event.config);
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        game::commands::register(event);
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        game::commands::run(host, event)
    }
}
