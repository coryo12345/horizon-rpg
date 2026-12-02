//! Abilities in the world: client requests, validation through the core, and each ability's
//! effects (movement, strikes, buffs, area harvests, tree felling).
use super::log::rpg_warn;
use super::pulses::{self, Pulse};
use super::registry;
use super::session::{self, Notice, PendingSpawn};
use crate::rpg::abilities::{Ability, TOTAL_SLOTS};
use crate::rpg::actions::{self, Action, Activated};
use crate::rpg::skills::Skill;
use crate::rpg::net::Request;
use crate::rpg::skills::sources;
use crate::rpg::targeting;
use crate::rpg::util::blockstate::ParsedState;
use mod_api::{
    ActiveEffect, BlockUpdateFlags, Compound, EffectKey, Tag, EntityRef, LevelRef, ParticleKey, ParticleOptions, PlayerRef,
    ServerHost, SoundSource,
};
use std::cell::Cell;
use std::collections::{HashSet, VecDeque};

/// Handles one request from a client.
pub fn on_request(host: &mut dyn ServerHost, player: PlayerRef, request: Request) {
    match request {
        Request::UseSlot { slot } => use_slot(host, player, slot as usize),
        Request::Dialogue { .. } | Request::AbandonQuest { .. } | Request::PinQuest { .. } | Request::Buy { .. } | Request::Sell { .. } | Request::CallArtifacts => {}
        Request::BarPage { page } => edit_bar(player, |profile| profile.bar.set_page(page as usize)),
        Request::SetSlot { slot, action } => edit_bar(player, |profile| {
            if let Some(key) = &action
                && !Action::parse(key).is_some_and(|a| a.available(profile))
            {
                return;
            }
            if let Some(key) = &action {
                profile.bar.remove(key);
            }
            profile.bar.set(slot as usize, action);
        }),
        Request::ToggleAction { action } => {
            let mut full = false;
            edit_bar(player, |profile| {
            if profile.bar.contains(&action) {
                profile.bar.remove(&action);
            } else if Action::parse(&action).is_some_and(|a| a.available(profile))
                && profile.bar.assign(&action).is_none()
            {
                full = true;
            }
            });
            if full {
                let msg = "Your bar is full. Click an equipped entry to remove it first.".to_string();
                session::lock().notify(player.uuid(), Notice::Refused(msg));
            }
        }
    }
}

fn edit_bar(player: PlayerRef, edit: impl FnOnce(&mut crate::rpg::profile::PlayerProfile)) {
    let mut sessions = session::lock();
    if let Some(s) = sessions.players.get_mut(&player.uuid()) {
        edit(&mut s.profile);
        s.dirty = true;
    }
}

/// The game time in the player's level.
fn now(host: &dyn ServerHost, player: PlayerRef) -> u64 {
    player.level(host).and_then(|l| l.game_time(host)).unwrap_or(0).max(0) as u64
}

fn use_slot(host: &mut dyn ServerHost, player: PlayerRef, slot: usize) {
    if slot >= TOTAL_SLOTS || matches!(player.game_mode(host), Some(mod_api::GameMode::Spectator)) {
        return;
    }
    let now = now(host, player);
    let uuid = player.uuid();
    let result = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&uuid) else { return };
        let result = actions::activate(&mut s.profile, &mut s.mana, slot, now);
        match result {
            Ok(Activated::Ability { ability, until, .. }) => {
                s.profile.cooldowns.prune(now);
                s.dirty = true;
                if until > now {
                    s.end_buff(ability);
                    s.buffs.push((ability, until));
                }
            }
            Ok(Activated::Spell { mana_spent, .. }) => {
                s.profile.cooldowns.prune(now);
                s.dirty = true;
                s.mana_dirty = true;
                let xp = sources::magic_xp(mana_spent);
                drop(sessions);
                session::lock().grant_xp(uuid, Skill::Magic, xp);
            }
            Err(_) => {}
        }
        result
    };
    match result {
        Err(e) => session::lock().notify(uuid, Notice::Refused(e.message())),
        Ok(Activated::Ability { ability, level, until }) => {
            apply(host, player, ability, level, (until - now) as i32);
        }
        Ok(Activated::Spell { spell, tier, magic_level, .. }) => {
            let boost = session::lock().players.get(&uuid).map_or(0.0, |s| s.gear.spell_power);
            super::spells::cast(host, player, spell, tier, magic_level, boost);
        }
    }
}

/// The world effects of an ability.
fn apply(host: &mut dyn ServerHost, player: PlayerRef, ability: Ability, level: u32, duration: i32) {
    let Some(ctx) = Ctx::new(host, player) else { return };
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    match ability {
        Ability::Leap => {
            let [x, _, z] = ctx.flat_look();
            player.set_velocity(host, [x * 1.1, 0.85, z * 1.1]);
            ctx.particles(host, px.cloud, 12, 0.3);
            ctx.sound(host, "minecraft:entity.breeze.jump", 1.0);
        }
        Ability::Dash => {
            let [x, _, z] = ctx.flat_look();
            player.set_velocity(host, [x * 2.3, 0.18, z * 2.3]);
            ctx.particles(host, px.poof, 16, 0.4);
            ctx.sound(host, "minecraft:entity.breeze.wind_burst", 1.3);
        }
        Ability::SuperBreaker | Ability::GigaDrill => {
            ctx.effect(host, fx.haste, duration, 2);
            ctx.particles(host, px.crit, 20, 0.6);
            ctx.sound(host, "minecraft:block.beacon.power_select", 1.6);
        }
        Ability::TreeFeller => {
            ctx.particles(host, px.happy, 12, 0.6);
            ctx.sound(host, "minecraft:item.axe.strip", 0.8);
        }
        Ability::Berserk => {
            ctx.effect(host, fx.strength, duration, 1);
            ctx.effect(host, fx.speed, duration, 1);
            ctx.particles(host, px.angry, 8, 0.6);
            ctx.sound(host, "minecraft:entity.ravager.roar", 1.4);
        }
        Ability::ShieldWall => {
            ctx.effect(host, fx.resistance, duration, 1);
            ctx.effect(host, fx.absorption, duration, 1);
            ctx.particles(host, px.enchant, 30, 0.8);
            ctx.sound(host, "minecraft:item.armor.equip_netherite", 0.9);
        }
        Ability::BladeFlurry => {
            let hits = ctx.strike(host, 4.0, Some(0.2), ability.damage(level));
            for at in hits {
                ctx.particles_at(host, px.sweep, at, 1, 0.0);
            }
            ctx.sound(host, "minecraft:entity.player.attack.sweep", 0.9);
        }
        Ability::SkullSplitter => {
            let hits = ctx.strike(host, 3.5, None, ability.damage(level));
            for &at in &hits {
                ctx.particles_at(host, px.crit, at, 10, 0.4);
            }
            for e in ctx.targets(host, 3.5, None) {
                if let Some(living) = host.living(e) {
                    living.add_effect(host, &ActiveEffect::new(fx.slowness, 60, 1, false, true, true));
                }
            }
            ctx.sound(host, "minecraft:entity.player.attack.crit", 0.7);
        }
        Ability::Volley => volley(host, &ctx, level),
        Ability::BountifulHarvest => harvest(host, &ctx),
        Ability::Lunge => {
            let [x, _, z] = ctx.flat_look();
            player.set_velocity(host, [x * 1.6, 0.2, z * 1.6]);
            for at in ctx.strike(host, 4.5, Some(0.5), ability.damage(level)) {
                ctx.particles_at(host, px.sweep, at, 1, 0.0);
            }
            ctx.sound(host, "minecraft:entity.player.attack.sweep", 1.3);
        }
        Ability::HurlAxe => {
            if let Some((target, at)) = super::spells::ray(host, &ctx, 16.0, px.crit) {
                if target.hurt(host, "minecraft:player_attack", ability.damage(level), Some(ctx.entity), Some(ctx.entity)) == Some(true) {
                    let [lx, _, lz] = ctx.flat_look();
                    target.push(host, [lx * 0.8, 0.3, lz * 0.8]);
                }
                ctx.particles_at(host, px.crit, at, 12, 0.3);
            }
            ctx.sound(host, "minecraft:item.trident.throw", 0.8);
        }
        Ability::PiercingShot => {
            for (target, at) in super::spells::line(host, &ctx, 32.0, px.crit) {
                target.hurt(host, "minecraft:arrow", ability.damage(level), Some(ctx.entity), Some(ctx.entity));
                ctx.particles_at(host, px.crit, at, 8, 0.3);
            }
            ctx.sound(host, "minecraft:item.crossbow.shoot", 0.6);
        }
        Ability::Shockwave => {
            let damage = ability.damage(level);
            for e in ctx.targets(host, 4.0, None) {
                e.hurt(host, "minecraft:player_attack", damage, Some(ctx.entity), Some(ctx.entity));
                if let Some([ex, _, ez]) = e.position(host) {
                    let (dx, dz) = (ex - ctx.pos[0], ez - ctx.pos[2]);
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    e.push(host, [dx / d * 1.2, 0.5, dz / d * 1.2]);
                }
                if let Some(living) = host.living(e) {
                    living.add_effect(host, &ActiveEffect::new(fx.slowness, 60, 1, false, true, true));
                }
            }
            for i in 0..24 {
                let a = i as f64 / 24.0 * std::f64::consts::TAU;
                ctx.particles_at(host, px.poof, [ctx.pos[0] + a.cos() * 2.5, ctx.pos[1] + 0.2, ctx.pos[2] + a.sin() * 2.5], 2, 0.2);
            }
            ctx.sound(host, "minecraft:item.mace.smash_ground_heavy", 1.0);
        }
        Ability::SecondWind => {
            if let Some(living) = host.living(ctx.entity) {
                living.heal(host, Ability::second_wind_heal(level));
            }
            ctx.effect(host, fx.regeneration, 100, 0);
            ctx.particles(host, px.heart, 8, 0.6);
            ctx.sound(host, "minecraft:entity.player.levelup", 1.6);
        }
        Ability::BlastMining => {
            match super::spells::ray_point(host, &ctx, 8.0) {
                Some(at) => blast(host, &ctx, at, Ability::blast_radius(level)),
                None => {
                    ctx.particles(host, px.smoke, 6, 0.4);
                    let msg = "No rock in reach to blast.".to_string();
                    session::lock().notify(player.uuid(), Notice::Refused(msg));
                }
            }
        }
        Ability::GreenThumb => grow(host, &ctx, Ability::growth_stages(level)),
        Ability::Whirlwind => {
            for i in 0..Ability::WHIRLWIND_SPINS {
                pulses::schedule(host, ctx.level, i as u64 * 6, Pulse::Spin { player: player.uuid(), damage: ability.damage(level) });
            }
        }
        Ability::Execute => execute(host, &ctx, level),
        Ability::ArrowRain => {
            let at = super::spells::ray(host, &ctx, 32.0, px.crit).map(|(_, at)| at).or_else(|| super::spells::ray_point(host, &ctx, 32.0));
            match at {
                Some(at) => {
                    // Each of the waves strikes every foe under it.
                    let damage = ability.damage(level) * 0.6;
                    let arrows = Ability::arrow_rain_arrows(level);
                    let pulse = Pulse::ArrowWave { player: player.uuid(), at, arrows, damage, left: Ability::ARROW_RAIN_WAVES };
                    pulses::schedule(host, ctx.level, 0, pulse);
                    ctx.sound(host, "minecraft:item.crossbow.loading_end", 0.8);
                }
                None => refuse(player, "Nothing in sight to rain arrows on."),
            }
        }
        Ability::GroundPound => {
            let [x, _, z] = ctx.flat_look();
            player.set_velocity(host, [x * 0.3, 1.2, z * 0.3]);
            ctx.particles(host, px.cloud, 12, 0.3);
            ctx.sound(host, "minecraft:entity.breeze.jump", 0.7);
            pulses::schedule(host, ctx.level, 4, Pulse::Dive { player: player.uuid(), damage: ability.damage(level), tries: 15 });
        }
        Ability::RallyingCry => rally(host, &ctx, level),
        Ability::ClearCut => clear_cut(host, &ctx, Ability::clear_cut_radius(level)),
        Ability::Earthmover => match super::spells::ray_point(host, &ctx, 6.0) {
            Some(at) => earthmover(host, &ctx, at, Ability::earthmover_depth(level)),
            None => refuse(player, "No ground in reach to dig."),
        },
        Ability::Updraft => {
            let [x, _, z] = ctx.flat_look();
            player.set_velocity(host, [x * 0.3, 1.5, z * 0.3]);
            ctx.effect(host, fx.slow_falling, 140, 0);
            ctx.particles(host, px.cloud, 30, 0.6);
            ctx.sound(host, "minecraft:entity.breeze.wind_burst", 0.7);
        }
        Ability::Harpoon => {
            if let Some((target, _)) = super::spells::ray(host, &ctx, 20.0, px.crit)
                && let Some(p) = target.position(host)
            {
                target.hurt(host, "minecraft:player_attack", ability.damage(level), Some(ctx.entity), Some(ctx.entity));
                let d = [ctx.pos[0] - p[0], ctx.pos[1] - p[1], ctx.pos[2] - p[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.5);
                // Pulled about to the player's feet: stronger the further it is.
                let k = (len * 0.16).min(2.2);
                target.push(host, [d[0] / len * k, 0.35 + (d[1] / len * k).max(0.0), d[2] / len * k]);
                ctx.particles_at(host, px.crit, [p[0], p[1] + 1.0, p[2]], 10, 0.3);
            }
            ctx.sound(host, "minecraft:entity.fishing_bobber.retrieve", 0.7);
        }
        Ability::AnglersFortune => {
            ctx.effect(host, fx.luck, duration, 2);
            ctx.particles(host, px.happy, 16, 0.8);
            ctx.sound(host, "minecraft:entity.fishing_bobber.splash", 1.2);
        }
    }
}

fn refuse(player: PlayerRef, msg: &str) {
    session::lock().notify(player.uuid(), Notice::Refused(msg.to_string()));
}

/// Execute: a heavy chop at the nearest foe in front, tripled against the badly hurt.
fn execute(host: &mut dyn ServerHost, ctx: &Ctx, level: u32) {
    let Some(px) = registry::particles() else { return };
    let mut foes: Vec<(f64, EntityRef)> = ctx
        .targets(host, 3.5, Some(0.5))
        .into_iter()
        .filter_map(|e| {
            let [x, _, z] = e.position(host)?;
            Some(((x - ctx.pos[0]).powi(2) + (z - ctx.pos[2]).powi(2), e))
        })
        .collect();
    foes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(_, e)) = foes.first() else {
        ctx.sound(host, "minecraft:entity.player.attack.nodamage", 0.8);
        refuse(ctx.player, "No foe within reach to execute.");
        return;
    };
    let frac = host.living(e).and_then(|l| Some(l.health(host)? / l.max_health(host)?.max(1.0))).unwrap_or(1.0);
    let at = e.position(host).map(|[x, y, z]| [x, y + 1.0, z]);
    e.hurt(host, "minecraft:player_attack", Ability::execute_damage(level, frac), Some(ctx.entity), Some(ctx.entity));
    if let Some(at) = at {
        ctx.particles_at(host, px.crit, at, 20, 0.4);
        if frac < 1.0 / 3.0 {
            ctx.particles_at(host, px.angry, at, 6, 0.4);
            ctx.sound(host, "minecraft:item.mace.smash_air", 0.6);
        }
    }
    ctx.sound(host, "minecraft:entity.player.attack.crit", 0.7);
}

/// Rallying Cry: nearby players fight harder; foes around turn on the one who shouted.
fn rally(host: &mut dyn ServerHost, ctx: &Ctx, level: u32) {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return };
    let ticks = Ability::rally_ticks(level);
    let [x, y, z] = ctx.pos;
    for e in ctx.level.entities_in(host, [x - 10.0, y - 3.0, z - 10.0], [x + 10.0, y + 4.0, z + 10.0]).unwrap_or_default() {
        if !e.kind(host).is_some_and(|k| k.id(host) == "minecraft:player") {
            continue;
        }
        if let Some(living) = host.living(e) {
            living.add_effect(host, &ActiveEffect::new(fx.strength, ticks, 0, false, true, true));
            living.add_effect(host, &ActiveEffect::new(fx.speed, ticks, 0, false, true, true));
            living.add_effect(host, &ActiveEffect::new(fx.absorption, ticks, 1, false, true, true));
        }
        if let Some(p) = e.position(host) {
            ctx.particles_at(host, px.heart, [p[0], p[1] + 2.0, p[2]], 3, 0.3);
        }
    }
    let me = host.living(ctx.entity);
    for e in ctx.targets(host, 12.0, None) {
        if let Some(mob) = host.mob(e)
            && mob.set_target(host, me)
            && let Some(p) = e.position(host)
        {
            ctx.particles_at(host, px.angry, [p[0], p[1] + 2.0, p[2]], 2, 0.2);
        }
    }
    ctx.sound(host, "minecraft:item.goat_horn.sound.0", 1.0);
}

/// Clear Cut: break the wild leaves (never ones a player placed) around the player, as them.
fn clear_cut(host: &mut dyn ServerHost, ctx: &Ctx, radius: f64) {
    let centre = [ctx.pos[0].floor() as i32, ctx.pos[1].floor() as i32 + 1, ctx.pos[2].floor() as i32];
    let mut cut = 0;
    for [dx, dy, dz] in targeting::sphere(radius) {
        let pos = [centre[0] + dx, centre[1] + dy, centre[2] + dz];
        let Some(state) = ctx.level.block_state(host, pos) else { continue };
        let Some(name) = host.block_state_string(state) else { continue };
        if ParsedState::parse(&name).block.ends_with("_leaves") && name.contains("persistent=false") && ctx.player.destroy_block(host, pos, false) {
            cut += 1;
        }
    }
    if cut == 0 {
        refuse(ctx.player, "No wild leaves around you.");
        return;
    }
    if let Some(px) = registry::particles() {
        ctx.particles(host, px.happy, 20, radius * 0.5);
    }
    ctx.sound(host, "minecraft:block.azalea_leaves.break", 0.7);
}

/// Earthmover: bore a 3×3 tunnel of dirt, sand and gravel (Excavation blocks only) into
/// where the player looks, along the axis they face most.
fn earthmover(host: &mut dyn ServerHost, ctx: &Ctx, at: [f64; 3], depth: u32) {
    let look = ctx.look;
    let axis = (0..3).max_by(|&a, &b| look[a].abs().total_cmp(&look[b].abs())).unwrap_or(0);
    let step = if look[axis] < 0.0 { -1 } else { 1 };
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let start = [0, 1, 2].map(|i| (at[i] + look[i] * 0.5).floor() as i32);
    for d in 0..depth as i32 {
        for du in -1..=1 {
            for dv in -1..=1 {
                let mut pos = start;
                pos[axis] += d * step;
                pos[u] += du;
                pos[v] += dv;
                let Some(state) = ctx.level.block_state(host, pos) else { continue };
                let Some(name) = host.block_state_string(state) else { continue };
                if sources::block_xp(ParsedState::parse(&name).block).is_some_and(|xp| xp.skill == Skill::Excavation) {
                    ctx.player.destroy_block(host, pos, false);
                }
            }
        }
    }
    if let Some(px) = registry::particles() {
        ctx.particles_at(host, px.poof, start.map(|c| c as f64 + 0.5), 20, 0.8);
    }
    ctx.sound(host, "minecraft:block.gravel.break", 0.6);
}

/// Blast Mining: break the rock (Mining blocks only, so never a wall, chest or floor someone
/// built) in a ball where the player looks, as the player, so drops, XP and tools apply.
fn blast(host: &mut dyn ServerHost, ctx: &Ctx, at: [f64; 3], radius: f64) {
    // The ray stops on the face; step half a block in so the ball sits in the rock.
    let centre = [0, 1, 2].map(|i| (at[i] + ctx.look[i] * 0.5).floor() as i32);
    let [px, py, pz] = ctx.pos;
    for [dx, dy, dz] in targeting::sphere(radius) {
        let pos = [centre[0] + dx, centre[1] + dy, centre[2] + dz];
        // Never the ground the miner stands on: blasting at your feet shouldn't drop you.
        let under = (pos[1] as f64) < py
            && (pos[0] as f64) < px + 0.3
            && (pos[0] as f64) + 1.0 > px - 0.3
            && (pos[2] as f64) < pz + 0.3
            && (pos[2] as f64) + 1.0 > pz - 0.3;
        if under {
            continue;
        }
        let Some(state) = ctx.level.block_state(host, pos) else { continue };
        let Some(name) = host.block_state_string(state) else { continue };
        if sources::block_xp(ParsedState::parse(&name).block).is_some_and(|xp| xp.skill == Skill::Mining) {
            ctx.player.destroy_block(host, pos, false);
        }
    }
    let middle = centre.map(|v| v as f64 + 0.5);
    if let Some(px) = registry::particles() {
        ctx.particles_at(host, px.explosion, middle, 2, radius * 0.4);
        ctx.particles_at(host, px.smoke, middle, 30, radius * 0.6);
    }
    ctx.level.play_sound(host, "minecraft:entity.generic.explode", middle, SoundSource::Players, 1.0, 0.9);
}

/// Green Thumb: every crop within 4 blocks grows `stages` steps (never past grown).
fn grow(host: &mut dyn ServerHost, ctx: &Ctx, stages: u32) {
    let [px, py, pz] = ctx.pos.map(|v| v.floor() as i32);
    for dx in -4..=4 {
        for dz in -4..=4 {
            for dy in -1..=1 {
                let pos = [px + dx, py + dy, pz + dz];
                let Some(state) = ctx.level.block_state(host, pos) else { continue };
                let Some(name) = host.block_state_string(state) else { continue };
                let parsed = ParsedState::parse(&name);
                let Some(max) = sources::block_xp(parsed.block).and_then(|xp| xp.mature_age) else { continue };
                let Some(age) = parsed.prop_u32("age") else { continue };
                if age >= max {
                    continue;
                }
                let next = name.replace(&format!("age={age}"), &format!("age={}", (age + stages).min(max)));
                if let Some(id) = host.block_state_id(&next)
                    && ctx.level.set_block(host, pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS) == Ok(true)
                {
                    if let Some(p) = registry::particles() {
                        ctx.particles_at(host, p.happy, [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5], 3, 0.3);
                    }
                }
            }
        }
    }
    ctx.sound(host, "minecraft:item.bone_meal.use", 0.8);
}

/// Everything an ability needs to know about its user.
pub(crate) struct Ctx {
    pub player: PlayerRef,
    pub entity: EntityRef,
    pub level: LevelRef,
    pub pos: [f64; 3],
    pub look: [f64; 3],
}

impl Ctx {
    pub fn new(host: &dyn ServerHost, player: PlayerRef) -> Option<Self> {
        let entity = player.entity();
        Some(Self {
            player,
            entity,
            level: player.level(host)?,
            pos: entity.position(host)?,
            look: entity.view_vector(host)?,
        })
    }

    /// The look direction flattened onto the ground, unit length.
    pub fn flat_look(&self) -> [f64; 3] {
        let [x, _, z] = self.look;
        let len = (x * x + z * z).sqrt();
        if len < 1e-6 { [0.0, 0.0, 0.0] } else { [x / len, 0.0, z / len] }
    }

    pub fn eye(&self) -> [f64; 3] {
        [self.pos[0], self.pos[1] + 1.5, self.pos[2]]
    }

    pub fn effect(&self, host: &mut dyn ServerHost, key: EffectKey, ticks: i32, amplifier: i32) {
        if let Some(living) = host.living(self.entity) {
            living.add_effect(host, &ActiveEffect::new(key, ticks.max(1), amplifier, false, true, true));
        }
    }

    pub fn particles(&self, host: &mut dyn ServerHost, key: ParticleKey, count: i32, spread: f64) {
        let at = [self.pos[0], self.pos[1] + 1.0, self.pos[2]];
        self.particles_at(host, key, at, count, spread);
    }

    pub fn particles_at(&self, host: &mut dyn ServerHost, key: ParticleKey, at: [f64; 3], count: i32, spread: f64) {
        let opts = ParticleOptions::simple(key);
        self.level.send_particles(host, &opts, None, at, [spread, spread, spread], 0.02, count);
    }

    pub fn sound(&self, host: &mut dyn ServerHost, sound: &str, pitch: f32) {
        self.level.play_sound(host, sound, self.pos, SoundSource::Players, 1.0, pitch);
    }

    /// Living, non-player entities within `radius`; with `front`, only those in the half-space
    /// the player faces (dot product of flat look and direction above `front`).
    pub fn targets(&self, host: &dyn ServerHost, radius: f64, front: Option<f64>) -> Vec<EntityRef> {
        let [px, py, pz] = self.pos;
        let min = [px - radius, py - 1.0, pz - radius];
        let max = [px + radius, py + 3.0, pz + radius];
        let look = self.flat_look();
        let mut out = Vec::new();
        for e in self.level.entities_in(host, min, max).unwrap_or_default() {
            if e.id() == self.entity.id() || !is_foe(host, e) {
                continue;
            }
            let Some([ex, _, ez]) = e.position(host) else { continue };
            let (dx, dz) = (ex - px, ez - pz);
            let dist = (dx * dx + dz * dz).sqrt();
            if dist > radius {
                continue;
            }
            if let Some(min_dot) = front
                && dist > 0.5
                && (dx * look[0] + dz * look[2]) / dist < min_dot
            {
                continue;
            }
            out.push(e);
        }
        out
    }

    /// Hurts every target as the player's attack; returns where each was hit.
    pub fn strike(&self, host: &mut dyn ServerHost, radius: f64, front: Option<f64>, damage: f32) -> Vec<[f64; 3]> {
        let mut hits = Vec::new();
        for e in self.targets(host, radius, front) {
            let at = e.position(host).map(|[x, y, z]| [x, y + 1.0, z]);
            if e.hurt(host, "minecraft:player_attack", damage, Some(self.entity), Some(self.entity)) == Some(true)
                && let Some(at) = at
            {
                hits.push(at);
            }
        }
        hits
    }
}

/// May abilities and spells hurt `e`? Living, and not a player, NPC, villager, golem or pet.
pub(crate) fn is_foe(host: &dyn ServerHost, e: EntityRef) -> bool {
    let Some(living) = host.living(e) else { return false };
    let kind = e.kind(host).map(|k| k.id(host)).unwrap_or_default();
    !targeting::spared(&kind, living.owner(host).is_some())
}

/// Volley: a fan of arrows along the player's aim, spawned as the player's own.
fn volley(host: &mut dyn ServerHost, ctx: &Ctx, level: u32) {
    let count = Ability::volley_arrows(level) as i32;
    let [lx, ly, lz] = ctx.look;
    let yaw = lz.atan2(lx);
    let flat = (1.0 - ly * ly).max(0.0).sqrt();
    let Some(dimension) = ctx.level.dimension().id(host) else { return };
    let owner = uuid_ints(ctx.player.uuid());
    let [ex, ey, ez] = ctx.eye();
    let speed = 2.6;
    let damage = (Ability::Volley.damage(level) / speed as f32) as f64;
    for i in 0..count {
        let a = yaw + (i - count / 2) as f64 * 0.12;
        let motion = [a.cos() * flat * speed, ly * speed, a.sin() * flat * speed];
        let pos = [ex + motion[0] * 0.4, ey + motion[1] * 0.4, ez + motion[2] * 0.4];
        let nbt: Compound = [
            ("Motion".into(), Tag::List(motion.iter().map(|v| Tag::Double(v.to_bits())).collect())),
            ("Owner".into(), Tag::IntArray(owner.to_vec())),
            ("pickup".into(), Tag::Byte(0)),
            ("damage".into(), Tag::Double(damage.to_bits())),
        ]
        .into();
        session::lock().spawns.push(PendingSpawn { dimension: dimension.clone(), kind: "minecraft:arrow", pos, nbt });
    }
    ctx.sound(host, "minecraft:item.crossbow.shoot", 0.9);
}

/// A UUID as NBT's four ints, most significant first.
pub(crate) fn uuid_ints(uuid: u128) -> [i32; 4] {
    [(uuid >> 96) as u32 as i32, (uuid >> 64) as u32 as i32, (uuid >> 32) as u32 as i32, uuid as u32 as i32]
}

/// Bountiful Harvest: break every grown crop within 4 blocks as the player, and replant.
fn harvest(host: &mut dyn ServerHost, ctx: &Ctx) {
    let [px, py, pz] = ctx.pos.map(|v| v.floor() as i32);
    let mut harvested = 0;
    for dx in -4..=4 {
        for dz in -4..=4 {
            for dy in -1..=1 {
                let pos = [px + dx, py + dy, pz + dz];
                let Some(state) = ctx.level.block_state(host, pos) else { continue };
                let Some(name) = host.block_state_string(state) else { continue };
                let parsed = ParsedState::parse(&name);
                let Some(xp) = sources::block_xp(parsed.block) else { continue };
                if xp.mature_age.is_none() || !sources::crop_counts(&xp, parsed.prop_u32("age")) {
                    continue;
                }
                let block = parsed.block.to_string();
                if ctx.player.destroy_block(host, pos, false) {
                    harvested += 1;
                    if let Some(seedling) = host.block_state_id(&format!("{block}[age=0]")) {
                        let _ = ctx.level.set_block(host, pos, seedling, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
                    }
                }
            }
        }
    }
    if let Some(px) = registry::particles() {
        ctx.particles(host, px.happy, 10 + harvested * 2, 2.0);
    }
    ctx.sound(host, "minecraft:item.bone_meal.use", 1.0);
}

thread_local! {
    /// True while Tree Feller is breaking logs, so those breaks don't start another felling.
    static FELLING: Cell<bool> = const { Cell::new(false) };
}

/// The most logs one Tree Feller can take.
const MAX_LOGS: usize = 200;

/// Called from `break_block` for a log: if the player's Tree Feller is armed, spend it on the
/// whole tree.
pub fn maybe_fell(host: &mut dyn ServerHost, player: PlayerRef, origin: [i32; 3], block: &str) {
    if FELLING.get() || !block.ends_with("_log") && !block.ends_with("_stem") {
        return;
    }
    let armed = {
        let mut sessions = session::lock();
        let now = sessions.now;
        match sessions.players.get_mut(&player.uuid()) {
            Some(s) if s.has_buff(Ability::TreeFeller, now) => {
                s.end_buff(Ability::TreeFeller);
                true
            }
            _ => false,
        }
    };
    if !armed {
        return;
    }
    let Some(level) = player.level(host) else { return };
    let logs = connected_logs(host, level, origin, block);
    FELLING.set(true);
    for pos in &logs {
        player.destroy_block(host, *pos, false);
    }
    FELLING.set(false);
    if logs.len() >= MAX_LOGS {
        rpg_warn!("tree feller stopped at {MAX_LOGS} logs");
    }
    level.play_sound(host, "minecraft:block.wood.break", [origin[0] as f64, origin[1] as f64, origin[2] as f64], SoundSource::Players, 1.0, 0.6);
}

/// Logs of the same kind connected to `origin` (diagonals included), nearest first.
fn connected_logs(host: &dyn ServerHost, level: LevelRef, origin: [i32; 3], block: &str) -> Vec<[i32; 3]> {
    let mut seen = HashSet::from([origin]);
    let mut queue = VecDeque::from([origin]);
    let mut out = Vec::new();
    while let Some(p) = queue.pop_front() {
        for dx in -1..=1 {
            for dy in 0..=1 {
                for dz in -1..=1 {
                    let n = [p[0] + dx, p[1] + dy, p[2] + dz];
                    if (dx, dy, dz) == (0, 0, 0) || !seen.insert(n) {
                        continue;
                    }
                    if (n[0] - origin[0]).abs() > 12 || (n[2] - origin[2]).abs() > 12 || n[1] - origin[1] > 40 {
                        continue;
                    }
                    let is_log = level
                        .block_state(host, n)
                        .and_then(|s| host.block_state_string(s))
                        .is_some_and(|s| ParsedState::parse(&s).block == block);
                    if is_log {
                        out.push(n);
                        if out.len() >= MAX_LOGS {
                            return out;
                        }
                        queue.push_back(n);
                    }
                }
            }
        }
    }
    out
}

/// Each level tick (server side): spawn what abilities queued for this level.
pub fn on_level_tick(host: &mut dyn ServerHost, level: LevelRef) {
    let Some(dimension) = level.dimension().id(host) else { return };
    let ready: Vec<PendingSpawn> = {
        let mut sessions = session::lock();
        if sessions.spawns.is_empty() {
            return;
        }
        let (ready, rest) = std::mem::take(&mut sessions.spawns).into_iter().partition(|s| s.dimension == dimension);
        sessions.spawns = rest;
        ready
    };
    for spawn in ready {
        // `summon(dimension, kind, pos, nbt)`: both are `&str`, mind the order.
        host.summon(&spawn.dimension, spawn.kind, spawn.pos, spawn.nbt);
    }
}
