//! Minimal logging: the native mod has no `log` crate, so warnings go to stderr (the game log)
//! with an `[rpg]` tag.

/// Logs a warning line tagged with the mod id.
macro_rules! rpg_warn {
    ($($arg:tt)*) => { eprintln!("[rpg] WARN {}", format_args!($($arg)*)) };
}
pub(crate) use rpg_warn;
