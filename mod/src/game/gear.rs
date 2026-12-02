//! Affixed gear in the game: turning a core [`Gear`] into an item (name, lore, attribute
//! modifiers, and the gear itself in custom data), reading it back from what players wear, and
//! dropping it from monsters.
use super::quests;
use super::session;
use crate::rpg::loot::sets::{self, ArmourSet};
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
    write(host, &mut stack, gear)?;
    Some(stack)
}

/// Writes a piece of gear onto an existing stack (keeping its wear and enchantments).
pub fn write(host: &dyn ServerHost, stack: &mut ItemStack, gear: &Gear) -> Option<()> {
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
    // The mod's armour wears its set's look: a dye and a trim over its base armour.
    if let Some(set) = ArmourSet::of(gear.base) {
        let look = set.look();
        if let Some(rgb) = look.dye {
            patch.insert("minecraft:dyed_color".into(), Tag::Int(rgb as i32));
        }
        let trim: Compound = [
            ("material".into(), Tag::String(look.trim_material.into())),
            ("pattern".into(), Tag::String(look.trim_pattern.into())),
        ]
        .into();
        patch.insert("minecraft:trim".into(), Tag::Compound(trim));
    }
    // The glint washes out a 3D weapon's own colours, so the mod's weapons go without.
    if gear.rarity >= Rarity::Epic && loot::arts::Art::of(gear.base).is_none() {
        patch.insert("minecraft:enchantment_glint_override".into(), Tag::Byte(1));
    }
    stack.apply_components(&patch).ok()?;
    let name = upright(gear.display_name(), gear.rarity.color());
    let mut lore: Vec<Text> = Vec::new();
    for (i, line) in gear.lore().into_iter().enumerate() {
        lore.push(upright(line, if i == 0 { gear.rarity.color() } else { 0x8FB4FF }));
    }
    let _ = stack.set_display(host, Some(&name), &lore);
    Some(())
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
        let mut g = Gear::plain(base);
        g.level = 1;
        Some(g)
    })
}

/// The gear in a player's main hand and its slot: one of ours, or a plain vanilla weapon or
/// armour piece the forge can work.
pub fn held(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32, Gear)> {
    held_stack(host, player).map(|(slot, _, gear)| (slot, gear))
}

fn held_stack(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32, ItemStack, Gear)> {
    let slot = player.selected_slot(host)? as u32;
    let stack = player.inventory_slots(host).unwrap_or_default().into_iter().find(|(s, _)| *s == slot)?.1;
    let gear = read(host, &stack).or_else(|| loot::base(&stack.item().id(host)).map(Gear::plain))?;
    Some((slot, stack, gear))
}

/// The forge: hone, reforge or imbue the gear in the player's hand, taking the price.
pub fn work(host: &mut dyn ServerHost, player: PlayerRef, effect: crate::rpg::npc::dialogue::Effect) {
    use crate::rpg::loot::forge;
    use crate::rpg::npc::dialogue::Effect;
    let refuse = |msg: &str| session::lock().notify(player.uuid(), session::Notice::Refused(msg.into()));
    let Some((slot, mut stack, mut gear)) = held_stack(host, player) else {
        refuse("Hold the piece you want worked.");
        return;
    };
    let carried = quests::counts(host, player);
    let have = |id: &str| carried.get(id).copied().unwrap_or(0);
    let (coins, needs) = match effect {
        Effect::Hone => match forge::hone_cost(&gear) {
            Some((c, m, n)) => (c, Some((m, n))),
            None => return refuse("It can't be honed further."),
        },
        Effect::Reforge => match forge::reforge_cost(&gear) {
            Some(c) => (c, None),
            None => return refuse("There's nothing on it to reforge."),
        },
        Effect::Imbue(i) if forge::can_imbue(&gear) => (forge::imbue_cost(&gear), Some(i.catalyst())),
        _ => return refuse("That can't take an element."),
    };
    if let Some((item, n)) = needs
        && have(item) < n
    {
        return refuse(&format!("You need {n} {}.", crate::rpg::economy::item_label(item)));
    }
    if !quests::charge(host, player, coins) {
        return refuse("You can't afford that.");
    }
    if let Some((item, n)) = needs {
        quests::take(host, player, item, n);
    }
    match effect {
        Effect::Hone => {
            forge::hone(&mut gear);
        }
        Effect::Reforge => {
            forge::reforge(&mut gear, &mut session::lock().rng);
        }
        Effect::Imbue(i) => {
            forge::imbue(&mut gear, i);
        }
        _ => {}
    }
    if write(host, &mut stack, &gear).is_some() {
        let _ = player.set_inventory_slot(host, slot, Some(stack));
    }
    let _ = player.tell(host, crate::game::text::line([crate::game::text::bold(gear.display_name(), gear.rarity.color()), crate::game::text::colored(" comes out of the forge.", 0xA8A8A8)]));
    let _ = player.play_sound(host, "minecraft:block.anvil.use", mod_api::SoundSource::Players, 0.7, 1.0);
    if matches!(effect, Effect::Imbue(_)) {
        let _ = player.play_sound(host, "minecraft:block.enchantment_table.use", mod_api::SoundSource::Players, 0.8, 0.9);
    }
}

/// An imbued weapon struck: its element acts (queued from the damage hook, run with the host).
pub fn imbued_hit(host: &mut dyn ServerHost, hit: session::ImbuedHit) {
    use crate::rpg::loot::{Imbue, forge};
    let (Some(fx), Some(px)) = (super::registry::effects(), super::registry::particles()) else { return };
    let Some(target) = host.entity(hit.target) else { return };
    let undead = target.kind(host).map(|k| k.id(host)).is_some_and(|k| super::spells::is_undead(&k));
    let effect = forge::on_hit(hit.imbue, hit.damage, undead, hit.roll);
    let at = target.position(host).map(|p| [p[0], p[1] + 1.0, p[2]]);
    let level = target.level(host);
    let burst = |host: &mut dyn ServerHost, key: mod_api::ParticleKey| {
        if let (Some(level), Some(at)) = (level, at) {
            level.send_particles(host, &mod_api::ParticleOptions::simple(key), None, at, [0.3, 0.4, 0.3], 0.02, 8);
        }
    };
    if effect.fire_ticks > 0 {
        target.set_remaining_fire_ticks(host, effect.fire_ticks);
        burst(host, px.flame);
    }
    if let Some(living) = host.living(target) {
        if effect.slow_ticks > 0 {
            living.add_effect(host, &mod_api::ActiveEffect::new(fx.slowness, effect.slow_ticks, 1, false, true, true));
            burst(host, px.snowflake);
        }
        if effect.poison_ticks > 0 {
            living.add_effect(host, &mod_api::ActiveEffect::new(fx.poison, effect.poison_ticks, 0, false, true, true));
        }
    }
    if hit.imbue == Imbue::Radiant && undead {
        burst(host, px.end_rod);
    }
    if effect.heal > 0.0
        && let Some(p) = host.player(hit.player)
        && let Some(me) = host.living(p.entity())
    {
        me.heal(host, effect.heal);
        burst(host, px.heart);
    }
    if effect.arc > 0.0
        && let (Some(level), Some(at), Some(p)) = (level, at, host.player(hit.player))
    {
        // Arc to the nearest other foe within 5 blocks.
        let near = level
            .entities_in(host, [at[0] - 5.0, at[1] - 3.0, at[2] - 5.0], [at[0] + 5.0, at[1] + 3.0, at[2] + 5.0])
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.id() != hit.target && super::abilities::is_foe(host, *e))
            .filter_map(|e| Some((e.position(host)?, e)))
            .min_by(|a, b| {
                let d = |p: [f64; 3]| (p[0] - at[0]).powi(2) + (p[2] - at[2]).powi(2);
                d(a.0).total_cmp(&d(b.0))
            });
        if let Some((to, foe)) = near {
            foe.set_invulnerable_time(host, 0);
            foe.hurt(host, "minecraft:lightning_bolt", effect.arc, Some(p.entity()), Some(p.entity()));
            let steps = 8;
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                let point = [at[0] + (to[0] - at[0]) * t, at[1] + (to[1] + 1.0 - at[1]) * t, at[2] + (to[2] - at[2]) * t];
                level.send_particles(host, &mod_api::ParticleOptions::simple(px.spark), None, point, [0.05; 3], 0.0, 1);
            }
            level.play_sound(host, "minecraft:entity.lightning_bolt.impact", to, mod_api::SoundSource::Players, 0.5, 1.6);
        }
    }
}

/// One of the mod's weapons struck: its art acts (queued from the damage hook).
pub fn art_hit(host: &mut dyn ServerHost, hit: session::ArtHit) {
    use crate::rpg::loot::arts::{self, Hit};
    let (Some(fx), Some(px)) = (super::registry::effects(), super::registry::particles()) else { return };
    let (Some(target), Some(p)) = (host.entity(hit.target), host.player(hit.player)) else { return };
    let (Some(at), Some(me)) = (target.position(host), p.entity().position(host)) else { return };
    let yaw = target.rotation(host).map_or(0.0, |r| r[0]);
    let living = host.living(target);
    let health_frac = living.and_then(|l| Some(l.health(host)? / l.max_health(host)?.max(1.0))).unwrap_or(1.0);
    let effect = arts::on_hit(hit.art, Hit { damage: hit.damage, behind: arts::is_behind(me, at, yaw), streak: hit.streak, health_frac });
    let Some(level) = target.level(host) else { return };
    let chest = [at[0], at[1] + 1.0, at[2]];
    let attacker = Some(p.entity());
    if effect.extra > 0.0 {
        target.set_invulnerable_time(host, 0);
        target.hurt(host, "minecraft:player_attack", effect.extra, attacker, attacker);
        level.send_particles(host, &mod_api::ParticleOptions::simple(px.crit), None, chest, [0.3, 0.4, 0.3], 0.3, 14);
        level.play_sound(host, "minecraft:entity.player.attack.crit", at, mod_api::SoundSource::Players, 0.8, 1.2);
    }
    if effect.slow_ticks > 0
        && let Some(l) = living
    {
        l.add_effect(host, &mod_api::ActiveEffect::new(fx.slowness, effect.slow_ticks, 1, false, true, true));
    }
    if effect.knock_up > 0.0 {
        let v = target.velocity(host).unwrap_or([0.0; 3]);
        let _ = target.set_velocity(host, [v[0], effect.knock_up, v[2]]);
        level.send_particles(host, &mod_api::ParticleOptions::simple(px.cloud), None, at, [0.8, 0.1, 0.8], 0.05, 16);
        level.play_sound(host, "minecraft:entity.generic.explode", at, mod_api::SoundSource::Players, 0.4, 1.6);
    }
    if effect.splash > 0.0 {
        let r = effect.radius;
        let near: Vec<_> = level
            .entities_in(host, [at[0] - r, at[1] - 1.5, at[2] - r], [at[0] + r, at[1] + 2.5, at[2] + r])
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.id() != hit.target && super::abilities::is_foe(host, *e))
            .collect();
        for e in near {
            e.set_invulnerable_time(host, 0);
            e.hurt(host, "minecraft:player_attack", effect.splash, attacker, attacker);
            if effect.knock_up > 0.0 {
                let _ = e.set_velocity(host, [0.0, effect.knock_up * 0.8, 0.0]);
            }
        }
        level.send_particles(host, &mod_api::ParticleOptions::simple(px.sweep), None, chest, [r * 0.4, 0.2, r * 0.4], 0.0, 4);
    }
    if let Some(callout) = effect.callout {
        session::lock().notify(hit.player, session::Notice::Callout(callout));
    }
}

/// What a player's worn armour and held item add to the mod's stats.
pub fn stats_of(host: &dyn ServerHost, player: PlayerRef) -> GearStats {
    stats_and_sets(host, player).0
}

/// The mod's stats from gear, and the armour sets worn in full (their bonuses already counted).
fn stats_and_sets(host: &dyn ServerHost, player: PlayerRef) -> (GearStats, Vec<ArmourSet>) {
    let mut total = GearStats::default();
    let mut worn_ids: Vec<&'static str> = Vec::new();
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
                if worn {
                    worn_ids.push(g.base);
                }
            }
        }
    }
    let full = sets::full_sets(worn_ids.iter().copied());
    for set in &full {
        let b = set.bonus();
        total.add(GearStats { spell_power: b.spell_power, mana: b.mana, mana_regen: b.mana_regen, ..GearStats::default() });
    }
    (total, full)
}

/// Once a second: refresh every online player's gear stats.
pub fn on_tick(host: &mut dyn ServerHost) {
    if session::lock().ticks % 20 != 11 {
        return;
    }
    for player in host.players().server_players() {
        let (stats, full) = stats_and_sets(host, player);
        // A full set's effect, kept up while it's worn.
        if let (Some(fx), Some(me)) = (super::registry::effects(), host.living(player.entity())) {
            for set in full {
                let Some((name, amp)) = set.bonus().effect else { continue };
                let key = match name {
                    "resistance" => fx.resistance,
                    "speed" => fx.speed,
                    "fire_resistance" => fx.fire_resistance,
                    _ => continue,
                };
                me.add_effect(host, &mod_api::ActiveEffect::new(key, 60, amp, true, false, true));
            }
        }
        let dawnstring = super::artifacts::dawnstring_held(host, player);
        if let Some(s) = session::lock().players.get_mut(&player.uuid()) {
            s.gear = stats;
            s.dawnstring = dawnstring;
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
pub fn give_random(host: &mut dyn ServerHost, player: PlayerRef, rarity: Option<Rarity>, level: u32, base: Option<&'static loot::Base>) -> Option<String> {
    let gear = {
        let mut sessions = session::lock();
        let mut g = Gear::random(level, 0.0, &mut sessions.rng);
        if rarity.is_some() || base.is_some() {
            let base = match base {
                Some(b) => b,
                None => g.base_info()?,
            };
            let r = rarity.unwrap_or(g.rarity);
            g = Gear::roll(base, r, level, &mut sessions.rng);
        }
        g
    };
    let stack = make(host, &gear)?;
    let _ = player.give_stack(host, stack);
    Some(gear.name)
}
