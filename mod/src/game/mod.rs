//! The Horizon adapter: everything that touches `mod_api`. Each module turns game events into
//! core calls and applies the results. Keep game rules in `crate::rpg`.
pub mod log;
pub mod magic;
pub mod net;
pub mod npc;
pub mod abilities;
pub mod artifacts;
pub mod attachments;
pub mod client;
pub mod commands;
pub mod config;
pub mod delves;
pub mod factions;
pub mod gear;
pub mod players;
pub mod mounts;
pub mod pulses;
pub mod quests;
pub mod shops;
pub mod registry;
pub mod session;
pub mod skills;
pub mod spells;
pub mod story;
pub mod text;
pub mod trials;
pub mod worldgen;
