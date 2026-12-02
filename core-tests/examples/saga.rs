//! Prints a world's main story, step by step: `cargo run --manifest-path core-tests/Cargo.toml --example saga [seed]`.
use rpg_core_tests::rpg::story::Saga;
use rpg_core_tests::rpg::world::index::PlanIndex;
use rpg_core_tests::rpg::world::planner::{PlanConfig, plan};
use rpg_core_tests::rpg::world::terrain::FakeTerrain;

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(11);
    let p = plan(seed, &mut FakeTerrain { seed }, &PlanConfig::default());
    let index = PlanIndex::build(&p);
    let Some(s) = Saga::of(&p, &index) else { return println!("no story") };
    println!("{:?}\n", s.lore);
    let mut chapter = usize::MAX;
    for (i, step) in s.steps.iter().enumerate() {
        if step.chapter as usize != chapter {
            chapter = step.chapter as usize;
            println!("\n===== {} =====", s.chapters[chapter].heading());
        }
        println!("\n[{i}] {} — {}", step.title, step.brief);
        println!("    objective: {}", step.objective.describe());
        for l in &step.begin { println!("    > {l}"); }
        for (n, pg) in step.speech.iter().enumerate() { println!("    p{n} ({}): {pg}", pg.len()); }
        if !step.reply.is_empty() { println!("    reply: {}", step.reply); }
        if let Some(f) = &step.foe { println!("    foe: {} ({}, L{}, {:.0}hp, {:?}) taunt: {}", f.name, f.kind, f.level, f.health, f.tier, f.taunt); }
        for l in &step.end { println!("    < {l}"); }
        println!("    reward: {}{}{}", step.reward.describe(), step.gear.map(|g| format!(" + {:?} gear L{}", g.rarity, g.level)).unwrap_or_default(), step.shard.as_ref().map(|s| format!(" + shard of {s}")).unwrap_or_default());
    }
}
