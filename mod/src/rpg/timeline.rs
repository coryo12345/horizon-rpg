//! A queue of things due at a game tick: effects that play out over a few seconds (a meteor's
//! fall, a whirlwind's spins, a gravity well's pulls) schedule their next step here.

/// Items due at a tick, taken in due order (ties keep the order they were added).
#[derive(Debug)]
pub struct Timeline<T> {
    items: Vec<(u64, T)>,
}

impl<T> Default for Timeline<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Timeline<T> {
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Adds `item`, due at tick `due`.
    pub fn at(&mut self, due: u64, item: T) {
        self.items.push((due, item));
    }

    /// Takes every item due by `now` that `pick` accepts, earliest first. The rest stay.
    pub fn take_due(&mut self, now: u64, mut pick: impl FnMut(&T) -> bool) -> Vec<T> {
        let mut due = Vec::new();
        let mut rest = Vec::with_capacity(self.items.len());
        for (at, item) in self.items.drain(..) {
            if at <= now && pick(&item) {
                due.push((at, item));
            } else {
                rest.push((at, item));
            }
        }
        self.items = rest;
        // Stable: same-tick items keep their order.
        due.sort_by_key(|(at, _)| *at);
        due.into_iter().map(|(_, item)| item).collect()
    }

    /// Drops every item `pick` matches (a player left, a level unloaded).
    pub fn cancel(&mut self, mut pick: impl FnMut(&T) -> bool) {
        self.items.retain(|(_, item)| !pick(item));
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_due_in_order() {
        let mut t = Timeline::new();
        t.at(10, "b");
        t.at(5, "a");
        t.at(10, "c");
        t.at(20, "later");
        assert!(t.take_due(4, |_| true).is_empty());
        assert_eq!(t.take_due(10, |_| true), vec!["a", "b", "c"]);
        assert_eq!(t.len(), 1);
        assert_eq!(t.take_due(100, |_| true), vec!["later"]);
        assert!(t.is_empty());
    }

    #[test]
    fn picks_and_cancels() {
        let mut t = Timeline::new();
        t.at(1, ("overworld", 1));
        t.at(1, ("nether", 2));
        t.at(1, ("overworld", 3));
        assert_eq!(t.take_due(1, |(d, _)| *d == "nether"), vec![("nether", 2)]);
        t.cancel(|(_, n)| *n == 3);
        assert_eq!(t.take_due(1, |_| true), vec![("overworld", 1)]);
    }
}
