//! Artifacts in the world: making and reading them, their powers, the ledger of who found and
//! bears each, and keeping them from being lost (dropped ones never despawn or burn). What each
//! artifact is lives in `rpg::artifacts`.
use super::abilities::Ctx;
use super::attachments::{ARTIFACTS, StoredLedger};
use super::registry;
use super::session::{self, Notice};
use super::spells::{around, is_undead};
use super::text::{self, GREY};
use crate::rpg::artifacts::{Artifact, CONSTRUCT_TICKS, Construct, Echoes, Ledger, cardinal, construct_blocks};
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
        ("minecraft:enchantment_glint_override".into(), Tag::Byte(1)),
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
    if let Some(stack) = make(host, a) {
        let _ = player.give_stack(host, stack);
    }
    let line = text::line([text::bold(format!("{name} has found {}!", a.name()), a.color()), text::colored(format!(" {}", a.legend()), GREY)]);
    for p in host.players().server_players() {
        let _ = p.tell(host, line.clone());
        let _ = p.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 1.0, 1.2);
    }
    true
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
pub fn on_right_click_item(host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
    let click = event.click;
    let Some(a) = read(click.stack) else { return Flow::Continue };
    let sneaking = session::lock().players.get(&click.player).is_some_and(|s| s.sneaking);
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
        // A giant fist of green light slams the ground ahead.
        let [fx, _, fz] = ctx.flat_look();
        let at = [ctx.pos[0] + fx * 3.0, ctx.pos[1], ctx.pos[2] + fz * 3.0];
        for i in 0..6 {
            ctx.particles_at(host, px.happy, [at[0], at[1] + 3.0 - i as f64 * 0.5, at[2]], 12, 0.7);
        }
        for e in around(host, ctx, at, 3.0) {
            e.set_invulnerable_time(host, 0);
            e.hurt(host, "minecraft:player_attack", 12.0, Some(ctx.entity), Some(ctx.entity));
            let _ = e.set_velocity(host, [fx * 1.4, 0.7, fz * 1.4]);
        }
        ctx.sound(host, "minecraft:entity.iron_golem.attack", 0.8);
        ctx.sound(host, "minecraft:block.anvil.land", 1.4);
        return true;
    }
    let Some(dimension) = ctx.level.dimension().id(host) else { return false };
    let Some(light) = host.block_state_id("minecraft:lime_stained_glass") else { return false };
    let base = [ctx.pos[0].floor() as i32, ctx.pos[1].floor() as i32, ctx.pos[2].floor() as i32];
    let until = with(|s| s.tick) + CONSTRUCT_TICKS;
    let mut placed = Vec::new();
    for [dx, dy, dz] in construct_blocks(shape, cardinal(ctx.look)) {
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

/// Every tick: the hammer's flight, fading constructs; each half second, echoes for the
/// hourglass; each second, who bears what.
pub fn on_server_tick(host: &mut dyn ServerHost) {
    let tick = with(|s| {
        s.tick += 1;
        s.tick
    });
    fly(host);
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

/// `/rpg artifact <key>` (op): grants an artifact if it hasn't been found.
pub fn admin_grant(host: &mut dyn ServerHost, player: PlayerRef, key: &str) -> Vec<mod_api::Text> {
    let Some(a) = Artifact::from_key(key) else {
        let keys: Vec<&str> = Artifact::ALL.iter().map(|a| a.key()).collect();
        return vec![text::colored(format!("Artifacts: {}", keys.join(", ")), GREY)];
    };
    if grant(host, player, a) {
        Vec::new()
    } else {
        vec![text::colored(format!("{} has already been found in this world.", a.name()), 0xE05A47)]
    }
}
