use super::{Frame, TH, TW, sil_span};
use crate::art::Geo;
use crate::capybara::{CapyPose, Sil};
use crate::capybara_frames::{STRIDE, WALK_N};

/// Row the capybara's feet touch: the cat's paw row, the dog's feet row.
pub fn feet_row(w: u16, h: u16) -> i32 {
    crate::dog_art::ground(w, h).0 - 1
}

/// How much taller than the seated dog the seated capybara is: the round-12 panel's second
/// grow (A3: the coat, feet and face faults major in rounds 3-5), as far as the pane holds
/// it (`capy_h`).
const GROW: f32 = 1.2;

/// Seated height in rows (head top to feet) at a size factor: the seated dog's height grown
/// by `GROW`, up to every row above the feet but the top one (17 at 96x22, the ear on row
/// 1), which the head rises into when it lifts its chin to a scratch (a pane-tall sit cut
/// the lifted ear and crown off), so it is at least as tall as the cat and about 70-81% of
/// the pane.
/// On a narrow pane it is capped so the bank right of the smallest pool still holds it.
pub fn capy_h(w: u16, h: u16, scale: f32) -> f32 {
    // the pool takes 45% of the pane: the seated capybara has to fit on the bank beside it
    // (the standing one, wider, may then stand with its snout over the pool's rim)
    let bank = w as f32 - (w as f32 * 0.45).ceil();
    let fit = (bank - 2.0) * TH as f32 / (2.0 * TW as f32);
    let pane = feet_row(w, h) as f32;
    (crate::dog_art::seat_dims(w, h, scale).1 * GROW)
        .min(pane)
        .min(fit * scale)
}

/// Columns the seated capybara reaches (behind, in front) of its centre at height `hh`.
pub fn reach(_w: u16, _h: u16, hh: f32) -> (f32, f32) {
    let half = (TW as f32 * 2.0 * hh.max(4.0) / TH as f32).round() / 2.0 + 1.0;
    (half, half)
}

pub fn geo_capy(w: u16, h: u16, scale: f32) -> Geo {
    let hh = capy_h(w, h, scale);
    let feet = feet_row(w, h) + 1;
    let total = hh.round() as i32;
    let mh = (total as f32 * 0.35).round() as i32;
    let head = (total as f32 * 0.30).round() as i32;
    let maxw = reach(w, h, hh).1 * 0.8;
    Geo {
        cx: w as i32 / 2,
        top: feet - total,
        mh,
        hh: head,
        al: (total - mh - head).max(1),
        maxw,
        hwh: maxw * 0.7,
    }
}

/// The hot spring on the left of the bank: an ellipse lying on the grass.
#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub x0: i32,
    pub x1: i32,
    pub top: i32,
    pub bot: i32,
}

impl Pool {
    pub fn cx(&self) -> f32 {
        (self.x0 + self.x1) as f32 / 2.0
    }
    /// Leftmost column of water on screen: a big pool runs on past the pane's left edge.
    pub fn vx0(&self) -> i32 {
        self.x0.max(0)
    }
    /// Middle of the water on screen.
    pub fn vcx(&self) -> f32 {
        (self.vx0() + self.x1) as f32 / 2.0
    }
    pub(crate) fn cy(&self) -> f32 {
        (self.top + self.bot) as f32 / 2.0 + 0.5
    }
    pub(crate) fn rx(&self) -> f32 {
        (self.x1 - self.x0) as f32 / 2.0 + 0.5
    }
    pub(crate) fn ry(&self) -> f32 {
        (self.bot - self.top + 1) as f32 / 2.0
    }
    /// 0 at the centre, 1 on the edge.
    pub fn d(&self, x: i32, y: i32) -> f32 {
        let dx = (x as f32 - self.cx()) / self.rx();
        let dy = (y as f32 + 0.5 - self.cy()) / self.ry();
        (dx * dx + dy * dy).sqrt()
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.d(x, y) <= 1.0
    }
}

pub fn pool(w: u16, h: u16) -> Pool {
    let feet = feet_row(w, h) + 1;
    let hz = crate::dog_art::horizon(w, h);
    // at least 45% of the pane is water on screen, and the pool carries on past the left
    // edge (a quarter wider than what shows), so it reads as a big pool
    let x1 = (w as f32 * 0.45).ceil() as i32 - 1;
    let want = (x1 as f32 * 1.25).round() as i32;
    let x0 = (x1 + 1 - want).min(1);
    let deep = ((x1 + 1 - x0) as f32 / 2.0 / 3.0).round() as i32;
    let bot = (hz + deep).min(h as i32 - 5).max(feet);
    Pool {
        x0,
        x1,
        top: hz + 1,
        bot,
    }
}

/// Column the capybara rolls at: the mud patch just right of the pool.
pub fn mud_x(w: u16, h: u16, scale: f32) -> f32 {
    let half = reach(w, h, capy_h(w, h, scale)).1;
    (pool(w, h).x1 as f32 + 2.0 + half)
        .min(w as f32 - 1.0 - half)
        .max(half)
}

/// Column the capybara sits at alone in its scene: on the bank right of the pool.
pub fn home_x(w: u16, h: u16, scale: f32) -> f32 {
    let hh = capy_h(w, h, scale);
    let (back, front) = reach(w, h, hh);
    // and room to stand up where it sits without its snout over the water
    let stand = sil_half(Sil::Stand, capy_h(w, h, scale));
    let lo = pool(w, h).x1 as f32 + (3.0 + back).max(2.0 + stand);
    // `front` has a column of margin in it: the seated body ends a column short of the
    // right edge, as every other frame does
    let hi = w as f32 - 1.0 - front;
    (w as f32 * 0.62).max(lo).min(hi).max(back)
}

/// Column the capybara's centre soaks at: its soaking body over the middle of the pool.
pub fn soak_x(w: u16, h: u16, scale: f32) -> f32 {
    let half = sil_half(Sil::Soak, capy_h(w, h, scale));
    pool(w, h).vcx().max(half)
}

/// Columns the standing capybara's centre walks between: its snout one column clear of
/// the pool's edge, its rump two clear of the right margin (one spot if there is no room).
/// On a pane too narrow for that (the bank right of a 45% pool is about one standing
/// body wide), its snout may go out over the rim by up to `walk_overhang` columns so it
/// still has a few columns to walk.
pub fn walk_range(w: u16, h: u16, scale: f32) -> (f32, f32) {
    let half = sil_half(Sil::Stand, capy_h(w, h, scale));
    let lo = pool(w, h).x1 as f32 + 1.0 + half;
    let hi = w as f32 - 1.0 - half;
    let lo = lo - walk_overhang(w, h, scale) as f32;
    if lo <= hi { (lo, hi) } else { (hi, hi) }
}

/// Columns the walking snout may reach out over the pool's rim (see `walk_range`): on a
/// pane whose bank is shorter than the standing body plus 8 columns it wades in that far
/// with its forefeet, up to half its body.
pub fn walk_overhang(w: u16, h: u16, scale: f32) -> i32 {
    let half = sil_half(Sil::Stand, capy_h(w, h, scale));
    let room = (w as f32 - 1.0 - half) - (pool(w, h).x1 as f32 + 1.0 + half);
    // 8 columns to walk (2 s between turns); never more than half the body over (the
    // standing body is the seated one's own size, so on a 60x20 pane its front half wades)
    (8.0 - room).clamp(0.0, half).ceil() as i32
}

/// Template pixels the standing or walking capybara reaches out on its longer side of
/// the rest frame's middle (the sprite sits on that middle; a walk frame may reach further
/// out on one side, the hind leg swung back).
fn stand_side() -> f32 {
    let (ra, rb) = sil_span(Sil::Stand);
    let (mut a, mut b) = (ra, rb);
    for k in 0..WALK_N {
        let f = Frame::cached(&CapyPose {
            sil: (Sil::Stand, Sil::Stand, 0.0),
            step: k as f32,
            walking: true,
            ..Default::default()
        });
        a = a.min(f.ext.0);
        b = b.max(f.ext.1);
    }
    let m = (ra + rb + 1) as f32 / 2.0;
    (m - a as f32).max((b + 1) as f32 - m)
}

/// Half the width (columns) of silhouette `s` at seated height `hh`.
pub fn sil_half(s: Sil, hh: f32) -> f32 {
    let (mut a, mut b) = sil_span(s);
    if s == Sil::Stand {
        // the widest walk frame
        for k in 0..WALK_N {
            let f = Frame::cached(&CapyPose {
                sil: (s, s, 0.0),
                step: k as f32,
                walking: true,
                ..Default::default()
            });
            a = a.min(f.ext.0);
            b = b.max(f.ext.1);
        }
    }
    if s == Sil::Stand {
        return (stand_side() * 2.0 * hh.max(4.0) / TH as f32).ceil() + 1.0;
    }
    ((b - a + 1) as f32 * 2.0 * hh.max(4.0) / TH as f32 / 2.0).ceil() + 1.0
}

// ------------------------------------------------------------ scene

/// Columns the body moves over one stride (`WALK_N` walk frames) on a `w` x `h` pane at size `scale`.
pub fn stride_cols(w: u16, h: u16, scale: f32) -> f32 {
    STRIDE * 2.0 * capy_h(w, h, scale).max(4.0) / TH as f32
}
