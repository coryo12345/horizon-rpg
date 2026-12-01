//! Screen layout and text shaping, engine-free: the adapter measures text and draws; these
//! functions decide where things go, so layouts are unit tested.
pub mod atlas;
pub mod character;
pub mod dialogue;
pub mod loadout;
pub mod shop;
pub mod spellbook;

/// A rectangle in GUI pixels: `x, y, w, h`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// A `w × h` rectangle centred in a screen of `size`, snapped to whole pixels.
    pub fn centered(size: [f32; 2], w: f32, h: f32) -> Self {
        Self::new(((size[0] - w) / 2.0).floor(), ((size[1] - h) / 2.0).floor(), w, h)
    }

    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[0] < self.x + self.w && p[1] >= self.y && p[1] < self.y + self.h
    }

    /// Shrinks every side by `by`.
    pub fn inset(&self, by: f32) -> Self {
        Self::new(self.x + by, self.y + by, (self.w - 2.0 * by).max(0.0), (self.h - 2.0 * by).max(0.0))
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// As the `[x, y, w, h]` array the draw API takes.
    pub fn arr(&self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }
}

/// Breaks `text` into lines no wider than `max_width`, by words, measuring with `measure`.
/// A single word wider than the line is put on its own line rather than cut.
pub fn wrap(text: &str, max_width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(&candidate) <= max_width || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    lines
}

/// Straight-alpha ARGB colour with an alpha applied to an RGB value.
pub const fn argb(alpha: u8, rgb: u32) -> u32 {
    ((alpha as u32) << 24) | (rgb & 0xFF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mono(s: &str) -> f32 {
        s.chars().count() as f32 * 6.0
    }

    #[test]
    fn wrapping() {
        assert_eq!(wrap("one two three", 60.0, mono), vec!["one two", "three"]);
        assert_eq!(wrap("", 60.0, mono), vec![""]);
        assert_eq!(wrap("supercalifragilistic word", 30.0, mono), vec!["supercalifragilistic", "word"]);
        assert_eq!(wrap("a\nb", 100.0, mono), vec!["a", "b"]);
    }

    #[test]
    fn rects() {
        let r = Rect::centered([320.0, 240.0], 100.0, 50.0);
        assert_eq!(r, Rect::new(110.0, 95.0, 100.0, 50.0));
        assert!(r.contains([110.0, 95.0]));
        assert!(!r.contains([210.0, 95.0]));
        assert_eq!(r.inset(5.0), Rect::new(115.0, 100.0, 90.0, 40.0));
        assert_eq!(argb(0x80, 0x12345678), 0x8034_5678);
    }
}
