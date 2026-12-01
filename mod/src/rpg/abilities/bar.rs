//! The ability bar's slots and the cooldowns of what's on it.
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use std::collections::BTreeMap;

pub const BAR_SLOTS: usize = 5;

/// What's in each slot: an action key (an ability's key now; spells later).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AbilityBar {
    slots: [Option<String>; BAR_SLOTS],
}

impl AbilityBar {
    pub fn get(&self, slot: usize) -> Option<&str> {
        self.slots.get(slot)?.as_deref()
    }

    pub fn set(&mut self, slot: usize, key: Option<String>) {
        if let Some(s) = self.slots.get_mut(slot) {
            *s = key;
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.slots.iter().any(|s| s.as_deref() == Some(key))
    }

    /// Puts `key` in the first empty slot, unless it's already on the bar. Returns the slot.
    pub fn assign(&mut self, key: &str) -> Option<usize> {
        if self.contains(key) {
            return None;
        }
        let slot = self.slots.iter().position(Option::is_none)?;
        self.slots[slot] = Some(key.to_string());
        Some(slot)
    }

    /// Takes `key` off the bar wherever it is.
    pub fn remove(&mut self, key: &str) {
        for s in &mut self.slots {
            if s.as_deref() == Some(key) {
                *s = None;
            }
        }
    }

    pub fn slots(&self) -> &[Option<String>; BAR_SLOTS] {
        &self.slots
    }
}

impl Codec for AbilityBar {
    fn encode(&self, w: &mut Writer) {
        for s in &self.slots {
            s.encode(w);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut bar = AbilityBar::default();
        for i in 0..BAR_SLOTS {
            if r.is_empty() {
                break; // a save from a version with fewer slots
            }
            bar.slots[i] = Option::<String>::decode(r)?;
        }
        Ok(bar)
    }
}

/// When each action is ready again, as a game tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cooldowns {
    ready_at: BTreeMap<String, u64>,
}

impl Cooldowns {
    pub fn start(&mut self, key: &str, ready_at: u64) {
        self.ready_at.insert(key.to_string(), ready_at);
    }

    /// Ticks until `key` is ready (0 when ready).
    pub fn remaining(&self, key: &str, now: u64) -> u64 {
        self.ready_at.get(key).map_or(0, |&t| t.saturating_sub(now))
    }

    pub fn ready_at(&self, key: &str) -> Option<u64> {
        self.ready_at.get(key).copied()
    }

    /// Drops entries that have expired, keeping saves small.
    pub fn prune(&mut self, now: u64) {
        self.ready_at.retain(|_, t| *t > now);
    }

    /// Clears every cooldown (admin).
    pub fn clear(&mut self) {
        self.ready_at.clear();
    }
}

impl Codec for Cooldowns {
    fn encode(&self, w: &mut Writer) {
        self.ready_at.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(Self { ready_at: BTreeMap::decode(r)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assign_and_remove() {
        let mut bar = AbilityBar::default();
        assert_eq!(bar.assign("leap"), Some(0));
        assert_eq!(bar.assign("leap"), None);
        assert_eq!(bar.assign("dash"), Some(1));
        bar.remove("leap");
        assert_eq!(bar.get(0), None);
        assert_eq!(bar.assign("volley"), Some(0));
        for k in ["a", "b", "c"] {
            bar.assign(k);
        }
        assert_eq!(bar.assign("full"), None);
        bar.set(99, Some("x".into())); // out of range: ignored
    }

    #[test]
    fn codecs() {
        let mut bar = AbilityBar::default();
        bar.set(2, Some("leap".into()));
        assert_eq!(AbilityBar::from_bytes(&bar.to_bytes()).unwrap(), bar);
        let mut cd = Cooldowns::default();
        cd.start("leap", 500);
        assert_eq!(cd.remaining("leap", 400), 100);
        assert_eq!(cd.remaining("leap", 600), 0);
        assert_eq!(Cooldowns::from_bytes(&cd.to_bytes()).unwrap(), cd);
        cd.prune(501);
        assert_eq!(cd.ready_at("leap"), None);
    }
}
