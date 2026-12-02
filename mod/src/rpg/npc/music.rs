//! Tavern music. A bard plays songs made up from their seed: a pentatonic melody in four
//! phrases (A A B A) over a plodding bass, on note-block instruments. Songs follow the game
//! clock, so whoever walks into the tavern hears the same tune from the same bar.
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;

/// Game ticks per step (a quaver): four notes a second.
pub const STEP: u64 = 5;
/// Steps in a phrase, and phrases in a song.
const PHRASE: usize = 16;
/// A song is four phrases, then a rest while the bard catches their breath.
const SONG_STEPS: u64 = (PHRASE * 4) as u64;
const REST_STEPS: u64 = 16;

/// Note-block instruments a bard plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    Lute,
    Flute,
    Bell,
    Bass,
}

impl Instrument {
    pub const fn sound(self) -> &'static str {
        match self {
            Instrument::Lute => "minecraft:block.note_block.guitar",
            Instrument::Flute => "minecraft:block.note_block.flute",
            Instrument::Bell => "minecraft:block.note_block.chime",
            Instrument::Bass => "minecraft:block.note_block.bass",
        }
    }
}

/// One note: when (game tick), what (0–24, as note blocks count) and on what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub tick: u64,
    pub key: u8,
    pub instrument: Instrument,
}

impl Note {
    /// The sound's pitch multiplier, as a note block plays key `key`.
    pub fn pitch(&self) -> f32 {
        2f32.powf((self.key as f32 - 12.0) / 12.0)
    }
}

const PENTATONIC: [u8; 5] = [0, 2, 4, 7, 9];

/// A phrase: per step, a scale degree (0–9 over two octaves) or a rest.
fn phrase(rng: &mut Rng) -> [Option<u8>; PHRASE] {
    let mut out = [None; PHRASE];
    let mut degree = rng.below(5) as i32 + 2;
    for (i, slot) in out.iter_mut().enumerate() {
        let last = i == PHRASE - 1;
        // Phrases breathe: the step before the end rests, the end lands home.
        if i == PHRASE - 2 || (!last && i % 4 != 0 && rng.chance(0.22)) {
            continue;
        }
        if last {
            degree = if rng.chance(0.5) { 0 } else { 5 };
        } else {
            degree = (degree + rng.below(5) as i32 - 2).clamp(0, 9);
        }
        *slot = Some(degree as u8);
    }
    out
}

/// The notes a bard with `seed` plays from game tick `from` up to (not including) `to`.
pub fn notes(seed: u64, from: u64, to: u64) -> Vec<Note> {
    let mut out = Vec::new();
    let period = SONG_STEPS + REST_STEPS;
    let (first, last) = (from.div_ceil(STEP), to.div_ceil(STEP));
    let mut song_cache: Option<(u64, Song)> = None;
    for step in first..last {
        let (song_no, at) = (step / period, step % period);
        if at >= SONG_STEPS {
            continue;
        }
        if song_cache.as_ref().map(|(n, _)| *n) != Some(song_no) {
            song_cache = Some((song_no, Song::new(combine(seed, song_no))));
        }
        let Some((_, song)) = song_cache.as_ref() else { continue };
        let tick = step * STEP;
        let (part, i) = ((at as usize) / PHRASE, (at as usize) % PHRASE);
        let phrase = if part == 2 { &song.b } else { &song.a };
        if let Some(d) = phrase[i] {
            let key = song.root + 12 * (d / 5) + PENTATONIC[(d % 5) as usize];
            out.push(Note { tick, key: key.min(24), instrument: song.lead });
        }
        if i % 4 == 0 {
            // Root, or the fifth on the off-beats.
            let key = song.root + if i % 8 == 4 { 7 } else { 0 };
            out.push(Note { tick, key, instrument: Instrument::Bass });
        }
    }
    out
}

struct Song {
    root: u8,
    lead: Instrument,
    a: [Option<u8>; PHRASE],
    b: [Option<u8>; PHRASE],
}

impl Song {
    fn new(seed: u64) -> Song {
        let mut rng = Rng::new(seed);
        let root = rng.below(5) as u8;
        let lead = *rng.pick(&[Instrument::Lute, Instrument::Lute, Instrument::Flute, Instrument::Bell]).unwrap_or(&Instrument::Lute);
        Song { root, lead, a: phrase(&mut rng), b: phrase(&mut rng) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_are_playable_and_repeat_their_phrase() {
        let all = notes(7, 0, (SONG_STEPS + REST_STEPS) * STEP * 3);
        assert!(!all.is_empty());
        assert!(all.iter().all(|n| n.key <= 24 && n.tick % STEP == 0));
        assert!((all[0].pitch() - 2f32.powf((all[0].key as f32 - 12.0) / 12.0)).abs() < 1e-6);
        // Phrase A comes twice at the start of each song.
        let lead = |from: u64| -> Vec<(u64, u8)> {
            notes(7, from * STEP, (from + PHRASE as u64) * STEP)
                .into_iter()
                .filter(|n| n.instrument != Instrument::Bass)
                .map(|n| (n.tick / STEP - from, n.key))
                .collect()
        };
        assert_eq!(lead(0), lead(PHRASE as u64));
        // The rest between songs is silent.
        assert!(notes(7, SONG_STEPS * STEP, (SONG_STEPS + REST_STEPS) * STEP).is_empty());
        // A window's notes are the same however it's split.
        let whole = notes(3, 100, 500);
        let mut split = notes(3, 100, 260);
        split.extend(notes(3, 260, 500));
        assert_eq!(whole, split);
    }
}
