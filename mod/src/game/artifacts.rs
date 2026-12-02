//! Artifacts in the world: making and reading them, their powers, the ledger of who found and
//! bears each, and keeping them from being lost (dropped ones never despawn or burn). What each
//! artifact is lives in `rpg::artifacts`.
use super::abilities::Ctx;
use super::attachments::{ARTIFACTS, StoredLedger};
use super::registry;
use super::session::{self, Notice};
use super::spells::{around, is_undead};
use super::text::{self, GREY};
use crate::rpg::artifacts::{
    Artifact, CHARM_TICKS, CONSTRUCT_TICKS, Construct, Echoes, Flip, GILDED_TICKS, Ledger, cardinal, construct_blocks, flip, gilded_worth, grapple_velocity,
};
use mod_api::{
    ActiveEffect, BlockUpdateFlags, ClipBlock, ClipFluid, Compound, Flow, Holder, HostSide, InteractionResult, PlayerRef,
    RightClickItemEvent, ServerHost, SoundSource, Tag, item::item_stack::ItemStack,
};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

const CUSTOM_DATA: &str = "minecraft:custom_data";
const KEY: &str = "rpg_artifact";

/// Thunderfall in flight.
struct Flight {
    player: u128,
    /// The item display carrying it.
    display: u32,
    /// Where the hammer goes back to (the slot it left).
    slot: u32,
    stack: ItemStack,
    pos: [f64; 3],
    dir: [f64; 3],
    travelled: f64,
    returning: bool,
    hit: Vec<u32>,
}

#[derive(Default)]
struct State {
    ledger: Option<Ledger>,
    tick: u64,
    /// Power cooldowns: (player, artifact, sneaking) → tick ready.
    ready: HashMap<(u128, u8, bool), u64>,
    echoes: HashMap<u128, Echoes>,
    shape: HashMap<u128, Construct>,
    flights: Vec<Flight>,
    /// Lantern blocks to clear: (dimension, pos, tick).
    constructs: Vec<(String, [i32; 3], u64)>,
    /// Artifacts lying on the ground: artifact tag → item entity.
    dropped: HashMap<u8, u32>,
    /// Foes the Midas Coin turned to gold, and the tick it wears off.
    gilded: HashMap<u32, u64>,
    /// Monsters the Wildheart Horn charmed: entity → (the charmer, the tick it ends).
    charmed: HashMap<u32, (u128, u64)>,
    /// Shadow Dance steps still to take: (player, foe, tick).
    dance: Vec<(u128, u32, u64)>,
    /// The lantern's fists in the air.
    fists: Vec<Fist>,
}

/// A fist of light: its display parts, where it hangs and where it lands.
struct Fist {
    player: u128,
    parts: Vec<u32>,
    top: [f64; 3],
    ground: [f64; 3],
    tick: u32,
    push: [f64; 2],
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(state().get_or_insert_with(State::default))
}

pub fn on_server_stopped() {
    *state() = None;
}

fn ledger(host: &mut dyn ServerHost) -> Ledger {
    if let Some(l) = with(|s| s.ledger.clone()) {
        return l;
    }
    let l = ARTIFACTS.get_existing(host, Holder::Level).ok().flatten().map(|s| s.0).unwrap_or_default();
    with(|s| s.ledger = Some(l.clone()));
    l
}

fn save(host: &mut dyn ServerHost, l: Ledger) {
    with(|s| s.ledger = Some(l.clone()));
    let _ = ARTIFACTS.set(host, Holder::Level, StoredLedger(l));
}

/// The artifact's item.
pub fn make(host: &dyn ServerHost, a: Artifact) -> Option<ItemStack> {
    let key = registry::item(&a.item())?;
    let mut stack = ItemStack::new(key, 1)?;
    let data: Compound = [(KEY.into(), Tag::String(a.key().into()))].into();
    let mut patch: Compound = [
        (CUSTOM_DATA.into(), Tag::Compound(data)),
        ("minecraft:unbreakable".into(), Tag::Compound(Compound::default())),
    ]
    .into();
    if a == Artifact::Thunderfall {
        let m = |attr: &str, id: &str, amount: f64| {
            Tag::Compound(
                [
                    ("type".into(), Tag::String(attr.into())),
                    ("id".into(), Tag::String(id.into())),
                    ("amount".into(), Tag::Double(amount.to_bits())),
                    ("operation".into(), Tag::String("add_value".into())),
                    ("slot".into(), Tag::String("mainhand".into())),
                ]
                .into(),
            )
        };
        patch.insert(
            "minecraft:attribute_modifiers".into(),
            Tag::List(vec![m("minecraft:attack_damage", "minecraft:base_attack_damage", 10.0), m("minecraft:attack_speed", "minecraft:base_attack_speed", -3.0)]),
        );
    }
    stack.apply_components(&patch).ok()?;
    let name = text::bold(a.name(), a.color());
    let (p, sp) = (a.power(), a.sneak_power());
    let lore = [
        text::colored("Artifact", 0xF2C14E),
        text::colored(a.legend(), GREY),
        text::colored(format!("Use · {}: {}", p.name, p.describe), 0x8FB4FF),
        text::colored(format!("Sneak + use · {}: {}", sp.name, sp.describe), 0x8FB4FF),
    ];
    let _ = stack.set_display(host, Some(&name), &lore);
    Some(stack)
}

pub fn read(stack: &ItemStack) -> Option<Artifact> {
    let nbt = stack.components()?.as_nbt();
    let data = match nbt.get(&CUSTOM_DATA.into()).or_else(|| nbt.get(&"custom_data".into()))? {
        Tag::Compound(c) => c,
        _ => return None,
    };
    match data.get(&KEY.into())? {
        Tag::String(s) => Artifact::from_key(&s.to_string().ok()?),
        _ => None,
    }
}

/// A player finds an artifact: it's theirs, the ledger remembers, and everyone hears of it.
pub fn grant(host: &mut dyn ServerHost, player: PlayerRef, a: Artifact) -> bool {
    let mut l = ledger(host);
    let name = player.name(host).unwrap_or_default();
    let day = player.level(host).and_then(|lv| lv.day_time(host)).unwrap_or(0).max(0) as u64 / 24000;
    if !l.find(a, (player.uuid(), &name), day) {
        return false;
    }
    save(host, l);
    hand_over(host, player, a);
    let line = text::line([text::bold(format!("{name} has found {}!", a.name()), a.color()), text::colored(format!(" {}", a.legend()), GREY)]);
    for p in host.players().server_players() {
        let _ = p.tell(host, line.clone());
        let _ = p.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 1.0, 1.2);
    }
    true
}

/// Puts an artifact in a player's hands, or at their feet if they can't take it (dead): an
/// artifact must never be lost (dropped ones don't burn or despawn).
fn hand_over(host: &mut dyn ServerHost, player: PlayerRef, a: Artifact) {
    let Some(stack) = make(host, a) else { return };
    let alive = host.living(player.entity()).and_then(|l| l.health(host)).is_some_and(|h| h > 0.0);
    if alive {
        let _ = player.give_stack(host, stack);
    } else if let (Some(level), Some(p)) = (player.level(host), player.entity().position(host)) {
        let _ = level.spawn_item(host, p[0], p[1] + 0.5, p[2], stack, 10);
    }
}

/// An unfound artifact a delve boss of `theme` might carry, rolled with `roll` in [0, 1).
pub fn boss_drop(host: &mut dyn ServerHost, theme: crate::rpg::world::build::dungeon::Theme, roll: f64, pick: u64) -> Option<Artifact> {
    let pool = ledger(host).unfound_for_theme(theme);
    (roll < 0.25 && !pool.is_empty()).then(|| pool[(pick % pool.len() as u64) as usize])
}

/// An unfound artifact a shrine's blessing might grant.
pub fn shrine_gift(host: &mut dyn ServerHost, roll: f64, pick: u64) -> Option<Artifact> {
    let pool = ledger(host).unfound_for_shrines();
    (roll < 0.08 && !pool.is_empty()).then(|| pool[(pick % pool.len() as u64) as usize])
}

fn tell(player: PlayerRef, msg: impl Into<String>) {
    session::lock().notify(player.uuid(), Notice::Refused(msg.into()));
}

/// Using an artifact.
pub fn on_right_click_item(mut host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
    let click = event.click;
    let Some(a) = read(click.stack) else { return Flow::Continue };
    // The live shift key: the crouching pose the session keeps lags a tick or more behind it,
    // so a quick sneak-and-use would otherwise use the wrong power.
    let live = match &mut host {
        HostSide::Server(h) => h.player(click.player).and_then(|p| p.entity().is_shift_key_down(&**h)),
        HostSide::Client(_) => None,
    };
    let sneaking = live.unwrap_or_else(|| session::lock().players.get(&click.player).is_some_and(|s| s.sneaking));
    // Dawnstring draws like a bow unless its bearer means Sunfall.
    if a == Artifact::Dawnstring && !sneaking {
        return Flow::Continue;
    }
    *event.cancellation_result = InteractionResult::Success;
    let HostSide::Server(host) = host else { return Flow::Cancel };
    let Some(player) = host.player(click.player) else { return Flow::Cancel };
    let power = if sneaking { a.sneak_power() } else { a.power() };
    let now = with(|s| s.tick);
    let key = (player.uuid(), a.tag(), sneaking);
    if let Some(t) = with(|s| s.ready.get(&key).copied()).filter(|t| *t > now) {
        tell(player, format!("{} is gathering itself ({}s).", power.name, (t - now) / 20 + 1));
        return Flow::Cancel;
    }
    let Some(ctx) = Ctx::new(host, player) else { return Flow::Cancel };
    let used = match (a, sneaking) {
        (Artifact::Thunderfall, false) => hurl(host, &ctx),
        (Artifact::Thunderfall, true) => stormcall(host, &ctx),
        (Artifact::Dawnstring, _) => sunfall(host, &ctx),
        (Artifact::VerdantLantern, false) => construct(host, &ctx),
        (Artifact::VerdantLantern, true) => {
            let next = with(|s| {
                let c = s.shape.entry(player.uuid()).or_insert(Construct::Bridge);
                *c = c.next();
                *c
            });
            session::lock().notify(player.uuid(), Notice::Callout(next.name()));
            ctx.sound(host, "minecraft:block.amethyst_block.chime", 1.4);
            false
        }
        (Artifact::Hourglass, false) => rewind(host, &ctx),
        (Artifact::Hourglass, true) => stillness(host, &ctx),
        (Artifact::Wyrmhook, false) => grapple(host, &ctx),
        (Artifact::Wyrmhook, true) => reel(host, &ctx),
        (Artifact::MidasCoin, false) => flip_coin(host, &ctx),
        (Artifact::MidasCoin, true) => golden_touch(host, &ctx),
        (Artifact::WildheartHorn, false) => stampede(host, &ctx),
        (Artifact::WildheartHorn, true) => charm(host, &ctx),
        (Artifact::Veil, false) => vanish(host, &ctx),
        (Artifact::Veil, true) => shadow_dance(host, &ctx),
    };
    if used {
        with(|s| s.ready.insert(key, now + power.cooldown_ticks));
    }
    Flow::Cancel
}

/// Thunderfall leaves the hand and flies where its bearer looks.
fn hurl(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some(slot) = ctx.player.selected_slot(host).map(|s| s as u32) else { return false };
    let Some(stack) = ctx.player.inventory_slots(host).unwrap_or_default().into_iter().find(|(s, _)| *s == slot).map(|(_, st)| st) else {
        return false;
    };
    let Some(dimension) = ctx.level.dimension().id(host) else { return false };
    let eye = ctx.eye();
    let start = [eye[0] + ctx.look[0], eye[1] - 0.2 + ctx.look[1], eye[2] + ctx.look[2]];
    let item: Compound = [("id".into(), Tag::String(Artifact::Thunderfall.item().as_str().into())), ("count".into(), Tag::Int(1))].into();
    let nbt: Compound = [("item".into(), Tag::Compound(item)), ("teleport_duration".into(), Tag::Int(1)), ("billboard".into(), Tag::String("center".into()))].into();
    let Some(display) = host.summon(&dimension, "minecraft:item_display", start, nbt) else { return false };
    let _ = ctx.player.set_inventory_slot(host, slot, None);
    ctx.sound(host, "minecraft:item.trident.throw", 0.7);
    with(|s| s.flights.push(Flight { player: ctx.player.uuid(), display, slot, stack, pos: start, dir: ctx.look, travelled: 0.0, returning: false, hit: Vec::new() }));
    true
}

/// Lightning on every foe near the bearer (drawn, not real: real bolts burn towns).
fn stormcall(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some(px) = registry::particles() else { return false };
    let foes = around(host, ctx, ctx.pos, 9.0);
    for e in &foes {
        let Some(p) = e.position(host) else { continue };
        for i in 0..24 {
            let y = p[1] + i as f64 * 0.6;
            let jitter = if i % 2 == 0 { 0.25 } else { -0.25 };
            ctx.particles_at(host, px.end_rod, [p[0] + jitter, y, p[2] - jitter], 1, 0.05);
        }
        ctx.particles_at(host, px.spark, [p[0], p[1] + 1.0, p[2]], 20, 0.5);
        e.set_invulnerable_time(host, 0);
        e.hurt(host, "minecraft:lightning_bolt", 12.0, Some(ctx.entity), Some(ctx.entity));
        ctx.level.play_sound(host, "minecraft:entity.lightning_bolt.impact", p, SoundSource::Players, 0.8, 1.0);
    }
    ctx.sound(host, "minecraft:entity.lightning_bolt.thunder", 1.1);
    ctx.particles(host, px.spark, 40, 1.5);
    true
}

/// A column of sunlight where the bearer aims: searing pulses for two seconds.
fn sunfall(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let at = super::spells::ray_point(host, ctx, 40.0).unwrap_or([ctx.eye()[0] + ctx.look[0] * 20.0, ctx.pos[1], ctx.eye()[2] + ctx.look[2] * 20.0]);
    for i in 0..5 {
        super::pulses::schedule(host, ctx.level, 1 + i * 8, super::pulses::Pulse::Sunbeam { player: ctx.player.uuid(), at, last: i == 4 });
    }
    ctx.sound(host, "minecraft:block.beacon.activate", 1.4);
    true
}

/// One pulse of Sunfall (run by `pulses`).
pub fn sunbeam(host: &mut dyn ServerHost, player: u128, at: [f64; 3], last: bool) {
    let (Some(p), Some(px)) = (host.player(player), registry::particles()) else { return };
    let Some(ctx) = Ctx::new(host, p) else { return };
    for i in 0..30 {
        let y = at[1] + i as f64 * 0.8;
        ctx.particles_at(host, px.end_rod, [at[0], y, at[2]], 2, 0.6);
    }
    ctx.particles_at(host, px.flame, [at[0], at[1] + 0.3, at[2]], 30, 2.0);
    for e in around(host, &ctx, at, 4.0) {
        let undead = e.kind(host).map(|k| k.id(host)).is_some_and(|k| is_undead(&k));
        e.set_invulnerable_time(host, 0);
        e.hurt(host, "minecraft:in_fire", if undead { 10.0 } else { 5.0 }, Some(ctx.entity), Some(ctx.entity));
        e.set_remaining_fire_ticks(host, 80);
    }
    if last {
        ctx.level.play_sound(host, "minecraft:entity.generic.explode", at, SoundSource::Players, 0.6, 1.6);
    } else {
        ctx.level.play_sound(host, "minecraft:block.fire.ambient", at, SoundSource::Players, 1.0, 1.4);
    }
}

/// The lantern's construct: a bridge or wall of light (blocks that fade), or a fist.
fn construct(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some(px) = registry::particles() else { return false };
    let shape = with(|s| *s.shape.entry(ctx.player.uuid()).or_insert(Construct::Bridge));
    if shape == Construct::Fist {
        return raise_fist(host, ctx);
    }
    let Some(dimension) = ctx.level.dimension().id(host) else { return false };
    // A cage is built around the foe aimed at, not ahead of the bearer.
    let (base, dir) = if shape == Construct::Cage {
        let Some((foe, _)) = super::spells::ray(host, ctx, 20.0, px.happy) else {
            tell(ctx.player, "The lantern finds no foe to cage.");
            return false;
        };
        let Some(p) = foe.position(host) else { return false };
        // Held still while the light closes in.
        if let (Some(fx), Some(living)) = (registry::effects(), host.living(foe)) {
            living.add_effect(host, &ActiveEffect::new(fx.slowness, 40, 3, false, true, true));
        }
        ([p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32], [1, 0])
    } else {
        ([ctx.pos[0].floor() as i32, ctx.pos[1].floor() as i32, ctx.pos[2].floor() as i32], cardinal(ctx.look))
    };
    let Some(light) = host.block_state_id("minecraft:lime_stained_glass") else { return false };
    let lasts = if shape == Construct::Cage { 20 * 6 } else { CONSTRUCT_TICKS };
    let until = with(|s| s.tick) + lasts;
    let mut placed = Vec::new();
    for [dx, dy, dz] in construct_blocks(shape, dir) {
        let pos = [base[0] + dx, base[1] + dy, base[2] + dz];
        let empty = ctx.level.block_state(host, pos).and_then(|s| host.block_state_string(s)).is_some_and(|s| s.ends_with(":air") || s.contains("cave_air"));
        if empty && ctx.level.set_block(host, pos, light, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS) == Ok(true) {
            placed.push((dimension.clone(), pos, until));
        }
    }
    if placed.is_empty() {
        return false;
    }
    ctx.particles(host, px.happy, 20, 1.0);
    ctx.sound(host, "minecraft:block.amethyst_block.resonate", 1.2);
    with(|s| s.constructs.extend(placed));
    true
}

/// The lantern's fist: blocks of green light (the back of the hand, four curled fingers facing
/// the bearer, a thumb across them, and the forearm) appear
/// over where the bearer aims, then fall and slam down on everything beneath.
fn raise_fist(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some(dimension) = ctx.level.dimension().id(host) else { return false };
    let target = super::spells::ray_point(host, ctx, 16.0).unwrap_or_else(|| {
        let [fx, _, fz] = ctx.flat_look();
        [ctx.pos[0] + fx * 6.0, ctx.pos[1], ctx.pos[2] + fz * 6.0]
    });
    let [fx, _, fz] = ctx.flat_look();
    let yaw = (-fx.atan2(fz)).to_degrees() as f32;
    let top = [target[0], target[1] + 6.0, target[2]];
    // (block, size, offset from the fist's centre)
    // Local +z points away from the bearer, so the fingers (at -z) face them.
    const HAND: &str = "minecraft:lime_stained_glass";
    const FINGER: &str = "minecraft:green_stained_glass";
    let parts: [(&str, [f32; 3], [f32; 3]); 7] = [
        (HAND, [2.2, 1.8, 1.2], [0.0, 0.0, 0.2]),
        (FINGER, [0.5, 0.8, 0.7], [-0.81, -0.15, -0.55]),
        (FINGER, [0.5, 0.8, 0.7], [-0.27, -0.25, -0.6]),
        (FINGER, [0.5, 0.8, 0.7], [0.27, -0.25, -0.6]),
        (FINGER, [0.5, 0.8, 0.7], [0.81, -0.2, -0.55]),
        (HAND, [1.2, 0.45, 0.5], [-0.4, 0.35, -0.95]),
        (HAND, [1.4, 2.6, 1.1], [0.0, 2.2, 0.3]),
    ];
    let mut ids = Vec::new();
    for (block, size, off) in parts {
        let f = |v: f32| Tag::Float(v.to_bits());
        let transformation: Compound = [
            ("left_rotation".into(), Tag::List(vec![f(0.0), f(0.0), f(0.0), f(1.0)])),
            ("right_rotation".into(), Tag::List(vec![f(0.0), f(0.0), f(0.0), f(1.0)])),
            ("translation".into(), Tag::List(vec![f(off[0] - size[0] / 2.0), f(off[1] - size[1] / 2.0), f(off[2] - size[2] / 2.0)])),
            ("scale".into(), Tag::List(size.iter().map(|v| f(*v)).collect())),
        ]
        .into();
        let nbt: Compound = [
            ("block_state".into(), Tag::Compound([("Name".into(), Tag::String(block.into()))].into())),
            ("transformation".into(), Tag::Compound(transformation)),
            ("teleport_duration".into(), Tag::Int(2)),
            ("Rotation".into(), Tag::List(vec![f(yaw), f(0.0)])),
            // No glow outline: it merges the parts into one blob and hides the fingers.
            ("brightness".into(), Tag::Compound([("sky".into(), Tag::Int(15)), ("block".into(), Tag::Int(15))].into())),
        ]
        .into();
        if let Some(id) = host.summon(&dimension, "minecraft:block_display", top, nbt) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return false;
    }
    if let Some(px) = registry::particles() {
        ctx.particles_at(host, px.happy, top, 30, 1.2);
    }
    ctx.sound(host, "minecraft:block.beacon.power_select", 1.6);
    with(|s| s.fists.push(Fist { player: ctx.player.uuid(), parts: ids, top, ground: target, tick: 0, push: [fx, fz] }));
    true
}

/// Each tick: fists of light hang a moment, fall, slam, and fade.
fn swing_fists(host: &mut dyn ServerHost) {
    let fists = with(|s| std::mem::take(&mut s.fists));
    let mut keep = Vec::new();
    for mut f in fists {
        f.tick += 1;
        let fall = 6u32;
        let (hang, gone) = (8u32, 30u32);
        if f.tick > hang && f.tick <= hang + fall {
            let t = (f.tick - hang) as f64 / fall as f64;
            let y = f.top[1] + (f.ground[1] + 0.7 - f.top[1]) * t * t;
            for id in &f.parts {
                if let Some(e) = host.entity(*id) {
                    let _ = e.teleport_to(host, [f.top[0], y, f.top[2]], None);
                }
            }
        }
        if f.tick == hang + fall
            && let Some(p) = host.player(f.player)
            && let Some(ctx) = Ctx::new(host, p)
        {
            for e in around(host, &ctx, f.ground, 3.2) {
                e.set_invulnerable_time(host, 0);
                e.hurt(host, "minecraft:player_attack", 14.0, Some(ctx.entity), Some(ctx.entity));
                let _ = e.set_velocity(host, [f.push[0] * 0.8, 0.9, f.push[1] * 0.8]);
            }
            if let Some(px) = registry::particles() {
                ctx.particles_at(host, px.happy, f.ground, 40, 2.0);
                ctx.particles_at(host, px.cloud, f.ground, 20, 1.5);
            }
            ctx.level.play_sound(host, "minecraft:entity.iron_golem.attack", f.ground, SoundSource::Players, 1.2, 0.6);
            ctx.level.play_sound(host, "minecraft:block.anvil.land", f.ground, SoundSource::Players, 0.8, 1.3);
        }
        if f.tick >= gone {
            for id in &f.parts {
                if let Some(e) = host.entity(*id) {
                    if let (Some(pos), Some(level), Some(px)) = (e.position(host), e.level(host), registry::particles()) {
                        level.send_particles(host, &mod_api::ParticleOptions::simple(px.happy), None, pos, [0.5, 0.5, 0.5], 0.02, 6);
                    }
                    e.discard(host);
                }
            }
            continue;
        }
        keep.push(f);
    }
    with(|s| s.fists.extend(keep));
}

/// Back three seconds: where you stood, and as hale as you were.
fn rewind(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some((pos, health)) = with(|s| s.echoes.get(&ctx.player.uuid()).and_then(Echoes::back)) else { return false };
    let Some(px) = registry::particles() else { return false };
    ctx.particles(host, px.portal, 40, 0.6);
    let _ = ctx.entity.teleport_to(host, pos, None);
    if let Some(living) = host.living(ctx.entity)
        && let Some(now) = living.health(host)
        && health > now
    {
        living.heal(host, health - now);
    }
    ctx.level.play_sound(host, "minecraft:block.respawn_anchor.deplete", pos, SoundSource::Players, 0.8, 1.6);
    if let Some(c) = Ctx::new(host, ctx.player) {
        c.particles(host, px.enchant, 40, 0.8);
    }
    true
}

/// Foes nearby stand frozen in time.
fn stillness(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return false };
    let foes = ctx.targets(host, 10.0, None);
    for e in &foes {
        if let Some(living) = host.living(*e) {
            living.add_effect(host, &ActiveEffect::new(fx.slowness, 100, 9, false, true, true));
            living.add_effect(host, &ActiveEffect::new(fx.weakness, 100, 4, false, true, true));
        }
        if let Some(p) = e.position(host) {
            ctx.particles_at(host, px.enchant, [p[0], p[1] + 1.0, p[2]], 20, 0.4);
        }
    }
    ctx.sound(host, "minecraft:block.bell.resonate", 0.6);
    !foes.is_empty()
}

/// A chain of particles from `a` to `b`.
fn chain(host: &mut dyn ServerHost, ctx: &Ctx, a: [f64; 3], b: [f64; 3], key: mod_api::ParticleKey) {
    let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    let n = (d * 2.0).ceil().clamp(2.0, 80.0) as i32;
    for i in 0..=n {
        let t = i as f64 / n as f64;
        ctx.particles_at(host, key, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t], 1, 0.02);
    }
}

/// Wyrmhook: bite where the bearer aims and fling them after it.
fn grapple(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return false };
    let Some(at) = super::spells::ray_point(host, ctx, 32.0) else {
        tell(ctx.player, "The hook finds nothing to bite.");
        return false;
    };
    chain(host, ctx, ctx.eye(), at, px.crit);
    ctx.particles_at(host, px.crit, at, 12, 0.3);
    ctx.player.set_velocity(host, grapple_velocity(ctx.pos, at));
    // A soft landing after the fling.
    ctx.effect(host, fx.slow_falling, 40, 0);
    ctx.sound(host, "minecraft:item.trident.riptide_1", 1.2);
    ctx.level.play_sound(host, "minecraft:block.chain.place", at, SoundSource::Players, 1.0, 0.8);
    true
}

/// Wyrmhook: hook a foe and drag it in.
fn reel(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some(px) = registry::particles() else { return false };
    let Some((foe, at)) = super::spells::ray(host, ctx, 24.0, px.crit) else {
        tell(ctx.player, "No foe on the end of the line.");
        return false;
    };
    let d = [ctx.pos[0] - at[0], ctx.pos[1] - at[1], ctx.pos[2] - at[2]];
    let len = (d[0] * d[0] + d[2] * d[2]).sqrt().max(0.001);
    let pull = (len * 0.25).clamp(0.8, 3.0);
    // The bite first (its knockback would push the foe away), then the pull.
    foe.set_invulnerable_time(host, 0);
    foe.hurt(host, "minecraft:player_attack", 4.0, Some(ctx.entity), Some(ctx.entity));
    let _ = foe.set_velocity(host, [d[0] / len * pull, 0.5 + d[1].max(0.0) * 0.08, d[2] / len * pull]);
    ctx.sound(host, "minecraft:entity.fishing_bobber.retrieve", 0.7);
    true
}

/// The Midas Coin's flip.
fn flip_coin(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return false };
    let (roll, coins) = {
        let mut s = session::lock();
        (s.rng.f64(), 1 + s.rng.below(6) as u32)
    };
    ctx.sound(host, "minecraft:entity.experience_orb.pickup", 1.8);
    match flip(roll) {
        Flip::Heads => {
            ctx.effect(host, fx.strength, 600, 1);
            ctx.effect(host, fx.speed, 600, 1);
            if let Some(luck) = registry::effect("minecraft:luck") {
                ctx.effect(host, luck, 600, 1);
            }
            ctx.particles(host, px.happy, 30, 0.8);
            session::lock().notify(ctx.player.uuid(), Notice::Callout("Heads! Fortune smiles."));
        }
        Flip::Tails => {
            for e in ctx.targets(host, 8.0, None) {
                e.set_invulnerable_time(host, 0);
                e.hurt(host, "minecraft:falling_anvil", 8.0, Some(ctx.entity), Some(ctx.entity));
                if let Some(p) = e.position(host) {
                    ctx.particles_at(host, px.crit, [p[0], p[1] + 2.5, p[2]], 12, 0.4);
                }
            }
            super::quests::give_coins(host, ctx.player, coins);
            ctx.sound(host, "minecraft:block.chain.break", 0.6);
            session::lock().notify(ctx.player.uuid(), Notice::Callout("Tails! Gold hails down."));
        }
    }
    true
}

/// The Midas Coin's touch: the foe turns to gold.
fn golden_touch(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return false };
    let Some((foe, at)) = super::spells::ray(host, ctx, 20.0, px.crit) else {
        tell(ctx.player, "The coin finds no one to touch.");
        return false;
    };
    if let Some(living) = host.living(foe) {
        living.add_effect(host, &ActiveEffect::new(fx.slowness, GILDED_TICKS, 9, false, true, true));
        living.add_effect(host, &ActiveEffect::new(fx.weakness, GILDED_TICKS, 4, false, true, true));
    }
    let _ = foe.set_glowing(host, true);
    ctx.particles_at(host, px.happy, [at[0], at[1] + 1.0, at[2]], 25, 0.5);
    ctx.level.play_sound(host, "minecraft:block.amethyst_block.place", at, SoundSource::Players, 1.0, 0.6);
    let until = with(|s| s.tick) + GILDED_TICKS as u64;
    with(|s| s.gilded.insert(foe.id(), until));
    true
}

/// The Wildheart Horn's stampede: spirit beasts thunder ahead in a line, half a second a stride.
fn stampede(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let [fx, _, fz] = ctx.flat_look();
    for i in 1..=6 {
        let at = [ctx.pos[0] + fx * 2.5 * i as f64, ctx.pos[1], ctx.pos[2] + fz * 2.5 * i as f64];
        super::pulses::schedule(host, ctx.level, i as u64 * 3, super::pulses::Pulse::Stampede { player: ctx.player.uuid(), at, push: [fx, fz] });
    }
    ctx.sound(host, "minecraft:item.goat_horn.sound.0", 1.0);
    true
}

/// One stride of the stampede (run by `pulses`).
pub fn stampede_stride(host: &mut dyn ServerHost, player: u128, at: [f64; 3], push: [f64; 2]) {
    let (Some(p), Some(px)) = (host.player(player), registry::particles()) else { return };
    let Some(ctx) = Ctx::new(host, p) else { return };
    for side in [-1.5, 0.0, 1.5] {
        let spot = [at[0] - push[1] * side, at[1] + 0.3, at[2] + push[0] * side];
        ctx.particles_at(host, px.cloud, spot, 6, 0.4);
        ctx.particles_at(host, px.poof, [spot[0], spot[1] + 0.8, spot[2]], 3, 0.3);
    }
    for e in around(host, &ctx, at, 2.6) {
        e.set_invulnerable_time(host, 0);
        e.hurt(host, "minecraft:player_attack", 6.0, Some(ctx.entity), Some(ctx.entity));
        let _ = e.set_velocity(host, [push[0] * 1.2, 0.6, push[1] * 1.2]);
    }
    ctx.level.play_sound(host, "minecraft:entity.ravager.step", at, SoundSource::Players, 1.0, 1.2);
}

/// The Wildheart Horn's charm: a monster fights for the bearer a while.
fn charm(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let Some(px) = registry::particles() else { return false };
    let Some((foe, at)) = super::spells::ray(host, ctx, 16.0, px.heart) else {
        tell(ctx.player, "No beast hears the horn.");
        return false;
    };
    if super::delves::is_boss(foe.id()) {
        tell(ctx.player, "This one answers to no horn.");
        return false;
    }
    if let Some(mob) = host.mob(foe) {
        let _ = mob.set_target(host, None);
    }
    ctx.particles_at(host, px.heart, [at[0], at[1] + 1.5, at[2]], 10, 0.4);
    ctx.sound(host, "minecraft:item.goat_horn.sound.2", 1.3);
    let until = with(|s| s.tick) + CHARM_TICKS;
    with(|s| s.charmed.insert(foe.id(), (ctx.player.uuid(), until)));
    true
}

/// Every second, charmed monsters turn on the nearest other foe (never their charmer).
fn lead_charmed(host: &mut dyn ServerHost, tick: u64) {
    let charmed: Vec<(u32, u128, u64)> = with(|s| s.charmed.iter().map(|(e, (p, t))| (*e, *p, *t)).collect());
    for (entity, player, until) in charmed {
        let Some(e) = host.entity(entity) else {
            with(|s| s.charmed.remove(&entity));
            continue;
        };
        if tick >= until {
            with(|s| s.charmed.remove(&entity));
            if let Some(mob) = host.mob(e) {
                let _ = mob.set_target(host, None);
            }
            continue;
        }
        let (Some(pos), Some(level)) = (e.position(host), e.level(host)) else { continue };
        let me = host.player(player).map(|p| p.entity().id());
        let r = 16.0;
        let prey = level
            .entities_in(host, [pos[0] - r, pos[1] - 4.0, pos[2] - r], [pos[0] + r, pos[1] + 4.0, pos[2] + r])
            .unwrap_or_default()
            .into_iter()
            .filter(|o| o.id() != entity && Some(o.id()) != me && super::abilities::is_foe(host, *o))
            .filter_map(|o| Some((o.position(host)?, o)))
            .min_by(|a, b| {
                let d = |p: [f64; 3]| (p[0] - pos[0]).powi(2) + (p[2] - pos[2]).powi(2);
                d(a.0).total_cmp(&d(b.0))
            });
        if let (Some(mob), Some((_, target))) = (host.mob(e), prey)
            && let Some(living) = host.living(target)
        {
            let _ = mob.set_target(host, Some(living));
        }
        if let Some(px) = registry::particles() {
            level.send_particles(host, &mod_api::ParticleOptions::simple(px.heart), None, [pos[0], pos[1] + 2.0, pos[2]], [0.2, 0.1, 0.2], 0.0, 1);
        }
    }
}

/// The Veil: vanish, and every monster hunting you loses the trail.
fn vanish(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let (Some(fx), Some(px)) = (registry::effects(), registry::particles()) else { return false };
    ctx.effect(host, fx.invisibility, 160, 0);
    ctx.effect(host, fx.speed, 160, 0);
    let r = 24.0;
    let [x, y, z] = ctx.pos;
    for e in ctx.level.entities_in(host, [x - r, y - 8.0, z - r], [x + r, y + 8.0, z + r]).unwrap_or_default() {
        if let Some(mob) = host.mob(e)
            && mob.target(host).is_some_and(|t| t.entity().id() == ctx.entity.id())
        {
            let _ = mob.set_target(host, None);
        }
    }
    ctx.particles(host, px.large_smoke, 30, 0.6);
    ctx.sound(host, "minecraft:entity.illusioner.mirror_move", 1.0);
    true
}

/// The Veil's dance: behind up to three foes, a strike each, a heartbeat apart.
fn shadow_dance(host: &mut dyn ServerHost, ctx: &Ctx) -> bool {
    let mut foes: Vec<(f64, u32)> = ctx
        .targets(host, 12.0, None)
        .into_iter()
        .filter_map(|e| {
            let p = e.position(host)?;
            Some(((p[0] - ctx.pos[0]).powi(2) + (p[2] - ctx.pos[2]).powi(2), e.id()))
        })
        .collect();
    if foes.is_empty() {
        tell(ctx.player, "No shadows to dance through.");
        return false;
    }
    foes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let now = with(|s| s.tick);
    with(|s| {
        for (i, (_, e)) in foes.into_iter().take(3).enumerate() {
            s.dance.push((ctx.player.uuid(), e, now + i as u64 * 8));
        }
    });
    true
}

fn dance_steps(host: &mut dyn ServerHost, tick: u64) {
    let due: Vec<(u128, u32)> = with(|s| {
        let (due, keep): (Vec<_>, Vec<_>) = s.dance.drain(..).partition(|(_, _, t)| *t <= tick);
        s.dance = keep;
        due.into_iter().map(|(p, e, _)| (p, e)).collect()
    });
    for (player, entity) in due {
        let (Some(p), Some(foe), Some(px)) = (host.player(player), host.entity(entity), registry::particles()) else { continue };
        let (Some(fp), Some(look)) = (foe.position(host), foe.view_vector(host)) else { continue };
        let Some(ctx) = Ctx::new(host, p) else { continue };
        ctx.particles(host, px.large_smoke, 12, 0.4);
        let len = (look[0] * look[0] + look[2] * look[2]).sqrt().max(0.001);
        let behind = [fp[0] - look[0] / len * 1.3, fp[1], fp[2] - look[2] / len * 1.3];
        let yaw = (-(fp[0] - behind[0]).atan2(fp[2] - behind[2])).to_degrees() as f32;
        let _ = p.entity().teleport_to(host, behind, Some([yaw, 10.0]));
        foe.set_invulnerable_time(host, 0);
        foe.hurt(host, "minecraft:player_attack", 9.0, Some(p.entity()), Some(p.entity()));
        ctx.level.play_sound(host, "minecraft:entity.player.attack.crit", behind, SoundSource::Players, 1.0, 0.8);
        ctx.particles_at(host, px.crit, [fp[0], fp[1] + 1.0, fp[2]], 12, 0.3);
    }
}

/// A gilded foe's gold wears off; one that dies gilded is worth a fortune.
fn ungild(host: &mut dyn ServerHost, tick: u64) {
    let done: Vec<u32> = with(|s| {
        let done: Vec<u32> = s.gilded.iter().filter(|(_, t)| **t <= tick).map(|(e, _)| *e).collect();
        for e in &done {
            s.gilded.remove(e);
        }
        done
    });
    for e in done {
        if let Some(e) = host.entity(e) {
            let _ = e.set_glowing(host, false);
        }
    }
}

/// A foe that dies gilded drops its weight in coin.
pub fn on_living_drops(host: &mut dyn ServerHost, event: &mut mod_api::LivingDropsEvent<'_>) {
    if with(|s| s.gilded.remove(&event.entity)).is_none() {
        return;
    }
    let Some(pos) = host.entity(event.entity).and_then(|e| e.position(host)) else { return };
    let roll = session::lock().rng.f64();
    let coins = crate::rpg::economy::coins_for(gilded_worth(roll));
    for (i, (id, _)) in crate::rpg::economy::COINS.iter().enumerate() {
        if coins[i] == 0 {
            continue;
        }
        if let Some(stack) = super::quests::stack(host, id, coins[i]) {
            event.drops.push(mod_api::ItemDrop::new(stack, [pos[0], pos[1] + 0.5, pos[2]], [0.0, 0.3, 0.0], 10));
        }
    }
    if let Some(stack) = super::quests::stack(host, "minecraft:gold_nugget", 3 + (roll * 6.0) as u32) {
        event.drops.push(mod_api::ItemDrop::new(stack, [pos[0], pos[1] + 0.5, pos[2]], [0.0, 0.3, 0.0], 10));
    }
}

/// Every tick: the hammer's flight, fading constructs; each half second, echoes for the
/// hourglass; each second, who bears what.
pub fn on_server_tick(host: &mut dyn ServerHost) {
    let tick = with(|s| {
        s.tick += 1;
        s.tick
    });
    fly(host);
    swing_fists(host);
    dance_steps(host, tick);
    if tick % 20 == 3 {
        lead_charmed(host, tick);
        ungild(host, tick);
    }
    if tick % 10 == 0 {
        for p in host.players().server_players() {
            let (Some(pos), Some(h)) = (p.entity().position(host), host.living(p.entity()).and_then(|l| l.health(host))) else { continue };
            with(|s| s.echoes.entry(p.uuid()).or_default().mark(tick, pos, h));
        }
        fade_constructs(host, tick);
    }
    if tick % 20 == 7 {
        track_bearers(host);
    }
}

fn fly(host: &mut dyn ServerHost) {
    let flights = with(|s| std::mem::take(&mut s.flights));
    let mut keep = Vec::new();
    for mut f in flights {
        let Some(player) = host.player(f.player) else {
            land(host, f);
            continue;
        };
        let Some(ctx) = Ctx::new(host, player) else { continue };
        let Some(px) = registry::particles() else { continue };
        if !f.returning {
            let next = [f.pos[0] + f.dir[0] * 1.3, f.pos[1] + f.dir[1] * 1.3, f.pos[2] + f.dir[2] * 1.3];
            let blocked = ctx.level.clip(host, f.pos, next, ClipBlock::Collider, ClipFluid::None).is_some_and(|h| !h.miss);
            f.pos = next;
            f.travelled += 1.3;
            if blocked || f.travelled > 24.0 {
                f.returning = true;
                ctx.level.play_sound(host, "minecraft:item.trident.hit_ground", f.pos, SoundSource::Players, 0.8, 0.8);
            }
        } else {
            let target = ctx.eye();
            let to = [target[0] - f.pos[0], target[1] - 0.4 - f.pos[1], target[2] - f.pos[2]];
            let d = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            if d < 1.6 {
                catch(host, player, f);
                continue;
            }
            let step = 1.6f64.min(d);
            f.pos = [f.pos[0] + to[0] / d * step, f.pos[1] + to[1] / d * step, f.pos[2] + to[2] / d * step];
        }
        if let Some(e) = host.entity(f.display) {
            let _ = e.teleport_to(host, f.pos, None);
        }
        ctx.particles_at(host, px.spark, f.pos, 2, 0.1);
        // Smite every foe it passes (each once a throw).
        for e in around(host, &ctx, f.pos, 1.4) {
            if f.hit.contains(&e.id()) {
                continue;
            }
            f.hit.push(e.id());
            e.set_invulnerable_time(host, 0);
            e.hurt(host, "minecraft:player_attack", 9.0, Some(ctx.entity), Some(ctx.entity));
            ctx.particles_at(host, px.spark, f.pos, 15, 0.4);
            ctx.level.play_sound(host, "minecraft:entity.lightning_bolt.impact", f.pos, SoundSource::Players, 0.4, 1.8);
        }
        keep.push(f);
    }
    with(|s| s.flights.extend(keep));
}

/// The hammer comes home to the hand it left.
fn catch(host: &mut dyn ServerHost, player: PlayerRef, f: Flight) {
    if let Some(e) = host.entity(f.display) {
        e.discard(host);
    }
    let empty = player.inventory_slots(host).unwrap_or_default().into_iter().all(|(s, _)| s != f.slot);
    if empty {
        let _ = player.set_inventory_slot(host, f.slot, Some(f.stack));
    } else {
        let _ = player.give_stack(host, f.stack);
    }
    let _ = player.play_sound(host, "minecraft:item.trident.return", SoundSource::Players, 1.0, 1.0);
}

/// Its thrower gone: the hammer falls where it is.
fn land(host: &mut dyn ServerHost, f: Flight) {
    if let Some(e) = host.entity(f.display) {
        if let Some(level) = e.level(host) {
            let _ = level.spawn_item(host, f.pos[0], f.pos[1], f.pos[2], f.stack, 10);
        }
        e.discard(host);
    }
}

fn fade_constructs(host: &mut dyn ServerHost, tick: u64) {
    let due: Vec<(String, [i32; 3])> = with(|s| {
        let (due, keep): (Vec<_>, Vec<_>) = s.constructs.drain(..).partition(|(_, _, t)| *t <= tick);
        s.constructs = keep;
        due.into_iter().map(|(d, p, _)| (d, p)).collect()
    });
    if due.is_empty() {
        return;
    }
    let Some(air) = host.block_state_id("minecraft:air") else { return };
    for (dimension, pos) in due {
        let Some(level) = host.players().server_players().into_iter().filter_map(|p| p.level(host)).find(|l| l.dimension().id(host).as_deref() == Some(dimension.as_str())) else {
            continue;
        };
        let ours = level.block_state(host, pos).and_then(|s| host.block_state_string(s)).is_some_and(|s| s == "minecraft:lime_stained_glass");
        if ours {
            let _ = level.set_block(host, pos, air, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
    }
}

/// The server stopped with constructs standing: take them down (they're light, not glass).
pub fn clear_constructs(host: &mut dyn ServerHost) {
    fade_constructs(host, u64::MAX);
}

/// Whoever carries an artifact bears it; the ledger follows it from hand to hand.
fn track_bearers(host: &mut dyn ServerHost) {
    let mut l = ledger(host);
    let mut changed = false;
    for p in host.players().server_players() {
        let name = p.name(host).unwrap_or_default();
        for (_, stack) in p.inventory_slots(host).unwrap_or_default() {
            if let Some(a) = read(&stack) {
                changed |= l.bear(a, (p.uuid(), &name));
            }
        }
    }
    if changed {
        save(host, l);
    }
}

/// An artifact dropped on the ground can't burn, and never despawns.
pub fn on_join_item(host: &mut dyn ServerHost, entity: u32) {
    let Some(e) = host.entity(entity) else { return };
    let Some(item) = host.item_entity(e) else { return };
    let Some(a) = item.stack(host).as_ref().and_then(read) else { return };
    e.set_invulnerable(host, true);
    with(|s| s.dropped.insert(a.tag(), entity));
}

pub fn on_item_expire(event: &mut mod_api::ItemExpireEvent<'_>) {
    if read(event.stack).is_some() {
        event.extra_life = 32766;
    }
}

/// The bearer calls their artifacts home: any lying on the ground in a loaded place fly to them.
pub fn call_home(host: &mut dyn ServerHost, player: PlayerRef) {
    let l = ledger(host);
    let mine: Vec<Artifact> = Artifact::ALL.into_iter().filter(|a| l.record(*a).and_then(|r| r.bearer.as_ref()).is_some_and(|b| b.0 == player.uuid())).collect();
    let mut came = 0;
    for a in mine {
        let Some(entity) = with(|s| s.dropped.get(&a.tag()).copied()) else { continue };
        let Some(e) = host.entity(entity) else { continue };
        let Some(stack) = host.item_entity(e).and_then(|i| i.stack(host)) else { continue };
        if read(&stack) != Some(a) {
            continue;
        }
        e.discard(host);
        let _ = player.give_stack(host, stack);
        came += 1;
        let _ = player.tell(host, text::colored(format!("{} answers your call.", a.name()), a.color()));
    }
    if came > 0 {
        let _ = player.play_sound(host, "minecraft:item.trident.return", SoundSource::Players, 1.0, 0.8);
    } else {
        tell(player, "Nothing answers. (An artifact only answers from the open ground, in a loaded place.)");
    }
}

/// Dawnstring's arrows: three times the harm to the undead (in the damage hook).
pub fn dawnstring_held(host: &dyn ServerHost, player: PlayerRef) -> bool {
    let Some(slot) = player.selected_slot(host).map(|s| s as u32) else { return false };
    player.inventory_slots(host).unwrap_or_default().into_iter().any(|(s, st)| (s == slot || s == 40) && read(&st) == Some(Artifact::Dawnstring))
}

/// `/rpg artifacts`: what the world knows.
pub fn report(host: &mut dyn ServerHost) -> Vec<mod_api::Text> {
    let l = ledger(host);
    let mut out = vec![text::colored("Artifacts of this world:", 0xF2C14E)];
    for a in Artifact::ALL {
        let line = match l.record(a) {
            Some(r) => {
                let bearer = r.bearer.as_ref().map_or("unknown".to_string(), |b| b.1.clone());
                format!("  {} — found by {} on day {}; borne by {bearer}", a.name(), r.found_by, r.day)
            }
            None => format!("  {} — not yet found", a.name()),
        };
        out.push(text::colored(line, if l.is_found(a) { a.color() } else { GREY }));
    }
    out
}

/// `/rpg artifact <key>` (op): grants an artifact if it hasn't been found, or makes it again if
/// it has (to restore one lost: if the old one still exists, there are now two).
pub fn admin_grant(host: &mut dyn ServerHost, player: PlayerRef, key: &str) -> Vec<mod_api::Text> {
    let Some(a) = Artifact::from_key(key) else {
        let keys: Vec<&str> = Artifact::ALL.iter().map(|a| a.key()).collect();
        return vec![text::colored(format!("Artifacts: {}", keys.join(", ")), GREY)];
    };
    if grant(host, player, a) {
        return Vec::new();
    }
    hand_over(host, player, a);
    let found_by = ledger(host).record(a).map(|r| r.found_by.clone()).unwrap_or_default();
    vec![text::colored(format!("{} was already found (by {found_by}); restored a copy. If the original still exists, there are now two.", a.name()), 0xE0A040)]
}
