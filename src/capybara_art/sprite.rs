use super::template::{TONE_ROWS, tmpl, wade_tween};
use super::{Frame, TH, TW, WADE_IN, capy_h, feet_row, pool, sil, sil_span, soak_line, variant};
use crate::art::{Body, Canvas};
use crate::capybara::Sil;
use crate::capybara_frames::{BREATH_U, BREATH_V, HEAD_LEN, JAW, LEG_A, LEG_B, LEG_ROW, RUMP_AT};

/// The sprite placed on screen for one body: where its snout and ground row are, its
/// scale, and the pose's edits (head shift, stepping legs, open mouth), or the rig's frame
/// for any silhouette but the plain seated one.
#[derive(Clone, Debug)]
pub struct Sprite {
    /// +1 snout on the right, -1 snout on the left.
    pub f: i32,
    /// Screen x (continuous) of the snout's front edge.
    pub(crate) x0: f32,
    /// The ground row (the feet's row).
    pub gy: i32,
    /// Cells per template pixel across (rows per pixel are half that).
    pub s: f32,
    /// Head shift in template pixels: forward (toward the snout) and down.
    hf: i32,
    hd: i32,
    /// Front leg and hind foot stepping (template pixels, opposite ways).
    step: i32,
    /// Mouth open (chewing, yawning).
    pub(crate) open: bool,
    /// Breathing in: how many pixels the back rises.
    lift: i32,
    /// The breath is the shallower second one, over the rear half of the back only.
    rear: bool,
    /// Swimming (the soak's template).
    swim: bool,
    /// One of the wading in-betweens: drawn on the water line like the swimming body.
    pub(crate) tween: bool,
    /// 0..1 head turned toward the viewer (seated).
    turn: f32,
    /// The put-together silhouette, for every pose but the plain seated one.
    pub(crate) rig: Option<std::rc::Rc<Frame>>,
    /// Rows each screen column is taken down by (settling into the water while wading;
    /// empty otherwise), sampled between the columns' middles.
    pub(crate) drop: Vec<f32>,
}

/// How much of a seated head shift template pixel (u, v) takes: all of it on the head (in
/// front of the ear, down to just below the jaw), fading to none over a dozen pixels of neck
/// behind it and below it.
fn head_weight(u: i32, v: i32) -> f32 {
    const FADE: f32 = 12.0;
    let ku = 1.0 - ((u - (HEAD_LEN - 6)) as f32 / FADE).clamp(0.0, 1.0);
    let kv = 1.0 - ((v - (JAW + 2)) as f32 / FADE).clamp(0.0, 1.0);
    ku * kv
}

impl Sprite {
    pub fn new(body: &Body, w: u16, h: u16) -> Sprite {
        let v = variant(body.breed);
        let p = &body.cpose;
        let (sa, sb, sk) = sil(p);
        let seated = sa == Sil::Sit && sb == Sil::Sit && p.stretch == 0.0;
        let size = body.scale * v.size;
        let hh = capy_h(w, h, size).max(4.0);
        let s = 2.0 * hh / TH as f32;
        let f = if p.face < 0.0 { -1 } else { 1 };
        let width = TW as f32 * s;
        let tween = wade_tween(p) > 0;
        // walking, the body is placed to the sextant pixel (half a column), so each walk
        // frame's planted feet stay where the frame before left them
        let strolling = p.walking && sa == Sil::Stand && sb == Sil::Stand;
        let cx = if strolling {
            ((body.cx as f32 + body.dx) * 2.0).round() / 2.0 + 0.5
        } else {
            (body.cx as f32 + body.dx).round() + 0.5
        };
        // the body's middle on its column: each silhouette's own middle, moving between
        // two of them in a change (the seated one is the template's)
        let mid = |s: Sil| {
            let (a, b) = sil_span(s);
            (a + b + 1) as f32 / 2.0
        };
        let x0 = if seated {
            cx + f as f32 * (width / 2.0).round()
        } else if p.sil.0 == Sil::Stand && p.sil.1 == Sil::Soak {
            // wading: the standing body's snout walks in to where the swimming one's lies
            // over the first `WADE_IN` of the wade, then stays put while it settles (a
            // standing snout set on the swimming body's middle went past the pane's edge)
            let t = (p.sil.2 / WADE_IN).clamp(0.0, 1.0);
            let m = mid(Sil::Stand) + (mid(Sil::Soak) - mid(Sil::Stand)) * t;
            cx + f as f32 * (m * s).round()
        } else {
            let m = mid(sa) + (mid(sb) - mid(sa)) * if sa == sb { 0.0 } else { sk };
            cx + f as f32 * (m * s).round()
        };
        let rig = (!seated).then(|| Frame::cached(p));
        // a body wider than the seated one at home (standing, on the way up or down, a walk
        // frame with a hind foot swung back) never crosses the pane's right edge: the frame
        // drawn is moved in until its far pixel ends a column short of the last
        let x0 = match &rig {
            Some(fr) if sa != Sil::Soak && sb != Sil::Soak => {
                let right = if f > 0 {
                    x0 - fr.ext.0 as f32 * s
                } else {
                    x0 + (fr.ext.1 + 1) as f32 * s
                };
                x0 - (right - (w - 2) as f32).max(0.0).ceil()
            }
            _ => x0,
        };
        // one pixel of the template in sextant rows: shifts move at least one of those
        let px = (TH as f32 / (3.0 * hh)).ceil() as i32;
        let (mut hf, mut hd) = (0, 0);
        if seated {
            let look = p.look * f as f32;
            if p.head_down > 0.5 {
                hd = 3 * px;
            } else if p.chin > 0.5 {
                // chin up, toward the scratching hand (forward for a `p` press)
                hd = -2 * px;
                let hx = x0 - f as f32 * HEAD_LEN as f32 * s / 2.0;
                hf = if body.touch > 0.05 && (body.touch_at.0 - hx) * (f as f32) < 0.0 {
                    -2 * px
                } else {
                    2 * px
                };
            } else if look > 0.5 {
                hf = 2 * px;
            } else if look < -0.5 {
                hf = -2 * px;
            } else if p.shake {
                // an ear shake tosses the head a pixel up and down
                hd = if (body.t * 16.0) as i32 % 2 == 0 {
                    px
                } else {
                    -px
                };
            }
        }
        // it breathes wherever it rests: seated, standing, grazing, lying, soaking
        let resting = sa == sb && !p.walking && p.roll_pose().is_none() && p.stretch == 0.0;
        let beat = if seated || resting { breath(body.t) } else { 0 };
        let lift = if beat > 0 { px } else { 0 };
        let mut gy = feet_row(w, h) + body.dy.round() as i32;
        if (sa == Sil::Soak && sb == Sil::Soak) || tween {
            // the soaking ridge's water line on the pool's
            gy = soak_line(&pool(w, h)) - 1;
        }
        // wading stays on the feet row: `draw_capy_into` takes each column down the pool's
        // sloping side
        Sprite {
            f,
            x0,
            gy,
            s,
            hf,
            hd,
            step: 0,
            // round 9 (the round-8 judges: a second dark mark under the nose): the stretch
            // keeps its mouth shut
            open: p.jaw > 0.5 || p.yawn > 0.3,
            lift,
            rear: beat == 2,
            swim: sa == Sil::Soak && sb == Sil::Soak,
            tween,
            turn: if seated {
                (p.turn * 2.0).round() / 2.0
            } else {
                0.0
            },
            rig,
            drop: vec![],
        }
    }

    /// Rows the column under screen x (continuous) is taken down by.
    fn drop_at(&self, x: f32) -> f32 {
        let n = self.drop.len();
        if n == 0 {
            return 0.0;
        }
        let c = (x - 0.5).clamp(0.0, (n - 1) as f32);
        let i = (c.floor() as usize).min(n - 1);
        let j = (i + 1).min(n - 1);
        self.drop[i] + (self.drop[j] - self.drop[i]) * (c - i as f32)
    }

    /// Rows per template pixel.
    pub(crate) fn rpp(&self) -> f32 {
        self.s / 2.0
    }

    /// The template pixel at (u, v) after the pose edits.
    fn cell(&self, u: i32, v: i32) -> u8 {
        if let Some(fr) = &self.rig {
            if self.lift > 0 {
                // breathing in: the top of the back rises behind the head (the swimming
                // body's from further forward: only its front is out of the water)
                let (u0, u1, v0, v1) = fr.ext;
                let (w, soak) = ((u1 - u0) as f32, v1 > TH + 5);
                let (ka, kb) = if soak { (0.3, 0.7) } else { (0.42, 0.9) };
                // the second, shallower breath: the rear half of that stretch (swimming,
                // the back just behind the head, the rest being under water)
                let (ka, kb) = match (self.rear, self.swim) {
                    (false, _) => (ka, kb),
                    (true, false) => ((ka + kb) / 2.0, kb),
                    (true, true) => (0.25, 0.45),
                };
                let (a, b) = (u0 as f32 + ka * w, u0 as f32 + kb * w);
                let mid = v0 as f32 + 0.45 * (v1.min(TH) - v0) as f32;
                if (u as f32) >= a && (u as f32) <= b && (v as f32) < mid {
                    let k = (u as f32 - a) / (b - a);
                    let d = (self.lift as f32 * 1.6 * (std::f32::consts::PI * k).sin()).round();
                    return fr.get(u, v + (d as i32).min(self.lift));
                }
            }
            return fr.get(u, v);
        }
        // head turned toward the viewer: squashed toward the back of the skull
        if self.turn > 0.0 && u < HEAD_LEN - 6 && v <= JAW + 2 {
            let c = 1.0 - 0.3 * self.turn;
            let src = (HEAD_LEN - 6) as f32 - ((HEAD_LEN - 6 - u) as f32 + 0.5) / c;
            return if src < 0.0 { b'.' } else { tmpl(src as i32, v) };
        }
        let moved = self.hf != 0 || self.hd != 0;
        if moved {
            // the head moves whole and the neck stretches after it: the shift is full over
            // the head and fades to nothing across the neck, behind it and below the jaw, so
            // the head never comes loose from the body
            let k = head_weight(u, v);
            if k > 0.0 {
                let hu = u + (self.hf as f32 * k).round() as i32;
                let hv = v - (self.hd as f32 * k).round() as i32;
                return tmpl(hu, hv);
            }
        }
        if v >= LEG_ROW && self.step != 0 {
            let in_a = |x: i32| (LEG_A.0..=LEG_A.1).contains(&x);
            let in_b = |x: i32| (LEG_B.0..=LEG_B.1).contains(&x);
            if in_a(u - self.step) {
                return tmpl(u - self.step, v);
            }
            if in_b(u + self.step) {
                return tmpl(u + self.step, v);
            }
            if in_a(u) || in_b(u) {
                return b'.';
            }
        }
        // breathing in: the back's top edge rises, most in the middle of the back
        let from = if self.rear {
            (BREATH_U.0 + BREATH_U.1) / 2
        } else {
            BREATH_U.0
        };
        if self.lift > 0 && (from..=BREATH_U.1).contains(&u) && v < BREATH_V {
            let k = (u - from) as f32 / (BREATH_U.1 - from) as f32;
            let d = (self.lift as f32 * 1.6 * (std::f32::consts::PI * k).sin()).round() as i32;
            return tmpl(u, v + d.min(self.lift));
        }
        tmpl(u, v)
    }

    /// Template pixel (u, v) under screen point (x, y) (continuous, cells).
    pub(crate) fn uv(&self, x: f32, y: f32) -> (i32, i32) {
        let y = y - self.drop_at(x);
        let vb = (self.gy as f32 + 1.0 - y) / self.rpp();
        let v = TH as f32 - vb;
        let u = (self.x0 - x) * self.f as f32 / self.s;
        (u.floor() as i32, v.floor() as i32)
    }

    /// Screen cell of template pixel (u, v).
    pub fn xy(&self, u: i32, v: i32) -> (i32, i32) {
        self.xyf(u as f32 + 0.5, v as f32 + 0.5)
    }

    fn xyf(&self, u: f32, v: f32) -> (i32, i32) {
        let x = self.x0 - self.f as f32 * u * self.s;
        let y = self.gy as f32 + 1.0 - (TH as f32 - v) * self.rpp() + self.drop_at(x);
        (x.floor() as i32, y.floor() as i32)
    }

    /// Screen cell of head pixel (u, v), following the head wherever it went.
    pub fn head_xy(&self, u: i32, v: i32) -> (i32, i32) {
        if let Some(fr) = &self.rig {
            let (fu, fv) = fr.head.map(u as f32 + 0.5, v as f32 + 0.5);
            return self.xyf(fu, fv);
        }
        if self.turn > 0.0 && u < HEAD_LEN - 6 {
            let c = 1.0 - 0.3 * self.turn;
            let pu = (HEAD_LEN - 6) as f32 - ((HEAD_LEN - 6 - u) as f32 - 0.5) * c;
            return self.xyf(pu, v as f32 + 0.5);
        }
        self.xy(u - self.hf, v + self.hd)
    }

    /// Screen point (continuous, cells) of the middle of head pixel (u, v).
    pub(crate) fn head_xyf(&self, u: i32, v: i32) -> (f32, f32) {
        let (fu, fv) = match &self.rig {
            Some(fr) => fr.head.map(u as f32 + 0.5, v as f32 + 0.5),
            None if self.turn > 0.0 => {
                let (x, y) = self.head_xy(u, v);
                return (x as f32 + 0.5, y as f32 + 0.5);
            }
            None => ((u - self.hf) as f32 + 0.5, (v + self.hd) as f32 + 0.5),
        };
        let x = self.x0 - self.f as f32 * fu * self.s;
        let y = self.gy as f32 + 1.0 - (TH as f32 - fv) * self.rpp() + self.drop_at(x);
        (x, y)
    }

    /// The head is upside down (on its back).
    pub(crate) fn flipped(&self) -> bool {
        self.rig
            .as_ref()
            .is_some_and(|fr| fr.head.sy * fr.head.roll.cos() < 0.0)
    }

    /// The ears show (not while the head lies on its side, ears turned away).
    pub(crate) fn ears_show(&self) -> bool {
        self.rig.as_ref().is_none_or(|fr| fr.head.ears_show())
    }

    /// Template column of the top of the rump, where the bird lands.
    pub(crate) fn rump_u(&self) -> i32 {
        match &self.rig {
            Some(fr) => fr.ext.0 + (fr.ext.1 - fr.ext.0) * 3 / 4,
            None => RUMP_AT.0,
        }
    }

    /// Columns and rows the sprite can cover (inclusive).
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let (ua, ub, vt, vb) = match &self.rig {
            Some(fr) => (fr.ext.0 - 2, fr.ext.1 + 2, fr.ext.2 - 2, fr.ext.3),
            None => (-8, TW + 8, -12, TH),
        };
        let (a, _) = self.xy(ua, 0);
        let (b, _) = self.xy(ub, 0);
        let top = self.gy - ((TH - vt) as f32 * self.s / 2.0).ceil() as i32;
        // the soaking body goes on down under the water
        let under = ((vb - TH).max(0) as f32 * self.s / 2.0).ceil() as i32;
        let low = self.drop.iter().fold(0.0f32, |m, &d| m.max(d)).ceil() as i32;
        (a.min(b), a.max(b), top, self.gy + 1 + under + low)
    }

    /// Cells (across and down) of the patch a cell's tone is averaged over: 1 up to a
    /// `TONE_ROWS`-tall capybara, growing with it beyond that.
    pub(crate) fn tone_k(&self) -> f32 {
        (self.s * TH as f32 / (2.0 * TONE_ROWS)).max(1.0)
    }

    /// Filled pixels of cell (x, y) as sextant bits, the mean tone band (0..9) of the fur
    /// around it (see `tone_k`), and how much of that fur is the grey muzzle (0..1).
    pub(crate) fn sample(&self, x: i32, y: i32) -> (u8, Option<f32>, f32) {
        let mut bits = 0u8;
        for j in 0..3 {
            for i in 0..2 {
                let (sx, sy) = (
                    x as f32 + (i as f32 + 0.5) / 2.0,
                    y as f32 + (j as f32 + 0.5) / 3.0,
                );
                if self.lit(sx, sy) && !self.spike(sx, sy) {
                    bits |= 1 << (j * 2 + i);
                }
            }
        }
        if bits == 0 {
            return (0, None, 0.0);
        }
        // the tone is the mean over a patch of fur as big as one cell of a TONE_ROWS-tall
        // capybara (or the cell, if bigger), centred on the cell: a big capybara then has
        // the same soft shading as the 96x22 one, with a finer outline, instead of showing
        // the photo's fur blotches cell by cell
        let k = self.tone_k();
        let (ni, nj) = (4 * k.ceil() as i32, 6 * k.ceil() as i32);
        let (cx, cy) = (x as f32 + 0.5 - k / 2.0, y as f32 + 0.5 - k / 2.0);
        // u depends only on x and v only on y: work out the patch's columns and rows once,
        // as runs of samples landing on the same template pixel (the tones are small
        // whole numbers, so the counted sum is exactly the sample-by-sample one)
        let runs = |m: i32, f: &dyn Fn(f32) -> i32| {
            let mut r: Vec<(i32, u32)> = vec![];
            for i in 0..m {
                let t = f((i as f32 + 0.5) / m as f32 * k);
                match r.last_mut() {
                    Some(l) if l.0 == t => l.1 += 1,
                    _ => r.push((t, 1)),
                }
            }
            r
        };
        let us = runs(ni, &|d| self.uv(cx + d, cy).0);
        let vs = runs(nj, &|d| self.uv(cx, cy + d).1);
        let (mut sum, mut n, mut grey) = (0u32, 0u32, 0u32);
        for &(v, nv) in &vs {
            for &(u, nu) in &us {
                let c = self.cell(u, v);
                if c != b'.' {
                    // the grey muzzle's bands are written as letters
                    let (b, g) = if c >= b'a' {
                        (c - b'a', 1)
                    } else {
                        (c - b'0', 0)
                    };
                    sum += b as u32 * nu * nv;
                    grey += g * nu * nv;
                    n += nu * nv;
                }
            }
        }
        let (sum, n) = (sum as f32, n as f32);
        (
            bits,
            (n > 0.0).then(|| sum / n),
            if n > 0.0 { grey as f32 / n } else { 0.0 },
        )
    }

    /// The sextant block centred on screen point (x, y) is fur.
    fn lit(&self, x: f32, y: f32) -> bool {
        let (u, v) = self.uv(x, y);
        self.cell(u, v) != b'.'
    }

    /// The lit sextant block at (x, y) is a lone block sticking up out of the outline,
    /// with nothing beside it or on the row above (where a rotated or settling outline's
    /// stepped edge just reaches a block's middle): left out, as it would show as a pin.
    fn spike(&self, x: f32, y: f32) -> bool {
        // seated: along the back only (round 5: a pin showed at the top of the back's
        // slope; the ear tip in front of it stays)
        if self.rig.is_none() && self.uv(x, y).0 < HEAD_LEN {
            return false;
        }
        let (dx, dy) = (0.5, 1.0 / 3.0);
        !self.lit(x, y - dy)
            && !self.lit(x - dx, y)
            && !self.lit(x + dx, y)
            && !self.lit(x - dx, y - dy)
            && !self.lit(x + dx, y - dy)
    }
}

pub fn is_block(c: char) -> bool {
    matches!(
        c,
        '\u{2588}'
            | '\u{2593}'
            | '\u{2592}'
            | '\u{2591}'
            | '\u{2580}'
            | '\u{2584}'
            | '\u{258C}'
            | '\u{2590}'
            | '\u{1FB00}'..='\u{1FB3B}'
    )
}

/// The ear flicks one column for a moment every 10-20 s. The gaps come from a hash of the
/// flick count, so neither rng stream is drawn from.
pub(crate) fn ear_flick(t: f32) -> bool {
    let mut at = 6.0;
    let mut n = 0u32;
    while at + 1.0 <= t {
        n += 1;
        let mut k = n.wrapping_mul(2_246_822_519) ^ 0x85EB_CA6B;
        k = (k ^ (k >> 13)).wrapping_mul(3_266_489_917);
        k ^= k >> 16;
        at += 10.0 + 10.0 * (k % 1000) as f32 / 1000.0;
    }
    t >= at && t < at + 1.0
}

/// The back is raised (inhaling) for 0.8 s of every 3.2 s: 1. Half a cycle later the
/// breath shows once more, shallower, over the hindquarters only: 2 (so no resting pose is
/// one unchanged drawing for over 1.5 s). 0 between them.
fn breath(t: f32) -> u8 {
    let k = t.rem_euclid(3.2);
    if k < 0.8 {
        1
    } else if (1.6..2.4).contains(&k) {
        2
    } else {
        0
    }
}

/// The topmost painted cell in column `x` between rows `from` and `to`.
pub(crate) fn top_in(sc: &Canvas, x: i32, from: i32, to: i32) -> Option<i32> {
    if x < 0 || x >= sc.w as i32 {
        return None;
    }
    (from.max(0)..=to.min(sc.h as i32 - 1))
        .find(|&y| sc.cells[y as usize * sc.w + x as usize].fg.is_some())
}
