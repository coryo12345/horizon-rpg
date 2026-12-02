//! Player lifecycle: loading profiles into sessions, saving them, and showing what happened.
use super::attachments::{MANA, PROFILE};
use crate::rpg::magic::Mana;
use super::session::{self, Notice};
use super::skills;
use super::text::{self, GOLD, GREY, WHITE};
use crate::rpg::skills::{Rank, Skill};
use mod_api::{Holder, PlayerLoggedInEvent, PlayerLoggedOutEvent, ServerHost, SoundSource, Text};
use std::collections::BTreeMap;

pub fn on_login(host: &mut dyn ServerHost, event: &PlayerLoggedInEvent<'_>) {
    load(host, event.player);
    if let Some(player) = host.player(event.player) {
        let welcome = text::line([
            text::bold("Horizon RPG ", GOLD),
            text::colored("— your skills grow as you play. Try ", GREY),
            text::colored("/rpg skills", WHITE),
        ]);
        let _ = player.tell(host, welcome);
    }
}

pub fn on_logout(host: &mut dyn ServerHost, event: &PlayerLoggedOutEvent<'_>) {
    let left = session::lock().leave(event.player);
    if let Some(s) = left {
        if s.dirty
            && let Err(e) = PROFILE.set(host, Holder::Player(event.player), s.profile)
        {
            super::log::rpg_warn!("could not save profile on logout: {e:?}");
        }
        let _ = MANA.set(host, Holder::Player(event.player), s.mana);
    }
}

/// Loads a player's saved profile into a session.
fn load(host: &mut dyn ServerHost, uuid: u128) {
    let Some(player) = host.player(uuid) else { return };
    let profile = match PROFILE.get(host, Holder::Player(uuid)) {
        Ok(p) => p,
        Err(e) => {
            super::log::rpg_warn!("could not load profile, starting fresh: {e:?}");
            Default::default()
        }
    };
    let mana = MANA.get(host, Holder::Player(uuid)).unwrap_or_default();
    session::lock().join(uuid, player.entity().id(), profile, mana);
}

/// Server forgets everyone when the world closes (single player can open another world in the
/// same process).
pub fn on_server_stopped() {
    let mut sessions = session::lock();
    sessions.players.clear();
    sessions.by_entity.clear();
    sessions.combat.clear();
    sessions.pending_breaks.clear();
    sessions.spawns.clear();
}

/// End of each server tick: resolve queued events, save changed profiles, show notices.
pub fn on_tick_end(host: &mut dyn ServerHost) {
    // Keep entity ids current, and pick up anyone the login hook missed.
    let online = host.players().server_players();
    if let Some(now) = online.first().and_then(|p| p.level(host)).and_then(|l| l.game_time(host)) {
        let mut sessions = session::lock();
        sessions.now = now.max(0) as u64;
        let now = sessions.now;
        for s in sessions.players.values_mut() {
            s.buffs.retain(|(_, until)| *until > now);
        }
    }
    for player in &online {
        let uuid = player.uuid();
        let known = session::lock().players.contains_key(&uuid);
        if known {
            let sneaking = player.entity().is_crouching(host).unwrap_or(false);
            let mut sessions = session::lock();
            sessions.track_entity(uuid, player.entity().id());
            if let Some(s) = sessions.players.get_mut(&uuid) {
                s.sneaking = sneaking;
            }
        } else {
            load(host, uuid);
        }
    }

    skills::resolve_combat(host);
    regenerate_mana();
    super::quests::on_tick(host);
    super::gear::on_tick(host);
    super::delves::on_tick(host);
    super::trials::on_tick(host);
    super::story::on_tick(host);
    send_maps(host);

    let mut work = Vec::new();
    let mut mana_work = Vec::new();
    {
        let mut sessions = session::lock();
        sessions.pending_breaks.clear();
        for (uuid, s) in sessions.players.iter_mut() {
            if s.dirty || !s.notices.is_empty() {
                let profile = s.dirty.then(|| s.profile.clone());
                s.dirty = false;
                work.push((*uuid, profile, std::mem::take(&mut s.notices), s.profile.clone()));
            }
            if s.mana_dirty {
                s.mana_dirty = false;
                mana_work.push((*uuid, s.mana));
            }
        }
    }
    for (uuid, mana) in mana_work {
        let _ = MANA.set(host, Holder::Player(uuid), mana);
    }
    for (uuid, saved, notices, current) in work {
        if let Some(profile) = saved
            && let Err(e) = PROFILE.set(host, Holder::Player(uuid), profile)
        {
            super::log::rpg_warn!("could not save profile: {e:?}");
        }
        if !notices.is_empty() {
            show_notices(host, uuid, &notices, &current);
        }
    }
}

fn show_notices(host: &mut dyn ServerHost, uuid: u128, notices: &[Notice], profile: &crate::rpg::profile::PlayerProfile) {
    let Some(player) = host.player(uuid) else { return };
    // XP gained this tick, summed per skill.
    let mut gained: BTreeMap<Skill, u64> = BTreeMap::new();
    for n in notices {
        if let Notice::Xp { skill, amount } = n {
            *gained.entry(*skill).or_default() += amount;
        }
    }
    // A refusal or a combat callout takes the action bar over XP for this tick.
    let refused = notices.iter().rev().find_map(|n| match n {
        Notice::Refused(text) => Some(text.clone()),
        _ => None,
    });
    let callout = notices.iter().rev().find_map(|n| match n {
        Notice::Callout(text) => Some(*text),
        _ => None,
    });
    let quest = notices.iter().rev().find_map(|n| match n {
        Notice::Quest(a) if !a.complete() => Some(a.clone()),
        _ => None,
    });
    if let Some(refused) = refused {
        let _ = player.action_bar(host, text::colored(refused, text::RED));
    } else if let Some(a) = quest {
        let bar = text::line([text::colored(format!("{} ", a.title), GOLD), text::colored(format!("{}/{}", a.progress, a.goal), WHITE)]);
        let _ = player.action_bar(host, bar);
    } else if let Some(callout) = callout {
        let _ = player.action_bar(host, text::bold(callout, GOLD));
    } else if profile.settings.xp_popups
        && let Some((skill, amount)) = gained.iter().max_by_key(|(_, a)| **a)
    {
        let p = profile.skills.get(*skill);
        let bar = text::line([
            text::colored(format!("+{amount} {} ", skill.name()), skill.color()),
            text::colored(format!("Lv {} · {}", p.level, p.progress_label()), GREY),
        ]);
        let _ = player.action_bar(host, bar);
    }
    for n in notices {
        if let Notice::Quest(a) = n
            && a.complete()
            && !a.next.is_empty()
        {
            let line = text::line([
                text::bold("Objective complete: ", GOLD),
                text::bold(format!("{}. ", a.title), WHITE),
                text::colored(format!("{}.", a.next), GREY),
            ]);
            let _ = player.tell(host, line);
            let _ = player.play_sound(host, "minecraft:entity.experience_orb.pickup", SoundSource::Players, 0.7, 0.8);
        }
        if let Notice::AbilityUnlocked { ability, slot } = n {
            let where_ = match slot {
                Some(i) => format!(" It's on your ability bar, slot {}.", i + 1),
                None => " Put it on your ability bar from the Character sheet (K).".to_string(),
            };
            let line = text::line([
                text::bold("New ability: ", GOLD),
                text::bold(format!("{}! ", ability.name()), ability.skill().color()),
                text::colored(format!("{}{where_}", ability.description()), GREY),
            ]);
            let _ = player.tell(host, line);
            let _ = player.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 0.5, 1.0);
        }
        let Notice::LevelUp(up) = n else { continue };
        let mut msg = vec![
            text::bold(format!("{} ", up.skill.name()), up.skill.color()),
            text::colored(format!("reached level {}!", up.to), WHITE),
        ];
        let (old_rank, new_rank) = (Rank::of(up.from), Rank::of(up.to));
        if new_rank > old_rank {
            msg.push(text::colored(" You are now ", GREY));
            msg.push(text::bold(format!("{} ", new_rank.name()), GOLD));
            msg.push(text::colored(format!("in {}.", up.skill.name()), GREY));
        }
        let _ = player.tell(host, text::line(msg));
        let _ = player.play_sound(host, "minecraft:entity.player.levelup", SoundSource::Players, 0.6, 1.2);
    }
}

/// A one-line summary of a player's skills, for chat.
pub fn skills_report(profile: &crate::rpg::profile::PlayerProfile, name: &str) -> Vec<Text> {
    let mut lines = vec![text::line([
        text::bold(format!("{name}'s skills "), GOLD),
        text::colored(format!("(power level {})", profile.skills.power_level()), GREY),
    ])];
    for skill in Skill::ALL {
        let p = profile.skills.get(skill);
        lines.push(text::line([
            text::colored(format!("  {:<12}", skill.name()), skill.color()),
            text::colored(format!("Lv {:>3} ", p.level), WHITE),
            text::colored(
                format!("{} · {}", Rank::of(p.level).name(), p.progress_label()),
                GREY,
            ),
        ]));
    }
    lines
}

/// Players who don't have the realm's map yet get it (once the realm is planned).
fn send_maps(host: &mut dyn ServerHost) {
    let waiting: Vec<u128> = session::lock().players.iter().filter(|(_, s)| !s.atlas_sent).map(|(u, _)| *u).collect();
    for uuid in waiting {
        let Some(player) = host.player(uuid) else { continue };
        let Some(realm) = player.level(host).and_then(|l| l.seed(host)).and_then(super::worldgen::realm_for) else { continue };
        let atlas = realm.atlas();
        if super::net::send_atlas(host, player, &atlas)
            && let Some(s) = session::lock().players.get_mut(&uuid)
        {
            s.atlas_sent = true;
        }
    }
}

/// Every half second: refresh each player's maximum mana and regenerate.
fn regenerate_mana() {
    const EVERY: u64 = 10;
    let mut sessions = session::lock();
    sessions.ticks += 1;
    if sessions.ticks % EVERY != 0 {
        return;
    }
    for s in sessions.players.values_mut() {
        let level = s.profile.skills.level(crate::rpg::skills::Skill::Magic);
        let max = Mana::max_for(level, s.gear.mana);
        let before = s.mana;
        s.mana.set_max(max);
        s.mana.regen(Mana::regen_for(level, 1.0 + s.gear.mana_regen), EVERY as f32 / 20.0);
        if s.mana != before {
            s.mana_dirty = true;
        }
    }
}
