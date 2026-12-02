//! The main story in the game: starting it for each player, keeping their story step in the
//! quest log, raising the story's named foes (with a boss bar and the delve bosses' moves) when
//! someone on that step comes near, crediting their fall, and moving each player on with
//! narration, rewards and the crown shards. The tale itself is composed in `rpg::story`.
use super::attachments::{BOSS, StoredBoss};
use super::log::rpg_warn;
use super::registry;
use super::session::{self, Notice};
use super::text::{self, GOLD, GREY, WHITE};
use super::worldgen::realm_for;
use crate::rpg::boss::{self, Boss, Move};
use crate::rpg::quest::Objective;
use crate::rpg::story::{Foe, Saga, Tier};
use crate::rpg::util::rng::Rng;
use crate::rpg::world::plan::dist;
use mod_api::{ActiveEffect, BossBarColor, Compound, Holder, LevelRef, LivingDeathEvent, ParticleOptions, PlayerRef, ServerHost, SoundSource, Tag};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const OVERWORLD: &str = "minecraft:overworld";
/// Story foes carry this plus their step in the `BOSS` attachment (delves use poi ids, far below).
const TAG: u16 = 0xC000;
/// Players this close fight a foe (see its bar, are its moves' targets).
const ARENA: f64 = 30.0;
/// Players this close to a foe's fall share in it.
const SHARE: f64 = 64.0;
/// A foe left alone this many seconds goes back into the dark (to rise again later).
const LONELY: u32 = 60;
/// Narration's colour.
const TOLD: u32 = 0xCFC4E8;
/// Story foes' names and bars.
const FOE: u32 = 0xB48CFF;

struct Active {
    foe: Foe,
    step: usize,
    entity: u32,
    escorts: Vec<u32>,
    bar: String,
    next_move: u64,
    enraged: bool,
    rallied: u8,
    alone: u32,
}

#[derive(Default)]
struct State {
    seed: i64,
    active: Vec<Active>,
    rng: Option<Rng>,
    /// When each player was first seen this session (the story starts a little after).
    seen: HashMap<u128, u64>,
    /// When each player was last told a vault is sealed.
    hinted: HashMap<u128, u64>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(State::default))
}

pub fn on_server_stopped() {
    *STATE.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

fn overworld(host: &dyn ServerHost) -> Option<LevelRef> {
    host.players().server_players().into_iter().filter_map(|p| p.level(host)).find(|l| l.dimension().id(host).as_deref() == Some(OVERWORLD))
}

fn realm_of(host: &dyn ServerHost, player: PlayerRef) -> Option<Arc<super::worldgen::Realm>> {
    player.level(host).and_then(|l| l.seed(host)).and_then(realm_for)
}

fn tell_all(host: &mut dyn ServerHost, player: PlayerRef, lines: &[String]) {
    for l in lines {
        let _ = player.tell(host, text::colored(l.clone(), TOLD));
    }
}

/// Every second (from the server tick).
pub fn on_tick(host: &mut dyn ServerHost) {
    let ticks = session::lock().ticks;
    if ticks % 20 != 11 {
        return;
    }
    let Some(level) = overworld(host) else { return };
    let Some(seed) = level.seed(host) else { return };
    if with(|s| s.seed != seed) {
        with(|s| *s = State { seed, rng: Some(Rng::new(seed as u64 ^ 0x5A6A)), ..State::default() });
    }
    let Some(realm) = realm_for(seed) else { return };
    let Some(saga) = realm.saga() else { return };
    let now = level.game_time(host).unwrap_or(0).max(0) as u64;
    let players: Vec<(PlayerRef, [f64; 3])> =
        level.online_players(host).unwrap_or_default().into_iter().filter_map(|p| Some((p, p.entity().position(host)?))).collect();

    for (player, pos) in &players {
        let uuid = player.uuid();
        let first = with(|s| *s.seen.entry(uuid).or_insert(now));
        let (started, finished) = {
            let sessions = session::lock();
            let Some(s) = sessions.players.get(&uuid) else { continue };
            (s.profile.story.started, s.profile.story.finished)
        };
        if finished {
            continue;
        }
        if !started {
            if now >= first + 100 {
                begin(host, *player, saga);
            }
            continue;
        }
        keep_in_log(*player, saga);
        finish_if_done(host, *player);
        // What the current step wants nearby.
        let current = {
            let sessions = session::lock();
            sessions.players.get(&uuid).and_then(|s| s.profile.quests.story().map(|(_, a)| a.clone()))
        };
        let Some(a) = current else { continue };
        let step = a.quest.story.unwrap_or(0) as usize;
        match &a.quest.objective {
            Objective::Slay { key, .. } if a.progress == 0 => {
                if let Some((i, foe)) = saga.foe(key)
                    && i == step
                {
                    wake(host, level, *player, *pos, foe, step, now, &players);
                }
            }
            Objective::Meet { to, .. } => glow(host, *to),
            Objective::Gather { .. } => glow(host, a.quest.id.giver),
            _ => {}
        }
    }
    fight(host, level, now, &players);
}

/// Starts the story for a player: the first step, the prologue's heading and its opening words.
fn begin(host: &mut dyn ServerHost, player: PlayerRef, saga: &Saga) {
    let Some(q) = saga.quest(0) else { return };
    let heading = saga.chapter_of(0).map(|c| c.heading()).unwrap_or_default();
    {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { return };
        s.profile.story = crate::rpg::story::StoryProgress { started: true, step: 0, chapter: heading.clone(), ..Default::default() };
        s.profile.quests.accept_story(q.clone());
        s.dirty = true;
    }
    announce(host, player, &heading);
    tell_all(host, player, &saga.steps[0].begin);
    new_step(host, player, &q);
}

fn announce(host: &mut dyn ServerHost, player: PlayerRef, heading: &str) {
    let _ = player.tell(host, text::line([text::bold(format!("{} ", crate::rpg::story::TITLE), FOE), text::bold(format!("— {heading}"), GOLD)]));
    let _ = player.play_sound(host, "minecraft:event.raid.horn", SoundSource::Players, 0.5, 1.3);
}

fn new_step(host: &mut dyn ServerHost, player: PlayerRef, q: &crate::rpg::quest::Quest) {
    let line = text::line([text::bold("Story: ", FOE), text::bold(format!("{} ", q.title), WHITE), text::colored(format!("— {}.", q.objective.describe()), GREY)]);
    let _ = player.tell(host, line);
    let _ = player.play_sound(host, "minecraft:item.book.page_turn", SoundSource::Players, 1.0, 0.8);
}

/// Makes sure the player's log holds their current step, as the saga tells it now (a story
/// changed by an update, or a log that lost it, gets it back).
fn keep_in_log(player: PlayerRef, saga: &Saga) {
    let mut sessions = session::lock();
    let Some(s) = sessions.players.get_mut(&player.uuid()) else { return };
    let step = s.profile.story.step as usize;
    if step >= saga.steps.len() {
        s.profile.story.finished = true;
        s.profile.quests.active.retain(|a| a.quest.story.is_none());
        s.dirty = true;
        return;
    }
    let Some(want) = saga.quest(step) else { return };
    let ok = s.profile.quests.story().is_some_and(|(_, a)| a.quest.story == want.story && a.quest.objective == want.objective && a.quest.title == want.title);
    if !ok {
        s.profile.quests.accept_story(want);
        s.dirty = true;
    }
}

/// A step that ends itself (a fight won, a place reached) is handed in at once.
fn finish_if_done(host: &mut dyn ServerHost, player: PlayerRef) {
    let carried = super::quests::counts(host, player);
    let have = |id: &str| carried.get(id).copied().unwrap_or(0);
    let ready = {
        let sessions = session::lock();
        sessions.players.get(&player.uuid()).and_then(|s| s.profile.quests.story()).filter(|(_, a)| a.quest.finishes_itself() && a.done(&have)).map(|(i, _)| i)
    };
    if let Some(i) = ready {
        // How it ended is told before the reward.
        let step = session::lock().players.get(&player.uuid()).map(|s| s.profile.story.step as usize);
        if let (Some(step), Some(realm)) = (step, realm_of(host, player))
            && let Some(s) = realm.saga().and_then(|saga| saga.steps.get(step))
        {
            tell_all(host, player, &s.end);
        }
        super::quests::complete(host, player, i);
    }
}

/// A story step was handed in (its reward already paid): what it wins, and the next step.
pub fn advanced(host: &mut dyn ServerHost, player: PlayerRef, step: u16) {
    let Some(realm) = realm_of(host, player) else { return };
    let Some(saga) = realm.saga() else { return };
    let i = step as usize;
    let Some(s) = saga.steps.get(i) else { return };
    if let Some(g) = s.gear
        && let Some(name) = super::gear::give_random(host, player, Some(g.rarity), g.level, None)
    {
        let _ = player.tell(host, text::line([text::colored("You receive ", GREY), text::bold(name, g.rarity.color()), text::colored(".", GREY)]));
    }
    if let Some(k) = &s.shard {
        if let Some(stack) = shard_stack(host, k, &saga.lore.emperor) {
            let _ = player.give_stack(host, stack);
        }
        if let Some(kid) = realm.plan.kingdoms.iter().find(|x| &x.name == k).map(|x| x.id) {
            super::factions::record(host, player, kid, crate::rpg::faction::Deed::Boss);
        }
        let _ = player.play_sound(host, "minecraft:block.beacon.activate", SoundSource::Players, 0.8, 0.6);
    }
    if s.foe.as_ref().is_some_and(|f| f.tier == Tier::King) {
        let name = player.name(host).unwrap_or_else(|| "Someone".into());
        let line = text::line([text::bold(format!("{name} "), GOLD), text::bold("has broken the Hollow Crown!", FOE)]);
        for p in host.players().server_players() {
            let _ = p.tell(host, line.clone());
            let _ = p.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 1.0, 0.7);
        }
    }
    let next = i + 1;
    let (old_heading, new_heading) = (saga.chapter_of(i).map(|c| c.heading()), saga.chapter_of(next).map(|c| c.heading()));
    let q = saga.quest(next);
    {
        let mut sessions = session::lock();
        let Some(ses) = sessions.players.get_mut(&player.uuid()) else { return };
        ses.dirty = true;
        let story = &mut ses.profile.story;
        if story.step as usize != i {
            // Handed in twice (or out of turn): nothing more to give.
            return;
        }
        story.step = next as u16;
        if let Some(k) = &s.shard
            && !story.shards.contains(k)
        {
            story.shards.push(k.clone());
        }
        match &q {
            Some(q) => {
                if let Some(h) = &new_heading {
                    story.chapter = h.clone();
                }
                ses.profile.quests.accept_story(q.clone());
            }
            None => story.finished = true,
        }
    }
    match q {
        Some(q) => {
            if new_heading != old_heading
                && let Some(h) = &new_heading
            {
                announce(host, player, h);
            }
            tell_all(host, player, &saga.steps[next].begin);
            new_step(host, player, &q);
        }
        None => {
            // Every kingdom honours the Crownbreaker.
            let ids: Vec<u16> = realm.plan.kingdoms.iter().map(|k| k.id).collect();
            for k in ids {
                for _ in 0..4 {
                    super::factions::record(host, player, k, crate::rpg::faction::Deed::Boss);
                }
            }
            let _ = player.tell(host, text::line([text::bold("The Hollow Crown is broken. ", FOE), text::colored("Your tale is told, Crownbreaker; the realm is yours to wander.", GOLD)]));
            let _ = player.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 1.0, 1.0);
        }
    }
}

/// A shard of the crown, named for its kingdom.
fn shard_stack(host: &dyn ServerHost, kingdom: &str, emperor: &str) -> Option<mod_api::item::item_stack::ItemStack> {
    let key = registry::item(registry::CROWN_SHARD)?;
    let mut stack = mod_api::item::item_stack::ItemStack::new(key, 1)?;
    let name = text::bold(format!("Shard of {kingdom}"), FOE);
    let lore = [
        text::colored("A sliver of the Hollow Crown, cold as deep winter.", GREY),
        text::colored(format!("It hums with {emperor}'s sleep."), GREY),
    ];
    let _ = stack.set_display(host, Some(&name), &lore);
    Some(stack)
}

/// The person a step sends you to glows while you're looking for them.
fn glow(host: &mut dyn ServerHost, npc: crate::rpg::npc::NpcId) {
    let (Some(entity), Some(fx)) = (super::npc::entity_of(npc), registry::effects()) else { return };
    if let Some(l) = host.entity(entity).and_then(|e| host.living(e)) {
        l.add_effect(host, &ActiveEffect::new(fx.glowing, 40, 0, true, false, false));
    }
}

/// A player on a fight's step came near: raise the foe (once its delve's lord is down).
#[allow(clippy::too_many_arguments)]
fn wake(host: &mut dyn ServerHost, level: LevelRef, player: PlayerRef, pos: [f64; 3], foe: &Foe, step: usize, now: u64, players: &[(PlayerRef, [f64; 3])]) {
    if with(|s| s.active.iter().any(|a| a.foe.key == foe.key)) {
        return;
    }
    let flat = ((pos[0] - foe.at[0] as f64).powi(2) + (pos[2] - foe.at[1] as f64).powi(2)).sqrt();
    if flat > foe.wake || foe.y.is_some_and(|y| (pos[1] - y as f64).abs() > 8.0) {
        return;
    }
    if let Some(poi) = foe.delve
        && !super::delves::is_cleared(host, poi)
    {
        // The vault opens only for one who has felled its lord.
        let hint = with(|s| {
            let last = s.hinted.get(&player.uuid()).copied().unwrap_or(0);
            let due = now >= last + 400;
            if due {
                s.hinted.insert(player.uuid(), now);
            }
            due
        });
        if hint {
            let _ = player.action_bar(host, text::colored("The vault is sealed. Its lord must fall before it opens.", TOLD));
        }
        return;
    }
    // Where it stands: its known floor, else solid ground near its spot at the player's height.
    let at = match foe.y {
        Some(y) => Some([foe.at[0], y, foe.at[1]]),
        None => ground_near(host, level, foe.at, pos[1].floor() as i32).or_else(|| ground_near(host, level, [pos[0] as i32 + 2, pos[2] as i32 + 2], pos[1].floor() as i32)),
    };
    let Some(at) = at else { return };
    let party = players.iter().filter(|(_, p)| ((p[0] - at[0] as f64).powi(2) + (p[2] - at[2] as f64).powi(2)).sqrt() < ARENA + 10.0).count().max(1);
    // One that lingered from an earlier visit (or before a restart) is taken back first.
    if let Some(old) = find_existing(host, level, at, step) {
        if let Some(e) = host.entity(old) {
            e.discard(host);
        }
    }
    let Some(entity) = spawn(host, foe, step, at, party) else { return };
    let mut escorts = Vec::new();
    for (n, kind) in foe.escorts.iter().enumerate() {
        let a = n as f64 / foe.escorts.len().max(1) as f64 * std::f64::consts::TAU;
        let p = [at[0] as f64 + 0.5 + a.cos() * 3.0, at[1] as f64, at[2] as f64 + 0.5 + a.sin() * 3.0];
        if let Some(e) = host.summon(OVERWORLD, kind, p, Compound::default()) {
            escorts.push(e);
        }
    }
    let bar = format!("rpg:story_{step}");
    open_bar(host, &bar, foe);
    let c = [at[0] as f64 + 0.5, at[1] as f64 + 1.0, at[2] as f64 + 0.5];
    if let Some(px) = registry::particles() {
        level.send_particles(host, &ParticleOptions::simple(px.soul), None, c, [1.5, 1.0, 1.5], 0.05, 60);
        level.send_particles(host, &ParticleOptions::simple(px.large_smoke), None, c, [1.0, 1.0, 1.0], 0.02, 30);
    }
    let sound = if foe.tier == Tier::King { "minecraft:entity.wither.spawn" } else { "minecraft:entity.evoker.prepare_summon" };
    level.play_sound(host, sound, c, SoundSource::Hostile, 1.0, 0.8);
    for (p, pp) in players {
        if ((pp[0] - c[0]).powi(2) + (pp[2] - c[2]).powi(2)).sqrt() < ARENA + 20.0 {
            let _ = p.tell(host, text::colored(foe.taunt.clone(), TOLD));
        }
    }
    with(|s| s.active.push(Active { foe: foe.clone(), step, entity, escorts, bar, next_move: now + 80, enraged: false, rallied: 0, alone: 0 }));
}

/// The highest spot near `y` at a column where a mob fits (two clear blocks on a solid one).
fn ground_near(host: &dyn ServerHost, level: LevelRef, at: [i32; 2], y: i32) -> Option<[i32; 3]> {
    let state = |p: [i32; 3]| level.block_state(host, p).and_then(|s| host.block_state_string(s)).unwrap_or_default();
    let clear = |s: &str| s == "minecraft:air" || s.contains("grass") || s.contains("carpet") || s.contains("snow[") || s == "minecraft:cobweb";
    let solid = |s: &str| !clear(s) && !s.contains("water") && !s.contains("lava") && !s.contains("fire") && !s.is_empty();
    for dy in (-12..=6).rev() {
        let p = [at[0], y + dy, at[1]];
        if clear(&state(p)) && clear(&state([p[0], p[1] + 1, p[2]])) && solid(&state([p[0], p[1] - 1, p[2]])) {
            return Some(p);
        }
    }
    None
}

fn find_existing(host: &mut dyn ServerHost, level: LevelRef, at: [i32; 3], step: usize) -> Option<u32> {
    let [x, y, z] = at.map(|v| v as f64);
    let found = level.entities_in(host, [x - 24.0, y - 12.0, z - 24.0], [x + 24.0, y + 12.0, z + 24.0]).unwrap_or_default();
    let tag = TAG + step as u16;
    found.into_iter().map(|e| e.id()).find(|id| matches!(BOSS.get_existing(host, Holder::Entity(*id)), Ok(Some(StoredBoss(Some(p)))) if p == tag))
}

fn spawn(host: &mut dyn ServerHost, foe: &Foe, step: usize, at: [i32; 3], party: usize) -> Option<u32> {
    // The great foes grow with the party that comes for them; champions only a little.
    let per = if foe.tier == Tier::Champion { 0.35 } else { 0.6 };
    let health = foe.health * (1.0 + per * party.saturating_sub(1) as f64);
    let pos = [at[0] as f64 + 0.5, at[1] as f64, at[2] as f64 + 0.5];
    let nbt: Compound = [("PersistenceRequired".into(), Tag::Byte(1))].into();
    let entity = host.summon(OVERWORLD, foe.kind, pos, nbt)?;
    let _ = BOSS.set(host, Holder::Entity(entity), StoredBoss(Some(TAG + step as u16)));
    let e = host.entity(entity)?;
    let _ = e.set_custom_name(host, Some(text::bold(foe.name.clone(), FOE)));
    if let Some(l) = host.living(e) {
        l.set_attribute_base(host, "minecraft:max_health", health);
        l.set_attribute_base(host, "minecraft:attack_damage", foe.attack);
        l.set_attribute_base(host, "minecraft:armor", foe.armor);
        l.set_attribute_base(host, "minecraft:knockback_resistance", if foe.tier == Tier::King { 0.9 } else { 0.5 });
        l.set_attribute_base(host, "minecraft:follow_range", 40.0);
        l.set_attribute_base(host, "minecraft:scale", foe.scale);
        l.set_health(host, health as f32);
    } else {
        rpg_warn!("story foe {} isn't a living thing", foe.kind);
    }
    Some(entity)
}

fn open_bar(host: &mut dyn ServerHost, id: &str, foe: &Foe) {
    let title = text::line([text::bold(foe.name.clone(), FOE), text::colored(format!("  Level {}", foe.level), GREY)]);
    let bar = match host.boss_bar(id) {
        Some(bar) => {
            let _ = bar.set_name(host, title);
            Some(bar)
        }
        None => host.create_boss_bar(id, title).ok().flatten(),
    };
    if let Some(bar) = bar {
        bar.set_max(host, 100);
        bar.set_value(host, 100);
        bar.set_color(host, if foe.tier == Tier::King { BossBarColor::Red } else { BossBarColor::Purple });
        bar.set_visible(host, true);
    }
}

fn close_bar(host: &mut dyn ServerHost, id: &str) {
    if let Some(bar) = host.boss_bar(id) {
        bar.remove(host);
    }
}

/// The delve bosses' moves, for a story foe.
fn as_boss(foe: &Foe) -> Boss {
    Boss {
        poi: u16::MAX,
        theme: foe.theme,
        name: foe.name.clone(),
        level: foe.level,
        kind: foe.kind,
        max_health: foe.health,
        attack: foe.attack,
        armor: foe.armor,
        // The king rallies his guard as a Great Delve's lord does.
        great: foe.tier == Tier::King,
    }
}

/// Runs the fights under way.
fn fight(host: &mut dyn ServerHost, level: LevelRef, now: u64, players: &[(PlayerRef, [f64; 3])]) {
    // A foe no one is on the step for any more (they moved on, or left) goes back into the dark.
    let wanted: Vec<usize> = {
        let sessions = session::lock();
        players
            .iter()
            .filter_map(|(p, _)| sessions.players.get(&p.uuid()))
            .filter(|s| s.profile.story.started && !s.profile.story.finished)
            .map(|s| s.profile.story.step as usize)
            .collect()
    };
    let stale: Vec<String> = with(|s| s.active.iter().filter(|a| !wanted.contains(&a.step)).map(|a| a.foe.key.clone()).collect());
    for key in stale {
        dismiss(host, &key);
    }
    let keys: Vec<String> = with(|s| s.active.iter().map(|a| a.foe.key.clone()).collect());
    for key in keys {
        let Some((entity, bar, next_move, enraged, rallied, foe)) =
            with(|s| s.active.iter().find(|a| a.foe.key == key).map(|a| (a.entity, a.bar.clone(), a.next_move, a.enraged, a.rallied, a.foe.clone())))
        else {
            continue;
        };
        let body = host.entity(entity);
        let alive = body.and_then(|e| host.living(e)).and_then(|l| Some((l.health(host)?, l.max_health(host)?)));
        let at = body.and_then(|e| e.position(host));
        let (Some((health, max)), Some(at)) = (alive, at) else {
            // Dead (the death hook credited it) or gone: take the bar down.
            close_bar(host, &bar);
            with(|s| s.active.retain(|a| a.foe.key != key));
            continue;
        };
        let fighters: Vec<PlayerRef> = players
            .iter()
            .filter(|(_, p)| ((p[0] - at[0]).powi(2) + (p[2] - at[2]).powi(2)).sqrt() < ARENA && (p[1] - at[1]).abs() < 14.0)
            .map(|(p, _)| *p)
            .collect();
        if fighters.is_empty() {
            let gone = with(|s| {
                let a = s.active.iter_mut().find(|a| a.foe.key == key)?;
                a.alone += 1;
                Some(a.alone >= LONELY)
            });
            if gone == Some(true) {
                dismiss(host, &key);
            } else if let Some(b) = host.boss_bar(&bar) {
                for p in b.players(host).unwrap_or_default() {
                    b.remove_player(host, p);
                }
            }
            continue;
        }
        with(|s| {
            if let Some(a) = s.active.iter_mut().find(|a| a.foe.key == key) {
                a.alone = 0;
            }
        });
        if let Some(b) = host.boss_bar(&bar) {
            b.set_value(host, ((health / max.max(1.0)) * 100.0).round() as i32);
            let shown = b.players(host).unwrap_or_default();
            for p in &fighters {
                if !shown.iter().any(|s| s.uuid() == p.uuid()) {
                    b.add_player(host, *p);
                }
            }
        }
        let frac = (health / max.max(1.0)) as f64;
        // The Herald won't die the first time: below its mark it's gone in a swirl of ash.
        if foe.flee_at.is_some_and(|f| frac < f) {
            if let Some(px) = registry::particles() {
                level.send_particles(host, &ParticleOptions::simple(px.large_smoke), None, [at[0], at[1] + 1.0, at[2]], [1.0, 1.5, 1.0], 0.05, 80);
                level.send_particles(host, &ParticleOptions::simple(px.soul), None, [at[0], at[1] + 1.0, at[2]], [1.0, 1.5, 1.0], 0.05, 40);
            }
            level.play_sound(host, "minecraft:entity.illusioner.mirror_move", at, SoundSource::Hostile, 1.2, 0.7);
            credit(host, &key, at);
            dismiss(host, &key);
            continue;
        }
        let b = as_boss(&foe);
        if boss::rallies(b.great, frac, rallied) {
            super::delves::perform(host, level, entity, &b, Move::Rally, &fighters);
            with(|s| {
                if let Some(a) = s.active.iter_mut().find(|a| a.foe.key == key) {
                    a.rallied += 1;
                }
            });
            continue;
        }
        if now >= next_move {
            let mv = with(|s| s.rng.as_mut().map(|r| boss::choose(b.theme, frac, enraged, r))).unwrap_or(Move::Shockwave);
            super::delves::perform(host, level, entity, &b, mv, &fighters);
            let cd = boss::cooldown(frac) + if foe.tier == Tier::Champion { 60 } else { 0 };
            with(|s| {
                if let Some(a) = s.active.iter_mut().find(|a| a.foe.key == key) {
                    a.next_move = now + cd;
                    a.enraged |= mv == Move::Enrage;
                }
            });
        }
    }
}

/// Sends a foe (and what came with it) back into the dark.
fn dismiss(host: &mut dyn ServerHost, key: &str) {
    let gone = with(|s| {
        let i = s.active.iter().position(|a| a.foe.key == key)?;
        Some(s.active.remove(i))
    });
    let Some(a) = gone else { return };
    close_bar(host, &a.bar);
    for e in std::iter::once(a.entity).chain(a.escorts.iter().copied()) {
        if let Some(en) = host.entity(e) {
            en.discard(host);
        }
    }
}

/// Everyone near a foe's fall who was hunting it gets the credit.
fn credit(host: &mut dyn ServerHost, key: &str, at: [f64; 3]) {
    for player in host.players().server_players() {
        let Some(p) = player.entity().position(host) else { continue };
        if ((p[0] - at[0]).powi(2) + (p[2] - at[2]).powi(2)).sqrt() > SHARE {
            continue;
        }
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { continue };
        let advances = s.profile.quests.on_slain(key);
        if !advances.is_empty() {
            s.dirty = true;
            s.notices.extend(advances.into_iter().map(Notice::Quest));
        }
    }
}

/// A creature died: a story foe's fall counts for those hunting it.
pub fn on_death(host: &mut dyn ServerHost, event: &LivingDeathEvent<'_>) {
    let found = with(|s| s.active.iter().find(|a| a.entity == event.entity).map(|a| a.foe.key.clone()));
    let Some(key) = found else { return };
    let at = host.entity(event.entity).and_then(|e| e.position(host)).unwrap_or([0.0; 3]);
    credit(host, &key, at);
    let gone = with(|s| {
        let i = s.active.iter().position(|a| a.foe.key == key)?;
        Some(s.active.remove(i))
    });
    if let Some(a) = gone {
        close_bar(host, &a.bar);
    }
}

/// A shrine's trial was won.
pub fn on_trial_won(player: u128, poi: u16) {
    let mut sessions = session::lock();
    let Some(s) = sessions.players.get_mut(&player) else { return };
    let advances = s.profile.quests.on_trial(poi);
    if !advances.is_empty() {
        s.dirty = true;
        s.notices.extend(advances.into_iter().map(Notice::Quest));
    }
}

// ---- commands ----

/// `/rpg story`: where you are in the tale.
pub fn report(host: &mut dyn ServerHost, player: PlayerRef) -> Vec<mod_api::Text> {
    let Some(realm) = realm_of(host, player) else { return vec![text::colored("The realm isn't planned yet.", GREY)] };
    let Some(saga) = realm.saga() else { return vec![text::colored("This world has no story to tell.", GREY)] };
    let story = session::lock().players.get(&player.uuid()).map(|s| s.profile.story.clone()).unwrap_or_default();
    let mut out = vec![text::bold(crate::rpg::story::TITLE, FOE)];
    if story.finished {
        out.push(text::colored("You broke the Hollow Crown. The tale is told.", GOLD));
        return out;
    }
    if !story.started {
        out.push(text::colored("Your tale hasn't begun yet.", GREY));
        return out;
    }
    let i = story.step as usize;
    out.push(text::colored(format!("{} (step {} of {})", story.chapter, i + 1, saga.steps.len()), GOLD));
    if let Some(q) = saga.quest(i) {
        out.push(text::line([text::bold(format!("{}: ", q.title), WHITE), text::colored(q.text.clone(), GREY)]));
        // Who you're looking for, and where they are just now (people go about their day).
        let who = match &q.objective {
            Objective::Meet { to, to_name, .. } => Some((*to, to_name.clone())),
            Objective::Gather { .. } => Some((q.id.giver, q.giver_name.clone())),
            _ => None,
        };
        if let Some((id, name)) = who {
            let at = super::npc::entity_of(id).and_then(|e| host.entity(e)).and_then(|e| e.position(host));
            let me = player.entity().position(host);
            if let (Some(a), Some(m)) = (at, me) {
                let (from, to) = ([m[0] as i32, m[2] as i32], [a[0] as i32, a[2] as i32]);
                out.push(text::colored(
                    format!("{name} is about {:.0} blocks {} of you (they glow while you seek them).", dist(from, to), crate::rpg::npc::dialogue::compass(from, to)),
                    TOLD,
                ));
            }
        }
    }
    let shards = if story.shards.is_empty() { "none yet".to_string() } else { story.shards.join(", ") };
    out.push(text::colored(format!("Crown shards ({} of {}): {shards}", story.shards.len(), saga.lore.shards), GREY));
    out
}

/// `/rpg story skip|goto <n>|reset|tp` (op): for testing the tale.
pub fn admin(host: &mut dyn ServerHost, player: PlayerRef, what: &str, n: Option<i64>) -> Vec<mod_api::Text> {
    let Some(realm) = realm_of(host, player) else { return Vec::new() };
    let Some(saga) = realm.saga() else { return Vec::new() };
    let say = |s: String| vec![text::colored(s, GREY)];
    match what {
        "skip" => {
            let step = session::lock().players.get(&player.uuid()).map(|s| s.profile.story.step).unwrap_or(0);
            {
                let mut sessions = session::lock();
                if let Some(s) = sessions.players.get_mut(&player.uuid()) {
                    s.profile.quests.active.retain(|a| a.quest.story.is_none());
                    s.dirty = true;
                }
            }
            advanced(host, player, step);
            say(format!("Skipped step {}.", step + 1))
        }
        "goto" | "reset" => {
            let step = if what == "reset" { 0 } else { n.unwrap_or(1).max(1) as usize - 1 };
            let Some(q) = saga.quest(step) else { return say(format!("The story has {} steps.", saga.steps.len())) };
            let heading = saga.chapter_of(step).map(|c| c.heading()).unwrap_or_default();
            let shards: Vec<String> = saga.steps[..step].iter().filter_map(|s| s.shard.clone()).collect();
            {
                let mut sessions = session::lock();
                if let Some(s) = sessions.players.get_mut(&player.uuid()) {
                    s.profile.story = crate::rpg::story::StoryProgress { started: true, step: step as u16, finished: false, chapter: heading.clone(), shards };
                    s.profile.quests.accept_story(q.clone());
                    s.dirty = true;
                }
            }
            announce(host, player, &heading);
            tell_all(host, player, &saga.steps[step].begin);
            new_step(host, player, &q);
            say(format!("Now at step {} of {}.", step + 1, saga.steps.len()))
        }
        "tp" => {
            let step = session::lock().players.get(&player.uuid()).map(|s| s.profile.story.step).unwrap_or(0) as usize;
            let Some(q) = saga.quest(step) else { return Vec::new() };
            let p = q.waypoint(false).pos;
            let y = host.surface_heights(OVERWORLD, &[(p[0], p[1])], mod_api::Heightmap::MotionBlockingNoLeaves).ok().and_then(|v| v.first().copied().flatten()).unwrap_or(100);
            let _ = player.entity().teleport_to(host, [p[0] as f64 + 0.5, y as f64 + 1.0, p[1] as f64 + 0.5], None);
            say(format!("To {} ({}, {}).", q.waypoint(false).name, p[0], p[1]))
        }
        _ => say("Use skip, goto <step>, reset or tp.".into()),
    }
}
