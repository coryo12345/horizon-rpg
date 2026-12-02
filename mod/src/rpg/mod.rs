//! The engine-free core of Horizon RPG.
//!
//! **Nothing under `mod/src/rpg` may use `mod_api`.** Every system here is plain Rust: it takes
//! data in and returns decisions out, and the Horizon adapter in `mod/src/game` applies them.
//! That keeps the logic unit-testable (`tools/test.sh`) and makes moving to a new Horizon build
//! a matter of updating the adapter only.
//!
//! Paths inside the core use `crate::rpg::…`: the mod and the test harness both mount this
//! directory as the `rpg` module.
pub mod abilities;
pub mod actions;
pub mod artifacts;
pub mod boss;
pub mod config;
pub mod economy;
pub mod faction;
pub mod loot;
pub mod magic;
pub mod mounts;
pub mod net;
pub mod npc;
pub mod profile;
pub mod quest;
pub mod skills;
pub mod story;
pub mod targeting;
pub mod timeline;
pub mod trial;
pub mod ui;
pub mod world;
pub mod util;

/// The mod's id and namespace.
pub const MOD_ID: &str = "rpg";
