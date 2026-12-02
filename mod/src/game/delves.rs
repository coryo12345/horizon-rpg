//! Delves in the game: the boss waiting in each one, its boss bar and moves, its reward, and the
//! delve filling up again a few days after it's cleared. The delve's layout and the boss's
//! stats come from the core (`rpg::world::build::dungeon`, `rpg::boss`).
use super::attachments::{BOSS, Cleared, DELVES, StoredBoss};
use super::gear;
use super::log::rpg_warn;
use super::quests::give_coins;
use super::registry;
use super::session;
use super::text::{self, GOLD, GREY, WHITE};
use super::worldgen::realm_for;
use crate::rpg::boss::{self, Boss, Move};
use crate::rpg::loot::{Gear, Rarity};
use crate::rpg::npc::schedule::DAY;
use crate::rpg::util::rng::Rng;
use crate::rpg::world::build::dungeon;
use crate::rpg::world::plan::{PoiKind, dist};
use mod_api::{
    ActiveEffect, BossBarColor, Compound, Holder, LevelRef, LivingDeathEvent, LivingDropsEvent, ParticleOptions,
    PlayerRef, ServerHost, SoundSource, Tag,
};
use std::sync::Mutex;

const OVERWORLD: &str = "minecraft:overworld";
/// A boss wakes when a player comes this close to its lair.
const WAKE: f64 = 18.0;
/// Players this close see the boss bar and are targeted by its moves.
const ARENA: f64 = 24.0;

struct Active {
    boss: Boss,
    entity: u32,
    bar: String,
    lair: [i32; 3],
    next_move: u64,
    enraged: bool,
    /// How many times a Great Delve's lord has called its wardens.
    rallied: u8,
}

#[derive(Default)]
struct State {
    seed: i64,
    cleared: Option<Cleared>,
    active: Vec<Active>,
    rng: Option<Rng>,
    /// The player who felled the last boss, for its coins.
    killer: Option<u128>,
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

fn load_cleared(host: &mut dyn ServerHost) -> Cleared {
    if let Some(c) = with(|s| s.cleared.clone()) {
        return c;
    }
    let c = DELVES.get_existing(host, Holder::Level).ok().flatten().unwrap_or_default();
    with(|s| s.cleared = Some(c.clone()));
    c
}

fn save_cleared(host: &mut dyn ServerHost, c: Cleared) {
    with(|s| s.cleared = Some(c.clone()));
    if let Err(e) = DELVES.set(host, Holder::Level, c) {
        rpg_warn!("could not save delves: {e:?}");
    }
}

/// Every second (from the server tick).
pub fn on_tick(host: &mut dyn ServerHost) {
    let ticks = session::lock().ticks;
    if ticks % 5 == 2 {
        spring_traps(host, ticks);
    }
    if ticks % 20 != 7 {
        return;
    }
    let Some(level) = overworld(host) else { return };
    let Some(seed) = level.seed(host) else { return };
    if with(|s| s.seed != seed) {
        with(|s| {
            *s = State { seed, rng: Some(Rng::new(seed as u64 ^ 0xB055)), ..State::default() };
        });
    }
    let Some(realm) = realm_for(seed) else { return };
    let now = level.game_time(host).unwrap_or(0).max(0) as u64;
    let day = (level.day_time(host).unwrap_or(0).max(0) as u64 / DAY) as u32;
    let mut cleared = load_cleared(host);
    let players: Vec<(PlayerRef, [f64; 3])> = level
        .online_players(host)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| Some((p, p.entity().position(host)?)))
        .collect();

    // Wake bosses players come near, and refill delves that have rested long enough.
    for (_, pos) in &players {
        let here = [pos[0] as i32, pos[2] as i32];
        for poi in realm.plan.pois.iter().filter(|p| p.kind == PoiKind::Dungeon && dist(p.pos, here) < 120.0) {
            let fell = cleared.0.get(&poi.id).copied();
            let rested = fell.is_none_or(|d| day >= d + super::config::get().delve_reset_days);
            if fell.is_some() && rested && dist(poi.pos, here) < 10.0 {
                cleared.0.remove(&poi.id);
                save_cleared(host, cleared.clone());
                repopulate(host, &realm.plan, poi);
                restock(host, level, &realm.plan, poi, day);
            }
            if fell.is_some() && !rested {
                continue;
            }
            let lair = Boss::lair(&realm.plan, poi);
            let near = ((pos[0] - lair[0] as f64).powi(2) + (pos[2] - lair[2] as f64).powi(2)).sqrt() < WAKE
                && (pos[1] - lair[1] as f64).abs() < 8.0;
            if !near || with(|s| s.active.iter().any(|a| a.boss.poi == poi.id)) {
                continue;
            }
            let b = Boss::of(&realm.plan, poi);
            // A Great Delve's lord grows with the party that comes for it.
            let party = players
                .iter()
                .filter(|(_, p)| ((p[0] - lair[0] as f64).powi(2) + (p[2] - lair[2] as f64).powi(2)).sqrt() < ARENA + 16.0)
                .count()
                .max(1);
            let entity = find_existing(host, level, lair, poi.id).or_else(|| spawn(host, &b, lair, party));
            if let Some(entity) = entity {
                let bar = format!("rpg:boss_{}", poi.id);
                open_bar(host, &bar, &b);
                with(|s| s.active.push(Active { boss: b, entity, bar, lair, next_move: now + 60, enraged: false, rallied: 0 }));
            }
        }
    }

    // Run the fights.
    let active: Vec<(u16, u32, String, [i32; 3], u64, bool, u8, Boss)> =
        with(|s| s.active.iter().map(|a| (a.boss.poi, a.entity, a.bar.clone(), a.lair, a.next_move, a.enraged, a.rallied, a.boss.clone())).collect());
    for (poi, entity, bar, lair, next_move, enraged, rallied, b) in active {
        let alive = host.entity(entity).and_then(|e| host.living(e)).and_then(|l| Some((l.health(host)?, l.max_health(host)?)));
        let fighters: Vec<PlayerRef> = players
            .iter()
            .filter(|(_, p)| ((p[0] - lair[0] as f64).powi(2) + (p[2] - lair[2] as f64).powi(2)).sqrt() < ARENA && (p[1] - lair[1] as f64).abs() < 10.0)
            .map(|(p, _)| *p)
            .collect();
        let Some((health, max)) = alive else {
            // Dead (the death hook recorded it) or unloaded: take the bar down.
            close_bar(host, &bar);
            with(|s| s.active.retain(|a| a.boss.poi != poi));
            continue;
        };
        if fighters.is_empty() {
            // Everyone left: the boss waits, the bar goes away until they're back.
            close_bar(host, &bar);
            with(|s| s.active.retain(|a| a.boss.poi != poi));
            continue;
        }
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
        if boss::rallies(b.great, frac, rallied) {
            perform(host, level, entity, &b, Move::Rally, &fighters);
            with(|s| {
                if let Some(a) = s.active.iter_mut().find(|a| a.boss.poi == poi) {
                    a.rallied += 1;
                }
            });
            continue;
        }
        if now >= next_move {
            let mv = with(|s| s.rng.as_mut().map(|r| boss::choose(b.theme, frac, enraged, r))).unwrap_or(Move::Shockwave);
            perform(host, level, entity, &b, mv, &fighters);
            let cd = boss::cooldown(frac);
            with(|s| {
                if let Some(a) = s.active.iter_mut().find(|a| a.boss.poi == poi) {
                    a.next_move = now + cd;
                    a.enraged |= mv == Move::Enrage;
                }
            });
        }
    }
}

/// A boss already standing in its lair (from an earlier visit), if any.
fn find_existing(host: &mut dyn ServerHost, level: LevelRef, lair: [i32; 3], poi: u16) -> Option<u32> {
    let [x, y, z] = lair.map(|v| v as f64);
    let found = level.entities_in(host, [x - 12.0, y - 2.0, z - 12.0], [x + 12.0, y + 9.0, z + 12.0]).unwrap_or_default();
    found.into_iter().map(|e| e.id()).find(|id| matches!(BOSS.get_existing(host, Holder::Entity(*id)), Ok(Some(StoredBoss(Some(p)))) if p == poi))
}

fn spawn(host: &mut dyn ServerHost, b: &Boss, lair: [i32; 3], party: usize) -> Option<u32> {
    let health = b.health_for(party);
    let pos = [lair[0] as f64 + 0.5, lair[1] as f64, lair[2] as f64 + 0.5];
    let nbt: Compound = [("PersistenceRequired".into(), Tag::Byte(1))].into();
    let entity = host.summon(OVERWORLD, b.kind, pos, nbt)?;
    let _ = BOSS.set(host, Holder::Entity(entity), StoredBoss(Some(b.poi)));
    let e = host.entity(entity)?;
    let _ = e.set_custom_name(host, Some(text::bold(b.name.clone(), 0xE05AF2)));
    if let Some(l) = host.living(e) {
        l.set_attribute_base(host, "minecraft:max_health", health);
        l.set_attribute_base(host, "minecraft:attack_damage", b.attack);
        l.set_attribute_base(host, "minecraft:armor", b.armor);
        l.set_attribute_base(host, "minecraft:knockback_resistance", 0.6);
        l.set_attribute_base(host, "minecraft:follow_range", 32.0);
        l.set_health(host, health as f32);
    }
    Some(entity)
}

fn open_bar(host: &mut dyn ServerHost, id: &str, b: &Boss) {
    let title = text::line([text::bold(b.name.clone(), 0xE05AF2), text::colored(format!("  Level {}", b.level), GREY)]);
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
        bar.set_color(host, BossBarColor::Purple);
        bar.set_visible(host, true);
    }
}

fn close_bar(host: &mut dyn ServerHost, id: &str) {
    if let Some(bar) = host.boss_bar(id) {
        bar.remove(host);
    }
}

/// `/rpg stampdelve` (op): builds a Great Delve right here, its entrance at the player's feet,
/// to look at (rooms, traps, wardens, chests). It isn't a planned place: no boss wakes in it.
pub fn stamp(host: &mut dyn ServerHost, player: PlayerRef) -> Vec<mod_api::Text> {
    let (Some(level), Some(pos)) = (player.level(host), player.entity().position(host)) else { return Vec::new() };
    let seed = with(|s| s.rng.get_or_insert_with(|| Rng::new(7)).next_u64());
    // A seed whose delve is great.
    let seed = (0..64u64).map(|i| seed ^ (i << 20)).find(|s| dungeon::great(*s)).unwrap_or(seed);
    let origin = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
    let title = dungeon::name(seed, true);
    let b = dungeon::build(seed, true, origin[1], &title);
    let mut states: std::collections::HashMap<&str, Option<mod_api::BlockState>> = std::collections::HashMap::new();
    let flags = mod_api::BlockUpdateFlags::CLIENTS;
    for (p, block) in &b.blocks {
        let state = *states.entry(block).or_insert_with(|| host.block_state_id(block));
        if let Some(state) = state {
            let _ = level.set_block(host, [origin[0] + p[0], origin[1] + p[1], origin[2] + p[2]], state, flags);
        }
    }
    let mut unfilled = 0;
    for c in &b.chests {
        let at = [origin[0] + c.pos[0], origin[1] + c.pos[1], origin[2] + c.pos[2]];
        let data: Compound = [("LootTable".into(), Tag::String(c.loot_table.into())), ("LootTableSeed".into(), Tag::Long(seed as i64 ^ at[0] as i64))].into();
        match host.block_entity(level, at).map(|be| be.merge_data(host, data)) {
            Some(Ok(_)) => {}
            other => {
                unfilled += 1;
                rpg_warn!("stampdelve: no loot at {at:?}: {other:?}");
            }
        }
    }
    let mut wardens = 0;
    for s in &b.spawns {
        let at = [origin[0] as f64 + s.pos[0], origin[1] as f64 + s.pos[1], origin[2] as f64 + s.pos[2]];
        let nbt = if s.elite {
            wardens += 1;
            elite_nbt(s.kind)
        } else {
            [("PersistenceRequired".into(), Tag::Byte(1))].into()
        };
        host.summon(OVERWORLD, s.kind, at, nbt);
    }
    let traps = b.chests.iter().filter(|c| c.block_entity == "minecraft:dispenser").count();
    vec![text::colored(format!("Built {title} here: {} blocks, {wardens} wardens, {traps} trap dispensers, {} chests ({unfilled} left unfilled).", b.blocks.len(), b.chests.len() - traps), GREY)]
}

/// Trap plates sprung lately, and the tick each rearms.
static SPRUNG: Mutex<Vec<([i32; 3], u64)>> = Mutex::new(Vec::new());

/// A Great Delve's traps: a player stepping on a trap plate (a stone plate over a dispenser
/// facing up, as the delve builds them) is shot at from murder holes in the ceiling. Done here
/// rather than by redstone: an arrow from beneath passes through whoever stands on the plate.
fn spring_traps(host: &mut dyn ServerHost, tick: u64) {
    let Some(level) = overworld(host) else { return };
    let players: Vec<(PlayerRef, [f64; 3])> =
        level.online_players(host).unwrap_or_default().into_iter().filter_map(|p| Some((p, p.entity().position(host)?))).collect();
    let mut sprung = SPRUNG.lock().unwrap_or_else(|e| e.into_inner());
    sprung.retain(|(_, until)| *until > tick);
    for (p, pos) in players {
        if pos[1] > (dungeon::FLOOR_Y + 3) as f64 || matches!(p.game_mode(host), Some(mod_api::GameMode::Creative | mod_api::GameMode::Spectator)) {
            continue;
        }
        let feet = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
        let is = |host: &dyn ServerHost, at: [i32; 3], what: &str| level.block_state(host, at).and_then(|s| host.block_state_string(s)).is_some_and(|s| s.starts_with(what));
        let below = [feet[0], feet[1] - 1, feet[2]];
        if !is(host, feet, "minecraft:stone_pressure_plate") || !is(host, below, "minecraft:dispenser") || sprung.iter().any(|(at, _)| *at == feet) {
            continue;
        }
        sprung.push((feet, tick + 50));
        // Bolts from murder holes in the ceiling (always inside the corridor).
        for (dx, dz) in [(-0.25, 0.2), (0.25, -0.2)] {
            let from = [pos[0] + dx, pos[1] + 2.6, pos[2] + dz];
            let motion: [f64; 3] = [0.0, -1.8, 0.0];
            let nbt: Compound = [
                ("Motion".into(), Tag::List(motion.iter().map(|v| Tag::Double(v.to_bits())).collect())),
                ("pickup".into(), Tag::Byte(0)),
                ("damage".into(), Tag::Double(3.0f64.to_bits())),
            ]
            .into();
            // Spawned at the level's tick (summoning needs a level in place).
            session::lock().spawns.push(session::PendingSpawn { dimension: OVERWORLD.into(), kind: "minecraft:arrow", pos: from, nbt });
        }
        level.play_sound(host, "minecraft:block.dispenser.launch", pos, SoundSource::Hostile, 1.0, 1.2);
    }
}

/// A warden's body: a named, tougher guard (three times the health, and armour; its own weapon
/// is hit enough: a raised attack on top of a vindicator's axe killed a player in a blink).
pub fn elite_nbt(kind: &str) -> Compound {
    let title = dungeon::Theme::ALL.iter().find(|t| t.warden() == kind).map_or("Warden", |t| t.warden_title());
    let attribute = |id: &str, base: f64| Tag::Compound([("id".into(), Tag::String(id.into())), ("base".into(), Tag::Double(base.to_bits()))].into());
    let name: Compound = [("text".into(), Tag::String(title.into())), ("color".into(), Tag::String("#E0A040".into()))].into();
    [
        ("PersistenceRequired".into(), Tag::Byte(1)),
        ("CustomName".into(), Tag::Compound(name)),
        ("CustomNameVisible".into(), Tag::Byte(1)),
        (
            "attributes".into(),
            Tag::List(vec![attribute("minecraft:max_health", 60.0), attribute("minecraft:armor", 6.0), attribute("minecraft:knockback_resistance", 0.5)]),
        ),
        ("Health".into(), Tag::Float(60f32.to_bits())),
        ("Tags".into(), Tag::List(vec![Tag::String("rpg_warden".into())])),
    ]
    .into()
}

/// Puts a delve's guards back in its rooms.
fn repopulate(host: &mut dyn ServerHost, plan: &crate::rpg::world::WorldPlan, poi: &crate::rpg::world::plan::Poi) {
    let seed = Boss::seed(plan, poi.id);
    let l = dungeon::layout(seed, Boss::is_great(plan, poi.id));
    let mut rng = Rng::new(seed ^ 0x5EED);
    for r in l.rooms.iter().skip(1).filter(|r| !r.boss) {
        if r.warden {
            let pos = [(poi.pos[0] + r.center[0]) as f64 + 0.5, dungeon::FLOOR_Y as f64, (poi.pos[1] + r.center[1]) as f64 + 0.5];
            host.summon(OVERWORLD, l.theme.warden(), pos, elite_nbt(l.theme.warden()));
        }
        for _ in 0..2 {
            let kind = *rng.pick(l.theme.mobs()).unwrap_or(&"minecraft:zombie");
            let pos = [(poi.pos[0] + r.center[0]) as f64 + 0.5, dungeon::FLOOR_Y as f64, (poi.pos[1] + r.center[1]) as f64 + 0.5];
            host.summon(OVERWORLD, kind, pos, [("PersistenceRequired".into(), Tag::Byte(1))].into());
        }
    }
}

/// Fills a delve's chests again: each gets a fresh loot table (rolled when next opened), and a
/// chest someone broke is put back.
fn restock(host: &mut dyn ServerHost, level: LevelRef, plan: &crate::rpg::world::WorldPlan, poi: &crate::rpg::world::plan::Poi, day: u32) {
    let seed = Boss::seed(plan, poi.id);
    for (i, (rel, block, table)) in dungeon::chests(seed, Boss::is_great(plan, poi.id)).into_iter().enumerate() {
        let pos = [poi.pos[0] + rel[0], rel[1], poi.pos[1] + rel[2]];
        if !level.is_loaded(host, pos) {
            continue;
        }
        if host.block_entity(level, pos).is_none()
            && let Some(state) = host.block_state_id(block)
        {
            let _ = level.set_block(host, pos, state, mod_api::BlockUpdateFlags::CLIENTS | mod_api::BlockUpdateFlags::NEIGHBORS);
        }
        let Some(chest) = host.block_entity(level, pos) else { continue };
        let loot_seed = (seed ^ ((day as u64) << 20) ^ i as u64) as i64;
        let data: Compound = [("LootTable".into(), Tag::String(table.into())), ("LootTableSeed".into(), Tag::Long(loot_seed))].into();
        if let Err(e) = chest.merge_data(host, data) {
            rpg_warn!("could not restock a delve chest: {e:?}");
        }
    }
}

pub(crate) fn perform(host: &mut dyn ServerHost, level: LevelRef, entity: u32, b: &Boss, mv: Move, fighters: &[PlayerRef]) {
    let Some(e) = host.entity(entity) else { return };
    let Some(at) = e.position(host) else { return };
    for p in fighters {
        let _ = p.action_bar(host, text::bold(mv.callout(&b.name), 0xE05AF2));
    }
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    let particles = |host: &mut dyn ServerHost, key, count: i32, spread: f64| {
        level.send_particles(host, &ParticleOptions::simple(key), None, [at[0], at[1] + 1.0, at[2]], [spread, 0.5, spread], 0.05, count);
    };
    match mv {
        Move::Summon => {
            let kinds = b.theme.mobs();
            for i in 0..2 {
                let a = i as f64 * std::f64::consts::PI;
                let pos = [at[0] + a.cos() * 2.5, at[1], at[2] + a.sin() * 2.5];
                host.summon(OVERWORLD, kinds[i % kinds.len()], pos, Compound::default());
            }
            particles(host, px.soul, 30, 2.0);
            level.play_sound(host, "minecraft:entity.evoker.prepare_summon", at, SoundSource::Hostile, 1.0, 0.8);
        }
        Move::Shockwave => {
            for p in fighters {
                let Some(pp) = p.entity().position(host) else { continue };
                let (dx, dz) = (pp[0] - at[0], pp[2] - at[2]);
                let d = (dx * dx + dz * dz).sqrt();
                if d < 7.0 {
                    p.entity().hurt(host, "minecraft:mob_attack", (b.attack * 0.8) as f32, Some(e), Some(e));
                    let k = 1.4 / d.max(1.0);
                    let _ = p.set_velocity(host, [dx * k, 0.6, dz * k]);
                }
            }
            particles(host, px.explosion, 6, 2.5);
            level.play_sound(host, "minecraft:entity.generic.explode", at, SoundSource::Hostile, 0.8, 0.7);
        }
        Move::Curse => {
            for p in fighters {
                if let Some(l) = host.living(p.entity()) {
                    l.add_effect(host, &ActiveEffect::new(fx.wither, 80, 0, false, true, true));
                    l.add_effect(host, &ActiveEffect::new(fx.slowness, 80, 1, false, true, true));
                }
            }
            particles(host, px.witch, 40, 3.0);
            level.play_sound(host, "minecraft:entity.wither.ambient", at, SoundSource::Hostile, 0.8, 1.2);
        }
        Move::Pounce => {
            let far = fighters
                .iter()
                .filter_map(|p| Some((p.entity().position(host)?, *p)))
                .max_by(|a, b2| {
                    let d = |q: [f64; 3]| (q[0] - at[0]).powi(2) + (q[2] - at[2]).powi(2);
                    d(a.0).total_cmp(&d(b2.0))
                });
            if let Some((to, p)) = far {
                let _ = e.teleport_to(host, [to[0] + 1.0, to[1], to[2] + 1.0], None);
                p.entity().hurt(host, "minecraft:mob_attack", b.attack as f32, Some(e), Some(e));
                particles(host, px.cloud, 20, 1.0);
                level.play_sound(host, "minecraft:entity.ravager.roar", to, SoundSource::Hostile, 1.0, 1.0);
            }
        }
        Move::Rally => {
            // Two wardens answer, flanking their lord.
            for side in [-1.0, 1.0] {
                let pos = [at[0] + side * 3.0, at[1], at[2]];
                host.summon(OVERWORLD, b.theme.warden(), pos, elite_nbt(b.theme.warden()));
            }
            particles(host, px.soul, 40, 3.0);
            level.play_sound(host, "minecraft:event.raid.horn", at, SoundSource::Hostile, 2.0, 0.9);
        }
        Move::Enrage => {
            if let Some(l) = host.living(e) {
                l.add_effect(host, &ActiveEffect::new(fx.strength, 20 * 60 * 5, 1, false, true, true));
                l.add_effect(host, &ActiveEffect::new(fx.speed, 20 * 60 * 5, 0, false, true, true));
            }
            particles(host, px.angry, 20, 1.5);
            level.play_sound(host, "minecraft:entity.ravager.roar", at, SoundSource::Hostile, 1.2, 0.6);
        }
    }
}

/// Whether delve `poi`'s lord is down (and not yet returned).
pub fn is_cleared(host: &mut dyn ServerHost, poi: u16) -> bool {
    load_cleared(host).0.contains_key(&poi) && !with(|s| s.active.iter().any(|a| a.boss.poi == poi))
}

/// Is `entity` an active boss?
pub fn is_boss(entity: u32) -> bool {
    with(|s| s.active.iter().any(|a| a.entity == entity))
}

/// Is `entity` an active boss? Returns its delve.
fn boss_of(entity: u32) -> Option<(u16, Boss)> {
    with(|s| s.active.iter().find(|a| a.entity == entity).map(|a| (a.boss.poi, a.boss.clone())))
}

/// A boss fell: the delve is cleared for a while, and everyone nearby hears of it.
pub fn on_death(host: &mut dyn ServerHost, event: &LivingDeathEvent<'_>) {
    let Some((poi, b)) = boss_of(event.entity) else { return };
    let killer = (event.source.causing > 0).then(|| session::lock().by_entity.get(&(event.source.causing as u32)).copied()).flatten();
    with(|s| s.killer = killer);
    // The kingdom whose land the delve lies under is grateful.
    if let Some(p) = killer.and_then(|u| host.player(u))
        && let Some(k) = super::factions::kingdom_of_poi(host, p, poi)
    {
        super::factions::record(host, p, k, crate::rpg::faction::Deed::Boss);
    }
    let day = overworld(host).and_then(|l| l.day_time(host)).map_or(0, |t| (t.max(0) as u64 / DAY) as u32);
    let mut cleared = load_cleared(host);
    cleared.0.insert(poi, day);
    save_cleared(host, cleared);
    let delve = realm_for(with(|s| s.seed)).and_then(|r| r.plan.pois.get(poi as usize).map(|p| Boss::delve_name(&r.plan, p.id)));
    let line = text::line([
        text::bold(format!("{} ", b.name), 0xE05AF2),
        text::colored("has fallen", WHITE),
        text::colored(delve.map(|d| format!(" in {d}")).unwrap_or_default(), GREY),
        text::colored(format!(". It will return in {} days.", super::config::get().delve_reset_days), GREY),
    ]);
    for p in host.players().server_players() {
        let _ = p.tell(host, line.clone());
        let _ = p.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 0.8, 0.9);
    }
}

/// A boss's spoils: rare gear, coins, sometimes a tome, and now and then a mount.
pub fn on_living_drops(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) {
    let Some((_, b)) = boss_of(event.entity) else { return };
    let Some(pos) = host.entity(event.entity).and_then(|e| e.position(host)) else { return };
    let at = [pos[0], pos[1] + 0.5, pos[2]];
    let (pieces, coins, tome) = with(|s| {
        let r = s.rng.get_or_insert_with(|| Rng::new(7));
        // A boss never drops less than rare.
        // A Great Delve's lord: three pieces, one at least epic, a tome always, twice the coin.
        let (n, floor_rarity) = if b.great { (3, Rarity::Epic) } else { (2, Rarity::Rare) };
        let pieces: Vec<Gear> = (0..n)
            .map(|i| {
                let g = Gear::random(b.level, 1.2, r);
                let floor = if i == 0 { floor_rarity } else { Rarity::Rare };
                match g.base_info() {
                    Some(base) if g.rarity < floor => Gear::roll(base, floor, b.level, r),
                    _ => g,
                }
            })
            .collect();
        let coins = boss::coin_reward(b.level, r) * if b.great { 2 } else { 1 };
        let tome = (b.great || r.chance(0.5)).then(|| crate::rpg::magic::book::random_tome(r, if b.great { 5 } else { 4 }));
        (pieces, coins, tome)
    });
    for g in &pieces {
        gear::drop_gear(host, event, g, at);
    }
    if let Some((spell, tier)) = tome
        && let Some(stack) = super::magic::make_tome(host, spell, tier)
    {
        event.drops.push(mod_api::ItemDrop::new(stack, at, [0.0, 0.3, 0.0], 10));
    }
    // Crypt bosses ride nightmares; bandit chiefs keep a stolen warhorse.
    let steed = with(|s| {
        let r = s.rng.get_or_insert_with(|| Rng::new(7));
        match b.theme {
            crate::rpg::world::build::dungeon::Theme::Crypt if r.chance(0.4) => Some(None),
            crate::rpg::world::build::dungeon::Theme::Hideout if r.chance(0.2) => {
                let mut m = crate::rpg::mounts::Mount::new(crate::rpg::mounts::Breed::Horse, r);
                m.tier = 3;
                Some(Some(m))
            }
            _ => None,
        }
    });
    let whistle = match steed {
        Some(None) => super::mounts::nightmare_whistle(host),
        Some(Some(m)) => super::mounts::make_whistle(host, &m),
        None => None,
    };
    if let Some(stack) = whistle {
        event.drops.push(mod_api::ItemDrop::new(stack, at, [0.0, 0.3, 0.0], 10));
    }
    // Coins go straight to whoever struck the last blow (the death hook knows who), and now and
    // then an artifact no one has found yet.
    if let Some(p) = with(|s| s.killer).and_then(|u| host.player(u)) {
        let (roll, pick) = with(|s| {
            let r = s.rng.get_or_insert_with(|| Rng::new(7));
            (r.f64(), r.next_u64())
        });
        // Great lords guard artifacts twice as often.
        let roll = if b.great { roll / 2.0 } else { roll };
        if let Some(a) = super::artifacts::boss_drop(host, b.theme, roll, pick) {
            super::artifacts::grant(host, p, a);
        }
    }
    if let Some(p) = with(|s| s.killer.take()).and_then(|u| host.player(u)) {
        give_coins(host, p, coins);
        let _ = p.tell(host, text::line([text::colored("You find ", GREY), text::colored(crate::rpg::economy::price_words(coins), GOLD), text::colored(" on the body.", GREY)]));
    }
}

/// `/rpg realm` help: the nearest delve and its state.
pub fn describe_nearest(host: &mut dyn ServerHost, player: PlayerRef) -> Option<String> {
    let level = player.level(host)?;
    let realm = realm_for(level.seed(host)?)?;
    let pos = player.entity().position(host)?;
    let here = [pos[0] as i32, pos[2] as i32];
    let poi = realm.plan.pois.iter().filter(|p| p.kind == PoiKind::Dungeon).min_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)))?;
    let b = Boss::of(&realm.plan, poi);
    let state = match load_cleared(host).0.get(&poi.id) {
        Some(d) => format!("cleared on day {d}"),
        None => "its boss waits".into(),
    };
    let lair = Boss::lair(&realm.plan, poi);
    Some(format!(
        "Nearest delve: {} at {}, {} ({:.0} blocks {}) — {}, level {}, waits at {} {} {}; {}.",
        Boss::delve_name(&realm.plan, poi.id),
        poi.pos[0],
        poi.pos[1],
        dist(poi.pos, here),
        crate::rpg::npc::dialogue::compass(here, poi.pos),
        b.name,
        b.level,
        lair[0],
        lair[1],
        lair[2],
        state
    ))
}
