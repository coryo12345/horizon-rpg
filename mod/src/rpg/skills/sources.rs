//! Where XP comes from: tables keyed by vanilla ids.
use super::Skill;

/// XP for breaking a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockXp {
    pub skill: Skill,
    pub xp: u32,
    /// For crops: the `age` the block must have reached to count.
    pub mature_age: Option<u32>,
}

const fn bx(skill: Skill, xp: u32) -> BlockXp {
    BlockXp { skill, xp, mature_age: None }
}
const fn crop(xp: u32, age: u32) -> BlockXp {
    BlockXp { skill: Skill::Farming, xp, mature_age: Some(age) }
}

/// Exact block ids (path only, `minecraft:` namespace implied).
pub const EXACT: &[(&str, BlockXp)] = &[
    // Mining: stone family
    ("stone", bx(Skill::Mining, 4)),
    ("cobblestone", bx(Skill::Mining, 3)),
    ("deepslate", bx(Skill::Mining, 5)),
    ("cobbled_deepslate", bx(Skill::Mining, 4)),
    ("granite", bx(Skill::Mining, 4)),
    ("diorite", bx(Skill::Mining, 4)),
    ("andesite", bx(Skill::Mining, 4)),
    ("tuff", bx(Skill::Mining, 4)),
    ("calcite", bx(Skill::Mining, 5)),
    ("dripstone_block", bx(Skill::Mining, 5)),
    ("sandstone", bx(Skill::Mining, 4)),
    ("red_sandstone", bx(Skill::Mining, 4)),
    ("terracotta", bx(Skill::Mining, 5)),
    ("netherrack", bx(Skill::Mining, 2)),
    ("basalt", bx(Skill::Mining, 4)),
    ("blackstone", bx(Skill::Mining, 5)),
    ("end_stone", bx(Skill::Mining, 6)),
    ("obsidian", bx(Skill::Mining, 30)),
    ("crying_obsidian", bx(Skill::Mining, 40)),
    ("amethyst_block", bx(Skill::Mining, 10)),
    ("glowstone", bx(Skill::Mining, 8)),
    ("magma_block", bx(Skill::Mining, 6)),
    ("packed_ice", bx(Skill::Mining, 4)),
    ("blue_ice", bx(Skill::Mining, 8)),
    // Mining: ores
    ("coal_ore", bx(Skill::Mining, 15)),
    ("deepslate_coal_ore", bx(Skill::Mining, 18)),
    ("copper_ore", bx(Skill::Mining, 12)),
    ("deepslate_copper_ore", bx(Skill::Mining, 15)),
    ("iron_ore", bx(Skill::Mining, 25)),
    ("deepslate_iron_ore", bx(Skill::Mining, 30)),
    ("gold_ore", bx(Skill::Mining, 35)),
    ("deepslate_gold_ore", bx(Skill::Mining, 42)),
    ("redstone_ore", bx(Skill::Mining, 20)),
    ("deepslate_redstone_ore", bx(Skill::Mining, 24)),
    ("lapis_ore", bx(Skill::Mining, 40)),
    ("deepslate_lapis_ore", bx(Skill::Mining, 48)),
    ("diamond_ore", bx(Skill::Mining, 100)),
    ("deepslate_diamond_ore", bx(Skill::Mining, 120)),
    ("emerald_ore", bx(Skill::Mining, 120)),
    ("deepslate_emerald_ore", bx(Skill::Mining, 140)),
    ("nether_quartz_ore", bx(Skill::Mining, 20)),
    ("nether_gold_ore", bx(Skill::Mining, 15)),
    ("ancient_debris", bx(Skill::Mining, 300)),
    // Woodcutting: stems and mushrooms (logs are matched by suffix)
    ("crimson_stem", bx(Skill::Woodcutting, 8)),
    ("warped_stem", bx(Skill::Woodcutting, 8)),
    ("mushroom_stem", bx(Skill::Woodcutting, 6)),
    ("brown_mushroom_block", bx(Skill::Woodcutting, 4)),
    ("red_mushroom_block", bx(Skill::Woodcutting, 4)),
    // Excavation
    ("dirt", bx(Skill::Excavation, 3)),
    ("grass_block", bx(Skill::Excavation, 3)),
    ("coarse_dirt", bx(Skill::Excavation, 3)),
    ("rooted_dirt", bx(Skill::Excavation, 3)),
    ("podzol", bx(Skill::Excavation, 4)),
    ("mycelium", bx(Skill::Excavation, 5)),
    ("dirt_path", bx(Skill::Excavation, 2)),
    ("farmland", bx(Skill::Excavation, 2)),
    ("mud", bx(Skill::Excavation, 3)),
    ("muddy_mangrove_roots", bx(Skill::Excavation, 3)),
    ("sand", bx(Skill::Excavation, 3)),
    ("red_sand", bx(Skill::Excavation, 3)),
    ("suspicious_sand", bx(Skill::Excavation, 15)),
    ("gravel", bx(Skill::Excavation, 4)),
    ("suspicious_gravel", bx(Skill::Excavation, 15)),
    ("clay", bx(Skill::Excavation, 8)),
    ("soul_sand", bx(Skill::Excavation, 4)),
    ("soul_soil", bx(Skill::Excavation, 4)),
    ("snow_block", bx(Skill::Excavation, 2)),
    // Farming: crops count only when grown
    ("wheat", crop(10, 7)),
    ("carrots", crop(10, 7)),
    ("potatoes", crop(10, 7)),
    ("beetroots", crop(10, 3)),
    ("nether_wart", crop(12, 3)),
    ("cocoa", crop(10, 2)),
    ("sweet_berry_bush", crop(6, 3)),
    ("torchflower_crop", crop(15, 1)),
    ("pitcher_crop", crop(15, 4)),
    ("melon", bx(Skill::Farming, 12)),
    ("pumpkin", bx(Skill::Farming, 12)),
    ("sugar_cane", bx(Skill::Farming, 4)),
    ("cactus", bx(Skill::Farming, 4)),
    ("bamboo", bx(Skill::Farming, 2)),
    ("kelp_plant", bx(Skill::Farming, 2)),
];

const LOG_WOODS: &[&str] = &[
    "oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak",
];

/// The XP a block break is worth, if any. `block` is a full id such as `minecraft:stone`.
pub fn block_xp(block: &str) -> Option<BlockXp> {
    let path = block.strip_prefix("minecraft:")?;
    if let Some((_, xp)) = EXACT.iter().find(|(id, _)| *id == path) {
        return Some(*xp);
    }
    // Natural logs and wood blocks (not stripped: players make those).
    for wood in LOG_WOODS {
        if path.strip_prefix(wood).is_some_and(|rest| rest == "_log" || rest == "_wood") {
            return Some(bx(Skill::Woodcutting, 8));
        }
    }
    None
}

/// Whether a crop at this `age` gives its XP.
pub fn crop_counts(xp: &BlockXp, age: Option<u32>) -> bool {
    match xp.mature_age {
        None => true,
        Some(mature) => age.is_some_and(|a| a >= mature),
    }
}

/// The combat skill a weapon trains, from the item held when the hit landed.
/// `None` item means an empty hand.
pub fn weapon_skill(item: Option<&str>) -> Option<Skill> {
    let Some(item) = item else {
        return Some(Skill::Unarmed);
    };
    let path = item.split_once(':').map_or(item, |(_, p)| p);
    if path.ends_with("_sword") || path.ends_with("longsword") || matches!(path, "dagger" | "scimitar" | "glaive" | "greatsword") {
        Some(Skill::Swords)
    } else if path.ends_with("_axe") || matches!(path, "battleaxe" | "warhammer") {
        Some(Skill::Axes)
    } else if path == "bow" || path == "crossbow" {
        Some(Skill::Archery)
    } else {
        None
    }
}

/// How much a target is worth to train on. Farm animals and harmless mobs are worth little, so
/// pens of cows don't become XP farms.
pub fn target_multiplier(entity: &str, is_enemy: bool) -> f64 {
    let path = entity.split_once(':').map_or(entity, |(_, p)| p);
    match path {
        "player" => 0.0,
        // A delve boss: lots of health, so each point counts for less than a vanilla mob's.
        "boss" => 1.5,
        "ender_dragon" | "wither" | "elder_guardian" | "warden" => 6.0,
        "creeper" | "witch" | "evoker" | "ravager" | "blaze" | "breeze" | "ghast" => 3.5,
        "enderman" | "vindicator" | "piglin_brute" | "wither_skeleton" | "guardian" => 3.0,
        "skeleton" | "stray" | "bogged" | "pillager" | "spider" | "cave_spider" => 2.5,
        "zombie" | "husk" | "drowned" | "zombie_villager" | "slime" | "magma_cube" => 2.0,
        "armor_stand" => 0.0,
        _ if is_enemy => 2.0,
        _ => 0.4,
    }
}

/// XP for dealing `damage` (half-hearts) to a target with the given multiplier. Damage past
/// the target's remaining health doesn't count. A zombie is worth about 40 XP, ten stone.
pub fn combat_xp(damage: f32, multiplier: f64) -> u64 {
    if !(damage.is_finite() && damage > 0.0) {
        return 0;
    }
    (damage as f64 * multiplier).round() as u64
}

/// The skill and XP a player earns for a hit they dealt.
///
/// `damage_type` is the hit's damage type (`minecraft:player_attack`, `minecraft:arrow`...),
/// `held` the item in the attacker's main hand when the hit was resolved.
pub fn hit_xp(
    damage_type: &str,
    held: Option<&str>,
    target: &str,
    target_is_enemy: bool,
    damage: f32,
) -> Option<(Skill, u64)> {
    let skill = match damage_type {
        "minecraft:arrow" => Skill::Archery,
        "minecraft:player_attack" => weapon_skill(held)?,
        _ => return None,
    };
    let xp = combat_xp(damage, target_multiplier(target, target_is_enemy));
    (xp > 0).then_some((skill, xp))
}

/// The skill and XP a player earns for surviving damage they took.
pub fn damage_taken_xp(damage_type: &str, damage: f32) -> Option<(Skill, u64)> {
    let (skill, xp) = match damage_type {
        "minecraft:fall" => (Skill::Acrobatics, fall_xp(damage)),
        "minecraft:mob_attack"
        | "minecraft:mob_attack_no_aggro"
        | "minecraft:player_attack"
        | "minecraft:arrow"
        | "minecraft:mob_projectile"
        | "minecraft:trident"
        | "minecraft:thrown"
        | "minecraft:explosion"
        | "minecraft:player_explosion"
        | "minecraft:sting"
        | "minecraft:sonic_boom"
        | "minecraft:fireball"
        | "minecraft:wither_skull" => (Skill::Defense, defense_xp(damage)),
        _ => return None,
    };
    (xp > 0).then_some((skill, xp))
}

/// Defense XP for surviving `damage` from an attack.
pub fn defense_xp(damage: f32) -> u64 {
    if !(damage.is_finite() && damage > 0.0) {
        return 0;
    }
    (damage as f64 * 6.0).round() as u64
}

/// Acrobatics XP for surviving a fall that dealt `damage`.
pub fn fall_xp(damage: f32) -> u64 {
    if !(damage.is_finite() && damage > 0.0) {
        return 0;
    }
    (damage as f64 * 12.0).round() as u64
}

/// Fishing XP for a catch, by the caught item's id.
pub fn fishing_xp(item: &str) -> u64 {
    let path = item.split_once(':').map_or(item, |(_, p)| p);
    match path {
        "cod" | "salmon" => 25,
        "tropical_fish" | "pufferfish" => 35,
        "enchanted_book" | "name_tag" | "saddle" | "nautilus_shell" | "bow" | "fishing_rod" => 60,
        _ => 12,
    }
}

/// Smithing XP for taking smelted output from a furnace.
pub fn smelting_xp(item: &str, count: u32) -> u64 {
    let path = item.split_once(':').map_or(item, |(_, p)| p);
    let each = match path {
        "netherite_scrap" => 40,
        "gold_ingot" | "diamond" | "emerald" | "lapis_lazuli" => 8,
        "iron_ingot" | "copper_ingot" => 5,
        _ if path.ends_with("_ingot") => 5,
        _ => 1,
    };
    each * count as u64
}

/// Alchemy XP for one brewed potion.
pub const BREW_XP: u64 = 20;
/// Taming XP for taming an animal.
pub fn taming_xp(entity: &str) -> u64 {
    let path = entity.split_once(':').map_or(entity, |(_, p)| p);
    match path {
        "wolf" | "cat" | "parrot" => 120,
        "horse" | "donkey" | "mule" | "llama" | "camel" => 150,
        _ => 80,
    }
}
/// Magic XP per point of mana spent.
pub fn magic_xp(mana_spent: f32) -> u64 {
    (mana_spent.max(0.0) as f64 * 0.6).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks() {
        assert_eq!(block_xp("minecraft:stone").unwrap().skill, Skill::Mining);
        assert_eq!(block_xp("minecraft:diamond_ore").unwrap().xp, 100);
        assert_eq!(block_xp("minecraft:oak_log").unwrap().skill, Skill::Woodcutting);
        assert_eq!(block_xp("minecraft:pale_oak_wood").unwrap().skill, Skill::Woodcutting);
        assert_eq!(block_xp("minecraft:stripped_oak_log"), None);
        assert_eq!(block_xp("minecraft:oak_planks"), None);
        assert_eq!(block_xp("minecraft:gravel").unwrap().skill, Skill::Excavation);
        assert_eq!(block_xp("othermod:stone"), None);
        assert_eq!(block_xp("stone"), None);
    }

    #[test]
    fn crops_need_maturity() {
        let wheat = block_xp("minecraft:wheat").unwrap();
        assert!(!crop_counts(&wheat, Some(3)));
        assert!(!crop_counts(&wheat, None));
        assert!(crop_counts(&wheat, Some(7)));
        let melon = block_xp("minecraft:melon").unwrap();
        assert!(crop_counts(&melon, None));
    }

    #[test]
    fn weapons() {
        assert_eq!(weapon_skill(None), Some(Skill::Unarmed));
        assert_eq!(weapon_skill(Some("minecraft:diamond_sword")), Some(Skill::Swords));
        assert_eq!(weapon_skill(Some("minecraft:iron_axe")), Some(Skill::Axes));
        assert_eq!(weapon_skill(Some("minecraft:bow")), Some(Skill::Archery));
        assert_eq!(weapon_skill(Some("rpg:iron_longsword")), Some(Skill::Swords));
        assert_eq!(weapon_skill(Some("rpg:glaive")), Some(Skill::Swords));
        assert_eq!(weapon_skill(Some("rpg:warhammer")), Some(Skill::Axes));
        assert_eq!(weapon_skill(Some("minecraft:stick")), None);
    }

    #[test]
    fn combat_values() {
        assert_eq!(combat_xp(5.0, target_multiplier("minecraft:zombie", true)), 10);
        assert_eq!(combat_xp(10.0, target_multiplier("rpg:boss", true)), 15);
        assert_eq!(combat_xp(5.0, target_multiplier("minecraft:player", false)), 0);
        assert_eq!(combat_xp(f32::NAN, 2.0), 0);
        assert_eq!(combat_xp(-1.0, 2.0), 0);
        assert!(target_multiplier("minecraft:cow", false) < 1.0);
        assert_eq!(target_multiplier("mymod:wraith", true), 2.0);
    }

    #[test]
    fn hits_and_damage_taken() {
        let melee = hit_xp("minecraft:player_attack", Some("minecraft:iron_sword"), "minecraft:zombie", true, 5.0);
        assert_eq!(melee, Some((Skill::Swords, 10)));
        let fist = hit_xp("minecraft:player_attack", None, "minecraft:zombie", true, 1.0);
        assert_eq!(fist.map(|h| h.0), Some(Skill::Unarmed));
        assert_eq!(hit_xp("minecraft:arrow", Some("minecraft:bow"), "minecraft:skeleton", true, 4.0).unwrap().0, Skill::Archery);
        assert_eq!(hit_xp("minecraft:player_attack", Some("minecraft:stick"), "minecraft:zombie", true, 4.0), None);
        assert_eq!(hit_xp("minecraft:magic", None, "minecraft:zombie", true, 4.0), None);
        assert_eq!(hit_xp("minecraft:player_attack", None, "minecraft:player", false, 4.0), None);

        assert_eq!(damage_taken_xp("minecraft:fall", 3.0), Some((Skill::Acrobatics, 36)));
        assert_eq!(damage_taken_xp("minecraft:mob_attack", 2.0), Some((Skill::Defense, 12)));
        assert_eq!(damage_taken_xp("minecraft:starve", 2.0), None);
    }
}
