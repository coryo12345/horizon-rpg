//! Gear with rarity and affixes: "Keen Iron Sword of the Bear".
//!
//! A [`Gear`] is a base item (a vanilla weapon or armour piece, or one of the mod's wands and
//! staves), a [`Rarity`], an item level, and [`Affix`]es rolled from tables. Affixes either map
//! to vanilla attributes (the adapter writes them as attribute modifiers, together with the
//! base item's own stats, which a modifier list replaces) or to the mod's own stats
//! ([`GearStats`]: spell power, mana, skill XP), which the adapter reads from worn gear.
pub mod arts;
pub mod forge;
pub mod sets;

use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};
use crate::rpg::util::rng::Rng;
pub use forge::Imbue;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub const ALL: [Rarity; 5] = [Rarity::Common, Rarity::Uncommon, Rarity::Rare, Rarity::Epic, Rarity::Legendary];

    pub const fn name(self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Uncommon => "Uncommon",
            Rarity::Rare => "Rare",
            Rarity::Epic => "Epic",
            Rarity::Legendary => "Legendary",
        }
    }

    /// Text colour (RGB).
    pub const fn color(self) -> u32 {
        match self {
            Rarity::Common => 0xE0E0E0,
            Rarity::Uncommon => 0x5FD35F,
            Rarity::Rare => 0x4A8CFF,
            Rarity::Epic => 0xB45AF2,
            Rarity::Legendary => 0xFF9A2E,
        }
    }

    /// How many affixes gear of this rarity rolls.
    pub const fn affixes(self) -> usize {
        match self {
            Rarity::Common => 0,
            Rarity::Uncommon => 1,
            Rarity::Rare => 2,
            Rarity::Epic => 3,
            Rarity::Legendary => 4,
        }
    }

    /// Rolls a rarity; `luck` (0 = ordinary, 1 = a boss) shifts the odds upward.
    pub fn roll(rng: &mut Rng, luck: f64) -> Rarity {
        let l = luck.clamp(0.0, 2.0);
        let weights = [50.0 * (1.0 - l * 0.45).max(0.05), 30.0, 14.0 + l * 12.0, 5.0 + l * 8.0, 1.0 + l * 3.0];
        Rarity::ALL[rng.weighted_index(&weights).unwrap_or(0)]
    }

    fn tag(self) -> u8 {
        self as u8
    }

    fn from_tag(t: u8) -> Option<Self> {
        Rarity::ALL.get(t as usize).copied()
    }
}

/// Where a piece of gear is worn or held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    MainHand,
    Head,
    Chest,
    Legs,
    Feet,
}

impl Slot {
    /// The vanilla equipment slot group name.
    pub const fn group(self) -> &'static str {
        match self {
            Slot::MainHand => "mainhand",
            Slot::Head => "head",
            Slot::Chest => "chest",
            Slot::Legs => "legs",
            Slot::Feet => "feet",
        }
    }
}

/// What a base item is, for which affixes suit it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Melee,
    Ranged,
    Focus,
    Armor,
}

/// A base item and its own stats.
#[derive(Clone, Copy, Debug)]
pub struct Base {
    pub id: &'static str,
    pub name: &'static str,
    pub class: Class,
    pub slot: Slot,
    /// Attack damage bonus over the player's base 1 (melee), armour points (armour).
    pub power: f32,
    /// Attack speed modifier (melee), armour toughness (armour).
    pub speed: f32,
    /// Roughly the item level it belongs to.
    pub level: u32,
}

macro_rules! bases {
    ($($id:literal, $name:literal, $class:ident, $slot:ident, $power:expr, $speed:expr, $level:expr;)*) => {
        pub const BASES: &[Base] = &[$(Base { id: $id, name: $name, class: Class::$class, slot: Slot::$slot, power: $power, speed: $speed, level: $level }),*];
    };
}

// Vanilla stats: swords and axes from the wiki's attribute tables (attack damage over the base
// 1, attack speed over the base 4); armour points and toughness per piece.
bases! {
    "minecraft:stone_sword", "Stone Sword", Melee, MainHand, 4.0, -2.4, 1;
    "minecraft:iron_sword", "Iron Sword", Melee, MainHand, 5.0, -2.4, 10;
    "minecraft:diamond_sword", "Diamond Sword", Melee, MainHand, 6.0, -2.4, 25;
    "minecraft:netherite_sword", "Netherite Sword", Melee, MainHand, 7.0, -2.4, 40;
    "minecraft:iron_axe", "Iron Axe", Melee, MainHand, 8.0, -3.1, 10;
    "minecraft:diamond_axe", "Diamond Axe", Melee, MainHand, 8.0, -3.0, 25;
    "minecraft:bow", "Bow", Ranged, MainHand, 0.0, 0.0, 1;
    "minecraft:crossbow", "Crossbow", Ranged, MainHand, 0.0, 0.0, 10;
    "rpg:wand", "Wand", Focus, MainHand, 1.0, -2.0, 1;
    "rpg:staff", "Staff", Focus, MainHand, 3.0, -3.0, 15;
    "minecraft:leather_helmet", "Leather Cap", Armor, Head, 1.0, 0.0, 1;
    "minecraft:leather_chestplate", "Leather Tunic", Armor, Chest, 3.0, 0.0, 1;
    "minecraft:leather_leggings", "Leather Trousers", Armor, Legs, 2.0, 0.0, 1;
    "minecraft:leather_boots", "Leather Boots", Armor, Feet, 1.0, 0.0, 1;
    "minecraft:chainmail_helmet", "Chain Coif", Armor, Head, 2.0, 0.0, 8;
    "minecraft:chainmail_chestplate", "Chain Hauberk", Armor, Chest, 5.0, 0.0, 8;
    "minecraft:iron_helmet", "Iron Helmet", Armor, Head, 2.0, 0.0, 12;
    "minecraft:iron_chestplate", "Iron Chestplate", Armor, Chest, 6.0, 0.0, 12;
    "minecraft:iron_leggings", "Iron Greaves", Armor, Legs, 5.0, 0.0, 12;
    "minecraft:iron_boots", "Iron Boots", Armor, Feet, 2.0, 0.0, 12;
    "minecraft:diamond_helmet", "Diamond Helm", Armor, Head, 3.0, 2.0, 30;
    "minecraft:diamond_chestplate", "Diamond Breastplate", Armor, Chest, 8.0, 2.0, 30;
    "minecraft:diamond_leggings", "Diamond Greaves", Armor, Legs, 6.0, 2.0, 30;
    "minecraft:diamond_boots", "Diamond Boots", Armor, Feet, 3.0, 2.0, 30;
    // The mod's own weapons, each with an art (see `arts`).
    "rpg:dagger", "Dagger", Melee, MainHand, 3.0, -1.2, 3;
    "rpg:scimitar", "Scimitar", Melee, MainHand, 5.0, -2.0, 14;
    "rpg:battleaxe", "Battleaxe", Melee, MainHand, 9.0, -3.1, 18;
    "rpg:glaive", "Glaive", Melee, MainHand, 6.5, -2.8, 22;
    "rpg:greatsword", "Greatsword", Melee, MainHand, 9.0, -3.2, 30;
    "rpg:warhammer", "Warhammer", Melee, MainHand, 11.0, -3.4, 36;
    // The mod's own armour sets (see `sets`).
    "rpg:arcanist_helmet", "Arcanist's Hood", Armor, Head, 1.0, 0.0, 12;
    "rpg:arcanist_chestplate", "Arcanist's Robe", Armor, Chest, 4.0, 0.0, 12;
    "rpg:arcanist_leggings", "Arcanist's Skirts", Armor, Legs, 3.0, 0.0, 12;
    "rpg:arcanist_boots", "Arcanist's Slippers", Armor, Feet, 1.0, 0.0, 12;
    "rpg:warden_helmet", "Warden's Helm", Armor, Head, 3.0, 1.0, 18;
    "rpg:warden_chestplate", "Warden's Cuirass", Armor, Chest, 7.0, 1.0, 18;
    "rpg:warden_leggings", "Warden's Tassets", Armor, Legs, 5.0, 1.0, 18;
    "rpg:warden_boots", "Warden's Sabatons", Armor, Feet, 2.0, 1.0, 18;
    "rpg:nightstalker_helmet", "Nightstalker's Mask", Armor, Head, 2.0, 0.0, 22;
    "rpg:nightstalker_chestplate", "Nightstalker's Jerkin", Armor, Chest, 6.0, 0.0, 22;
    "rpg:nightstalker_leggings", "Nightstalker's Breeches", Armor, Legs, 5.0, 0.0, 22;
    "rpg:nightstalker_boots", "Nightstalker's Treads", Armor, Feet, 2.0, 0.0, 22;
    "rpg:dragonscale_helmet", "Dragonscale Helm", Armor, Head, 3.0, 3.0, 35;
    "rpg:dragonscale_chestplate", "Dragonscale Hauberk", Armor, Chest, 8.0, 3.0, 35;
    "rpg:dragonscale_leggings", "Dragonscale Greaves", Armor, Legs, 6.0, 3.0, 35;
    "rpg:dragonscale_boots", "Dragonscale Boots", Armor, Feet, 3.0, 3.0, 35;
}

pub fn base(id: &str) -> Option<&'static Base> {
    BASES.iter().find(|b| b.id == id)
}

/// What an affix does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AffixKind {
    /// + attack damage.
    Damage,
    /// × attack speed.
    AttackSpeed,
    /// + armour.
    Armor,
    /// + max health.
    Health,
    /// × movement speed.
    Speed,
    /// + knockback resistance.
    Steadfast,
    /// + luck.
    Luck,
    /// × spell power (the mod's).
    SpellPower,
    /// + max mana (the mod's).
    Mana,
    /// × mana regeneration (the mod's).
    ManaRegen,
    /// × skill XP (the mod's).
    Wisdom,
}

impl AffixKind {
    pub const ALL: [AffixKind; 11] = [
        AffixKind::Damage,
        AffixKind::AttackSpeed,
        AffixKind::Armor,
        AffixKind::Health,
        AffixKind::Speed,
        AffixKind::Steadfast,
        AffixKind::Luck,
        AffixKind::SpellPower,
        AffixKind::Mana,
        AffixKind::ManaRegen,
        AffixKind::Wisdom,
    ];

    /// Which classes may roll it, and its weight.
    fn weight(self, class: Class) -> f64 {
        use AffixKind::*;
        match (self, class) {
            (Damage, Class::Melee) => 4.0,
            (Damage, Class::Ranged) => 1.0,
            (AttackSpeed, Class::Melee) => 2.0,
            (Armor, Class::Armor) => 4.0,
            (Health, Class::Armor) => 3.0,
            (Health, _) => 1.0,
            (Speed, Class::Armor) => 1.5,
            (Speed, _) => 0.7,
            (Steadfast, Class::Armor | Class::Melee) => 1.0,
            (Luck, _) => 0.6,
            (SpellPower, Class::Focus) => 5.0,
            (SpellPower, Class::Armor) => 1.0,
            (Mana, Class::Focus) => 3.0,
            (Mana, Class::Armor) => 1.5,
            (ManaRegen, Class::Focus | Class::Armor) => 1.5,
            (Wisdom, _) => 0.8,
            _ => 0.0,
        }
    }

    /// The vanilla attribute and operation it writes, if any.
    pub const fn attribute(self) -> Option<(&'static str, Operation)> {
        match self {
            AffixKind::Damage => Some(("minecraft:attack_damage", Operation::Add)),
            AffixKind::AttackSpeed => Some(("minecraft:attack_speed", Operation::MultiplyBase)),
            AffixKind::Armor => Some(("minecraft:armor", Operation::Add)),
            AffixKind::Health => Some(("minecraft:max_health", Operation::Add)),
            AffixKind::Speed => Some(("minecraft:movement_speed", Operation::MultiplyBase)),
            AffixKind::Steadfast => Some(("minecraft:knockback_resistance", Operation::Add)),
            AffixKind::Luck => Some(("minecraft:luck", Operation::Add)),
            _ => None,
        }
    }

    /// The value at item level `level`, before the roll's ±20%.
    pub fn magnitude(self, level: u32) -> f32 {
        let l = level.clamp(1, 60) as f32;
        match self {
            AffixKind::Damage => 0.5 + l * 0.06,
            AffixKind::AttackSpeed => 0.04 + l * 0.002,
            AffixKind::Armor => 0.5 + l * 0.04,
            AffixKind::Health => 1.0 + l * 0.08,
            AffixKind::Speed => 0.02 + l * 0.0008,
            AffixKind::Steadfast => 0.05 + l * 0.002,
            AffixKind::Luck => 0.5 + l * 0.03,
            AffixKind::SpellPower => 0.05 + l * 0.004,
            AffixKind::Mana => 8.0 + l * 0.8,
            AffixKind::ManaRegen => 0.08 + l * 0.004,
            AffixKind::Wisdom => 0.03 + l * 0.0015,
        }
    }

    /// Words for an affix: a prefix (for the first) and a suffix (for the second).
    fn words(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            AffixKind::Damage => (&["Keen", "Brutal", "Vicious", "Honed"], &["of Slaying", "of the Wolf", "of Ruin"]),
            AffixKind::AttackSpeed => (&["Swift", "Quick", "Darting"], &["of Haste", "of the Falcon"]),
            AffixKind::Armor => (&["Sturdy", "Reinforced", "Stalwart"], &["of the Turtle", "of Warding", "of the Bulwark"]),
            AffixKind::Health => (&["Hale", "Vital", "Robust"], &["of the Bear", "of Life", "of Vigour"]),
            AffixKind::Speed => (&["Fleet", "Nimble", "Light"], &["of the Hare", "of the Wind"]),
            AffixKind::Steadfast => (&["Steadfast", "Rooted", "Unyielding"], &["of the Mountain", "of the Oak"]),
            AffixKind::Luck => (&["Lucky", "Charmed", "Blessed"], &["of Fortune", "of the Clover"]),
            AffixKind::SpellPower => (&["Arcane", "Runed", "Empowered", "Emberforged"], &["of the Owl", "of Sorcery", "of the Magi"]),
            AffixKind::Mana => (&["Mystic", "Glowing", "Attuned"], &["of the Well", "of Insight"]),
            AffixKind::ManaRegen => (&["Flowing", "Tidal", "Resonant"], &["of the Spring", "of Renewal"]),
            AffixKind::Wisdom => (&["Learned", "Sage", "Studious"], &["of the Scholar", "of Wisdom"]),
        }
    }

    /// "+2.4 Attack Damage", "+12% Spell Power".
    pub fn describe(self, v: f32) -> String {
        match self {
            AffixKind::Damage => format!("+{v:.1} Attack Damage"),
            AffixKind::AttackSpeed => format!("+{:.0}% Attack Speed", v * 100.0),
            AffixKind::Armor => format!("+{v:.1} Armor"),
            AffixKind::Health => format!("+{v:.1} Max Health"),
            AffixKind::Speed => format!("+{:.0}% Movement Speed", v * 100.0),
            AffixKind::Steadfast => format!("+{:.0}% Knockback Resistance", v * 100.0),
            AffixKind::Luck => format!("+{v:.1} Luck"),
            AffixKind::SpellPower => format!("+{:.0}% Spell Power", v * 100.0),
            AffixKind::Mana => format!("+{v:.0} Max Mana"),
            AffixKind::ManaRegen => format!("+{:.0}% Mana Regeneration", v * 100.0),
            AffixKind::Wisdom => format!("+{:.0}% Skill XP", v * 100.0),
        }
    }

    fn tag(self) -> u8 {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8
    }
}

/// How an attribute modifier combines (vanilla's operations).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Add,
    MultiplyBase,
}

impl Operation {
    pub const fn name(self) -> &'static str {
        match self {
            Operation::Add => "add_value",
            Operation::MultiplyBase => "add_multiplied_base",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affix {
    pub kind: AffixKind,
    pub value: f32,
}

/// A generated piece of gear.
#[derive(Clone, Debug, PartialEq)]
pub struct Gear {
    pub base: &'static str,
    pub rarity: Rarity,
    pub level: u32,
    pub affixes: Vec<Affix>,
    pub name: String,
    /// Steps of honing at the forge (0–5): the "+N" on its name.
    pub honed: u8,
    /// An element a smith worked into a weapon.
    pub imbue: Option<Imbue>,
}

/// One attribute modifier to write on the item.
#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub attribute: &'static str,
    pub id: String,
    pub amount: f64,
    pub operation: Operation,
    pub slot: &'static str,
}

impl Gear {
    /// Rolls gear on `base` at item `level`.
    pub fn roll(base: &'static Base, rarity: Rarity, level: u32, rng: &mut Rng) -> Gear {
        let mut affixes: Vec<Affix> = Vec::new();
        let mut kinds: Vec<AffixKind> = AffixKind::ALL.iter().copied().filter(|k| k.weight(base.class) > 0.0).collect();
        // Rarer gear rolls closer to the top of the range.
        let floor = 0.8 + rarity.tag() as f32 * 0.05;
        for _ in 0..rarity.affixes() {
            let weights: Vec<f64> = kinds.iter().map(|k| k.weight(base.class)).collect();
            let Some(i) = rng.weighted_index(&weights) else { break };
            let kind = kinds.remove(i);
            let roll = floor + rng.f32() * (1.2 - floor);
            affixes.push(Affix { kind, value: kind.magnitude(level) * roll });
        }
        let name = name(base, &affixes, rarity, rng);
        Gear { base: base.id, rarity, level, affixes, name, honed: 0, imbue: None }
    }

    /// Plain gear: a base item as a smith would see it (no affixes), to hone or imbue.
    pub fn plain(base: &'static Base) -> Gear {
        Gear { base: base.id, rarity: Rarity::Common, level: base.level.max(1), affixes: Vec::new(), name: base.name.into(), honed: 0, imbue: None }
    }

    /// Its name as shown: with "+N" once honed.
    pub fn display_name(&self) -> String {
        if self.honed > 0 { format!("{} +{}", self.name, self.honed) } else { self.name.clone() }
    }

    /// How much honing multiplies base stats, and affixes.
    fn hone_factors(&self) -> (f32, f32) {
        let h = self.honed.min(forge::MAX_HONE) as f32;
        (1.0 + forge::HONE_BASE * h, 1.0 + forge::HONE_AFFIX * h)
    }

    /// Rolls a random piece for a drop: a base near `level`, a rarity from `luck`.
    pub fn random(level: u32, luck: f64, rng: &mut Rng) -> Gear {
        let fitting: Vec<&'static Base> = BASES.iter().filter(|b| b.level <= level + 5).collect();
        let base = rng.weighted(&fitting, |b| 1.0 + b.level as f64 / (level as f64 + 1.0)).copied().unwrap_or(&BASES[0]);
        let rarity = Rarity::roll(rng, luck);
        Gear::roll(base, rarity, level, rng)
    }

    pub fn base_info(&self) -> Option<&'static Base> {
        base(self.base)
    }

    /// Every attribute modifier the item carries: its base stats, then its affixes.
    pub fn modifiers(&self) -> Vec<Modifier> {
        let Some(b) = self.base_info() else { return Vec::new() };
        let slot = b.slot.group();
        let (base_mult, affix_mult) = self.hone_factors();
        let b = &Base { power: b.power * base_mult, speed: if b.class == Class::Armor { b.speed * base_mult } else { b.speed }, ..*b };
        let mut out = Vec::new();
        let mut m = |attribute: &'static str, id: &str, amount: f64, operation: Operation| {
            out.push(Modifier { attribute, id: format!("rpg:{id}"), amount, operation, slot });
        };
        match b.class {
            Class::Melee | Class::Focus => {
                // The vanilla ids, so the tooltip shows them as the weapon's own stats.
                out_base(&mut m, b);
                if let Some(reach) = arts::Art::of(b.id).map(|a| a.reach()).filter(|r| *r != 0.0) {
                    m("minecraft:entity_interaction_range", "reach", reach as f64, Operation::Add);
                }
            }
            Class::Armor => {
                m("minecraft:armor", &format!("armor.{}", slot), b.power as f64, Operation::Add);
                if b.speed > 0.0 {
                    m("minecraft:armor_toughness", &format!("toughness.{}", slot), b.speed as f64, Operation::Add);
                }
            }
            Class::Ranged => {}
        }
        for (i, a) in self.affixes.iter().enumerate() {
            if let Some((attribute, op)) = a.kind.attribute() {
                m(attribute, &format!("affix{i}.{}", slot), (a.value * affix_mult) as f64, op);
            }
        }
        out
    }

    /// The mod's own stats this piece gives.
    pub fn stats(&self) -> GearStats {
        let mut s = GearStats { imbue: self.imbue, art: arts::Art::of(self.base), ..GearStats::default() };
        let (base_mult, affix_mult) = self.hone_factors();
        for a in &self.affixes {
            let v = a.value * affix_mult;
            match a.kind {
                AffixKind::SpellPower => s.spell_power += v,
                AffixKind::Mana => s.mana += v,
                AffixKind::ManaRegen => s.mana_regen += v,
                AffixKind::Wisdom => s.xp_bonus += v,
                _ => {}
            }
        }
        if let Some(b) = self.base_info()
            && b.class == Class::Focus
        {
            // A focus channels spells even plain: a staff more than a wand.
            s.spell_power += (if b.id == "rpg:staff" { 0.15 } else { 0.08 }) * base_mult;
        }
        s
    }

    /// Tooltip lines (after the name): rarity and level, then each affix.
    pub fn lore(&self) -> Vec<String> {
        let mut out = vec![format!("{} · Item Level {}", self.rarity.name(), self.level)];
        if let Some(art) = arts::Art::of(self.base) {
            out.push(art.describe().into());
        }
        if let Some(set) = sets::ArmourSet::of(self.base) {
            out.push(format!("{}. {}", set.name(), set.describe()));
        }
        let (_, affix_mult) = self.hone_factors();
        out.extend(self.affixes.iter().map(|a| a.kind.describe(a.value * affix_mult)));
        if self.honed > 0 {
            out.push(format!("Honed +{} (+{:.0}% base stats)", self.honed, forge::HONE_BASE * 100.0 * self.honed as f32));
        }
        if let Some(i) = self.imbue {
            out.push(format!("{} imbued: {}", i.name(), i.describe()));
        }
        let s = self.stats();
        if let Some(b) = self.base_info()
            && b.class == Class::Focus
        {
            out.push(format!("Channels spells: +{:.0}% Spell Power total", s.spell_power * 100.0));
        }
        out
    }
}

fn out_base(m: &mut impl FnMut(&'static str, &str, f64, Operation), b: &Base) {
    m("minecraft:attack_damage", "base_attack_damage", b.power as f64, Operation::Add);
    m("minecraft:attack_speed", "base_attack_speed", b.speed as f64, Operation::Add);
}

fn name(base: &Base, affixes: &[Affix], rarity: Rarity, rng: &mut Rng) -> String {
    let mut name = base.name.to_string();
    if let Some(a) = affixes.first() {
        let (pre, _) = a.kind.words();
        name = format!("{} {name}", rng.pick(pre).copied().unwrap_or(""));
    }
    if let Some(a) = affixes.get(1) {
        let (_, suf) = a.kind.words();
        name = format!("{name} {}", rng.pick(suf).copied().unwrap_or(""));
    }
    if rarity == Rarity::Legendary {
        const TITLES: [&str; 8] = ["Dawnbreaker", "Oathkeeper", "Nightfall", "Stormcaller", "Heartseeker", "Grimward", "Sunder", "Whisper"];
        name = format!("{}, {name}", rng.pick(&TITLES).copied().unwrap_or("Relic"));
    }
    name
}

/// The mod's stats from everything a player wears and holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GearStats {
    /// Multiplier bonus: 0.2 = +20% spell power.
    pub spell_power: f32,
    pub mana: f32,
    pub mana_regen: f32,
    pub xp_bonus: f32,
    /// The held weapon's element.
    pub imbue: Option<Imbue>,
    /// The held weapon's art.
    pub art: Option<arts::Art>,
}

impl GearStats {
    pub fn add(&mut self, o: GearStats) {
        self.spell_power += o.spell_power;
        self.mana += o.mana;
        self.mana_regen += o.mana_regen;
        self.xp_bonus += o.xp_bonus;
        self.imbue = self.imbue.or(o.imbue);
        self.art = self.art.or(o.art);
    }
}

impl Codec for Gear {
    fn encode(&self, w: &mut Writer) {
        w.str(self.base);
        w.u8(self.rarity.tag());
        w.varint(self.level as u64);
        w.str(&self.name);
        w.varint(self.affixes.len() as u64);
        for a in &self.affixes {
            w.u8(a.kind.tag());
            w.f32(a.value);
        }
        // Added later: gear made before ends here.
        w.u8(self.honed);
        w.u8(self.imbue.map_or(u8::MAX, Imbue::tag));
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let base_id = r.str()?;
        let base = base(&base_id).ok_or(DecodeError::Invalid("gear base"))?.id;
        let rarity = Rarity::from_tag(r.u8()?).ok_or(DecodeError::Invalid("rarity"))?;
        let level = r.varint()? as u32;
        let name = r.str()?;
        let n = r.varint()?.min(8);
        let mut affixes = Vec::new();
        for _ in 0..n {
            let kind = *AffixKind::ALL.get(r.u8()? as usize).ok_or(DecodeError::Invalid("affix"))?;
            affixes.push(Affix { kind, value: r.f32()? });
        }
        let (mut honed, mut imbue) = (0, None);
        if !r.is_empty() {
            honed = r.u8()?.min(forge::MAX_HONE);
            imbue = Imbue::from_tag(r.u8()?);
        }
        Ok(Gear { base, rarity, level, affixes, name, honed, imbue })
    }
}

/// Text form for an item's custom data (hex of the codec bytes).
pub fn to_hex(g: &Gear) -> String {
    g.to_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn from_hex(s: &str) -> Option<Gear> {
    if s.len() % 2 != 0 {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect();
    Gear::from_bytes(&bytes?).ok()
}

/// The item level of loot found at a distance from the world's centre (danger grows outward).
pub fn level_at(distance: f64) -> u32 {
    (1.0 + distance / 120.0).min(50.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_rolls_and_roundtrips() {
        let mut rng = Rng::new(9);
        let mut legendary = false;
        for i in 0..400 {
            let g = Gear::random(1 + i % 40, (i % 3) as f64 * 0.5, &mut rng);
            assert_eq!(g.affixes.len(), g.rarity.affixes());
            let kinds: std::collections::HashSet<_> = g.affixes.iter().map(|a| a.kind).collect();
            assert_eq!(kinds.len(), g.affixes.len(), "no repeated affix");
            assert_eq!(from_hex(&to_hex(&g)), Some(g.clone()));
            assert!(!g.name.is_empty() && !g.name.contains("  "), "{}", g.name);
            legendary |= g.rarity == Rarity::Legendary;
            let b = g.base_info().unwrap();
            for a in &g.affixes {
                assert!(a.kind.weight(b.class) > 0.0, "{:?} on {:?}", a.kind, b.class);
                assert!(a.value > 0.0);
            }
            let mods = g.modifiers();
            if b.class == Class::Melee {
                assert!(mods.iter().any(|m| m.attribute == "minecraft:attack_damage" && m.amount == b.power as f64));
            }
            let ids: std::collections::HashSet<_> = mods.iter().map(|m| (m.attribute, m.id.clone())).collect();
            assert_eq!(ids.len(), mods.len(), "modifier ids are unique per attribute");
        }
        assert!(legendary);
    }

    #[test]
    fn luck_raises_rarity() {
        let mut rng = Rng::new(3);
        let avg = |luck: f64, rng: &mut Rng| (0..2000).map(|_| Rarity::roll(rng, luck).tag() as f64).sum::<f64>() / 2000.0;
        assert!(avg(1.0, &mut rng) > avg(0.0, &mut rng) + 0.4);
    }

    #[test]
    fn staves_channel_spells() {
        let staff = base("rpg:staff").unwrap();
        let g = Gear::roll(staff, Rarity::Common, 10, &mut Rng::new(1));
        assert!(g.stats().spell_power >= 0.15);
        assert!(g.lore().iter().any(|l| l.contains("Spell Power")));
    }
}
