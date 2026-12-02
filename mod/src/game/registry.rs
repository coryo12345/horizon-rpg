//! Lookups resolved once at startup: hooks whose hosts can't name registry entries, and keys
//! that can only be requested from the `Registrar`.
use crate::rpg::abilities::Ability;
use crate::rpg::magic::{School, Spell};
use crate::rpg::skills::{Skill, combat, sources};
use mod_api::{EffectKey, ItemKey, ParticleKey, Registrar};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The riding whistle item.
pub const WHISTLE: &str = "rpg:whistle";

/// A shard of the Hollow Crown (the main story's keepsake).
pub const CROWN_SHARD: &str = "rpg:crown_shard";

/// Status effects the mod applies.
pub struct Effects {
    pub haste: EffectKey,
    pub strength: EffectKey,
    pub speed: EffectKey,
    pub resistance: EffectKey,
    pub absorption: EffectKey,
    pub slowness: EffectKey,
    pub weakness: EffectKey,
    pub wither: EffectKey,
    pub poison: EffectKey,
    pub regeneration: EffectKey,
    pub glowing: EffectKey,
    pub invisibility: EffectKey,
    pub fire_resistance: EffectKey,
    pub luck: EffectKey,
    pub slow_falling: EffectKey,
    pub blindness: EffectKey,
}

/// Particles the mod sends.
pub struct Particles {
    pub cloud: ParticleKey,
    pub poof: ParticleKey,
    pub crit: ParticleKey,
    pub sweep: ParticleKey,
    pub happy: ParticleKey,
    pub enchant: ParticleKey,
    pub angry: ParticleKey,
    pub flame: ParticleKey,
    pub snowflake: ParticleKey,
    pub spark: ParticleKey,
    pub heart: ParticleKey,
    pub witch: ParticleKey,
    pub portal: ParticleKey,
    pub end_rod: ParticleKey,
    pub soul: ParticleKey,
    pub smoke: ParticleKey,
    pub explosion: ParticleKey,
    pub lava: ParticleKey,
    pub large_smoke: ParticleKey,
    pub note: ParticleKey,
}

struct Keys {
    weapons: HashMap<ItemKey, Skill>,
    skill_icons: Vec<ItemKey>,
    ability_icons: Vec<ItemKey>,
    spell_icons: Vec<ItemKey>,
    tomes: Vec<ItemKey>,
    /// Effects named by id at run time (shrine blessings).
    named_effects: HashMap<String, EffectKey>,
    /// Items the mod names by id at run time (trade goods, coins), for drawing their icons.
    items: HashMap<String, ItemKey>,
    effects: Effects,
    particles: Particles,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

/// Called from `Hooks::register`.
pub fn register(r: &mut dyn Registrar) {
    let mut weapons = HashMap::new();
    for id in combat::vanilla_weapon_ids() {
        if let Some(skill) = sources::weapon_skill(Some(&id)) {
            weapons.insert(r.item_key(&id), skill);
        }
    }
    let skill_icons = Skill::ALL.iter().map(|s| r.item_key(s.icon_item())).collect();
    let ability_icons = Ability::ALL.iter().map(|a| r.item_key(a.icon_item())).collect();
    let effects = Effects {
        haste: r.effect_key("minecraft:haste"),
        strength: r.effect_key("minecraft:strength"),
        speed: r.effect_key("minecraft:speed"),
        resistance: r.effect_key("minecraft:resistance"),
        absorption: r.effect_key("minecraft:absorption"),
        slowness: r.effect_key("minecraft:slowness"),
        weakness: r.effect_key("minecraft:weakness"),
        wither: r.effect_key("minecraft:wither"),
        poison: r.effect_key("minecraft:poison"),
        regeneration: r.effect_key("minecraft:regeneration"),
        glowing: r.effect_key("minecraft:glowing"),
        invisibility: r.effect_key("minecraft:invisibility"),
        fire_resistance: r.effect_key("minecraft:fire_resistance"),
        luck: r.effect_key("minecraft:luck"),
        slow_falling: r.effect_key("minecraft:slow_falling"),
        blindness: r.effect_key("minecraft:blindness"),
    };
    let particles = Particles {
        cloud: r.particle_key("minecraft:cloud"),
        poof: r.particle_key("minecraft:poof"),
        crit: r.particle_key("minecraft:crit"),
        sweep: r.particle_key("minecraft:sweep_attack"),
        happy: r.particle_key("minecraft:happy_villager"),
        enchant: r.particle_key("minecraft:enchant"),
        angry: r.particle_key("minecraft:angry_villager"),
        flame: r.particle_key("minecraft:flame"),
        snowflake: r.particle_key("minecraft:snowflake"),
        spark: r.particle_key("minecraft:electric_spark"),
        heart: r.particle_key("minecraft:heart"),
        witch: r.particle_key("minecraft:witch"),
        portal: r.particle_key("minecraft:portal"),
        end_rod: r.particle_key("minecraft:end_rod"),
        soul: r.particle_key("minecraft:soul"),
        smoke: r.particle_key("minecraft:large_smoke"),
        explosion: r.particle_key("minecraft:explosion"),
        lava: r.particle_key("minecraft:lava"),
        large_smoke: r.particle_key("minecraft:large_smoke"),
        note: r.particle_key("minecraft:note"),
    };
    let spell_icons = Spell::ALL.iter().map(|s| r.item_key(s.icon_item())).collect();
    let tomes = School::ALL.iter().map(|s| r.item_key(&s.tome_item())).collect();
    let mut items = HashMap::new();
    let ids = crate::rpg::economy::ITEMS.iter().map(|i| i.id).chain(crate::rpg::economy::COINS.iter().map(|(id, _)| *id));
    let extra = [WHISTLE, CROWN_SHARD, "minecraft:paper", "minecraft:writable_book", "minecraft:compass", "minecraft:blaze_powder", "minecraft:enchanted_book", "minecraft:map", "minecraft:filled_map"];
    for id in ids.chain(extra) {
        items.insert(id.to_string(), r.item_key(id));
    }
    for a in crate::rpg::artifacts::Artifact::ALL {
        items.insert(a.item(), r.item_key(&a.item()));
    }
    let mut named_effects = HashMap::new();
    for b in crate::rpg::trial::Blessing::ALL {
        for (id, _) in b.effects() {
            named_effects.insert(id.to_string(), r.effect_key(id));
        }
    }
    let _ = KEYS.set(Keys { weapons, skill_icons, ability_icons, spell_icons, tomes, named_effects, items, effects, particles });
}

/// The combat skill an item trains, if it's a known weapon.
pub fn weapon_skill(item: ItemKey) -> Option<Skill> {
    KEYS.get()?.weapons.get(&item).copied()
}

/// The item drawn as a skill's icon.
pub fn skill_icon(skill: Skill) -> Option<ItemKey> {
    KEYS.get()?.skill_icons.get(skill.index()).copied()
}

/// The item drawn as an ability's icon.
pub fn ability_icon(ability: Ability) -> Option<ItemKey> {
    let i = Ability::ALL.iter().position(|a| *a == ability)?;
    KEYS.get()?.ability_icons.get(i).copied()
}

pub fn effects() -> Option<&'static Effects> {
    KEYS.get().map(|k| &k.effects)
}

pub fn particles() -> Option<&'static Particles> {
    KEYS.get().map(|k| &k.particles)
}

/// The item drawn as a spell's icon.
pub fn spell_icon(spell: Spell) -> Option<ItemKey> {
    let i = Spell::ALL.iter().position(|s| *s == spell)?;
    KEYS.get()?.spell_icons.get(i).copied()
}

/// The icon of a bar action.
pub fn action_icon(action: crate::rpg::actions::Action) -> Option<ItemKey> {
    match action {
        crate::rpg::actions::Action::Ability(a) => ability_icon(a),
        crate::rpg::actions::Action::Spell(s) => spell_icon(s),
    }
}

/// The tome item of a school.
pub fn tome(school: School) -> Option<ItemKey> {
    let i = School::ALL.iter().position(|s| *s == school)?;
    KEYS.get()?.tomes.get(i).copied()
}

/// The school whose tome an item is, if it is one.
pub fn tome_school(item: ItemKey) -> Option<School> {
    let i = KEYS.get()?.tomes.iter().position(|k| *k == item)?;
    School::ALL.get(i).copied()
}

/// The key of an item the mod knows by id (trade goods and coins).
pub fn item(id: &str) -> Option<ItemKey> {
    KEYS.get()?.items.get(id).copied()
}

/// An effect the mod names by id (shrine blessings).
pub fn effect(id: &str) -> Option<EffectKey> {
    KEYS.get()?.named_effects.get(id).copied()
}
