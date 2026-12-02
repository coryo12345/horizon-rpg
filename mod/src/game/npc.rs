//! NPCs in the world: the `rpg:npc` entity (a wandering trader's body and goals, plus ours),
//! the population director that moves residents into the buildings players come near, their
//! daily routines, and conversations.
//!
//! Who an NPC is lives in the core (`rpg::npc`); the entity carries only its `NpcId` (the `NPC`
//! attachment). Goals can't read attachments, so the server keeps a table of live NPCs and
//! their current destinations ("brains") that the routine goal reads.
use super::attachments::{NPC, POPULATION, Population, StoredNpc};
use super::log::rpg_warn;
use super::net;
use super::quests;
use super::session;
use super::shops;
use super::text;
use super::worldgen::{Realm, realm_for};
use crate::rpg::npc::dialogue::{self, Choice, Effect, Reply, Scene};
use crate::rpg::npc::{self as core, NpcId, Profession, music, schedule};
use crate::rpg::world::plan::dist;
use mod_api::{
    BlockUpdateFlags, MobRef, Compound, EffectApplicable, EntityInteractSpecificEvent, EntityJoinLevelEvent, EntityPart, Flow, Goal, GoalContext,
    GoalFlags, GoalRegistrar, Heightmap, Holder, LevelRef, LivingDeathEvent, MobEffectApplicableEvent, PlayerRef,
    Registrar, ServerHost, Tag,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub const KIND: &str = "rpg:npc";
const OVERWORLD: &str = "minecraft:overworld";
/// Residents move in when a player comes this close to their home.
/// At most this many move in per director pass, to spread the cost.
const SPAWNS_PER_PASS: usize = 4;
/// How close a player must stay to keep talking.
const TALK_REACH: f64 = 8.0;

/// A live NPC: who they are and where they're heading (a spot, and how far they may roam).
struct Brain {
    id: NpcId,
    target: Option<([f64; 3], f64)>,
    /// Someone they're talking to: the player's entity, eye position, and the director tick
    /// the conversation lapses at if nothing more is said.
    listener: Option<(u32, [f64; 3], u64)>,
    /// A traveller's road and direction (residents have none).
    travel: Option<(u16, bool)>,
    /// Where they were at the last refresh, and how many refreshes they've barely moved.
    last: Option<([f64; 3], u8)>,
}

/// A conversation holds an NPC this many director ticks (20 game ticks each) after the last word.
const TALK_HOLD: u64 = 30;

#[derive(Default)]
struct World {
    brains: HashMap<u32, Brain>,
    /// `rpg:npc` entities that joined but haven't been identified yet.
    joined: Vec<u32>,
    /// The population for the open world's seed (cached; saved when it changes).
    population: Option<(i64, Population)>,
    /// Residents who died, and the day someone may move back in.
    dead: HashMap<NpcId, u64>,
    /// Entities that died since the last pass.
    deaths: Vec<u32>,
    /// Doors the director opened for NPCs (lower half), to close again.
    open_doors: Vec<[i32; 3]>,
    /// Notes bards are about to play: when (director clock), where, and what.
    notes: Vec<(u64, [f64; 3], music::Note)>,
}

static WORLD: Mutex<Option<World>> = Mutex::new(None);
static TICKS: AtomicU64 = AtomicU64::new(0);

fn world() -> MutexGuard<'static, Option<World>> {
    WORLD.lock().unwrap_or_else(|p| p.into_inner())
}

fn with<R>(f: impl FnOnce(&mut World) -> R) -> R {
    let mut guard = world();
    f(guard.get_or_insert_with(World::default))
}

pub fn register(r: &mut dyn Registrar) {
    r.attach_entity_part(KIND, "rpg:routine", Arc::new(NpcPart));
}

/// Forgets everything when the server stops (another world may open in the same process).
pub fn on_server_stopped() {
    *world() = None;
}

// ---- goals ----

struct NpcPart;

impl EntityPart for NpcPart {
    fn register_goals(&self, goals: &mut GoalRegistrar<'_>) {
        goals.add_goal(1, Listen);
        goals.add_goal(3, Routine { wait: 0 });
    }
}

/// Walks toward the brain's target in steps the pathfinder can manage.
struct Routine {
    wait: u32,
}

/// Stands still and faces whoever they're talking to.
struct Listen;

fn listener(cx: &GoalContext<'_>) -> Option<[f64; 3]> {
    let me = cx.mob().entity();
    let guard = WORLD.lock().ok()?;
    guard.as_ref()?.brains.get(&me.id())?.listener.map(|(_, eye, _)| eye)
}

impl Goal for Listen {
    fn flags(&self) -> GoalFlags {
        GoalFlags::MOVE.union(GoalFlags::LOOK)
    }
    fn can_use(&mut self, cx: &mut GoalContext<'_>) -> bool {
        listener(cx).is_some()
    }
    fn start(&mut self, cx: &mut GoalContext<'_>) {
        cx.stop_navigation();
    }
    fn tick(&mut self, cx: &mut GoalContext<'_>) {
        if let Some(eye) = listener(cx) {
            cx.look_at(eye);
        }
    }
}

fn next_step(cx: &GoalContext<'_>) -> Option<[f64; 3]> {
    let me = cx.mob().entity();
    let (target, roam) = {
        let guard = WORLD.lock().ok()?;
        guard.as_ref()?.brains.get(&me.id())?.target?
    };
    let pos = me.position(cx.host())?;
    let (dx, dz) = (target[0] - pos[0], target[2] - pos[2]);
    let d = (dx * dx + dz * dz).sqrt();
    if d <= roam {
        return None;
    }
    const STEP: f64 = 16.0;
    Some(if d <= STEP { target } else { [pos[0] + dx / d * STEP, pos[1], pos[2] + dz / d * STEP] })
}

impl Goal for Routine {
    fn flags(&self) -> GoalFlags {
        GoalFlags::MOVE
    }
    fn can_use(&mut self, cx: &mut GoalContext<'_>) -> bool {
        next_step(cx).is_some()
    }
    fn start(&mut self, _cx: &mut GoalContext<'_>) {
        self.wait = 0;
    }
    fn tick(&mut self, cx: &mut GoalContext<'_>) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        // Goals tick every other game tick: re-path about every two seconds.
        self.wait = 20;
        if let Some(step) = next_step(cx) {
            cx.move_to(step, 0.6);
        }
    }
    fn stop(&mut self, cx: &mut GoalContext<'_>) {
        cx.stop_navigation();
    }
}

// ---- hooks ----

pub fn on_join(event: &EntityJoinLevelEvent<'_>) {
    if event.kind == KIND {
        with(|w| w.joined.push(event.entity));
    }
}

pub fn on_death(host: &mut dyn ServerHost, event: &LivingDeathEvent<'_>) {
    if event.kind != KIND {
        return;
    }
    with(|w| w.deaths.push(event.entity));
    // A player who kills one of a kingdom's people is not forgiven quickly.
    let killer = (event.source.causing > 0).then(|| session::lock().by_entity.get(&(event.source.causing as u32)).copied()).flatten();
    let id = with(|w| w.brains.get(&event.entity).map(|b| b.id));
    if let (Some(uuid), Some(id)) = (killer, id)
        && let Some(player) = host.player(uuid)
    {
        let kingdom = if id.is_traveller() {
            current_realm(host).and_then(|r| core::traveller(&r.plan, id)).as_ref().and_then(super::factions::kingdom_of)
        } else {
            super::factions::kingdom_of_settlement(host, player, id.settlement)
        };
        if let Some(k) = kingdom {
            super::factions::record(host, player, k, crate::rpg::faction::Deed::Murder);
        }
    }
}

/// NPCs don't drink themselves invisible at night (the trader's habit).
pub fn effect_applicable(host: &mut dyn ServerHost, event: &MobEffectApplicableEvent) -> Option<EffectApplicable> {
    let invisibility = super::registry::effects()?.invisibility;
    if event.effect != invisibility {
        return None;
    }
    let kind = event.entity.entity().kind(host)?.id(host);
    (kind == KIND).then_some(EffectApplicable::Deny)
}

/// A right-click on an NPC opens a conversation instead of the trader's screen.
pub fn on_interact(host: &mut dyn ServerHost, event: &EntityInteractSpecificEvent<'_>) -> Flow {
    if event.kind != KIND {
        return Flow::Continue;
    }
    let Some(player) = host.players().acting_player() else { return Flow::Cancel };
    let entity = event.entity as u32;
    match reply(host, player, entity, None) {
        Some(Reply { view: Some(view), .. }) => net::send_dialogue(host, player, Some(&view)),
        _ => {
            let _ = player.tell(host, text::colored("They don't seem to want to talk.", 0xA8A8A8));
        }
    }
    Flow::Cancel
}

/// The player answered.
pub fn on_dialogue(host: &mut dyn ServerHost, player: PlayerRef, entity: u32, choice: u16) {
    let Some(choice) = Choice::from_tag(choice) else { return };
    let Some(mut r) = reply(host, player, entity, Some(choice)) else {
        net::send_dialogue(host, player, None);
        return;
    };
    match r.effect.take() {
        Some(Effect::Accept(q)) => quests::accept(host, player, q),
        Some(Effect::Complete(i)) => {
            if !quests::complete(host, player, i) {
                // Something changed since the page was made (items dropped): ask again.
                r = reply(host, player, entity, None).unwrap_or(Reply { view: None, effect: None });
            }
        }
        Some(Effect::BuyMount(breed)) => super::mounts::buy(host, player, breed),
        Some(Effect::TrainMount) => super::mounts::train(host, player),
        Some(e @ (Effect::Hone | Effect::Reforge | Effect::Imbue(_))) => super::gear::work(host, player, e),
        Some(Effect::OpenShop) => {
            release(entity, false);
            shops::open(host, player, entity);
            return;
        }
        None => {}
    }
    if r.view.is_none() {
        release(entity, true);
    }
    net::send_dialogue(host, player, r.view.as_ref());
}

/// Ends a conversation hold (`now`), or keeps the NPC facing the player while they browse.
fn release(entity: u32, now: bool) {
    with(|w| {
        if let Some(b) = w.brains.get_mut(&entity) {
            if now {
                b.listener = None;
            } else if let Some(l) = b.listener.as_mut() {
                l.2 += TALK_HOLD;
            }
        }
    });
}

/// The entity a resident is walking around in, if they're about.
pub fn entity_of(id: NpcId) -> Option<u32> {
    with(|w| w.brains.iter().find(|(_, b)| b.id == id).map(|(e, _)| *e))
}

/// The resident an entity is, if `player` is close enough to deal with them.
pub fn resident_near(host: &mut dyn ServerHost, player: PlayerRef, entity: u32) -> Option<(Arc<Realm>, NpcId, u64)> {
    let id = with(|w| w.brains.get(&entity).map(|b| b.id))?;
    let level = player.level(host)?;
    let realm = realm_for(level.seed(host)?)?;
    let e = host.entity(entity)?;
    let (a, b) = (e.position(host)?, player.entity().position(host)?);
    if ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() > TALK_REACH {
        return None;
    }
    let day_time = level.day_time(host).unwrap_or(0).max(0) as u64;
    let eye = [b[0], b[1] + 1.62, b[2]];
    let until = TICKS.load(Ordering::Relaxed) / 20 + TALK_HOLD;
    let me = player.entity().id();
    with(|w| {
        if let Some(brain) = w.brains.get_mut(&entity) {
            brain.listener = Some((me, eye, until));
        }
    });
    Some((realm, id, day_time))
}

/// A conversation step: the greeting (`choice` None) or an answer. None if they can't talk.
fn reply(host: &mut dyn ServerHost, player: PlayerRef, entity: u32, choice: Option<Choice>) -> Option<Reply> {
    let (realm, id, day_time) = resident_near(host, player, entity)?;
    let at = host.entity(entity).and_then(|e| e.position(host)).map_or([0, 0], |p| [p[0] as i32, p[2] as i32]);
    let (npc, home) = person(&realm, id, at)?;
    let layout = realm.index.layout(home)?;
    let settlement = realm.plan.settlement(home)?;
    let name = player.name(host).unwrap_or_else(|| "traveller".into());
    let carried = quests::counts(host, player);
    let have = |item: &str| carried.get(item).copied().unwrap_or(0);
    let log = session::lock().players.get(&player.uuid()).map(|s| s.profile.quests.clone()).unwrap_or_default();
    let held = super::gear::held(host, player).map(|(_, g)| g);
    let standing = super::factions::kingdom_of(&npc).map_or(crate::rpg::faction::Standing::Neutral, |k| super::factions::standing(player.uuid(), k));
    let story = realm.saga();
    let scene = Scene { plan: &realm.plan, layout, settlement, day_time, player: &name, entity, index: &realm.index, quests: &log, have: &have, held: held.as_ref(), standing, story };
    Some(match choice {
        None => Reply { view: Some(dialogue::open(&npc, &scene)), effect: None },
        Some(c) => dialogue::answer(&npc, &scene, c),
    })
}

// ---- the director ----

/// Runs every level tick; does its work in the overworld every 20 ticks.
pub fn on_level_tick(host: &mut dyn ServerHost, level: LevelRef) {
    if level.dimension().id(host).as_deref() != Some(OVERWORLD) {
        return;
    }
    let tick = TICKS.fetch_add(1, Ordering::Relaxed);
    play_notes(host, level, tick);
    if tick % 20 != 0 {
        return;
    }
    let Some(seed) = level.seed(host) else { return };
    let Some(realm) = realm_for(seed) else { return };
    let day_time = level.day_time(host).unwrap_or(0).max(0) as u64;
    ensure_population(host, seed);
    identify_joined(host);
    bury_dead(host, day_time);
    // Forget NPCs that unloaded.
    let ids: Vec<u32> = with(|w| w.brains.keys().copied().collect());
    let gone: Vec<u32> = ids.into_iter().filter(|id| host.entity(*id).is_none()).collect();
    with(|w| {
        for id in &gone {
            w.brains.remove(id);
        }
    });
    if tick % 100 == 0 {
        refresh_targets(host, &realm, day_time);
    }
    follow_listeners(host, tick / 20);
    work_doors(host, level, &realm);
    if tick % 40 == 0 {
        move_in(host, level, &realm, day_time);
    }
    if tick % 200 == 100 {
        send_travellers(host, level, &realm);
    }
    queue_music(host, &realm, day_time, tick);
}

/// Whether a resident is a bard (cheaply: from their plot, without building the whole person).
fn is_bard(realm: &Realm, id: NpcId) -> bool {
    if id.is_traveller() || id.is_gate_guard() {
        return false;
    }
    let (Some(layout), Some(s)) = (realm.index.layout(id.settlement), realm.plan.settlement(id.settlement)) else { return false };
    layout.plots.get(id.plot as usize).and_then(|p| core::residents_of(p, s.kind).get(id.slot as usize).copied()) == Some(Profession::Bard)
}

/// Bards who have reached their spot (the tavern of an evening, the plaza by day) play the
/// next second of their song, if anyone is near enough to hear it.
fn queue_music(host: &mut dyn ServerHost, realm: &Realm, day_time: u64, tick: u64) {
    let playing = matches!(schedule::activity(day_time), schedule::Activity::Work | schedule::Activity::Evening);
    if !playing {
        return;
    }
    let bards: Vec<(u32, NpcId, Option<[f64; 3]>)> = with(|w| {
        w.brains.iter().filter(|(_, b)| b.listener.is_none()).map(|(e, b)| (*e, b.id, b.target.map(|t| t.0))).collect()
    });
    let players: Vec<[f64; 3]> = host.players().server_players().into_iter().filter_map(|p| p.entity().position(host)).collect();
    let mut notes = Vec::new();
    for (entity, id, target) in bards {
        if !is_bard(realm, id) {
            continue;
        }
        let (Some(pos), Some(target)) = (host.entity(entity).and_then(|e| e.position(host)), target) else { continue };
        let arrived = (pos[0] - target[0]).powi(2) + (pos[2] - target[2]).powi(2) <= 5.0 * 5.0;
        let heard = players.iter().any(|p| (p[0] - pos[0]).powi(2) + (p[1] - pos[1]).powi(2) + (p[2] - pos[2]).powi(2) < 40.0 * 40.0);
        if !arrived || !heard {
            continue;
        }
        let seed = crate::rpg::util::hash::combine(id.settlement as u64, ((id.plot as u64) << 8) | id.slot as u64);
        for n in music::notes(seed, tick, tick + 20) {
            notes.push((n.tick, [pos[0], pos[1] + 1.2, pos[2]], n));
        }
    }
    if !notes.is_empty() {
        with(|w| w.notes.extend(notes));
    }
}

/// Plays the notes that are due.
fn play_notes(host: &mut dyn ServerHost, level: LevelRef, tick: u64) {
    let due: Vec<([f64; 3], music::Note)> = with(|w| {
        if w.notes.is_empty() {
            return Vec::new();
        }
        let (now, later): (Vec<_>, Vec<_>) = w.notes.drain(..).partition(|(t, _, _)| *t <= tick);
        w.notes = later;
        now.into_iter().map(|(_, at, n)| (at, n)).collect()
    });
    let note = super::registry::particles().map(|p| p.note);
    for (at, n) in due {
        let volume = if n.instrument == music::Instrument::Bass { 0.5 } else { 0.8 };
        level.play_sound(host, n.instrument.sound(), at, mod_api::SoundSource::Records, volume, n.pitch());
        if let Some(key) = note
            && n.instrument != music::Instrument::Bass
        {
            // The note particle's colour comes from its x speed (key / 24), as a note block's does.
            let opts = mod_api::ParticleOptions::simple(key);
            level.send_particles(host, &opts, None, [at[0], at[1] + 0.9, at[2]], [n.key as f64 / 24.0, 0.0, 0.0], 1.0, 0);
        }
    }
}

/// The realm of the overworld the players are in.
fn current_realm(host: &dyn ServerHost) -> Option<Arc<Realm>> {
    let p = host.players().server_players().into_iter().next()?;
    realm_for(p.level(host)?.seed(host)?)
}

fn ensure_population(host: &mut dyn ServerHost, seed: i64) {
    if with(|w| w.population.as_ref().is_some_and(|(s, _)| *s == seed)) {
        return;
    }
    let pop = match POPULATION.get_existing(host, Holder::Level) {
        Ok(p) => p.unwrap_or_default(),
        Err(e) => {
            rpg_warn!("could not read the population: {e:?}");
            return;
        }
    };
    with(|w| w.population = Some((seed, pop)));
}

fn save_population(host: &mut dyn ServerHost) {
    let Some(pop) = with(|w| w.population.as_ref().map(|(_, p)| p.clone())) else { return };
    if let Err(e) = POPULATION.set(host, Holder::Level, pop) {
        rpg_warn!("could not save the population: {e:?}");
    }
}

fn identify_joined(host: &mut dyn ServerHost) {
    let joined = with(|w| std::mem::take(&mut w.joined));
    for entity in joined {
        match NPC.get_existing(host, Holder::Entity(entity)) {
            Ok(Some(StoredNpc { id: Some(id), .. })) if id.is_traveller() && !with(|w| w.brains.contains_key(&entity)) => {
                // Travellers from an earlier session: they've long since moved on.
                if let Some(e) = host.entity(entity) {
                    e.discard(host);
                }
            }
            Ok(Some(StoredNpc { id: Some(id), look })) => {
                // Who they are is derived, and may have changed since they were saved (new
                // looks, names): bring the body up to date.
                if let Some(realm) = host.entity(entity).and_then(|_| current_realm(host))
                    && let Some((n, _)) = person(&realm, id, [0, 0])
                {
                    let fresh = crate::rpg::npc::look::of(&n);
                    if look != Some(fresh) {
                        let _ = NPC.set(host, Holder::Entity(entity), StoredNpc { id: Some(id), look: Some(fresh) });
                        if let Some(e) = host.entity(entity) {
                            let color = if id.is_traveller() { 0xE8E2D0 } else { 0xFFFFFF };
                            let _ = e.set_custom_name(host, Some(text::colored(n.full_name(), color)));
                        }
                    }
                }
                ready_body(host, entity);
                with(|w| {
                    w.brains.entry(entity).or_insert(Brain { id, target: None, listener: None, travel: None, last: None });
                })
            }
            // A bare `rpg:npc` (from /summon): it stays a nameless wanderer.
            Ok(_) => {}
            // Not readable yet (still joining): try again next pass.
            Err(_) => with(|w| w.joined.push(entity)),
        }
    }
}

fn bury_dead(host: &mut dyn ServerHost, day_time: u64) {
    let deaths = with(|w| std::mem::take(&mut w.deaths));
    if deaths.is_empty() {
        return;
    }
    let day = day_time / schedule::DAY;
    with(|w| {
        for entity in &deaths {
            if let Some(brain) = w.brains.remove(entity) {
                if brain.id.is_traveller() {
                    continue;
                }
                if let Some((_, pop)) = w.population.as_mut() {
                    pop.0.remove(&brain.id);
                }
                // Someone new moves in after a couple of days.
                w.dead.insert(brain.id, day + 2);
            }
        }
    });
    save_population(host);
}

/// Keeps talking NPCs facing their listener, and lets them go when the listener walks off or
/// falls silent.
fn follow_listeners(host: &mut dyn ServerHost, now: u64) {
    let talking: Vec<(u32, u32, u64)> =
        with(|w| w.brains.iter().filter_map(|(e, b)| b.listener.map(|(p, _, until)| (*e, p, until))).collect());
    for (entity, player, until) in talking {
        let me = host.entity(entity).and_then(|e| e.position(host));
        let them = host.entity(player).and_then(|e| e.position(host));
        let keep = match (me, them) {
            (Some(a), Some(b)) => now < until && ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() <= TALK_REACH,
            _ => false,
        };
        with(|w| {
            if let Some(brain) = w.brains.get_mut(&entity) {
                brain.listener = match (keep, them) {
                    (true, Some(b)) => Some((player, [b[0], b[1] + 1.62, b[2]], until)),
                    _ => None,
                };
            }
        });
    }
}

/// Who an NPC is (a resident or a traveller), and the settlement whose talk they share: their
/// own, or for a traveller the nearer end of their road (`near` is where they are).
pub fn person(realm: &Realm, id: NpcId, near: [i32; 2]) -> Option<(core::Npc, u16)> {
    if id.is_traveller() {
        let npc = core::traveller(&realm.plan, id)?;
        let road = realm.plan.roads.get(id.plot as usize)?;
        let home = *road.ends.iter().min_by_key(|e| realm.plan.settlement(**e).map_or(i64::MAX, |s| dist(s.center, near) as i64))?;
        return Some((npc, home));
    }
    let layout = realm.index.layout(id.settlement)?;
    Some((core::npc(&realm.plan, layout, id)?, id.settlement))
}

/// Points a traveller at the next stretch of their road; at the road's end, or with nobody
/// around, they go on their way (out of the world).
fn walk_road(host: &mut dyn ServerHost, realm: &Realm, entity: u32, road: u16, forward: bool) {
    let Some(pos) = host.entity(entity).and_then(|e| e.position(host)) else { return };
    let here = [pos[0] as i32, pos[2] as i32];
    let watched = host
        .players()
        .server_players()
        .into_iter()
        .filter_map(|p| p.entity().position(host))
        .any(|p| ((p[0] - pos[0]).powi(2) + (p[2] - pos[2]).powi(2)).sqrt() < 160.0);
    let next = crate::rpg::npc::travel::next_waypoint(&realm.plan, road, forward, here);
    // Count refreshes spent in place (not while someone talks to them).
    let talking = with(|w| w.brains.get(&entity).is_some_and(|b| b.listener.is_some()));
    let stuck = with(|w| {
        let b = w.brains.get_mut(&entity)?;
        let moved = b.last.is_none_or(|(p, _)| ((p[0] - pos[0]).powi(2) + (p[2] - pos[2]).powi(2)).sqrt() > 1.0);
        let n = if moved || talking { 0 } else { b.last.map_or(0, |(_, n)| n.saturating_add(1)) };
        b.last = Some((pos, n));
        Some(n)
    })
    .unwrap_or(0);
    let gone = next.is_none() || !watched || stuck >= 8;
    let (Some(next), false) = (next, gone) else {
        if let Some(e) = host.entity(entity) {
            e.discard(host);
        }
        with(|w| w.brains.remove(&entity));
        return;
    };
    let Some(y) = ground(host, next) else { return };
    let seen = host
        .players()
        .server_players()
        .into_iter()
        .filter_map(|p| p.entity().position(host))
        .any(|p| ((p[0] - pos[0]).powi(2) + (p[2] - pos[2]).powi(2)).sqrt() < 24.0);
    if stuck >= 2 && !seen {
        // Blocked (a fence, a ledge): skip ahead along the road while nobody's looking.
        if let Some(e) = host.entity(entity) {
            let _ = e.teleport_to(host, [next[0] as f64 + 0.5, y as f64, next[1] as f64 + 0.5], None);
        }
    }
    with(|w| {
        if let Some(b) = w.brains.get_mut(&entity) {
            b.target = Some(([next[0] as f64 + 0.5, y as f64, next[1] as f64 + 0.5], 2.0));
        }
    });
}

/// Every ten seconds: a traveller may appear on a road near a player with few around.
fn send_travellers(host: &mut dyn ServerHost, level: LevelRef, realm: &Realm) {
    let config = super::config::get();
    if !config.travellers {
        return;
    }
    let players: Vec<[f64; 3]> =
        level.online_players(host).unwrap_or_default().into_iter().filter_map(|p| p.entity().position(host)).collect();
    let travellers: Vec<[f64; 3]> = with(|w| w.brains.iter().filter(|(_, b)| b.travel.is_some()).map(|(e, _)| *e).collect::<Vec<_>>())
        .into_iter()
        .filter_map(|e| host.entity(e)?.position(host))
        .collect();
    let tick = TICKS.load(Ordering::Relaxed);
    for p in players {
        let near = travellers.iter().filter(|t| ((t[0] - p[0]).powi(2) + (t[2] - p[2]).powi(2)).sqrt() < 128.0).count();
        let mut rng = crate::rpg::util::rng::Rng::new(tick ^ (p[0] as i64 as u64).rotate_left(17) ^ p[2] as i64 as u64);
        if near >= config.travellers_near_player as usize || !rng.chance(0.4) {
            continue;
        }
        let Some(start) = crate::rpg::npc::travel::start_near(&realm.plan, [p[0] as i32, p[2] as i32], &mut rng) else { continue };
        let Some(at) = realm.plan.roads.get(start.road as usize).and_then(|r| r.path.get(start.at)).copied() else { continue };
        if !level.is_loaded(host, [at[0], 64, at[1]]) {
            continue;
        }
        let Some(y) = ground(host, at) else { continue };
        if !standable(host, level, [at[0], y, at[1]]) {
            continue;
        }
        let id = NpcId { settlement: core::TRAVELLER, plot: start.road, slot: rng.below(256) as u8 };
        let Some(npc) = core::traveller(&realm.plan, id) else { continue };
        let pos = [at[0] as f64 + 0.5, y as f64, at[1] as f64 + 0.5];
        let Some(entity) = host.summon(OVERWORLD, KIND, pos, Compound::default()) else { continue };
        let look = crate::rpg::npc::look::of(&npc);
        let _ = NPC.set(host, Holder::Entity(entity), StoredNpc { id: Some(id), look: Some(look) });
        if let Some(e) = host.entity(entity) {
            let _ = e.set_custom_name(host, Some(text::colored(npc.full_name(), 0xE8E2D0)));
        }
        ready_body(host, entity);
        with(|w| {
            w.brains.insert(entity, Brain { id, target: None, listener: None, travel: Some((start.road, start.forward)), last: None });
        });
        walk_road(host, realm, entity, start.road, start.forward);
    }
}

/// Whether a person fits at `pos`: two air blocks on something solid (not a lamp post or water).
fn standable(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let state = |p: [i32; 3]| level.block_state(host, p).and_then(|s| host.block_state_string(s)).unwrap_or_default();
    let air = |s: &str| s == "minecraft:air" || s.starts_with("minecraft:short_grass") || s.starts_with("minecraft:tall_grass");
    let below = state([pos[0], pos[1] - 1, pos[2]]);
    air(&state(pos)) && air(&state([pos[0], pos[1] + 1, pos[2]])) && !air(&below) && !below.contains("water") && !below.contains("fence") && !below.contains("lantern")
}

/// Ground height at a column, if it's loaded.
fn ground(host: &mut dyn ServerHost, at: [i32; 2]) -> Option<i32> {
    host.surface_heights(OVERWORLD, &[(at[0], at[1])], Heightmap::MotionBlockingNoLeaves).ok()?.first().copied().flatten()
}

fn refresh_targets(host: &mut dyn ServerHost, realm: &Realm, day_time: u64) {
    let live: Vec<(u32, NpcId, Option<(u16, bool)>)> = with(|w| w.brains.iter().map(|(e, b)| (*e, b.id, b.travel)).collect());
    for (entity, id, travel) in live {
        if let Some((road, forward)) = travel {
            walk_road(host, realm, entity, road, forward);
            continue;
        }
        let Some(layout) = realm.index.layout(id.settlement) else { continue };
        let Some(s) = realm.plan.settlement(id.settlement) else { continue };
        let Some(npc) = core::npc(&realm.plan, layout, id) else { continue };
        let t = schedule::target(layout, s.center, &npc, day_time);
        // At a building, read the ground in front of it: over the spot itself (or the door
        // step, under the eaves) the heightmap sees the roof.
        let level_at = layout.plots.iter().find(|p| p.center == t.pos || p.front() == t.pos).map_or(t.pos, |p| p.front());
        let Some(y) = ground(host, level_at) else { continue };
        let target = ([t.pos[0] as f64 + 0.5, y as f64, t.pos[1] as f64 + 0.5], t.roam as f64 + 0.5);
        with(|w| {
            if let Some(b) = w.brains.get_mut(&entity) {
                b.target = Some(target);
            }
        });
    }
}

/// Spawns residents whose homes players are near and who don't exist yet.
fn move_in(host: &mut dyn ServerHost, level: LevelRef, realm: &Realm, day_time: u64) {
    let day = day_time / schedule::DAY;
    let reach = super::config::get().resident_reach;
    let players: Vec<[f64; 3]> =
        level.online_players(host).unwrap_or_default().into_iter().filter_map(|p| p.entity().position(host)).collect();
    let wanted: Vec<NpcId> = with(|w| {
        let mut wanted = Vec::new();
        let Some((_, pop)) = w.population.as_ref() else { return wanted };
        for p in &players {
            let here = [p[0] as i32, p[2] as i32];
            for s in realm.plan.settlements.iter().filter(|s| dist(s.center, here) < s.radius as f64 + reach) {
                let Some(layout) = realm.index.layout(s.id) else { continue };
                for id in core::residents(&realm.plan, layout) {
                    let near = core::post(layout, id).is_some_and(|p| dist(p, here) < reach);
                    let waiting = w.dead.get(&id).is_some_and(|d| day < *d);
                    if near && !waiting && !pop.0.contains(&id) && !wanted.contains(&id) {
                        wanted.push(id);
                    }
                }
            }
        }
        wanted
    });
    let mut moved = 0;
    for id in wanted.into_iter().take(SPAWNS_PER_PASS) {
        let Some(layout) = realm.index.layout(id.settlement) else { continue };
        let Some(npc) = core::npc(&realm.plan, layout, id) else { continue };
        let Some(front) = core::post(layout, id) else { continue };
        if !level.is_loaded(host, [front[0], 64, front[1]]) {
            continue;
        }
        let Some(y) = ground(host, front) else { continue };
        let pos = [front[0] as f64 + 0.5, y as f64, front[1] as f64 + 0.5];
        let nbt: Compound = [("PersistenceRequired".into(), Tag::Byte(1))].into();
        let Some(entity) = host.summon(OVERWORLD, KIND, pos, nbt) else { continue };
        let look = crate::rpg::npc::look::of(&npc);
        if let Err(e) = NPC.set(host, Holder::Entity(entity), StoredNpc { id: Some(id), look: Some(look) }) {
            rpg_warn!("could not tag an npc: {e:?}");
        }
        if let Some(e) = host.entity(entity) {
            let _ = e.set_custom_name(host, Some(text::colored(npc.full_name(), 0xFFFFFF)));
        }
        ready_body(host, entity);
        with(|w| {
            w.brains.insert(entity, Brain { id, target: None, listener: None, travel: None, last: None });
            w.dead.remove(&id);
            if let Some((_, pop)) = w.population.as_mut() {
                pop.0.insert(id);
            }
        });
        moved += 1;
    }
    if moved > 0 {
        save_population(host);
    }
}

/// Readies an NPC's body: lets its paths go through doors (the director swings them open),
/// and takes away the trader's habit of drinking invisibility at night (and any it already drank).
/// (Children are drawn small by the client; the body itself keeps the trader's size.)
fn ready_body(host: &mut dyn ServerHost, entity: u32) {
    let Some(e) = host.entity(entity) else { return };
    let mob = MobRef::new(e);
    let _ = mob.set_can_open_doors(host, true);
    let habits: Vec<&'static str> =
        mob.goals(host).unwrap_or_default().into_iter().map(|g| g.id).filter(|id| TRADER_HABITS.iter().any(|h| id.contains(h))).collect();
    for id in habits {
        let _ = mob.remove_goal(host, id);
    }
    if let (Some(fx), Some(living)) = (super::registry::effects(), host.living(e)) {
        living.remove_effect(host, fx.invisibility);
    }
}

/// Goals of the wandering trader body NPCs don't want (as `MobRef::goals` names them): drinking
/// potions and milk (the invisibility at night), its trading screen, and its wandering off.
const TRADER_HABITS: [&str; 4] = ["DrinkItem", "TradeWithPlayer", "LookAtTradingPlayer", "WanderToPosition"];

/// NPC sounds: the trader body's mumbling is cut to a murmur now and then, its potion
/// drinking and vanishing never heard, and its hurt and death cries left alone.
pub fn on_sound(event: &mut mod_api::PlayLevelSoundAtPositionEvent<'_>) {
    let id = event.sound.to_string();
    let Some(what) = id.strip_prefix("minecraft:entity.wandering_trader.") else { return };
    match what {
        "ambient" => {
            // One in six, softly.
            let roll = (event.position[0].to_bits() ^ event.position[2].to_bits().rotate_left(17)) % 6;
            if roll != 0 {
                event.cancelled = true;
            } else {
                event.volume *= 0.45;
            }
        }
        "hurt" | "death" => {}
        _ => event.cancelled = true,
    }
}

/// The lower half of the door in a column near `y`, and its state string.
fn find_door(host: &dyn ServerHost, level: LevelRef, at: [i32; 2], y: i32) -> Option<([i32; 3], String)> {
    (y - 3..=y + 3).find_map(|y| {
        let pos = [at[0], y, at[1]];
        let s = host.block_state_string(level.block_state(host, pos)?)?;
        (s.contains("_door[") && s.contains("half=lower")).then_some((pos, s))
    })
}

/// Sets both halves of a door open or shut.
fn swing(host: &mut dyn ServerHost, level: LevelRef, lower: [i32; 3], open: bool) {
    let (from, to) = if open { ("open=false", "open=true") } else { ("open=true", "open=false") };
    for pos in [lower, [lower[0], lower[1] + 1, lower[2]]] {
        let Some(s) = level.block_state(host, pos).and_then(|st| host.block_state_string(st)) else { continue };
        if !s.contains(from) {
            continue;
        }
        if let Some(state) = host.block_state_id(&s.replace(from, to)) {
            let _ = level.set_block(host, pos, state, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
    }
}

/// Opens the doors NPCs stand at, and closes the ones they've left.
fn work_doors(host: &mut dyn ServerHost, level: LevelRef, realm: &Realm) {
    let npcs: Vec<(NpcId, [f64; 3])> = with(|w| w.brains.iter().map(|(e, b)| (*e, b.id)).collect::<Vec<_>>())
        .into_iter()
        .filter_map(|(e, id)| Some((id, host.entity(e)?.position(host)?)))
        .collect();
    let mut wanted: Vec<[i32; 3]> = Vec::new();
    for (id, pos) in &npcs {
        let Some(layout) = realm.index.layout(id.settlement) else { continue };
        for plot in &layout.plots {
            let d = plot.doorway();
            let (dx, dz) = (d[0] as f64 + 0.5 - pos[0], d[1] as f64 + 0.5 - pos[2]);
            if dx * dx + dz * dz <= 2.5 * 2.5
                && let Some((lower, state)) = find_door(host, level, d, pos[1].floor() as i32)
            {
                if state.contains("open=false") {
                    swing(host, level, lower, true);
                    with(|w| w.open_doors.push(lower));
                }
                wanted.push(lower);
            }
        }
    }
    let to_close: Vec<[i32; 3]> = with(|w| {
        let (keep, close): (Vec<_>, Vec<_>) = w.open_doors.drain(..).partition(|d| wanted.contains(d));
        w.open_doors = keep;
        close
    });
    for lower in to_close {
        swing(host, level, lower, false);
    }
}

/// `/rpg lineup` (op): still copies of the nearest settlement's residents in a row before the
/// player, facing them, to see how people look. Nameless and without a routine: `/kill
/// @e[type=rpg:npc,tag=rpg_lineup]` clears them.
pub fn lineup(host: &mut dyn ServerHost, player: PlayerRef) -> Vec<mod_api::Text> {
    let Some(me) = player.entity().position(host) else { return Vec::new() };
    let Some(realm) = player.level(host).and_then(|l| l.seed(host)).and_then(realm_for) else { return Vec::new() };
    let here = [me[0] as i32, me[2] as i32];
    let Some(s) = realm.plan.settlements.iter().min_by(|a, b| dist(a.center, here).total_cmp(&dist(b.center, here))) else { return Vec::new() };
    let Some(layout) = realm.index.layout(s.id) else { return Vec::new() };
    let mut people: Vec<core::Npc> = core::residents(&realm.plan, layout).into_iter().filter_map(|id| core::npc(&realm.plan, layout, id)).collect();
    // One of each kind of person first, then whoever else.
    people.sort_by_key(|n| (Profession::ALL.iter().position(|p| *p == n.profession), n.id.slot));
    people.dedup_by_key(|n| n.profession);
    let yaw = player.entity().rotation(host).map_or(0.0, |r| r[0]) as f64;
    let (fx, fz) = (-(yaw.to_radians().sin()), yaw.to_radians().cos());
    let (sx, sz) = (-fz, fx);
    let count = people.len().min(12);
    let mut out = Vec::new();
    for (i, n) in people.into_iter().take(count).enumerate() {
        let off = i as f64 * 1.3 - (count as f64 - 1.0) * 0.65;
        let pos = [me[0] + fx * 4.0 + sx * off, me[1], me[2] + fz * 4.0 + sz * off];
        let facing = (yaw + 180.0) as f32;
        let nbt: Compound = [
            ("NoAI".into(), Tag::Byte(1)),
            ("Tags".into(), Tag::List(vec![Tag::String("rpg_lineup".into())])),
            ("Rotation".into(), Tag::List(vec![Tag::Float(facing.to_bits()), Tag::Float(0f32.to_bits())])),
        ]
        .into();
        let Some(entity) = host.summon(OVERWORLD, KIND, pos, nbt) else { continue };
        let look = crate::rpg::npc::look::of(&n);
        let _ = NPC.set(host, Holder::Entity(entity), StoredNpc { id: None, look: Some(look) });
        out.push(text::colored(format!("  {} — {}", n.full_name(), n.title(&s.name)), 0xE8E2D0));
    }
    out.insert(0, text::colored(format!("The people of {}, left to right:", s.name), 0xA8A8A8));
    out
}

/// `/rpg npcs`: what the director knows.
pub fn summary() -> String {
    with(|w| {
        let pop = w.population.as_ref().map_or(0, |(_, p)| p.0.len());
        format!("{pop} residents have moved in; {} are loaded nearby.", w.brains.len())
    })
}

/// `/rpg npcs`: what the director knows, and the residents near the asker.
pub fn report(host: &mut dyn ServerHost, asker: Option<PlayerRef>) -> Vec<mod_api::Text> {
    let mut out = vec![text::colored(summary(), 0xA8A8A8)];
    let Some(player) = asker else { return out };
    let Some(me) = player.entity().position(host) else { return out };
    let Some(realm) = player.level(host).and_then(|l| l.seed(host)).and_then(realm_for) else { return out };
    let live: Vec<(u32, NpcId)> = with(|w| w.brains.iter().map(|(e, b)| (*e, b.id)).collect());
    let mut near: Vec<(f64, u32, NpcId)> = live
        .into_iter()
        .filter_map(|(e, id)| {
            let p = host.entity(e)?.position(host)?;
            let d = ((p[0] - me[0]).powi(2) + (p[2] - me[2]).powi(2)).sqrt();
            (d < 48.0).then_some((d, e, id))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, e, id) in near.into_iter().take(10) {
        let Some((n, _)) = person(&realm, id, [me[0] as i32, me[2] as i32]) else { continue };
        let trade = if n.profession.trades() { ", trades" } else { "" };
        let road = if id.is_traveller() { ", on the road" } else { "" };
        let heading = with(|w| w.brains.get(&e).and_then(|b| b.target)).map_or(String::from(", idle"), |(t, _)| format!(", heading to {:.0} {:.0} {:.0}", t[0], t[1], t[2]));
        out.push(text::colored(format!("  #{e} {} — {}{trade}{road}, {d:.0} blocks{heading}", n.full_name(), n.profession.name()), 0xE8E2D0));
    }
    out
}
