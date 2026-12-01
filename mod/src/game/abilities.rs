//! Abilities in the world: client requests, validation through the core, and each ability's
//! effects (movement, strikes, buffs, area harvests, tree felling).
use super::log::rpg_warn;
use super::registry;
use super::session::{self, Notice, PendingSpawn};
use crate::rpg::abilities::{Ability, BAR_SLOTS};
use crate::rpg::actions::{self, Action, Activated};
use crate::rpg::skills::Skill;
use crate::rpg::net::Request;
use crate::rpg::skills::sources;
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
        Request::Dialogue { .. } | Request::AbandonQuest { .. } | Request::PinQuest { .. } | Request::Buy { .. } | Request::Sell { .. } => {}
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
    if slot >= BAR_SLOTS || matches!(player.game_mode(host), Some(mod_api::GameMode::Spectator)) {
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
                Some(at) => {
                    // Resistance V for half a second: the blast can't touch its miner.
                    ctx.effect(host, fx.resistance, 10, 4);
                    let _ = ctx.level.explode(
                        host,
                        None,
                        at,
                        Ability::blast_power(level),
                        false,
                        mod_api::ExplosionInteraction::Block,
                        mod_api::ExplosionSettings::default(),
                    );
                }
                None => {
                    ctx.particles(host, px.smoke, 6, 0.4);
                    let msg = "No rock in reach to blast.".to_string();
                    session::lock().notify(player.uuid(), Notice::Refused(msg));
                }
            }
        }
        Ability::GreenThumb => grow(host, &ctx, Ability::growth_stages(level)),
        Ability::AnglersFortune => {
            ctx.effect(host, fx.luck, duration, 2);
            ctx.particles(host, px.happy, 16, 0.8);
            ctx.sound(host, "minecraft:entity.fishing_bobber.splash", 1.2);
        }
    }
}

/// Green Thumb: every crop within 4 blocks grows `stages` steps (never past grown).
fn grow(host: &mut dyn ServerHost, ctx: &Ctx, stages: u32) {
    let [px, py, pz] = ctx.pos.map(|v| v.floor() as i32);
    let mut grown = 0;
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
                    grown += 1;
                    if let Some(p) = registry::particles() {
                        ctx.particles_at(host, p.happy, [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5], 3, 0.3);
                    }
                }
            }
        }
    }
    let _ = grown;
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
            if e.id() == self.entity.id() || host.living(e).is_none() {
                continue;
            }
            if e.kind(host).is_some_and(|k| k.id(host) == "minecraft:player") {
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
