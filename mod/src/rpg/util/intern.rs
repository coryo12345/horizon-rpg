//! Interned strings: generators compose block-state strings at run time (a wood type, a facing),
//! and the builder keeps `&'static str`s. The set of distinct states is small and bounded, so
//! leaking each once is fine.
use std::collections::HashSet;
use std::sync::Mutex;

static STRINGS: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);

/// The one static copy of `s`.
pub fn intern(s: &str) -> &'static str {
    let mut guard = STRINGS.lock().unwrap_or_else(|p| p.into_inner());
    let set = guard.get_or_insert_with(HashSet::new);
    if let Some(found) = set.get(s) {
        return found;
    }
    let leaked: &'static str = Box::leak(s.to_owned().into_boxed_str());
    set.insert(leaked);
    leaked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interns_once() {
        let a = intern(&format!("minecraft:{}_stairs", "oak"));
        let b = intern("minecraft:oak_stairs");
        assert_eq!(a, b);
        assert!(std::ptr::eq(a, b));
    }
}
