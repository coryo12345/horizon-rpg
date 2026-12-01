//! Prints the quests a settlement's residents offer, for reading the generated text.
//!
//!     cargo run --release --manifest-path core-tests/Cargo.toml --example quests -- <seed> [settlement-id] [day]
use rpg_core_tests::rpg::npc::{npc, residents};
use rpg_core_tests::rpg::quest::generate::offers;
use rpg_core_tests::rpg::world::{index, planner, terrain};

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let id: u16 = args.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let day: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let plan = planner::plan(seed, &mut terrain::FakeTerrain { seed }, &planner::PlanConfig::default());
    let idx = index::PlanIndex::build(&plan);
    let s = plan.settlement(id).expect("no such settlement");
    let layout = idx.layout(id).unwrap();
    println!("{} ({}), day {day}", s.name, s.kind.name());
    for rid in residents(&plan, layout) {
        let n = npc(&plan, layout, rid).unwrap();
        for q in offers(&plan, &idx, &n, day) {
            println!("[{}] {} ({}, {})", q.title, n.full_name(), n.profession.name(), n.traits[0].name());
            println!("    \"{}\"", q.text);
            println!("    -> {} | reward: {}", q.objective.describe(), q.reward.describe());
        }
    }
}
