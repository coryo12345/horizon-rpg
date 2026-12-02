//! Spells in the world. Targeted spells are hitscan rays (they can't grief terrain or miss on
//! lag), drawn with particle trails; area spells use the same target search as abilities.
use super::abilities::Ctx;
use super::pulses::{self, Pulse};
use super::registry;
use crate::rpg::magic::Spell;
use mod_api::{
    ActiveEffect, ClipBlock, ClipFluid, EntityRef, ParticleKey, PlayerRef,
    ServerHost,
};

/// The damage type spells deal: magic, as the caster's.
const MAGIC: &str = "minecraft:indirect_magic";

/// Undead take double from Smite.
pub(crate) fn is_undead(kind: &str) -> bool {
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
                // A show of a blast only: the spell itself picks who burns, so no villager,
                // pet or caster is caught in it.
                ctx.particles_at(host, px.explosion, at, 1, 0.0);
                ctx.level.play_sound(host, "minecraft:entity.generic.explode", at, mod_api::SoundSource::Players, 1.0, 1.1);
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
        Spell::Blizzard => {
            let at = ray(host, &ctx, spell.range(tier), px.snowflake).map(|(_, at)| at).or_else(|| ray_point(host, &ctx, spell.range(tier)));
            if let Some(at) = at {
                let radius = Spell::blizzard_radius(tier);
                for e in around(host, &ctx, at, radius) {
                    hurt(host, &ctx, e, power);
                    e.set_ticks_frozen(host, 240);
                    if let Some(living) = host.living(e) {
                        living.add_effect(host, &ActiveEffect::new(fx.slowness, duration, 2, false, true, true));
                    }
                }
                for h in 0..4 {
                    ctx.particles_at(host, px.snowflake, [at[0], at[1] + 0.5 + h as f64, at[2]], 30, radius * 0.6);
                }
                ctx.level.play_sound(host, "minecraft:entity.player.hurt_freeze", at, mod_api::SoundSource::Players, 1.2, 0.7);
            }
        }
        Spell::Tempest => {
            let mut foes: Vec<(f64, EntityRef)> = around(host, &ctx, ctx.pos, spell.range(tier))
                .into_iter()
                .filter_map(|e| {
                    let [x, _, z] = e.position(host)?;
                    Some((((x - ctx.pos[0]).powi(2) + (z - ctx.pos[2]).powi(2)).sqrt(), e))
                })
                .collect();
            foes.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, e) in foes.into_iter().take(spell.max_targets(tier)) {
                if let Some(at) = e.position(host) {
                    ctx.level.strike_lightning(host, at, true);
                    hurt(host, &ctx, e, power);
                    ctx.particles_at(host, px.spark, [at[0], at[1] + 1.0, at[2]], 16, 0.5);
                }
            }
            ctx.sound(host, "minecraft:entity.lightning_bolt.thunder", 1.4);
        }
        Spell::Rejuvenate => {
            let r = spell.range(tier);
            let [x, y, z] = ctx.pos;
            for e in ctx.level.entities_in(host, [x - r, y - 2.0, z - r], [x + r, y + 3.0, z + r]).unwrap_or_default() {
                if !e.kind(host).is_some_and(|k| k.id(host) == "minecraft:player") {
                    continue;
                }
                if let Some(living) = host.living(e) {
                    living.heal(host, power);
                    living.add_effect(host, &ActiveEffect::new(fx.regeneration, duration, 0, false, true, true));
                }
                if let Some(p) = e.position(host) {
                    ctx.particles_at(host, px.happy, [p[0], p[1] + 1.0, p[2]], 12, 0.5);
                }
            }
            ctx.sound(host, "minecraft:block.azalea_leaves.place", 0.8);
        }
        Spell::ArcaneBarrage => {
            let mut foes: Vec<(f64, EntityRef)> = ctx
                .targets(host, spell.range(tier), Some(0.5))
                .into_iter()
                .filter_map(|e| {
                    let [x, _, z] = e.position(host)?;
                    Some((((x - ctx.pos[0]).powi(2) + (z - ctx.pos[2]).powi(2)).sqrt(), e))
                })
                .collect();
            foes.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, e) in foes.into_iter().take(spell.max_targets(tier)) {
                if let Some([x, y, z]) = e.position(host) {
                    trail_particles(host, &ctx, ctx.eye(), [x, y + 1.0, z], px.enchant);
                    hurt(host, &ctx, e, power);
                    ctx.particles_at(host, px.witch, [x, y + 1.0, z], 6, 0.3);
                }
            }
            ctx.sound(host, "minecraft:block.amethyst_block.resonate", 1.6);
        }
        Spell::ShadowStep => shadow_step(host, &ctx, spell, tier, power),
        Spell::SoulSwap => soul_swap(host, &ctx, spell, tier, power),
        Spell::SpectralSteed => {
            // A nightmare as strong as the spell's tier, for as long as it lasts.
            let mut steed = crate::rpg::mounts::Mount::new(crate::rpg::mounts::Breed::Nightmare, &mut super::session::lock().rng);
            steed.tier = tier.clamp(1, crate::rpg::mounts::MAX_TIER);
            steed.name = "Spectral Steed".into();
            if let Some(entity) = super::mounts::call(host, ctx.player, steed, false) {
                if let Some(e) = host.entity(entity)
                    && let Some(living) = host.living(e)
                {
                    living.add_effect(host, &mod_api::ActiveEffect::new(fx.invisibility, spell.duration_ticks(tier), 0, false, false, false));
                    living.add_effect(host, &mod_api::ActiveEffect::new(fx.fire_resistance, spell.duration_ticks(tier), 0, false, false, false));
                }
                ctx.particles(host, px.soul, 30, 0.8);
                super::pulses::schedule(host, ctx.level, spell.duration_ticks(tier) as u64, super::pulses::Pulse::Dismiss { entity });
            }
        }
        Spell::Meteor | Spell::GravityWell => {
            let range = spell.range(tier);
            let trail = if spell == Spell::Meteor { px.flame } else { px.portal };
            let Some(at) = ray(host, &ctx, range, trail).map(|(_, at)| at).or_else(|| ray_point(host, &ctx, range)) else { return };
            let (player, radius) = (ctx.player.uuid(), spell.area_radius(tier));
            let pulse = if spell == Spell::Meteor {
                Pulse::Meteor { player, at, power, radius, step: 0 }
            } else {
                Pulse::Well { player, at, radius, power, left: spell.pulses(tier) }
            };
            pulses::schedule(host, ctx.level, 0, pulse);
        }
        Spell::GlacialSpike => {
            let dir = ctx.flat_look();
            let left = (spell.range(tier) / 1.5).ceil() as u32;
            pulses::schedule(host, ctx.level, 0, Pulse::Spikes { player: ctx.player.uuid(), pos: ctx.pos, dir, power, slow: duration, left, hit: Vec::new() });
            ctx.sound(host, "minecraft:entity.player.hurt_freeze", 1.4);
        }
        Spell::BallLightning => {
            let [ex, ey, ez] = ctx.eye();
            let [lx, ly, lz] = ctx.look;
            let pos = [ex + lx, ey + ly, ez + lz];
            pulses::schedule(host, ctx.level, 0, Pulse::Orb { player: ctx.player.uuid(), pos, dir: ctx.look, power, left: spell.pulses(tier) });
            ctx.sound(host, "minecraft:item.trident.thunder", 1.6);
        }
        Spell::CallOfTheWild => {
            pulses::schedule(host, ctx.level, 0, Pulse::Wolves { player: ctx.player.uuid(), count: Spell::wolves(tier), life: duration, tier });
        }
        Spell::Consecrate => {
            let pulse = Pulse::Hallow { player: ctx.player.uuid(), at: ctx.pos, radius: spell.area_radius(tier), power, left: spell.pulses(tier) };
            pulses::schedule(host, ctx.level, 0, pulse);
            ctx.sound(host, "minecraft:block.bell.use", 0.8);
        }
        Spell::Radiance => {
            let r = spell.range(tier);
            for e in around(host, &ctx, ctx.pos, r) {
                let undead = e.kind(host).map(|k| k.id(host)).is_some_and(|id| is_undead(&id));
                hurt(host, &ctx, e, if undead { power * 2.0 } else { power });
            }
            if let Some(living) = host.living(ctx.entity) {
                living.heal(host, power * 0.5);
            }
            ring_particles(host, &ctx, r, px.end_rod);
            ctx.particles(host, px.end_rod, 20, 0.8);
            ctx.sound(host, "minecraft:block.beacon.activate", 1.8);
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

/// Shadow Step: appear behind the target, strike it, and stay unseen for a moment.
fn shadow_step(host: &mut dyn ServerHost, ctx: &Ctx, spell: Spell, tier: u8, power: f32) {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    let Some((target, _)) = ray(host, ctx, spell.range(tier), px.smoke) else {
        ctx.sound(host, "minecraft:entity.enderman.ambient", 1.4);
        return;
    };
    let Some([tx, ty, tz]) = target.position(host) else { return };
    let (dx, dz) = (tx - ctx.pos[0], tz - ctx.pos[2]);
    let d = (dx * dx + dz * dz).sqrt().max(0.01);
    let (ux, uz) = (dx / d, dz / d);
    // Behind the target if there's room there, else just short of it.
    let behind = [tx + ux * 1.5, ty, tz + uz * 1.5];
    let blocked = ctx
        .level
        .clip(host, [tx, ty + 1.0, tz], [behind[0], ty + 1.0, behind[2]], ClipBlock::Collider, ClipFluid::None)
        .is_some_and(|h| !h.miss);
    let dest = if blocked { [tx - ux * 1.2, ty, tz - uz * 1.2] } else { behind };
    // Face the target: yaw from the destination towards it.
    let yaw = ((tz - dest[2]).atan2(tx - dest[0]).to_degrees() - 90.0) as f32;
    ctx.particles(host, px.smoke, 20, 0.4);
    if ctx.entity.teleport_to(host, dest, Some([yaw, 10.0])) {
        hurt(host, ctx, target, power);
        ctx.effect(host, fx.invisibility, spell.duration_ticks(tier), 0);
        ctx.particles_at(host, px.smoke, [dest[0], dest[1] + 1.0, dest[2]], 20, 0.4);
        ctx.level.play_sound(host, "minecraft:entity.enderman.teleport", dest, mod_api::SoundSource::Players, 0.8, 0.6);
    }
}

/// Soul Swap: trade places with the target; it's left blind and slowed.
fn soul_swap(host: &mut dyn ServerHost, ctx: &Ctx, spell: Spell, tier: u8, power: f32) {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    let Some((target, _)) = ray(host, ctx, spell.range(tier), px.portal) else {
        ctx.sound(host, "minecraft:entity.enderman.ambient", 1.4);
        return;
    };
    let Some(there) = target.position(host) else { return };
    let here = ctx.pos;
    // Arrive facing where the target now stands.
    let yaw = ((here[2] - there[2]).atan2(here[0] - there[0]).to_degrees() - 90.0) as f32;
    if !ctx.entity.teleport_to(host, there, Some([yaw, 0.0])) {
        return;
    }
    target.teleport_to(host, here, None);
    hurt(host, ctx, target, power);
    if let Some(living) = host.living(target) {
        let d = spell.duration_ticks(tier);
        living.add_effect(host, &ActiveEffect::new(fx.blindness, d, 0, false, true, true));
        living.add_effect(host, &ActiveEffect::new(fx.slowness, d, 1, false, true, true));
    }
    for p in [here, there] {
        ctx.particles_at(host, px.portal, [p[0], p[1] + 1.0, p[2]], 30, 0.4);
        ctx.particles_at(host, px.soul, [p[0], p[1] + 1.0, p[2]], 8, 0.3);
        ctx.level.play_sound(host, "minecraft:entity.enderman.teleport", p, mod_api::SoundSource::Players, 0.8, 0.8);
    }
}

/// Hurts `target` with magic as the caster. True when the hit landed.
pub(crate) fn hurt(host: &mut dyn ServerHost, ctx: &Ctx, target: EntityRef, damage: f32) -> bool {
    target.hurt(host, MAGIC, damage, Some(ctx.entity), Some(ctx.entity)) == Some(true)
}

/// The first foe along the caster's aim within `range`, stopped by
/// blocks. Draws a particle trail to it (or to where the ray ended).
pub(crate) fn ray(host: &mut dyn ServerHost, ctx: &Ctx, range: f64, trail: ParticleKey) -> Option<(EntityRef, [f64; 3])> {
    let (to, hits) = aim(host, ctx, range);
    let hit = hits.into_iter().next();
    let end = hit.map_or(to, |(_, at)| at);
    trail_particles(host, ctx, ctx.eye(), end, trail);
    hit
}

/// Every living, non-player entity along the caster's aim within `range` (stopped by blocks),
/// nearest first, with a trail drawn the whole way.
pub(crate) fn line(host: &mut dyn ServerHost, ctx: &Ctx, range: f64, trail: ParticleKey) -> Vec<(EntityRef, [f64; 3])> {
    let (to, hits) = aim(host, ctx, range);
    trail_particles(host, ctx, ctx.eye(), to, trail);
    hits
}

/// Where the aim ends (a block or full range), and the foes along it.
fn aim(host: &dyn ServerHost, ctx: &Ctx, range: f64) -> ([f64; 3], Vec<(EntityRef, [f64; 3])>) {
    let from = ctx.eye();
    let mut to = [from[0] + ctx.look[0] * range, from[1] + ctx.look[1] * range, from[2] + ctx.look[2] * range];
    if let Some(hit) = ctx.level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None)
        && !hit.miss
    {
        to = hit.location;
    }
    let hits = ctx
        .level
        .ray_trace_entities(host, from, to, 0.3, Some(ctx.entity))
        .unwrap_or_default()
        .into_iter()
        .filter(|h| super::abilities::is_foe(host, h.entity))
        .map(|h| (h.entity, h.location))
        .collect();
    (to, hits)
}

/// Where the caster's aim meets a block within `range`.
pub(crate) fn ray_point(host: &dyn ServerHost, ctx: &Ctx, range: f64) -> Option<[f64; 3]> {
    let from = ctx.eye();
    let to = [from[0] + ctx.look[0] * range, from[1] + ctx.look[1] * range, from[2] + ctx.look[2] * range];
    let hit = ctx.level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None)?;
    (!hit.miss).then_some(hit.location)
}

/// Foes (see `abilities::is_foe`) within `radius` of a point.
pub(crate) fn around(host: &dyn ServerHost, ctx: &Ctx, at: [f64; 3], radius: f64) -> Vec<EntityRef> {
    let [x, y, z] = at;
    ctx.level
        .entities_in(host, [x - radius, y - radius, z - radius], [x + radius, y + radius, z + radius])
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.id() != ctx.entity.id() && super::abilities::is_foe(host, *e))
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
