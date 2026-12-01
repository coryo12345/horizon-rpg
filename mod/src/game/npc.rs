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
use super::text;
use super::worldgen::{Realm, realm_for};
use crate::rpg::npc::dialogue::{self, Choice, DialogueView, Scene};
use crate::rpg::npc::{self as core, NpcId, schedule};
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
const SPAWN_REACH: f64 = 80.0;
/// At most this many move in per director pass, to spread the cost.
const SPAWNS_PER_PASS: usize = 4;
/// How close a player must stay to keep talking.
const TALK_REACH: f64 = 8.0;

/// A live NPC: who they are and where they're heading (a spot, and how far they may roam).
struct Brain {
    id: NpcId,
    target: Option<([f64; 3], f64)>,
}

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
        goals.add_goal(3, Routine { wait: 0 });
    }
}

/// Walks toward the brain's target in steps the pathfinder can manage.
struct Routine {
    wait: u32,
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

pub fn on_death(event: &LivingDeathEvent<'_>) {
    if event.kind == KIND {
        with(|w| w.deaths.push(event.entity));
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
    match page(host, player, entity, None) {
        Some(view) => net::send_dialogue(host, player, Some(&view)),
        None => {
            let _ = player.tell(host, text::colored("They don't seem to want to talk.", 0xA8A8A8));
        }
    }
    Flow::Cancel
}

/// The player answered.
pub fn on_dialogue(host: &mut dyn ServerHost, player: PlayerRef, entity: u32, choice: u8) {
    let Some(choice) = Choice::from_tag(choice) else { return };
    let view = page(host, player, entity, Some(choice));
    net::send_dialogue(host, player, view.as_ref());
}

/// A conversation page: the greeting (`choice` None) or an answer. None ends it.
fn page(host: &mut dyn ServerHost, player: PlayerRef, entity: u32, choice: Option<Choice>) -> Option<DialogueView> {
    let id = with(|w| w.brains.get(&entity).map(|b| b.id))?;
    let level = player.level(host)?;
    let realm = realm_for(level.seed(host)?)?;
    let e = host.entity(entity)?;
    let (a, b) = (e.position(host)?, player.entity().position(host)?);
    if ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() > TALK_REACH {
        return None;
    }
    let layout = realm.index.layout(id.settlement)?;
    let settlement = realm.plan.settlement(id.settlement)?;
    let npc = core::npc(&realm.plan, layout, id)?;
    let name = player.name(host).unwrap_or_else(|| "traveller".into());
    let day_time = level.day_time(host).unwrap_or(0).max(0) as u64;
    let scene = Scene { plan: &realm.plan, layout, settlement, day_time, player: &name, entity };
    match choice {
        None => Some(dialogue::open(&npc, &scene)),
        Some(c) => dialogue::answer(&npc, &scene, c),
    }
}

// ---- the director ----

/// Runs every level tick; does its work in the overworld every 20 ticks.
pub fn on_level_tick(host: &mut dyn ServerHost, level: LevelRef) {
    if level.dimension().id(host).as_deref() != Some(OVERWORLD) {
        return;
    }
    let tick = TICKS.fetch_add(1, Ordering::Relaxed);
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
    work_doors(host, level, &realm);
    if tick % 40 == 0 {
        move_in(host, level, &realm, day_time);
    }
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
            Ok(Some(StoredNpc(Some(id)))) => {
                let_through_doors(host, entity);
                with(|w| {
                    w.brains.entry(entity).or_insert(Brain { id, target: None });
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

/// Ground height at a column, if it's loaded.
fn ground(host: &mut dyn ServerHost, at: [i32; 2]) -> Option<i32> {
    host.surface_heights(OVERWORLD, &[(at[0], at[1])], Heightmap::MotionBlockingNoLeaves).ok()?.first().copied().flatten()
}

fn refresh_targets(host: &mut dyn ServerHost, realm: &Realm, day_time: u64) {
    let live: Vec<(u32, NpcId)> = with(|w| w.brains.iter().map(|(e, b)| (*e, b.id)).collect());
    for (entity, id) in live {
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
    let players: Vec<[f64; 3]> =
        level.online_players(host).unwrap_or_default().into_iter().filter_map(|p| p.entity().position(host)).collect();
    let wanted: Vec<NpcId> = with(|w| {
        let mut wanted = Vec::new();
        let Some((_, pop)) = w.population.as_ref() else { return wanted };
        for p in &players {
            let here = [p[0] as i32, p[2] as i32];
            for s in realm.plan.settlements.iter().filter(|s| dist(s.center, here) < s.radius as f64 + SPAWN_REACH) {
                let Some(layout) = realm.index.layout(s.id) else { continue };
                for id in core::residents(&realm.plan, layout) {
                    let near = layout.plots.get(id.plot as usize).is_some_and(|plot| dist(plot.door(), here) < SPAWN_REACH);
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
        let Some(plot) = layout.plots.get(id.plot as usize) else { continue };
        let front = plot.front();
        if !level.is_loaded(host, [front[0], 64, front[1]]) {
            continue;
        }
        let Some(y) = ground(host, front) else { continue };
        let pos = [front[0] as f64 + 0.5, y as f64, front[1] as f64 + 0.5];
        let nbt: Compound = [("PersistenceRequired".into(), Tag::Byte(1))].into();
        let Some(entity) = host.summon(OVERWORLD, KIND, pos, nbt) else { continue };
        if let Err(e) = NPC.set(host, Holder::Entity(entity), StoredNpc(Some(id))) {
            rpg_warn!("could not tag an npc: {e:?}");
        }
        if let Some(e) = host.entity(entity) {
            let _ = e.set_custom_name(host, Some(text::colored(npc.full_name(), 0xFFFFFF)));
        }
        let_through_doors(host, entity);
        with(|w| {
            w.brains.insert(entity, Brain { id, target: None });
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

/// Lets an NPC's paths go through doors (the director swings them open).
fn let_through_doors(host: &mut dyn ServerHost, entity: u32) {
    if let Some(e) = host.entity(entity) {
        let _ = MobRef::new(e).set_can_open_doors(host, true);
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

/// `/rpg npcs`: what the director knows.
pub fn summary() -> String {
    with(|w| {
        let pop = w.population.as_ref().map_or(0, |(_, p)| p.0.len());
        format!("{pop} residents have moved in; {} are loaded nearby.", w.brains.len())
    })
}
