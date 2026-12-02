//! The main story, "The Hollow Crown": a long chain of quests composed for each world from its
//! plan. Who you meet, where you go and what you fight are the world's own (its kingdoms,
//! capitals, delves and ruins, its people by name); the shape of the tale is fixed.
//!
//! Long ago one emperor ruled the land. Afraid of death, he poured his soul into a crown of
//! black iron and became the Hollow King, and his dead marched for him. The founders of the
//! kingdoms broke the crown, one shard to each, and sealed him in his citadel. Now ash falls
//! from a clear sky, the dead walk again, and a Herald hunts the shards to remake the crown.
//!
//! - **Prologue**: the dead at a ruin near the starter village; a black sigil; the road to the
//!   capital's loremaster, who tells the old story.
//! - **One chapter per kingdom**, home first: win its keeper's trust (a bandit chief, a shrine's
//!   trial, a tribute, a creature at a ruin or a farm, as the kingdom's temper decides),
//!   sometimes carry word to a town, then take the shard from the delve where its founder hid it,
//!   from the shardwarden that rises when the delve's lord falls. Hunters lie in wait on the roads.
//! - **Interlude**: the Herald, met halfway, who escapes.
//! - **The Hollow Crown**: back to the loremaster with every shard, across the wilds to the
//!   Hollow Citadel (built by worldgen for the story), through its gate, its Herald and its
//!   king, and home again.
//!
//! [`Saga::of`] builds the whole chain; a player's [`StoryProgress`] says how far they are, and
//! each step becomes an ordinary [`Quest`] in their log (so the journal, tracker and map show it).
pub mod script;

use crate::rpg::loot::{Rarity, level_at};
use crate::rpg::npc::{self, NpcId, Profession};
use crate::rpg::quest::{Objective, Place, Quest, QuestId, Reward};
use crate::rpg::skills::Skill;
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::{combine, hash_str};
use crate::rpg::util::rng::Rng;
use crate::rpg::world::build::dungeon::Theme;
use crate::rpg::world::index::PlanIndex;
use crate::rpg::world::plan::{Kingdom, Poi, PoiKind, Settlement, SettlementKind, Temperament, WorldPlan, dist};
use script::Ctx;

/// The story's name.
pub const TITLE: &str = "The Hollow Crown";

/// The `day` of a story quest's id (offers use real days, far below this).
const STORY_DAY: u32 = 0xFFFF_0000;

/// A part of the tale.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    /// "Prologue", "Chapter II", "Interlude".
    pub label: String,
    /// "Ashes on the Wind".
    pub title: String,
}

impl Chapter {
    pub fn heading(&self) -> String {
        format!("{}: {}", self.label, self.title)
    }
}

/// Someone the story sends you to.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: NpcId,
    /// Their full name ("Lady Mira Voss").
    pub name: String,
    /// "the steward", "the priest", "the loremaster".
    pub role: String,
    /// Where they live, in their settlement.
    pub at: Place,
}

/// How hard a named foe is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// A champion of the Hollow, a bandit chief, a creature of the blight.
    Champion,
    /// A shard's warden, risen in its vault.
    Warden,
    /// The Herald.
    Herald,
    /// The Hollow King himself.
    King,
}

/// A named foe the story raises for a step.
#[derive(Clone, Debug, PartialEq)]
pub struct Foe {
    /// What the step's [`Objective::Slay`] waits for.
    pub key: String,
    pub name: String,
    pub kind: &'static str,
    pub tier: Tier,
    pub level: u32,
    pub health: f64,
    pub attack: f64,
    pub armor: f64,
    /// Its size (the `minecraft:scale` attribute).
    pub scale: f64,
    /// Which boss moves it uses (the delves' tables).
    pub theme: Theme,
    /// Creatures that come with it.
    pub escorts: Vec<&'static str>,
    /// Escapes (and counts as beaten) below this share of its health.
    pub flee_at: Option<f64>,
    /// Where it appears (block x, z).
    pub at: [i32; 2],
    /// The exact floor it stands on, when known (a delve's lair); else the ground near whoever
    /// woke it.
    pub y: Option<i32>,
    /// It rises only once this delve's lord has fallen.
    pub delve: Option<u16>,
    /// How close a player must come to wake it.
    pub wake: f64,
    /// Said as it appears.
    pub taunt: String,
}

/// A gear reward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GearReward {
    pub rarity: Rarity,
    pub level: u32,
}

/// One step of the tale.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub chapter: u8,
    pub title: String,
    pub objective: Objective,
    /// Who the step is from (and who takes a tribute).
    pub giver: Person,
    /// The journal's account of what to do.
    pub brief: String,
    /// What the person met says when the step is handed in (Meet and Gather steps), page by page.
    pub speech: Vec<String>,
    /// The player's answer on the last page.
    pub reply: String,
    /// Told when the step begins.
    pub begin: Vec<String>,
    /// Told when a self-finishing step is done.
    pub end: Vec<String>,
    pub reward: Reward,
    pub gear: Option<GearReward>,
    /// The crown shard this step wins (its kingdom's name).
    pub shard: Option<String>,
    pub foe: Option<Foe>,
}

/// The names the tale is told with.
#[derive(Clone, Debug, PartialEq)]
pub struct Lore {
    /// "Aurek Vhal".
    pub emperor: String,
    /// "the Hollow Citadel of Morrowgast".
    pub citadel: String,
    /// "Maelis Darrow".
    pub herald: String,
    /// The kingdom the Herald served.
    pub herald_from: String,
    /// How many shards (one per kingdom).
    pub shards: usize,
}

/// A world's whole story.
#[derive(Clone, Debug, PartialEq)]
pub struct Saga {
    pub lore: Lore,
    pub chapters: Vec<Chapter>,
    pub steps: Vec<Step>,
}

impl Saga {
    /// Composes the story for a world. None when the world has nowhere to tell it (no
    /// kingdoms, or no one living in them).
    pub fn of(plan: &WorldPlan, index: &PlanIndex) -> Option<Saga> {
        Builder::new(plan, index)?.build()
    }

    /// Step `i` as a quest for the journal.
    pub fn quest(&self, i: usize) -> Option<Quest> {
        let s = self.steps.get(i)?;
        Some(Quest {
            id: QuestId { giver: s.giver.id, day: STORY_DAY + i as u32, slot: 0 },
            title: s.title.clone(),
            text: s.brief.clone(),
            giver_name: s.giver.name.clone(),
            giver_at: s.giver.at.clone(),
            objective: s.objective.clone(),
            reward: s.reward.clone(),
            story: Some(i as u16),
        })
    }

    pub fn chapter_of(&self, step: usize) -> Option<&Chapter> {
        self.chapters.get(self.steps.get(step)?.chapter as usize)
    }

    /// The foe a step raises, by its key.
    pub fn foe(&self, key: &str) -> Option<(usize, &Foe)> {
        self.steps.iter().enumerate().find_map(|(i, s)| s.foe.as_ref().filter(|f| f.key == key).map(|f| (i, f)))
    }
}

/// How far a player has come.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoryProgress {
    pub started: bool,
    /// The step under way (or, when finished, the number of steps).
    pub step: u16,
    pub finished: bool,
    /// The chapter heading last announced (the client shows a banner when it changes).
    pub chapter: String,
    /// Crown shards won, by kingdom name.
    pub shards: Vec<String>,
}

impl Codec for StoryProgress {
    fn encode(&self, w: &mut Writer) {
        w.field(1, |w| w.bool(self.started));
        w.field(2, |w| w.varint(self.step as u64));
        w.field(3, |w| w.bool(self.finished));
        w.field(4, |w| w.str(&self.chapter));
        w.field(5, |w| self.shards.encode(w));
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut out = StoryProgress::default();
        r.record(|tag, r| {
            match tag {
                1 => out.started = r.bool()?,
                2 => out.step = r.varint()? as u16,
                3 => out.finished = r.bool()?,
                4 => out.chapter = r.str()?,
                5 => out.shards = Vec::decode(r)?,
                _ => {}
            }
            Ok(())
        })?;
        Ok(out)
    }
}

/// Splits speech into pages that fit the dialogue box, at sentence ends where it can.
pub fn pages(text: &str) -> Vec<String> {
    const PAGE: usize = 300;
    let mut out: Vec<String> = Vec::new();
    for para in text.split("\n\n") {
        let mut page = String::new();
        let mut sentences: Vec<String> = Vec::new();
        let mut cur = String::new();
        for (i, ch) in para.char_indices() {
            cur.push(ch);
            let next = para[i + ch.len_utf8()..].chars().next();
            if matches!(ch, '.' | '!' | '?') && next.is_none_or(|c| c == ' ') {
                sentences.push(std::mem::take(&mut cur).trim().to_string());
            }
        }
        if !cur.trim().is_empty() {
            sentences.push(cur.trim().to_string());
        }
        for s in sentences {
            if !page.is_empty() && page.len() + 1 + s.len() > PAGE {
                out.push(std::mem::take(&mut page));
            }
            if !page.is_empty() {
                page.push(' ');
            }
            page.push_str(&s);
        }
        if !page.is_empty() {
            out.push(page);
        }
    }
    out
}

fn roman(n: usize) -> &'static str {
    ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"].get(n.saturating_sub(1)).copied().unwrap_or("X")
}

/// "three", "four"...
pub fn count_word(n: usize) -> &'static str {
    ["no", "one", "two", "three", "four", "five", "six", "seven"].get(n).copied().unwrap_or("many")
}

// ---- composing ----

/// One kingdom's part in the tale.
struct Realm<'a> {
    kingdom: &'a Kingdom,
    capital: &'a Settlement,
    keeper: Person,
    founder: String,
}

struct Builder<'a> {
    plan: &'a WorldPlan,
    index: &'a PlanIndex,
    rng: Rng,
    lore: Lore,
    chapters: Vec<Chapter>,
    steps: Vec<Step>,
    /// Places already used for a fight (so no two steps share one).
    used: Vec<u16>,
    starter: &'a Settlement,
    realms: Vec<Realm<'a>>,
}

impl<'a> Builder<'a> {
    fn new(plan: &'a WorldPlan, index: &'a PlanIndex) -> Option<Self> {
        let mut rng = Rng::new(combine(plan.seed, hash_str("story/hollow-crown")));
        let starter = plan.starter().or_else(|| plan.settlements.iter().find(|s| s.kind != SettlementKind::Capital)).or(plan.settlements.first())?;
        let home = plan.kingdom(starter.kingdom)?;
        // Home first, then each nearest capital in turn.
        let mut order = vec![home];
        let mut left: Vec<&Kingdom> = plan.kingdoms.iter().filter(|k| k.id != home.id).collect();
        while !left.is_empty() {
            let from = plan.settlement(order.last()?.capital)?.center;
            let (i, _) = left
                .iter()
                .enumerate()
                .filter_map(|(i, k)| Some((i, dist(plan.settlement(k.capital)?.center, from))))
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            order.push(left.remove(i));
        }
        let mut realms = Vec::new();
        for (i, k) in order.iter().enumerate() {
            let capital = plan.settlement(k.capital)?;
            // At home the loremaster knows the old tales; elsewhere the steward keeps the secret.
            let prefs: &[Profession] = if i == 0 {
                &[Profession::Scholar, Profession::Priest, Profession::Lord]
            } else {
                &[Profession::Lord, Profession::Scholar, Profession::Priest]
            };
            let keeper = person(plan, index, capital, prefs)?;
            let founder = format!("{} the Founder", k.language().person_name(&mut rng.fork_n(k.id as u64 + 100)));
            realms.push(Realm { kingdom: k, capital, keeper, founder });
        }
        // An old tongue, not quite any kingdom's, for the empire.
        let old = crate::rpg::world::names::Language::new(
            crate::rpg::world::names::Family::ALL[rng.below(crate::rpg::world::names::Family::ALL.len() as u64) as usize],
            &mut rng.fork("old tongue"),
        );
        let emperor = old.person_name(&mut rng.fork("emperor"));
        let citadel = format!("the Hollow Citadel of {}", old.place_name(&mut rng.fork("citadel")));
        // The Herald served a kingdom other than yours (when there is one).
        let from = if realms.len() > 1 { 1 + rng.below(realms.len() as u64 - 1) as usize } else { 0 };
        let herald_kingdom = realms[from].kingdom;
        let mut hr = rng.fork("herald");
        let herald = format!("{} {}", herald_kingdom.language().person_name(&mut hr), herald_kingdom.language().family_name(&mut hr));
        let lore = Lore { emperor, citadel, herald, herald_from: herald_kingdom.name.clone(), shards: realms.len() };
        Some(Builder { plan, index, rng, lore, chapters: Vec::new(), steps: Vec::new(), used: Vec::new(), starter, realms })
    }

    fn build(mut self) -> Option<Saga> {
        self.prologue()?;
        let n = self.realms.len();
        // The Herald shows themself halfway (after the home chapter in a world of two).
        let herald_after = if n >= 2 { Some((n - 1) / 2) } else { None };
        for i in 0..n {
            self.kingdom_chapter(i, herald_after == Some(i));
        }
        self.finale()?;
        Some(Saga { lore: self.lore, chapters: self.chapters, steps: self.steps })
    }

    fn ctx(&self) -> Ctx {
        Ctx {
            lore: self.lore.clone(),
            home: self.realms[0].kingdom.name.clone(),
            home_capital: self.realms[0].capital.name.clone(),
            starter: self.starter.name.clone(),
        }
    }

    fn chapter(&mut self, label: String, title: String) -> u8 {
        self.chapters.push(Chapter { label, title });
        (self.chapters.len() - 1) as u8
    }

    fn level(&self, chapter_index: usize, at: [i32; 2]) -> u32 {
        (5 + 4 * chapter_index as u32).max(level_at(dist(at, [0, 0])))
    }

    /// The nearest unused place of these kinds to `from`, within `reach`.
    fn near(&self, from: [i32; 2], kinds: &[PoiKind], reach: f64) -> Option<&'a Poi> {
        self.plan
            .pois
            .iter()
            .filter(|p| kinds.contains(&p.kind) && !self.used.contains(&p.id) && dist(p.pos, from) <= reach)
            .min_by(|a, b| dist(a.pos, from).total_cmp(&dist(b.pos, from)))
    }

    fn place_of(&self, p: &Poi) -> Place {
        let name = match p.kind {
            PoiKind::Farmstead => "the lone farm".to_string(),
            PoiKind::Well => "the old well".to_string(),
            _ => crate::rpg::quest::generate::poi_name(self.plan, p),
        };
        let near = self.plan.nearest_settlement(p.pos).map(|s| s.name.clone());
        let name = match (p.kind, near) {
            (PoiKind::Dungeon | PoiKind::Inn, _) | (_, None) => name,
            (_, Some(s)) => format!("{name} near {s}"),
        };
        Place { name, pos: p.pos, radius: (p.kind.radius() + 10).max(14) }
    }

    fn push(&mut self, step: Step) {
        self.steps.push(step);
    }

    fn meet(&mut self, chapter: u8, title: String, to: &Person, brief: String, speech: String, reply: String, level: u32) -> &mut Step {
        let reward = Reward { coins: 20 + level * 6, xp: 20 + level * 3, ..Reward::default() };
        self.push(Step {
            chapter,
            title,
            objective: Objective::Meet { to: to.id, to_name: to.name.clone(), at: to.at.clone() },
            giver: to.clone(),
            brief,
            speech: pages(&speech),
            reply,
            begin: Vec::new(),
            end: Vec::new(),
            reward,
            gear: None,
            shard: None,
            foe: None,
        });
        self.steps.last_mut().unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn slay(&mut self, chapter: u8, title: String, giver: &Person, foe: Foe, place: Place, brief: String, end: Vec<String>) -> &mut Step {
        let level = foe.level;
        let reward = Reward {
            coins: 40 + level * 10,
            xp: 40 + level * 6,
            skill_xp: Some((Skill::Defense, 60 + level * 10)),
            ..Reward::default()
        };
        self.push(Step {
            chapter,
            title,
            objective: Objective::Slay { key: foe.key.clone(), label: foe.name.replace("The Herald", "the Herald"), at: place },
            giver: giver.clone(),
            brief,
            speech: Vec::new(),
            reply: String::new(),
            begin: Vec::new(),
            end,
            reward,
            gear: None,
            shard: None,
            foe: Some(foe),
        });
        self.steps.last_mut().unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn foe(&mut self, tier: Tier, name: String, kind: &'static str, theme: Theme, level: u32, at: [i32; 2], escorts: Vec<&'static str>, taunt: String) -> Foe {
        let l = level as f64;
        let (hp, hit, arm, scale) = match tier {
            Tier::Champion => (50.0 + l * 7.0, 3.5 + l * 0.3, 2.0 + l * 0.2, 1.15),
            Tier::Warden => (80.0 + l * 9.0, 4.0 + l * 0.3, 3.0 + l * 0.2, 1.3),
            Tier::Herald => (90.0 + l * 9.0, 4.0 + l * 0.3, 3.0 + l * 0.2, 1.0),
            Tier::King => (260.0 + l * 14.0, 6.0 + l * 0.3, 6.0 + l * 0.2, 1.9),
        };
        Foe {
            key: format!("story/{}", self.steps.len()),
            name,
            kind,
            tier,
            level,
            health: hp,
            attack: hit,
            armor: arm,
            scale,
            theme,
            escorts,
            flee_at: None,
            at,
            y: None,
            delve: None,
            wake: 20.0,
            taunt,
        }
    }

    fn hollow_name(&mut self, title: &str) -> String {
        let lang = self.realms[0].kingdom.language();
        let mut r = self.rng.fork_n(self.steps.len() as u64 + 7000);
        format!("{} {title}", lang.person_name(&mut r))
    }

    // ---- the prologue ----

    fn prologue(&mut self) -> Option<()> {
        let ch = self.chapter("Prologue".into(), "Ashes on the Wind".into());
        let starter = self.starter;
        let elder = person(self.plan, self.index, starter, &[Profession::Priest, Profession::Lord, Profession::Innkeeper, Profession::Farmer, Profession::Townsfolk])?;
        // The dead walk at the nearest ruin (or any lonely place near the village).
        let site = self
            .near(starter.center, &[PoiKind::Ruin], 700.0)
            .or_else(|| self.near(starter.center, &[PoiKind::Watchtower, PoiKind::Farmstead, PoiKind::Well, PoiKind::Shrine, PoiKind::Waystone], 900.0));
        let (site_place, site_pos) = match site {
            Some(p) => {
                self.used.push(p.id);
                (self.place_of(p), p.pos)
            }
            None => {
                let pos = [starter.center[0] + 140, starter.center[1] + 60];
                (Place { name: format!("the barrow fields near {}", starter.name), pos, radius: 20 }, pos)
            }
        };
        let home = &self.realms[0];
        let (loremaster, capital, kingdom) = (home.keeper.clone(), home.capital.name.clone(), home.kingdom.name.clone());
        let dir = crate::rpg::npc::dialogue::compass(starter.center, site_pos);
        let c = self.ctx();
        let (t1, b1, s1, r1) = script::elder_first(&c, &elder, &site_place.name, dir);
        let begin = script::opening(&c, &elder);
        let (t2, s2) = script::elder_return(&c, &elder, &loremaster, &capital);
        let (t3, s3, r3) = script::loremaster_tale(&c, &loremaster, &kingdom);
        let level = self.level(0, site_pos).min(4);
        let foe_name = self.hollow_name("the Ashen");
        let taunt = format!("Grey ash stirs on the stones, and a figure rises from it, rusted armour fused to its bones: {foe_name}!");
        let foe = self.foe(Tier::Champion, foe_name.clone(), "minecraft:zombie", Theme::Crypt, level, site_pos, vec!["minecraft:zombie", "minecraft:skeleton", "minecraft:zombie"], taunt);
        let end = script::sigil_found(&foe_name, &elder);

        self.meet(ch, t1, &elder, b1, s1, r1, level).begin = begin;
        self.slay(ch, "The Ashen Dead".into(), &elder, foe, site_place.clone(), format!("Put down whatever walks at {}.", site_place.name), end);
        let brief = format!("Bring the black sigil back to {} in {}.", elder.name, starter.name);
        self.meet(ch, t2, &elder, brief, s2, format!("I'll take it to {capital}."), level);
        self.meet(ch, t3, &loremaster, format!("Take the black sigil to {}, the {} of {capital}.", loremaster.name, loremaster.role), s3, r3, level + 1);
        Some(())
    }

    // ---- a kingdom's chapter ----

    fn kingdom_chapter(&mut self, i: usize, herald_after: bool) {
        let ch = self.chapter(format!("Chapter {}", roman(i + 1)), format!("The Shard of {}", self.realms[i].kingdom.name));
        let (kingdom, capital, keeper, founder) = {
            let r = &self.realms[i];
            (r.kingdom, r.capital, r.keeper.clone(), r.founder.clone())
        };
        let level = self.level(i, capital.center);

        // The vault: the delve nearest the capital in the kingdom's land, else the nearest at all.
        let vault = self
            .plan
            .pois
            .iter()
            .filter(|p| p.kind == PoiKind::Dungeon && !self.used.contains(&p.id) && p.kingdom == Some(kingdom.id))
            .min_by(|a, b| dist(a.pos, capital.center).total_cmp(&dist(b.pos, capital.center)))
            .or_else(|| self.near(capital.center, &[PoiKind::Dungeon], f64::MAX))
            .or_else(|| self.near(capital.center, &[PoiKind::Ruin, PoiKind::Watchtower], f64::MAX));
        let Some(vault) = vault else { return };
        self.used.push(vault.id);
        let vault_place = self.place_of(vault);
        let vault_dir = crate::rpg::npc::dialogue::compass(capital.center, vault.pos);

        // Win the keeper's trust (at home, the loremaster's tale already did, and ends by telling
        // you where your own shard lies).
        let mut revealer = keeper.clone();
        if i == 0 {
            let c = self.ctx();
            let more = script::home_vault(&c, &founder, &vault_place.name, vault_dir);
            if let Some(tale) = self.steps.last_mut() {
                let mut text = tale.speech.join(" ");
                text.push_str("\n\n");
                text.push_str(&more);
                tale.speech = pages(&text);
                tale.reply = format!("I'll go to {}.", vault_place.name);
            }
        }
        if i > 0 {
            let c = self.ctx();
            let (t, b, s, r) = script::audience(&c, kingdom, capital, &keeper);
            let trust = self.trust_task(i, ch, kingdom, capital, &keeper, level);
            let speech = format!("{s}\n\n{}", trust.ask);
            self.meet(ch, t, &keeper, b, speech, r, level);
            let tribute = trust.tribute;
            for step in trust.steps {
                self.push(step);
            }
            // A trial or a fight ends in the field: go back to the keeper to be told. A tribute
            // is handed to the keeper, who tells you then.
            let c = self.ctx();
            let letter = self.rng.chance(0.45);
            let town = if letter { self.town_lord(kingdom, capital) } else { None };
            let reveal = match &town {
                Some((lord, town)) => script::keeper_sends_letter(&c, kingdom, &keeper, lord, town),
                None => script::keeper_reveals(&c, kingdom, &keeper, &founder, &vault_place.name, vault_dir),
            };
            if tribute {
                let n = self.steps.len();
                self.steps[n - 1].speech = pages(&reveal.0);
                self.steps[n - 1].reply = reveal.1.clone();
            } else {
                self.meet(ch, format!("Return to {}", keeper.name), &keeper, format!("Tell {} it is done.", keeper.name), reveal.0, reveal.1, level);
            }
            if let Some((lord, town)) = town {
                let c = self.ctx();
                let (t, b, s, r) = script::letter_read(&c, kingdom, &keeper, &lord, &town, &founder, &vault_place.name, crate::rpg::npc::dialogue::compass(town.center, vault.pos));
                self.meet(ch, t, &lord, b, s, r, level);
                revealer = lord;
            }
        }

        // The shardwarden.
        let lair = crate::rpg::boss::Boss::lair(self.plan, vault);
        let is_delve = vault.kind == PoiKind::Dungeon;
        let name = format!("{}, Warden of the {} Shard", self.hollow_name("").trim(), kingdom.name);
        let taunt = if is_delve {
            format!("The floor of the vault cracks open, and something climbs out of the dark beneath it: {name}!")
        } else {
            format!("The stones shift, and something climbs out of the earth beneath them: {name}!")
        };
        let mut foe = self.foe(Tier::Warden, name.clone(), "minecraft:wither_skeleton", Theme::Crypt, level + 2, if is_delve { [lair[0], lair[2]] } else { vault.pos }, vec!["minecraft:skeleton", "minecraft:zombie"], taunt);
        if is_delve {
            foe.y = Some(lair[1]);
            foe.delve = Some(vault.id);
            foe.wake = 16.0;
        }
        let c = self.ctx();
        let (brief, end) = script::vault(&c, kingdom, &founder, &vault_place.name, &name, is_delve);
        let step = self.slay(ch, format!("The Vault of {founder}"), &revealer, foe, vault_place.clone(), brief, end);
        step.gear = Some(GearReward { rarity: Rarity::Epic, level: level + 2 });
        step.shard = Some(kingdom.name.clone());
        step.reward.coins += 60 + level * 8;

        // Back to the keeper with the shard: a piece of the old story, and where to go next.
        let next = self.realms.get(i + 1).map(|r| (r.kingdom, r.capital, r.keeper.clone()));
        let herald_site = if herald_after { self.herald_site(capital.center) } else { None };
        let c = self.ctx();
        let onward = next.as_ref().map(|(nk, ncap, np)| (*nk, *ncap, np));
        let (t, s, r) = script::shard_returned(&c, i, kingdom, capital, &keeper, &founder, onward, herald_site.as_ref().map(|p| p.1.name.as_str()));
        self.meet(ch, t, &keeper, format!("Bring the Shard of {} to {}.", kingdom.name, keeper.name), s, r, level);

        let met_herald = herald_site.is_some();
        if let Some((poi, place)) = herald_site {
            self.interlude(level + 2, poi, place, &keeper, next.as_ref().map(|n| n.1.name.as_str()));
        }
        // Hunters wait on the road to the next capital (unless the Herald was on it).
        if let Some((nk, ncap, _)) = &next
            && !met_herald
            && self.rng.chance(0.55)
        {
            let mid = [(capital.center[0] + ncap.center[0]) / 2, (capital.center[1] + ncap.center[1]) / 2];
            let reach = dist(capital.center, ncap.center) * 0.45;
            if let Some(p) = self.near(mid, &[PoiKind::Inn, PoiKind::Watchtower, PoiKind::Waystone, PoiKind::Signpost, PoiKind::Well, PoiKind::MerchantCamp], reach) {
                self.used.push(p.id);
                let place = self.place_of(p);
                let name = self.hollow_name("the Hollow Hunter");
                let taunt = format!("Arrows hiss out of the dusk. The Herald's hunters were waiting for you, and their leader steps out of the trees: {name}!");
                let foe = self.foe(Tier::Champion, name.clone(), "minecraft:stray", Theme::Crypt, level + 1, p.pos, vec!["minecraft:skeleton", "minecraft:skeleton", "minecraft:husk"], taunt);
                let c = self.ctx();
                let (begin, brief, end) = script::ambush(&c, &place.name, &name, &ncap.name, &nk.name);
                let chap = ch;
                let step = self.slay(chap, format!("Ambush at {}", place.name), &keeper, foe, place, brief, end);
                step.begin = begin;
            }
        }
    }

    /// The task a keeper sets to win their trust, as the kingdom's temper decides.
    fn trust_task(&mut self, i: usize, ch: u8, kingdom: &Kingdom, capital: &Settlement, keeper: &Person, level: u32) -> Trust {
        let c = self.ctx();
        let _ = i;
        let near = |b: &Self, kinds: &[PoiKind]| b.near(capital.center, kinds, 900.0);
        let fight = |b: &mut Self, poi: &Poi, title: &str, name: String, kind: &'static str, theme: Theme, escorts: Vec<&'static str>, ask: String, taunt: String, end: Vec<String>| -> Trust {
            b.used.push(poi.id);
            let place = b.place_of(poi);
            let foe = b.foe(Tier::Champion, name.clone(), kind, theme, level, poi.pos, escorts, taunt);
            let brief = format!("Defeat {name} at {}, for {}.", place.name, keeper.name);
            let ask = ask.replace("{place}", &place.name).replace("{dir}", crate::rpg::npc::dialogue::compass(capital.center, poi.pos));
            let step = Step {
                chapter: ch,
                title: title.to_string(),
                objective: Objective::Slay { key: foe.key.clone(), label: name.clone(), at: place },
                giver: keeper.clone(),
                brief,
                speech: Vec::new(),
                reply: String::new(),
                begin: Vec::new(),
                end,
                reward: Reward { coins: 40 + level * 10, xp: 40 + level * 6, skill_xp: Some((Skill::Defense, 60 + level * 10)), ..Reward::default() },
                gear: Some(GearReward { rarity: Rarity::Rare, level }),
                shard: None,
                foe: Some(foe),
            };
            Trust { ask, steps: vec![step], tribute: false }
        };
        match kingdom.temperament {
            Temperament::Militant => {
                if let Some(p) = near(self, &[PoiKind::BanditCamp]) {
                    let name = format!("{} Red-Hand", kingdom.language().person_name(&mut self.rng.fork_n(i as u64 + 300)));
                    let (ask, taunt, end) = script::trust_bandits(&c, kingdom, &name);
                    return fight(self, p, "Steel and Trust", name, "minecraft:vindicator", Theme::Hideout, vec!["minecraft:pillager", "minecraft:pillager", "minecraft:vindicator"], ask, taunt, end);
                }
            }
            Temperament::Pious => {
                if let Some(p) = near(self, &[PoiKind::Shrine]) {
                    self.used.push(p.id);
                    let place = self.place_of(p);
                    let ask = script::trust_shrine(&c, kingdom, &place.name, crate::rpg::npc::dialogue::compass(capital.center, p.pos));
                    let step = Step {
                        chapter: ch,
                        title: "The Founder's Trial".into(),
                        objective: Objective::Trial { poi: p.id, at: place.clone() },
                        giver: keeper.clone(),
                        brief: format!("Win the trial at {} (right-click its altar).", place.name),
                        speech: Vec::new(),
                        reply: String::new(),
                        begin: Vec::new(),
                        end: vec![format!("The shrine's candles flare white. Somewhere far off, a bell rings once. {} will know.", keeper.name)],
                        reward: Reward { coins: 30 + level * 8, xp: 40 + level * 5, ..Reward::default() },
                        gear: Some(GearReward { rarity: Rarity::Rare, level }),
                        shard: None,
                        foe: None,
                    };
                    return Trust { ask, steps: vec![step], tribute: false };
                }
            }
            Temperament::Scholarly => {
                if let Some(p) = near(self, &[PoiKind::Ruin, PoiKind::Watchtower]) {
                    let name = self.hollow_name("the Ash-Scribe");
                    let (ask, taunt, end) = script::trust_scribe(&c, kingdom, &name);
                    return fight(self, p, "The Burning Pages", name, "minecraft:skeleton", Theme::Crypt, vec!["minecraft:skeleton", "minecraft:stray", "minecraft:zombie"], ask, taunt, end);
                }
            }
            Temperament::Agrarian => {
                if let Some(p) = near(self, &[PoiKind::Farmstead, PoiKind::Well, PoiKind::Ruin]) {
                    let name = self.hollow_name("the Blightbringer");
                    let (ask, taunt, end) = script::trust_blight(&c, kingdom, &name);
                    return fight(self, p, "The Ashen Blight", name, "minecraft:zombie_villager", Theme::Mine, vec!["minecraft:husk", "minecraft:husk", "minecraft:zombie"], ask, taunt, end);
                }
            }
            Temperament::Mercantile => {}
        }
        // A tribute: what every kingdom understands.
        let (item, label, count) = match kingdom.temperament {
            Temperament::Militant => ("minecraft:iron_ingot", "iron ingots", 16),
            Temperament::Agrarian => ("minecraft:hay_block", "hay bales", 12),
            Temperament::Scholarly => ("minecraft:book", "books", 8),
            Temperament::Pious => ("minecraft:candle", "candles", 12),
            Temperament::Mercantile => ("minecraft:gold_ingot", "gold ingots", 8),
        };
        let ask = script::trust_tribute(&c, kingdom, count, label);
        let step = Step {
            chapter: ch,
            title: format!("A Tribute for {}", capital.name),
            objective: Objective::Gather { item: item.into(), label: label.into(), count },
            giver: keeper.clone(),
            brief: format!("Bring {count} {label} to {}.", keeper.name),
            speech: Vec::new(),
            reply: String::new(),
            begin: Vec::new(),
            end: Vec::new(),
            reward: Reward { coins: 60 + level * 10, xp: 40 + level * 5, ..Reward::default() },
            gear: Some(GearReward { rarity: Rarity::Rare, level }),
            shard: None,
            foe: None,
        };
        Trust { ask, steps: vec![step], tribute: true }
    }

    /// A town of the kingdom and its steward (or someone of standing), for a letter.
    fn town_lord(&self, kingdom: &Kingdom, capital: &Settlement) -> Option<(Person, &'a Settlement)> {
        let town = self
            .plan
            .settlements
            .iter()
            .filter(|s| s.kingdom == kingdom.id && s.kind == SettlementKind::Town)
            .min_by(|a, b| dist(a.center, capital.center).total_cmp(&dist(b.center, capital.center)))?;
        let p = person(self.plan, self.index, town, &[Profession::Lord, Profession::Guard, Profession::Priest, Profession::Scholar, Profession::Innkeeper])?;
        Some((p, town))
    }

    /// Where the Herald is seen: a lonely ruin or tower, off towards the wilds.
    fn herald_site(&mut self, from: [i32; 2]) -> Option<(u16, Place)> {
        let towards = self.plan.citadel().map_or([0, 0], |c| c.pos);
        let mid = [(from[0] + towards[0]) / 2, (from[1] + towards[1]) / 2];
        let p = self.near(mid, &[PoiKind::Ruin, PoiKind::Watchtower, PoiKind::Shrine, PoiKind::Farmstead], 900.0)?;
        self.used.push(p.id);
        Some((p.id, self.place_of(p)))
    }

    fn interlude(&mut self, level: u32, poi: u16, place: Place, keeper: &Person, next_capital: Option<&str>) {
        let ch = self.chapter("Interlude".into(), "The Herald".into());
        let pos = place.pos;
        let _ = poi;
        let name = "The Herald".to_string();
        let c = self.ctx();
        let (brief, taunt, end) = script::herald_first(&c, &place.name, next_capital);
        let mut foe = self.foe(Tier::Herald, name.clone(), "minecraft:evoker", Theme::Crypt, level, pos, vec!["minecraft:vex", "minecraft:vex", "minecraft:skeleton"], taunt);
        foe.flee_at = Some(0.4);
        let step = self.slay(ch, "The Grey Watcher".into(), keeper, foe, place, brief, end);
        step.gear = Some(GearReward { rarity: Rarity::Epic, level });
    }

    // ---- the end ----

    fn finale(&mut self) -> Option<()> {
        let n = self.realms.len();
        let ch = self.chapter(format!("Chapter {}", roman(n + 1)), TITLE.into());
        let home = &self.realms[0];
        let (loremaster, capital) = (home.keeper.clone(), home.capital);
        let level = self.level(n, capital.center) + 1;
        // The citadel; a world planned before it stands has its farthest delve instead.
        let (pos, floor, delve, place_name, is_citadel) = match self.plan.citadel() {
            Some(c) => (c.pos, None, None, self.lore.citadel.clone(), true),
            None => {
                let far = self.plan.pois.iter().filter(|p| p.kind == PoiKind::Dungeon).max_by(|a, b| dist(a.pos, capital.center).total_cmp(&dist(b.pos, capital.center)));
                match far {
                    Some(d) => {
                        self.lore.citadel = format!("the Hollow Barrow under {}", crate::rpg::boss::Boss::delve_name(self.plan, d.id));
                        let lair = crate::rpg::boss::Boss::lair(self.plan, d);
                        (d.pos, Some(([lair[0], lair[2]], lair[1])), Some(d.id), self.lore.citadel.clone(), false)
                    }
                    None => {
                        let p = [capital.center[0] - 600, capital.center[1] - 600];
                        self.lore.citadel = "the Hollow Barrow in the wilds".into();
                        (p, None, None, self.lore.citadel.clone(), false)
                    }
                }
            }
        };
        let _ = delve;
        let off = |o: [i32; 3]| [pos[0] + o[0], pos[1] + o[2]];
        let (gate, court, throne) = if is_citadel {
            use crate::rpg::world::build::citadel::{COURTYARD, GATE, THRONE_HALL};
            (off(GATE), off(COURTYARD), off(THRONE_HALL))
        } else {
            let t = floor.map_or(pos, |(p, _)| p);
            (pos, pos, t)
        };
        let dir = crate::rpg::npc::dialogue::compass(capital.center, pos);
        let far = crate::rpg::npc::dialogue::about(dist(capital.center, pos));
        let c = self.ctx();
        let (t1, b1, s1, r1) = script::all_shards(&c, &loremaster, dir, &far, is_citadel);
        self.meet(ch, t1, &loremaster, b1, s1, r1, level);

        let waste = Place { name: place_name.clone(), pos, radius: if is_citadel { 70 } else { 24 } };
        let c = self.ctx();
        let (begin, end) = script::the_waste(&c, dir, is_citadel);
        let wb = format!("Cross the wilds to {place_name}.");
        self.push(Step {
            chapter: ch,
            title: "The Ashen Waste".into(),
            objective: Objective::Explore { at: waste.clone() },
            giver: loremaster.clone(),
            brief: wb,
            speech: Vec::new(),
            reply: String::new(),
            begin,
            end,
            reward: Reward { coins: 50, xp: 60, skill_xp: Some((Skill::Acrobatics, 300)), ..Reward::default() },
            gear: None,
            shard: None,
            foe: None,
        });

        let gate_place = Place { name: if is_citadel { format!("the gate of {}", self.lore.citadel) } else { place_name.clone() }, pos: gate, radius: 24 };
        let gname = self.hollow_name("the Gatewarden");
        let c = self.ctx();
        let (gb, gt, ge) = script::gatewarden(&c, &gname);
        let gfoe = self.foe(Tier::Warden, gname.clone(), "minecraft:wither_skeleton", Theme::Crypt, level + 1, gate, vec!["minecraft:wither_skeleton", "minecraft:skeleton", "minecraft:skeleton", "minecraft:zombie"], gt);
        self.slay(ch, "The Black Gate".into(), &loremaster, gfoe, gate_place, gb, ge);

        let court_place = Place { name: if is_citadel { format!("the courtyard of {}", self.lore.citadel) } else { place_name.clone() }, pos: court, radius: 24 };
        let c = self.ctx();
        let (hb, ht, he) = script::herald_last(&c);
        let mut hfoe = self.foe(Tier::Herald, "The Herald".into(), "minecraft:evoker", Theme::Crypt, level + 2, court, vec!["minecraft:vex", "minecraft:vex", "minecraft:wither_skeleton"], ht);
        hfoe.health *= 1.5;
        let step = self.slay(ch, "The Herald Unmasked".into(), &loremaster, hfoe, court_place, hb, he);
        step.gear = Some(GearReward { rarity: Rarity::Epic, level: level + 2 });

        let hall = Place { name: if is_citadel { format!("the throne hall of {}", self.lore.citadel) } else { place_name.clone() }, pos: throne, radius: 16 };
        let king = format!("{}, the Hollow King", self.lore.emperor);
        let c = self.ctx();
        let (kb, kt, ke) = script::king(&c);
        let mut kfoe = self.foe(Tier::King, king.clone(), "minecraft:wither_skeleton", Theme::Crypt, level + 4, throne, vec!["minecraft:wither_skeleton", "minecraft:wither_skeleton"], kt);
        if let Some((_, y)) = floor {
            kfoe.y = Some(y);
        }
        kfoe.wake = 14.0;
        let step = self.slay(ch, TITLE.into(), &loremaster, kfoe, hall, kb, ke);
        step.gear = Some(GearReward { rarity: Rarity::Legendary, level: level + 4 });
        step.reward.coins += 400;

        let ep = self.chapter("Epilogue".into(), "The Ash Settles".into());
        let c = self.ctx();
        let (t, b, s, r) = script::epilogue(&c, &loremaster);
        let step = self.meet(ep, t, &loremaster, b, s, r, level);
        step.reward.coins = 1000;
        step.reward.xp = 500;
        Some(())
    }
}

struct Trust {
    /// What the keeper asks (the end of their first speech).
    ask: String,
    steps: Vec<Step>,
    /// A tribute is handed to the keeper (so their next words come with it).
    tribute: bool,
}

/// Someone of a settlement, by the first profession in `prefs` that lives there (else any
/// grown-up).
pub fn person(plan: &WorldPlan, index: &PlanIndex, s: &Settlement, prefs: &[Profession]) -> Option<Person> {
    let layout = index.layout(s.id)?;
    let people: Vec<npc::Npc> = npc::residents(plan, layout).into_iter().filter(|id| !id.is_gate_guard()).filter_map(|id| npc::npc(plan, layout, id)).collect();
    let n = prefs
        .iter()
        .find_map(|p| people.iter().find(|n| n.profession == *p))
        .or_else(|| people.iter().find(|n| n.profession != Profession::Child))?;
    let role = match n.profession {
        Profession::Scholar => "loremaster".to_string(),
        Profession::Lord => "steward".to_string(),
        Profession::Priest => "priest".to_string(),
        Profession::Guard => "captain of the guard".to_string(),
        Profession::Townsfolk => n.occupation.map_or("elder".to_string(), |o| o.to_lowercase()),
        p => p.name().to_string(),
    };
    let at = Place { name: s.name.clone(), pos: npc::post(layout, n.id)?, radius: 6 };
    Some(Person { id: n.id, name: n.full_name(), role, at })
}

#[cfg(test)]
mod tests;
