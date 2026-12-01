//! Seeded 2D gradient noise and fractal sums of it. Used for test terrain and for organic
//! variation in generated layouts (road wobble, district shapes).
use super::hash::hash2;

/// Gradient noise in roughly `[-1, 1]`, smooth, deterministic for `seed`.
pub fn perlin2(seed: u64, x: f64, z: f64) -> f64 {
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (x - x0, z - z0);
    let (ix, iz) = (x0 as i32, z0 as i32);
    let grad = |gx: i32, gz: i32, dx: f64, dz: f64| {
        let h = hash2(seed, gx, gz);
        let angle = (h >> 11) as f64 * (std::f64::consts::TAU / (1u64 << 53) as f64);
        angle.cos() * dx + angle.sin() * dz
    };
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fz));
    let n00 = grad(ix, iz, fx, fz);
    let n10 = grad(ix + 1, iz, fx - 1.0, fz);
    let n01 = grad(ix, iz + 1, fx, fz - 1.0);
    let n11 = grad(ix + 1, iz + 1, fx - 1.0, fz - 1.0);
    let nx0 = n00 + u * (n10 - n00);
    let nx1 = n01 + u * (n11 - n01);
    (nx0 + v * (nx1 - nx0)) * std::f64::consts::SQRT_2
}

/// Fractal Brownian motion: `octaves` layers of noise, each at double frequency and
/// `gain` amplitude. `scale` is the size of the largest features, in units of x/z.
pub fn fbm2(seed: u64, x: f64, z: f64, scale: f64, octaves: u32, gain: f64) -> f64 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut freq = 1.0 / scale;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += amp * perlin2(seed.wrapping_add(o as u64 * 0x9E37), x * freq, z * freq);
        norm += amp;
        amp *= gain;
        freq *= 2.0;
    }
    sum / norm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_and_determinism() {
        let mut min: f64 = 0.0;
        let mut max: f64 = 0.0;
        for i in 0..2000 {
            let (x, z) = (i as f64 * 0.37, i as f64 * 0.91);
            let v = perlin2(5, x, z);
            assert_eq!(v, perlin2(5, x, z));
            min = min.min(v);
            max = max.max(v);
        }
        assert!(min >= -1.01 && max <= 1.01, "{min}..{max}");
        assert!(max - min > 0.8, "noise should vary");
    }

    #[test]
    fn smooth() {
        let a = fbm2(1, 100.0, 100.0, 64.0, 4, 0.5);
        let b = fbm2(1, 100.5, 100.0, 64.0, 4, 0.5);
        assert!((a - b).abs() < 0.05);
        assert_eq!(perlin2(3, 7.0, 9.0), 0.0); // zero on lattice points
    }
}
