//! Prints a settlement's residents and a few conversations, for reading the dialogue.
//!
//!     cargo run --release --manifest-path core-tests/Cargo.toml --example npcs -- <seed> [settlement-id]
use rpg_core_tests::rpg::npc::{dialogue, npc, residents, schedule};
use rpg_core_tests::rpg::world::{index, planner, terrain};

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let id: u16 = args.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let config = planner::PlanConfig::default();
    let plan = planner::plan(seed, &mut terrain::FakeTerrain { seed }, &config);
    let idx = index::PlanIndex::build(&plan);
    let s = plan.settlement(id).expect("no such settlement");
    let layout = idx.layout(id).unwrap();
    let ids = residents(&plan, layout);
    println!("{} ({}) has {} residents", s.name, s.kind.name(), ids.len());
    for (i, rid) in ids.iter().enumerate() {
        let n = npc(&plan, layout, *rid).unwrap();
        let day = schedule::target(layout, s.center, &n, 6000);
        println!("  {} — {} [{}, {}] works at {:?}", n.full_name(), n.profession.title(&s.name), n.traits[0].name(), n.traits[1].name(), day.pos);
        if i < 6 {
            let log = Default::default();
            let have = |_: &str| 0;
            let scene = dialogue::Scene { plan: &plan, layout, settlement: s, day_time: 2000 + i as u64 * 3000, player: "Steve", entity: 1, index: &idx, quests: &log, have: &have, held: None, standing: rpg_core_tests::rpg::faction::Standing::Neutral, story: None };
            println!("    > {}", dialogue::open(&n, &scene).text);
            for c in [dialogue::Choice::Talk, dialogue::Choice::Directions] {
                println!("    [{}] {}", c.label(), dialogue::answer(&n, &scene, c).view.unwrap().text);
            }
        }
    }
}
