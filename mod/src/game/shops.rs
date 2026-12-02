//! Trading with NPCs: the server builds a trader's shop (`rpg::economy::shop`), sends it to the
//! player's screen, and carries out each purchase and sale after checking it.
use super::net;
use super::npc::resident_near;
use super::quests::{charge, counts, give, give_coins, purse_value, take};
use super::session::{self, Notice};
use crate::rpg::economy::shop::{Shop, ShopView};
use crate::rpg::npc::schedule::DAY;
use mod_api::{PlayerRef, ServerHost, SoundSource};

/// The trader's shop and its screen for `player`, if they're close enough to trade.
fn build(host: &mut dyn ServerHost, player: PlayerRef, entity: u32) -> Option<(Shop, ShopView)> {
    let (realm, id, day_time) = resident_near(host, player, entity)?;
    let at = host.entity(entity).and_then(|e| e.position(host)).map_or([0, 0], |p| [p[0] as i32, p[2] as i32]);
    let (npc, home) = super::npc::person(&realm, id, at)?;
    let settlement = realm.plan.settlement(home)?;
    let kingdom = realm.plan.kingdom(settlement.kingdom)?;
    if !npc.profession.trades() {
        return None;
    }
    let mut shop = Shop::of(&npc, kingdom, day_time / DAY);
    // Prices follow how the kingdom regards you: dearer to its enemies, kinder to its friends.
    let factor = super::factions::standing(player.uuid(), kingdom.id).price_factor();
    if !super::factions::standing(player.uuid(), kingdom.id).will_deal() {
        return None;
    }
    shop.reprice(factor);
    let carried = counts(host, player);
    let held: Vec<(String, u32)> = carried.iter().map(|(k, v)| (k.clone(), *v)).collect();
    let view = ShopView {
        entity,
        name: npc.full_name(),
        title: npc.title(&settlement.name),
        purse: purse_value(&carried),
        sells: shop.sells.clone(),
        buys: shop.offers_for(&held),
    };
    Some((shop, view))
}

pub fn open(host: &mut dyn ServerHost, player: PlayerRef, entity: u32) {
    let view = build(host, player, entity).map(|(_, v)| v);
    net::send_shop(host, player, view.as_ref());
}

fn refuse(player: PlayerRef, msg: &str) {
    session::lock().notify(player.uuid(), Notice::Refused(msg.into()));
}

pub fn buy(host: &mut dyn ServerHost, player: PlayerRef, entity: u32, line: usize) {
    let Some((shop, _)) = build(host, player, entity) else {
        net::send_shop(host, player, None);
        return;
    };
    let Some(l) = shop.sells.get(line) else { return };
    if !charge(host, player, l.price) {
        refuse(player, "You can't afford that.");
    } else {
        give(host, player, &l.item, l.count);
        let _ = player.play_sound(host, "minecraft:entity.villager.yes", SoundSource::Neutral, 0.6, 1.1);
    }
    open(host, player, entity);
}

pub fn sell(host: &mut dyn ServerHost, player: PlayerRef, entity: u32, item: &str, all: bool) {
    let Some((shop, _)) = build(host, player, entity) else {
        net::send_shop(host, player, None);
        return;
    };
    let Some(price) = shop.buy_price(item) else {
        refuse(player, "They don't want that.");
        return;
    };
    let held = counts(host, player).get(item).copied().unwrap_or(0);
    let n = if all { held } else { held.min(1) };
    let sold = take(host, player, item, n);
    if sold > 0 {
        give_coins(host, player, sold * price);
        let _ = player.play_sound(host, "minecraft:entity.experience_orb.pickup", SoundSource::Neutral, 0.4, 1.4);
    }
    open(host, player, entity);
}
