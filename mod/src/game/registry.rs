//! Lookups resolved once at startup, for hooks whose hosts can't name registry entries.
use crate::rpg::skills::{Skill, combat, sources};
use mod_api::{ItemKey, Registrar};
use std::collections::HashMap;
use std::sync::OnceLock;

static WEAPONS: OnceLock<HashMap<ItemKey, Skill>> = OnceLock::new();
static SKILL_ICONS: OnceLock<Vec<ItemKey>> = OnceLock::new();

/// Called from `Hooks::register`.
pub fn register(registrar: &mut dyn Registrar) {
    let mut weapons = HashMap::new();
    for id in combat::vanilla_weapon_ids() {
        if let Some(skill) = sources::weapon_skill(Some(&id)) {
            weapons.insert(registrar.item_key(&id), skill);
        }
    }
    let _ = WEAPONS.set(weapons);
    let _ = SKILL_ICONS.set(Skill::ALL.iter().map(|s| registrar.item_key(s.icon_item())).collect());
}

/// The item drawn as a skill's icon.
pub fn skill_icon(skill: Skill) -> Option<ItemKey> {
    SKILL_ICONS.get()?.get(skill.index()).copied()
}

/// The combat skill an item trains, if it's a known weapon.
pub fn weapon_skill(item: ItemKey) -> Option<Skill> {
    WEAPONS.get()?.get(&item).copied()
}
