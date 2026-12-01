//! The engine-free core of Horizon RPG.
//!
//! **Nothing under `src/rpg` may use `mod_api`.** Every system here is plain Rust: it takes data
//! in and returns decisions out, and the Horizon adapter in `src/game` applies them. That keeps
//! the logic unit-testable (`cargo test --manifest-path core-tests/Cargo.toml`) and makes moving
//! to a new Horizon build a matter of updating the adapter only.
//!
//! Paths inside the core use `crate::rpg::…`: the mod and the test harness both mount this
//! directory as the `rpg` module.
pub mod util;

/// The mod's id and namespace.
pub const MOD_ID: &str = "rpg";
