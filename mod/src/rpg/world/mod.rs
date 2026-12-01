//! The world plan: procedural kingdoms, settlements, roads and roadside places, planned once
//! per world from its seed and terrain.
pub mod atlas;
pub mod build;
pub mod index;
pub mod map;
pub mod names;
pub mod plan;
pub mod placement;
pub mod planner;
pub mod roads;
pub mod settlement;
pub mod terrain;

pub use plan::{Kingdom, Poi, PoiKind, Road, RoadTier, Settlement, SettlementKind, WorldPlan};
pub use planner::{PlanConfig, plan};
