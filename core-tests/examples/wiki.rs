//! Generates the mod's wiki from its own data, so it never drifts from the game:
//! `docs/wiki/*.md` (readable on GitHub) and `docs/wiki/html/*.html` (open `index.html` in a
//! browser).
//!
//!     cargo run --release --manifest-path core-tests/Cargo.toml --example wiki
//!
//! Prose lives here; numbers and lists come from the core. Re-run after changing either.
use rpg_core_tests::rpg::abilities::Ability;
use rpg_core_tests::rpg::boss;
use rpg_core_tests::rpg::config::DEFAULT_TEXT;
use rpg_core_tests::rpg::economy::{self, ITEMS, shop};
use rpg_core_tests::rpg::loot::{AffixKind, BASES, Class, Rarity};
use rpg_core_tests::rpg::magic::{School, Spell, book, tier_numeral};
use rpg_core_tests::rpg::npc::{Profession, Trait};
use rpg_core_tests::rpg::quest::pools::{self, Template};
use rpg_core_tests::rpg::skills::{Rank, Skill, curve, perks, sources};
use rpg_core_tests::rpg::trial::Blessing;
use rpg_core_tests::rpg::world::build::dungeon::Theme;
use rpg_core_tests::rpg::world::plan::{PoiKind, SettlementKind};
use std::fmt::Write as _;
use std::path::Path;

const GENERATED: &str = "> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.\n\n";

struct Page {
    file: &'static str,
    title: &'static str,
    body: String,
}

fn main() {
    let pages = vec![
        Page { file: "index", title: "Horizon RPG", body: index() },
        Page { file: "getting-started", title: "Getting Started", body: getting_started() },
        Page { file: "skills", title: "Skills", body: skills() },
        Page { file: "abilities", title: "Abilities", body: abilities() },
        Page { file: "magic", title: "Magic", body: magic() },
        Page { file: "gear", title: "Gear and Loot", body: gear() },
        Page { file: "items", title: "Items and Crafting", body: items() },
        Page { file: "economy", title: "Coins and Trading", body: economy_page() },
        Page { file: "story", title: "The Main Story", body: story() },
        Page { file: "quests", title: "Quests", body: quests() },
        Page { file: "world", title: "The Realm", body: world() },
        Page { file: "adventure", title: "Delves, Bosses and Trials", body: adventure() },
        Page { file: "npcs", title: "People", body: npcs() },
        Page { file: "mounts", title: "Mounts", body: mounts() },
        Page { file: "artifacts", title: "Artifacts", body: artifacts() },
        Page { file: "factions", title: "Factions and Reputation", body: factions() },
        Page { file: "commands", title: "Commands and Settings", body: commands() },
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/wiki");
    let html = root.join("html");
    std::fs::create_dir_all(&html).expect("wiki folder");
    for p in &pages {
        let md = format!("# {}\n\n{GENERATED}{}", p.title, p.body);
        std::fs::write(root.join(format!("{}.md", p.file)), &md).expect("write md");
        std::fs::write(html.join(format!("{}.html", p.file)), to_html(&pages, p, &md)).expect("write html");
    }
    std::fs::write(html.join("style.css"), STYLE).expect("write css");
    println!("wrote {} pages to {}", pages.len(), root.display());
}

fn pct(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn index() -> String {
    let mut s = String::new();
    s.push_str("Horizon RPG turns Minecraft (Horizon, 26.3) into a multiplayer role-playing game: skills that grow as you play, abilities and spells on an ability bar, a procedurally generated realm of kingdoms, towns and roads full of people with jobs and routines, quests, trade, dungeons with bosses, and gear with random properties.\n\n");
    s.push_str("## Pages\n\n");
    for (file, title, what) in [
        ("getting-started", "Getting Started", "your first hour, the keys, the screens"),
        ("skills", "Skills", "the 15 skills, how they earn XP, and their passive bonuses"),
        ("abilities", "Abilities", "skill abilities on the ability bar"),
        ("magic", "Magic", "schools, spells, mana and tomes"),
        ("gear", "Gear and Loot", "rarities, affixes and where gear drops"),
        ("items", "Items and Crafting", "the mod's items and recipes"),
        ("economy", "Coins and Trading", "coins, prices and shops"),
        ("story", "The Main Story", "The Hollow Crown: a long tale told across the whole realm"),
        ("quests", "Quests", "who asks for what, and rewards"),
        ("world", "The Realm", "kingdoms, settlements, roads, places, the map"),
        ("adventure", "Delves, Bosses and Trials", "dungeons, bosses and shrine trials"),
        ("npcs", "People", "residents, travellers, professions and traits"),
        ("mounts", "Mounts", "riding whistles, breeds, training and where to get a steed"),
        ("artifacts", "Artifacts", "one-of-a-kind items with powers of their own"),
        ("factions", "Factions and Reputation", "how each kingdom regards you, and what that changes"),
        ("commands", "Commands and Settings", "chat commands and the server settings file"),
    ] {
        let _ = writeln!(s, "- [{title}]({file}.md): {what}");
    }
    s
}

fn story() -> String {
    use rpg_core_tests::rpg::story::{Saga, Tier};
    use rpg_core_tests::rpg::world::index::PlanIndex;
    use rpg_core_tests::rpg::world::planner::{PlanConfig, plan};
    use rpg_core_tests::rpg::world::terrain::FakeTerrain;
    let mut s = String::new();
    s.push_str("**The Hollow Crown** is the mod's main story: a long chain of quests that takes you across the whole realm and ends at a fortress built for it. It starts by itself a few seconds after you first enter a world. Every world tells it with its own places and people (its kingdoms, capitals, delves, ruins and residents, by name), so no two tellings are the same; the shape of the tale is fixed.\n\n");
    s.push_str("Long ago one emperor ruled the land. Afraid of death, he poured his soul into a crown of black iron and became the Hollow King, and his dead marched for him. The founders of the kingdoms broke the crown, one shard to each, and sealed him in his citadel. Now ash falls from a clear sky, the dead walk again, and a Herald hunts the shards to remake the crown.\n\n");
    s.push_str("## How it goes\n\n");
    s.push_str("- **Prologue: Ashes on the Wind.** Someone in the starter village sends you to a ruin where the dead walk. What you find there sends you to your kingdom's capital, and its loremaster tells the old story.\n");
    s.push_str("- **A chapter for each kingdom, your own first.** Each keeper (a steward, a loremaster or a priest) makes you earn the secret, as the kingdom's temper decides: break a bandit chief's camp (militant), win a shrine's trial (pious), pay a tribute (mercantile), stop the Ash-Scribe at a ruin (scholarly), or end the Blightbringer at a farm (agrarian). Sometimes the secret is kept in a town, and you carry a sealed letter there. Then go down into the delve where the founder hid the shard: once its lord falls, the shard's warden rises. Bring the shard back, hear a piece of the old story, and go on to the next capital. The Herald's hunters wait on some roads.\n");
    s.push_str("- **Interlude: The Herald.** Halfway, the Herald is seen at a lonely place. You won't finish them there.\n");
    s.push_str("- **The Hollow Crown.** With every shard, cross the wilds to the Hollow Citadel, force its gate, face the Herald in the courtyard and the Hollow King on his throne.\n");
    s.push_str("- **Epilogue: The Ash Settles.** Go home.\n\n");
    s.push_str("## Playing it\n\n");
    s.push_str("- The current step is always first in your journal (`J`), in violet, pinned to the tracker, and marked on the map. It doesn't count against your six errands and can't be abandoned.\n");
    s.push_str("- The person a step sends you to **glows** while you seek them. People go about their day, so they may not be at home: `/rpg story` says where they are just now.\n");
    s.push_str("- People in the story speak in pages (\"Go on...\"); your answer on the last page hands the step in. Fights and journeys end by themselves.\n");
    s.push_str("- The story's foes rise when you come near, with a boss bar and the delve bosses' moves; they grow with the party. Everyone nearby who is on the same step shares in a victory. A foe left alone for a minute goes back into the dark and rises again when you return.\n");
    s.push_str("- A shard's warden waits under the delve's lord: if the delve has been cleared recently, the warden rises at once; if its lord is back, beat the lord first.\n");
    s.push_str("- Rewards grow as you go: coins, experience and skill XP every step, rare gear for each keeper's trust, epic gear and a **Crown Shard** keepsake from every vault, and legendary gear from the Hollow King. Finishing raises your standing with every kingdom.\n\n");
    s.push_str("## The Hollow Citadel\n\nA blackstone fortress alone in the wilds, as far from any town as the realm allows and well away from the roads: a curtain wall with four towers and a gatehouse, an ashen courtyard, and the keep, one great throne hall under a spire crowned with soul fire that is seen from far off. Its towers hold bastion loot; there is a hoard behind the throne. Worlds planned before the main story have no citadel: their tale ends in the delve farthest from your capital instead.\n\n");
    // A sample telling, from a test world.
    let seed = 11u64;
    let p = plan(seed, &mut FakeTerrain { seed }, &PlanConfig::default());
    let index = PlanIndex::build(&p);
    if let Some(saga) = Saga::of(&p, &index) {
        let foes = saga.steps.iter().filter(|x| x.foe.is_some()).count();
        let _ = writeln!(s, "## A sample telling\n\nOne test world's story has {} steps in {} chapters, with {} fights ({} of them great foes):\n", saga.steps.len(), saga.chapters.len(), foes, saga.steps.iter().filter_map(|x| x.foe.as_ref()).filter(|f| f.tier != Tier::Champion).count());
        s.push_str("| # | Chapter | Step | Objective |\n|---|---|---|---|\n");
        for (i, step) in saga.steps.iter().enumerate() {
            let _ = writeln!(s, "| {} | {} | {} | {} |", i + 1, saga.chapters[step.chapter as usize].heading(), step.title, step.objective.describe());
        }
    }
    s
}

fn getting_started() -> String {
    let mut s = String::new();
    s.push_str("## Start in a new world\n\nThe realm is planned when a world is created: kingdoms, their capitals, towns, villages and hamlets, the roads between them and the places along the roads. Existing worlds don't get it. You spawn near a starter village.\n\n");
    s.push_str("## Keys\n\n| Key | Does |\n|---|---|\n| `Z` `X` `C` `V` `R` | Use the ability bar's five slots |\n| `G` | Next ability bar page (three pages of five) |\n| `K` | Character sheet: skills, levels and passives |\n| `O` | Ability bar: put abilities and spells in slots, on any page |\n| `U` | Spellbook |\n| `J` or `M` | Map & Journal |\n| `H` | Call the artifacts you bear back to you |\n| Right-click a person | Talk: news, directions, work (quests), trade |\n| Right-click a shrine's altar | Start a shrine trial |\n\nAll keys can be changed in Options > Controls > Horizon RPG. The ability bar beside the hotbar shows each slot's key.\n\n");
    s.push_str("## A first hour\n\n1. Mine, chop, fight and farm: every skill levels as you do it (see [Skills](skills.md)). Level-ups unlock passives and abilities.\n2. You start with Leap and the Firebolt spell on your bar. Press `O` to arrange the bar; `G` flips between its three pages.\n3. Walk into the village and right-click people. Ask \"Need a hand with anything?\" for quests; accepted quests appear in the journal (`J`) and on the map with a marker.\n4. Traders (blacksmiths, innkeepers, merchants, stallkeepers) buy and sell for coins.\n5. Open the map (`M`) to see where you've been, the roads, towns and the kingdom you're in. Capitals are always marked.\n6. Spell tomes drop from monsters (witches and evokers most); read one to learn its spell.\n7. When you're ready, find a delve (`/rpg realm delve`) and face its boss.\n\n");
    s.push_str("## Screens\n\nThe mod's screens share tabs down their left side: Character, Ability Bar, Spellbook, and Map & Journal.\n");
    s
}

fn skills() -> String {
    let mut s = String::from("Skills level from 0 to 100 by doing things. Each level-up is announced; ranks change every few levels:\n\n");
    let mut ranks = Vec::new();
    let mut last = String::new();
    for lvl in 0..=100 {
        let r = Rank::of(lvl).name().to_string();
        if r != last {
            ranks.push(format!("{r} ({lvl})"));
            last = r;
        }
    }
    let _ = writeln!(s, "{}\n", ranks.join(", "));
    s.push_str("Placed blocks give no XP (the mod remembers what players placed).\n\n");
    let _ = writeln!(
        s,
        "Levels slow down as you climb: {} XP for the first level, {} for level 10 to 11, {} for 50 to 51. \
         In total: {} XP to reach 10, {} to 25, {} to 50, {} to 100.\n",
        curve::xp_to_next(0),
        curve::xp_to_next(10),
        curve::xp_to_next(50),
        curve::total_xp_for(10),
        curve::total_xp_for(25),
        curve::total_xp_for(50),
        curve::total_xp_for(100)
    );
    let _ = writeln!(
        s,
        "Combat XP is the damage dealt times the target's worth: a zombie (20 health) is worth about {} XP, \
         a vindicator about {}, a delve boss's every point {}x. Animals are worth little, players nothing.\n",
        sources::combat_xp(20.0, sources::target_multiplier("minecraft:zombie", true)),
        sources::combat_xp(24.0, sources::target_multiplier("minecraft:vindicator", true)),
        sources::target_multiplier("rpg:boss", true)
    );
    for skill in Skill::ALL {
        let _ = writeln!(s, "## {}\n\n{} *({})*\n", skill.name(), skill.description(), skill.category().name());
        let lines25 = perks::describe(skill, 25);
        if !lines25.is_empty() {
            s.push_str("| Passive | Level 25 | Level 50 | Level 100 |\n|---|---|---|---|\n");
            let (l50, l100) = (perks::describe(skill, 50), perks::describe(skill, 100));
            for (i, p) in lines25.iter().enumerate() {
                let _ = writeln!(s, "| {} | {} | {} | {} |", p.name, p.value, l50.get(i).map_or("", |x| x.value.as_str()), l100.get(i).map_or("", |x| x.value.as_str()));
            }
            s.push('\n');
        }
        let mut blocks: Vec<String> = Vec::new();
        if skill == Skill::Woodcutting {
            blocks.push("every natural log and wood block (8)".into());
        }
        blocks.extend(sources::EXACT.iter().filter(|(_, b)| b.skill == skill).map(|(id, b)| format!("{} ({})", id.replace('_', " "), b.xp)));
        if !blocks.is_empty() {
            let _ = writeln!(s, "XP from: {}.\n", blocks.join(", "));
        }
        let abilities: Vec<String> = Ability::of_skill(skill).map(|a| format!("[{}](abilities.md) at {}", a.name(), a.unlock_level())).collect();
        if !abilities.is_empty() {
            let _ = writeln!(s, "Abilities: {}.\n", abilities.join(", "));
        }
    }
    s
}

fn abilities() -> String {
    let mut s = String::from("Abilities unlock as skills level, and go on the ability bar (five slots a page, three pages; arrange it with `O`, flip pages with `G`). Newly unlocked abilities fill an empty slot if there is one. Each has a cooldown, shorter at higher skill levels.\n\n| Ability | Skill | Unlocks at | Cooldown (at unlock / 100) | What it does |\n|---|---|---|---|---|\n");
    for a in Ability::ALL {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {}s / {}s | {} |",
            a.name(),
            a.skill().name(),
            a.unlock_level(),
            a.cooldown_ticks(a.unlock_level()) / 20,
            a.cooldown_ticks(100) / 20,
            a.description()
        );
    }
    s
}

fn magic() -> String {
    let mut s = String::from("Spells cost mana (the blue bar above your hunger) and go on the ability bar like abilities. Mana grows and regenerates faster with the Magic skill and with gear (see [Gear](gear.md)). Spell power grows with tier, Magic level, and a held wand or staff.\n\n## Learning spells\n\nRead a **spell tome** (right-click it) to learn its spell, or raise a known spell's tier. Tomes drop from monsters players kill:\n\n| Creature | Tome chance |\n|---|---|\n");
    for (kinds, example) in [("Witch, evoker, illusioner", "minecraft:witch"), ("Wither skeleton, blaze, enderman", "minecraft:blaze"), ("Common hostiles (zombie, skeleton, spider, creeper, pillager...)", "minecraft:zombie")] {
        let _ = writeln!(s, "| {kinds} | {} |", pct(book::tome_drop_chance(example)));
    }
    s.push_str("\nBosses, scholars' and priests' quests, and shrine trials can also give tomes.\n\n");
    for school in School::ALL {
        let _ = writeln!(s, "## {}\n\n| Spell | Mana (I / V) | Cooldown | What it does |\n|---|---|---|---|", school.name());
        for sp in Spell::ALL.iter().filter(|sp| sp.school() == school) {
            let _ = writeln!(s, "| {} | {:.0} / {:.0} | {}s | {} |", sp.name(), sp.mana_cost(1), sp.mana_cost(5), sp.cooldown_ticks() / 20, sp.description());
        }
        s.push('\n');
    }
    let _ = writeln!(s, "Tiers run {} to {}.", tier_numeral(1), tier_numeral(5));
    s
}

fn gear() -> String {
    let mut s = String::from("Gear drops from monsters (rarely), bosses (always rare or better), shrine trials and some quests. Each piece has a **rarity**, an **item level** (higher further from the world's centre) and **affixes** that add stats. Its name comes from its affixes (\"Keen Iron Sword of the Bear\"); legendaries also get a title.\n\n## Rarities\n\n| Rarity | Affixes |\n|---|---|\n");
    for r in Rarity::ALL {
        let _ = writeln!(s, "| {} | {} |", r.name(), r.affixes());
    }
    s.push_str("\n## Affixes\n\nValues roll within about ±20% of these (rarer gear rolls higher).\n\n| Affix | Item level 10 | Item level 30 | Item level 50 |\n|---|---|---|---|\n");
    for a in AffixKind::ALL {
        let _ = writeln!(s, "| {} | {} | {} | {} |", label(a), a.describe(a.magnitude(10)), a.describe(a.magnitude(30)), a.describe(a.magnitude(50)));
    }
    s.push_str("\nSpell power, mana, mana regeneration and skill XP are the mod's own stats: they count while the piece is worn (armour) or held (weapons, wands and staves).\n\n## Bases\n\n| Item | Kind | Slot | Base stats | From item level |\n|---|---|---|---|---|\n");
    for b in BASES {
        let kind = match b.class {
            Class::Melee => "melee weapon",
            Class::Ranged => "ranged weapon",
            Class::Focus => "spell focus",
            Class::Armor => "armour",
        };
        let stats = match b.class {
            Class::Melee | Class::Focus => format!("+{} damage, {} speed", b.power, b.speed),
            Class::Armor if b.speed > 0.0 => format!("{} armour, {} toughness", b.power, b.speed),
            Class::Armor => format!("{} armour", b.power),
            Class::Ranged => "as vanilla".into(),
        };
        let _ = writeln!(s, "| {} | {kind} | {:?} | {stats} | {} |", b.name, b.slot, b.level);
    }
    s.push_str(&forge_section());
    s
}

fn forge_section() -> String {
    use rpg_core_tests::rpg::loot::forge::{self, HONE_AFFIX, HONE_BASE, Imbue, MAX_HONE};
    use rpg_core_tests::rpg::loot::{Gear, base};
    let mut s = String::from("\n## The forge\n\nAsk any **blacksmith** \"Could you work my gear?\" with the piece in your hand: rolled gear, or a plain vanilla weapon or armour piece from the table above. They keep its enchantments and wear.\n\n");
    let _ = writeln!(s, "- **Hone** (up to +{MAX_HONE}): each step adds {:.0}% to its base damage or armour and {:.0}% to its affixes, and a \"+N\" to its name. It costs coin and the stuff it's made of (iron ingots for iron, diamonds for diamond, leather, string for bows...), more each step.", HONE_BASE * 100.0, HONE_AFFIX * 100.0);
    s.push_str("- **Reforge**: new affixes, rolled again for its rarity and level (honing and element stay). Not for Common pieces.\n- **Imbue** (weapons, bows too): work an element into it. A new one replaces the old.\n\n| Element | On every hit | Catalyst |\n|---|---|---|\n");
    for i in Imbue::ALL {
        let (item, n) = i.catalyst();
        let _ = writeln!(s, "| {} | {} | {n} {} |", i.name(), i.describe(), economy::item_label(item));
    }
    let sword = Gear::plain(base("minecraft:iron_sword").unwrap());
    let mut g = sword.clone();
    let mut steps = Vec::new();
    while let Some((coins, mat, n)) = forge::hone_cost(&g) {
        steps.push(format!("+{}: {}, {n} {}", g.honed + 1, economy::price_words(coins), economy::item_label(mat)));
        forge::hone(&mut g);
    }
    let _ = writeln!(s, "\nAn iron sword's honing, step by step: {}. Imbuing it costs {} besides the catalyst.", steps.join("; "), economy::price_words(forge::imbue_cost(&sword)));
    s
}

fn label(a: AffixKind) -> &'static str {
    match a {
        AffixKind::Damage => "Damage",
        AffixKind::AttackSpeed => "Attack speed",
        AffixKind::Armor => "Armour",
        AffixKind::Health => "Health",
        AffixKind::Speed => "Movement speed",
        AffixKind::Steadfast => "Knockback resistance",
        AffixKind::Luck => "Luck",
        AffixKind::SpellPower => "Spell power",
        AffixKind::Mana => "Max mana",
        AffixKind::ManaRegen => "Mana regeneration",
        AffixKind::Wisdom => "Skill XP",
    }
}

fn items() -> String {
    let s = String::from("## The mod's items\n\n| Item | What it is |\n|---|---|\n| Copper, Silver and Gold Coin | Money: 10 copper = 1 silver, 10 silver = 1 gold. See [Coins and Trading](economy.md). |\n| Wand | A spell focus: held, it adds 8% spell power (rolled wands add more). |\n| Staff | A heavier focus: +15% spell power and a decent club. |\n| Tome of (school) | Teaches a spell when read. Seven covers, one per school. |\n| Riding Whistle | Calls your own mount, wherever you are. See [Mounts](mounts.md). |\n\n## Recipes\n\n**Wand** (crafting table):\n\n```\n. . A\n. S .\nS . .\n```\n\nA = amethyst shard, S = stick.\n\n**Staff** (crafting table):\n\n```\n. G A\n. S G\nS . .\n```\n\nA = amethyst shard, G = gold ingot, S = stick.\n\nCrafted wands and staves are plain (no affixes); rolled ones drop as loot.\n");
    s
}

fn economy_page() -> String {
    let mut s = String::from("Coins are items (copper, silver, gold; 10 of each make one of the next), so they can be traded between players, stored in chests and lost on death. Quests pay coins; bosses drop them; shrine trials grant them.\n\n## Shops\n\nRight-click a trader and choose \"Let's trade\". Stock changes every day. Click a line to buy it (change is given), click one of your goods on the right to sell one, right-click to sell all. Traders pay ");
    let _ = write!(s, "{} of an item's price when buying from you. Prices vary by kingdom: militant kingdoms pay more for weapons, pious ones for lore and magic, and so on.\n\n| Trader | Sells | Buys |\n|---|---|---|\n", pct(shop::BUYBACK));
    for p in Profession::ALL.iter().filter(|p| p.trades()) {
        let (sells, buys) = shop::goods(*p);
        let list = |g: &[economy::Goods]| g.iter().map(|x| format!("{x:?}").to_lowercase()).collect::<Vec<_>>().join(", ");
        let _ = writeln!(s, "| {} | {} | {} |", cap(p.name()), list(sells), list(buys));
    }
    s.push_str("\nTravelling merchants on the roads trade too.\n\n## Base values\n\nBefore regional prices and the trader's mood.\n\n| Item | Kind | Value |\n|---|---|---|\n");
    for i in ITEMS {
        let _ = writeln!(s, "| {} | {:?} | {} |", cap(i.label), i.kind, economy::price_short(i.value));
    }
    s
}

fn template_name(t: &Template) -> String {
    match t {
        Template::Gather(items) => format!("Bring items: {}", items.iter().map(|i| economy::item_label(i)).collect::<Vec<_>>().join(", ")),
        Template::Hunt(g) => format!("Hunt {}", g.label),
        Template::Clear => "Clear a nearby bandit camp".into(),
        Template::Slay => "Slay a delve's boss".into(),
        Template::Deliver => "Deliver a letter to someone in another settlement".into(),
        Template::Explore(kinds) => format!("Visit a {}", kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(" or ")),
        Template::Practice(skills) => format!("Practise {}", skills.iter().map(|k| k.name()).collect::<Vec<_>>().join(" or ")),
    }
}

fn quests() -> String {
    let mut s = String::from("Every resident may have work for you, drawn from their profession and changing every day (everyone sees the same offers). Ask \"Need a hand with anything?\". You can hold six quests; the journal (`J`) lists them with directions and the map marks where to go. Quests are handed in to whoever gave them, or for letters, to the person they're addressed to. Gathered items are taken when you hand in.\n\n");
    s.push_str("## Rewards\n\nCoins priced from the work (more in towns and capitals, less from greedy givers, more from kind ones; lords pay well), XP in a related skill, some vanilla experience, and sometimes an item or a spell tome (scholars and priests most often).\n\n## Who asks for what\n\n");
    for p in Profession::ALL {
        let table = pools::templates(p);
        let total: f64 = table.iter().map(|(_, w)| w).sum();
        let _ = writeln!(s, "### {}\n", cap(p.name()));
        for (t, w) in table {
            let _ = writeln!(s, "- {} ({})", template_name(t), pct(w / total));
        }
        s.push('\n');
    }
    s
}

fn world() -> String {
    let mut s = String::from("## The realm\n\nWhen a world is created, the mod plans a realm in a 3 km square around spawn: 3 to 5 kingdoms, each with its own language (names of people and places), colours, banner and temperament (militant, mercantile, pious, scholarly or agrarian). Each kingdom has a capital, towns, villages and hamlets on flat land, joined by roads. The land beyond the realm is ordinary Minecraft.\n\n## Settlements\n\n| Kind | Size (radius) | What you'll find |\n|---|---|---|\n");
    for (k, what) in [
        (SettlementKind::Capital, "a keep and its lord, temple, taverns, smithies, shops, barracks, a library, market stalls, two ring streets"),
        (SettlementKind::Town, "temple, tavern, smithy, shop, houses, a ring street"),
        (SettlementKind::Village, "a tavern (always in the starter village), smithy, houses, farms"),
        (SettlementKind::Hamlet, "a few houses and farms"),
    ] {
        let _ = writeln!(s, "| {} | {} blocks | {what} |", cap(k.name()), k.radius());
    }
    s.push_str("\nTowns and capitals are walled: a stone ring with towers, and gates where the streets and roads leave, each watched by guards (two at a capital's gates) who keep their post day and night.\n");
    s.push_str("\nBuildings are composed from parts in the kingdom's style (five palettes), with furnished interiors, signs and chests.\n\n## Roads\n\nHighways join capitals (wide, paved, lamp-lit), roads join towns, trails reach villages and hamlets. Bridges cross water. Travellers walk them.\n\n## Places along the roads\n\n| Place | |\n|---|---|\n");
    for k in PoiKind::ALL {
        let what = match k {
            PoiKind::Waystone => "a standing stone",
            PoiKind::Inn => "a named roadside inn",
            PoiKind::Signpost => "names where the road leads",
            PoiKind::Watchtower => "guards a border",
            PoiKind::BanditCamp => "pillagers and loot; quests send you to clear them",
            PoiKind::MerchantCamp => "traders resting with their llamas",
            PoiKind::Shrine => "start a trial at its altar (see [Adventure](adventure.md))",
            PoiKind::Ruin => "old stones to poke around",
            PoiKind::Well => "a well",
            PoiKind::Farmstead => "a lone farm",
            PoiKind::Dungeon => "a delve: a dungeon with a boss (see [Adventure](adventure.md))",
            PoiKind::Citadel => "the Hollow Citadel, alone in the wilds: where the main story ends (see [The Main Story](story.md))",
        };
        let _ = writeln!(s, "| {} | {what} |", cap(k.name()));
    }
    s.push_str("\n## The map\n\n`M` (or `J`) opens the Map & Journal. The map shows land you've explored (tinted by kingdom), water, roads, settlements (capitals are always shown), places you've seen, quest markers and you. Scroll or use +/- to zoom, drag to pan, hover for names. Entering a settlement or kingdom shows its name at the top of the screen. `/rpg realm` lists the kingdoms and what's near; `/rpg realm <place>` finds the nearest of a kind.\n");
    s
}

fn adventure() -> String {
    let mut s = String::from("## Delves\n\nA delve is a dungeon under a small stone gatehouse by the road. A ladder leads down to 7 to 10 rooms joined by corridors at y=12, guarded by creatures, with chests; the room farthest from the entrance holds the boss. `/rpg delve` names the nearest one and where its boss waits.\n\n| Theme | Guards | Boss body | Boss titles |\n|---|---|---|---|\n");
    for t in [Theme::Crypt, Theme::Mine, Theme::Hideout] {
        let mobs: Vec<String> = t.mobs().iter().map(|m| m.trim_start_matches("minecraft:").replace('_', " ")).collect();
        let _ = writeln!(s, "| {} | {} | {} | {} |", t.noun(), mobs.join(", "), t.boss().trim_start_matches("minecraft:").replace('_', " "), t.boss_titles().join(", "));
    }
    s.push_str("\n## Bosses\n\nA boss wakes when you reach its room: a named creature with a boss bar, much more health and armour, and moves it uses every few seconds: summoning help, a shockwave that throws you back, a curse (wither and slowness), a pounce onto whoever is farthest, and once below half health, a rage. Its level grows with distance from the world's centre. When it falls, everyone hears of it; it drops two pieces of rare-or-better gear, maybe a tome, and coins for whoever struck last. ");
    let _ = writeln!(s, "After a few days ({} by default) the delve resets when someone next comes to its entrance: the guards return, every chest is refilled with fresh loot (a broken chest is put back), and the boss waits again.\n", 3);
    let _ = writeln!(s, "Coins from a level-10 boss: around {}.\n", economy::price_words(boss::coin_reward(10, &mut rpg_core_tests::rpg::util::rng::Rng::new(1))));
    s.push_str("## Shrine trials\n\nRight-click a wayside shrine's altar (on easy difficulty or harder) to call down 3 or 4 waves of foes around it. Stay within 24 blocks and survive them all to earn a ten-minute blessing, coins, and sometimes gear. Each shrine blesses each player once a day.\n\n| Blessing | Effects |\n|---|---|\n");
    for b in Blessing::ALL {
        let fx: Vec<String> = b.effects().iter().map(|(id, amp)| format!("{} {}", id.trim_start_matches("minecraft:").replace('_', " "), amp + 1)).collect();
        let _ = writeln!(s, "| {} | {} |", b.name(), fx.join(", "));
    }
    s
}

fn npcs() -> String {
    let mut s = String::from("## Residents\n\nEvery building has residents, who move in when a player first comes near. They have plain English names (a household shares a family name, often from its trade: the smith's family are Smiths or Hammonds, the innkeeper's Brewers or Tappers; lords keep names in their kingdom's own tongue), a profession (townsfolk also have a trade: weaver, fisher, baker...), two traits, a look of their own (height, face, hair, beard, hat, clothes, and what they carry), and a daily routine: at home at night, at work by day, at the tavern or plaza in the evening (only so many fit in a tavern; the rest gather in the plaza). They open doors as they go. Killed residents are replaced after a couple of days.\n\nRight-click one to talk. They stop and face you while you do. Ask for news (rumours point at real places nearby), directions, work (quests) or trade.\n\n| Profession | Lives in | Works |\n|---|---|---|\n");
    for (p, lives, works) in [
        (Profession::Townsfolk, "houses (towns)", "wanders the plaza"),
        (Profession::Farmer, "houses (villages)", "the nearest farm"),
        (Profession::Blacksmith, "smithies", "the forge; trades tools, weapons, armour"),
        (Profession::Innkeeper, "taverns", "behind the bar; trades food"),
        (Profession::Priest, "temples", "the temple"),
        (Profession::Merchant, "shops", "the shop; trades goods"),
        (Profession::Stallkeeper, "market stalls", "the stall; trades produce"),
        (Profession::Guard, "barracks, keeps", "patrols the streets"),
        (Profession::Scholar, "libraries", "the library"),
        (Profession::Lord, "the keep (capitals)", "the keep"),
        (Profession::Child, "houses (families)", "plays in the plaza; home before dark"),
        (Profession::Bard, "taverns", "busks in the plaza by day; plays the tavern of an evening"),
    ] {
        let _ = writeln!(s, "| {} | {lives} | {works} |", cap(p.name()));
    }
    let traits: Vec<String> = Trait::ALL.iter().map(|t| t.name().to_string()).collect();
    let _ = writeln!(s, "\nTraits ({}) colour how people talk and what they pay: greedy givers pay less, kind ones more.\n", traits.join(", "));
    s.push_str("Children chatter rather than give news, and have no errands. Ask a bard for news and you get a verse about a real place nearby. Of an evening a bard plays songs of their own (lute, flute or chimes over a bass line) in their tavern, which anyone nearby hears.\n\n");
    s.push_str("## Travellers\n\nMerchants (who trade), road wardens and pilgrims walk the roads near players, two at most nearby. They come from one end of their road and leave at the other.\n");
    s
}

fn mounts() -> String {
    use rpg_core_tests::rpg::mounts::{Breed, MAX_TIER, Mount, REST_TICKS, WAIT_TICKS, XP_PER_BLOCK};
    let mut s = String::from("## Riding whistles\n\nA mount lives in its **riding whistle**. Use the whistle and your mount appears beside you, saddled, with you on its back, wherever you are. Use it again (or let it be: a mount left unridden for a while, or more than 48 blocks behind you, trots home) and it's gone until you call it again. It goes home when you log out, too. Only you can take its reins; a camel's second seat is for a friend.\n\n");
    let _ = writeln!(s, "A mount that dies limps home and can't be called for {} minutes. Mounts drop nothing. Riding your own mount trains **Taming**: {XP_PER_BLOCK} XP a block. An unridden mount waits {} seconds for you.\n", REST_TICKS / 1200, WAIT_TICKS / 20);
    s.push_str("## Where to get one\n\n- **Innkeepers** keep a stable round the back: donkeys and horses. Ask them \"About the stables...\".\n- **Stablemasters** (in some of a town's or capital's storehouses) sell camels too.\n- **Crypt bosses** sometimes ride a **nightmare** (a skeleton horse), and drop its whistle at tier II. Bandit chiefs now and then keep a stolen warhorse (a horse at tier III).\n- The Shadow spell **Spectral Steed** raises a ghostly nightmare to ride for a while.\n\n## Breeds\n\n| Breed | Price | Tiers | At tier I | At tier V | Notes |\n|---|---|---|---|---|---|\n");
    for b in Breed::ALL {
        let mut rng = rpg_core_tests::rpg::util::rng::Rng::new(1);
        let mut m = Mount::new(b, &mut rng);
        let first = m.describe();
        m.tier = MAX_TIER;
        let last = m.describe();
        let price = b.price().map_or("not sold".into(), economy::price_words);
        let _ = writeln!(s, "| {} | {price} | {} | {first} | {last} | {} |", b.name(), b.titles().join(", "), b.perk());
    }
    s.push_str("\n## Training\n\nHold your mount's whistle and ask a stable keeper to **train** it: each tier makes it faster, a better jumper and tougher. The whistle is rewritten with its new tier. What training costs, from each tier to the next:\n\n| Breed | I to II | II to III | III to IV | IV to V |\n|---|---|---|---|---|\n");
    for b in Breed::ALL {
        let mut rng = rpg_core_tests::rpg::util::rng::Rng::new(1);
        let mut m = Mount::new(b, &mut rng);
        let mut costs = Vec::new();
        while let Some(c) = m.training_cost() {
            costs.push(economy::price_words(c));
            m.tier += 1;
        }
        let _ = writeln!(s, "| {} | {} |", b.name(), costs.join(" | "));
    }
    s
}

fn artifacts() -> String {
    use rpg_core_tests::rpg::artifacts::{Artifact, CONSTRUCT_TICKS, ECHO_TICKS};
    let mut s = String::from("Artifacts are one of a kind: each exists **once in a world**. When someone finds one, everyone hears of it, and it can never be found again. Whoever carries an artifact bears it: give it to a friend and it's theirs. `/rpg artifacts` tells who found each and who bears it now.\n\nArtifacts never break, never despawn when dropped, and can't burn. Press `H` and any artifact you bear lying on the open ground in a loaded place flies back to you (not from inside a chest).\n\n## Where they are\n\n- Delve bosses: a boss that falls has a 1 in 4 chance of carrying an artifact no one has found yet, if one belongs to its kind of delve. It goes straight to whoever struck the last blow.\n- Shrines: a won trial now and then grants one (1 in 12).\n\n## The artifacts\n\n");
    for a in Artifact::ALL {
        let (themes, shrines) = a.sources();
        let mut whence: Vec<String> = themes.iter().map(|t| format!("{:?} delve bosses", t).to_lowercase()).collect();
        if shrines {
            whence.push("shrine trials".into());
        }
        let (p, sp) = (a.power(), a.sneak_power());
        let cd = |t: u64| if t == 0 { String::new() } else { format!(" ({}s cooldown)", t / 20) };
        let _ = writeln!(s, "### {}\n\n*{}*\n\n- **Use · {}**: {}{}\n- **Sneak + use · {}**: {}{}\n- Found with: {}.\n", a.name(), a.legend(), p.name, p.describe, cd(p.cooldown_ticks), sp.name, sp.describe, cd(sp.cooldown_ticks), whence.join(", "));
    }
    let _ = writeln!(s, "Thunderfall in the hand is a heavy hammer too (10 attack damage). Its throw reaches 24 blocks, striking each foe it passes once on the way out and once on the way back. The Verdant Lantern's bridges and walls are blocks of green light that fade after {} seconds (and only fill empty space). The Hourglass remembers {} seconds.", CONSTRUCT_TICKS / 20, ECHO_TICKS / 20);
    s
}

fn factions() -> String {
    use rpg_core_tests::rpg::faction::{Deed, Standing};
    let mut s = String::from("Every kingdom is a faction, and remembers how you've treated it. Your reputation with each runs from -1000 to 1000, in standings. `/rpg reputation` shows yours with every kingdom, and how the kingdoms regard each other. Crossing into a kingdom's land, the banner shows your standing there (unless it's Neutral).\n\n## Standings\n\n| Standing | From | Prices | Quest coin | Will deal with you |\n|---|---|---|---|---|\n");
    for st in Standing::ALL {
        let deal = if st.will_deal() { "yes" } else { "no: news and directions only" };
        let _ = writeln!(s, "| {} | {} | x{:.2} | x{:.2} | {deal} |", st.name(), st.floor(), st.price_factor(), st.reward_factor());
    }
    s.push_str("\nTraders who'd sell to you also pay you less for what you sell them, by the same factor. People greet you by your standing: an Exalted visitor is hailed as a champion, a Hated one told to leave.\n\n## Deeds\n\n| Deed | Reputation with the kingdom |\n|---|---|\n");
    for (name, d) in [
        ("A quest handed in (worth 100 copper / 300 copper)", Deed::Quest(100)),
        ("A delve's boss slain in its lands", Deed::Boss),
        ("A shrine's trial won in its lands", Deed::Trial),
        ("One of its people killed (travellers too)", Deed::Murder),
    ] {
        let worth = if let Deed::Quest(_) = d { format!("+{} / +{}", d.worth(), Deed::Quest(300).worth()) } else { format!("{:+}", d.worth()) };
        let _ = writeln!(s, "| {name} | {worth} |");
    }
    s.push_str("\nQuests count for the kingdom of the person who gave them. Bigger quests count for more, up to +60.\n\n## Allies and rivals\n\nKingdoms have their own politics, settled when the world is made: militant realms clash, merchant realms trade with almost anyone, the pious and the scholarly mistrust each other. A good deed for a kingdom earns a third as much with its allies, and costs a third as much with its rivals. Harm done to a kingdom pleases no one.\n");
    s
}

fn commands() -> String {
    let mut s = String::from("## Commands\n\n| Command | Who | Does |\n|---|---|---|\n");
    for (c, who, what) in [
        ("/rpg", "anyone", "help"),
        ("/rpg skills [player]", "anyone", "skill levels"),
        ("/rpg popups <true|false>", "anyone", "XP popups on the action bar"),
        ("/rpg bar <slot> <ability|spell:key|none>", "anyone", "set an ability bar slot, 1-15 (6-10 are page II, 11-15 page III; or use the `O` screen)"),
        ("/rpg realm [place]", "anyone", "kingdoms and nearby settlements, or the nearest places of a kind (shrine, delve, inn, ...)"),
        ("/rpg delve", "anyone", "the nearest delve, its boss and where it waits"),
        ("/rpg npcs", "anyone", "residents nearby and where they're heading"),
        ("/rpg artifacts", "anyone", "the world's artifacts: who found them, who bears them"),
        ("/rpg reputation", "anyone", "your standing with every kingdom, and their alliances and rivalries"),
        ("/rpg story", "anyone", "where you are in the main story, your crown shards, and where the person you seek is just now"),
        ("/rpg story skip / goto <step> / reset / tp", "operators", "move through the main story (for testing): skip the current step, jump to a step, start over, or go to the step's place"),
        ("/rpg stampdelve", "operator", "build a Great Delve where you stand, to look at (no boss wakes in it)"),
        ("/rpg artifact <name>", "operator", "grant an artifact that hasn't been found, or restore a lost one (thunderfall, dawnstring, verdant_lantern, hourglass, wyrmhook, midas_coin, wildheart_horn, veil)"),
        ("/rpg setlevel <player> <skill> <level>", "operator", "set a skill's level"),
        ("/rpg addxp <player> <skill> <amount>", "operator", "add skill XP"),
        ("/rpg resetcooldowns [player]", "operator", "clear ability cooldowns"),
        ("/rpg tome <spell> [tier]", "operator", "a spell tome"),
        ("/rpg mana [player]", "operator", "refill mana"),
        ("/rpg gear [rarity] [level]", "operator", "a random piece of gear"),
        ("/rpg lineup", "operator", "still copies of the nearest settlement's kinds of people in a row before you, to see how they look (`/kill @e[tag=rpg_lineup]` clears them)"),
    ] {
        let _ = writeln!(s, "| `{c}` | {who} | {what} |");
    }
    s.push_str("\nSpell keys for `/rpg bar` and `/rpg tome`: ");
    s.push_str(&Spell::ALL.iter().map(|sp| format!("`{}`", sp.key())).collect::<Vec<_>>().join(", "));
    s.push_str(". Ability keys: ");
    s.push_str(&Ability::ALL.iter().map(|a| format!("`{}`", a.key())).collect::<Vec<_>>().join(", "));
    s.push_str(".\n\n## Server settings\n\nEach world has `serverconfig/rpg-server.toml` (in single player, the instance's `config/rpg-server.toml`), written on first start and reloaded within a second of saving. The defaults:\n\n```\n");
    s.push_str(DEFAULT_TEXT);
    s.push_str("```\n");
    s
}

// ---- a small Markdown to HTML converter, enough for these pages ----

fn inline(s: &str) -> String {
    let mut out = String::new();
    let esc = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut rest = esc.as_str();
    // Links [text](file.md) → file.html.
    while let Some(i) = rest.find('[') {
        let Some(j) = rest[i..].find("](") else { break };
        let Some(k) = rest[i + j..].find(')') else { break };
        out.push_str(&rest[..i]);
        let text = &rest[i + 1..i + j];
        let href = rest[i + j + 2..i + j + k].replace(".md", ".html");
        let _ = write!(out, "<a href=\"{href}\">{text}</a>");
        rest = &rest[i + j + k + 1..];
    }
    out.push_str(rest);
    let mut code = false;
    let out = out.split('`').enumerate().fold(String::new(), |mut acc, (i, part)| {
        if i > 0 {
            acc.push_str(if code { "</code>" } else { "<code>" });
            code = !code;
        }
        acc.push_str(part);
        acc
    });
    let mut bold = false;
    let out = out.split("**").enumerate().fold(String::new(), |mut acc, (i, part)| {
        if i > 0 {
            acc.push_str(if bold { "</strong>" } else { "<strong>" });
            bold = !bold;
        }
        acc.push_str(part);
        acc
    });
    let mut em = false;
    out.split('*').enumerate().fold(String::new(), |mut acc, (i, part)| {
        if i > 0 {
            acc.push_str(if em { "</em>" } else { "<em>" });
            em = !em;
        }
        acc.push_str(part);
        acc
    })
}

fn to_html(pages: &[Page], page: &Page, md: &str) -> String {
    let mut body = String::new();
    let mut in_table = false;
    let mut in_list: Option<&str> = None;
    let mut in_code = false;
    for line in md.lines() {
        if line.starts_with("```") {
            body.push_str(if in_code { "</pre>\n" } else { "<pre>" });
            in_code = !in_code;
            continue;
        }
        if in_code {
            body.push_str(&line.replace('&', "&amp;").replace('<', "&lt;"));
            body.push('\n');
            continue;
        }
        let is_table = line.starts_with('|');
        if in_table && !is_table {
            body.push_str("</table>\n");
            in_table = false;
        }
        let list = if line.starts_with("- ") {
            Some("ul")
        } else if line.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            Some("ol")
        } else {
            None
        };
        if in_list.is_some() && list != in_list {
            let _ = writeln!(body, "</{}>", in_list.unwrap_or("ul"));
            in_list = None;
        }
        if is_table {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            if cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':') && !c.is_empty()) {
                continue;
            }
            if !in_table {
                body.push_str("<table>\n<tr>");
                for c in &cells {
                    let _ = write!(body, "<th>{}</th>", inline(c));
                }
                body.push_str("</tr>\n");
                in_table = true;
            } else {
                body.push_str("<tr>");
                for c in &cells {
                    let _ = write!(body, "<td>{}</td>", inline(c));
                }
                body.push_str("</tr>\n");
            }
            continue;
        }
        if let Some(kind) = list {
            if in_list.is_none() {
                let _ = writeln!(body, "<{kind}>");
                in_list = Some(kind);
            }
            let text = if kind == "ul" { &line[2..] } else { line.split_once(". ").map_or(line, |(_, t)| t) };
            let _ = writeln!(body, "<li>{}</li>", inline(text));
            continue;
        }
        if let Some(h) = line.strip_prefix("### ") {
            let _ = writeln!(body, "<h3>{}</h3>", inline(h));
        } else if let Some(h) = line.strip_prefix("## ") {
            let id = h.to_lowercase().replace(' ', "-");
            let _ = writeln!(body, "<h2 id=\"{id}\">{}</h2>", inline(h));
        } else if let Some(h) = line.strip_prefix("# ") {
            let _ = writeln!(body, "<h1>{}</h1>", inline(h));
        } else if let Some(q) = line.strip_prefix("> ") {
            let _ = writeln!(body, "<p class=\"note\">{}</p>", inline(q));
        } else if !line.trim().is_empty() {
            let _ = writeln!(body, "<p>{}</p>", inline(line));
        }
    }
    if in_table {
        body.push_str("</table>\n");
    }
    if let Some(k) = in_list {
        let _ = writeln!(body, "</{k}>");
    }
    let nav: String = pages
        .iter()
        .map(|p| {
            let cls = if p.file == page.file { " class=\"here\"" } else { "" };
            format!("<a href=\"{}.html\"{cls}>{}</a>", p.file, p.title)
        })
        .collect();
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} — Horizon RPG wiki</title><link rel=\"stylesheet\" href=\"style.css\"></head>\n<body><nav><div class=\"brand\">Horizon RPG</div>{nav}</nav><main>\n{body}</main></body></html>\n",
        page.title
    )
}

const STYLE: &str = "\
:root { --bg: #16130f; --panel: #201b15; --text: #e8e2d0; --dim: #9a927e; --gold: #f2c14e; --edge: #6b5a3a; }
* { box-sizing: border-box; }
body { margin: 0; display: flex; min-height: 100vh; background: var(--bg); color: var(--text); font: 15px/1.55 system-ui, sans-serif; }
nav { width: 230px; flex-shrink: 0; background: var(--panel); border-right: 1px solid var(--edge); padding: 18px 0; position: sticky; top: 0; height: 100vh; overflow-y: auto; }
nav .brand { color: var(--gold); font-weight: 700; font-size: 18px; padding: 0 20px 14px; }
nav a { display: block; padding: 6px 20px; color: var(--text); text-decoration: none; }
nav a:hover { background: #2c251c; }
nav a.here { color: var(--gold); border-left: 3px solid var(--gold); padding-left: 17px; }
main { padding: 28px 40px; max-width: 1000px; }
h1 { color: var(--gold); margin-top: 0; }
h2 { color: var(--gold); border-bottom: 1px solid var(--edge); padding-bottom: 4px; margin-top: 32px; }
h3 { color: #e8c36a; }
a { color: #8fb4ff; }
p.note { color: var(--dim); font-size: 13px; }
table { border-collapse: collapse; margin: 12px 0 20px; width: 100%; }
th, td { border: 1px solid #3a3328; padding: 5px 9px; text-align: left; vertical-align: top; }
th { background: #2c251c; color: var(--gold); }
tr:nth-child(even) td { background: #1c1813; }
code { background: #2c251c; padding: 1px 5px; border-radius: 3px; font-size: 13px; }
pre { background: #0f0d0a; border: 1px solid #3a3328; padding: 12px; overflow-x: auto; font-size: 13px; }
";
