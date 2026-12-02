//! Shrine trials in the game: right-click a shrine's altar to start, waves spawn around it with
//! a boss bar counting them, and surviving them all grants the shrine's blessing. Leaving or
//! dying fails the trial. The waves and rewards come from `rpg::trial`.
use super::gear;
use super::quests::give_coins;
use super::registry;
use super::session;
use super::text::{self, GOLD, GREY, RED};
use super::worldgen::realm_for;
use crate::rpg::boss::Boss;
use crate::rpg::loot::{self, Gear};
use crate::rpg::npc::schedule::DAY;
use crate::rpg::trial::{self, Blessing};
use crate::rpg::util::rng::Rng;
use crate::rpg::world::plan::{PoiKind, dist};
use mod_api::{ActiveEffect, BossBarColor, Compound, Flow, HostSide, InteractionResult, PlayerRef, RightClickBlockEvent, ServerHost, SoundSource, Tag};
use std::sync::Mutex;

const OVERWORLD: &str = "minecraft:overworld";
/// Stray further than this from the altar and the trial is lost.
const LEASH: f64 = 24.0;

struct Running {
    poi: u16,
    player: u128,
    altar: [f64; 3],
    trial: trial::Trial,
    wave: usize,
    alive: Vec<u32>,
    bar: String,
    day: u32,
    level: u32,
}

static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());

fn running() -> std::sync::MutexGuard<'static, Vec<Running>> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn on_server_stopped() {
    running().clear();
}

/// A right-click on a shrine's altar (its quartz block or candles) starts its trial.
pub fn on_right_click_block(host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
    let HostSide::Server(host) = host else { return Flow::Continue };
    let click = event.click;
    let Some(player) = host.player(click.player) else { return Flow::Continue };
    let Some(level) = player.level(host) else { return Flow::Continue };
    let block = level.block_state(host, click.pos).and_then(|s| host.block_state_string(s)).unwrap_or_default();
    if !(block.starts_with("minecraft:chiseled_quartz_block") || block.starts_with("minecraft:white_candle")) {
        return Flow::Continue;
    }
    let Some(realm) = level.seed(host).and_then(realm_for) else { return Flow::Continue };
    let here = [click.pos[0], click.pos[2]];
    let Some(poi) = realm.plan.pois.iter().filter(|p| p.kind == PoiKind::Shrine && dist(p.pos, here) < 20.0).min_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)))
    else {
        return Flow::Continue;
    };
    *event.cancellation_result = InteractionResult::Success;
    if click.hand != mod_api::Hand::Main {
        return Flow::Cancel;
    }
    if running().iter().any(|r| r.poi == poi.id || r.player == click.player) {
        return Flow::Cancel;
    }
    if level.difficulty(host) == Some("peaceful") {
        let _ = player.tell(host, text::colored("The shrine is silent while the world is at peace.", GREY));
        return Flow::Cancel;
    }
    let day = (level.day_time(host).unwrap_or(0).max(0) as u64 / DAY) as u32;
    let won = session::lock().players.get(&click.player).and_then(|s| s.profile.trials.get(&poi.id).copied());
    if !trial::available(won, day) {
        let _ = player.tell(host, text::colored("The shrine has blessed you today. Return tomorrow.", GREY));
        return Flow::Cancel;
    }
    let lvl = loot::level_at(dist(poi.pos, [0, 0]));
    let t = trial::of(Boss::seed(&realm.plan, poi.id), day, lvl);
    let altar = [click.pos[0] as f64 + 0.5, click.pos[1] as f64, click.pos[2] as f64 + 0.5];
    let bar = format!("rpg:trial_{}", poi.id);
    let title = text::line([text::bold("Shrine Trial", GOLD), text::colored(format!("  Wave 1/{}", t.waves.len()), GREY)]);
    let bar_ref = host.boss_bar(&bar).or_else(|| host.create_boss_bar(&bar, title.clone()).ok().flatten());
    if let Some(b) = bar_ref {
        let _ = b.set_name(host, title);
        b.set_color(host, BossBarColor::Yellow);
        b.set_max(host, 100);
        b.set_value(host, 100);
        b.set_visible(host, true);
        b.add_player(host, player);
    }
    let _ = player.tell(
        host,
        text::line([text::bold("The shrine stirs. ", GOLD), text::colored(format!("Survive {} waves to earn the {}.", t.waves.len(), t.blessing.name()), GREY)]),
    );
    let _ = player.play_sound(host, "minecraft:block.beacon.activate", SoundSource::Players, 1.0, 1.0);
    let mut r = Running { poi: poi.id, player: click.player, altar, trial: t, wave: 0, alive: Vec::new(), bar, day, level: lvl };
    spawn_wave(host, &mut r);
    running().push(r);
    Flow::Cancel
}

fn spawn_wave(host: &mut dyn ServerHost, r: &mut Running) {
    let Some(kinds) = r.trial.waves.get(r.wave).cloned() else { return };
    let n = kinds.len().max(1) as f64;
    for (i, kind) in kinds.iter().enumerate() {
        let a = i as f64 / n * std::f64::consts::TAU;
        let pos = [r.altar[0] + a.cos() * 6.0, r.altar[1] + 1.0, r.altar[2] + a.sin() * 6.0];
        let nbt: Compound = [("PersistenceRequired".into(), Tag::Byte(1))].into();
        if let Some(e) = host.summon(OVERWORLD, kind, pos, nbt) {
            r.alive.push(e);
        }
    }
}

/// Every second: count the fallen, send the next wave, or end the trial.
pub fn on_tick(host: &mut dyn ServerHost) {
    if session::lock().ticks % 20 != 13 {
        return;
    }
    let mut list = std::mem::take(&mut *running());
    let mut keep = Vec::new();
    for mut r in list.drain(..) {
        let player = host.player(r.player);
        let pos = player.and_then(|p| p.entity().position(host));
        let alive_player = player.and_then(|p| host.living(p.entity())).and_then(|l| l.health(host)).is_some_and(|h| h > 0.0);
        let near = pos.is_some_and(|p| ((p[0] - r.altar[0]).powi(2) + (p[2] - r.altar[2]).powi(2)).sqrt() < LEASH);
        if !alive_player || !near {
            fail(host, &r, player);
            continue;
        }
        let player = player.expect("checked above");
        r.alive.retain(|e| host.entity(*e).and_then(|en| host.living(en)).and_then(|l| l.health(host)).is_some_and(|h| h > 0.0));
        if r.alive.is_empty() {
            r.wave += 1;
            if r.wave >= r.trial.waves.len() {
                succeed(host, &r, player);
                continue;
            }
            let _ = player.play_sound(host, "minecraft:event.raid.horn", SoundSource::Hostile, 0.6, 1.2);
            spawn_wave(host, &mut r);
        }
        if let Some(b) = host.boss_bar(&r.bar) {
            let total = r.trial.waves.get(r.wave).map_or(1, |w| w.len()).max(1);
            b.set_value(host, (r.alive.len() * 100 / total) as i32);
            let _ = b.set_name(host, text::line([text::bold("Shrine Trial", GOLD), text::colored(format!("  Wave {}/{}", r.wave + 1, r.trial.waves.len()), GREY)]));
        }
        keep.push(r);
    }
    running().extend(keep);
}

fn close(host: &mut dyn ServerHost, r: &Running) {
    if let Some(b) = host.boss_bar(&r.bar) {
        b.remove(host);
    }
}

fn fail(host: &mut dyn ServerHost, r: &Running, player: Option<PlayerRef>) {
    close(host, r);
    for e in &r.alive {
        if let Some(en) = host.entity(*e) {
            en.discard(host);
        }
    }
    if let Some(p) = player {
        let _ = p.tell(host, text::colored("The trial is lost. The shrine falls quiet.", RED));
    }
}

fn succeed(host: &mut dyn ServerHost, r: &Running, player: PlayerRef) {
    close(host, r);
    {
        let mut sessions = session::lock();
        if let Some(s) = sessions.players.get_mut(&r.player) {
            s.profile.trials.insert(r.poi, r.day);
            s.dirty = true;
        }
    }
    super::story::on_trial_won(r.player, r.poi);
    let blessing: Blessing = r.trial.blessing;
    if let Some(l) = host.living(player.entity()) {
        for (id, amp) in blessing.effects() {
            if let Some(key) = registry::effect(id) {
                l.add_effect(host, &ActiveEffect::new(key, Blessing::DURATION, *amp as i32, false, true, true));
            }
        }
    }
    give_coins(host, player, r.trial.coins);
    if let Some(k) = super::factions::kingdom_of_poi(host, player, r.poi) {
        super::factions::record(host, player, k, crate::rpg::faction::Deed::Trial);
    }
    // Once in a long while, a shrine gives up something older than itself.
    let mut gift_rng = Rng::new((r.poi as u64) << 40 ^ r.day as u64 ^ (r.player as u64).rotate_left(7));
    if let Some(a) = super::artifacts::shrine_gift(host, gift_rng.f64(), gift_rng.next_u64()) {
        super::artifacts::grant(host, player, a);
    }
    let gear = {
        let mut rng = Rng::new((r.poi as u64) << 32 ^ r.day as u64 ^ r.player as u64);
        rng.chance(r.trial.gear_chance).then(|| Gear::random(r.level, 0.6, &mut rng))
    };
    if let Some(g) = gear
        && let Some(stack) = gear::make(host, &g)
    {
        let _ = player.give_stack(host, stack);
    }
    let _ = player.tell(
        host,
        text::line([
            text::bold("Trial won! ", GOLD),
            text::colored(format!("The shrine grants the {} and {}.", blessing.name(), crate::rpg::economy::price_words(r.trial.coins)), GREY),
        ]),
    );
    let _ = player.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 0.8, 1.1);
}
