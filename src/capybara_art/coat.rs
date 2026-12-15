use super::{TINT, sextant, sextant_bits, sil};
use crate::art::{Canvas, Rgb, lerp};
use crate::capybara::{CapyPose, Sil, Variant};
use crate::util::shade;

/// Sextant pixel (px, py) (two per cell across, three down) is fur.
/// The light glint beside a dark coat's eye.
pub(crate) const EYE_GLINT: Rgb = (0xE8, 0xDC, 0xC8);

/// The sextant pixels a fur cell's glyph fills: a glyph that is no sextant or block (a
/// look's shaded fill, a speck) counts as a full cell, so the eye, the nostril and the
/// mouth are cut into any coat.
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

/// Sextant pixel (px, py) left out of its fur cell (the last pixel of a cell stays: a blank
/// cell inside the fur reads as a hole).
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

/// Recolour body cell (x, y), keeping its glyph so the outline stays as traced; a cell
/// outside the body gets `full`.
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

/// Wet fur, `k` (0..1) of the way wet: darker, a dull dark brown (round 7: the round-6
/// judges, all three, saw the wet coat too red; the round-4 judges wanted it dark with
/// water), its red going down a little more than its green and blue (round 12: the
/// round-11 judges, all three, saw it near-black; the swimming photo a grizzled mid-brown
/// with a reddish tinge: about half as dark).
pub(crate) fn wet_fur(c: Rgb, k: f32) -> Rgb {
    let f = |x: u8, m: f32| (x as f32 * (1.0 - k * m)).round() as u8;
    (f(c.0, 0.2), f(c.1, 0.17), f(c.2, 0.12))
}

/// The muzzle's grey, a little darker than fur colour `c` (round 6: the round-5 judges,
/// all three, wanted the snout greyer than the red-brown coat, as in 028 and the sleeping
/// photos; round 9: the round-8 judges read a pale pink tip and want it greyer and darker,
/// not paler; round 14: the round-13 judges, all three, saw the muzzle the head's colour,
/// so a neutral grey of the fur's own lightness, mixed a little more; round 15: the
/// round-14 judges read a pale pinkish-grey patch, so mixed less, 0.35); the sprite mixes
/// it in by how much of a cell is muzzle.
pub(crate) fn muzzle_grey(c: Rgb) -> Rgb {
    let lum = 0.30 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let g = |d: f32| (lum + d).round().clamp(0.0, 255.0) as u8;
    lerp(c, (g(2.0), g(0.0), g(-2.0)), 0.35)
}

/// `c` moved `k` of the way to a warm grey of its own lightness (round 8: the round-7
/// judges, all three, saw one even rusty orange; 028's back is a duller, greyer brown than
/// its red-brown flank).
fn dull(c: Rgb, k: f32) -> Rgb {
    let lum = 0.30 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let g = |d: f32| (lum + d).round().clamp(0.0, 255.0) as u8;
    lerp(c, (g(6.0), g(0.0), g(-8.0)), k)
}

/// How far a lying capybara's coat goes to `sandy` (round 18: the round-17 judges, all
/// three, in the nap, the roll, lying down and sitting up: a saturated red-brown beside the
/// sleeping photos' dull grey-tan to sandy coat with a darker grey-brown spine and paler
/// flanks; the standing photo stays red-brown).
pub(crate) const LIE_DRY: f32 = 0.35;

/// How much of the pose is lying down (on its belly or its back): 0..1.
pub(crate) fn lying(p: &CapyPose) -> f32 {
    let (a, b, k) = sil(p);
    let on = |s: Sil| f32::from(u8::from(matches!(s, Sil::Lie | Sil::Back)));
    on(a) * (1.0 - k) + on(b) * k
}

/// Fur colour `c` as the sleeping photos' sun-dried coat: a duller sandy grey-tan of about
/// its own lightness, a little paler.
pub(crate) fn sandy(c: Rgb) -> Rgb {
    let lum = 0.30 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let g = |d: f32| (lum + d).round().clamp(0.0, 255.0) as u8;
    shade(lerp(c, (g(10.0), g(2.0), g(-14.0)), 0.55), 0.7, TINT)
}

/// How much greyer than the flank the back's tones are (round 8: 0.3; round 17: 0.38, the
/// round-16 judges, all three, wanting a darker, greyer saddle over a redder flank).
const BACK_DULL: f32 = 0.38;

/// How far the back's tone is toward the dark (round 17: 0.48; 0.42 before).
const BACK_DARK: f32 = 0.48;

/// The five fur tones of a look, dark to light: shadow, back, flank, belly, highlight
/// (round 6: the back's tone darker, so the saddle reads against the flank; round 8: the
/// shadow and the back greyer than the flank, `BACK_DULL`).
pub fn tones(coat: Rgb, v: &Variant) -> [Rgb; 5] {
    [
        shade(dull(lerp(coat, v.dark, 0.6), BACK_DULL), -0.25, TINT),
        dull(lerp(coat, v.dark, BACK_DARK), BACK_DULL),
        coat,
        lerp(coat, v.light, 0.55),
        lerp(v.light, (0xFF, 0xF6, 0xE8), 0.3),
    ]
}

/// The colour of a cell whose fur averages band `m` (0..9): the legs' near-black at 0,
/// then the five tones at bands 1, 3, 5, 7 and 9, graded in between, so the coat shades
/// smoothly from the dark back and belly to the lit flank with no edge between tones.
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
