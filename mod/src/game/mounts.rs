//! Mounts in the world: riding whistles (the mount lives in the whistle's data), calling a
//! mount to its rider and sending it home, buying and training at the stables, riding XP, and
//! nightmares from crypt bosses. What a mount is and its numbers live in `rpg::mounts`.
use super::abilities::uuid_ints;
use super::pulses;
use super::quests;
use super::registry;
use super::session::{self, Notice};
use super::text::{self, GOLD, GREY};
use crate::rpg::economy;
use crate::rpg::mounts::{Breed, MAX_TIER, Mount, REST_TICKS, WAIT_TICKS, XP_PER_BLOCK};
use crate::rpg::skills::Skill;
use mod_api::{
    Compound, Flow, HostSide, InteractionResult, PlayerRef, RightClickItemEvent, ServerHost, SoundSource, Tag,
    item::item_stack::ItemStack,
};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

const CUSTOM_DATA: &str = "minecraft:custom_data";
const BREED: &str = "rpg_mount";
const TIER: &str = "rpg_mount_tier";
const NAME: &str = "rpg_mount_name";
const COAT: &str = "rpg_mount_coat";
const ID: &str = "rpg_mount_id";

/// A mount out in the world.
struct Out {
    entity: u32,
    mount: Mount,
    /// The tick it was last ridden (or called).
    ridden_at: u64,
    /// Its rider's position at the last check (for riding XP).
    last: Option<[f64; 3]>,
    /// Called by a whistle (it rests if it dies); a spell's steed just fades.
    whistled: bool,
}

#[derive(Default)]
struct Stable {
    /// Each player's mount that's out.
    out: HashMap<u128, Out>,
    /// Mounts that died, by id, and the tick they can be called again.
    resting: HashMap<u64, u64>,
    tick: u64,
}

static STABLE: Mutex<Option<Stable>> = Mutex::new(None);

fn stable() -> MutexGuard<'static, Option<Stable>> {
    STABLE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(f: impl FnOnce(&mut Stable) -> R) -> R {
    f(stable().get_or_insert_with(Stable::default))
}

pub fn on_server_stopped() {
    *stable() = None;
}

/// A whistle that calls `mount`.
pub fn make_whistle(host: &dyn ServerHost, mount: &Mount) -> Option<ItemStack> {
    let key = registry::item(registry::WHISTLE)?;
    let mut stack = ItemStack::new(key, 1)?;
    let data: Compound = [
        (BREED.into(), Tag::String(mount.breed.key().into())),
        (TIER.into(), Tag::Int(mount.tier as i32)),
        (NAME.into(), Tag::String(mount.name.as_str().into())),
        (COAT.into(), Tag::Int(mount.coat as i32)),
        (ID.into(), Tag::String(format!("{:016x}", mount.id).as_str().into())),
    ]
    .into();
    let patch: Compound = [(CUSTOM_DATA.into(), Tag::Compound(data))].into();
    stack.apply_components(&patch).ok()?;
    let color = if mount.breed == Breed::Nightmare { 0x9A7AD8 } else { 0xD8B070 };
    let name = text::colored(format!("{}'s Whistle", mount.name), color);
    let lore = [
        text::colored(format!("{}, {} (tier {} of {MAX_TIER})", mount.name, mount.title(), mount.tier), GOLD),
        text::colored(mount.describe(), GREY),
        text::colored(mount.breed.perk(), GREY),
        text::colored("Use to call your mount; again to send it home.", 0x8FB4FF),
    ];
    let _ = stack.set_display(host, Some(&name), &lore);
    Some(stack)
}

fn string(data: &Compound, key: &str) -> Option<String> {
    match data.get(&key.into())? {
        Tag::String(s) => s.to_string().ok(),
        _ => None,
    }
}

/// The mount a whistle calls.
pub fn read_whistle(stack: &ItemStack) -> Option<Mount> {
    if Some(stack.item()) != registry::item(registry::WHISTLE) {
        return None;
    }
    let nbt = stack.components()?.as_nbt();
    let data = match nbt.get(&CUSTOM_DATA.into()).or_else(|| nbt.get(&"custom_data".into()))? {
        Tag::Compound(c) => c,
        _ => return None,
    };
    let int = |k: &str| match data.get(&k.into()) {
        Some(Tag::Int(v)) => Some(*v),
        _ => None,
    };
    Some(Mount {
        breed: Breed::from_key(&string(data, BREED)?)?,
        tier: int(TIER).unwrap_or(1).clamp(1, MAX_TIER as i32) as u8,
        name: string(data, NAME).unwrap_or_else(|| "Biscuit".into()),
        coat: int(COAT).unwrap_or(0).clamp(0, 6) as u8,
        id: u64::from_str_radix(&string(data, ID)?, 16).ok()?,
    })
}

fn tell(player: PlayerRef, msg: impl Into<String>) {
    session::lock().notify(player.uuid(), Notice::Refused(msg.into()));
}

/// Whether a right-click is with a whistle.
pub fn is_whistle(event: &RightClickItemEvent<'_>) -> bool {
    Some(event.click.stack.item()) == registry::item(registry::WHISTLE)
}

/// Using a whistle: call the mount, or send it home if it's out.
pub fn on_right_click_item(host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
    let click = event.click;
    let Some(mount) = read_whistle(click.stack) else { return Flow::Continue };
    *event.cancellation_result = InteractionResult::Success;
    let HostSide::Server(host) = host else { return Flow::Cancel };
    let Some(player) = host.player(click.player) else { return Flow::Cancel };
    let out = with(|s| s.out.get(&player.uuid()).map(|o| (o.entity, o.mount.id)));
    if let Some((entity, id)) = out {
        send_home(host, player.uuid(), entity);
        if id == mount.id {
            let _ = player.play_sound(host, "minecraft:block.note_block.flute", SoundSource::Players, 0.7, 0.7);
            return Flow::Cancel;
        }
    }
    call(host, player, mount, true);
    Flow::Cancel
}

/// Brings `mount` to the player's side, saddled, and puts them on it. `whistled` mounts rest a
/// while if they die; a spell's steed (not whistled) just fades.
pub fn call(host: &mut dyn ServerHost, player: PlayerRef, mount: Mount, whistled: bool) -> Option<u32> {
    let now = with(|s| s.tick);
    if let Some(until) = with(|s| s.resting.get(&mount.id).copied()).filter(|t| *t > now) {
        tell(player, format!("{} is still recovering ({}s).", mount.name, (until - now) / 20 + 1));
        return None;
    }
    let level = player.level(host)?;
    let dimension = level.dimension().id(host)?;
    let pos = player.entity().position(host)?;
    let stats = mount.stats();
    let mut attributes = vec![
        attribute("minecraft:movement_speed", stats.speed),
        attribute("minecraft:max_health", stats.health),
        attribute("minecraft:step_height", 1.5),
    ];
    if stats.jump > 0.0 {
        attributes.push(attribute("minecraft:jump_strength", stats.jump));
    }
    let saddle: Compound = [("id".into(), Tag::String("minecraft:saddle".into())), ("count".into(), Tag::Int(1))].into();
    let tame = || -> [(_, Tag); 5] {
        [
            ("Tame".into(), Tag::Byte(1)),
            ("Owner".into(), Tag::IntArray(uuid_ints(player.uuid()).to_vec())),
            ("attributes".into(), Tag::List(attributes.clone())),
            ("Health".into(), Tag::Float((stats.health as f32).to_bits())),
            ("equipment".into(), Tag::Compound([("saddle".into(), Tag::Compound(saddle.clone()))].into())),
        ]
    };
    let nbt: Compound = if mount.breed == Breed::Horse {
        let [a, b, c, d, e] = tame();
        [a, b, c, d, e, ("Variant".into(), Tag::Int(mount.coat as i32))].into()
    } else {
        tame().into()
    };
    let entity = pulses::summon(host, &dimension, mount.breed.entity(), pos, nbt)?;
    if let Some(e) = host.entity(entity) {
        let _ = e.set_custom_name(host, Some(text::colored(mount.name.clone(), 0xE8E2D0)));
        let _ = player.entity().start_riding(host, e, true);
    }
    if let Some(px) = registry::particles() {
        let opts = mod_api::ParticleOptions::simple(px.cloud);
        level.send_particles(host, &opts, None, [pos[0], pos[1] + 0.5, pos[2]], [0.6, 0.3, 0.6], 0.02, 16);
    }
    level.play_sound(host, "minecraft:block.note_block.flute", pos, SoundSource::Players, 0.8, 1.5);
    let neigh = match mount.breed {
        Breed::Camel => "minecraft:entity.camel.ambient",
        Breed::Donkey => "minecraft:entity.donkey.ambient",
        Breed::Nightmare => "minecraft:entity.skeleton_horse.ambient",
        Breed::Horse => "minecraft:entity.horse.ambient",
    };
    level.play_sound(host, neigh, pos, SoundSource::Neutral, 1.0, 1.0);
    with(|s| s.out.insert(player.uuid(), Out { entity, mount, ridden_at: now, last: None, whistled }));
    Some(entity)
}

fn attribute(id: &str, base: f64) -> Tag {
    Tag::Compound([("id".into(), Tag::String(id.into())), ("base".into(), Tag::Double(base.to_bits()))].into())
}

fn send_home(host: &mut dyn ServerHost, player: u128, entity: u32) {
    with(|s| s.out.remove(&player));
    pulses::dismiss(host, entity);
}

/// Each second: riding XP; mounts left alone go home; the dead rest.
pub fn on_server_tick(host: &mut dyn ServerHost) {
    let tick = with(|s| {
        s.tick += 1;
        s.tick
    });
    if tick % 20 != 0 {
        return;
    }
    let out: Vec<(u128, u32, u64, Option<[f64; 3]>, String)> =
        with(|s| s.out.iter().map(|(p, o)| (*p, o.entity, o.ridden_at, o.last, o.mount.name.clone())).collect());
    for (uuid, entity, ridden_at, last, name) in out {
        let Some(player) = host.player(uuid) else {
            send_home(host, uuid, entity);
            continue;
        };
        let Some(e) = host.entity(entity) else {
            // Gone: it died (on_death set it resting) or unloaded.
            with(|s| s.out.remove(&uuid));
            continue;
        };
        let riding = player.entity().vehicle(host).is_some_and(|v| v.id() == entity);
        let (pp, mp) = (player.entity().position(host), e.position(host));
        if riding {
            let here = pp.unwrap_or([0.0; 3]);
            if let Some(prev) = last {
                let d = ((here[0] - prev[0]).powi(2) + (here[2] - prev[2]).powi(2)).sqrt();
                // Teleports and chunk-skips don't count.
                if d > 0.5 && d < 40.0 {
                    let xp = (d * XP_PER_BLOCK).round() as u64;
                    if xp > 0 {
                        session::lock().grant_xp(uuid, Skill::Taming, xp);
                    }
                }
            }
            with(|s| {
                if let Some(o) = s.out.get_mut(&uuid) {
                    o.ridden_at = tick;
                    o.last = Some(here);
                }
            });
            continue;
        }
        with(|s| {
            if let Some(o) = s.out.get_mut(&uuid) {
                o.last = None;
            }
        });
        let far = match (pp, mp) {
            (Some(a), Some(b)) => (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) > 48.0 * 48.0,
            _ => true,
        };
        if far || tick.saturating_sub(ridden_at) > WAIT_TICKS {
            send_home(host, uuid, entity);
            let _ = player.tell(host, text::colored(format!("{name} trots off home. Blow the whistle to call them back."), GREY));
        }
    }
}

/// Only its owner rides a called mount.
pub fn on_mount(host: &mut dyn ServerHost, event: &mut mod_api::EntityMountEvent<'_>) {
    if !event.mounting {
        return;
    }
    let owner = with(|s| s.out.iter().find(|(_, o)| o.entity == event.vehicle).map(|(p, _)| *p));
    let Some(owner) = owner else { return };
    let rider = host.entity(event.entity).and_then(|e| host.living(e)).and_then(|_| host.players().server_players().into_iter().find(|p| p.entity().id() == event.entity));
    // A second seat (camels) is for anyone the owner lets on; strangers can't take the reins.
    let first = host.entity(event.vehicle).and_then(|v| v.passengers(host)).is_none_or(|p| p.is_empty());
    if first && rider.is_some_and(|r| r.uuid() != owner) {
        event.cancelled = true;
    }
}

/// A mount that dies rests a while before it can be called again; it drops nothing.
pub fn on_death(host: &mut dyn ServerHost, entity: u32) {
    let hit = with(|s| {
        let owner = s.out.iter().find(|(_, o)| o.entity == entity).map(|(p, _)| *p)?;
        let o = s.out.remove(&owner)?;
        if o.whistled {
            s.resting.insert(o.mount.id, s.tick + REST_TICKS);
        }
        Some((owner, o.mount.name, o.whistled))
    });
    if let Some((owner, name, whistled)) = hit
        && let Some(p) = host.player(owner)
    {
        let line = if whistled {
            format!("{name} is badly hurt and limps home. They'll be ready again in {} minutes.", REST_TICKS / 1200)
        } else {
            format!("Your {} unravels into mist.", name.to_lowercase())
        };
        let _ = p.tell(host, text::colored(line, 0xE05A47));
    }
}

/// Summoned creatures (mounts and the saddles they wear, wolves) drop nothing.
pub fn on_living_drops(host: &dyn ServerHost, event: &mut mod_api::LivingDropsEvent<'_>) {
    let summoned = host.entity(event.entity).and_then(|e| e.tags(host)).is_some_and(|t| t.iter().any(|t| t == pulses::SUMMON_TAG));
    if summoned {
        event.drops.clear();
    }
}

/// A player left: their mount goes home.
pub fn on_logout(host: &mut dyn ServerHost, player: u128) {
    if let Some(entity) = with(|s| s.out.get(&player).map(|o| o.entity)) {
        send_home(host, player, entity);
    }
}

/// Stables: sell the player a mount of `breed`.
pub fn buy(host: &mut dyn ServerHost, player: PlayerRef, breed: Breed) {
    let Some(price) = breed.price() else { return };
    if !quests::charge(host, player, price) {
        tell(player, "You can't afford that.");
        return;
    }
    let mount = Mount::new(breed, &mut session::lock().rng);
    let title = mount.title();
    let name = mount.name.clone();
    if let Some(stack) = make_whistle(host, &mount) {
        let _ = player.give_stack(host, stack);
    }
    let _ = player.tell(
        host,
        text::line([
            text::bold(format!("{name} the {title}"), 0xD8B070),
            text::colored(format!(" is yours, for {}. Use the whistle to call them.", economy::price_words(price)), GREY),
        ]),
    );
    let _ = player.play_sound(host, "minecraft:entity.horse.ambient", SoundSource::Neutral, 0.8, 1.1);
}

/// Stables: train the mount whose whistle is in the player's main hand.
pub fn train(host: &mut dyn ServerHost, player: PlayerRef) {
    let Some(slot) = player.selected_slot(host) else { return };
    let held = player.inventory_slots(host).unwrap_or_default().into_iter().find(|(s, _)| *s == slot as u32).map(|(_, st)| st);
    let Some(mut mount) = held.as_ref().and_then(read_whistle) else {
        tell(player, "Hold your mount's whistle so I know which one.");
        return;
    };
    let Some(cost) = mount.training_cost() else {
        tell(player, format!("{} is as fine as a mount can be.", mount.name));
        return;
    };
    if !quests::charge(host, player, cost) {
        tell(player, format!("Training {} costs {}.", mount.name, economy::price_words(cost)));
        return;
    }
    mount.tier += 1;
    if let Some(stack) = make_whistle(host, &mount) {
        let _ = player.set_inventory_slot(host, slot as u32, Some(stack));
    }
    // A mount that's out comes back as it now is.
    if let Some(entity) = with(|s| s.out.get(&player.uuid()).filter(|o| o.mount.id == mount.id).map(|o| o.entity)) {
        send_home(host, player.uuid(), entity);
    }
    let _ = player.tell(
        host,
        text::line([
            text::bold(format!("{} is now a {}! ", mount.name, mount.title()), GOLD),
            text::colored(mount.describe(), GREY),
        ]),
    );
    let _ = player.play_sound(host, "minecraft:entity.player.levelup", SoundSource::Players, 0.6, 1.3);
}

/// A crypt boss's nightmare: a whistle for a fresh one at tier II.
pub fn nightmare_whistle(host: &dyn ServerHost) -> Option<ItemStack> {
    let mut mount = Mount::new(Breed::Nightmare, &mut session::lock().rng);
    mount.tier = 2;
    make_whistle(host, &mount)
}

