//! Conversations. A [`DialogueView`] is one page of a conversation (who's speaking, what they
//! say, what you can answer); the server builds it and sends it to the player's screen, and the
//! player's choice comes back as a [`Choice`].
//!
//! Lines are composed from small phrase tables (trait × profession × time of day), and rumours
//! point at real places in the world plan.
use super::{Npc, Profession, Trait};
use crate::rpg::quest::{Objective, Quest, QuestLog, generate, pools};
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};
use crate::rpg::world::index::PlanIndex;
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
    /// Back to the first page.
    Back,
    /// Hear about today's offer `i`.
    Offer(u8),
    /// Take offer `i` on.
    Accept(u8),
    /// Hand in the quest at index `i` of the player's log.
    TurnIn(u8),
    /// Ask about the stables (stablemasters and innkeepers).
    Stables,
    /// Buy a mount of breed `i` (of [`Breed::ALL`]).
    BuyMount(u8),
    /// Train the mount whose whistle is in hand.
    TrainMount,
    /// Ask a smith to work the gear in hand.
    Forge,
    /// Hone it one step.
    Hone,
    /// Reroll its properties.
    Reforge,
    /// The elements it could be imbued with.
    ImbueMenu,
    /// Imbue it with element `i` (of [`Imbue::ALL`]).
    Imbue(u8),
    /// Page `i` of what someone in the main story has to say.
    StoryPage(u8),
    /// The player's answer at the end of it: hands the story's step in.
    StoryDone,
}

impl Choice {
    const PLAIN: [Choice; 13] = [
        Choice::Talk,
        Choice::Directions,
        Choice::Work,
        Choice::Trade,
        Choice::Farewell,
        Choice::Back,
        Choice::Stables,
        Choice::TrainMount,
        Choice::Forge,
        Choice::Hone,
        Choice::Reforge,
        Choice::ImbueMenu,
        Choice::StoryDone,
    ];

    /// The usual words for a choice (quest choices are labelled by the page).
    pub const fn label(self) -> &'static str {
        match self {
            Choice::Talk => "Any news?",
            Choice::Directions => "Which way to...?",
            Choice::Work => "Need a hand with anything?",
            Choice::Trade => "Let's trade.",
            Choice::Farewell => "Farewell.",
            Choice::Back => "Let's talk about something else.",
            Choice::Offer(_) => "Tell me more.",
            Choice::Accept(_) => "I'll do it.",
            Choice::TurnIn(_) => "About that task...",
            Choice::Stables => "About the stables...",
            Choice::BuyMount(_) => "I'll buy one.",
            Choice::TrainMount => "Train my mount (hold its whistle).",
            Choice::Forge => "Could you work my gear? (hold it)",
            Choice::Hone => "Hone it.",
            Choice::Reforge => "Reforge it.",
            Choice::ImbueMenu => "Imbue it with an element...",
            Choice::Imbue(_) => "Imbue it.",
            Choice::StoryPage(_) => "Go on...",
            Choice::StoryDone => "I will.",
        }
    }

    /// The wire form: kind in the high byte, argument in the low.
    pub fn tag(self) -> u16 {
        match self {
            Choice::Offer(i) => 0x100 | i as u16,
            Choice::Accept(i) => 0x200 | i as u16,
            Choice::TurnIn(i) => 0x300 | i as u16,
            Choice::BuyMount(i) => 0x400 | i as u16,
            Choice::Imbue(i) => 0x500 | i as u16,
            Choice::StoryPage(i) => 0x600 | i as u16,
            c => Self::PLAIN.iter().position(|p| *p == c).unwrap_or(0) as u16,
        }
    }

    pub fn from_tag(t: u16) -> Option<Self> {
        let arg = (t & 0xFF) as u8;
        match t >> 8 {
            0 => Self::PLAIN.get(arg as usize).copied(),
            1 => Some(Choice::Offer(arg)),
            2 => Some(Choice::Accept(arg)),
            3 => Some(Choice::TurnIn(arg)),
            4 => Some(Choice::BuyMount(arg)),
            5 => Some(Choice::Imbue(arg)),
            6 => Some(Choice::StoryPage(arg)),
            _ => None,
        }
    }
}

/// An answer on a page: the choice and the words shown for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub choice: Choice,
    pub label: String,
}

impl Answer {
    fn plain(choice: Choice) -> Self {
        Answer { choice, label: choice.label().into() }
    }
}

/// The most answers a page offers.
pub const MAX_ANSWERS: usize = 8;

/// One page of a conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogueView {
    /// The NPC's entity id (so the answer finds them).
    pub entity: u32,
    pub name: String,
    pub title: String,
    pub text: String,
    pub choices: Vec<Answer>,
}

impl Codec for DialogueView {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.entity as u64);
        w.str(&self.name);
        w.str(&self.title);
        w.str(&self.text);
        w.varint(self.choices.len() as u64);
        for c in &self.choices {
            w.varint(c.choice.tag() as u64);
            w.str(&c.label);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let entity = r.varint()? as u32;
        let (name, title, text) = (r.str()?, r.str()?, r.str()?);
        let n = r.varint()?.min(MAX_ANSWERS as u64);
        let mut choices = Vec::new();
        for _ in 0..n {
            let choice = Choice::from_tag(r.varint()? as u16).ok_or(DecodeError::Invalid("dialogue choice"))?;
            choices.push(Answer { choice, label: r.str()? });
        }
        Ok(DialogueView { entity, name, title, text, choices })
    }
}

/// Something the adapter must do along with showing a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Add this quest to the player's log.
    Accept(Quest),
    /// Finish the quest at this index of the log and pay its reward (taking gathered items).
    Complete(usize),
    /// Open this NPC's shop instead of a page.
    OpenShop,
    /// Sell the player a mount of this breed (its price is checked and taken by the adapter).
    BuyMount(crate::rpg::mounts::Breed),
    /// Train the mount whose whistle the player holds, if they can pay.
    TrainMount,
    /// Work the held gear (the adapter checks and takes the price again).
    Hone,
    Reforge,
    Imbue(crate::rpg::loot::Imbue),
}

/// What an answer leads to: the next page (None ends the talk) and anything to apply.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub view: Option<DialogueView>,
    pub effect: Option<Effect>,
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
    pub index: &'a PlanIndex,
    /// The player's quests.
    pub quests: &'a QuestLog,
    /// How many of an item the player carries.
    pub have: &'a dyn Fn(&str) -> u32,
    /// The gear in the player's main hand, if any (for the forge).
    pub held: Option<&'a crate::rpg::loot::Gear>,
    /// How the NPC's kingdom regards the player.
    pub standing: crate::rpg::faction::Standing,
    /// The world's main story.
    pub story: Option<&'a crate::rpg::story::Saga>,
}

impl Scene<'_> {
    fn day(&self) -> u64 {
        self.day_time / 24000
    }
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
pub fn about(d: f64) -> String {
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
        Profession::Child => &["", "", ""],
        Profession::Bard => &["Care for a song? Come to the tavern tonight.", "Every road has a tale. Got one for me?", "I've a ballad for every inn in {kingdom}."],
        Profession::Stablemaster => &["Mind where you step.", "A good horse is worth ten swords on the road.", "Need a mount? I've the best in {settlement}."],
    }
}

/// What children say, whatever their temper.
const CHILD_OPENERS: &[&str] = &[
    "Are you an adventurer? Have you killed a dragon?",
    "Can I hold your sword? Just for a moment?",
    "Mum says I'm not to talk to strangers. But you look nice.",
    "Wanna see me jump? Watch!",
    "I'm going to be a knight when I grow up.",
    "Tag! You're it!",
    "Have you ever seen a creeper? Bet you were scared.",
];

/// A child's "news".
const CHILD_NEWS: &[&str] = &[
    "There's a frog in the well. I named him Sir Hops.",
    "The smith let me pump the bellows once! It was SO hot.",
    "I found a shiny stone by the road. It's my treasure now. You can't have it.",
    "My big brother says there's a ghost in the old ruin. I'm not scared. Much.",
    "If you go round the plaza ten times fast you fall over. I tried.",
    "Don't tell anyone, but I know where the innkeeper hides the honey cakes.",
];

/// The first page: a greeting, and what you can say.
pub fn open(npc: &Npc, scene: &Scene<'_>) -> DialogueView {
    let mut rng = Rng::new(combine(npc.seed, scene.day_time / 1000));
    let a = if npc.profession == Profession::Child { CHILD_OPENERS } else { opener(npc.traits[0]) };
    let a = rng.pick(a).copied().unwrap_or("Hello.");
    // How the kingdom regards you colours the welcome (children don't keep track).
    let a = match scene.standing.greeting() {
        Some(g) if npc.profession != Profession::Child => g,
        _ => a,
    };
    let b = rng.pick(profession_line(npc.profession)).copied().unwrap_or("");
    let text = fill(&format!("{a} {b}"), npc, scene).trim().to_string();
    view(npc, scene, text)
}

/// A page with the usual answers: quests to hand in here, then talk, work, trade, farewell.
fn view(npc: &Npc, scene: &Scene<'_>, text: String) -> DialogueView {
    let mut choices: Vec<Answer> = turn_in_answers(npc, scene);
    choices.extend([Answer::plain(Choice::Talk), Answer::plain(Choice::Directions)]);
    // Those their kingdom won't deal with get news and directions, nothing more.
    if scene.standing.will_deal() {
        choices.push(Answer::plain(Choice::Work));
        if npc.profession.trades() {
            choices.push(Answer::plain(Choice::Trade));
        }
        if npc.profession.keeps_stables() && !npc.id.is_traveller() {
            choices.push(Answer::plain(Choice::Stables));
        }
        if npc.profession == Profession::Blacksmith {
            choices.push(Answer::plain(Choice::Forge));
        }
    }
    choices.push(Answer::plain(Choice::Farewell));
    choices.truncate(MAX_ANSWERS);
    page(npc, scene, text, choices)
}

fn page(npc: &Npc, scene: &Scene<'_>, text: String, choices: Vec<Answer>) -> DialogueView {
    let title = if npc.id.is_traveller() {
        match npc.profession {
            Profession::Merchant => "Travelling Merchant".to_string(),
            Profession::Guard => "Road Warden".to_string(),
            _ => "Pilgrim".to_string(),
        }
    } else {
        npc.title(&scene.settlement.name)
    };
    DialogueView { entity: scene.entity, name: npc.full_name(), title, text, choices }
}

fn turn_in_answers(npc: &Npc, scene: &Scene<'_>) -> Vec<Answer> {
    scene
        .quests
        .turn_ins(npc.id)
        .into_iter()
        .take(3)
        .map(|i| {
            let q = &scene.quests.active[i].quest;
            let label = match q.objective {
                _ if q.story.is_some() => format!("[Story] {}", q.title),
                Objective::Deliver { .. } => format!("[Deliver] A letter from {}", q.giver_name),
                _ => format!("[Quest] {}", q.title),
            };
            Answer { choice: Choice::TurnIn(i as u8), label }
        })
        .collect()
}

fn plain(view: Option<DialogueView>) -> Reply {
    Reply { view, effect: None }
}

/// The answer to a choice.
pub fn answer(npc: &Npc, scene: &Scene<'_>, choice: Choice) -> Reply {
    let mut rng = Rng::new(combine(npc.seed ^ choice.tag() as u64, scene.day_time / 600));
    // The story goes on whatever a kingdom thinks of you.
    let refused = !scene.standing.will_deal()
        && !matches!(choice, Choice::Talk | Choice::Directions | Choice::Farewell | Choice::Back | Choice::TurnIn(_) | Choice::StoryPage(_) | Choice::StoryDone);
    if refused {
        return plain(Some(view(npc, scene, "I'll not do business with the likes of you.".into())));
    }
    let text = match choice {
        Choice::Farewell => return plain(None),
        Choice::Back => return plain(Some(open(npc, scene))),
        Choice::Talk if npc.profession == Profession::Child => rng.pick(CHILD_NEWS).copied().unwrap_or("").into(),
        Choice::Talk if npc.profession == Profession::Bard => ballad(scene, &mut rng),
        Choice::Talk => rumour(npc, scene, &mut rng),
        Choice::Directions => directions(scene),
        Choice::Work if npc.id.is_traveller() => match npc.profession {
            Profession::Guard => "We keep the road safe. If you see bandits, tell the nearest guard post.".into(),
            Profession::Priest => "I walk to the shrines. The road is my prayer.".into(),
            _ => "I'm only passing through, friend. But my wares are for sale.".into(),
        },
        Choice::Work if npc.profession == Profession::Child => "Work? I'm only little! Ask my mum.".into(),
        Choice::Work => return plain(Some(work(npc, scene))),
        Choice::Offer(i) => return plain(offer(npc, scene, i as usize)),
        Choice::Accept(i) => return accept(npc, scene, i as usize),
        Choice::TurnIn(i) if scene.quests.active.get(i as usize).is_some_and(|a| a.quest.story.is_some()) => return story_page(npc, scene, 0),
        Choice::TurnIn(i) => return turn_in(npc, scene, i as usize, &mut rng),
        Choice::StoryPage(p) => return story_page(npc, scene, p as usize),
        Choice::StoryDone => return story_done(npc, scene),
        Choice::Trade if npc.profession.trades() => return Reply { view: None, effect: Some(Effect::OpenShop) },
        Choice::Trade => "I've nothing to sell, friend.".into(),
        Choice::Stables | Choice::BuyMount(_) | Choice::TrainMount if !npc.profession.keeps_stables() => "I don't keep horses, friend.".into(),
        Choice::Stables => return plain(Some(stables(npc, scene, None))),
        Choice::Forge | Choice::Hone | Choice::Reforge | Choice::ImbueMenu | Choice::Imbue(_) if npc.profession != Profession::Blacksmith => {
            "I'm no smith, friend.".into()
        }
        Choice::Forge => return plain(Some(forge(npc, scene, None))),
        Choice::ImbueMenu => return plain(Some(imbue_menu(npc, scene))),
        Choice::Hone | Choice::Reforge | Choice::Imbue(_) => return smith(npc, scene, choice),
        Choice::BuyMount(i) => return buy_mount(npc, scene, i as usize),
        Choice::TrainMount => {
            let text = "Let's have a look at your mount, then.".to_string();
            return Reply { view: Some(stables(npc, scene, Some(text))), effect: Some(Effect::TrainMount) };
        }
    };
    plain(Some(view(npc, scene, text)))
}

/// The breeds a stable sells: innkeepers keep donkeys and horses; stablemasters camels too.
pub fn stable_breeds(npc: &Npc) -> Vec<crate::rpg::mounts::Breed> {
    use crate::rpg::mounts::Breed;
    Breed::ALL
        .into_iter()
        .filter(|b| b.price().is_some() && (npc.profession == Profession::Stablemaster || *b != Breed::Camel))
        .collect()
}

/// What the player's coins are worth, in copper.
fn purse(scene: &Scene<'_>) -> u32 {
    (scene.have)("rpg:copper_coin") + (scene.have)("rpg:silver_coin") * 10 + (scene.have)("rpg:gold_coin") * 100
}

/// The stables: mounts for sale, and training.
fn stables(npc: &Npc, scene: &Scene<'_>, text: Option<String>) -> DialogueView {
    let mut choices = Vec::new();
    for b in stable_breeds(npc) {
        let i = crate::rpg::mounts::Breed::ALL.iter().position(|x| *x == b).unwrap_or(0) as u8;
        let price = crate::rpg::economy::price_short(b.price().unwrap_or(0));
        choices.push(Answer { choice: Choice::BuyMount(i), label: format!("Buy a {} ({price})", b.titles()[0]) });
    }
    choices.push(Answer::plain(Choice::TrainMount));
    choices.push(Answer::plain(Choice::Back));
    let text = text.unwrap_or_else(|| {
        let mut t = if npc.profession == Profession::Innkeeper {
            "There's a stable round the back. I can sell you a beast, or work the one you've got.".to_string()
        } else {
            "Finest animals in the kingdom. Each comes with a whistle: blow it and they come to you, wherever you are.".to_string()
        };
        t.push_str(" Training makes a mount faster, stronger and a better jumper.");
        t
    });
    page(npc, scene, text, choices)
}

fn buy_mount(npc: &Npc, scene: &Scene<'_>, i: usize) -> Reply {
    let Some(breed) = crate::rpg::mounts::Breed::ALL.get(i).copied().filter(|b| stable_breeds(npc).contains(b)) else {
        return plain(Some(stables(npc, scene, None)));
    };
    let price = breed.price().unwrap_or(u32::MAX);
    if purse(scene) < price {
        let text = format!("A {} is {}. Come back when you've the coin.", breed.titles()[0], crate::rpg::economy::price_words(price));
        return plain(Some(stables(npc, scene, Some(text))));
    }
    let text = format!("A fine choice. Here's the whistle: blow it and your {} will come.", breed.name().to_lowercase());
    Reply { view: Some(stables(npc, scene, Some(text))), effect: Some(Effect::BuyMount(breed)) }
}

/// The forge: what the smith can do to the gear in hand, and what it costs.
fn forge(npc: &Npc, scene: &Scene<'_>, text: Option<String>) -> DialogueView {
    use crate::rpg::loot::forge;
    let mut choices = Vec::new();
    let Some(g) = scene.held else {
        let text = text.unwrap_or_else(|| "Put the piece you want worked in your hand and let me see it. I can hone a blade or a breastplate, reforge what's on it, or work an element into a weapon.".into());
        choices.push(Answer::plain(Choice::Back));
        return page(npc, scene, text, choices);
    };
    if let Some((coins, mat, n)) = forge::hone_cost(g) {
        let label = format!("Hone to +{} ({}, {n} {})", g.honed + 1, crate::rpg::economy::price_short(coins), crate::rpg::economy::item_label(mat));
        choices.push(Answer { choice: Choice::Hone, label });
    }
    if let Some(cost) = forge::reforge_cost(g) {
        choices.push(Answer { choice: Choice::Reforge, label: format!("Reforge its properties ({})", crate::rpg::economy::price_short(cost)) });
    }
    if forge::can_imbue(g) {
        choices.push(Answer::plain(Choice::ImbueMenu));
    }
    choices.push(Answer::plain(Choice::Back));
    let text = text.unwrap_or_else(|| {
        let mut t = format!("{}, eh? ", g.display_name());
        t.push_str(if g.honed >= forge::MAX_HONE { "That's as keen as steel gets." } else { "Honing makes it hit harder or turn blows better." });
        if g.imbue.is_some() {
            t.push_str(" There's an element in it already; a new one would replace it.");
        }
        t
    });
    page(npc, scene, text, choices)
}

fn imbue_menu(npc: &Npc, scene: &Scene<'_>) -> DialogueView {
    use crate::rpg::loot::{Imbue, forge};
    let Some(g) = scene.held.filter(|g| forge::can_imbue(g)) else { return forge(npc, scene, None) };
    let cost = crate::rpg::economy::price_short(forge::imbue_cost(g));
    let mut choices: Vec<Answer> = Imbue::ALL
        .iter()
        .map(|i| {
            let (item, n) = i.catalyst();
            Answer { choice: Choice::Imbue(i.tag()), label: format!("{} ({cost}, {n} {})", i.name(), crate::rpg::economy::item_label(item)) }
        })
        .collect();
    choices.push(Answer { choice: Choice::Forge, label: "Never mind.".into() });
    let text = "Flame sets them alight, Frost slows, Venom poisons, Storm arcs to the next foe, Radiant burns the dead, Vampiric drinks for you. Bring the makings.".to_string();
    page(npc, scene, text, choices)
}

/// Hone, reforge or imbue, if the player has what it takes.
fn smith(npc: &Npc, scene: &Scene<'_>, choice: Choice) -> Reply {
    use crate::rpg::loot::{Imbue, forge};
    let Some(g) = scene.held else { return plain(Some(forge(npc, scene, None))) };
    let money = purse(scene);
    let short = |what: String| plain(Some(forge(npc, scene, Some(format!("You're short: that needs {what}.")))));
    let (effect, cost, needs) = match choice {
        Choice::Hone => {
            let Some((coins, mat, n)) = forge::hone_cost(g) else { return plain(Some(forge(npc, scene, None))) };
            (Effect::Hone, coins, Some((mat, n)))
        }
        Choice::Reforge => {
            let Some(coins) = forge::reforge_cost(g) else { return plain(Some(forge(npc, scene, None))) };
            (Effect::Reforge, coins, None)
        }
        Choice::Imbue(t) => {
            let Some(i) = Imbue::from_tag(t).filter(|_| forge::can_imbue(g)) else { return plain(Some(forge(npc, scene, None))) };
            (Effect::Imbue(i), forge::imbue_cost(g), Some(i.catalyst()))
        }
        _ => return plain(Some(forge(npc, scene, None))),
    };
    if money < cost {
        return short(crate::rpg::economy::price_words(cost));
    }
    if let Some((item, n)) = needs
        && (scene.have)(item) < n
    {
        return short(format!("{n} {}", crate::rpg::economy::item_label(item)));
    }
    let text = match effect {
        Effect::Hone => "*clang* *clang* *hiss*... There. Feel that edge.",
        Effect::Reforge => "Back into the fire with it... Let's see what the steel wants to be this time.",
        _ => "The forge roars, and the element sinks into the steel. Handle it with care.",
    };
    // The next page shows the piece as it comes out (a reforge's new roll isn't known here).
    let mut after = g.clone();
    match effect {
        Effect::Hone => {
            forge::hone(&mut after);
        }
        Effect::Imbue(i) => {
            forge::imbue(&mut after, i);
        }
        _ => {}
    }
    let scene = Scene { held: Some(&after), ..*scene };
    Reply { view: Some(forge(npc, &scene, Some(text.into()))), effect: Some(effect) }
}

/// "Need a hand?": today's offers not yet taken, and quests to hand in.
fn work(npc: &Npc, scene: &Scene<'_>) -> DialogueView {
    let offers = generate::offers(scene.plan, scene.index, npc, scene.day());
    let mut choices = turn_in_answers(npc, scene);
    for (i, q) in offers.iter().enumerate() {
        if !scene.quests.taken(q.id) {
            choices.push(Answer { choice: Choice::Offer(i as u8), label: format!("[New] {}", q.title) });
        }
    }
    let text = if choices.is_empty() {
        if offers.is_empty() {
            if npc.has(Trait::Gruff) { "Work? Not for the likes of you. Not today.".into() } else { "Nothing today, friend. Ask me again tomorrow.".into() }
        } else {
            "You've done all I asked today. Come back tomorrow.".into()
        }
    } else if npc.has(Trait::Gruff) {
        "Maybe. Depends if you're any use.".into()
    } else {
        "As it happens, yes. Have a look.".into()
    };
    choices.push(Answer::plain(Choice::Back));
    choices.truncate(MAX_ANSWERS);
    page(npc, scene, text, choices)
}

fn offer(npc: &Npc, scene: &Scene<'_>, i: usize) -> Option<DialogueView> {
    let q = generate::offers(scene.plan, scene.index, npc, scene.day()).into_iter().nth(i)?;
    if scene.quests.taken(q.id) {
        return Some(work(npc, scene));
    }
    let mut text = format!("{}\nReward: {}.", q.text, q.reward.describe());
    let mut choices = Vec::new();
    if scene.quests.full() {
        text.push_str(" (Your journal is full.)");
    } else {
        choices.push(Answer { choice: Choice::Accept(i as u8), label: "I'll do it.".into() });
    }
    choices.push(Answer { choice: Choice::Work, label: "Maybe later.".into() });
    Some(page(npc, scene, text, choices))
}

fn accept(npc: &Npc, scene: &Scene<'_>, i: usize) -> Reply {
    let Some(q) = generate::offers(scene.plan, scene.index, npc, scene.day()).into_iter().nth(i) else {
        return plain(Some(work(npc, scene)));
    };
    if scene.quests.taken(q.id) || scene.quests.full() {
        return plain(Some(work(npc, scene)));
    }
    let text = match q.objective {
        Objective::Deliver { .. } => "Here's the letter. Mind you don't lose it.".to_string(),
        _ if npc.has(Trait::Gruff) => "Get on with it, then.".into(),
        _ if npc.has(Trait::Nervous) => "Oh, thank you! Please be careful.".into(),
        _ => "Good. Come back to me when it's done.".into(),
    };
    let mut log = scene.quests.clone();
    log.accept(q.clone());
    let after = Scene { quests: &log, ..*scene };
    Reply { view: Some(view(npc, &after, format!("{text}\n(Press J to open your journal.)"))), effect: Some(Effect::Accept(q)) }
}

fn turn_in(npc: &Npc, scene: &Scene<'_>, i: usize, rng: &mut Rng) -> Reply {
    let Some(a) = scene.quests.active.get(i).filter(|a| a.quest.turned_in_to(npc.id)) else {
        return plain(Some(open(npc, scene)));
    };
    if !a.done(scene.have) {
        let text = format!("Not done yet, I see. {}.", a.status(scene.have));
        return plain(Some(view(npc, scene, text)));
    }
    let thanks = rng.pick(pools::thanks(npc.traits[0])).copied().unwrap_or("Thank you.");
    let text = match a.quest.objective {
        Objective::Deliver { .. } => format!("A letter? From {}! {thanks}", a.quest.giver_name),
        _ => thanks.to_string(),
    };
    let text = format!("{text}\nReward: {}.", a.quest.reward.describe());
    let mut log = scene.quests.clone();
    log.complete(i);
    let after = Scene { quests: &log, ..*scene };
    Reply { view: Some(view(npc, &after, text)), effect: Some(Effect::Complete(i)) }
}

/// The main story's step handed in to this NPC, if they're the one it waits on.
fn story_step<'s>(npc: &Npc, scene: &'s Scene<'_>) -> Option<(usize, &'s crate::rpg::quest::ActiveQuest)> {
    scene.quests.story().filter(|(_, a)| a.quest.turned_in_to(npc.id))
}

/// A page of what someone in the story has to say; the last ends with the player's answer.
fn story_page(npc: &Npc, scene: &Scene<'_>, p: usize) -> Reply {
    let Some((_, a)) = story_step(npc, scene) else { return plain(Some(open(npc, scene))) };
    if !a.done(scene.have) {
        let text = format!("You haven't got everything yet. {}.", a.status(scene.have));
        return plain(Some(view(npc, scene, text)));
    }
    let step = scene.story.and_then(|s| s.steps.get(a.quest.story? as usize));
    let pages: Vec<String> = step.map(|s| s.speech.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| vec!["...".into()]);
    let reply = step.map(|s| s.reply.clone()).filter(|r| !r.is_empty()).unwrap_or_else(|| "I will.".into());
    let p = p.min(pages.len() - 1);
    let mut text = pages[p].clone();
    let choices = if p + 1 >= pages.len() {
        if !a.quest.reward.describe().is_empty() {
            text.push_str(&format!("\nReward: {}.", a.quest.reward.describe()));
        }
        vec![Answer { choice: Choice::StoryDone, label: reply }]
    } else {
        const ON: [&str; 4] = ["Go on...", "And then?", "...", "Tell me more."];
        vec![Answer { choice: Choice::StoryPage(p as u8 + 1), label: ON[p % ON.len()].into() }]
    };
    plain(Some(page(npc, scene, text, choices)))
}

/// The player has heard it out: the step is handed in, and the talk ends (the next step is told).
fn story_done(npc: &Npc, scene: &Scene<'_>) -> Reply {
    match story_step(npc, scene) {
        Some((i, a)) if a.done(scene.have) => Reply { view: None, effect: Some(Effect::Complete(i)) },
        _ => plain(Some(open(npc, scene))),
    }
}

/// A rumour about a real place near the settlement.
fn rumour(npc: &Npc, scene: &Scene<'_>, rng: &mut Rng) -> String {
    let here = scene.settlement.center;
    let mut near: Vec<_> = scene.plan.pois.iter().filter(|p| dist(p.pos, here) < 700.0).collect();
    near.sort_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)));
    near.truncate(8);
    let interesting: Vec<_> = near
        .iter()
        .filter(|p| matches!(p.kind, PoiKind::BanditCamp | PoiKind::Ruin | PoiKind::MerchantCamp | PoiKind::Shrine | PoiKind::Inn | PoiKind::Watchtower | PoiKind::Dungeon))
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
        PoiKind::Dungeon => {
            let boss = crate::rpg::boss::Boss::of(scene.plan, p);
            let delve = crate::rpg::boss::Boss::delve_name(scene.plan, p.id);
            format!("There's a way down into {delve}, {d} blocks {dir} of here. They say {} waits at the bottom.", boss.name)
        }
        PoiKind::Inn => format!("The {} inn lies {d} blocks {dir}{on_road}. Best stew in {}.", placement::poi_inn_name(scene.plan, p.id), kingdom_name(scene)),
        _ => format!("Our soldiers keep a watchtower {d} blocks {dir} of here."),
    }
}

/// A bard's news is sung: a verse about a real place nearby.
fn ballad(scene: &Scene<'_>, rng: &mut Rng) -> String {
    let here = scene.settlement.center;
    let mut near: Vec<_> = scene
        .plan
        .pois
        .iter()
        .filter(|p| dist(p.pos, here) < 900.0 && matches!(p.kind, PoiKind::Dungeon | PoiKind::BanditCamp | PoiKind::Ruin | PoiKind::Shrine))
        .collect();
    near.sort_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)));
    near.truncate(4);
    let kingdom = kingdom_name(scene);
    let Some(p) = rng.pick(&near) else {
        return format!("*strums* Oh, {kingdom} is green and {} is fair,\nand nothing much happens, and nobody cares!\n...It needs work.", scene.settlement.name);
    };
    let dir = compass(here, p.pos);
    let verse = match p.kind {
        PoiKind::Dungeon => {
            let boss = crate::rpg::boss::Boss::of(scene.plan, p);
            let delve = crate::rpg::boss::Boss::delve_name(scene.plan, p.id);
            format!("Down in {delve}, where the cold torches burn,\n{} waits for the brave who never return.\nGo {dir}, bold stranger, if gold is your song,\nbut the stair down is short, and the way up is long.", boss.name)
        }
        PoiKind::BanditCamp => format!("Off to the {dir} where the tall grasses sway,\nthe bandits are camping and robbing all day.\nSo hide all your silver and sharpen your sword,\nfor the road is a thief, and the thief is a lord!"),
        PoiKind::Ruin => format!("There's stone in the {dir} that was once a great hall,\nnow moss on the floor and the wind in the wall.\nThey say something's buried where no one has been,\nthe last thing it guarded, the last thing it's seen."),
        _ => format!("Walk to the {dir} where the old shrine stands,\nlay down your burden and open your hands.\nThe pilgrims who kneel there come home with a glow,\nand the ones who don't kneel there... well, we don't know."),
    };
    format!("*clears throat and strums*\n{verse}")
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
    use crate::rpg::npc::{NpcId, npc, residents};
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
    fn choice_tags_roundtrip() {
        for c in [Choice::Talk, Choice::Back, Choice::Farewell, Choice::Offer(3), Choice::Accept(0), Choice::TurnIn(5), Choice::Stables, Choice::BuyMount(2), Choice::TrainMount, Choice::Forge, Choice::Imbue(5), Choice::ImbueMenu] {
            assert_eq!(Choice::from_tag(c.tag()), Some(c));
        }
        assert_eq!(Choice::from_tag(0x900), None);
    }

    #[test]
    fn conversations_read_well_and_roundtrip() {
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let log = QuestLog::default();
        let have = |_: &str| 0;
        for s in plan.settlements.iter().take(6) {
            let layout = index.layout(s.id).unwrap();
            let people = residents(&plan, layout).into_iter().map(|id| npc(&plan, layout, id).unwrap());
            // The first few, and every child and bard.
            for (i, n) in people.enumerate() {
                if i >= 8 && !matches!(n.profession, Profession::Child | Profession::Bard) {
                    continue;
                }
                let scene = Scene { plan: &plan, layout, settlement: s, day_time: 3000, player: "Steve", entity: 77, index: &index, quests: &log, have: &have, held: None, standing: crate::rpg::faction::Standing::Neutral, story: None };
                let first = open(&n, &scene);
                assert!(!first.text.is_empty() && !first.text.contains('{'), "{}", first.text);
                assert_eq!(first.choices.last().map(|a| a.choice), Some(Choice::Farewell));
                assert_eq!(DialogueView::from_bytes(&first.to_bytes()).unwrap(), first);
                for c in [Choice::Talk, Choice::Directions, Choice::Work] {
                    let page = answer(&n, &scene, c).view.unwrap();
                    assert!(!page.text.is_empty() && !page.text.contains('{'), "{c:?}: {}", page.text);
                }
                assert!(answer(&n, &scene, Choice::Farewell).view.is_none());
            }
        }
    }

    #[test]
    fn stables_sell_mounts_to_those_who_can_pay() {
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let log = QuestLog::default();
        let (s, layout, keeper) = plan
            .settlements
            .iter()
            .find_map(|s| {
                let layout = index.layout(s.id)?;
                let n = residents(&plan, layout).into_iter().map(|id| npc(&plan, layout, id).unwrap()).find(|n| n.profession == Profession::Stablemaster)?;
                Some((s, layout, n))
            })
            .expect("a stablemaster somewhere");
        let broke = |_: &str| 0;
        let rich = |id: &str| if id == "rpg:gold_coin" { 50 } else { 0 };
        let scene = Scene { plan: &plan, layout, settlement: s, day_time: 3000, player: "Steve", entity: 1, index: &index, quests: &log, have: &broke, held: None, standing: crate::rpg::faction::Standing::Neutral, story: None };
        assert!(open(&keeper, &scene).choices.iter().any(|a| a.choice == Choice::Stables));
        let page = answer(&keeper, &scene, Choice::Stables).view.unwrap();
        let buy = page.choices.iter().find_map(|a| match a.choice {
            Choice::BuyMount(i) => Some(i),
            _ => None,
        });
        let i = buy.expect("mounts for sale");
        assert_eq!(page.choices.iter().filter(|a| matches!(a.choice, Choice::BuyMount(_))).count(), 3, "donkey, horse and camel");
        assert_eq!(answer(&keeper, &scene, Choice::BuyMount(i)).effect, None, "no coin, no mount");
        let scene = Scene { have: &rich, ..scene };
        assert!(matches!(answer(&keeper, &scene, Choice::BuyMount(i)).effect, Some(Effect::BuyMount(_))));
        assert_eq!(answer(&keeper, &scene, Choice::TrainMount).effect, Some(Effect::TrainMount));
        // Nightmares aren't for sale, even if asked for by number.
        let nightmare = crate::rpg::mounts::Breed::ALL.iter().position(|b| *b == crate::rpg::mounts::Breed::Nightmare).unwrap() as u8;
        assert_eq!(answer(&keeper, &scene, Choice::BuyMount(nightmare)).effect, None);
    }

    #[test]
    fn smiths_hone_reforge_and_imbue_held_gear() {
        use crate::rpg::loot::{Gear, Imbue, Rarity, base};
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let log = QuestLog::default();
        let (s, layout, smith) = plan
            .settlements
            .iter()
            .find_map(|s| {
                let layout = index.layout(s.id)?;
                let n = residents(&plan, layout).into_iter().map(|id| npc(&plan, layout, id).unwrap()).find(|n| n.profession == Profession::Blacksmith)?;
                Some((s, layout, n))
            })
            .unwrap();
        let rich = |id: &str| match id {
            "rpg:gold_coin" => 99,
            "minecraft:iron_ingot" | "minecraft:blaze_powder" => 64,
            _ => 0,
        };
        let empty = Scene { plan: &plan, layout, settlement: s, day_time: 3000, player: "Steve", entity: 1, index: &index, quests: &log, have: &rich, held: None, standing: crate::rpg::faction::Standing::Neutral, story: None };
        assert!(open(&smith, &empty).choices.iter().any(|a| a.choice == Choice::Forge));
        let nothing = answer(&smith, &empty, Choice::Forge).view.unwrap();
        assert_eq!(nothing.choices.len(), 1, "nothing in hand: only Back");
        let sword = Gear::roll(base("minecraft:iron_sword").unwrap(), Rarity::Rare, 12, &mut Rng::new(1));
        let scene = Scene { held: Some(&sword), ..empty };
        let page = answer(&smith, &scene, Choice::Forge).view.unwrap();
        for c in [Choice::Hone, Choice::Reforge, Choice::ImbueMenu] {
            assert!(page.choices.iter().any(|a| a.choice == c), "{c:?}: {:?}", page.choices);
        }
        assert_eq!(answer(&smith, &scene, Choice::Hone).effect, Some(Effect::Hone));
        assert_eq!(answer(&smith, &scene, Choice::Imbue(Imbue::Flame.tag())).effect, Some(Effect::Imbue(Imbue::Flame)));
        // No glowstone: no Radiant.
        assert_eq!(answer(&smith, &scene, Choice::Imbue(Imbue::Radiant.tag())).effect, None);
        let menu = answer(&smith, &scene, Choice::ImbueMenu).view.unwrap();
        assert_eq!(menu.choices.len(), Imbue::ALL.len() + 1);
        // Armour can't take an element.
        let helm = Gear::plain(base("minecraft:iron_helmet").unwrap());
        let scene = Scene { held: Some(&helm), ..empty };
        let page = answer(&smith, &scene, Choice::Forge).view.unwrap();
        assert!(!page.choices.iter().any(|a| matches!(a.choice, Choice::ImbueMenu | Choice::Reforge)));
        assert!(page.choices.iter().any(|a| a.choice == Choice::Hone));
    }

    #[test]
    fn hostile_kingdoms_wont_deal() {
        use crate::rpg::faction::Standing;
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let log = QuestLog::default();
        let have = |_: &str| 0;
        let s = &plan.settlements[0];
        let layout = index.layout(s.id).unwrap();
        let smith = residents(&plan, layout).into_iter().map(|id| npc(&plan, layout, id).unwrap()).find(|n| n.profession.trades()).unwrap();
        let scene = Scene { plan: &plan, layout, settlement: s, day_time: 3000, player: "Steve", entity: 1, index: &index, quests: &log, have: &have, held: None, standing: Standing::Hostile, story: None };
        let first = open(&smith, &scene);
        assert!(first.text.contains("We know what you've done"), "{}", first.text);
        assert!(!first.choices.iter().any(|a| matches!(a.choice, Choice::Work | Choice::Trade | Choice::Forge | Choice::Stables)));
        assert!(first.choices.iter().any(|a| a.choice == Choice::Talk));
        let r = answer(&smith, &scene, Choice::Trade);
        assert!(r.effect.is_none() && r.view.unwrap().text.contains("not do business"));
        let friendly = Scene { standing: Standing::Exalted, ..scene };
        assert!(open(&smith, &friendly).choices.iter().any(|a| a.choice == Choice::Trade));
    }

    #[test]
    fn travellers_talk_and_trade() {
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let log = QuestLog::default();
        let have = |_: &str| 0;
        let road = &plan.roads[0];
        let s = plan.settlement(road.ends[1]).unwrap();
        let layout = index.layout(s.id).unwrap();
        for slot in 0..4 {
            let n = crate::rpg::npc::traveller(&plan, NpcId { settlement: crate::rpg::npc::TRAVELLER, plot: 0, slot }).unwrap();
            let scene = Scene { plan: &plan, layout, settlement: s, day_time: 3000, player: "Steve", entity: 1, index: &index, quests: &log, have: &have, held: None, standing: crate::rpg::faction::Standing::Neutral, story: None };
            let first = open(&n, &scene);
            assert!(!first.title.contains(&s.name), "{}", first.title);
            let work = answer(&n, &scene, Choice::Work).view.unwrap();
            assert!(!work.choices.iter().any(|a| matches!(a.choice, Choice::Offer(_))));
            assert_eq!(first.choices.iter().any(|a| a.choice == Choice::Trade), n.profession.trades());
        }
    }

    #[test]
    fn quests_are_offered_taken_and_handed_in() {
        let plan = plan(13, &mut FakeTerrain { seed: 13 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let s = &plan.settlements[0];
        let layout = index.layout(s.id).unwrap();
        let log = QuestLog::default();
        let have = |_: &str| 999;
        // Someone with work on some day.
        let (n, day_time) = residents(&plan, layout)
            .into_iter()
            .map(|id| npc(&plan, layout, id).unwrap())
            .find_map(|n| (0..5u64).map(|d| d * 24000 + 3000).find(|t| !generate::offers(&plan, &index, &n, t / 24000).is_empty()).map(|t| (n, t)))
            .unwrap();
        let scene = Scene { plan: &plan, layout, settlement: s, day_time, player: "Steve", entity: 1, index: &index, quests: &log, have: &have, held: None, standing: crate::rpg::faction::Standing::Neutral, story: None };
        let work = answer(&n, &scene, Choice::Work).view.unwrap();
        let first = work.choices.iter().find(|a| matches!(a.choice, Choice::Offer(_))).unwrap().choice;
        let Choice::Offer(i) = first else { unreachable!() };
        let page = answer(&n, &scene, first).view.unwrap();
        assert!(page.text.contains("Reward:"), "{}", page.text);
        let Reply { effect: Some(Effect::Accept(q)), .. } = answer(&n, &scene, Choice::Accept(i)) else { panic!("no accept") };
        let mut taken = log.clone();
        assert!(taken.accept(q.clone()));
        let scene = Scene { quests: &taken, ..scene };
        // Taken offers aren't offered again.
        let work = answer(&n, &scene, Choice::Work).view.unwrap();
        assert!(!work.choices.iter().any(|a| a.choice == Choice::Offer(i)));
        // Finish it (everything is carried; counters full) and hand it in where it goes.
        let mut done = taken.clone();
        done.active[0].progress = q.objective.goal();
        let scene = Scene { quests: &done, ..scene };
        let target = match &q.objective {
            Objective::Deliver { to, .. } => {
                let l = index.layout(to.settlement).unwrap();
                npc(&plan, l, *to).unwrap()
            }
            _ => n.clone(),
        };
        let greet = open(&target, &scene);
        assert!(greet.choices.iter().any(|a| a.choice == Choice::TurnIn(0)), "{:?}", greet.choices);
        let r = answer(&target, &scene, Choice::TurnIn(0));
        assert_eq!(r.effect, Some(Effect::Complete(0)));
        assert!(!r.view.unwrap().choices.iter().any(|a| matches!(a.choice, Choice::TurnIn(_))));
    }
}
