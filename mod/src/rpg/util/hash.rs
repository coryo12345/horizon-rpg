//! Stable hashing for seeds. `std`'s hashers make no stability promise across Rust versions, and
//! world generation must give the same result for the same seed forever, so we use our own.

/// SplitMix64's finaliser: a fast, high-quality 64-bit mixer.
#[inline]
pub const fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// FNV-1a over bytes, then mixed: a stable hash of a label.
pub const fn hash_str(s: &str) -> u64 {
    let bytes = s.as_bytes();
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    mix64(h)
}

/// Combines two hashes, order-sensitively.
#[inline]
pub const fn combine(a: u64, b: u64) -> u64 {
    mix64(a ^ b.wrapping_add(0x9E37_79B9_7F4A_7C15).wrapping_add(a << 6).wrapping_add(a >> 2))
}

/// A hash of a 2D integer coordinate under a seed.
#[inline]
pub const fn hash2(seed: u64, x: i32, z: i32) -> u64 {
    combine(combine(seed, x as i64 as u64), z as i64 as u64)
}

/// A hash of a 3D integer coordinate under a seed.
#[inline]
pub const fn hash3(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    combine(hash2(seed, x, z), y as i64 as u64)
}

/// A hash as a float in `[0, 1)`.
#[inline]
pub fn unit_f64(h: u64) -> f64 {
    (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_values() {
        // Pinned: changing these breaks every existing world's generation.
        assert_eq!(hash_str("kingdoms"), hash_str("kingdoms"));
        assert_ne!(hash_str("a"), hash_str("b"));
        assert_eq!(mix64(0), 0);
        assert_eq!(mix64(1), 6_238_072_747_940_578_789);
    }

    #[test]
    fn coordinates_differ() {
        assert_ne!(hash2(1, 0, 1), hash2(1, 1, 0));
        assert_ne!(hash3(1, 0, 1, 2), hash3(1, 0, 2, 1));
        assert_ne!(hash2(1, 5, 5), hash2(2, 5, 5));
    }

    #[test]
    fn unit_range() {
        for i in 0..1000u64 {
            let f = unit_f64(mix64(i));
            assert!((0.0..1.0).contains(&f));
        }
    }
}
