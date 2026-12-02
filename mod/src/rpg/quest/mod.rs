//! Quests: generated errands from the people of the realm.
//!
//! A [`Quest`] is composed, not authored: a giver (an NPC, with their profession and traits), an
//! [`Objective`] drawn from the giver's pools ([`pools`]), a [`Reward`] priced from the objective's
//! worth, and text from templates ([`generate`]). Each NPC offers a few each day, seeded by who
//! they are and the day, so offers refresh daily and every player sees the same ones.
//!
//! A player's [`QuestLog`] (saved in their profile) holds what they've taken on and advances it
//! as the adapter reports kills, skill XP and where they are.
pub mod generate;
pub mod pools;

use crate::rpg::npc::NpcId;
use crate::rpg::skills::Skill;
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};
use crate::rpg::world::plan::dist;

/// At most this many quests at once.
pub const MAX_ACTIVE: usize = 6;
/// How many finished quest ids are remembered (so the same offer isn't taken twice in a day).
const REMEMBER: usize = 64;

/// Which offer a quest was: the giver, the day it was offered, and which of that day's offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QuestId {
    pub giver: NpcId,
    pub day: u32,
    pub slot: u8,
}

impl Codec for QuestId {
    fn encode(&self, w: &mut Writer) {
        self.giver.encode(w);
        w.varint(self.day as u64);
        w.u8(self.slot);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(QuestId { giver: NpcId::decode(r)?, day: r.varint()? as u32, slot: r.u8()? })
    }
}

/// A named spot in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub pos: [i32; 2],
    /// How close counts as "there".
    pub radius: i32,
}

impl Place {
    pub fn contains(&self, p: [i32; 2]) -> bool {
        dist(self.pos, p) <= self.radius as f64
    }
}

impl Codec for Place {
    fn encode(&self, w: &mut Writer) {
        w.str(&self.name);
        w.varint_i(self.pos[0] as i64);
        w.varint_i(self.pos[1] as i64);
        w.varint(self.radius as u64);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(Place { name: r.str()?, pos: [r.varint_i()? as i32, r.varint_i()? as i32], radius: r.varint()? as i32 })
    }
}

/// What has to be done.
#[derive(Clone, Debug, PartialEq)]
pub enum Objective {
    /// Bring `count` of an item to the giver.
    Gather { item: String, label: String, count: u32 },
    /// Kill `count` of any of `mobs`, near a place if one is named.
    Hunt { mobs: Vec<String>, label: String, count: u32, near: Option<Place> },
    /// Carry a letter to someone (turned in by talking to them).
    Deliver { to: NpcId, to_name: String, at: Place },
    /// Go and see a place, then report back.
    Explore { at: Place },
    /// Earn XP in a skill.
    Practice { skill: Skill, xp: u32 },
    /// Speak with someone (the story's errands: turned in by talking to them).
    Meet { to: NpcId, to_name: String, at: Place },
    /// Defeat one named foe (`key` names it for the adapter that spawns it).
    Slay { key: String, label: String, at: Place },
    /// Win the trial of the shrine `poi`.
    Trial { poi: u16, at: Place },
}

mod objective_tag {
    pub const GATHER: u8 = 1;
    pub const HUNT: u8 = 2;
    pub const DELIVER: u8 = 3;
    pub const EXPLORE: u8 = 4;
    pub const PRACTICE: u8 = 5;
    pub const MEET: u8 = 6;
    pub const SLAY: u8 = 7;
    pub const TRIAL: u8 = 8;
}

impl Objective {
    /// The amount progress counts up to.
    pub fn goal(&self) -> u32 {
        match self {
            Objective::Gather { count, .. } | Objective::Hunt { count, .. } => *count,
            Objective::Practice { xp, .. } => *xp,
            Objective::Deliver { .. } | Objective::Explore { .. } | Objective::Meet { .. } | Objective::Slay { .. } | Objective::Trial { .. } => 1,
        }
    }

    /// Where it happens, if somewhere in particular.
    pub fn place(&self) -> Option<&Place> {
        match self {
            Objective::Hunt { near, .. } => near.as_ref(),
            Objective::Deliver { at, .. } | Objective::Explore { at } | Objective::Meet { at, .. } | Objective::Slay { at, .. } | Objective::Trial { at, .. } => {
                Some(at)
            }
            _ => None,
        }
    }

    /// One line: "Gather 12 wheat", "Kill 5 undead near the Old Ruin".
    pub fn describe(&self) -> String {
        match self {
            Objective::Gather { label, count, .. } => format!("Bring {count} {label}"),
            Objective::Hunt { label, count, near: Some(p), .. } => format!("Defeat {count} {label} at {}", p.name),
            Objective::Hunt { label, count, near: None, .. } => format!("Defeat {count} {label}"),
            Objective::Deliver { to_name, at, .. } => format!("Deliver a letter to {to_name} in {}", at.name),
            Objective::Explore { at } => format!("Visit {}", at.name),
            Objective::Practice { skill, xp } => format!("Earn {xp} {} XP", skill.name()),
            Objective::Meet { to_name, at, .. } => format!("Speak with {to_name} in {}", at.name),
            Objective::Slay { label, at, .. } => format!("Defeat {label} at {}", at.name),
            Objective::Trial { at, .. } => format!("Win the trial at {}", at.name),
        }
    }
}

impl Codec for Objective {
    fn encode(&self, w: &mut Writer) {
        match self {
            Objective::Gather { item, label, count } => {
                w.u8(objective_tag::GATHER);
                w.str(item);
                w.str(label);
                w.varint(*count as u64);
            }
            Objective::Hunt { mobs, label, count, near } => {
                w.u8(objective_tag::HUNT);
                mobs.encode(w);
                w.str(label);
                w.varint(*count as u64);
                near.encode(w);
            }
            Objective::Deliver { to, to_name, at } => {
                w.u8(objective_tag::DELIVER);
                to.encode(w);
                w.str(to_name);
                at.encode(w);
            }
            Objective::Explore { at } => {
                w.u8(objective_tag::EXPLORE);
                at.encode(w);
            }
            Objective::Practice { skill, xp } => {
                w.u8(objective_tag::PRACTICE);
                w.str(skill.key());
                w.varint(*xp as u64);
            }
            Objective::Meet { to, to_name, at } => {
                w.u8(objective_tag::MEET);
                to.encode(w);
                w.str(to_name);
                at.encode(w);
            }
            Objective::Slay { key, label, at } => {
                w.u8(objective_tag::SLAY);
                w.str(key);
                w.str(label);
                at.encode(w);
            }
            Objective::Trial { poi, at } => {
                w.u8(objective_tag::TRIAL);
                w.varint(*poi as u64);
                at.encode(w);
            }
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(match r.u8()? {
            objective_tag::GATHER => Objective::Gather { item: r.str()?, label: r.str()?, count: r.varint()? as u32 },
            objective_tag::HUNT => {
                Objective::Hunt { mobs: Vec::decode(r)?, label: r.str()?, count: r.varint()? as u32, near: Option::decode(r)? }
            }
            objective_tag::DELIVER => Objective::Deliver { to: NpcId::decode(r)?, to_name: r.str()?, at: Place::decode(r)? },
            objective_tag::EXPLORE => Objective::Explore { at: Place::decode(r)? },
            objective_tag::PRACTICE => Objective::Practice {
                skill: Skill::from_key(&r.str()?).ok_or(DecodeError::Invalid("skill"))?,
                xp: r.varint()? as u32,
            },
            objective_tag::MEET => Objective::Meet { to: NpcId::decode(r)?, to_name: r.str()?, at: Place::decode(r)? },
            objective_tag::SLAY => Objective::Slay { key: r.str()?, label: r.str()?, at: Place::decode(r)? },
            objective_tag::TRIAL => Objective::Trial { poi: r.varint()? as u16, at: Place::decode(r)? },
            _ => return Err(DecodeError::Invalid("objective")),
        })
    }
}

/// What finishing pays.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Reward {
    /// In copper coins.
    pub coins: u32,
    pub skill_xp: Option<(Skill, u32)>,
    /// Vanilla experience points.
    pub xp: u32,
    /// An item and how many.
    pub item: Option<(String, u32)>,
    /// A spell tome (the adapter picks the spell).
    pub tome: bool,
}

impl Reward {
    /// "12 silver, 150 Mining XP, a Tome".
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.coins > 0 {
            parts.push(crate::rpg::economy::price_words(self.coins));
        }
        if let Some((skill, xp)) = self.skill_xp {
            parts.push(format!("{xp} {} XP", skill.name()));
        }
        if let Some((item, n)) = &self.item {
            parts.push(if *n == 1 { format!("a {}", crate::rpg::economy::item_label_one(item)) } else { format!("{n} {}", crate::rpg::economy::item_label(item)) });
        }
        if self.tome {
            parts.push("a spell tome".into());
        }
        if self.xp > 0 {
            parts.push(format!("{} experience", self.xp));
        }
        parts.join(", ")
    }
}

impl Codec for Reward {
    fn encode(&self, w: &mut Writer) {
        w.field(1, |w| w.varint(self.coins as u64));
        if let Some((skill, xp)) = self.skill_xp {
            w.field(2, |w| {
                w.str(skill.key());
                w.varint(xp as u64);
            });
        }
        w.field(3, |w| w.varint(self.xp as u64));
        if let Some(item) = &self.item {
            w.field(4, |w| item.encode(w));
        }
        w.field(5, |w| w.bool(self.tome));
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut out = Reward::default();
        r.record(|tag, r| {
            match tag {
                1 => out.coins = r.varint()? as u32,
                2 => {
                    let skill = Skill::from_key(&r.str()?);
                    let xp = r.varint()? as u32;
                    out.skill_xp = skill.map(|s| (s, xp));
                }
                3 => out.xp = r.varint()? as u32,
                4 => out.item = Some(<(String, u32)>::decode(r)?),
                5 => out.tome = r.bool()?,
                _ => {}
            }
            Ok(())
        })?;
        Ok(out)
    }
}

/// A generated quest.
#[derive(Clone, Debug, PartialEq)]
pub struct Quest {
    pub id: QuestId,
    pub title: String,
    /// What the giver says when offering it.
    pub text: String,
    pub giver_name: String,
    /// Where to find the giver (their home's front step) and the settlement's name.
    pub giver_at: Place,
    pub objective: Objective,
    pub reward: Reward,
    /// The main story's step this is, if it's part of the story.
    pub story: Option<u16>,
}

impl Quest {
    /// Whether this quest is turned in by talking to `npc`.
    pub fn turned_in_to(&self, npc: NpcId) -> bool {
        if self.finishes_itself() {
            return false;
        }
        match &self.objective {
            Objective::Deliver { to, .. } | Objective::Meet { to, .. } => *to == npc,
            _ => self.id.giver == npc,
        }
    }

    /// A story step that ends the moment its objective is met (a foe slain, a place reached),
    /// with no one to go back to.
    pub fn finishes_itself(&self) -> bool {
        self.story.is_some()
            && matches!(
                self.objective,
                Objective::Slay { .. } | Objective::Explore { .. } | Objective::Trial { .. } | Objective::Hunt { .. } | Objective::Practice { .. }
            )
    }

    /// Where to go next: the objective's place until it's done, then back to the giver.
    pub fn waypoint(&self, done: bool) -> &Place {
        match (&self.objective, done) {
            (Objective::Deliver { at, .. } | Objective::Meet { at, .. }, _) => at,
            (o, false) => o.place().unwrap_or(&self.giver_at),
            (_, true) => &self.giver_at,
        }
    }
}

impl Codec for Quest {
    fn encode(&self, w: &mut Writer) {
        w.field(1, |w| self.id.encode(w));
        w.field(2, |w| w.str(&self.title));
        w.field(3, |w| w.str(&self.text));
        w.field(4, |w| w.str(&self.giver_name));
        w.field(5, |w| self.giver_at.encode(w));
        w.field(6, |w| self.objective.encode(w));
        w.field(7, |w| self.reward.encode(w));
        if let Some(step) = self.story {
            w.field(8, |w| w.varint(step as u64));
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let (mut id, mut title, mut text, mut giver_name, mut giver_at, mut objective, mut reward) =
            (None, String::new(), String::new(), String::new(), None, None, Reward::default());
        let mut story = None;
        r.record(|tag, r| {
            match tag {
                1 => id = Some(QuestId::decode(r)?),
                2 => title = r.str()?,
                3 => text = r.str()?,
                4 => giver_name = r.str()?,
                5 => giver_at = Some(Place::decode(r)?),
                6 => objective = Some(Objective::decode(r)?),
                7 => reward = Reward::decode(r)?,
                8 => story = Some(r.varint()? as u16),
                _ => {}
            }
            Ok(())
        })?;
        Ok(Quest {
            id: id.ok_or(DecodeError::Invalid("quest id"))?,
            title,
            text,
            giver_name,
            giver_at: giver_at.ok_or(DecodeError::Invalid("quest giver"))?,
            objective: objective.ok_or(DecodeError::Invalid("quest objective"))?,
            reward,
            story,
        })
    }
}

/// A quest a player has taken on.
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveQuest {
    pub quest: Quest,
    /// Counts up to the objective's goal (gathering is counted from the inventory instead).
    pub progress: u32,
}

impl ActiveQuest {
    /// Whether the objective is met. `have` counts an item in the player's inventory.
    pub fn done(&self, have: &dyn Fn(&str) -> u32) -> bool {
        self.current(have) >= self.quest.objective.goal()
    }

    /// Progress so far, counting carried items for Gather.
    pub fn current(&self, have: &dyn Fn(&str) -> u32) -> u32 {
        match &self.quest.objective {
            Objective::Gather { item, count, .. } => have(item).min(*count),
            // Finding the person is the errand: it's done when they're spoken to.
            Objective::Deliver { .. } | Objective::Meet { .. } => 1,
            o => self.progress.min(o.goal()),
        }
    }

    /// "Bring 12 wheat (5/12)".
    pub fn status(&self, have: &dyn Fn(&str) -> u32) -> String {
        let goal = self.quest.objective.goal();
        let line = self.quest.objective.describe();
        if goal > 1 { format!("{line} ({}/{goal})", self.current(have)) } else { line }
    }
}

impl Codec for ActiveQuest {
    // Length-delimited, since a quest is a record and these sit in a list.
    fn encode(&self, w: &mut Writer) {
        w.bytes(&self.quest.to_bytes());
        w.varint(self.progress as u64);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(ActiveQuest { quest: Quest::from_bytes(r.bytes()?)?, progress: r.varint()? as u32 })
    }
}

/// Something the log noticed, for the player to be told.
#[derive(Clone, Debug, PartialEq)]
pub struct Advance {
    pub title: String,
    pub progress: u32,
    pub goal: u32,
    /// Where to go now that it's done ("Return to Ana Voss in Brindle").
    pub next: String,
}

impl Advance {
    pub fn complete(&self) -> bool {
        self.progress >= self.goal
    }
}

/// Everything a player has taken on and finished.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct QuestLog {
    pub active: Vec<ActiveQuest>,
    /// Recently finished or abandoned offers (newest last), so they aren't offered again.
    pub finished: Vec<QuestId>,
    pub completed: u32,
    /// The quest shown on the HUD tracker (an index into `active`).
    pub pinned: Option<u8>,
}

impl QuestLog {
    /// Whether an offer was already taken (active or finished).
    pub fn taken(&self, id: QuestId) -> bool {
        self.finished.contains(&id) || self.active.iter().any(|a| a.quest.id == id)
    }

    /// Whether there's no room for another errand (the story never takes a place).
    pub fn full(&self) -> bool {
        self.active.iter().filter(|a| a.quest.story.is_none()).count() >= MAX_ACTIVE
    }

    /// The story step under way, if any, and its index.
    pub fn story(&self) -> Option<(usize, &ActiveQuest)> {
        self.active.iter().enumerate().find(|(_, a)| a.quest.story.is_some())
    }

    /// Takes the story's next step on (replacing any older step), pinned and first in the log.
    pub fn accept_story(&mut self, quest: Quest) {
        self.active.retain(|a| a.quest.story.is_none());
        self.active.insert(0, ActiveQuest { quest, progress: 0 });
        self.pinned = Some(0);
    }

    /// Takes a quest on. False when the log is full or it's already taken.
    pub fn accept(&mut self, quest: Quest) -> bool {
        if self.full() || self.taken(quest.id) {
            return false;
        }
        self.active.push(ActiveQuest { quest, progress: 0 });
        if self.pinned.is_none() {
            self.pinned = Some(self.active.len() as u8 - 1);
        }
        true
    }

    fn forget(&mut self, i: usize) -> Option<ActiveQuest> {
        if i >= self.active.len() {
            return None;
        }
        let q = self.active.remove(i);
        self.finished.push(q.quest.id);
        if self.finished.len() > REMEMBER {
            self.finished.remove(0);
        }
        self.pinned = match self.pinned {
            Some(p) if p as usize == i => (!self.active.is_empty()).then_some(0),
            Some(p) if p as usize > i => Some(p - 1),
            p => p,
        };
        Some(q)
    }

    /// Finishes quest `i` (the caller has checked it's done and pays the reward).
    pub fn complete(&mut self, i: usize) -> Option<ActiveQuest> {
        let q = self.forget(i)?;
        self.completed += 1;
        Some(q)
    }

    pub fn abandon(&mut self, i: usize) -> Option<ActiveQuest> {
        self.forget(i)
    }

    /// The quests that `npc` can take back, by index.
    pub fn turn_ins(&self, npc: NpcId) -> Vec<usize> {
        (0..self.active.len()).filter(|i| self.active[*i].quest.turned_in_to(npc)).collect()
    }

    fn bump(&mut self, mut f: impl FnMut(&Objective) -> u32) -> Vec<Advance> {
        let mut out = Vec::new();
        for a in &mut self.active {
            let goal = a.quest.objective.goal();
            if a.progress >= goal {
                continue;
            }
            let by = f(&a.quest.objective);
            if by > 0 {
                a.progress = (a.progress + by).min(goal);
                let q = &a.quest;
                let next = if q.finishes_itself() { String::new() } else { format!("Return to {} in {}", q.giver_name, q.giver_at.name) };
                out.push(Advance { title: q.title.clone(), progress: a.progress, goal, next });
            }
        }
        out
    }

    /// A player killed a `kind` at `pos`.
    pub fn on_kill(&mut self, kind: &str, pos: [i32; 2]) -> Vec<Advance> {
        self.bump(|o| match o {
            Objective::Hunt { mobs, near, .. } if mobs.iter().any(|m| m == kind) && near.as_ref().is_none_or(|p| p.contains(pos)) => 1,
            _ => 0,
        })
    }

    /// A player earned skill XP.
    pub fn on_xp(&mut self, skill: Skill, amount: u64) -> Vec<Advance> {
        self.bump(|o| match o {
            Objective::Practice { skill: s, .. } if *s == skill => amount.min(u32::MAX as u64) as u32,
            _ => 0,
        })
    }

    /// A named foe (`key`) fell near the player.
    pub fn on_slain(&mut self, key: &str) -> Vec<Advance> {
        self.bump(|o| match o {
            Objective::Slay { key: k, .. } if k == key => 1,
            _ => 0,
        })
    }

    /// The player won shrine `poi`'s trial.
    pub fn on_trial(&mut self, poi: u16) -> Vec<Advance> {
        self.bump(|o| match o {
            Objective::Trial { poi: p, .. } if *p == poi => 1,
            _ => 0,
        })
    }

    /// A player is standing at `pos`.
    pub fn on_position(&mut self, pos: [i32; 2]) -> Vec<Advance> {
        self.bump(|o| match o {
            Objective::Explore { at } if at.contains(pos) => 1,
            _ => 0,
        })
    }

    /// The pinned quest, if any.
    pub fn pinned(&self) -> Option<&ActiveQuest> {
        self.active.get(self.pinned? as usize)
    }
}

impl Codec for QuestLog {
    fn encode(&self, w: &mut Writer) {
        w.field(1, |w| self.active.encode(w));
        w.field(2, |w| self.finished.encode(w));
        w.field(3, |w| w.varint(self.completed as u64));
        if let Some(p) = self.pinned {
            w.field(4, |w| w.u8(p));
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut log = QuestLog::default();
        r.record(|tag, r| {
            match tag {
                1 => log.active = Vec::decode(r)?,
                2 => log.finished = Vec::decode(r)?,
                3 => log.completed = r.varint()? as u32,
                4 => log.pinned = Some(r.u8()?),
                _ => {}
            }
            Ok(())
        })?;
        if log.pinned.is_some_and(|p| p as usize >= log.active.len()) {
            log.pinned = (!log.active.is_empty()).then_some(0);
        }
        Ok(log)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quest(slot: u8, objective: Objective) -> Quest {
        let giver = NpcId { settlement: 1, plot: 2, slot: 0 };
        Quest {
            id: QuestId { giver, day: 3, slot },
            title: format!("Q{slot}"),
            text: "Please.".into(),
            giver_name: "Ana".into(),
            giver_at: Place { name: "Brindle".into(), pos: [0, 0], radius: 4 },
            objective,
            reward: Reward { coins: 120, skill_xp: Some((Skill::Farming, 50)), xp: 10, item: Some(("minecraft:bread".into(), 3)), tome: false },
            story: None,
        }
    }

    #[test]
    fn log_tracks_progress_and_roundtrips() {
        let mut log = QuestLog::default();
        let camp = Place { name: "the camp".into(), pos: [100, 100], radius: 30 };
        assert!(log.accept(quest(0, Objective::Hunt { mobs: vec!["minecraft:pillager".into()], label: "bandits".into(), count: 2, near: Some(camp.clone()) })));
        assert!(log.accept(quest(1, Objective::Gather { item: "minecraft:wheat".into(), label: "wheat".into(), count: 5 })));
        assert!(log.accept(quest(2, Objective::Practice { skill: Skill::Mining, xp: 100 })));
        assert!(log.accept(quest(3, Objective::Explore { at: camp })));
        assert!(!log.accept(quest(3, Objective::Practice { skill: Skill::Mining, xp: 1 })), "already taken");
        assert_eq!(log.pinned, Some(0));
        assert!(log.on_kill("minecraft:pillager", [0, 0]).is_empty(), "too far from the camp");
        assert_eq!(log.on_kill("minecraft:pillager", [110, 95])[0].progress, 1);
        let a = log.on_kill("minecraft:pillager", [110, 95]);
        assert!(a[0].complete());
        assert!(log.on_kill("minecraft:pillager", [110, 95]).is_empty(), "already complete");
        assert_eq!(log.on_xp(Skill::Mining, 250)[0].progress, 100);
        assert_eq!(log.on_position([101, 101]).len(), 1);
        let have = |item: &str| if item == "minecraft:wheat" { 7 } else { 0 };
        assert!(log.active.iter().all(|a| a.done(&have)));
        assert_eq!(log.active[1].status(&have), "Bring 5 wheat (5/5)");
        let bytes = log.to_bytes();
        assert_eq!(QuestLog::from_bytes(&bytes).unwrap(), log);
        let giver = NpcId { settlement: 1, plot: 2, slot: 0 };
        assert_eq!(log.turn_ins(giver), vec![0, 1, 2, 3]);
        log.complete(0).unwrap();
        assert_eq!(log.completed, 1);
        assert!(log.taken(QuestId { giver, day: 3, slot: 0 }));
        assert_eq!(log.pinned, Some(0));
        log.pinned = Some(2);
        log.abandon(1);
        assert_eq!(log.pinned, Some(1));
        assert_eq!(log.completed, 1);
    }

    #[test]
    fn deliveries_go_to_the_recipient() {
        let to = NpcId { settlement: 4, plot: 9, slot: 1 };
        let q = quest(0, Objective::Deliver { to, to_name: "Bo".into(), at: Place { name: "Varn".into(), pos: [500, 0], radius: 8 } });
        assert!(q.turned_in_to(to));
        assert!(!q.turned_in_to(q.id.giver));
        assert_eq!(q.waypoint(false).name, "Varn");
    }
}
