//! Spells in the world. Targeted spells are hitscan rays (they can't grief terrain or miss on
//! lag), drawn with particle trails; area spells use the same target search as abilities.
use super::abilities::Ctx;
use super::registry;
use crate::rpg::magic::Spell;
use mod_api::{
    ActiveEffect, ClipBlock, ClipFluid, EntityRef, ExplosionInteraction, ExplosionSettings, ParticleKey, PlayerRef,
    ServerHost,
};

/// The damage type spells deal: magic, as the caster's.
const MAGIC: &str = "minecraft:indirect_magic";

/// Undead take double from Smite.
fn is_undead(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie"
            | "minecraft:husk"
            | "minecraft:drowned"
            | "minecraft:zombie_villager"
            | "minecraft:zombified_piglin"
            | "minecraft:skeleton"
            | "minecraft:stray"
            | "minecraft:bogged"
            | "minecraft:wither_skeleton"
            | "minecraft:phantom"
            | "minecraft:zoglin"
            | "minecraft:wither"
    )
}

/// Casts a spell the core has already validated and paid for.
pub fn cast(host: &mut dyn ServerHost, player: PlayerRef, spell: Spell, tier: u8, magic_level: u32, gear_power: f32) {
    let Some(ctx) = Ctx::new(host, player) else { return };
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    let power = spell.power(tier, magic_level) * (1.0 + gear_power.max(0.0));
    let duration = spell.duration_ticks(tier);
    match spell {
        Spell::Firebolt => {
            if let Some((target, at)) = ray(host, &ctx, spell.range(tier), px.flame) {
                hurt(host, &ctx, target, power);
                target.set_remaining_fire_ticks(host, duration);
                ctx.particles_at(host, px.flame, at, 12, 0.3);
            }
            ctx.sound(host, "minecraft:item.firecharge.use", 1.2);
        }
        Spell::Fireball => {
            let at = ray(host, &ctx, spell.range(tier), px.flame).map(|(_, at)| at).or_else(|| ray_point(host, &ctx, spell.range(tier)));
            if let Some(at) = at {
                let radius = 2.0 + 0.5 * tier as f64;
                let _ = ctx.level.explode(
                    host,
                    Some(ctx.entity),
                    at,
                    1.0,
                    false,
                    ExplosionInteraction::None,
                    ExplosionSettings::default(),
                );
                for e in around(host, &ctx, at, radius) {
                    hurt(host, &ctx, e, power);
                    e.set_remaining_fire_ticks(host, 60);
                }
                ctx.particles_at(host, px.flame, at, 40, radius * 0.5);
            }
        }
        Spell::FlameWave => {
            for e in ctx.targets(host, spell.range(tier), Some(0.3)) {
                hurt(host, &ctx, e, power);
                e.set_remaining_fire_ticks(host, duration);
            }
            cone_particles(host, &ctx, spell.range(tier), px.flame);
            ctx.sound(host, "minecraft:entity.blaze.shoot", 0.8);
        }
        Spell::IceShard => {
            if let Some((target, at)) = ray(host, &ctx, spell.range(tier), px.snowflake) {
                hurt(host, &ctx, target, power);
                target.set_ticks_frozen(host, 160);
                if let Some(living) = host.living(target) {
                    living.add_effect(host, &ActiveEffect::new(fx.slowness, duration, 1, false, true, true));
                }
                ctx.particles_at(host, px.snowflake, at, 16, 0.4);
            }
            ctx.sound(host, "minecraft:block.glass.break", 1.6);
        }
        Spell::FrostNova => {
            for e in ctx.targets(host, spell.range(tier), None) {
                hurt(host, &ctx, e, power);
                e.set_ticks_frozen(host, 200);
                if let Some(living) = host.living(e) {
                    living.add_effect(host, &ActiveEffect::new(fx.slowness, duration, 2, false, true, true));
                }
            }
            ring_particles(host, &ctx, spell.range(tier), px.snowflake);
            ctx.sound(host, "minecraft:block.powder_snow.break", 0.6);
        }
        Spell::Gust => {
            let [lx, _, lz] = ctx.flat_look();
            for e in ctx.targets(host, 6.0, Some(0.4)) {
                hurt(host, &ctx, e, power);
                let push = 1.2 + 0.3 * tier as f64;
                e.push(host, [lx * push, 0.5 + 0.1 * tier as f64, lz * push]);
            }
            cone_particles(host, &ctx, 6.0, px.cloud);
            ctx.sound(host, "minecraft:entity.breeze.wind_burst", 0.9);
        }
        Spell::ChainLightning => chain_lightning(host, &ctx, spell, tier, power),
        Spell::Heal => {
            if let Some(living) = host.living(ctx.entity) {
                living.heal(host, power);
            }
            ctx.particles(host, px.heart, 6, 0.5);
            ctx.sound(host, "minecraft:block.amethyst_block.chime", 1.4);
        }
        Spell::Entangle => {
            if let Some((target, at)) = ray(host, &ctx, spell.range(tier), px.happy) {
                hurt(host, &ctx, target, power);
                if let Some(living) = host.living(target) {
                    living.add_effect(host, &ActiveEffect::new(fx.slowness, duration, 6, false, true, true));
                    living.add_effect(host, &ActiveEffect::new(fx.weakness, duration, 0, false, true, true));
                }
                ctx.particles_at(host, px.happy, at, 20, 0.6);
            }
            ctx.sound(host, "minecraft:block.big_dripleaf.tilt_down", 0.7);
        }
        Spell::Blink => blink(host, &ctx, spell.range(tier), px.portal),
        Spell::ManaShield => {
            ctx.effect(host, fx.absorption, duration, (tier as i32 - 1).max(0));
            ctx.particles(host, px.enchant, 40, 0.8);
            ctx.sound(host, "minecraft:block.beacon.activate", 1.5);
        }
        Spell::LifeDrain => {
            if let Some((target, at)) = ray(host, &ctx, spell.range(tier), px.witch) {
                if hurt(host, &ctx, target, power)
                    && let Some(living) = host.living(ctx.entity)
                {
                    living.heal(host, power * 0.5);
                }
                ctx.particles_at(host, px.soul, at, 10, 0.4);
            }
            ctx.sound(host, "minecraft:entity.vex.charge", 0.7);
        }
        Spell::WitherBolt => {
            if let Some((target, at)) = ray(host, &ctx, spell.range(tier), px.smoke) {
                hurt(host, &ctx, target, power);
                if let Some(living) = host.living(target) {
                    living.add_effect(host, &ActiveEffect::new(fx.wither, duration, (tier as i32 - 1) / 2, false, true, true));
                }
                ctx.particles_at(host, px.soul, at, 10, 0.4);
            }
            ctx.sound(host, "minecraft:entity.wither.shoot", 1.2);
        }
        Spell::Smite => {
            if let Some((target, at)) = ray(host, &ctx, spell.range(tier), px.end_rod) {
                let undead = target.kind(host).map(|k| k.id(host)).is_some_and(|id| is_undead(&id));
                ctx.level.strike_lightning(host, at, true);
                hurt(host, &ctx, target, if undead { power * 2.0 } else { power });
                ctx.particles_at(host, px.end_rod, at, 20, 0.6);
            }
        }
        Spell::Sanctuary => {
            let r = spell.range(tier);
            let [x, y, z] = ctx.pos;
            let allies = ctx.level.entities_in(host, [x - r, y - 2.0, z - r], [x + r, y + 3.0, z + r]).unwrap_or_default();
            for e in allies {
                let is_player = e.kind(host).is_some_and(|k| k.id(host) == "minecraft:player");
                if !is_player {
                    continue;
                }
                if let Some(living) = host.living(e) {
                    living.add_effect(host, &ActiveEffect::new(fx.regeneration, duration, 1, false, true, true));
                    living.add_effect(host, &ActiveEffect::new(fx.resistance, duration, 0, false, true, true));
                }
            }
            ring_particles(host, &ctx, r, px.end_rod);
            ctx.sound(host, "minecraft:block.beacon.power_select", 1.2);
        }
    }
}

/// Hurts `target` with magic as the caster. True when the hit landed.
fn hurt(host: &mut dyn ServerHost, ctx: &Ctx, target: EntityRef, damage: f32) -> bool {
    target.hurt(host, MAGIC, damage, Some(ctx.entity), Some(ctx.entity)) == Some(true)
}

/// The first living, non-player entity along the caster's aim within `range`, stopped by
/// blocks. Draws a particle trail to it (or to where the ray ended).
fn ray(host: &mut dyn ServerHost, ctx: &Ctx, range: f64, trail: ParticleKey) -> Option<(EntityRef, [f64; 3])> {
    let from = ctx.eye();
    let mut to = [from[0] + ctx.look[0] * range, from[1] + ctx.look[1] * range, from[2] + ctx.look[2] * range];
    if let Some(hit) = ctx.level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None)
        && !hit.miss
    {
        to = hit.location;
    }
    let hit = ctx
        .level
        .ray_trace_entities(host, from, to, 0.3, Some(ctx.entity))
        .unwrap_or_default()
        .into_iter()
        .find(|h| {
            host.living(h.entity).is_some()
                && !h.entity.kind(host).is_some_and(|k| k.id(host) == "minecraft:player")
        });
    let end = hit.as_ref().map_or(to, |h| h.location);
    trail_particles(host, ctx, from, end, trail);
    hit.map(|h| (h.entity, h.location))
}

/// Where the caster's aim meets a block within `range`.
fn ray_point(host: &dyn ServerHost, ctx: &Ctx, range: f64) -> Option<[f64; 3]> {
    let from = ctx.eye();
    let to = [from[0] + ctx.look[0] * range, from[1] + ctx.look[1] * range, from[2] + ctx.look[2] * range];
    let hit = ctx.level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None)?;
    (!hit.miss).then_some(hit.location)
}

/// Living, non-player entities within `radius` of a point.
fn around(host: &dyn ServerHost, ctx: &Ctx, at: [f64; 3], radius: f64) -> Vec<EntityRef> {
    let [x, y, z] = at;
    ctx.level
        .entities_in(host, [x - radius, y - radius, z - radius], [x + radius, y + radius, z + radius])
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            e.id() != ctx.entity.id()
                && host.living(*e).is_some()
                && !e.kind(host).is_some_and(|k| k.id(host) == "minecraft:player")
        })
        .collect()
}

fn chain_lightning(host: &mut dyn ServerHost, ctx: &Ctx, spell: Spell, tier: u8, power: f32) {
    let Some(px) = registry::particles() else { return };
    let Some((first, at)) = ray(host, ctx, spell.range(tier), px.spark) else {
        ctx.sound(host, "minecraft:entity.lightning_bolt.thunder", 2.0);
        return;
    };
    ctx.level.strike_lightning(host, at, true);
    let mut hit = vec![first.id()];
    let (mut current, mut from, mut damage) = (first, at, power);
    hurt(host, ctx, current, damage);
    for _ in 0..Spell::chain_jumps(tier) {
        let next = around(host, ctx, from, 6.0).into_iter().find(|e| !hit.contains(&e.id()));
        let Some(next) = next else { break };
        let Some(pos) = next.position(host).map(|[x, y, z]| [x, y + 1.0, z]) else { break };
        trail_particles(host, ctx, from, pos, px.spark);
        damage *= 0.8;
        hurt(host, ctx, next, damage);
        hit.push(next.id());
        (current, from) = (next, pos);
    }
    let _ = current;
}

fn blink(host: &mut dyn ServerHost, ctx: &Ctx, range: f64, particle: ParticleKey) {
    let from = ctx.eye();
    let to = [from[0] + ctx.look[0] * range, from[1] + ctx.look[1] * range, from[2] + ctx.look[2] * range];
    let mut dest = to;
    if let Some(hit) = ctx.level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None)
        && !hit.miss
    {
        // Stop a little short of the wall.
        dest = [hit.location[0] - ctx.look[0] * 0.7, hit.location[1] - ctx.look[1] * 0.7, hit.location[2] - ctx.look[2] * 0.7];
    }
    let feet = [dest[0], dest[1] - 1.5, dest[2]];
    ctx.particles(host, particle, 30, 0.5);
    if ctx.entity.teleport_to(host, feet, None) {
        ctx.particles_at(host, particle, [feet[0], feet[1] + 1.0, feet[2]], 30, 0.5);
        ctx.level.play_sound(host, "minecraft:entity.enderman.teleport", feet, mod_api::SoundSource::Players, 1.0, 1.2);
    }
}

/// Particles along a segment, one every half block.
fn trail_particles(host: &mut dyn ServerHost, ctx: &Ctx, from: [f64; 3], to: [f64; 3], key: ParticleKey) {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let steps = (len * 2.0).ceil().min(80.0) as i32;
    // Start 1.5 blocks out, so the trail doesn't fill the caster's own view.
    let skip = (3.0 / (len.max(0.01) * 2.0) * steps as f64).ceil() as i32;
    for i in skip.max(1)..=steps {
        let t = i as f64 / steps as f64;
        ctx.particles_at(host, key, [from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t], 1, 0.0);
    }
}

/// Particles filling the cone in front of the caster.
fn cone_particles(host: &mut dyn ServerHost, ctx: &Ctx, range: f64, key: ParticleKey) {
    let [lx, _, lz] = ctx.flat_look();
    let [x, y, z] = ctx.pos;
    for step in 1..=(range as i32) {
        let d = step as f64;
        ctx.particles_at(host, key, [x + lx * d, y + 1.0, z + lz * d], 3 + step, 0.25 * d);
    }
}

/// A ring of particles around the caster.
fn ring_particles(host: &mut dyn ServerHost, ctx: &Ctx, radius: f64, key: ParticleKey) {
    let [x, y, z] = ctx.pos;
    for i in 0..32 {
        let a = i as f64 / 32.0 * std::f64::consts::TAU;
        ctx.particles_at(host, key, [x + a.cos() * radius, y + 0.5, z + a.sin() * radius], 2, 0.1);
    }
}
