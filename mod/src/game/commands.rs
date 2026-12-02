//! The `/rpg` command.
use super::players;
use super::session;
use super::text::{self, GOLD, GREY, RED, WHITE};
use crate::rpg::abilities::{Ability, TOTAL_SLOTS};
use crate::rpg::actions::Action;
use crate::rpg::magic::Spell;
use crate::rpg::skills::{Skill, curve::MAX_LEVEL};
use mod_api::command::{CommandArgumentValue, CommandInvocation, CommandSource};
use mod_api::{Command, Flow, PlayerRef, RegisterCommandsEvent, RunModCommandEvent, ServerHost, Text};

/// Admin commands need game-master permission (level 2).
const ADMIN: u8 = 2;

pub fn register(event: &mut RegisterCommandsEvent<'_>) {
    event.commands.extend([
        Command::new("rpg"),
        Command::new("rpg skills [target:player]"),
        Command::new("rpg popups <on:boolean>"),
        Command::new("rpg bar <slot:integer> <ability:word>"),
        Command::new("rpg realm [place:word]"),
        Command::new("rpg npcs"),
        Command::new("rpg delve"),
        Command::op("rpg gear [rarity:word] [level:integer] [base:word]", ADMIN),
        Command::op("rpg resetcooldowns [target:player]", ADMIN),
        Command::op("rpg tome <spell:word> [tier:integer]", ADMIN),
        Command::op("rpg mana [target:player]", ADMIN),
        Command::op("rpg lineup", ADMIN),
        Command::op("rpg stampdelve", ADMIN),
        Command::op("rpg artifact <artifact:word>", ADMIN),
        Command::new("rpg artifacts"),
        Command::new("rpg reputation"),
        Command::new("rpg story"),
        Command::op("rpg story skip", ADMIN),
        Command::op("rpg story reset", ADMIN),
        Command::op("rpg story tp", ADMIN),
        Command::op("rpg story goto <step:integer>", ADMIN),
        Command::op("rpg setlevel <target:player> <skill:word> <level:integer>", ADMIN),
        Command::op("rpg addxp <target:player> <skill:word> <amount:integer>", ADMIN),
    ]);
}

pub fn run(host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
    let cmd = event.command;
    if cmd.literals.first().map(String::as_str) != Some("rpg") {
        return Flow::Continue;
    }
    let source_player = match event.source {
        CommandSource::Player { player, .. } => Some(*player),
        _ => None,
    };
    let lines = match cmd.literals.get(1).map(String::as_str) {
        None => help(),
        Some("skills") => skills(host, cmd, source_player),
        Some("popups") => popups(cmd, source_player),
        Some("bar") => bar(cmd, source_player),
        Some("realm") => realm(host, cmd, source_player),
        Some("npcs") => super::npc::report(host, source_player),
        Some("artifacts") => super::artifacts::report(host),
        Some("story") => match (source_player, cmd.literals.get(2).map(String::as_str)) {
            (Some(p), None) => super::story::report(host, p),
            (Some(p), Some(what)) => {
                let n = match cmd.argument("step") {
                    Some(CommandArgumentValue::Integer(n)) => Some(*n as i64),
                    _ => None,
                };
                super::story::admin(host, p, what, n)
            }
            _ => help(),
        },
        Some("reputation") => match source_player {
            Some(p) => super::factions::report(host, p),
            None => help(),
        },
        Some("artifact") => match (source_player, cmd.argument("artifact")) {
            (Some(p), Some(CommandArgumentValue::String(k))) => super::artifacts::admin_grant(host, p, &k.to_lowercase()),
            _ => help(),
        },
        Some("stampdelve") => match source_player {
            Some(p) => super::delves::stamp(host, p),
            None => help(),
        },
        Some("lineup") => match source_player {
            Some(p) => super::npc::lineup(host, p),
            None => help(),
        },
        Some("delve") => match source_player.and_then(|p| super::delves::describe_nearest(host, p)) {
            Some(s) => vec![text::colored(s, GREY)],
            None => vec![text::colored("No delve is known nearby.", RED)],
        },
        Some("gear") => gear(host, cmd, source_player),
        Some("resetcooldowns") => reset_cooldowns(cmd, source_player),
        Some("tome") => tome(host, cmd, source_player),
        Some("mana") => refill_mana(cmd, source_player),
        Some("setlevel") => admin_change(host, cmd, |s, skill, n| s.set_level(skill, n.min(MAX_LEVEL as i64) as u32)),
        Some("addxp") => admin_change(host, cmd, |s, skill, n| {
            s.add_xp(skill, n as u64);
        }),
        Some(_) => help(),
    };
    for line in lines {
        let _ = host.commands().feedback(line);
    }
    Flow::Cancel
}

fn help() -> Vec<Text> {
    vec![
        text::bold("Horizon RPG", GOLD),
        text::line([text::colored("/rpg skills [player]", WHITE), text::colored(" - skill levels", GREY)]),
        text::line([text::colored("/rpg popups <true|false>", WHITE), text::colored(" - XP popups", GREY)]),
        text::line([
            text::colored("/rpg bar <1-5> <ability|none>", WHITE),
            text::colored(" - set an ability bar slot", GREY),
        ]),
        text::line([text::colored("/rpg story", WHITE), text::colored(" - where you are in the main story", GREY)]),
    ]
}

fn player_arg(cmd: &CommandInvocation, name: &str) -> Option<PlayerRef> {
    match cmd.argument(name)? {
        CommandArgumentValue::Player(p) => Some(*p),
        _ => None,
    }
}

fn skills(host: &mut dyn ServerHost, cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(target) = player_arg(cmd, "target").or(source) else {
        return vec![text::colored("Name a player: /rpg skills <player>", RED)];
    };
    let name = target.name(host).unwrap_or_else(|| "Player".into());
    let profile = session::lock().players.get(&target.uuid()).map(|s| s.profile.clone());
    match profile {
        Some(p) => players::skills_report(&p, &name),
        None => vec![text::colored("That player has no RPG profile loaded yet.", RED)],
    }
}

fn popups(cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(player) = source else { return vec![text::colored("Players only.", RED)] };
    let Some(CommandArgumentValue::Boolean(on)) = cmd.argument("on") else { return help() };
    let mut sessions = session::lock();
    if let Some(s) = sessions.players.get_mut(&player.uuid()) {
        s.profile.settings.xp_popups = *on;
        s.dirty = true;
    }
    vec![text::colored(if *on { "XP popups on." } else { "XP popups off." }, GREY)]
}

fn admin_change(
    host: &mut dyn ServerHost,
    cmd: &CommandInvocation,
    change: impl FnOnce(&mut crate::rpg::skills::SkillSet, Skill, i64),
) -> Vec<Text> {
    let Some(target) = player_arg(cmd, "target") else { return help() };
    let Some(CommandArgumentValue::String(key)) = cmd.argument("skill") else { return help() };
    let Some(skill) = Skill::from_key(&key.to_lowercase()) else {
        let all: Vec<_> = Skill::ALL.iter().map(|s| s.key()).collect();
        return vec![text::colored(format!("Unknown skill. One of: {}", all.join(", ")), RED)];
    };
    let n = match cmd.argument("level").or(cmd.argument("amount")) {
        Some(CommandArgumentValue::Integer(n)) => (*n).max(0) as i64,
        _ => return help(),
    };
    let level = {
        let mut sessions = session::lock();
        let Some(s) = sessions.players.get_mut(&target.uuid()) else {
            return vec![text::colored("That player has no RPG profile loaded yet.", RED)];
        };
        change(&mut s.profile.skills, skill, n);
        s.dirty = true;
        s.profile.skills.level(skill)
    };
    let name = target.name(host).unwrap_or_default();
    vec![text::colored(format!("{name}'s {} is now level {level}.", skill.name()), GREY)]
}

fn bar(cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(player) = source else { return vec![text::colored("Players only.", RED)] };
    let (Some(CommandArgumentValue::Integer(slot)), Some(CommandArgumentValue::String(key))) =
        (cmd.argument("slot"), cmd.argument("ability"))
    else {
        return help();
    };
    let slot = *slot - 1;
    if !(0..TOTAL_SLOTS as i32).contains(&slot) {
        return vec![text::colored(format!("Slots are 1 to {TOTAL_SLOTS} (6 to 10 are page II, 11 to 15 page III)."), RED)];
    }
    let key = key.to_lowercase();
    let mut sessions = session::lock();
    let Some(s) = sessions.players.get_mut(&player.uuid()) else { return vec![] };
    if key == "none" {
        s.profile.bar.set(slot as usize, None);
        s.dirty = true;
        return vec![text::colored(format!("Slot {} cleared.", slot + 1), GREY)];
    }
    // An ability key, a spell key, or `spell:<key>`.
    let action = Action::parse(&key).or_else(|| Action::parse(&format!("spell:{key}")));
    let Some(action) = action else {
        let all: Vec<_> = Ability::ALL.iter().map(|a| a.key()).chain(Spell::ALL.iter().map(|s| s.key())).collect();
        return vec![text::colored(format!("Unknown ability or spell. One of: {}", all.join(", ")), RED)];
    };
    if !action.available(&s.profile) {
        let why = match action {
            Action::Ability(a) => format!("{} needs {} level {}.", a.name(), a.skill().name(), a.unlock_level()),
            Action::Spell(sp) => format!("You haven't learned {}.", sp.name()),
        };
        return vec![text::colored(why, RED)];
    }
    let action_key = action.key();
    s.profile.bar.remove(&action_key);
    s.profile.bar.set(slot as usize, Some(action_key));
    s.dirty = true;
    vec![text::colored(format!("{} is in slot {}.", action.name(), slot + 1), GREY)]
}

fn reset_cooldowns(cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(target) = player_arg(cmd, "target").or(source) else { return help() };
    let mut sessions = session::lock();
    if let Some(s) = sessions.players.get_mut(&target.uuid()) {
        s.profile.cooldowns.clear();
        s.dirty = true;
    }
    vec![text::colored("Cooldowns reset.", GREY)]
}

fn tome(host: &mut dyn ServerHost, cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(player) = source else { return vec![text::colored("Players only.", RED)] };
    let Some(CommandArgumentValue::String(key)) = cmd.argument("spell") else { return help() };
    let Some(spell) = Spell::from_key(&key.to_lowercase()) else {
        let all: Vec<_> = Spell::ALL.iter().map(|s| s.key()).collect();
        return vec![text::colored(format!("Unknown spell. One of: {}", all.join(", ")), RED)];
    };
    let tier = match cmd.argument("tier") {
        Some(CommandArgumentValue::Integer(t)) => (*t).clamp(1, 5) as u8,
        _ => 1,
    };
    let given = super::magic::make_tome(host, spell, tier).is_some_and(|stack| player.give_stack(host, stack).is_ok());
    if given {
        vec![text::colored(format!("Gave a tome of {}.", spell.name()), GREY)]
    } else {
        vec![text::colored("Could not make the tome.", RED)]
    }
}

fn gear(host: &mut dyn ServerHost, cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(player) = source else { return vec![text::colored("Players only.", RED)] };
    let rarity = match cmd.argument("rarity") {
        Some(CommandArgumentValue::String(r)) => {
            match crate::rpg::loot::Rarity::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(r)) {
                Some(x) => Some(x),
                None => return vec![text::colored("Rarity: common, uncommon, rare, epic or legendary.", RED)],
            }
        }
        _ => None,
    };
    let level = match cmd.argument("level") {
        Some(CommandArgumentValue::Integer(l)) => (*l).clamp(1, 60) as u32,
        _ => 10,
    };
    // A base by id, or by the mod's own short name ("glaive", "warden_helmet").
    let base = match cmd.argument("base") {
        Some(CommandArgumentValue::String(b)) => {
            let id = if b.contains(':') { b.to_string() } else { format!("rpg:{b}") };
            match crate::rpg::loot::base(&id) {
                Some(x) => Some(x),
                None => return vec![text::colored(format!("No gear base {id}."), RED)],
            }
        }
        _ => None,
    };
    match super::gear::give_random(host, player, rarity, level, base) {
        Some(name) => vec![text::colored(format!("Gave {name}."), GREY)],
        None => vec![text::colored("Could not make the gear.", RED)],
    }
}

fn refill_mana(cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(target) = player_arg(cmd, "target").or(source) else { return help() };
    let mut sessions = session::lock();
    if let Some(s) = sessions.players.get_mut(&target.uuid()) {
        s.mana.current = s.mana.max;
        s.mana_dirty = true;
    }
    vec![text::colored("Mana refilled.", GREY)]
}

/// The kingdoms and settlements of this world, nearest first.
fn realm(host: &mut dyn ServerHost, cmd: &CommandInvocation, source: Option<PlayerRef>) -> Vec<Text> {
    let Some(player) = source else { return vec![text::colored("Players only.", RED)] };
    let Some(level) = player.level(host) else { return vec![] };
    let Some(seed) = level.seed(host) else { return vec![] };
    let Some(realm) = super::worldgen::realm_for(seed) else {
        return vec![text::colored("The realm hasn't been planned in this world yet (only new worlds have it).", RED)];
    };
    let here = player.entity().position(host).map_or([0, 0], |p| [p[0] as i32, p[2] as i32]);
    let plan = &realm.plan;
    let mut lines = vec![text::bold("The Realm", GOLD)];
    for k in &plan.kingdoms {
        let cap = &plan.settlements[k.capital as usize];
        lines.push(text::line([
            text::bold(format!("{} ", k.full_name()), k.colors[0] | 0x404040),
            text::colored(format!("({}) capital {} at {}, {}", k.temperament.name(), cap.name, cap.center[0], cap.center[1]), GREY),
        ]));
    }
    let mut near: Vec<_> = plan.settlements.iter().collect();
    near.sort_by(|a, b| crate::rpg::world::plan::dist(a.center, here).total_cmp(&crate::rpg::world::plan::dist(b.center, here)));
    lines.push(text::colored("Nearest settlements:", WHITE));
    for s in near.iter().take(6) {
        let d = crate::rpg::world::plan::dist(s.center, here) as i32;
        let buildings = realm.index.layout(s.id).map_or(0, |l| l.plots.len());
        lines.push(text::colored(
            format!("  {} {} at {}, {} ({d} blocks, {buildings} buildings)", s.kind.name(), s.name, s.center[0], s.center[1]),
            GREY,
        ));
    }
    // Inside a settlement: its notable buildings.
    if let Some(s) = near.first().filter(|s| crate::rpg::world::plan::dist(s.center, here) <= s.radius as f64 + 16.0)
        && let Some(layout) = realm.index.layout(s.id)
    {
        use crate::rpg::world::build::buildings::Function;
        let notable: Vec<String> = layout
            .plots
            .iter()
            .filter(|p| !matches!(p.spec.function, Function::House | Function::Farm | Function::Stall))
            .map(|p| format!("{} ({}, {})", p.spec.function.name(), p.center[0], p.center[1]))
            .collect();
        if !notable.is_empty() {
            lines.push(text::colored(format!("In {}: {}", s.name, notable.join(", ")), WHITE));
        }
    }
    // `/rpg realm shrine`: just the nearest places of one kind.
    let kind = match cmd.argument("place") {
        Some(CommandArgumentValue::String(k)) => {
            let k = k.to_lowercase().replace('_', " ");
            match crate::rpg::world::plan::PoiKind::ALL.into_iter().find(|p| p.name() == k || (k == "dungeon" && p.name() == "delve")) {
                Some(p) => Some(p),
                None => {
                    let names: Vec<_> = crate::rpg::world::plan::PoiKind::ALL.iter().map(|p| p.name().replace(' ', "_")).collect();
                    return vec![text::colored(format!("Places: {}", names.join(", ")), RED)];
                }
            }
        }
        _ => None,
    };
    if kind.is_some() {
        lines.truncate(0);
    }
    let mut pois: Vec<_> = plan.pois.iter().filter(|p| kind.is_none_or(|k| p.kind == k)).collect();
    pois.sort_by(|a, b| crate::rpg::world::plan::dist(a.pos, here).total_cmp(&crate::rpg::world::plan::dist(b.pos, here)));
    lines.push(text::colored("Nearest places:", WHITE));
    for p in pois.iter().take(if kind.is_some() { 8 } else { 4 }) {
        let d = crate::rpg::world::plan::dist(p.pos, here) as i32;
        let dir = crate::rpg::npc::dialogue::compass(here, p.pos);
        // Delves by name ("the Great Hollow Crypt"), so the great ones stand out.
        let what = if p.kind == crate::rpg::world::plan::PoiKind::Dungeon {
            format!("delve: {}", crate::rpg::boss::Boss::delve_name(plan, p.id))
        } else {
            p.kind.name().to_string()
        };
        lines.push(text::colored(format!("  {what} at {}, {} ({d} blocks {dir})", p.pos[0], p.pos[1]), GREY));
    }
    lines
}
