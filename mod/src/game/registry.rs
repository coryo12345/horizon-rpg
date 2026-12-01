//! Lookups resolved once at startup: hooks whose hosts can't name registry entries, and keys
//! that can only be requested from the `Registrar`.
use crate::rpg::abilities::Ability;
use crate::rpg::skills::{Skill, combat, sources};
use mod_api::{EffectKey, ItemKey, ParticleKey, Registrar};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Status effects the mod applies.
pub struct Effects {
    pub haste: EffectKey,
    pub strength: EffectKey,
    pub speed: EffectKey,
    pub resistance: EffectKey,
    pub absorption: EffectKey,
    pub slowness: EffectKey,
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
}

struct Keys {
    weapons: HashMap<ItemKey, Skill>,
    skill_icons: Vec<ItemKey>,
    ability_icons: Vec<ItemKey>,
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
    };
    let particles = Particles {
        cloud: r.particle_key("minecraft:cloud"),
        poof: r.particle_key("minecraft:poof"),
        crit: r.particle_key("minecraft:crit"),
        sweep: r.particle_key("minecraft:sweep_attack"),
        happy: r.particle_key("minecraft:happy_villager"),
        enchant: r.particle_key("minecraft:enchant"),
        angry: r.particle_key("minecraft:angry_villager"),
    };
    let _ = KEYS.set(Keys { weapons, skill_icons, ability_icons, effects, particles });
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
