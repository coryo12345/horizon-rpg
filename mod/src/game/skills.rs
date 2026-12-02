//! Skill XP and passives, wired to the game's hooks.
//!
//! Hooks with a full `ServerHost` judge and award directly. Hooks with restricted hosts
//! (drops, damage) work from the session cache and queue what needs the host for the tick.
use super::attachments::{PLACED, chunk_of};
use super::registry;
use super::session::{self, CombatEvent, Notice, PendingBreak};
use crate::rpg::abilities::Ability;
use crate::rpg::skills::{Category, Skill, combat, perks, sources};
use crate::rpg::util::blockstate::ParsedState;
use mod_api::{
    BlockDropsEvent, BreakBlockEvent, EntityPlaceEvent, Flow, GameMode, Hand, Holder, LivingDamagePostEvent,
    LivingFallEvent, LivingIncomingDamageEvent, PlayerRef, ServerHost,
};

/// A hit is about to land: apply the attacker's weapon passives, then the defender's.
pub fn on_incoming_damage(event: &mut LivingIncomingDamageEvent<'_>) -> Flow {
    let mut sessions = session::lock();
    let damage_type = event.source.damage_type;

    if let Some(attacker) = sessions.player_for_entity(event.source.causing)
        && event.source.causing != event.entity
    {
        let skill = match damage_type {
            "minecraft:arrow" => Some(Skill::Archery),
            "minecraft:player_attack" => match event.weapon {
                None => Some(Skill::Unarmed),
                Some(stack) => registry::weapon_skill(stack.item()),
            },
            _ => None,
        };
        if let Some(skill) = skill {
            let level = sessions.level(attacker, skill);
            let roll = sessions.rng.f64();
            let out = combat::outgoing(skill, level, event.container.new_damage(), roll);
            event.container.set_new_damage(out.damage);
            if out.critical {
                sessions.notify(attacker, Notice::Callout("Critical hit!"));
            }
            // Dawnstring: its arrows strike the undead three times as hard, and burn.
            if skill == Skill::Archery && sessions.players.get(&attacker).is_some_and(|s| s.dawnstring) {
                if super::spells::is_undead(event.kind) {
                    event.container.set_new_damage(event.container.new_damage() * 3.0);
                }
                let damage = event.container.new_damage();
                sessions.imbued.push(super::session::ImbuedHit { player: attacker, target: event.entity as u32, imbue: crate::rpg::loot::Imbue::Flame, damage, roll: 1.0 });
            }
            // An imbued weapon's element: Radiant now (it changes the damage), the rest after.
            let imbue = sessions.players.get(&attacker).and_then(|s| s.gear.imbue);
            if let Some(imbue) = imbue
                && matches!(skill, Skill::Swords | Skill::Axes | Skill::Archery)
            {
                let undead = super::spells::is_undead(event.kind);
                let roll = sessions.rng.f64();
                let hit = crate::rpg::loot::forge::on_hit(imbue, event.container.new_damage(), undead, roll);
                event.container.set_new_damage(event.container.new_damage() * hit.damage_mult);
                let damage = event.container.new_damage();
                sessions.imbued.push(super::session::ImbuedHit { player: attacker, target: event.entity as u32, imbue, damage, roll });
            }
            // The mod's weapons: their art acts after the hit (a run of hits within 2 s counts).
            let art = sessions.players.get(&attacker).and_then(|s| s.gear.art);
            if let Some(art) = art
                && damage_type == "minecraft:player_attack"
            {
                let now = sessions.now;
                let streak = match sessions.streaks.get(&attacker) {
                    Some((n, at)) if now.saturating_sub(*at) <= 40 => n + 1,
                    _ => 1,
                };
                sessions.streaks.insert(attacker, (streak, now));
                let damage = event.container.new_damage();
                sessions.art_hits.push(super::session::ArtHit { player: attacker, target: event.entity as u32, art, damage, streak });
            }
        }
    }

    if let Some(victim) = sessions.player_for_entity(event.entity)
        && combat::is_attack(damage_type)
    {
        let defense = sessions.level(victim, Skill::Defense);
        let acrobatics = sessions.level(victim, Skill::Acrobatics);
        let roll = sessions.rng.f64();
        let hit = combat::incoming(defense, acrobatics, event.container.new_damage(), roll);
        event.container.set_new_damage(hit.damage);
        if hit.dodged {
            sessions.notify(victim, Notice::Callout("Dodged!"));
        }
    }
    Flow::Continue
}

/// A player is about to take fall damage: an Acrobatics roll may halve it.
pub fn on_fall(event: &mut LivingFallEvent<'_>) -> Flow {
    if event.kind != "minecraft:player" {
        return Flow::Continue;
    }
    let mut sessions = session::lock();
    let Some(player) = sessions.player_for_entity(event.entity as i32) else { return Flow::Continue };
    let level = sessions.level(player, Skill::Acrobatics);
    let sneaking = sessions.players.get(&player).is_some_and(|s| s.sneaking);
    let roll = sessions.rng.f64();
    if let Some(multiplier) = combat::fall(level, sneaking, event.multiplier, roll) {
        event.multiplier = multiplier;
        let callout = if sneaking { "Graceful roll!" } else { "Rolled!" };
        sessions.notify(player, Notice::Callout(callout));
    }
    Flow::Continue
}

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
    {
        let mut sessions = session::lock();
        sessions.grant_xp(uuid, xp.skill, xp.xp as u64);
        if xp.skill.category() == Category::Gathering {
            sessions.pending_breaks.push(PendingBreak { player: uuid, pos: event.pos, skill: xp.skill });
        }
    }
    if xp.skill == Skill::Woodcutting {
        let block = parsed.block.to_string();
        super::abilities::maybe_fell(host, player, event.pos, &block);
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
    let now = sessions.now;
    let frenzy = sessions.players.get(&breaker).is_some_and(|s| match pending.skill {
        Skill::Mining => s.has_buff(Ability::SuperBreaker, now),
        Skill::Excavation => s.has_buff(Ability::GigaDrill, now),
        _ => false,
    });
    let chance = perks::double_drop_chance(sessions.level(breaker, pending.skill));
    let copies = if frenzy { 2 } else { usize::from(sessions.rng.chance(chance)) };
    let base: Vec<_> = event.drops.clone();
    for _ in 0..copies {
        event.drops.extend(base.iter().cloned());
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
        // Bosses are scored as bosses, not as the mob they're built on.
        let target = if super::delves::is_boss(event.entity as u32) { "rpg:boss".to_owned() } else { event.kind.to_owned() };
        sessions.combat.push(CombatEvent::Dealt { player, damage_type: event.source.damage_type.to_owned(), target, damage });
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
    let imbued = std::mem::take(&mut session::lock().imbued);
    for hit in imbued {
        super::gear::imbued_hit(host, hit);
    }
    let arts = std::mem::take(&mut session::lock().art_hits);
    for hit in arts {
        super::gear::art_hit(host, hit);
    }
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

/// Grants XP to an online player in a game mode that earns it.
fn grant_if_earning(host: &mut dyn ServerHost, uuid: u128, skill: Skill, xp: u64) {
    if can_earn(host, uuid) {
        session::lock().grant_xp(uuid, skill, xp);
    }
}

/// A catch on the line: Fishing XP for each item caught.
pub fn on_item_fished(host: &mut dyn ServerHost, event: &mut mod_api::ItemFishedEvent<'_>) -> Flow {
    let mut xp: u64 = event.drops.iter().map(|stack| sources::fishing_xp(&stack.item().id(host))).sum();
    // Angler's Fortune: catches teach twice as much.
    let fortune = {
        let sessions = session::lock();
        sessions.players.get(&event.player).is_some_and(|s| s.has_buff(crate::rpg::abilities::Ability::AnglersFortune, sessions.now))
    };
    if fortune {
        xp *= 2;
    }
    grant_if_earning(host, event.player, Skill::Fishing, xp);
    Flow::Continue
}

/// Taking smelted items out of a furnace: Smithing XP.
pub fn on_furnace_extract(host: &mut dyn ServerHost, event: &mut mod_api::FurnaceExtractEvent<'_>) {
    let xp = sources::smelting_xp(event.item, event.count);
    grant_if_earning(host, event.player, Skill::Smithing, xp);
}

/// Taking a brewed potion out of a stand: Alchemy XP.
pub fn on_brewed_potion(host: &mut dyn ServerHost, event: &mut mod_api::PlayerBrewedPotionEvent<'_>) {
    grant_if_earning(host, event.player, Skill::Alchemy, sources::BREW_XP);
}

/// An animal was tamed: Taming XP for its new owner.
pub fn on_entity_tame(host: &mut dyn ServerHost, event: &mut mod_api::EntityTameEvent<'_>) {
    if let Some(owner) = event.owner {
        grant_if_earning(host, owner, Skill::Taming, sources::taming_xp(event.kind));
    }
}

/// Skilled gatherers break their blocks faster. Runs on both sides with the same profile (the
/// client's is synced), so the client's prediction matches the server.
pub fn on_break_speed(host: mod_api::HostSide<'_>, event: &mut mod_api::PlayerBreakSpeedEvent) -> Flow {
    let (state, level_of): (Option<String>, Box<dyn Fn(Skill) -> Option<u32>>) = match host {
        mod_api::HostSide::Server(host) => {
            let uuid = session::lock().by_entity.get(&event.player).copied();
            let state = uuid
                .and_then(|u| host.player(u))
                .and_then(|p| p.level(host))
                .and_then(|l| l.block_state(host, event.pos))
                .and_then(|st| host.block_state_string(st));
            let levels = uuid.and_then(|u| session::lock().players.get(&u).map(|s| s.profile.skills.clone()));
            (state, Box::new(move |skill| levels.as_ref().map(|l| l.level(skill))))
        }
        mod_api::HostSide::Client(host) => {
            let local = host.local_player();
            let state = local.and_then(|p| p.level(host)).and_then(|l| l.block_state(host, event.pos)).and_then(|st| host.block_state_string(st));
            let me = local.map(|p| p.entity().id());
            let levels = (me == Some(event.player)).then(|| super::client::state::lock().profile.as_ref().map(|p| p.skills.clone())).flatten();
            (state, Box::new(move |skill| levels.as_ref().map(|l| l.level(skill))))
        }
    };
    let Some(state) = state else { return Flow::Continue };
    let Some(xp) = sources::block_xp(ParsedState::parse(&state).block) else { return Flow::Continue };
    if !matches!(xp.skill, Skill::Mining | Skill::Woodcutting | Skill::Excavation) {
        return Flow::Continue;
    }
    if let Some(level) = level_of(xp.skill) {
        event.new_speed *= crate::rpg::skills::perks::break_speed_multiplier(level);
    }
    Flow::Continue
}
