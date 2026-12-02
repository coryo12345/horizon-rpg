//! The server's in-memory view of online players.
//!
//! Several hooks that matter to skills (block drops, damage) receive restricted hosts that can't
//! read attachments. So while a player is online, their [`PlayerProfile`] lives here: loaded at
//! login, read and changed by any hook, and written back to the synced attachment at the end of
//! each server tick when it changed.
//!
//! Rule: never call into the host while holding [`SESSIONS`]'s lock (a host call can fire one of
//! our hooks, which would lock again). Lock, compute, unlock, then act.
use crate::rpg::abilities::Ability;
use crate::rpg::magic::Mana;
use crate::rpg::profile::PlayerProfile;
use crate::rpg::skills::{LevelUp, MAX_LEVEL, Skill};
use crate::rpg::util::rng::Rng;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

/// Something that happened to a player that the next tick should show them.
#[derive(Clone, Debug)]
pub enum Notice {
    Xp { skill: Skill, amount: u64 },
    LevelUp(LevelUp),
    /// A short combat callout for the action bar ("Critical hit!").
    Callout(&'static str),
    /// A message for the action bar, in red (a refused ability, say).
    Refused(String),
    /// A new ability unlocked, and the bar slot it went into.
    AbilityUnlocked { ability: Ability, slot: Option<usize> },
    /// A quest moved on.
    Quest(crate::rpg::quest::Advance),
}

#[derive(Debug)]
pub struct Session {
    pub profile: PlayerProfile,
    pub mana: Mana,
    /// Mana changed since it was last written to its attachment.
    pub mana_dirty: bool,
    /// The player's current entity id (changes on respawn and dimension change).
    pub entity: u32,
    /// The profile changed since it was last written to the attachment.
    pub dirty: bool,
    /// Whether the player was sneaking at the last tick (for graceful rolls).
    pub sneaking: bool,
    pub notices: Vec<Notice>,
    /// Running buffs and the game tick each ends at (not saved: they're short).
    pub buffs: Vec<(Ability, u64)>,
    /// What worn and held gear adds (refreshed each second).
    pub gear: crate::rpg::loot::GearStats,
    /// Holding Dawnstring (its arrows burn the undead).
    pub dawnstring: bool,
    /// Whether this session's client has the realm's map.
    pub atlas_sent: bool,
}

impl Session {
    /// Whether a buff is running at `now`.
    pub fn has_buff(&self, ability: Ability, now: u64) -> bool {
        self.buffs.iter().any(|(a, until)| *a == ability && *until > now)
    }

    /// Ends a buff early (Tree Feller is spent by one tree).
    pub fn end_buff(&mut self, ability: Ability) {
        self.buffs.retain(|(a, _)| *a != ability);
    }
}

/// A hit with an imbued weapon, for its element to act on at the end of the tick.
#[derive(Clone, Copy, Debug)]
pub struct ImbuedHit {
    pub player: u128,
    pub target: u32,
    pub imbue: crate::rpg::loot::Imbue,
    pub damage: f32,
    pub roll: f64,
}

/// A hit with one of the mod's weapons, for its art to act on at the end of the tick.
#[derive(Clone, Copy, Debug)]
pub struct ArtHit {
    pub player: u128,
    pub target: u32,
    pub art: crate::rpg::loot::arts::Art,
    pub damage: f32,
    pub streak: u32,
}

/// A hit or hurt seen by a restricted-host hook, resolved at the next server tick.
#[derive(Clone, Debug)]
pub enum CombatEvent {
    /// A player dealt `damage` to an entity of type `target`.
    Dealt { player: u128, damage_type: String, target: String, damage: f32 },
    /// A player took `damage`.
    Taken { player: u128, damage_type: String, damage: f32 },
}

/// An entity to spawn at the next tick of its level: `summon` only works while a level is in
/// place, which a payload handler doesn't have.
#[derive(Clone, Debug)]
pub struct PendingSpawn {
    pub dimension: String,
    pub kind: &'static str,
    pub pos: [f64; 3],
    pub nbt: mod_api::Compound,
}

/// A block break `break_block` judged, for `block_drops` to finish.
#[derive(Clone, Copy, Debug)]
pub struct PendingBreak {
    pub player: u128,
    pub pos: [i32; 3],
    pub skill: Skill,
}

pub struct Sessions {
    pub players: HashMap<u128, Session>,
    pub by_entity: HashMap<u32, u128>,
    pub combat: Vec<CombatEvent>,
    /// Imbued weapon hits this tick.
    pub imbued: Vec<ImbuedHit>,
    /// Weapon-art hits this tick.
    pub art_hits: Vec<ArtHit>,
    /// Each player's run of melee hits: (hits, game time of the last).
    pub streaks: HashMap<u128, (u32, u64)>,
    pub pending_breaks: Vec<PendingBreak>,
    pub spawns: Vec<PendingSpawn>,
    pub rng: Rng,
    /// The overworld's game time at the last server tick, for hooks that can't read it.
    pub now: u64,
    /// Server ticks since start (for periodic work such as mana regeneration).
    pub ticks: u64,
}

impl Sessions {
    fn new() -> Self {
        Self {
            players: HashMap::new(),
            by_entity: HashMap::new(),
            combat: Vec::new(),
            imbued: Vec::new(),
            art_hits: Vec::new(),
            streaks: HashMap::new(),
            pending_breaks: Vec::new(),
            spawns: Vec::new(),
            rng: Rng::new(0x5EED_0F_5E55_1045),
            now: 0,
            ticks: 0,
        }
    }

    pub fn join(&mut self, uuid: u128, entity: u32, profile: PlayerProfile, mana: Mana) {
        self.by_entity.insert(entity, uuid);
        self.players.insert(uuid, Session {
            profile,
            mana,
            mana_dirty: true,
            entity,
            dirty: false,
            sneaking: false,
            notices: Vec::new(),
            buffs: Vec::new(),
            gear: Default::default(),
            dawnstring: false,
            atlas_sent: false,
        });
    }

    pub fn leave(&mut self, uuid: u128) -> Option<Session> {
        let session = self.players.remove(&uuid)?;
        self.by_entity.retain(|_, u| *u != uuid);
        Some(session)
    }

    /// Records a player's current entity id.
    pub fn track_entity(&mut self, uuid: u128, entity: u32) {
        if let Some(s) = self.players.get_mut(&uuid)
            && s.entity != entity
        {
            self.by_entity.remove(&s.entity);
            s.entity = entity;
            self.by_entity.insert(entity, uuid);
        }
    }

    pub fn player_for_entity(&self, entity: i32) -> Option<u128> {
        u32::try_from(entity).ok().and_then(|e| self.by_entity.get(&e).copied())
    }

    pub fn level(&self, uuid: u128, skill: Skill) -> u32 {
        self.players.get(&uuid).map_or(0, |s| s.profile.skills.level(skill))
    }

    /// Queues a notice for a player.
    pub fn notify(&mut self, uuid: u128, notice: Notice) {
        if let Some(s) = self.players.get_mut(&uuid) {
            s.notices.push(notice);
        }
    }

    /// Adds skill XP and queues the notices it causes.
    pub fn grant_xp(&mut self, uuid: u128, skill: Skill, amount: u64) {
        let Some(s) = self.players.get_mut(&uuid) else { return };
        if amount == 0 || s.profile.skills.level(skill) >= MAX_LEVEL {
            return;
        }
        // Gear of wisdom speeds learning.
        let multiplier = (1.0 + s.gear.xp_bonus as f64) * crate::game::config::get().xp_multiplier;
        let amount = ((amount as f64) * multiplier).round() as u64;
        if amount == 0 {
            return;
        }
        let level_up = s.profile.skills.add_xp(skill, amount);
        s.dirty = true;
        s.notices.push(Notice::Xp { skill, amount });
        for a in s.profile.quests.on_xp(skill, amount) {
            s.notices.push(Notice::Quest(a));
        }
        if let Some(up) = level_up {
            s.notices.push(Notice::LevelUp(up));
            for ability in Ability::unlocked_between(up.skill, up.from, up.to) {
                let slot = s.profile.bar.assign(ability.key());
                s.notices.push(Notice::AbilityUnlocked { ability, slot });
            }
        }
    }
}

static SESSIONS: Mutex<Option<Sessions>> = Mutex::new(None);

/// Locks the session table. A panicked holder's data is still used: losing a tick of XP is
/// better than taking the server down.
pub fn lock() -> SessionsGuard {
    let mut guard = SESSIONS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        *guard = Some(Sessions::new());
    }
    SessionsGuard(guard)
}

pub struct SessionsGuard(MutexGuard<'static, Option<Sessions>>);

impl std::ops::Deref for SessionsGuard {
    type Target = Sessions;
    fn deref(&self) -> &Sessions {
        self.0.as_ref().expect("initialised in lock()")
    }
}

impl std::ops::DerefMut for SessionsGuard {
    fn deref_mut(&mut self) -> &mut Sessions {
        self.0.as_mut().expect("initialised in lock()")
    }
}
