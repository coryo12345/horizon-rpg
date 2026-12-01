//! Procedural languages. Each kingdom gets a [`Language`]: a family's sound palette, randomly
//! narrowed per world. Every name in that kingdom (places, people) is built from it, so a
//! kingdom's names sound related, and two worlds never share them.
use crate::rpg::util::rng::Rng;

/// A family of sounds a language is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Hard consonants, short vowels: Thorvik, Skarholm.
    Northern,
    /// Soft and flowing: Aelindra, Sylvaren.
    Sylvan,
    /// Round, heavy: Durmoth, Karrag.
    Highland,
    /// Bright and open: Casavela, Ombria.
    Southern,
    /// Desert-sung: Zahrim, Qessara.
    Dune,
}

impl Family {
    pub const ALL: [Family; 5] = [Family::Northern, Family::Sylvan, Family::Highland, Family::Southern, Family::Dune];

    fn onsets(self) -> &'static [&'static str] {
        match self {
            Family::Northern => &["th", "sk", "br", "h", "v", "g", "k", "st", "r", "fr", "j", "b", "d", "sv", "t"],
            Family::Sylvan => &["l", "s", "th", "f", "n", "m", "el", "v", "r", "ae", "c", "ph", "y", "il", "n"],
            Family::Highland => &["d", "g", "k", "br", "dr", "gr", "m", "t", "b", "kh", "z", "ur", "h", "b", "gl"],
            Family::Southern => &["c", "v", "m", "l", "s", "p", "r", "b", "t", "d", "f", "g", "al", "or", "es"],
            Family::Dune => &["z", "q", "s", "k", "h", "j", "r", "m", "n", "sh", "kh", "a", "t", "d", "b"],
        }
    }

    fn vowels(self) -> &'static [&'static str] {
        match self {
            Family::Northern => &["a", "o", "e", "i", "u", "y", "ø", "ei"],
            Family::Sylvan => &["a", "e", "i", "ae", "ia", "ie", "y", "ea"],
            Family::Highland => &["u", "o", "a", "or", "ur", "e", "au", "ar"],
            Family::Southern => &["a", "e", "i", "o", "ia", "ea", "io", "ue"],
            Family::Dune => &["a", "i", "u", "aa", "e", "ai", "ah", "ei"],
        }
    }

    fn codas(self) -> &'static [&'static str] {
        match self {
            Family::Northern => &["r", "n", "k", "rn", "ld", "st", "g", "", "", "nd"],
            Family::Sylvan => &["n", "l", "s", "th", "", "", "r", "ll", "nn", "ss"],
            Family::Highland => &["m", "th", "g", "rk", "k", "d", "z", "", "rg", "n"],
            Family::Southern => &["n", "l", "r", "s", "", "", "", "nt", "rr", "ss"],
            Family::Dune => &["m", "r", "n", "s", "d", "", "", "q", "sh", "z"],
        }
    }

    /// Endings that mark a place (a town, a hold).
    fn place_suffixes(self) -> &'static [&'static str] {
        match self {
            Family::Northern => &["holm", "vik", "gard", "heim", "fjord", "stad", "by", "berg", "ness", "dal"],
            Family::Sylvan => &["dell", "wyn", "mere", "aran", "ith", "lin", "athil", "orn", "eth", "vale"],
            Family::Highland => &["dun", "moth", "hold", "kar", "durn", "gat", "rock", "deep", "mar", "thal"],
            Family::Southern => &["ia", "ona", "ara", "ella", "ino", "ante", "osa", "ica", "ento", "ena"],
            Family::Dune => &["abad", "esh", "ira", "an", "qar", "im", "ah", "ast", "uun", "ar"],
        }
    }

    /// Endings for given names.
    fn person_suffixes(self) -> &'static [&'static str] {
        match self {
            Family::Northern => &["", "", "a", "i", "rik", "mund", "hild", "ulf", "bjorn", "dis"],
            Family::Sylvan => &["", "", "iel", "wen", "las", "ra", "eth", "ion", "ya", "ith"],
            Family::Highland => &["", "", "in", "a", "ar", "ok", "ur", "ga", "ric", "oth"],
            Family::Southern => &["", "", "o", "a", "io", "ia", "ez", "ina", "ano", "elle"],
            Family::Dune => &["", "", "a", "im", "ir", "ah", "un", "ia", "ad", "esh"],
        }
    }
}

/// One kingdom's language: a narrowed, weighted subset of its family's sounds.
#[derive(Clone, Debug, PartialEq)]
pub struct Language {
    pub family: Family,
    onsets: Vec<&'static str>,
    vowels: Vec<&'static str>,
    codas: Vec<&'static str>,
    place_suffixes: Vec<&'static str>,
    person_suffixes: Vec<&'static str>,
    /// Syllables in a name before its suffix: 1 or 2, weighted.
    long_names: f64,
}

fn subset(rng: &mut Rng, from: &[&'static str], keep: usize) -> Vec<&'static str> {
    let mut v = from.to_vec();
    rng.shuffle(&mut v);
    v.truncate(keep.min(v.len()).max(1));
    v
}

impl Language {
    pub fn new(family: Family, rng: &mut Rng) -> Self {
        Language {
            family,
            onsets: subset(rng, family.onsets(), 9),
            vowels: subset(rng, family.vowels(), 5),
            codas: subset(rng, family.codas(), 6),
            place_suffixes: subset(rng, family.place_suffixes(), 5),
            person_suffixes: subset(rng, family.person_suffixes(), 7),
            long_names: rng.range_f64(0.2, 0.6),
        }
    }

    fn syllable(&self, rng: &mut Rng, coda: bool) -> String {
        let mut s = String::new();
        s.push_str(rng.pick(&self.onsets).unwrap_or(&"t"));
        s.push_str(rng.pick(&self.vowels).unwrap_or(&"a"));
        if coda {
            s.push_str(rng.pick(&self.codas).unwrap_or(&""));
        }
        s
    }

    /// A root word: one or two syllables.
    fn root(&self, rng: &mut Rng) -> String {
        let coda = rng.chance(0.5);
        let mut root = self.syllable(rng, coda);
        if rng.chance(self.long_names) {
            let coda = rng.chance(0.3);
            root.push_str(&self.syllable(rng, coda));
        }
        root
    }

    /// A place name: root + place suffix, smoothed.
    pub fn place_name(&self, rng: &mut Rng) -> String {
        let root = self.root(rng);
        let suffix = rng.pick(&self.place_suffixes).unwrap_or(&"");
        capitalize(&smooth(&format!("{root}{suffix}")))
    }

    /// A person's given name.
    pub fn person_name(&self, rng: &mut Rng) -> String {
        let root = self.root(rng);
        let suffix = rng.pick(&self.person_suffixes).unwrap_or(&"");
        capitalize(&smooth(&format!("{root}{suffix}")))
    }

    /// A family name or epithet.
    pub fn family_name(&self, rng: &mut Rng) -> String {
        capitalize(&smooth(&format!("{}{}", self.root(rng), self.syllable(rng, true))))
    }
}

/// Removes runs that read badly: three identical letters, or a doubled vowel cluster.
fn smooth(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if i >= 2 && chars[i - 1] == c && chars[i - 2] == c {
            continue;
        }
        let vowel = |ch: char| "aeiouyø".contains(ch);
        if i >= 2 && vowel(c) && vowel(chars[i - 1]) && vowel(chars[i - 2]) {
            continue;
        }
        out.push(c);
    }
    out
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_varied_and_tidy() {
        for family in Family::ALL {
            let mut rng = Rng::new(42);
            let lang = Language::new(family, &mut rng);
            let names: HashSet<String> = (0..200).map(|_| lang.place_name(&mut rng)).collect();
            assert!(names.len() > 120, "{family:?} names repeat too much: {}", names.len());
            for n in &names {
                assert!(n.chars().next().unwrap().is_uppercase());
                assert!(n.len() >= 3 && n.len() <= 18, "{n}");
            }
            let person = lang.person_name(&mut rng);
            assert!(!person.is_empty());
        }
    }

    #[test]
    fn languages_differ_between_seeds() {
        let a = Language::new(Family::Northern, &mut Rng::new(1));
        let b = Language::new(Family::Northern, &mut Rng::new(2));
        assert_ne!(a, b);
    }

    #[test]
    fn smoothing() {
        assert_eq!(smooth("aaab"), "aab");
        assert_eq!(smooth("tiaea"), "tia");
        assert_eq!(capitalize("holm"), "Holm");
    }
}
