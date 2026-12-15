//! Coat colours: the tone ramp, wet and lying fur, and the eye cut into it.
use super::{TINT, sextant, sextant_bits, sil};
use crate::art::{Canvas, Rgb, lerp};
use crate::capybara::{CapyPose, Sil, Variant};
use crate::util::shade;

pub(crate) const EYE_GLINT: Rgb = (0xE8, 0xDC, 0xC8);

pub(crate) fn fur_bits(c: char) -> Option<u8> {
    if c == ' ' {
        None
    } else {
        Some(sextant_bits(c).unwrap_or(63))
    }
}

pub(crate) fn fur_px(sc: &Canvas, px: i32, py: i32) -> bool {
    let (x, y) = (px.div_euclid(2), py.div_euclid(3));
    if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
        return false;
    }
    let c = &sc.cells[y as usize * sc.w + x as usize];
    let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
    c.fg.is_some() && fur_bits(c.ch).is_some_and(|b| b & bit != 0)
}

pub(crate) fn cut_px(sc: &mut Canvas, px: i32, py: i32) {
    let (x, y) = (px.div_euclid(2), py.div_euclid(3));
    if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
        return;
    }
    let i = y as usize * sc.w + x as usize;
    let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
    if let (Some(fur), Some(_)) = (fur_bits(sc.cells[i].ch), sc.cells[i].fg) {
        let left = fur & !bit;
        if left != 0 {
            sc.cells[i].ch = sextant(left);
        }
    }
}

pub(crate) fn put_feature(sc: &mut Canvas, x: i32, y: i32, full: char, col: Rgb) {
    if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
        return;
    }
    let c = sc.cells[y as usize * sc.w + x as usize];
    if c.fg.is_some() {
        sc.cells[y as usize * sc.w + x as usize].fg = Some(col);
    } else {
        sc.put(x, y, full, col);
    }
}

pub(crate) fn wet_fur(c: Rgb, k: f32) -> Rgb {
    let f = |x: u8, m: f32| (x as f32 * (1.0 - k * m)).round() as u8;
    (f(c.0, 0.2), f(c.1, 0.17), f(c.2, 0.12))
}

pub(crate) fn muzzle_grey(c: Rgb) -> Rgb {
    let lum = 0.30 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let g = |d: f32| (lum + d).round().clamp(0.0, 255.0) as u8;
    lerp(c, (g(2.0), g(0.0), g(-2.0)), 0.35)
}

fn dull(c: Rgb, k: f32) -> Rgb {
    let lum = 0.30 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let g = |d: f32| (lum + d).round().clamp(0.0, 255.0) as u8;
    lerp(c, (g(6.0), g(0.0), g(-8.0)), k)
}

pub(crate) const LIE_DRY: f32 = 0.35;

pub(crate) fn lying(p: &CapyPose) -> f32 {
    let (a, b, k) = sil(p);
    let on = |s: Sil| f32::from(u8::from(matches!(s, Sil::Lie | Sil::Back)));
    on(a) * (1.0 - k) + on(b) * k
}

pub(crate) fn sandy(c: Rgb) -> Rgb {
    let lum = 0.30 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let g = |d: f32| (lum + d).round().clamp(0.0, 255.0) as u8;
    shade(lerp(c, (g(10.0), g(2.0), g(-14.0)), 0.55), 0.7, TINT)
}

const BACK_DULL: f32 = 0.38;

const BACK_DARK: f32 = 0.48;

pub fn tones(coat: Rgb, v: &Variant) -> [Rgb; 5] {
    [
        shade(dull(lerp(coat, v.dark, 0.6), BACK_DULL), -0.25, TINT),
        dull(lerp(coat, v.dark, BACK_DARK), BACK_DULL),
        coat,
        lerp(coat, v.light, 0.55),
        lerp(v.light, (0xFF, 0xF6, 0xE8), 0.3),
    ]
}

pub(crate) fn ramp(m: f32, tone: &[Rgb; 5], leg: Rgb) -> Rgb {
    let keys = [
        (0.0, leg),
        (1.0, tone[0]),
        (3.0, tone[1]),
        (5.0, tone[2]),
        (7.0, tone[3]),
        (9.0, tone[4]),
    ];
    let m = m.clamp(0.0, 9.0);
    for w in keys.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if m <= b {
            return lerp(ca, cb, (m - a) / (b - a));
        }
    }
    tone[4]
}
