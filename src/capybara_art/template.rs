//! Picks the generated template for a pose and reads its head geometry.
use super::{Sprite, WADE_IN};
use crate::capybara::{CapyPose, RollPose, Sil, VARIANTS, Variant};
use crate::capybara_frames::{
    EAR_Z, EYE as EYE_PX, HEAD_AXIS_V, HEAD_PIVOT, HEAD_SLICE0, HEAD_SLICES, NOSTRIL, SEATED,
    SIL_STEPS, WADE_TWEEN, WALK_N,
};
use crate::util::ease;

pub(crate) fn nostril_at(sp: &Sprite) -> (i32, i32) {
    match &sp.rig {
        Some(fr) if fr.head.a > 0.9 => (NOSTRIL.0 + 5, NOSTRIL.1 - 3),
        _ => NOSTRIL,
    }
}

pub(crate) fn eye_at(_sp: &Sprite) -> (i32, i32) {
    EYE_PX
}

pub(crate) const TONE_ROWS: f32 = 16.0;
pub const TW: i32 = SEATED[0].len() as i32;
pub const TH: i32 = SEATED.len() as i32;
pub(crate) const EYE_AT: (i32, i32) = EYE_PX;
pub(crate) fn tmpl(u: i32, v: i32) -> u8 {
    if !(0..TW).contains(&u) || !(0..TH).contains(&v) {
        return b'.';
    }
    SEATED[v as usize].as_bytes()[u as usize]
}

pub fn sextant_bits(c: char) -> Option<u8> {
    match c {
        '\u{258C}' => Some(21),
        '\u{2590}' => Some(42),
        '\u{2588}' => Some(63),
        c if ('\u{1FB00}'..='\u{1FB3B}').contains(&c) => {
            let k = c as u32 - 0x1FB00 + 1;
            let n = k + (k >= 21) as u32;
            Some((n + (n >= 42) as u32) as u8)
        }
        _ => None,
    }
}

pub fn sextant(bits: u8) -> char {
    match bits {
        0 => ' ',
        21 => '\u{258C}',
        42 => '\u{2590}',
        63 => '\u{2588}',
        n => {
            let k = n as u32 - 1 - (n > 21) as u32 - (n > 42) as u32;
            char::from_u32(0x1FB00 + k).unwrap_or('\u{2588}')
        }
    }
}

pub const ROLL_TWEEN: f32 = 0.1;

fn sil_q(p: &CapyPose) -> (Sil, Sil, f32, u8, bool) {
    if let Some((r, tween)) = p.roll_pose() {
        let (l, b) = (Sil::Lie, Sil::Back);
        return match (r, tween) {
            (RollPose::Belly, _) | (RollPose::Settle, false) => (l, l, 0.0, 0, false),
            (RollPose::Tip, true) => (l, b, 0.125, 1, false),
            (RollPose::Tip, false) => (l, b, 0.25, 2, false),
            (RollPose::Side, true) => (l, b, 0.375, 3, false),
            (RollPose::Side, false) => (l, b, 0.5, 4, false),
            (RollPose::Back, true) => (l, b, 0.75, 5, false),
            (RollPose::Back, false) => (b, b, 0.0, 0, false),
            (RollPose::Twitch, true) => (b, b, 0.0, 1, false),
            (RollPose::Twitch, false) => (b, b, 0.0, 0, true),
            (RollPose::TipBack, true) => (b, l, 0.25, 1, false),
            (RollPose::TipBack, false) => (b, l, 0.5, 2, false),
            (RollPose::Settle, true) => (b, l, 0.75, 3, false),
        };
    }
    let (a, b, k) = p.sil;
    if a != b && (a == Sil::Soak || b == Sil::Soak) {
        let k = (k * 4.0).floor() / 4.0;
        return if k <= 0.0 {
            (a, a, 0.0, 0, false)
        } else if k >= 1.0 {
            (b, b, 0.0, 0, false)
        } else {
            (a, b, k, 0, false)
        };
    }
    let n = SIL_STEPS as f32 + 1.0;
    let q = (ease(k) * n + 0.5).floor();
    if a == b || q <= 0.0 {
        (a, a, 0.0, 0, false)
    } else if q >= n {
        (b, b, 0.0, 0, false)
    } else {
        (a, b, q / n, q as u8, false)
    }
}

#[cfg(test)]
pub fn step_k(q: u8) -> f32 {
    let n = SIL_STEPS as f32 + 1.0;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 {
        let m = (lo + hi) / 2.0;
        if ease(m) * n < q as f32 {
            lo = m;
        } else {
            hi = m;
        }
    }
    hi
}

pub fn sil(p: &CapyPose) -> (Sil, Sil, f32) {
    let (a, b, k, _, _) = sil_q(p);
    (a, b, k)
}

pub(crate) fn wade_tween(p: &CapyPose) -> u8 {
    if p.sil.0 != Sil::Stand || p.sil.1 != Sil::Soak || p.sil.2 >= 1.0 {
        return 0;
    }
    let k = ((p.sil.2 - WADE_IN) / (1.0 - WADE_IN)).clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - k).powf(3.5);
    if e >= WADE_TWEEN.1 {
        2
    } else if e >= WADE_TWEEN.0 {
        1
    } else {
        0
    }
}

pub fn variant(i: usize) -> &'static Variant {
    &VARIANTS[i.min(VARIANTS.len() - 1)]
}

const RU0: i32 = -64;
const RW: i32 = 256;
const RV0: i32 = -48;
const RH: i32 = TH + 60 - RV0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct HeadP {
    a: f32,
    sx: f32,
    pub(crate) sy: f32,
    at: (f32, f32),
    pub(crate) roll: f32,
}

impl HeadP {
    fn rolled(&self, u: f32, v: f32) -> (f32, f32) {
        if self.roll.abs() < 1e-3 {
            return (u, v);
        }
        let i = u.floor() as i32 - HEAD_SLICE0;
        let (t, b, wmax) = usize::try_from(i)
            .ok()
            .and_then(|i| HEAD_SLICES.get(i))
            .copied()
            .unwrap_or((0.0, 0.0, 0.0));
        let w = if v < t {
            EAR_Z
        } else {
            let (mid, half) = ((t + b) / 2.0, ((b - t) / 2.0).max(1.0));
            let rel = ((v - mid).abs() / half).min(1.0);
            wmax * (1.0 - rel.powi(3)).cbrt()
        };
        let (s, c) = self.roll.sin_cos();
        let z = if c >= 0.0 { w } else { -w };
        (u, HEAD_AXIS_V + (v - HEAD_AXIS_V) * c - z * s)
    }

    pub(crate) fn ears_show(&self) -> bool {
        self.roll.abs() < 0.3
    }

    pub(crate) fn map(&self, u: f32, v: f32) -> (f32, f32) {
        let (u, v) = self.rolled(u, v);
        let (s, c) = self.a.sin_cos();
        let m = [c * self.sx, s * self.sy, -s * self.sx, c * self.sy];
        let (du, dv) = (u - HEAD_PIVOT.0 as f32, v - HEAD_PIVOT.1 as f32);
        (
            self.at.0 + m[0] * du + m[1] * dv,
            self.at.1 + m[2] * du + m[3] * dv,
        )
    }
}

#[derive(Debug)]
pub struct Frame {
    px: Vec<u8>,
    pub(crate) head: HeadP,
    pub(crate) ext: (i32, i32, i32, i32),
}

fn at(u: i32, v: i32) -> Option<usize> {
    ((RU0..RU0 + RW).contains(&u) && (RV0..RV0 + RH).contains(&v))
        .then(|| ((v - RV0) * RW + (u - RU0)) as usize)
}

type TplKey = (u8, u8, u8, i8, u8, bool, u8, bool);

thread_local! {
    static UNPACKED: std::cell::RefCell<Vec<Option<std::rc::Rc<Frame>>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl Frame {
    fn key(p: &CapyPose) -> TplKey {
        let (a, b, _, q, kick) = sil_q(p);
        let wt = wade_tween(p);
        if wt > 0 {
            return (
                Sil::Stand as u8,
                Sil::Soak as u8,
                wt,
                -1,
                0,
                false,
                0,
                false,
            );
        }
        let (a, b, q) = if a != b && (a == Sil::Soak || b == Sil::Soak) {
            (Sil::Stand, Sil::Stand, 0)
        } else {
            (a, b, q)
        };
        (
            a as u8,
            b as u8,
            q,
            if p.walking {
                (p.step.floor() as i32).rem_euclid(WALK_N) as i8
            } else {
                -1
            },
            (p.stretch * 4.0).round() as u8,
            kick,
            (p.head_down * 3.0).round() as u8,
            p.chin > 0.5,
        )
    }

    fn find(key: TplKey) -> usize {
        let tpls = crate::capybara_frames::TEMPLATES;
        let rest = (key.0, key.0, 0, -1, 0, false, 0, false);
        let tries = [
            key,
            (key.0, key.1, key.2, key.3, key.4, key.5, key.6, false),
            (key.0, key.1, key.2, key.3, key.4, key.5, 0, false),
            (key.0, key.1, key.2, -1, key.4, key.5, key.6, key.7),
            (key.0, key.1, key.2, -1, key.4, key.5, key.6, false),
            (key.0, key.1, key.2, -1, 0, key.5, 0, false),
            (key.0, key.1, key.2, -1, 0, false, 0, false),
            rest,
        ];
        for t in tries {
            if let Some(i) = tpls.iter().position(|e| e.key == t) {
                return i;
            }
        }
        0
    }

    pub(crate) fn cached(p: &CapyPose) -> std::rc::Rc<Frame> {
        let i = Frame::find(Frame::key(p));
        if let Some(f) = UNPACKED.with(|c| c.borrow().get(i).cloned().flatten()) {
            return f;
        }
        let f = std::rc::Rc::new(Frame::unpack(&crate::capybara_frames::TEMPLATES[i]));
        UNPACKED.with(|c| {
            let mut c = c.borrow_mut();
            c.resize(crate::capybara_frames::TEMPLATES.len(), None);
            c[i] = Some(std::rc::Rc::clone(&f));
        });
        f
    }

    fn unpack(t: &crate::capybara_frames::Tpl) -> Frame {
        let mut px = vec![b'.'; (RW * RH) as usize];
        let mut ext = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for (v, row) in t.rows.iter().enumerate() {
            for (u, &c) in row.as_bytes().iter().enumerate() {
                let (u, v) = (u as i32 + t.u0, v as i32 + t.v0);
                if c != b'.'
                    && let Some(i) = at(u, v)
                {
                    px[i] = c;
                    ext = (ext.0.min(u), ext.1.max(u), ext.2.min(v), ext.3.max(v));
                }
            }
        }
        let h = t.head;
        Frame {
            px,
            head: HeadP {
                a: h.0,
                sx: h.1,
                sy: h.2,
                at: (h.3, h.4),
                roll: h.5,
            },
            ext,
        }
    }

    pub(crate) fn get(&self, u: i32, v: i32) -> u8 {
        at(u, v).map_or(b'.', |i| self.px[i])
    }
}

pub fn sil_span(s: Sil) -> (i32, i32) {
    if s == Sil::Sit {
        return (0, TW - 1);
    }
    let f = Frame::cached(&CapyPose {
        sil: (s, s, 0.0),
        ..Default::default()
    });
    (f.ext.0, f.ext.1)
}
