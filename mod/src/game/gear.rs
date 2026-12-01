//! Affixed gear in the game: turning a core [`Gear`] into an item (name, lore, attribute
//! modifiers, and the gear itself in custom data), reading it back from what players wear, and
//! dropping it from monsters.
use super::quests;
use super::session;
use crate::rpg::loot::{self, Gear, GearStats, Rarity};
use mod_api::{Compound, ItemDrop, LivingDropsEvent, PlayerRef, ServerHost, Tag, Text, item::item_stack::ItemStack};

const CUSTOM_DATA: &str = "minecraft:custom_data";
const GEAR_KEY: &str = "rpg_gear";

/// Text that isn't drawn in italics (item names are, by default).
fn upright(s: impl Into<String>, rgb: u32) -> Text {
    let mut style = mod_api::text::TextStyle::default();
    style.color = Some(format!("#{:06X}", rgb & 0xFF_FFFF));
    style.italic = Some(false);
    Text::literal(s).with_style(style)
}

/// The item for a piece of gear.
pub fn make(host: &dyn ServerHost, gear: &Gear) -> Option<ItemStack> {
    let mut stack = quests::stack(host, gear.base, 1)?;
    let modifiers: Vec<Tag> = gear
        .modifiers()
        .into_iter()
        .map(|m| {
            Tag::Compound(
                [
                    ("type".into(), Tag::String(m.attribute.into())),
                    ("id".into(), Tag::String(m.id.as_str().into())),
                    ("amount".into(), Tag::Double(m.amount.to_bits())),
                    ("operation".into(), Tag::String(m.operation.name().into())),
                    ("slot".into(), Tag::String(m.slot.into())),
                ]
                .into(),
            )
        })
        .collect();
    let data: Compound = [(GEAR_KEY.into(), Tag::String(loot::to_hex(gear).as_str().into()))].into();
    let mut patch: Compound = [(CUSTOM_DATA.into(), Tag::Compound(data))].into();
    if !modifiers.is_empty() {
        patch.insert("minecraft:attribute_modifiers".into(), Tag::List(modifiers));
    }
    if gear.rarity >= Rarity::Epic {
        patch.insert("minecraft:enchantment_glint_override".into(), Tag::Byte(1));
    }
    stack.apply_components(&patch).ok()?;
    let name = upright(gear.name.clone(), gear.rarity.color());
    let mut lore: Vec<Text> = Vec::new();
    for (i, line) in gear.lore().into_iter().enumerate() {
        lore.push(upright(line, if i == 0 { gear.rarity.color() } else { 0x8FB4FF }));
    }
    let _ = stack.set_display(host, Some(&name), &lore);
    Some(stack)
}

/// The gear an item carries, if it's one of ours.
pub fn read(host: &dyn ServerHost, stack: &ItemStack) -> Option<Gear> {
    let nbt = stack.components()?.as_nbt();
    let from_data = match nbt.get(&CUSTOM_DATA.into()).or_else(|| nbt.get(&"custom_data".into())) {
        Some(Tag::Compound(c)) => match c.get(&GEAR_KEY.into()) {
            Some(Tag::String(s)) => s.to_string().ok().and_then(|s| loot::from_hex(&s)),
            _ => None,
        },
        _ => None,
    };
    from_data.or_else(|| {
        // A crafted wand or staff has no rolled affixes, but still channels spells.
        let id = stack.item().id(host);
        let base = loot::base(&id).filter(|b| b.class == loot::Class::Focus)?;
        Some(Gear { base: base.id, rarity: Rarity::Common, level: 1, affixes: Vec::new(), name: base.name.into() })
    })
}

/// What a player's worn armour and held item add to the mod's stats.
pub fn stats_of(host: &dyn ServerHost, player: PlayerRef) -> GearStats {
    let mut total = GearStats::default();
    let held = player.selected_slot(host).map(|s| s as u32);
    for (slot, stack) in player.inventory_slots(host).unwrap_or_default() {
        let worn = (36..=39).contains(&slot);
        if (worn || Some(slot) == held)
            && let Some(g) = read(host, &stack)
        {
            // Armour counts when worn, weapons and foci when held.
            let ok = match g.base_info().map(|b| b.slot) {
                Some(loot::Slot::MainHand) => !worn,
                Some(_) => worn,
                None => false,
            };
            if ok {
                total.add(g.stats());
            }
        }
    }
    total
}

/// Once a second: refresh every online player's gear stats.
pub fn on_tick(host: &mut dyn ServerHost) {
    if session::lock().ticks % 20 != 11 {
        return;
    }
    for player in host.players().server_players() {
        let stats = stats_of(host, player);
        if let Some(s) = session::lock().players.get_mut(&player.uuid()) {
            s.gear = stats;
        }
    }
}

/// Hostile creatures sometimes drop gear; the further from the centre of the world, the better.
pub fn on_living_drops(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) {
    if event.player.is_none() || !event.recently_hit || !is_monster(event.kind) {
        return;
    }
    let Some(pos) = host.entity(event.entity).and_then(|e| e.position(host)) else { return };
    let gear = {
        let mut sessions = session::lock();
        if !sessions.rng.chance(super::config::get().gear_drop_chance) {
            return;
        }
        let level = loot::level_at((pos[0] * pos[0] + pos[2] * pos[2]).sqrt());
        Gear::random(level, 0.0, &mut sessions.rng)
    };
    drop_gear(host, event, &gear, [pos[0], pos[1] + 0.5, pos[2]]);
}

pub fn drop_gear(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>, gear: &Gear, at: [f64; 3]) {
    if let Some(stack) = make(host, gear) {
        event.drops.push(ItemDrop::new(stack, at, [0.0, 0.25, 0.0], 10));
    }
}

fn is_monster(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie"
            | "minecraft:husk"
            | "minecraft:drowned"
            | "minecraft:skeleton"
            | "minecraft:stray"
            | "minecraft:bogged"
            | "minecraft:spider"
            | "minecraft:cave_spider"
            | "minecraft:creeper"
            | "minecraft:witch"
            | "minecraft:pillager"
            | "minecraft:vindicator"
            | "minecraft:evoker"
            | "minecraft:enderman"
            | "minecraft:wither_skeleton"
            | "minecraft:blaze"
            | "minecraft:piglin_brute"
            | "minecraft:zombie_villager"
    )
}

/// `/rpg gear [rarity] [level]`: a piece of gear for testing.
pub fn give_random(host: &mut dyn ServerHost, player: PlayerRef, rarity: Option<Rarity>, level: u32) -> Option<String> {
    let gear = {
        let mut sessions = session::lock();
        let mut g = Gear::random(level, 0.0, &mut sessions.rng);
        if let Some(r) = rarity {
            let base = g.base_info()?;
            g = Gear::roll(base, r, level, &mut sessions.rng);
        }
        g
    };
    let stack = make(host, &gear)?;
    let _ = player.give_stack(host, stack);
    Some(gear.name)
}
