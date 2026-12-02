//! The data quests are drawn from: what each kind of person asks for, which creatures count as
//! what, and the words they say. Add to these tables to widen the variety; nothing else needs
//! to change.
use crate::rpg::npc::{Profession, Trait};
use crate::rpg::skills::Skill;
use crate::rpg::world::plan::PoiKind;

/// Creatures hunted together under one name.
pub struct MobGroup {
    pub label: &'static str,
    pub mobs: &'static [&'static str],
    /// Worth of one kill, in copper.
    pub value: u32,
    pub count: (u32, u32),
}

pub const UNDEAD: MobGroup = MobGroup {
    label: "undead",
    mobs: &["minecraft:zombie", "minecraft:skeleton", "minecraft:husk", "minecraft:stray", "minecraft:drowned", "minecraft:zombie_villager", "minecraft:bogged"],
    value: 6,
    count: (4, 10),
};
pub const SPIDERS: MobGroup = MobGroup { label: "spiders", mobs: &["minecraft:spider", "minecraft:cave_spider"], value: 6, count: (3, 8) };
pub const CREEPERS: MobGroup = MobGroup { label: "creepers", mobs: &["minecraft:creeper"], value: 10, count: (2, 5) };
pub const NIGHT_BEASTS: MobGroup = MobGroup {
    label: "night creatures",
    mobs: &["minecraft:zombie", "minecraft:skeleton", "minecraft:spider", "minecraft:creeper", "minecraft:husk", "minecraft:stray", "minecraft:witch", "minecraft:enderman"],
    value: 6,
    count: (5, 12),
};
pub const WOLVES: MobGroup = MobGroup { label: "wolves", mobs: &["minecraft:wolf"], value: 8, count: (2, 4) };
pub const SLIMES: MobGroup = MobGroup { label: "slimes", mobs: &["minecraft:slime"], value: 5, count: (3, 8) };
pub const WITCHES: MobGroup = MobGroup { label: "witches", mobs: &["minecraft:witch"], value: 25, count: (1, 2) };
pub const BANDITS: MobGroup = MobGroup { label: "bandits", mobs: &["minecraft:pillager", "minecraft:vindicator"], value: 18, count: (2, 3) };

/// One kind of errand, and how often it comes up.
pub enum Template {
    /// Bring some of one of these items.
    Gather(&'static [&'static str]),
    Hunt(&'static MobGroup),
    /// Drive the bandits from a nearby camp.
    Clear,
    /// Slay the boss at the bottom of a nearby delve.
    Slay,
    /// Carry a letter to someone in another settlement.
    Deliver,
    /// Go and see one of these places.
    Explore(&'static [PoiKind]),
    Practice(&'static [Skill]),
}

/// What a profession asks for, with weights.
pub fn templates(p: Profession) -> &'static [(Template, f64)] {
    use Template::*;
    match p {
        Profession::Farmer => &[
            (Gather(&["minecraft:wheat", "minecraft:carrot", "minecraft:potato", "minecraft:beetroot", "minecraft:pumpkin", "minecraft:sugar_cane", "minecraft:bone"]), 4.0),
            (Hunt(&NIGHT_BEASTS), 1.5),
            (Hunt(&WOLVES), 0.5),
            (Practice(&[Skill::Farming]), 1.0),
            (Deliver, 1.0),
        ],
        Profession::Blacksmith => &[
            (Gather(&["minecraft:iron_ingot", "minecraft:coal", "minecraft:copper_ingot", "minecraft:gold_ingot", "minecraft:raw_iron", "minecraft:charcoal", "minecraft:flint"]), 4.0),
            (Practice(&[Skill::Mining, Skill::Smithing]), 1.5),
            (Hunt(&CREEPERS), 0.5),
            (Deliver, 1.0),
        ],
        Profession::Innkeeper => &[
            (Gather(&["minecraft:cooked_beef", "minecraft:cooked_porkchop", "minecraft:bread", "minecraft:sweet_berries", "minecraft:cod", "minecraft:salmon", "minecraft:honey_bottle", "minecraft:egg", "minecraft:milk_bucket", "minecraft:apple"]), 4.0),
            (Deliver, 2.0),
            (Practice(&[Skill::Fishing]), 0.7),
            (Hunt(&SPIDERS), 0.5),
        ],
        Profession::Priest => &[
            (Gather(&["minecraft:candle", "minecraft:book", "minecraft:paper", "minecraft:glowstone_dust", "minecraft:honey_bottle"]), 2.0),
            (Hunt(&UNDEAD), 3.0),
            (Hunt(&WITCHES), 0.7),
            (Slay, 0.8),
            (Explore(&[PoiKind::Shrine, PoiKind::Ruin]), 1.5),
            (Deliver, 1.0),
        ],
        Profession::Merchant | Profession::Stallkeeper => &[
            (Gather(&["minecraft:leather", "minecraft:white_wool", "minecraft:emerald", "minecraft:feather", "minecraft:string", "minecraft:rabbit_hide", "minecraft:sugar_cane", "minecraft:melon_slice"]), 3.0),
            (Deliver, 2.5),
            (Clear, 1.0),
            (Explore(&[PoiKind::MerchantCamp, PoiKind::Inn]), 1.0),
        ],
        Profession::Guard => &[
            (Hunt(&NIGHT_BEASTS), 2.0),
            (Hunt(&UNDEAD), 1.5),
            (Hunt(&SPIDERS), 1.0),
            (Hunt(&CREEPERS), 1.0),
            (Clear, 2.5),
            (Slay, 1.2),
            (Explore(&[PoiKind::Watchtower, PoiKind::BanditCamp]), 1.0),
            (Practice(&[Skill::Swords, Skill::Archery, Skill::Defense]), 1.0),
        ],
        Profession::Scholar => &[
            (Gather(&["minecraft:book", "minecraft:paper", "minecraft:feather", "minecraft:ink_sac", "minecraft:amethyst_shard", "minecraft:lapis_lazuli", "minecraft:glowstone_dust"]), 2.5),
            (Explore(&[PoiKind::Ruin, PoiKind::Shrine, PoiKind::Waystone, PoiKind::Dungeon]), 2.5),
            (Practice(&[Skill::Magic, Skill::Alchemy]), 1.5),
            (Hunt(&SLIMES), 0.5),
            (Deliver, 1.0),
        ],
        Profession::Lord => &[
            (Clear, 3.0),
            (Slay, 2.0),
            (Hunt(&WITCHES), 1.0),
            (Deliver, 2.0),
            (Explore(&[PoiKind::Watchtower, PoiKind::Ruin]), 1.0),
        ],
        // Children don't hand out errands.
        Profession::Child => &[],
        Profession::Stablemaster => &[
            (Gather(&["minecraft:wheat", "minecraft:hay_block", "minecraft:apple", "minecraft:carrot", "minecraft:golden_carrot", "minecraft:leather"]), 3.0),
            (Hunt(&WOLVES), 1.0),
            (Deliver, 1.5),
            (Practice(&[Skill::Taming]), 1.0),
        ],
        Profession::Bard => &[
            (Explore(&[PoiKind::Ruin, PoiKind::Dungeon, PoiKind::Shrine, PoiKind::Watchtower]), 3.0),
            (Gather(&["minecraft:string", "minecraft:feather", "minecraft:honey_bottle", "minecraft:paper"]), 1.5),
            (Deliver, 1.5),
            (Slay, 0.6),
        ],
        Profession::Townsfolk => &[
            (Gather(&["minecraft:oak_log", "minecraft:cobblestone", "minecraft:white_wool", "minecraft:cod", "minecraft:torch", "minecraft:apple", "minecraft:clay_ball", "minecraft:glass", "minecraft:stick"]), 3.0),
            (Deliver, 2.5),
            (Hunt(&SPIDERS), 0.7),
            (Hunt(&NIGHT_BEASTS), 0.7),
            (Explore(&[PoiKind::Shrine, PoiKind::Inn, PoiKind::Waystone]), 1.0),
            (Practice(&[Skill::Woodcutting, Skill::Excavation, Skill::Fishing]), 0.8),
        ],
    }
}

/// How many of an item to ask for, by its worth.
pub fn gather_count(value: u32) -> (u32, u32) {
    match value {
        0..=1 => (12, 32),
        2..=3 => (6, 16),
        4..=9 => (3, 8),
        10..=29 => (2, 4),
        _ => (1, 2),
    }
}

/// Opening words of an ask, by the giver's first trait.
pub fn ask_opener(t: Trait) -> &'static [&'static str] {
    match t {
        Trait::Cheerful => &["Oh, would you? Wonderful!", "You're a godsend, truly!", "Ha! Just the person I needed."],
        Trait::Gruff => &["Fine. You'll do.", "Don't make me regret this.", "Listen, and don't waste my time."],
        Trait::Greedy => &["There's coin in it for you. Some, anyway.", "I'll make it worth your while. Mostly.", "Business, then."],
        Trait::Pious => &["The light sent you, I'm sure of it.", "May this be a blessing to us both.", "A kindness asked in faith."],
        Trait::Nervous => &["I... I hate to ask, but...", "Please, I don't know who else to turn to.", "If it's not too much trouble..."],
        Trait::Boastful => &["I'd do it myself, of course, but I'm far too busy.", "A task worthy of my attention. Well, of yours.", "Only the best for me, and you'll have to do."],
        Trait::Kind => &["If you can spare the time, I'd be grateful.", "Only if it's no trouble, friend.", "I'd be in your debt."],
        Trait::Curious => &["Say, would you help with something?", "I've been wondering who could help, and here you are.", "Here's a puzzle for you."],
    }
}

/// The reason behind an ask, by objective and profession. `{n}`, `{thing}`, `{place}`,
/// `{dir}`, `{dist}`, `{who}`, `{where}`, `{skill}` are filled in.
pub fn ask_body(t: &Template, p: Profession) -> &'static [&'static str] {
    match (t, p) {
        (Template::Gather(_), Profession::Farmer) => &["I need {n} {thing} before the market. The harvest's been thin.", "Bring me {n} {thing} and I'll see you right."],
        (Template::Gather(_), Profession::Blacksmith) => &["My forge is starving. Bring me {n} {thing}.", "I've an order to fill and I'm short {n} {thing}."],
        (Template::Gather(_), Profession::Innkeeper) => &["The kitchen's run dry. I need {n} {thing}, quick as you can.", "Guests are coming and I'm out of {thing}. {n} should do it."],
        (Template::Gather(_), Profession::Priest) => &["The temple needs {n} {thing} for the coming rites.", "Bring {n} {thing} for the faithful, and be blessed."],
        (Template::Gather(_), Profession::Scholar) => &["My studies need {n} {thing}. Don't ask why.", "I'm writing a treatise, and I need {n} {thing}."],
        (Template::Gather(_), _) => &["Could you find me {n} {thing}?", "I need {n} {thing}. Can't get them myself these days."],
        (Template::Hunt(_), Profession::Guard) => &["Too many {thing} on the roads at night. Put down {n} of them.", "My orders say thin out the {thing}. {n} should do."],
        (Template::Hunt(_), Profession::Priest) => &["The {thing} defile the land. Lay {n} of them to rest.", "Send {n} of the {thing} back to the dark."],
        (Template::Hunt(_), Profession::Farmer) => &["{thing} keep trampling the fields. Deal with {n} of them.", "I lose sleep over the {thing}. {n} fewer would help."],
        (Template::Hunt(_), _) => &["The {thing} are getting bold. Kill {n} of them.", "Something must be done about the {thing}. {n} would be a start."],
        (Template::Clear, _) => &["Bandits have made camp {dist} blocks {dir} of here. Drive them out: {n} of them should do it.", "Our trade suffers. There's a bandit camp {dist} blocks {dir}. Deal with {n} of the brutes."],
        (Template::Slay, Profession::Priest) => &["{who} defiles {place}, {dist} blocks {dir} of here. Send it back to the dark.", "Evil festers below {place}. Its master, {who}, must fall."],
        (Template::Slay, Profession::Lord) => &["{who} lairs beneath {place}, {dist} blocks {dir}. The realm will reward the one who ends it.", "I want {who} dead. You'll find it at the bottom of {place}, to the {dir}."],
        (Template::Slay, _) => &["Folk who go into {place} don't come out. Something called {who} waits at the bottom. {dist} blocks {dir}.", "There's a delve {dist} blocks {dir}: {place}. Kill {who} and you'll be a hero."],
        (Template::Deliver, Profession::Innkeeper) => &["Take this letter to {who} in {where}. Fellow innkeeper, owes me a favour.", "Carry this to {who} in {where}, would you? It's about a debt."],
        (Template::Deliver, Profession::Lord) => &["This letter must reach {who} in {where}. Tell no one what it says.", "Carry my seal to {who} in {where}. The realm depends on it."],
        (Template::Deliver, _) => &["Would you take this letter to {who} in {where}? It's {dist} blocks {dir}.", "I've written to {who} in {where}. Could you carry it? Head {dir}."],
        (Template::Explore(_), Profession::Scholar) => &["I've read of {place}, {dist} blocks {dir} of here. Go and see it, and tell me what you find.", "My maps mark {place} to the {dir}. Is it still standing?"],
        (Template::Explore(_), _) => &["Would you look in on {place}? It's {dist} blocks {dir}.", "I've heard strange things about {place}, {dist} blocks {dir}. Go and see."],
        (Template::Practice(_), _) => &["You've the look of someone who could learn {skill}. Go and practise.", "Get some {skill} practice in, then come back and show me."],
    }
}

/// What the giver says when it's done.
pub fn thanks(t: Trait) -> &'static [&'static str] {
    match t {
        Trait::Cheerful => &["Marvellous! You've made my day!", "Wonderful, wonderful! Thank you!"],
        Trait::Gruff => &["Hmph. Good enough. Here.", "Took you long enough. Take it."],
        Trait::Greedy => &["Here's your share. Don't spend it all at once.", "A fair price. More or less."],
        Trait::Pious => &["Bless you, traveller. Take this, with thanks.", "The light remembers good deeds."],
        Trait::Nervous => &["Oh, thank you, thank you! I can breathe again.", "You did it! I was so worried."],
        Trait::Boastful => &["As I'd have done myself. Here's your reward.", "Not bad! Nearly as good as me."],
        Trait::Kind => &["You're a good soul. Please, take this.", "I won't forget this, friend."],
        Trait::Curious => &["Remarkable! Tell me everything. But first, your reward.", "Fascinating. Here, for your trouble."],
    }
}
