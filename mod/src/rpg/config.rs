//! Server balance settings, read from a small TOML file (`serverconfig/rpg-server.toml` in each
//! world). Unknown keys and bad values are reported and ignored, so an old or hand-edited file
//! never stops a server.

/// Every knob, with its default.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Multiplies all skill XP.
    pub xp_multiplier: f64,
    /// Multiplies quest coin rewards.
    pub quest_reward_multiplier: f64,
    /// Chance a monster a player kills drops a piece of gear.
    pub gear_drop_chance: f64,
    /// Multiplies the chance monsters drop spell tomes.
    pub tome_drop_multiplier: f64,
    /// Days before a cleared delve fills up again.
    pub delve_reset_days: u32,
    /// Whether travellers walk the roads.
    pub travellers: bool,
    /// At most this many travellers near one player.
    pub travellers_near_player: u32,
    /// Residents move in when a player comes this close to their home (blocks).
    pub resident_reach: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            xp_multiplier: 1.0,
            quest_reward_multiplier: 1.0,
            gear_drop_chance: 0.035,
            tome_drop_multiplier: 1.0,
            delve_reset_days: 3,
            travellers: true,
            travellers_near_player: 2,
            resident_reach: 80.0,
        }
    }
}

/// The file written when there is none, documenting every key.
pub const DEFAULT_TEXT: &str = "\
# Horizon RPG server settings (this world). Changes apply within a second of saving.

# Multiplies all skill XP.
xp_multiplier = 1.0
# Multiplies the coins quests pay.
quest_reward_multiplier = 1.0
# Chance (0 to 1) a monster killed by a player drops a piece of gear.
gear_drop_chance = 0.035
# Multiplies the chance monsters drop spell tomes.
tome_drop_multiplier = 1.0
# Days before a cleared delve's boss and guards return.
delve_reset_days = 3
# Travellers (merchants, wardens, pilgrims) walk the roads.
travellers = true
# At most this many travellers near one player.
travellers_near_player = 2
# Residents move into their homes when a player comes this close (blocks).
resident_reach = 80
";

impl Config {
    /// Parses `key = value` lines (comments with `#`). Returns the config and any problems.
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut problems = Vec::new();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                problems.push(format!("line {}: expected `key = value`", n + 1));
                continue;
            };
            let (key, value) = (key.trim(), value.trim().trim_matches('"'));
            let num = || value.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
            let ok = match key {
                "xp_multiplier" => num().map(|v| c.xp_multiplier = v.min(100.0)),
                "quest_reward_multiplier" => num().map(|v| c.quest_reward_multiplier = v.min(100.0)),
                "gear_drop_chance" => num().map(|v| c.gear_drop_chance = v.min(1.0)),
                "tome_drop_multiplier" => num().map(|v| c.tome_drop_multiplier = v.min(100.0)),
                "delve_reset_days" => num().map(|v| c.delve_reset_days = v.min(365.0) as u32),
                "travellers" => value.parse::<bool>().ok().map(|v| c.travellers = v),
                "travellers_near_player" => num().map(|v| c.travellers_near_player = v.min(10.0) as u32),
                "resident_reach" => num().map(|v| c.resident_reach = v.clamp(16.0, 256.0)),
                _ => {
                    problems.push(format!("line {}: unknown key `{key}`", n + 1));
                    continue;
                }
            };
            if ok.is_none() {
                problems.push(format!("line {}: bad value for `{key}`: {value}", n + 1));
            }
        }
        (c, problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_reads_as_the_defaults() {
        let (c, problems) = Config::parse(DEFAULT_TEXT);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(c, Config::default());
    }

    #[test]
    fn edits_apply_and_mistakes_are_reported() {
        let (c, p) = Config::parse("xp_multiplier = 2.5\ntravellers = false\ngear_drop_chance = 7\nfoo = 1\ndelve_reset_days = -1\nnonsense");
        assert_eq!(c.xp_multiplier, 2.5);
        assert!(!c.travellers);
        assert_eq!(c.gear_drop_chance, 1.0, "clamped");
        assert_eq!(c.delve_reset_days, 3, "bad value ignored");
        assert_eq!(p.len(), 3, "{p:?}");
    }
}
