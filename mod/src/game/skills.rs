//! Skill XP and passives, wired to the game's hooks.
//!
//! Hooks with a full `ServerHost` judge and award directly. Hooks with restricted hosts
//! (drops, damage) work from the session cache and queue what needs the host for the tick.
use super::attachments::{PLACED, chunk_of};
use super::session::{self, CombatEvent, PendingBreak};
use crate::rpg::skills::{Category, Skill, perks, sources};
use crate::rpg::util::blockstate::ParsedState;
use mod_api::{
    BlockDropsEvent, BreakBlockEvent, EntityPlaceEvent, Flow, GameMode, Hand, Holder, LivingDamagePostEvent, PlayerRef,
    ServerHost,
};

/// Whether a player's game mode earns skill XP.
fn earns_xp(host: &dyn ServerHost, player: PlayerRef) -> bool {
    matches!(player.game_mode(host), Some(GameMode::Survival | GameMode::Adventure))
}

/// A player breaks a block: award gathering XP unless a player placed it, and remember the break
/// so `block_drops` can roll bonus drops.
pub fn on_break_block(host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
    let Some(player) = host.players().acting_player() else { return Flow::Continue };
    if !earns_xp(host, player) {
        return Flow::Continue;
    }
    let Some(state) = host.block_state_string(event.state) else { return Flow::Continue };
    let parsed = ParsedState::parse(&state);
    let Some(xp) = sources::block_xp(parsed.block) else { return Flow::Continue };
    if !sources::crop_counts(&xp, parsed.prop_u32("age")) {
        return Flow::Continue;
    }
    if take_placed(host, event.pos) {
        return Flow::Continue;
    }
    let uuid = player.uuid();
    let mut sessions = session::lock();
    sessions.grant_xp(uuid, xp.skill, xp.xp as u64);
    if xp.skill.category() == Category::Gathering {
        sessions.pending_breaks.push(PendingBreak { player: uuid, pos: event.pos, skill: xp.skill });
    }
    Flow::Continue
}

/// Forgets a player-placed block at `pos`, returning whether there was one.
fn take_placed(host: &mut dyn ServerHost, pos: [i32; 3]) -> bool {
    let holder = Holder::Chunk(chunk_of(pos));
    let Ok(Some(mut placed)) = PLACED.get_existing(host, holder) else { return false };
    if !placed.take(pos) {
        return false;
    }
    if let Err(e) = PLACED.set(host, holder, placed) {
        super::log::rpg_warn!("could not update placed blocks: {e:?}");
    }
    true
}

/// A block's drops are ready: roll the breaker's double-drop chance.
pub fn on_block_drops(event: &mut BlockDropsEvent<'_>) -> Flow {
    let Some(breaker) = event.breaker else { return Flow::Continue };
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let mut sessions = session::lock();
    let Some(i) = sessions.pending_breaks.iter().position(|b| b.player == breaker && b.pos == pos) else {
        return Flow::Continue;
    };
    let pending = sessions.pending_breaks.swap_remove(i);
    let chance = perks::double_drop_chance(sessions.level(breaker, pending.skill));
    if sessions.rng.chance(chance) {
        let extra: Vec<_> = event.drops.clone();
        event.drops.extend(extra);
    }
    Flow::Continue
}

/// A player places a block worth skill XP: remember it, so breaking it again earns nothing.
pub fn on_entity_place(host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
    let Some(placer) = event.placer else { return Flow::Continue };
    let Some(uuid) = placer.uuid(host) else { return Flow::Continue };
    if host.player(uuid).is_none() {
        return Flow::Continue;
    }
    let Some(state) = host.block_state_string(event.state) else { return Flow::Continue };
    if sources::block_xp(ParsedState::parse(&state).block).is_none() {
        return Flow::Continue;
    }
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let holder = Holder::Chunk(chunk_of(pos));
    match PLACED.get(host, holder) {
        Ok(mut placed) => {
            if placed.mark(pos)
                && let Err(e) = PLACED.set(host, holder, placed)
            {
                super::log::rpg_warn!("could not record placed block: {e:?}");
            }
        }
        Err(e) => super::log::rpg_warn!("could not read placed blocks: {e:?}"),
    }
    Flow::Continue
}

/// A hit landed: queue combat XP for the attacker and defense XP for a hurt player.
pub fn on_damage_post(event: &LivingDamagePostEvent<'_>) {
    let damage = event.container.health_damage();
    if !(damage > 0.0) {
        return;
    }
    let mut sessions = session::lock();
    let attacker = sessions.player_for_entity(event.source.causing);
    let victim = sessions.player_for_entity(event.entity);
    if let Some(player) = attacker
        && event.source.causing != event.entity
    {
        sessions.combat.push(CombatEvent::Dealt {
            player,
            damage_type: event.source.damage_type.to_owned(),
            target: event.kind.to_owned(),
            damage,
        });
    }
    if let Some(player) = victim {
        sessions.combat.push(CombatEvent::Taken {
            player,
            damage_type: event.source.damage_type.to_owned(),
            damage,
        });
    }
}

/// Resolves queued combat into XP, with the full host (to read held weapons).
pub fn resolve_combat(host: &mut dyn ServerHost) {
    let events = std::mem::take(&mut session::lock().combat);
    for event in events {
        match event {
            CombatEvent::Dealt { player, damage_type, target, damage } => {
                let held = held_item(host, player);
                let is_enemy = false; // the target may be gone by now; the core table classifies by id
                if let Some((skill, xp)) = sources::hit_xp(&damage_type, held.as_deref(), &target, is_enemy, damage)
                    && can_earn(host, player)
                {
                    session::lock().grant_xp(player, skill, xp);
                }
            }
            CombatEvent::Taken { player, damage_type, damage } => {
                if let Some((skill, xp)) = sources::damage_taken_xp(&damage_type, damage)
                    && can_earn(host, player)
                {
                    session::lock().grant_xp(player, skill, xp);
                }
            }
        }
    }
}

fn can_earn(host: &mut dyn ServerHost, uuid: u128) -> bool {
    host.player(uuid).is_some_and(|p| earns_xp(host, p))
}

/// The id of the item in a player's main hand.
fn held_item(host: &mut dyn ServerHost, uuid: u128) -> Option<String> {
    let player = host.player(uuid)?;
    let living = host.living(player.entity())?;
    let stack = living.hand_item(host, Hand::Main)?;
    Some(stack.item().id(host))
}

/// Skills a player can level by gathering, for help text.
pub fn gathering_skills() -> impl Iterator<Item = Skill> {
    Skill::ALL.into_iter().filter(|s| s.category() == Category::Gathering)
}
