//! Abilities and spells that play out over a few seconds: each step is a [`Pulse`] queued on a
//! [`Timeline`] and run on its level's tick, where it may queue the next.
use super::abilities::{Ctx, uuid_ints};
use super::registry;
use super::spells::{around, hurt, is_undead};
use crate::rpg::timeline::Timeline;
use mod_api::{ActiveEffect, ClipBlock, ClipFluid, Compound, LevelRef, ParticleKey, ServerHost, SoundSource, Tag};
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Mutex;

/// One step of a lasting effect. Each names the player whose effect it is.
#[derive(Clone, Debug)]
pub enum Pulse {
    /// Whirlwind: one spin.
    Spin { player: u128, damage: f32 },
    /// Ground Pound: at the top of the leap, drive down.
    Dive { player: u128, damage: f32, tries: u8 },
    /// Ground Pound: waiting to land, then the slam.
    Slam { player: u128, damage: f32, tries: u8 },
    /// Arrow Rain: one wave.
    ArrowWave { player: u128, at: [f64; 3], arrows: u32, damage: f32, left: u32 },
    /// One stride of the Wildheart Horn's stampede.
    Stampede { player: u128, at: [f64; 3], push: [f64; 2] },
    /// One pulse of Dawnstring's Sunfall.
    Sunbeam { player: u128, at: [f64; 3], last: bool },
    /// Meteor: falling (`step` of 4), then the impact.
    Meteor { player: u128, at: [f64; 3], power: f32, radius: f64, step: u8 },
    /// Glacial Spike: the line of spikes advancing.
    Spikes { player: u128, pos: [f64; 3], dir: [f64; 3], power: f32, slow: i32, left: u32, hit: Vec<u32> },
    /// Ball Lightning: the orb drifting.
    Orb { player: u128, pos: [f64; 3], dir: [f64; 3], power: f32, left: u32 },
    /// Gravity Well: one pull (the last bursts).
    Well { player: u128, at: [f64; 3], radius: f64, power: f32, left: u32 },
    /// Consecrate: one pulse of the hallowed ground.
    Hallow { player: u128, at: [f64; 3], radius: f64, power: f32, left: u32 },
    /// Call of the Wild: the wolves arrive.
    Wolves { player: u128, count: u32, life: i32, tier: u8 },
    /// A summoned creature's time is up.
    Dismiss { entity: u32 },
}

struct Entry {
    dimension: String,
    pulse: Pulse,
}

static TIMELINE: Mutex<Timeline<Entry>> = Mutex::new(Timeline::new());
/// Creatures summoned this run. One left from an earlier run (the server stopped first) is
/// sent away when it loads.
static SUMMONS: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
/// Summons from an earlier run, found as they loaded: sent away on the next level tick.
static ORPHANS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
thread_local! {
    /// True while this module summons, so its own creatures aren't taken for orphans.
    static SUMMONING: Cell<bool> = const { Cell::new(false) };
}
/// The tag every summoned creature carries.
pub const SUMMON_TAG: &str = "rpg_summon";

fn timeline() -> std::sync::MutexGuard<'static, Timeline<Entry>> {
    TIMELINE.lock().unwrap_or_else(|e| e.into_inner())
}

fn game_time(host: &dyn ServerHost, level: LevelRef) -> u64 {
    level.game_time(host).unwrap_or(0).max(0) as u64
}

/// Queues `pulse` to run in `level` after `delay` ticks.
pub fn schedule(host: &dyn ServerHost, level: LevelRef, delay: u64, pulse: Pulse) {
    let Some(dimension) = level.dimension().id(host) else { return };
    let due = game_time(host, level) + delay;
    timeline().at(due, Entry { dimension, pulse });
}

pub fn on_server_stopped() {
    timeline().clear();
    *SUMMONS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Summons a creature that belongs to a player for a while (wolves, mounts): tagged, and
/// remembered, so one left behind when the server stops is sent away when it loads again.
pub fn summon(host: &mut dyn ServerHost, dimension: &str, kind: &str, pos: [f64; 3], nbt: Compound) -> Option<u32> {
    SUMMONING.set(true);
    let summoned = host.summon(dimension, kind, pos, nbt);
    SUMMONING.set(false);
    let id = summoned?;
    SUMMONS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(id);
    if let Some(e) = host.entity(id) {
        // The tag also by call, in case the summon's NBT didn't carry it.
        e.add_tag(host, SUMMON_TAG);
    }
    Some(id)
}

/// Sends a summoned creature away now, with a puff of smoke.
pub fn dismiss(host: &mut dyn ServerHost, entity: u32) {
    if let Some(e) = host.entity(entity) {
        if let (Some(p), Some(level), Some(px)) = (e.position(host), e.level(host), registry::particles()) {
            let opts = mod_api::ParticleOptions::simple(px.poof);
            level.send_particles(host, &opts, None, [p[0], p[1] + 0.8, p[2]], [0.4, 0.4, 0.4], 0.02, 16);
        }
        e.eject_passengers(host);
        e.discard(host);
    }
    if let Some(s) = SUMMONS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        s.remove(&entity);
    }
}

/// A creature joined a level: if it's a summon this run didn't make, send it away (on the
/// next tick, not inside the join).
pub fn on_join(host: &mut dyn ServerHost, entity: u32) {
    if SUMMONING.get() {
        return;
    }
    let Some(e) = host.entity(entity) else { return };
    if !e.tags(host).is_some_and(|t| t.iter().any(|t| t == SUMMON_TAG)) {
        return;
    }
    let ours = SUMMONS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.contains(&entity));
    if !ours {
        ORPHANS.lock().unwrap_or_else(|e| e.into_inner()).push(entity);
    }
}

/// Runs every pulse due in `level`.
pub fn on_level_tick(host: &mut dyn ServerHost, level: LevelRef) {
    let orphans = std::mem::take(&mut *ORPHANS.lock().unwrap_or_else(|e| e.into_inner()));
    for id in orphans {
        if let Some(e) = host.entity(id) {
            e.discard(host);
        }
    }
    if timeline().is_empty() {
        return;
    }
    let Some(dimension) = level.dimension().id(host) else { return };
    let now = game_time(host, level);
    let due = timeline().take_due(now, |e| e.dimension == dimension);
    for entry in due {
        run(host, level, entry.pulse);
    }
}

/// The caster's context, if they're still on and in this level.
fn caster(host: &dyn ServerHost, level: LevelRef, player: u128) -> Option<Ctx> {
    let ctx = Ctx::new(host, host.player(player)?)?;
    (ctx.level.dimension().id(host) == level.dimension().id(host)).then_some(ctx)
}

fn run(host: &mut dyn ServerHost, level: LevelRef, pulse: Pulse) {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    match pulse {
        Pulse::Dismiss { entity } => dismiss(host, entity),
        Pulse::Sunbeam { player, at, last } => super::artifacts::sunbeam(host, player, at, last),
        Pulse::Stampede { player, at, push } => super::artifacts::stampede_stride(host, player, at, push),
        Pulse::Spin { player, damage } => {
            let Some(ctx) = caster(host, level, player) else { return };
            for e in ctx.targets(host, 3.5, None) {
                fresh(host, e);
                e.hurt(host, "minecraft:player_attack", damage, Some(ctx.entity), Some(ctx.entity));
            }
            for i in 0..8 {
                let a = i as f64 / 8.0 * std::f64::consts::TAU;
                ctx.particles_at(host, px.sweep, [ctx.pos[0] + a.cos() * 2.0, ctx.pos[1] + 1.0, ctx.pos[2] + a.sin() * 2.0], 1, 0.0);
            }
            ctx.sound(host, "minecraft:entity.player.attack.sweep", 0.9);
        }
        Pulse::Dive { player, damage, tries } => {
            let Some(ctx) = caster(host, level, player) else { return };
            let rising = ctx.entity.velocity(host).is_some_and(|v| v[1] > 0.05);
            if rising && tries > 0 {
                schedule(host, level, 1, Pulse::Dive { player, damage, tries: tries - 1 });
                return;
            }
            ctx.entity.set_velocity(host, [0.0, -2.2, 0.0]);
            ctx.particles(host, px.cloud, 10, 0.3);
            schedule(host, level, 1, Pulse::Slam { player, damage, tries: 30 });
        }
        Pulse::Slam { player, damage, tries } => {
            let Some(ctx) = caster(host, level, player) else { return };
            if !ctx.entity.on_ground(host).unwrap_or(true) && tries > 0 {
                // Still falling: no fall damage from a slam, and keep driving down.
                ctx.entity.reset_fall_distance(host);
                schedule(host, level, 1, Pulse::Slam { player, damage, tries: tries - 1 });
                return;
            }
            ctx.entity.reset_fall_distance(host);
            for e in ctx.targets(host, 4.5, None) {
                e.hurt(host, "minecraft:player_attack", damage, Some(ctx.entity), Some(ctx.entity));
                if let Some([ex, _, ez]) = e.position(host) {
                    let (dx, dz) = (ex - ctx.pos[0], ez - ctx.pos[2]);
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    e.push(host, [dx / d * 0.9, 0.8, dz / d * 0.9]);
                }
            }
            for i in 0..32 {
                let a = i as f64 / 32.0 * std::f64::consts::TAU;
                for r in [1.5, 3.0, 4.5] {
                    ctx.particles_at(host, px.poof, [ctx.pos[0] + a.cos() * r, ctx.pos[1] + 0.1, ctx.pos[2] + a.sin() * r], 1, 0.05);
                }
            }
            ctx.particles_at(host, px.explosion, ctx.pos, 1, 0.0);
            ctx.sound(host, "minecraft:item.mace.smash_ground_heavy", 0.7);
        }
        Pulse::ArrowWave { player, at, arrows, damage, left } => {
            let Some(ctx) = caster(host, level, player) else { return };
            // Streaks of arrows falling, drawn rather than spawned: real arrows would find
            // the archer, villagers and pets as readily as foes. The wave strikes foes only.
            let mut rng = super::session::lock().rng.fork_n(left as u64 ^ arrows as u64);
            for _ in 0..arrows {
                let (ox, oz) = (rng.range_f64(-3.0, 3.0), rng.range_f64(-3.0, 3.0));
                let ground = [at[0] + ox, at[1] + 0.2, at[2] + oz];
                line(host, &ctx, [ground[0], ground[1] + 9.0, ground[2]], ground, px.crit, 2);
                ctx.particles_at(host, px.crit, ground, 6, 0.2);
            }
            for e in around(host, &ctx, [at[0], at[1] + 1.0, at[2]], 3.5) {
                fresh(host, e);
                e.hurt(host, "minecraft:arrow", damage, Some(ctx.entity), Some(ctx.entity));
            }
            level.play_sound(host, "minecraft:entity.arrow.hit", at, SoundSource::Players, 1.0, 1.1);
            level.play_sound(host, "minecraft:item.crossbow.shoot", [at[0], at[1] + 8.0, at[2]], SoundSource::Players, 1.0, 1.3);
            if left > 1 {
                schedule(host, level, 5, Pulse::ArrowWave { player, at, arrows, damage, left: left - 1 });
            }
        }
        Pulse::Meteor { player, at, power, radius, step } => {
            let Some(ctx) = caster(host, level, player) else { return };
            if step < 4 {
                // The star falls in from high to one side.
                let from = |s: u8| {
                    let k = 1.0 - s as f64 / 4.0;
                    [at[0] - 10.0 * k, at[1] + 26.0 * k, at[2] - 5.0 * k]
                };
                line(host, &ctx, from(step), from(step + 1), px.flame, 2);
                line(host, &ctx, from(step), from(step + 1), px.large_smoke, 1);
                if step == 0 {
                    level.play_sound(host, "minecraft:entity.blaze.shoot", at, SoundSource::Players, 1.5, 0.5);
                }
                schedule(host, level, 4, Pulse::Meteor { player, at, power, radius, step: step + 1 });
                return;
            }
            for e in around(host, &ctx, at, radius) {
                hurt(host, &ctx, e, power);
                e.set_remaining_fire_ticks(host, 100);
                if let Some([ex, _, ez]) = e.position(host) {
                    let (dx, dz) = (ex - at[0], ez - at[2]);
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    e.push(host, [dx / d * 0.8, 0.6, dz / d * 0.8]);
                }
            }
            ctx.particles_at(host, px.explosion, at, 3, radius * 0.4);
            ctx.particles_at(host, px.flame, at, 80, radius * 0.5);
            ctx.particles_at(host, px.lava, at, 20, radius * 0.4);
            ctx.particles_at(host, px.large_smoke, [at[0], at[1] + 1.0, at[2]], 30, radius * 0.5);
            level.play_sound(host, "minecraft:entity.generic.explode", at, SoundSource::Players, 2.0, 0.6);
        }
        Pulse::Spikes { player, pos, dir, power, slow, left, mut hit } => {
            let Some(ctx) = caster(host, level, player) else { return };
            let next = [pos[0] + dir[0] * 1.5, pos[1], pos[2] + dir[2] * 1.5];
            // A wall stops the line; otherwise it follows the ground up and down a little.
            let wall = level
                .clip(host, [pos[0], pos[1] + 0.6, pos[2]], [next[0], pos[1] + 0.6, next[2]], ClipBlock::Collider, ClipFluid::None)
                .is_some_and(|h| !h.miss);
            if wall {
                return;
            }
            let ground = level
                .clip(host, [next[0], next[1] + 2.0, next[2]], [next[0], next[1] - 3.0, next[2]], ClipBlock::Collider, ClipFluid::None)
                .filter(|h| !h.miss)
                .map_or(next[1], |h| h.location[1]);
            let at = [next[0], ground, next[2]];
            for h in 0..3 {
                ctx.particles_at(host, px.snowflake, [at[0], at[1] + 0.4 + h as f64 * 0.5, at[2]], 6, 0.15);
            }
            ctx.particles_at(host, px.cloud, at, 3, 0.2);
            for e in around(host, &ctx, [at[0], at[1] + 0.8, at[2]], 1.5) {
                if hit.contains(&e.id()) {
                    continue;
                }
                hit.push(e.id());
                hurt(host, &ctx, e, power);
                e.push(host, [0.0, 0.75, 0.0]);
                if let Some(living) = host.living(e) {
                    living.add_effect(host, &ActiveEffect::new(fx.slowness, slow, 2, false, true, true));
                }
            }
            level.play_sound(host, "minecraft:block.glass.break", at, SoundSource::Players, 0.5, 1.4);
            if left > 1 {
                schedule(host, level, 2, Pulse::Spikes { player, pos: at, dir, power, slow, left: left - 1, hit });
            }
        }
        Pulse::Orb { player, pos, dir, power, left } => {
            let Some(ctx) = caster(host, level, player) else { return };
            let next = [pos[0] + dir[0] * 0.7, pos[1] + dir[1] * 0.7, pos[2] + dir[2] * 0.7];
            let blocked = level.clip(host, pos, next, ClipBlock::Collider, ClipFluid::None).is_some_and(|h| !h.miss);
            let at = if blocked { pos } else { next };
            ctx.particles_at(host, px.spark, at, 12, 0.25);
            ctx.particles_at(host, px.end_rod, at, 2, 0.1);
            // Every other step it lashes out at the nearest foe.
            if left % 2 == 0 {
                let nearest = around(host, &ctx, at, 3.5).into_iter().filter_map(|e| Some((dist(e.position(host)?, at), e))).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, e)) = nearest
                    && let Some([x, y, z]) = e.position(host)
                {
                    line(host, &ctx, at, [x, y + 1.0, z], px.spark, 3);
                    fresh(host, e);
                    hurt(host, &ctx, e, power);
                    level.play_sound(host, "minecraft:entity.firework_rocket.twinkle", at, SoundSource::Players, 0.8, 1.6);
                }
            }
            if blocked || left <= 1 {
                ctx.particles_at(host, px.spark, at, 40, 0.8);
                level.play_sound(host, "minecraft:entity.lightning_bolt.impact", at, SoundSource::Players, 0.8, 1.4);
                return;
            }
            schedule(host, level, 2, Pulse::Orb { player, pos: at, dir, power, left: left - 1 });
        }
        Pulse::Well { player, at, radius, power, left } => {
            let Some(ctx) = caster(host, level, player) else { return };
            let last = left <= 1;
            for e in around(host, &ctx, at, radius) {
                let Some(p) = e.position(host) else { continue };
                let d = [at[0] - p[0], at[1] - p[1], at[2] - p[2]];
                let len = dist(p, at).max(0.3);
                fresh(host, e);
                if last {
                    hurt(host, &ctx, e, power * 4.0);
                    e.push(host, [-d[0] / len * 1.0, 0.7, -d[2] / len * 1.0]);
                } else {
                    hurt(host, &ctx, e, power);
                    e.push(host, [d[0] / len * 0.45, (d[1] / len * 0.3).max(0.05), d[2] / len * 0.45]);
                }
            }
            // A spiral drawn in, turning a little each pulse.
            let turn = left as f64 * 0.7;
            for i in 0..12 {
                let a = turn + i as f64 / 12.0 * std::f64::consts::TAU;
                let r = radius * (1.0 - (i % 3) as f64 / 3.0);
                ctx.particles_at(host, px.portal, [at[0] + a.cos() * r, at[1] + 0.8, at[2] + a.sin() * r], 4, 0.1);
            }
            ctx.particles_at(host, px.witch, [at[0], at[1] + 0.8, at[2]], 6, 0.3);
            if last {
                ctx.particles_at(host, px.explosion, at, 2, 0.6);
                level.play_sound(host, "minecraft:entity.generic.explode", at, SoundSource::Players, 1.2, 1.3);
            } else {
                level.play_sound(host, "minecraft:block.beacon.ambient", at, SoundSource::Players, 1.0, 0.5 + left as f32 * 0.1);
                schedule(host, level, 5, Pulse::Well { player, at, radius, power, left: left - 1 });
            }
        }
        Pulse::Hallow { player, at, radius, power, left } => {
            let Some(ctx) = caster(host, level, player) else { return };
            for e in around(host, &ctx, at, radius) {
                let undead = e.kind(host).map(|k| k.id(host)).is_some_and(|id| is_undead(&id));
                fresh(host, e);
                hurt(host, &ctx, e, if undead { power * 2.0 } else { power });
            }
            let [x, y, z] = at;
            let players = level.entities_in(host, [x - radius, y - 2.0, z - radius], [x + radius, y + 3.0, z + radius]).unwrap_or_default();
            for e in players {
                if !e.kind(host).is_some_and(|k| k.id(host) == "minecraft:player") {
                    continue;
                }
                if e.position(host).is_some_and(|p| dist([p[0], y, p[2]], at) <= radius)
                    && let Some(living) = host.living(e)
                {
                    living.heal(host, power * 0.5);
                }
            }
            for i in 0..24 {
                let a = i as f64 / 24.0 * std::f64::consts::TAU + left as f64 * 0.2;
                ctx.particles_at(host, px.end_rod, [x + a.cos() * radius, y + 0.2, z + a.sin() * radius], 1, 0.02);
            }
            ctx.particles_at(host, px.happy, [x, y + 0.3, z], 10, radius * 0.4);
            level.play_sound(host, "minecraft:block.amethyst_block.chime", at, SoundSource::Players, 1.0, 1.2);
            if left > 1 {
                schedule(host, level, 10, Pulse::Hallow { player, at, radius, power, left: left - 1 });
            }
        }
        Pulse::Wolves { player, count, life, tier } => {
            let Some(ctx) = caster(host, level, player) else { return };
            let Some(dimension) = level.dimension().id(host) else { return };
            let [fx_, _, fz] = ctx.flat_look();
            for i in 0..count {
                let side = (i as f64 - (count as f64 - 1.0) / 2.0) * 1.5;
                let pos = [ctx.pos[0] + fx_ * 1.5 - fz * side, ctx.pos[1] + 0.2, ctx.pos[2] + fz * 1.5 + fx_ * side];
                let nbt: Compound = [
                    ("Owner".into(), Tag::IntArray(uuid_ints(player).to_vec())),
                    ("Tags".into(), Tag::List(vec![Tag::String(SUMMON_TAG.into())])),
                    // A tamed wolf's health: taming by NBT skips the game's own boost.
                    (
                        "attributes".into(),
                        Tag::List(vec![Tag::Compound(
                            [("id".into(), Tag::String("minecraft:max_health".into())), ("base".into(), Tag::Double(40f64.to_bits()))].into(),
                        )]),
                    ),
                    ("Health".into(), Tag::Float(40f32.to_bits())),
                ]
                .into();
                let Some(id) = summon(host, &dimension, "minecraft:wolf", pos, nbt) else { continue };
                if let Some(wolf) = host.entity(id) {
                    if let Some(living) = host.living(wolf) {
                        living.add_effect(host, &ActiveEffect::new(fx.strength, life, (tier as i32 - 1) / 2, false, true, true));
                        living.add_effect(host, &ActiveEffect::new(fx.resistance, life, 0, false, true, true));
                        living.add_effect(host, &ActiveEffect::new(fx.speed, life, 0, false, true, true));
                    }
                }
                ctx.particles_at(host, px.poof, [pos[0], pos[1] + 0.5, pos[2]], 12, 0.3);
                schedule(host, level, life.max(1) as u64, Pulse::Dismiss { entity: id });
            }
            ctx.sound(host, "minecraft:entity.wolf.howl", 1.0);
        }
    }
}

/// Clears a mob's hit cooldown, so a pulse every few ticks lands every time (the game would
/// otherwise swallow hits within half a second of the last).
fn fresh(host: &mut dyn ServerHost, e: mod_api::EntityRef) {
    e.set_invulnerable_time(host, 0);
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Particles along a line, `per_block` to a block.
fn line(host: &mut dyn ServerHost, ctx: &Ctx, from: [f64; 3], to: [f64; 3], key: ParticleKey, per_block: i32) {
    let len = dist(from, to);
    let steps = ((len * per_block as f64).ceil() as i32).clamp(1, 120);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        ctx.particles_at(host, key, [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t], 1, 0.05);
    }
}
