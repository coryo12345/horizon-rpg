//! Blocks placed by players, per chunk. Breaking one gives no skill XP and no bonus drops,
//! so placing and breaking the same ore isn't an XP farm. Stored as a chunk attachment.
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};
use std::collections::BTreeSet;

/// Packed chunk-local positions (`x`, `z` in 0..16, `y` offset by [`Y_OFFSET`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlacedBlocks {
    positions: BTreeSet<u32>,
}

/// Covers every build height a level can have (-2048..2048).
const Y_OFFSET: i32 = 2048;

fn pack(pos: [i32; 3]) -> Option<u32> {
    let y = pos[1].checked_add(Y_OFFSET)?;
    if !(0..4096).contains(&y) {
        return None;
    }
    let x = pos[0].rem_euclid(16) as u32;
    let z = pos[2].rem_euclid(16) as u32;
    Some(((y as u32) << 8) | (z << 4) | x)
}

impl PlacedBlocks {
    /// Records a placed block at a world position.
    pub fn mark(&mut self, pos: [i32; 3]) -> bool {
        pack(pos).is_some_and(|p| self.positions.insert(p))
    }

    /// Forgets a position, returning whether it was placed by a player.
    pub fn take(&mut self, pos: [i32; 3]) -> bool {
        pack(pos).is_some_and(|p| self.positions.remove(&p))
    }

    pub fn contains(&self, pos: [i32; 3]) -> bool {
        pack(pos).is_some_and(|p| self.positions.contains(&p))
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
}

impl Codec for PlacedBlocks {
    /// Sorted positions as deltas: a dense build compresses to about a byte per block.
    fn encode(&self, w: &mut Writer) {
        w.varint(self.positions.len() as u64);
        let mut prev = 0u32;
        for &p in &self.positions {
            w.varint((p - prev) as u64);
            prev = p;
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let n = r.varint()?;
        let mut positions = BTreeSet::new();
        let mut prev = 0u32;
        for _ in 0..n {
            let delta = u32::try_from(r.varint()?).map_err(|_| DecodeError::Overflow)?;
            prev = prev.checked_add(delta).ok_or(DecodeError::Overflow)?;
            positions.insert(prev);
        }
        Ok(Self { positions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_and_take() {
        let mut p = PlacedBlocks::default();
        assert!(p.mark([17, -60, -3]));
        assert!(!p.mark([17, -60, -3]));
        assert!(p.contains([1, -60, 13])); // same chunk-local position
        assert!(p.take([17, -60, -3]));
        assert!(!p.take([17, -60, -3]));
        assert!(p.is_empty());
        assert!(!p.mark([0, 99_999, 0]));
    }

    #[test]
    fn codec_roundtrip() {
        let mut p = PlacedBlocks::default();
        for y in -64..300 {
            p.mark([3, y, 5]);
            p.mark([15, y, 0]);
        }
        let bytes = p.to_bytes();
        assert!(bytes.len() < p.len() * 3);
        assert_eq!(PlacedBlocks::from_bytes(&bytes).unwrap(), p);
    }
}
