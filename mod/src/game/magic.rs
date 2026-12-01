//! Tomes: making them, reading them to learn spells, and finding them on fallen mobs.
use super::registry;
use super::session::{self, Notice};
use super::text::{self, GOLD, GREY};
use crate::rpg::magic::{Learned, Spell, book, tier_numeral};
use crate::rpg::ui::argb;
use mod_api::{
    Compound, Flow, Hand, HostSide, InteractionResult, ItemDrop, LivingDropsEvent, PlayerRef, RightClickItemEvent,
    ServerHost, SoundSource, Tag, Text, item::item_stack::ItemStack,
};

const CUSTOM_DATA: &str = "minecraft:custom_data";
const SPELL_KEY: &str = "rpg_spell";
const TIER_KEY: &str = "rpg_tier";

/// A tome that teaches `spell` at `tier`.
pub fn make_tome(host: &dyn ServerHost, spell: Spell, tier: u8) -> Option<ItemStack> {
    let key = registry::tome(spell.school())?;
    let mut stack = ItemStack::new(key, 1)?;
    let data: Compound = [
        (SPELL_KEY.into(), Tag::String(spell.key().into())),
        (TIER_KEY.into(), Tag::Int(tier as i32)),
    ]
    .into();
    let patch: Compound = [(CUSTOM_DATA.into(), Tag::Compound(data))].into();
    stack.apply_components(&patch).ok()?;
    let color = spell.school().color();
    let name = text::colored(format!("Tome of {} {}", spell.name(), tier_numeral(tier)), color);
    let lore = [
        text::colored(format!("{} · Tier {}", spell.school().name(), tier_numeral(tier)), GREY),
        text::colored(spell.description(), GREY),
        text::colored("Use to learn.", GOLD),
    ];
    let _ = stack.set_display(host, Some(&name), &lore);
    Some(stack)
}

/// The spell and tier a tome teaches.
fn read_tome(stack: &ItemStack) -> Option<(Spell, u8)> {
    registry::tome_school(stack.item())?;
    let nbt = stack.components()?.as_nbt();
    let data = match nbt.get(&CUSTOM_DATA.into()).or_else(|| nbt.get(&"custom_data".into()))? {
        Tag::Compound(c) => c,
        _ => return None,
    };
    let spell = match data.get(&SPELL_KEY.into())? {
        Tag::String(s) => Spell::from_key(&s.to_string().ok()?)?,
        _ => return None,
    };
    let tier = match data.get(&TIER_KEY.into()) {
        Some(Tag::Int(t)) => (*t).clamp(1, 5) as u8,
        _ => 1,
    };
    Some((spell, tier))
}

/// Using a tome: learn its spell and use it up.
pub fn on_right_click_item(host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
    let click = event.click;
    if registry::tome_school(click.stack.item()).is_none() {
        return Flow::Continue;
    }
    // Both sides: stop the book's own use; the server does the learning.
    *event.cancellation_result = InteractionResult::Success;
    let HostSide::Server(host) = host else { return Flow::Cancel };
    let Some((spell, tier)) = read_tome(click.stack) else { return Flow::Cancel };
    let Some(player) = host.player(click.player) else { return Flow::Cancel };
    let learned = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&click.player) else { return Flow::Cancel };
        let learned = s.profile.spells.learn(spell, tier);
        if !matches!(learned, Learned::AlreadyKnown { .. }) {
            s.dirty = true;
            if matches!(learned, Learned::New { .. }) {
                s.profile.bar.assign(&spell.action_key());
            }
        }
        learned
    };
    let color = spell.school().color();
    let line = match learned {
        Learned::New { tier } => text::line([
            text::bold("Learned ", GOLD),
            text::bold(format!("{} {}", spell.name(), tier_numeral(tier)), color),
            text::colored("! Press P to open your spellbook.", GREY),
        ]),
        Learned::Upgraded { from, to } => text::line([
            text::bold(format!("{} ", spell.name()), color),
            text::colored(format!("rises from {} to {}!", tier_numeral(from), tier_numeral(to)), GOLD),
        ]),
        Learned::AlreadyKnown { tier } => {
            let msg = format!("You already know {} {}.", spell.name(), tier_numeral(tier));
            session::lock().notify(click.player, Notice::Refused(msg));
            return Flow::Cancel;
        }
    };
    consume(host, player, click.hand);
    let _ = player.tell(host, line);
    let _ = player.play_sound(host, "minecraft:item.book.page_turn", SoundSource::Players, 1.0, 0.8);
    let _ = player.play_sound(host, "minecraft:block.enchantment_table.use", SoundSource::Players, 0.8, 1.2);
    Flow::Cancel
}

/// Takes the item out of the hand that used it (tomes don't stack).
fn consume(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) {
    let slot = match hand {
        Hand::Main => player.selected_slot(host).map(|s| s as u32),
        Hand::Off => Some(40),
    };
    if let Some(slot) = slot {
        let _ = player.set_inventory_slot(host, slot, None);
    }
}

/// Chance that a mob a player kills drops a tome, by kind.
fn tome_chance(kind: &str) -> f64 {
    match kind {
        "minecraft:evoker" | "minecraft:witch" | "minecraft:illusioner" => 0.15,
        "minecraft:wither_skeleton" | "minecraft:blaze" | "minecraft:enderman" => 0.04,
        "minecraft:zombie" | "minecraft:skeleton" | "minecraft:spider" | "minecraft:creeper" | "minecraft:husk"
        | "minecraft:stray" | "minecraft:drowned" | "minecraft:pillager" | "minecraft:vindicator" => 0.015,
        _ => 0.0,
    }
}

/// A mob a player killed may drop a tome.
pub fn on_living_drops(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
    if event.player.is_none() || !event.recently_hit {
        return Flow::Continue;
    }
    let chance = (tome_chance(event.kind) * super::config::get().tome_drop_multiplier).min(1.0);
    if chance <= 0.0 {
        return Flow::Continue;
    }
    let (spell, tier) = {
        let mut sessions = session::lock();
        if !sessions.rng.chance(chance) {
            return Flow::Continue;
        }
        let max_tier = if event.kind == "minecraft:evoker" { 3 } else { 2 };
        book::random_tome(&mut sessions.rng, max_tier)
    };
    let at = event.drops.first().map(|d| d.position);
    let Some(at) = at.or_else(|| {
        let e = host.entity(event.entity)?;
        e.position(host).map(|[x, y, z]| [x, y + 0.5, z])
    }) else {
        return Flow::Continue;
    };
    if let Some(stack) = make_tome(host, spell, tier) {
        event.drops.push(ItemDrop::new(stack, at, [0.0, 0.2, 0.0], 10));
    }
    Flow::Continue
}

/// The colour a spell's name is drawn in, as ARGB.
pub fn spell_argb(spell: Spell) -> u32 {
    argb(0xFF, spell.school().color())
}

/// `Text` naming a spell in its school's colour.
pub fn spell_text(spell: Spell, tier: u8) -> Text {
    text::colored(format!("{} {}", spell.name(), tier_numeral(tier)), spell.school().color())
}
