//! Small helpers the pets' state and drawing code share.
use crate::art::{Rgb, lerp};
use std::f32::consts::PI;

/// A repeatable pseudo-random number for a cell; `seed` picks an independent pattern.
pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// Smoothstep of `x` clamped to 0..1.
pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Smoothstep of `x` between `a` and `b`.
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    ease((x - a) / (b - a))
}

/// A half sine bump over `a..b`, zero outside it.
pub fn tri(s: f32, a: f32, b: f32) -> f32 {
    if (a..b).contains(&s) {
        (PI * (s - a) / (b - a)).sin()
    } else {
        0.0
    }
}

/// `c` lightened for positive `k` and darkened for negative `k`; `strength` is how far a
/// `k` of 1 goes toward white and a `k` of -1 toward black.
pub fn shade(c: Rgb, k: f32, strength: (f32, f32)) -> Rgb {
    if k >= 0.0 {
        lerp(c, (255, 255, 255), k * strength.0)
    } else {
        lerp(c, (0, 0, 0), -k * strength.1)
    }
}
