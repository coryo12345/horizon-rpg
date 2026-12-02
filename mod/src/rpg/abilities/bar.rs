//! The ability bar's slots and the cooldowns of what's on it. The bar has pages of
//! [`BAR_SLOTS`] slots, one shown (and keyed) at a time; slots are numbered across all pages
//! (page 2's first slot is 5).
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use std::collections::BTreeMap;

/// Slots on a page: one per key.
pub const BAR_SLOTS: usize = 5;
/// Pages a player can cycle through.
pub const BAR_PAGES: usize = 3;
/// Slots across every page.
pub const TOTAL_SLOTS: usize = BAR_SLOTS * BAR_PAGES;

/// The page a slot is on, as the bar shows it ("I", "II", "III").
pub fn page_name(slot: usize) -> &'static str {
    ["I", "II", "III"].get(slot / BAR_SLOTS).copied().unwrap_or("?")
}

/// What's in each slot (an action key), and which page is showing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AbilityBar {
    slots: [Option<String>; TOTAL_SLOTS],
    page: u8,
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

    /// Where `key` is, if anywhere.
    pub fn find(&self, key: &str) -> Option<usize> {
        self.slots.iter().position(|s| s.as_deref() == Some(key))
    }

    /// Puts `key` in the first empty slot (the showing page first, then the others in order),
    /// unless it's already on the bar. Returns the slot.
    pub fn assign(&mut self, key: &str) -> Option<usize> {
        if self.contains(key) {
            return None;
        }
        let start = self.page as usize * BAR_SLOTS;
        let order = (start..start + BAR_SLOTS).chain((0..TOTAL_SLOTS).filter(|i| !(start..start + BAR_SLOTS).contains(i)));
        let slot = order.into_iter().find(|i| self.slots[*i].is_none())?;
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

    pub fn slots(&self) -> &[Option<String>; TOTAL_SLOTS] {
        &self.slots
    }

    /// The page showing (0-based).
    pub fn page(&self) -> usize {
        self.page as usize
    }

    pub fn set_page(&mut self, page: usize) {
        self.page = (page % BAR_PAGES) as u8;
    }

    /// The slot that key `i` (0–4) uses on the showing page.
    pub fn keyed(&self, i: usize) -> usize {
        self.page() * BAR_SLOTS + i
    }
}

impl Codec for AbilityBar {
    fn encode(&self, w: &mut Writer) {
        for s in &self.slots {
            s.encode(w);
        }
        w.u8(self.page);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut bar = AbilityBar::default();
        for i in 0..TOTAL_SLOTS {
            if r.is_empty() {
                return Ok(bar); // a save from a version with fewer slots
            }
            bar.slots[i] = Option::<String>::decode(r)?;
        }
        if !r.is_empty() {
            bar.set_page(r.u8()? as usize);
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
        // The first page is full: the next goes to page two.
        assert_eq!(bar.assign("full"), Some(BAR_SLOTS));
        bar.set(99, Some("x".into())); // out of range: ignored
        // Showing page three, new actions land there first.
        bar.set_page(2);
        assert_eq!(bar.keyed(0), 2 * BAR_SLOTS);
        assert_eq!(bar.assign("page3"), Some(2 * BAR_SLOTS));
        assert_eq!(bar.find("page3"), Some(10));
        assert_eq!((page_name(0), page_name(7), page_name(14)), ("I", "II", "III"));
        bar.set_page(BAR_PAGES);
        assert_eq!(bar.page(), 0);
    }

    #[test]
    fn codecs() {
        let mut bar = AbilityBar::default();
        bar.set(2, Some("leap".into()));
        bar.set(12, Some("dash".into()));
        bar.set_page(1);
        assert_eq!(AbilityBar::from_bytes(&bar.to_bytes()).unwrap(), bar);
        // A five-slot bar from before pages loads onto page one.
        let mut w = Writer::new();
        for i in 0..BAR_SLOTS {
            (if i == 1 { Some("leap".to_string()) } else { None }).encode(&mut w);
        }
        let old = AbilityBar::from_bytes(w.as_bytes()).unwrap();
        assert_eq!((old.get(1), old.page()), (Some("leap"), 0));
        let mut cd = Cooldowns::default();
        cd.start("leap", 500);
        assert_eq!(cd.remaining("leap", 400), 100);
        assert_eq!(cd.remaining("leap", 600), 0);
        assert_eq!(Cooldowns::from_bytes(&cd.to_bytes()).unwrap(), cd);
        cd.prune(501);
        assert_eq!(cd.ready_at("leap"), None);
    }
}
