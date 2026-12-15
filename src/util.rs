//! Small helpers the pets share.
use crate::art::{Rgb, lerp};
use std::f32::consts::PI;

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    ease((x - a) / (b - a))
}

pub fn tri(s: f32, a: f32, b: f32) -> f32 {
    if (a..b).contains(&s) {
        (PI * (s - a) / (b - a)).sin()
    } else {
        0.0
    }
}

pub fn shade(c: Rgb, k: f32, strength: (f32, f32)) -> Rgb {
    if k >= 0.0 {
        lerp(c, (255, 255, 255), k * strength.0)
    } else {
        lerp(c, (0, 0, 0), -k * strength.1)
    }
}
