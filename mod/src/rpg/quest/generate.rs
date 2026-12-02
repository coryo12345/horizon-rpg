//! Turning a giver and a day into quest offers.
use super::pools::{self, BANDITS, Template};
use super::{Objective, Place, Quest, QuestId, Reward};
use crate::rpg::economy::{self, Goods};
use crate::rpg::npc::dialogue::{about, compass};
use crate::rpg::npc::{self, Npc, Profession, Trait};
use crate::rpg::skills::Skill;
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;
use crate::rpg::world::index::PlanIndex;
use crate::rpg::world::placement;
use crate::rpg::world::plan::{Poi, PoiKind, Settlement, SettlementKind, WorldPlan, dist};

/// How far afield quests send you.
const REACH: f64 = 900.0;

/// What a POI is called in a quest.
pub fn poi_name(plan: &WorldPlan, p: &Poi) -> String {
    match p.kind {
        PoiKind::Inn => format!("the {} inn", placement::poi_inn_name(plan, p.id)),
        PoiKind::Waystone => "the waystone".into(),
        PoiKind::Signpost => "the signpost".into(),
        PoiKind::Watchtower => "the watchtower".into(),
        PoiKind::BanditCamp => "the bandit camp".into(),
        PoiKind::MerchantCamp => "the merchants' camp".into(),
        PoiKind::Shrine => "the wayside shrine".into(),
        PoiKind::Ruin => "the old ruin".into(),
        PoiKind::Dungeon => crate::rpg::boss::Boss::delve_name(plan, p.id),
        _ => "the old place".into(),
    }
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            if matches!(w, "the" | "of" | "a" | "for" | "at" | "in") {
                return w.to_string();
            }
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// How many offers a giver has on a given day.
fn offer_count(p: Profession, rng: &mut Rng) -> usize {
    match p {
        Profession::Lord | Profession::Guard => 2,
        Profession::Townsfolk => rng.range_usize(0, 1),
        Profession::Child => 0,
        _ => rng.range_usize(1, 2),
    }
}

/// The skill a gathering errand trains.
fn gather_skill(item: &str) -> Option<Skill> {
    let info = economy::info(item)?;
    Some(match info.kind {
        Goods::Crop => Skill::Farming,
        Goods::Ore | Goods::Metal | Goods::Gem => Skill::Mining,
        Goods::Wood => Skill::Woodcutting,
        Goods::Stone => Skill::Excavation,
        Goods::Food if item.contains("cod") || item.contains("salmon") => Skill::Fishing,
        Goods::Food => Skill::Farming,
        Goods::Lore | Goods::Magic => Skill::Magic,
        _ => return None,
    })
}

/// Today's offers from `giver` (who lives in `settlement`).
pub fn offers(plan: &WorldPlan, index: &PlanIndex, giver: &Npc, day: u64) -> Vec<Quest> {
    let Some(settlement) = plan.settlement(giver.id.settlement) else { return Vec::new() };
    let mut rng = Rng::new(combine(giver.seed ^ 0x0E57, day));
    let n = offer_count(giver.profession, &mut rng);
    let mut out: Vec<Quest> = Vec::new();
    let table = pools::templates(giver.profession);
    let mut tries = 0;
    while out.len() < n && tries < 12 {
        tries += 1;
        let Some(i) = rng.weighted_index(&table.iter().map(|(_, w)| *w).collect::<Vec<_>>()) else { break };
        let slot = out.len() as u8;
        let mut qrng = rng.fork_n(tries as u64);
        if let Some(q) = make(plan, index, giver, settlement, day, slot, &table[i].0, &mut qrng)
            && !out.iter().any(|o| o.title == q.title || std::mem::discriminant(&o.objective) == std::mem::discriminant(&q.objective))
        {
            out.push(q);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn make(
    plan: &WorldPlan,
    index: &PlanIndex,
    giver: &Npc,
    s: &Settlement,
    day: u64,
    slot: u8,
    template: &Template,
    rng: &mut Rng,
) -> Option<Quest> {
    let here = s.center;
    let layout = index.layout(s.id)?;
    let home = layout.plots.get(giver.home as usize)?;
    let giver_at = Place { name: s.name.clone(), pos: home.front(), radius: 6 };
    let near_pois = |kinds: &[PoiKind]| -> Vec<&Poi> {
        let mut v: Vec<&Poi> = plan.pois.iter().filter(|p| kinds.contains(&p.kind) && dist(p.pos, here) < REACH * 0.8).collect();
        v.sort_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)));
        v.truncate(4);
        v
    };
    let mut fills: Vec<(&str, String)> = Vec::new();
    let (objective, title, value) = match template {
        Template::Gather(items) => {
            let item = *rng.pick(items)?;
            let v = economy::value(item);
            let (lo, hi) = pools::gather_count(v);
            let n = rng.range_i32(lo as i32, hi as i32) as u32;
            let label = economy::item_label(item);
            fills.push(("{n}", n.to_string()));
            fills.push(("{thing}", label.clone()));
            let title = format!("{} for the {}", title_case(&label), capitalise(giver.profession.name()));
            let title = if giver.profession == Profession::Townsfolk { format!("{} for {}", title_case(&label), giver.name) } else { title };
            (Objective::Gather { item: item.to_string(), label, count: n }, title, (v * n) as f64 * 1.6 + 10.0)
        }
        Template::Hunt(group) => {
            let n = rng.range_i32(group.count.0 as i32, group.count.1 as i32) as u32;
            fills.push(("{n}", n.to_string()));
            fills.push(("{thing}", group.label.to_string()));
            let mobs = group.mobs.iter().map(|m| m.to_string()).collect();
            let title = match rng.below(3) {
                0 => format!("Cull the {}", title_case(group.label)),
                1 => format!("{} Trouble", title_case(group.label)),
                _ => format!("Hunting {}", title_case(group.label)),
            };
            (Objective::Hunt { mobs, label: group.label.into(), count: n, near: None }, title, (group.value * n) as f64 + 10.0)
        }
        Template::Clear => {
            let camp = *rng.pick(&near_pois(&[PoiKind::BanditCamp]))?;
            let n = rng.range_i32(BANDITS.count.0 as i32, BANDITS.count.1 as i32) as u32;
            let d = dist(camp.pos, here);
            let place = Place { name: poi_name(plan, camp), pos: camp.pos, radius: 40 };
            fills.push(("{n}", n.to_string()));
            fills.push(("{place}", place.name.clone()));
            fills.push(("{dist}", about(d)));
            fills.push(("{dir}", compass(here, camp.pos).into()));
            let mobs = BANDITS.mobs.iter().map(|m| m.to_string()).collect();
            let title = format!("Bandits to the {}", title_case(compass(here, camp.pos)));
            (Objective::Hunt { mobs, label: BANDITS.label.into(), count: n, near: Some(place) }, title, (BANDITS.value * n) as f64 + d / 10.0 + 40.0)
        }
        Template::Slay => {
            let delve = *rng.pick(&near_pois(&[PoiKind::Dungeon]))?;
            let boss = crate::rpg::boss::Boss::of(plan, delve);
            let lair = crate::rpg::boss::Boss::lair(plan, delve);
            let d = dist(delve.pos, here);
            let name = poi_name(plan, delve);
            fills.push(("{who}", boss.name.clone()));
            fills.push(("{place}", name.clone()));
            fills.push(("{dist}", about(d)));
            fills.push(("{dir}", compass(here, delve.pos).into()));
            let near = Place { name: name.clone(), pos: [lair[0], lair[2]], radius: 10 };
            let title = format!("The Lord of {}", title_case(name.trim_start_matches("the ")));
            (Objective::Hunt { mobs: vec![boss.kind.to_string()], label: boss.name.clone(), count: 1, near: Some(near) }, title, 120.0 + boss.level as f64 * 10.0 + d / 10.0)
        }
        Template::Deliver => {
            let mut others: Vec<&Settlement> = plan.settlements.iter().filter(|o| o.id != s.id && dist(o.center, here) < REACH).collect();
            others.sort_by(|a, b| dist(a.center, here).total_cmp(&dist(b.center, here)));
            others.truncate(3);
            // Lords write to other lords; innkeepers to innkeepers, if there is one.
            let to_s = *rng.pick(&others)?;
            let to_layout = index.layout(to_s.id)?;
            let people: Vec<Npc> = npc::residents(plan, to_layout)
                .into_iter()
                .filter(|id| !id.is_gate_guard())
                .filter_map(|id| npc::npc(plan, to_layout, id))
                .collect();
            let fitting: Vec<&Npc> = people.iter().filter(|n| n.profession == giver.profession).collect();
            let to = if !fitting.is_empty() && matches!(giver.profession, Profession::Lord | Profession::Innkeeper | Profession::Merchant | Profession::Priest) {
                *rng.pick(&fitting)?
            } else {
                rng.pick(&people)?
            };
            let plot = to_layout.plots.get(to.home as usize)?;
            let d = dist(to_s.center, here);
            let at = Place { name: to_s.name.clone(), pos: plot.front(), radius: 8 };
            fills.push(("{who}", to.full_name()));
            fills.push(("{where}", to_s.name.clone()));
            fills.push(("{dist}", about(d)));
            fills.push(("{dir}", compass(here, to_s.center).into()));
            let title = format!("A Letter for {}", to.name);
            (Objective::Deliver { to: to.id, to_name: to.full_name(), at }, title, d / 8.0 + 15.0)
        }
        Template::Explore(kinds) => {
            let poi = *rng.pick(&near_pois(kinds))?;
            let d = dist(poi.pos, here);
            let at = Place { name: poi_name(plan, poi), pos: poi.pos, radius: 12 };
            fills.push(("{place}", at.name.clone()));
            fills.push(("{dist}", about(d)));
            fills.push(("{dir}", compass(here, poi.pos).into()));
            let title = format!("Visit {}", title_case(&at.name));
            (Objective::Explore { at }, title, d / 10.0 + 15.0)
        }
        Template::Practice(skills) => {
            let skill = *rng.pick(skills)?;
            let xp = rng.range_i32(6, 16) as u32 * 50;
            fills.push(("{skill}", skill.name().to_string()));
            (Objective::Practice { skill, xp }, format!("Practise {}", skill.name()), xp as f64 / 5.0)
        }
    };
    // The giver's words.
    // Each of a day's offers opens differently.
    let openers = pools::ask_opener(giver.traits[0]);
    let opener = openers[(rng.below(openers.len() as u64) as usize + slot as usize) % openers.len()];
    let body = rng.pick(pools::ask_body(template, giver.profession)).copied().unwrap_or("");
    let mut text = format!("{opener} {body}");
    for (k, v) in &fills {
        text = text.replace(k, v);
    }
    let text = capitalise(text.trim());
    let reward = reward(giver, s, &objective, value, rng);
    Some(Quest {
        id: QuestId { giver: giver.id, day: day as u32, slot },
        title,
        text,
        giver_name: giver.full_name(),
        giver_at,
        objective,
        reward,
        story: None,
    })
}

fn reward(giver: &Npc, s: &Settlement, objective: &Objective, value: f64, rng: &mut Rng) -> Reward {
    let wealth = match s.kind {
        SettlementKind::Capital => 1.5,
        SettlementKind::Town => 1.2,
        SettlementKind::Village => 1.0,
        SettlementKind::Hamlet => 0.85,
    };
    let mood = if giver.has(Trait::Greedy) {
        0.8
    } else if giver.has(Trait::Kind) {
        1.1
    } else {
        1.0
    };
    let lordly = if giver.profession == Profession::Lord { 1.5 } else { 1.0 };
    let coins = (value * wealth * mood * lordly).round().max(5.0) as u32;
    let skill = match objective {
        Objective::Gather { item, .. } => gather_skill(item),
        Objective::Hunt { .. } => Some(*rng.pick(&[Skill::Swords, Skill::Axes, Skill::Archery, Skill::Defense]).unwrap_or(&Skill::Swords)),
        Objective::Explore { .. } | Objective::Deliver { .. } | Objective::Meet { .. } => Some(Skill::Acrobatics),
        Objective::Slay { .. } | Objective::Trial { .. } => Some(Skill::Defense),
        // The practice was the point; the reward is coin.
        Objective::Practice { .. } => None,
    };
    let skill_xp = skill.map(|s| (s, ((value * 2.5).round() as u32).clamp(20, 600)));
    let item = rng.chance(0.3).then(|| {
        let pool: &[(&str, u32)] = match giver.profession {
            Profession::Farmer => &[("minecraft:bread", 6), ("minecraft:baked_potato", 8), ("minecraft:pumpkin_pie", 3)],
            Profession::Blacksmith => &[("minecraft:iron_ingot", 4), ("minecraft:iron_pickaxe", 1), ("minecraft:shield", 1)],
            Profession::Innkeeper => &[("minecraft:cooked_beef", 6), ("minecraft:cake", 1), ("minecraft:honey_bottle", 3)],
            Profession::Priest => &[("minecraft:golden_apple", 1), ("minecraft:experience_bottle", 3), ("minecraft:candle", 4)],
            Profession::Guard => &[("minecraft:arrow", 24), ("minecraft:iron_sword", 1), ("minecraft:shield", 1)],
            Profession::Scholar => &[("minecraft:experience_bottle", 4), ("minecraft:book", 3), ("minecraft:lapis_lazuli", 8)],
            Profession::Lord => &[("minecraft:diamond", 2), ("minecraft:golden_apple", 1), ("minecraft:emerald", 4)],
            _ => &[("minecraft:bread", 4), ("minecraft:torch", 16), ("minecraft:lantern", 2), ("minecraft:emerald", 1)],
        };
        let (id, n) = *rng.pick(pool).unwrap_or(&("minecraft:bread", 4));
        (id.to_string(), n)
    });
    let tome_odds = match giver.profession {
        Profession::Scholar | Profession::Priest => 0.25,
        Profession::Lord => 0.2,
        _ if value > 80.0 => 0.08,
        _ => 0.0,
    };
    Reward { coins, skill_xp, xp: (value / 3.0).round() as u32 + 5, item, tome: rng.chance(tome_odds) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::npc::residents;
    use crate::rpg::util::codec::Codec;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;
    use std::collections::HashSet;

    #[test]
    fn givers_offer_varied_sensible_quests() {
        let plan = plan(17, &mut FakeTerrain { seed: 17 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let mut kinds = HashSet::new();
        let mut titles = HashSet::new();
        let mut total = 0;
        for s in &plan.settlements {
            let layout = index.layout(s.id).unwrap();
            for id in residents(&plan, layout) {
                let n = npc::npc(&plan, layout, id).unwrap();
                for day in 0..3 {
                    let qs = offers(&plan, &index, &n, day);
                    assert_eq!(qs, offers(&plan, &index, &n, day), "same offers all day");
                    for q in qs {
                        total += 1;
                        assert!(!q.text.contains('{') && !q.title.is_empty(), "{}: {}", q.title, q.text);
                        assert!(q.reward.coins >= 5);
                        assert_eq!(q.id.giver, n.id);
                        assert_eq!(Quest::from_bytes(&q.to_bytes()).unwrap(), q);
                        if let Objective::Deliver { to, .. } = &q.objective {
                            assert_ne!(to.settlement, s.id, "letters go elsewhere");
                        }
                        kinds.insert(std::mem::discriminant(&q.objective));
                        titles.insert(q.title.clone());
                    }
                }
            }
        }
        assert!(total > 200, "{total} offers");
        assert_eq!(kinds.len(), 5, "every kind of objective comes up");
        assert!(titles.len() > 60, "{} distinct titles", titles.len());
    }
}
