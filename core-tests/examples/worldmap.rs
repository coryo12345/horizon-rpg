//! Renders a planned world over fake terrain, for eyeballing the planner.
//!
//!     cargo run --release --manifest-path core-tests/Cargo.toml --example worldmap -- <seed> <out.ppm>
use rpg_core_tests::rpg::world::{map, planner, terrain};

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let out = args.next().unwrap_or_else(|| format!("worldmap-{seed}.ppm"));
    let config = planner::PlanConfig::default();
    let mut fake = terrain::FakeTerrain { seed };
    let grid = terrain::TerrainGrid::sample(&mut fake, config.radius, config.cell);
    let started = std::time::Instant::now();
    let plan = planner::plan_on_grid(seed, &grid, &config);
    eprintln!("planned in {:?}", started.elapsed());
    for k in &plan.kingdoms {
        let cap = &plan.settlements[k.capital as usize];
        eprintln!("{} ({:?}, {}) capital {} at {:?}", k.full_name(), k.family, k.temperament.name(), cap.name, cap.center);
    }
    for s in &plan.settlements {
        eprintln!("  {:<8} {:<16} {:?} kingdom {}{}", s.kind.name(), s.name, s.center, s.kingdom, if s.starter { " (starter)" } else { "" });
    }
    eprintln!("{} roads, {} places", plan.roads.len(), plan.pois.len());
    let img = map::render(&plan, &grid, 4);
    std::fs::write(&out, img.to_ppm()).expect("write map");
    eprintln!("wrote {out}");
}
