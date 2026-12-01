//! Money and prices. Coins are items (`rpg:copper_coin`, `rpg:silver_coin`, `rpg:gold_coin`,
//! ten of one for the next), so they trade between players like anything else; every amount in
//! the core is counted in copper.
//!
//! [`value`] is the base worth of an item; kingdoms scale it by what their land lacks
//! ([`regional_factor`]), and shops ([`shop`]) buy and sell around it.
pub mod shop;

use crate::rpg::world::plan::{Kingdom, Temperament};

pub const COPPER: &str = "rpg:copper_coin";
pub const SILVER: &str = "rpg:silver_coin";
pub const GOLD: &str = "rpg:gold_coin";

/// The coin items, cheapest first, and their worth in copper.
pub const COINS: [(&str, u32); 3] = [(COPPER, 1), (SILVER, 10), (GOLD, 100)];

/// "3 gold, 4 silver, 2 copper" (empty parts left out; "nothing" for 0).
pub fn price_words(copper: u32) -> String {
    let (g, s, c) = (copper / 100, copper / 10 % 10, copper % 10);
    let mut parts = Vec::new();
    if g > 0 {
        parts.push(format!("{g} gold"));
    }
    if s > 0 {
        parts.push(format!("{s} silver"));
    }
    if c > 0 {
        parts.push(format!("{c} copper"));
    }
    if parts.is_empty() { "nothing".into() } else { parts.join(", ") }
}

/// "3g 4s 2c": compact, for lists.
pub fn price_short(copper: u32) -> String {
    let (g, s, c) = (copper / 100, copper / 10 % 10, copper % 10);
    let mut out = String::new();
    if g > 0 {
        out.push_str(&format!("{g}g "));
    }
    if s > 0 {
        out.push_str(&format!("{s}s "));
    }
    if c > 0 || out.is_empty() {
        out.push_str(&format!("{c}c"));
    }
    out.trim_end().to_string()
}

/// How a purse of coins (counts of copper, silver, gold) pays `price`: the coins to take and
/// the change to give back, both as [copper, silver, gold] counts. None if it can't afford it.
pub fn pay(purse: [u32; 3], price: u32) -> Option<([u32; 3], [u32; 3])> {
    if purse[0] + purse[1] * 10 + purse[2] * 100 < price {
        return None;
    }
    // The payment that overpays least, then uses fewest coins.
    let mut best: Option<((u32, u32), [u32; 3])> = None;
    for g in 0..=purse[2].min(price / 100 + 1) {
        for s in 0..=purse[1].min(price / 10 + 1) {
            let c = price.saturating_sub(g * 100 + s * 10);
            if c > purse[0] {
                continue;
            }
            let paid = g * 100 + s * 10 + c;
            let key = (paid - price, g + s + c);
            if best.is_none_or(|(k, _)| key < k) {
                best = Some((key, [c, s, g]));
            }
        }
    }
    let (_, take) = best?;
    let paid = take[0] + take[1] * 10 + take[2] * 100;
    Some((take, coins_for(paid - price)))
}

/// The fewest coins worth `copper`, as [copper, silver, gold].
pub fn coins_for(copper: u32) -> [u32; 3] {
    [copper % 10, copper / 10 % 10, copper / 100]
}

/// A known item: its id, how it's named in a list, and its base value in copper.
pub struct ItemInfo {
    pub id: &'static str,
    /// Plural, lower case ("iron ingots"); the singular is derived by [`item_label_one`].
    pub label: &'static str,
    pub value: u32,
    pub kind: Goods,
}

/// What kind of goods an item is, for regional prices and shop stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goods {
    Food,
    Crop,
    Wood,
    Stone,
    Ore,
    Metal,
    Gem,
    Tool,
    Weapon,
    Armor,
    Cloth,
    Monster,
    Lore,
    Magic,
    Misc,
}

macro_rules! items {
    ($($id:literal, $label:literal, $value:expr, $kind:ident;)*) => {
        pub const ITEMS: &[ItemInfo] = &[$(ItemInfo { id: $id, label: $label, value: $value, kind: Goods::$kind }),*];
    };
}

items! {
    "minecraft:wheat", "wheat", 1, Crop;
    "minecraft:carrot", "carrots", 1, Crop;
    "minecraft:potato", "potatoes", 1, Crop;
    "minecraft:beetroot", "beetroots", 1, Crop;
    "minecraft:pumpkin", "pumpkins", 4, Crop;
    "minecraft:melon_slice", "melon slices", 1, Crop;
    "minecraft:sugar_cane", "sugar cane", 1, Crop;
    "minecraft:sweet_berries", "sweet berries", 1, Crop;
    "minecraft:apple", "apples", 2, Food;
    "minecraft:bread", "loaves of bread", 4, Food;
    "minecraft:cooked_beef", "cooked steaks", 6, Food;
    "minecraft:cooked_porkchop", "cooked porkchops", 6, Food;
    "minecraft:cooked_chicken", "cooked chickens", 5, Food;
    "minecraft:cooked_mutton", "cooked mutton", 5, Food;
    "minecraft:cooked_cod", "cooked cod", 4, Food;
    "minecraft:cooked_salmon", "cooked salmon", 5, Food;
    "minecraft:cod", "raw cod", 2, Food;
    "minecraft:salmon", "raw salmon", 3, Food;
    "minecraft:baked_potato", "baked potatoes", 3, Food;
    "minecraft:pumpkin_pie", "pumpkin pies", 8, Food;
    "minecraft:cake", "cakes", 25, Food;
    "minecraft:mushroom_stew", "bowls of mushroom stew", 6, Food;
    "minecraft:honey_bottle", "honey bottles", 8, Food;
    "minecraft:egg", "eggs", 1, Food;
    "minecraft:milk_bucket", "buckets of milk", 8, Food;
    "minecraft:oak_log", "oak logs", 2, Wood;
    "minecraft:spruce_log", "spruce logs", 2, Wood;
    "minecraft:birch_log", "birch logs", 2, Wood;
    "minecraft:oak_planks", "oak planks", 1, Wood;
    "minecraft:stick", "sticks", 1, Wood;
    "minecraft:charcoal", "charcoal", 2, Wood;
    "minecraft:cobblestone", "cobblestone", 1, Stone;
    "minecraft:stone_bricks", "stone bricks", 2, Stone;
    "minecraft:sand", "sand", 1, Stone;
    "minecraft:clay_ball", "clay", 1, Stone;
    "minecraft:bricks", "bricks", 3, Stone;
    "minecraft:glass", "glass", 2, Stone;
    "minecraft:flint", "flint", 2, Stone;
    "minecraft:coal", "coal", 3, Ore;
    "minecraft:raw_iron", "raw iron", 6, Ore;
    "minecraft:raw_copper", "raw copper", 3, Ore;
    "minecraft:raw_gold", "raw gold", 12, Ore;
    "minecraft:redstone", "redstone dust", 4, Ore;
    "minecraft:lapis_lazuli", "lapis lazuli", 6, Ore;
    "minecraft:iron_ingot", "iron ingots", 9, Metal;
    "minecraft:copper_ingot", "copper ingots", 4, Metal;
    "minecraft:gold_ingot", "gold ingots", 18, Metal;
    "minecraft:iron_nugget", "iron nuggets", 1, Metal;
    "minecraft:diamond", "diamonds", 120, Gem;
    "minecraft:emerald", "emeralds", 40, Gem;
    "minecraft:amethyst_shard", "amethyst shards", 10, Gem;
    "minecraft:quartz", "nether quartz", 6, Gem;
    "minecraft:torch", "torches", 1, Misc;
    "minecraft:lantern", "lanterns", 12, Misc;
    "minecraft:candle", "candles", 4, Misc;
    "minecraft:bucket", "buckets", 28, Tool;
    "minecraft:shears", "shears", 20, Tool;
    "minecraft:fishing_rod", "fishing rods", 10, Tool;
    "minecraft:iron_pickaxe", "iron pickaxes", 40, Tool;
    "minecraft:iron_axe", "iron axes", 40, Tool;
    "minecraft:iron_shovel", "iron shovels", 15, Tool;
    "minecraft:iron_hoe", "iron hoes", 25, Tool;
    "minecraft:stone_pickaxe", "stone pickaxes", 6, Tool;
    "minecraft:iron_sword", "iron swords", 30, Weapon;
    "minecraft:bow", "bows", 18, Weapon;
    "minecraft:crossbow", "crossbows", 30, Weapon;
    "minecraft:arrow", "arrows", 1, Weapon;
    "minecraft:shield", "shields", 25, Weapon;
    "minecraft:iron_helmet", "iron helmets", 50, Armor;
    "minecraft:iron_chestplate", "iron chestplates", 80, Armor;
    "minecraft:iron_leggings", "iron leggings", 70, Armor;
    "minecraft:iron_boots", "iron boots", 40, Armor;
    "minecraft:leather_chestplate", "leather tunics", 20, Armor;
    "minecraft:leather", "leather", 4, Cloth;
    "minecraft:white_wool", "white wool", 3, Cloth;
    "minecraft:string", "string", 1, Cloth;
    "minecraft:feather", "feathers", 1, Cloth;
    "minecraft:rabbit_hide", "rabbit hides", 2, Cloth;
    "minecraft:paper", "paper", 2, Lore;
    "minecraft:book", "books", 8, Lore;
    "minecraft:ink_sac", "ink sacs", 3, Lore;
    "minecraft:writable_book", "blank journals", 14, Lore;
    "minecraft:rotten_flesh", "rotten flesh", 1, Monster;
    "minecraft:bone", "bones", 2, Monster;
    "minecraft:spider_eye", "spider eyes", 4, Monster;
    "minecraft:gunpowder", "gunpowder", 5, Monster;
    "minecraft:slime_ball", "slimeballs", 6, Monster;
    "minecraft:ender_pearl", "ender pearls", 30, Monster;
    "minecraft:blaze_rod", "blaze rods", 30, Monster;
    "minecraft:phantom_membrane", "phantom membranes", 20, Monster;
    "minecraft:glowstone_dust", "glowstone dust", 6, Magic;
    "minecraft:glass_bottle", "glass bottles", 2, Magic;
    "minecraft:nether_wart", "nether wart", 6, Magic;
    "minecraft:experience_bottle", "bottles o' enchanting", 40, Magic;
    "minecraft:golden_apple", "golden apples", 160, Magic;
    "minecraft:name_tag", "name tags", 40, Misc;
    "minecraft:saddle", "saddles", 50, Misc;
    "minecraft:lead", "leads", 10, Misc;
}

pub fn info(id: &str) -> Option<&'static ItemInfo> {
    ITEMS.iter().find(|i| i.id == id)
}

/// The base worth of an item in copper (unknown items: 1).
pub fn value(id: &str) -> u32 {
    info(id).map_or(1, |i| i.value)
}

/// A list label ("iron ingots"); unknown ids are humanised ("minecraft:oak_door" → "oak door").
pub fn item_label(id: &str) -> String {
    info(id).map_or_else(|| id.rsplit(':').next().unwrap_or(id).replace('_', " "), |i| i.label.to_string())
}

/// The singular, roughly ("iron ingot"): plural labels drop a trailing "s".
pub fn item_label_one(id: &str) -> String {
    let l = item_label(id);
    // Things that are plural even when there's one of them.
    if ["shears", "boots", "leggings", "glass", "sand", "wheat", "cobblestone", "leather", "string", "flint", "coal", "charcoal", "clay", "redstone dust", "gunpowder"].iter().any(|w| l.ends_with(w)) {
        return l;
    }
    if let Some(rest) = l.strip_prefix("loaves of ") {
        return format!("loaf of {rest}");
    }
    if let Some(rest) = l.strip_prefix("bowls of ") {
        return format!("bowl of {rest}");
    }
    if let Some(rest) = l.strip_prefix("buckets of ") {
        return format!("bucket of {rest}");
    }
    if l.ends_with("ies") {
        return format!("{}y", &l[..l.len() - 3]);
    }
    if l.ends_with("ches") || l.ends_with("shes") {
        return l[..l.len() - 2].to_string();
    }
    if l.ends_with("oes") {
        return l[..l.len() - 2].to_string();
    }
    if l.ends_with('s') && !l.ends_with("ss") { l[..l.len() - 1].to_string() } else { l }
}

/// How much a kingdom pays for a kind of goods, relative to the base value: warlike kingdoms
/// pay more for weapons and armour, pious ones for lore and magic, mercantile ones less for
/// everything they sell.
pub fn regional_factor(kingdom: &Kingdom, kind: Goods) -> f64 {
    let base = match (kingdom.temperament, kind) {
        (Temperament::Militant, Goods::Weapon | Goods::Armor | Goods::Metal) => 1.25,
        (Temperament::Militant, Goods::Food) => 1.1,
        (Temperament::Pious, Goods::Lore | Goods::Magic | Goods::Misc) => 1.2,
        (Temperament::Mercantile, Goods::Gem | Goods::Cloth) => 1.15,
        (Temperament::Mercantile, _) => 0.95,
        (Temperament::Scholarly, Goods::Lore | Goods::Magic) => 1.3,
        (Temperament::Agrarian, Goods::Crop | Goods::Food) => 0.8,
        (Temperament::Agrarian, Goods::Tool) => 1.15,
        _ => 1.0,
    };
    // A little per-kingdom variety by goods kind, stable for the kingdom.
    let wobble = ((kingdom.language_seed.wrapping_mul(kind as u64 + 7) >> 40) % 21) as f64 / 100.0 - 0.10;
    (base + wobble).clamp(0.6, 1.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_read_and_pay() {
        assert_eq!(price_words(342), "3 gold, 4 silver, 2 copper");
        assert_eq!(price_words(0), "nothing");
        assert_eq!(price_short(40), "4s");
        assert_eq!(price_short(0), "0c");
        // Exact change.
        assert_eq!(pay([5, 5, 0], 23), Some(([3, 2, 0], [0, 0, 0])));
        // Breaking a gold coin.
        assert_eq!(pay([0, 0, 1], 23), Some(([0, 0, 1], [7, 7, 0])));
        // Copper short, silver breaks.
        assert_eq!(pay([2, 3, 0], 5), Some(([0, 1, 0], [5, 0, 0])));
        assert_eq!(pay([1, 0, 0], 5), None);
        // Whatever is paid, take − change = price.
        for purse in [[3, 4, 2], [9, 0, 1], [0, 9, 0], [25, 1, 0]] {
            for price in [1, 7, 13, 99, 120] {
                if let Some((take, change)) = pay(purse, price) {
                    assert!(take.iter().zip(purse).all(|(t, p)| *t <= p));
                    let worth = |c: [u32; 3]| c[0] + c[1] * 10 + c[2] * 100;
                    assert_eq!(worth(take) - worth(change), price, "{purse:?} {price}");
                }
            }
        }
    }

    #[test]
    fn labels() {
        assert_eq!(item_label("minecraft:iron_ingot"), "iron ingots");
        assert_eq!(item_label_one("minecraft:iron_ingot"), "iron ingot");
        assert_eq!(item_label_one("minecraft:potato"), "potato");
        assert_eq!(item_label_one("minecraft:bread"), "loaf of bread");
        assert_eq!(item_label_one("minecraft:sweet_berries"), "sweet berry");
        assert_eq!(item_label_one("minecraft:iron_boots"), "iron boots");
        assert_eq!(item_label_one("minecraft:shears"), "shears");
        assert_eq!(item_label_one("minecraft:torch"), "torch");
        assert_eq!(item_label_one("minecraft:iron_pickaxe"), "iron pickaxe");
        assert_eq!(item_label("minecraft:oak_door"), "oak door");
        assert!(ITEMS.iter().all(|i| i.value > 0 && i.id.starts_with("minecraft:")));
    }
}
