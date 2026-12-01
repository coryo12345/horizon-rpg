//! Conversations. A [`DialogueView`] is one page of a conversation (who's speaking, what they
//! say, what you can answer); the server builds it and sends it to the player's screen, and the
//! player's choice comes back as a [`Choice`].
//!
//! Lines are composed from small phrase tables (trait × profession × time of day), and rumours
//! point at real places in the world plan.
use super::{Npc, Profession, Trait};
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;
use crate::rpg::world::build::buildings::Function;
use crate::rpg::world::placement;
use crate::rpg::world::plan::{PoiKind, Settlement, SettlementKind, WorldPlan, dist};
use crate::rpg::world::settlement::Layout;

/// What the player can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    Talk,
    Directions,
    Work,
    Trade,
    Farewell,
}

impl Choice {
    const ALL: [Choice; 5] = [Choice::Talk, Choice::Directions, Choice::Work, Choice::Trade, Choice::Farewell];

    pub const fn label(self) -> &'static str {
        match self {
            Choice::Talk => "Any news?",
            Choice::Directions => "Which way to...?",
            Choice::Work => "Need a hand with anything?",
            Choice::Trade => "Let's trade.",
            Choice::Farewell => "Farewell.",
        }
    }

    pub fn tag(self) -> u8 {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as u8
    }

    pub fn from_tag(t: u8) -> Option<Self> {
        Self::ALL.get(t as usize).copied()
    }
}

/// One page of a conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogueView {
    /// The NPC's entity id (so the answer finds them).
    pub entity: u32,
    pub name: String,
    pub title: String,
    pub text: String,
    pub choices: Vec<Choice>,
}

impl Codec for DialogueView {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.entity as u64);
        w.str(&self.name);
        w.str(&self.title);
        w.str(&self.text);
        w.varint(self.choices.len() as u64);
        for c in &self.choices {
            w.u8(c.tag());
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let entity = r.varint()? as u32;
        let (name, title, text) = (r.str()?, r.str()?, r.str()?);
        let n = r.varint()?.min(8);
        let mut choices = Vec::new();
        for _ in 0..n {
            choices.push(Choice::from_tag(r.u8()?).ok_or(DecodeError::Invalid("dialogue choice"))?);
        }
        Ok(DialogueView { entity, name, title, text, choices })
    }
}

/// What a conversation knows about the world and the moment.
pub struct Scene<'a> {
    pub plan: &'a WorldPlan,
    pub layout: &'a Layout,
    pub settlement: &'a Settlement,
    pub day_time: u64,
    pub player: &'a str,
    /// The NPC's entity id.
    pub entity: u32,
}

fn time_word(day_time: u64) -> &'static str {
    match day_time % 24000 {
        t if t < 5000 => "morning",
        t if t < 11000 => "day",
        t if t < 13000 => "evening",
        _ => "night",
    }
}

/// "north-east" and the like, from `from` to `to` (+z is south).
pub fn compass(from: [i32; 2], to: [i32; 2]) -> &'static str {
    let (dx, dz) = ((to[0] - from[0]) as f64, (to[1] - from[1]) as f64);
    // 0 = east, counter-clockwise in screen terms with -z as north.
    let a = (-dz).atan2(dx).to_degrees().rem_euclid(360.0);
    const NAMES: [&str; 8] = ["east", "north-east", "north", "north-west", "west", "south-west", "south", "south-east"];
    NAMES[((a + 22.5) / 45.0) as usize % 8]
}

/// Rounds a distance to something a person would say.
fn about(d: f64) -> String {
    let step = if d < 300.0 { 50.0 } else { 100.0 };
    format!("{}", ((d / step).round().max(1.0) * step) as i32)
}

fn fill(template: &str, npc: &Npc, scene: &Scene<'_>) -> String {
    let kingdom = scene.plan.kingdom(scene.settlement.kingdom).map(|k| k.name.clone()).unwrap_or_default();
    template
        .replace("{player}", scene.player)
        .replace("{tod}", time_word(scene.day_time))
        .replace("{settlement}", &scene.settlement.name)
        .replace("{kingdom}", &kingdom)
        .replace("{prof}", npc.profession.name())
}

fn opener(t: Trait) -> &'static [&'static str] {
    match t {
        Trait::Cheerful => &["Well met, {player}!", "What a fine {tod} it is!", "Ha! A new face in {settlement}!"],
        Trait::Gruff => &["What do you want?", "Hmph. Make it quick.", "Another traveller. Wonderful."],
        Trait::Greedy => &["Coin to spend, have you?", "Everything has a price, friend.", "Looking prosperous, {player}."],
        Trait::Pious => &["The light keep you, traveller.", "Blessings on this {tod}.", "Walk in grace, {player}."],
        Trait::Nervous => &["Oh! You startled me.", "Is... is something the matter?", "Keep your voice down, please."],
        Trait::Boastful => &["You've heard of me, surely?", "Finest {prof} in all of {kingdom}, that's me.", "Ask anyone about me."],
        Trait::Kind => &["Welcome to {settlement}, friend.", "You look weary. Rest a while.", "Good {tod} to you, {player}."],
        Trait::Curious => &["Where have you come from?", "Tell me, what news from the road?", "A traveller! What's it like out there?"],
    }
}

fn profession_line(p: Profession) -> &'static [&'static str] {
    match p {
        Profession::Townsfolk => &["{settlement} is a quiet place, mostly.", "I was born here, and I'll likely die here.", ""],
        Profession::Farmer => &["The fields won't tend themselves.", "Rain's coming, I can feel it in my knees.", "Good soil round {settlement}."],
        Profession::Blacksmith => &["If it's steel you need, my forge is hot.", "Mind the sparks.", "A blade is only as good as its smith."],
        Profession::Innkeeper => &["Beds upstairs, ale down here.", "Sit, sit! You look thirsty.", "No brawling in my tavern."],
        Profession::Priest => &["The temple doors are always open.", "Even the weary find rest here.", ""],
        Profession::Merchant => &["Finest goods this side of {kingdom}.", "Buy now, before the prices rise.", ""],
        Profession::Stallkeeper => &["Fresh goods, fair prices!", "Best stall in the square!", ""],
        Profession::Guard => &["Keep your weapons sheathed in {settlement}.", "Mind the roads. Bandits grow bold.", "Move along."],
        Profession::Scholar => &["Knowledge grows when it is shared.", "Have you read the old histories of {kingdom}?", ""],
        Profession::Lord => &["{kingdom} prospers under my watch.", "Speak, and be brief.", "The realm has need of capable hands."],
    }
}

/// The first page: a greeting, and what you can say.
pub fn open(npc: &Npc, scene: &Scene<'_>) -> DialogueView {
    let mut rng = Rng::new(combine(npc.seed, scene.day_time / 1000));
    let a = rng.pick(opener(npc.traits[0])).copied().unwrap_or("Hello.");
    let b = rng.pick(profession_line(npc.profession)).copied().unwrap_or("");
    let text = fill(&format!("{a} {b}"), npc, scene).trim().to_string();
    view(npc, scene, text)
}

fn view(npc: &Npc, scene: &Scene<'_>, text: String) -> DialogueView {
    let mut choices = vec![Choice::Talk, Choice::Directions, Choice::Work];
    if npc.profession.trades() {
        choices.push(Choice::Trade);
    }
    choices.push(Choice::Farewell);
    DialogueView {
        entity: scene.entity,
        name: npc.full_name(),
        title: npc.profession.title(&scene.settlement.name),
        text,
        choices,
    }
}

/// The answer to a choice; `None` ends the conversation.
pub fn answer(npc: &Npc, scene: &Scene<'_>, choice: Choice) -> Option<DialogueView> {
    let mut rng = Rng::new(combine(npc.seed ^ choice.tag() as u64, scene.day_time / 600));
    let text = match choice {
        Choice::Farewell => return None,
        Choice::Talk => rumour(npc, scene, &mut rng),
        Choice::Directions => directions(scene),
        Choice::Work => {
            if npc.has(Trait::Gruff) {
                "Work? Not for the likes of you. Not yet, anyway.".into()
            } else {
                "Nothing right now. Ask me again another day.".into()
            }
        }
        Choice::Trade => "My stock's not in yet. Come back soon.".into(),
    };
    Some(view(npc, scene, text))
}

/// A rumour about a real place near the settlement.
fn rumour(npc: &Npc, scene: &Scene<'_>, rng: &mut Rng) -> String {
    let here = scene.settlement.center;
    let mut near: Vec<_> = scene.plan.pois.iter().filter(|p| dist(p.pos, here) < 700.0).collect();
    near.sort_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)));
    near.truncate(8);
    let interesting: Vec<_> = near
        .iter()
        .filter(|p| matches!(p.kind, PoiKind::BanditCamp | PoiKind::Ruin | PoiKind::MerchantCamp | PoiKind::Shrine | PoiKind::Inn | PoiKind::Watchtower))
        .collect();
    let Some(p) = rng.pick(&interesting) else {
        return local_gossip(npc, scene, rng);
    };
    if rng.chance(0.25) {
        return local_gossip(npc, scene, rng);
    }
    let (d, dir) = (about(dist(p.pos, here)), compass(here, p.pos));
    let road_to = p
        .road
        .and_then(|r| scene.plan.roads.get(r as usize))
        .and_then(|r| r.ends.iter().filter(|e| **e != scene.settlement.id).find_map(|e| scene.plan.settlement(*e)))
        .map(|s| s.name.clone());
    let on_road = road_to.map(|n| format!(" on the road to {n}")).unwrap_or_default();
    match p.kind {
        PoiKind::BanditCamp => format!("Bandits have made camp {d} blocks {dir} of here{on_road}. Folk who travel that way come back lighter, if at all."),
        PoiKind::Ruin => format!("There's an old ruin about {d} blocks {dir} of here. They say something's still buried in it."),
        PoiKind::MerchantCamp => format!("Traders have pitched their tents {d} blocks {dir}{on_road}. Strange wares, fair prices."),
        PoiKind::Shrine => format!("Pilgrims walk {d} blocks {dir} to an old shrine. They say it brings luck."),
        PoiKind::Inn => format!("The {} inn lies {d} blocks {dir}{on_road}. Best stew in {}.", placement::poi_inn_name(scene.plan, p.id), kingdom_name(scene)),
        _ => format!("Our soldiers keep a watchtower {d} blocks {dir} of here."),
    }
}

fn kingdom_name(scene: &Scene<'_>) -> String {
    scene.plan.kingdom(scene.settlement.kingdom).map(|k| k.name.clone()).unwrap_or_default()
}

fn local_gossip(npc: &Npc, scene: &Scene<'_>, rng: &mut Rng) -> String {
    let has = |f: Function| scene.layout.plots.iter().any(|p| p.spec.function == f);
    let mut lines: Vec<String> = vec![format!("{} has been quiet lately. Too quiet, if you ask me.", scene.settlement.name)];
    if has(Function::Tavern) && npc.profession != Profession::Innkeeper {
        lines.push("The tavern's the place to be of an evening. Everyone ends up there.".into());
    }
    if has(Function::Smithy) && npc.profession != Profession::Blacksmith {
        lines.push("Our smith's the best for miles. Ask anyone.".into());
    }
    if has(Function::Temple) {
        lines.push("The priest says the old roads are cursed at night. I stay in.".into());
    }
    if let Some(k) = scene.plan.kingdom(scene.settlement.kingdom) {
        let cap = &scene.plan.settlements[k.capital as usize];
        if cap.id != scene.settlement.id {
            lines.push(format!("They say {} grows richer by the day, and we see none of it.", cap.name));
        }
    }
    rng.pick(&lines).cloned().unwrap_or_default()
}

/// The nearest waystone and settlements, and the capital.
fn directions(scene: &Scene<'_>) -> String {
    let here = scene.settlement.center;
    let mut parts = Vec::new();
    let mut others: Vec<_> = scene.plan.settlements.iter().filter(|s| s.id != scene.settlement.id).collect();
    others.sort_by(|a, b| dist(a.center, here).total_cmp(&dist(b.center, here)));
    for s in others.iter().take(2) {
        parts.push(format!("{} the {} of {} lies {} blocks {}", if parts.is_empty() { "" } else { "and" }, s.kind.name(), s.name, about(dist(s.center, here)), compass(here, s.center)));
    }
    let mut text = parts.join(", ").trim().to_string();
    if let Some(first) = text.get(..1) {
        text = first.to_uppercase() + &text[1..] + ".";
    }
    if let Some(k) = scene.plan.kingdom(scene.settlement.kingdom) {
        let cap = &scene.plan.settlements[k.capital as usize];
        if cap.id != scene.settlement.id && !others.iter().take(2).any(|s| s.id == cap.id) {
            text.push_str(&format!(" {}, our capital, is {} blocks {}.", cap.name, about(dist(cap.center, here)), compass(here, cap.center)));
        } else if cap.id == scene.settlement.id {
            text.push_str(&format!(" You're standing in the capital of {}.", k.full_name()));
        }
    }
    if let Some(w) = scene.plan.pois.iter().filter(|p| p.kind == PoiKind::Waystone).min_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)))
        && dist(w.pos, here) < 800.0
    {
        text.push_str(&format!(" The nearest waystone stands {} blocks {}.", about(dist(w.pos, here)), compass(here, w.pos)));
    }
    if scene.settlement.kind == SettlementKind::Hamlet && text.is_empty() {
        text = "Can't say I've ever been far from home.".into();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::npc::{npc, residents};
    use crate::rpg::world::index::PlanIndex;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn compass_points() {
        assert_eq!(compass([0, 0], [0, -10]), "north");
        assert_eq!(compass([0, 0], [10, 0]), "east");
        assert_eq!(compass([0, 0], [10, 10]), "south-east");
        assert_eq!(compass([0, 0], [-10, -10]), "north-west");
    }

    #[test]
    fn conversations_read_well_and_roundtrip() {
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        for s in plan.settlements.iter().take(6) {
            let layout = index.layout(s.id).unwrap();
            for id in residents(&plan, layout).into_iter().take(8) {
                let n = npc(&plan, layout, id).unwrap();
                let scene = Scene { plan: &plan, layout, settlement: s, day_time: 3000, player: "Steve", entity: 77 };
                let first = open(&n, &scene);
                assert!(!first.text.is_empty() && !first.text.contains('{'), "{}", first.text);
                assert_eq!(first.choices.last(), Some(&Choice::Farewell));
                assert_eq!(DialogueView::from_bytes(&first.to_bytes()).unwrap(), first);
                for c in [Choice::Talk, Choice::Directions, Choice::Work] {
                    let page = answer(&n, &scene, c).unwrap();
                    assert!(!page.text.is_empty() && !page.text.contains('{'), "{c:?}: {}", page.text);
                }
                assert!(answer(&n, &scene, Choice::Farewell).is_none());
            }
        }
    }
}
