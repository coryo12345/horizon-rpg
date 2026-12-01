//! The server's balance settings (`rpg::config`), kept per world in `serverconfig/rpg-server.toml`
//! and reloaded when the file changes.
use super::log::rpg_warn;
use crate::rpg::MOD_ID;
use crate::rpg::config::{Config, DEFAULT_TEXT};
use mod_api::{ConfigFile, ConfigKind, RegisterConfigsEvent};
use std::sync::RwLock;

static CONFIG: RwLock<Option<Config>> = RwLock::new(None);

/// The current settings (the defaults until the world's file is read).
pub fn get() -> Config {
    CONFIG.read().ok().and_then(|c| c.clone()).unwrap_or_default()
}

pub fn register(event: &mut RegisterConfigsEvent<'_>) {
    event.configs.push(mod_api::Config::new(MOD_ID, ConfigKind::Server, DEFAULT_TEXT));
}

/// A config file was read or changed: if it's ours, use it.
pub fn load(file: &ConfigFile) {
    if file.mod_id != MOD_ID || file.kind != ConfigKind::Server {
        return;
    }
    let (config, problems) = Config::parse(&file.text);
    for p in problems {
        rpg_warn!("{}: {p}", file.file);
    }
    if let Ok(mut c) = CONFIG.write() {
        *c = Some(config);
    }
}
