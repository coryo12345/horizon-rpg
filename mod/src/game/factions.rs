//! Reputation in the world: recording deeds for the kingdoms they touch, telling players when
//! their standing changes, and reading a player's standing for prices, rewards and talk. The
//! rules live in `rpg::faction`.
use super::session;
use super::text::{self, GREY};
use super::worldgen::realm_for;
use crate::rpg::faction::{Deed, Relation, Standing, relation};
use crate::rpg::npc::Npc;
use mod_api::{PlayerRef, ServerHost, Text};

/// The kingdom an NPC belongs to (their `kingdom:N` tag).
pub fn kingdom_of(npc: &Npc) -> Option<u16> {
    npc.tags.iter().find_map(|t| t.strip_prefix("kingdom:")?.parse().ok())
}

/// The kingdom a settlement lies in.
pub fn kingdom_of_settlement(host: &dyn ServerHost, player: PlayerRef, settlement: u16) -> Option<u16> {
    let realm = player.level(host).and_then(|l| l.seed(host)).and_then(realm_for)?;
    realm.plan.settlement(settlement).map(|s| s.kingdom)
}

/// The kingdom a place (POI) lies in.
pub fn kingdom_of_poi(host: &dyn ServerHost, player: PlayerRef, poi: u16) -> Option<u16> {
    let realm = player.level(host).and_then(|l| l.seed(host)).and_then(realm_for)?;
    realm.plan.pois.get(poi as usize)?.kingdom
}

/// A player's standing with a kingdom.
pub fn standing(player: u128, kingdom: u16) -> Standing {
    session::lock().players.get(&player).map_or(Standing::Neutral, |s| s.profile.reputation.standing(kingdom))
}

/// A deed for a kingdom: reputation moves (spilling to allies and rivals); the player hears of
/// any standing that changed.
pub fn record(host: &mut dyn ServerHost, player: PlayerRef, kingdom: u16, deed: Deed) {
    let Some(realm) = player.level(host).and_then(|l| l.seed(host)).and_then(realm_for) else { return };
    let changes = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&player.uuid()) else { return };
        s.dirty = true;
        s.profile.reputation.record(&realm.plan, kingdom, deed)
    };
    for (k, before, after) in changes {
        let Some(kingdom) = realm.plan.kingdom(k) else { continue };
        let verb = if after > before { "rises" } else { "falls" };
        let mut line = vec![
            text::colored(format!("Your standing with the {} {verb} to ", kingdom.full_name()), GREY),
            text::bold(after.name(), after.color()),
            text::colored(".", GREY),
        ];
        if after == Standing::Exalted {
            line.push(text::colored(format!(" You are hailed as a Champion of {}!", kingdom.name), 0xF2C14E));
        }
        let _ = player.tell(host, text::line(line));
    }
}

/// `/rpg reputation`: standing with every kingdom, and how the kingdoms regard each other.
pub fn report(host: &mut dyn ServerHost, player: PlayerRef) -> Vec<Text> {
    let Some(realm) = player.level(host).and_then(|l| l.seed(host)).and_then(realm_for) else { return Vec::new() };
    let rep = session::lock().players.get(&player.uuid()).map(|s| s.profile.reputation.clone()).unwrap_or_default();
    let mut out = vec![text::colored("Your standing:", 0xF2C14E)];
    for k in &realm.plan.kingdoms {
        let s = rep.standing(k.id);
        let friends: Vec<&str> =
            realm.plan.kingdoms.iter().filter(|o| o.id != k.id && relation(&realm.plan, k.id, o.id) == Relation::Allied).map(|o| o.name.as_str()).collect();
        let foes: Vec<&str> =
            realm.plan.kingdoms.iter().filter(|o| o.id != k.id && relation(&realm.plan, k.id, o.id) == Relation::Rival).map(|o| o.name.as_str()).collect();
        let mut politics = String::new();
        if !friends.is_empty() {
            politics.push_str(&format!(" · allied with {}", friends.join(", ")));
        }
        if !foes.is_empty() {
            politics.push_str(&format!(" · rivals of {}", foes.join(", ")));
        }
        out.push(text::line([
            text::colored(format!("  {}: ", k.full_name()), 0xE8E2D0),
            text::bold(s.name(), s.color()),
            text::colored(format!(" ({}){politics}", rep.get(k.id)), GREY),
        ]));
    }
    out
}
