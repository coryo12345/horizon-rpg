//! Quests in the game: taking them on and handing them in (from conversations), paying rewards,
//! and advancing objectives from kills and where players walk. The quest rules live in
//! `rpg::quest`; this module reads inventories and moves items.
use super::magic;
use super::session::{self, Notice};
use super::text::{self, GOLD, GREY, WHITE};
use crate::rpg::economy::{self, COINS};
use crate::rpg::magic::Spell;
use crate::rpg::quest::{Objective, Quest};
use mod_api::{Compound, LivingDeathEvent, PlayerRef, ServerHost, SoundSource, Tag, item::item_stack::ItemStack};
use std::collections::HashMap;

/// How many of each item a player carries (main inventory, hotbar and off hand).
pub fn counts(host: &dyn ServerHost, player: PlayerRef) -> HashMap<String, u32> {
    let mut out = HashMap::new();
    for (slot, stack) in player.inventory_slots(host).unwrap_or_default() {
        if slot <= 35 || slot == 40 {
            *out.entry(stack.item().id(host)).or_default() += stack.count();
        }
    }
    out
}

/// Takes up to `n` of an item from a player; returns how many were taken.
pub fn take(host: &mut dyn ServerHost, player: PlayerRef, id: &str, n: u32) -> u32 {
    let mut left = n;
    for (slot, stack) in player.inventory_slots(host).unwrap_or_default() {
        if left == 0 {
            break;
        }
        if !(slot <= 35 || slot == 40) || stack.item().id(host) != id {
            continue;
        }
        let k = stack.count().min(left);
        left -= k;
        let rest = stack.shrink(k);
        let _ = player.set_inventory_slot(host, slot, rest);
    }
    n - left
}

/// A stack of `n` of an item by id (None if the id is unknown).
pub fn stack(host: &dyn ServerHost, id: &str, n: u32) -> Option<ItemStack> {
    let nbt: Compound = [("id".into(), Tag::String(id.into())), ("count".into(), Tag::Int(n.max(1) as i32))].into();
    ItemStack::from_nbt(host, &nbt)
}

/// Gives a player `n` of an item, in stacks of at most 64 (what doesn't fit drops at their feet).
pub fn give(host: &mut dyn ServerHost, player: PlayerRef, id: &str, n: u32) {
    let max = if economy::info(id).is_some_and(|i| matches!(i.kind, economy::Goods::Tool | economy::Goods::Weapon | economy::Goods::Armor))
        || id.ends_with("_bucket")
        || id == "minecraft:cake"
    {
        1
    } else {
        64
    };
    let mut left = n;
    while left > 0 {
        let k = left.min(max);
        left -= k;
        if let Some(s) = stack(host, id, k) {
            let _ = player.give_stack(host, s);
        }
    }
}

/// A player's coins as [copper, silver, gold] counts.
pub fn purse(counts: &HashMap<String, u32>) -> [u32; 3] {
    COINS.map(|(id, _)| counts.get(id).copied().unwrap_or(0))
}

pub fn purse_value(counts: &HashMap<String, u32>) -> u32 {
    let p = purse(counts);
    p[0] + p[1] * 10 + p[2] * 100
}

/// Gives coins worth `copper`, in the fewest coins.
pub fn give_coins(host: &mut dyn ServerHost, player: PlayerRef, copper: u32) {
    let coins = economy::coins_for(copper);
    for (i, (id, _)) in COINS.iter().enumerate() {
        if coins[i] > 0 {
            give(host, player, id, coins[i]);
        }
    }
}

/// Takes `price` in coins from a player, giving change. False (and nothing taken) if they can't
/// afford it.
pub fn charge(host: &mut dyn ServerHost, player: PlayerRef, price: u32) -> bool {
    let have = purse(&counts(host, player));
    let Some((take_coins, change)) = economy::pay(have, price) else { return false };
    for (i, (id, _)) in COINS.iter().enumerate() {
        if take_coins[i] > 0 {
            take(host, player, id, take_coins[i]);
        }
    }
    for (i, (id, _)) in COINS.iter().enumerate() {
        if change[i] > 0 {
            give(host, player, id, change[i]);
        }
    }
    true
}

/// Adds a quest to a player's log.
pub fn accept(host: &mut dyn ServerHost, player: PlayerRef, quest: Quest) {
    let title = quest.title.clone();
    let what = quest.objective.describe();
    let ok = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { return };
        let ok = s.profile.quests.accept(quest);
        s.dirty |= ok;
        ok
    };
    if ok {
        let line = text::line([text::bold("New quest: ", GOLD), text::bold(format!("{title} "), WHITE), text::colored(format!("— {what}."), GREY)]);
        let _ = player.tell(host, line);
        let _ = player.play_sound(host, "minecraft:item.book.page_turn", SoundSource::Players, 1.0, 1.0);
    }
}

/// Finishes quest `i` if its objective is really met: takes gathered items, pays the reward.
pub fn complete(host: &mut dyn ServerHost, player: PlayerRef, i: usize) -> bool {
    let carried = counts(host, player);
    let have = |id: &str| carried.get(id).copied().unwrap_or(0);
    let done = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { return false };
        let ready = s.profile.quests.active.get(i).is_some_and(|a| a.done(&have));
        if !ready {
            return false;
        }
        s.dirty = true;
        s.profile.quests.complete(i)
    };
    let Some(done) = done else { return false };
    let q = done.quest;
    if let Objective::Gather { item, count, .. } = &q.objective {
        take(host, player, item, *count);
    }
    let r = &q.reward;
    // The giver's kingdom pays its friends better, and remembers the help.
    let kingdom = if q.id.giver.is_traveller() { None } else { super::factions::kingdom_of_settlement(host, player, q.id.giver.settlement) };
    let favour = kingdom.map_or(1.0, |k| super::factions::standing(player.uuid(), k).reward_factor());
    let coins = (r.coins as f64 * super::config::get().quest_reward_multiplier * favour).round() as u32;
    if coins > 0 {
        give_coins(host, player, coins);
    }
    if let Some((id, n)) = &r.item {
        give(host, player, id, *n);
    }
    if r.tome {
        let seed = (q.id.giver.plot as u64) << 16 ^ q.id.day as u64;
        let spell = Spell::ALL[(seed as usize).wrapping_mul(2654435761) % Spell::ALL.len()];
        if let Some(t) = magic::make_tome(host, spell, 1 + (seed % 2) as u8) {
            let _ = player.give_stack(host, t);
        }
    }
    if r.xp > 0 {
        let _ = player.give_experience_points(host, r.xp);
    }
    if let Some((skill, xp)) = r.skill_xp {
        session::lock().grant_xp(player.uuid(), skill, xp as u64);
    }
    let line = text::line([text::bold("Quest complete: ", GOLD), text::bold(format!("{} ", q.title), WHITE), text::colored(format!("— {}.", r.describe()), GREY)]);
    let _ = player.tell(host, line);
    if let Some(k) = kingdom {
        super::factions::record(host, player, k, crate::rpg::faction::Deed::Quest(r.coins));
    }
    let _ = player.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 0.6, 1.0);
    if let Some(step) = q.story {
        super::story::advanced(host, player, step);
    }
    true
}

/// A creature died: if a player killed it, count it for their hunts.
pub fn on_death(host: &mut dyn ServerHost, event: &LivingDeathEvent<'_>) {
    let killer = event.source.causing;
    if killer <= 0 {
        return;
    }
    let Some(pos) = host.entity(event.entity).and_then(|e| e.position(host)) else { return };
    let mut sessions = session::lock();
    let Some(uuid) = sessions.by_entity.get(&(killer as u32)).copied() else { return };
    let Some(s) = sessions.players.get_mut(&uuid) else { return };
    let advances = s.profile.quests.on_kill(event.kind, [pos[0].floor() as i32, pos[2].floor() as i32]);
    if !advances.is_empty() {
        s.dirty = true;
        s.notices.extend(advances.into_iter().map(Notice::Quest));
    }
}

/// Once a second: players arriving at places they were sent to.
pub fn on_tick(host: &mut dyn ServerHost) {
    let ticks = session::lock().ticks;
    if ticks % 20 != 5 {
        return;
    }
    let online = host.players().server_players();
    for player in online {
        let Some(p) = player.entity().position(host) else { continue };
        let at = [p[0].floor() as i32, p[2].floor() as i32];
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { continue };
        let advances = s.profile.quests.on_position(at);
        if !advances.is_empty() {
            s.dirty = true;
            s.notices.extend(advances.into_iter().map(Notice::Quest));
        }
    }
}

/// Journal requests: abandon or pin.
pub fn abandon(host: &mut dyn ServerHost, player: PlayerRef, i: usize) {
    let story = session::lock().players.get(&player.uuid()).and_then(|s| s.profile.quests.active.get(i).map(|a| a.quest.story.is_some()));
    if story == Some(true) {
        let _ = player.tell(host, text::colored("The main story can't be abandoned. It will wait for you.", GREY));
        return;
    }
    let gone = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { return };
        let q = s.profile.quests.abandon(i);
        s.dirty |= q.is_some();
        q
    };
    if let Some(q) = gone {
        let _ = player.tell(host, text::colored(format!("Abandoned \"{}\".", q.quest.title), GREY));
    }
}

pub fn pin(player: PlayerRef, i: usize) {
    let mut sessions = session::lock();
    let Some(s) = sessions.players.get_mut(&player.uuid()) else { return };
    if i < s.profile.quests.active.len() {
        s.profile.quests.pinned = Some(i as u8);
        s.dirty = true;
    }
}
