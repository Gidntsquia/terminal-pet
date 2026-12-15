use super::layout::house;
use super::rig::{Rig, coat};
use super::sit::{
    chunky_leg, draw_sit, fat_seg, head_sprite, paste, seat_haunch, seat_lw, seat_paw, sit_rig,
};
use super::{TINT, TONGUE, draw_stand, leg_frac, seat_dims};
use crate::art::{Body, Canvas, Rgb};
use crate::dog::{BREEDS, Breed, Pat, RollPose, Tail};
use crate::util::{hash, shade};

/// The seated dog's sizes, shared by every roll pose so nothing shrinks: the seated head,
/// the seated leg thickness, and a lying body about as long, nose to rump, as the seated
/// dog is tall (in looks: a row is two columns) and as deep as the seated torso is wide.
pub(crate) struct LieDims {
    pub(crate) ww: f32,
    pub(crate) hh: f32,
    pub(crate) hru: f32,
    pub(crate) hrv: f32,
    /// Leg half-width and leg length.
    lw: f32,
    ll: f32,
    /// Lying body: centre column (local), half-length, half-height.
    bu: f32,
    ru: f32,
    pub(crate) rv: f32,
    /// Column of the head's centre.
    pub(crate) hc: f32,
    /// How far pointed ears reach above the head centre (0 for floppy ears).
    ear: f32,
}

pub(crate) fn lie_dims(w: u16, h: u16, scale: f32, b: &Breed) -> LieDims {
    let (ww, hh) = seat_dims(w, h, scale);
    let hru = (0.42 * ww).max(4.0);
    let hrv = 0.18 * hh;
    let ru = ((1.95 * hh - 1.3 * hru) / 2.0).max(0.4 * ww);
    let bu = -0.625 * hru;
    LieDims {
        ww,
        hh,
        hru,
        hrv,
        lw: seat_lw(ww),
        ll: (leg_frac(b) * 0.54 * hh).max(2.0),
        bu,
        ru,
        rv: (0.16 * ww).max(2.0),
        hc: bu + ru + 0.25 * hru,
        ear: if b.ears_up {
            0.55 * hrv + (0.17 * hh).max(2.0).ceil()
        } else {
            0.0
        },
    }
}

pub(crate) fn paw_col(b: &Breed) -> Rgb {
    if matches!(
        b.pat,
        Pat::Corgi | Pat::Beagle | Pat::Husky | Pat::Heeler | Pat::Dachshund
    ) {
        b.light
    } else {
        shade(b.coat, 0.6, TINT)
    }
}

/// A rig for one roll pose: local `u` columns toward the head, `v` rows up from the grass.
/// `coat()` reads the body centre from `vb`/`rv` and the pattern scale from `m`.
pub(crate) fn lie_rig<'a>(body: &Body, w: u16, h: u16, d: &LieDims, bv: f32, rv: f32) -> Rig<'a> {
    let mut r = sit_rig(body, w, h);
    r.f = if body.dpose.spin < 0.0 { -1.0 } else { 1.0 };
    r.sq = 1.0;
    r.vb = bv;
    r.rv = rv;
    r.m = d.ru / 0.42;
    r.hru = d.hru;
    r.hrv = d.hrv;
    r
}

/// Height of the head's centre (local v) in each lying pose.
pub(crate) fn lie_head_v(pose: RollPose, d: &LieDims, k: f32) -> f32 {
    match pose {
        RollPose::Down => 1.1 * d.rv + d.hrv + 0.2 + 0.6 * k,
        RollPose::SideA => d.hrv + 1.1,
        RollPose::SideB => d.hrv + 0.5,
        RollPose::TwistA | RollPose::TwistB => d.hrv + 0.8,
        // upside down, pointed ears prop the head up off the grass
        _ => (d.hrv + 0.5).max(d.ear + 0.5),
    }
}

/// The seated dog's face at the seated size, centred at local (`hc`, `v`). `flip` draws it
/// upside down (on its back) with the tongue flopping out of the side of the mouth.
fn lie_head(cv: &mut Canvas, r: &Rig, body: &Body, d: &LieDims, v: f32, tilt: f32, flip: bool) {
    let (w, h) = (cv.w as u16, cv.h as u16);
    let mut hb = body.clone();
    hb.dpose.tilt = tilt;
    hb.dpose.bark = 0.0;
    if flip {
        hb.dpose.tongue = 0.0;
        hb.dpose.open = 0.0;
    }
    let s = head_sprite(&hb, w, h, cv.ascii, true, r.f);
    // long ears may drape onto the lawn in front; upside down they fold on the grass
    // the head is raised if its ears would hang past the last lawn row above the message row
    let low = s.iter().map(|c| c.1).max().unwrap_or(0);
    let bottom = (r.oy - v).round() as i32 + low;
    let over = (bottom - (cv.h as i32 - 3)).max(0) as f32;
    let v = if flip { v } else { v + over };
    paste(r, cv, &s, (d.hc, v), flip, if flip { 0.0 } else { -6.0 });
    if flip {
        let mv = v + d.hrv * 0.42;
        // the tongue flops out past the upside-down snout tip, down toward the grass
        let tip = d.hc + d.hru + 1.6;
        for k in 0..3 {
            r.stamp(
                cv,
                tip - 0.5 + k as f32,
                mv - (k as f32 * 0.5).floor(),
                '\u{2588}',
                TONGUE,
            );
        }
    }
}

/// The tail lying on the grass behind, wagging.
fn lie_tail(r: &Rig, cv: &mut Canvas, p: &crate::dog::DogPose, root: (f32, f32), ww: f32) {
    let b = r.br;
    let wag = p.wag_ph.sin() * p.wag.clamp(0.0, 1.0);
    let len = match b.tail {
        Tail::Stub => 0.1 * ww,
        Tail::Pom | Tail::Curl => 0.2 * ww,
        _ => 0.32 * ww,
    }
    .max(2.0);
    let thick = matches!(b.tail, Tail::Plume | Tail::Bushy | Tail::Curl);
    let n = (len * 1.4) as i32;
    let mut end = root;
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let u = root.0 - len * t;
        let v = root.1 + (0.12 * ww * t * t * (0.6 + 0.4 * wag)).max(0.0) * 0.5;
        r.stamp(cv, u, v, '\u{2588}', b.coat);
        if thick {
            r.stamp(cv, u, v + 1.0, '\u{2593}', shade(b.coat, -0.2, TINT));
        }
        end = (u, v);
    }
    if b.tail == Tail::Pom {
        r.ell(cv, (end.0, end.1 + 0.5), (1.6, 1.0), &|_, _, x, y| {
            (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, b.light)
        });
    }
}

/// Body lying on its side or back: a level ellipse (the spine stays horizontal). `belly` is
/// how much of it shows the light belly: 0 none (back toward the viewer), 1 the lower half
/// (belly toward the viewer), 2 the upper half (belly up).
fn lie_torso(r: &Rig, cv: &mut Canvas, (bu, bv): (f32, f32), (ru, rv): (f32, f32), belly: f32) {
    let b = r.br;
    r.ell(cv, (bu, bv), (ru, rv), &|u, v, x, y| {
        let rel = (v - bv) / rv;
        let along = ((u - bu) / ru).abs() < 0.82;
        let light = match belly {
            x if x <= 0.0 => false,
            x if x <= 1.0 => rel < 0.4 - 1.0 * x,
            x => rel > 1.6 - x,
        };
        if light && along {
            let spot = b.pat == Pat::Dalmatian && hash(x / 3, y, 0).is_multiple_of(7);
            if spot {
                ('\u{2593}', b.dark)
            } else {
                ('\u{2588}', shade(b.light, 0.2, TINT))
            }
        } else {
            coat(r, u - bu, v, x, y)
        }
    });
}

/// Roll-over for `p`, as a real dog does it: down on its belly (sphinx), flat on one side
/// with the legs out, half over, on its back with the legs bent and tucked, half over, flat
/// on the other side, up on its feet, and sitting. Every frame is the seated dog: the
/// seated head pasted at the seated size, a body as bulky as the seated one, and legs as
/// thick as the seated front leg with the seated paw; the spine stays level while lying.
pub(crate) fn draw_roll(cv: &mut Canvas, body: &Body, pose: RollPose, k: f32) {
    let (w, h) = (cv.w as u16, cv.h as u16);
    let body = &roll_body(body, w, h);
    if pose == RollPose::Sit {
        draw_sit(cv, body);
        return;
    }
    if pose == RollPose::Stand {
        draw_stand(cv, body, true);
        return;
    }
    let br = &BREEDS[body.breed.min(BREEDS.len() - 1)];
    let d = lie_dims(w, h, body.scale, br);
    let p = &body.dpose;
    let ww = d.ww;
    let wig = |ph: f32| (body.t * 9.0 + ph).sin();
    let (bu, ru, rv, lw, ll) = (d.bu, d.ru, d.rv, d.lw, d.ll);
    let hv = lie_head_v(pose, &d, k);
    let rump = bu - 0.62 * ru;
    match pose {
        RollPose::Down => {
            // sphinx: belly on the grass, front legs forward under the chin, the hind leg
            // folded under the haunch, head up
            let bv = rv + 0.2;
            let r = lie_rig(body, w, h, &d, bv, rv);
            let b = r.br;
            let paw = paw_col(b);
            lie_tail(&r, cv, p, (bu - ru + 1.0, 0.8), ww);
            let reach = d.hc + 0.25 * d.hru;
            let far = shade(b.coat, -0.9, TINT);
            chunky_leg(
                &r,
                cv,
                &[(bu + 0.5 * ru, 1.5), (reach - 3.0, 1.5)],
                lw,
                far,
                shade(paw, -0.6, TINT),
                0.5,
            );
            lie_torso(&r, cv, (bu, bv), (ru, rv), 0.0);
            seat_haunch(&r, cv, (rump, 0.2 * d.hh), &d, -0.5);
            // the hind paw pokes out forward under the haunch, as on the seated dog
            seat_paw(&r, cv, (rump + 0.2 * ww, 0.5), lw, paw);
            chunky_leg(
                &r,
                cv,
                &[(bu + 0.55 * ru, 0.5), (reach, 0.5)],
                lw,
                shade(b.coat, 0.15, TINT),
                paw,
                0.5,
            );
            lie_head(cv, &r, body, &d, hv, 0.0, false);
        }
        RollPose::SideA | RollPose::SideB => {
            let a = pose == RollPose::SideA;
            let bv = rv + if a { 1.2 } else { 0.2 };
            let r = lie_rig(body, w, h, &d, bv, rv);
            let b = r.br;
            let paw = paw_col(b);
            lie_tail(&r, cv, p, (bu - ru + 1.0, 0.8), ww);
            let fur = shade(b.coat, 0.15, TINT);
            let top = bv + rv;
            if !a {
                // back toward the viewer: the legs lie on the far side, paws peek over
                for (i, u0) in [0.62f32, 0.36, -0.42, -0.68].iter().enumerate() {
                    let u = bu + u0 * ru;
                    let up = top + 0.5 + (0.6 * wig(i as f32)).round();
                    fat_seg(&r, cv, (u, top - 2.0), (u + 1.0, up), lw, &|_, _, _, _| {
                        ('\u{2588}', shade(b.coat, -0.6, TINT))
                    });
                    seat_paw(&r, cv, (u + 1.5, up), lw, shade(paw, -0.4, TINT));
                }
            }
            lie_torso(&r, cv, (bu, bv), (ru, rv), if a { 0.55 } else { 0.0 });
            if a {
                seat_haunch(&r, cv, (rump, bv), &d, -0.5);
                // belly toward the viewer: all four legs out on the grass in front of it,
                // loosely bent, front legs toward the head, hind legs toward the tail
                let s = |i: f32| 0.5 * wig(i * 1.7);
                let low = (bv - 0.4 * ll).min(-1.5);
                for (i, u0) in [0.5f32, 0.22].iter().enumerate() {
                    let u0 = bu + u0 * ru;
                    let o = s(i as f32);
                    chunky_leg(
                        &r,
                        cv,
                        &[
                            (u0, bv - 0.3 * rv),
                            (u0 + 0.5 * ll + o, 0.5 * (bv + low)),
                            (u0 + 1.1 * ll + o, low),
                        ],
                        lw,
                        fur,
                        paw,
                        0.8,
                    );
                }
                for (i, u0) in [-0.55f32, -0.78].iter().enumerate() {
                    let u0 = bu + u0 * ru;
                    let o = s(i as f32 + 2.0);
                    chunky_leg(
                        &r,
                        cv,
                        &[
                            (u0, bv - 0.3 * rv),
                            (u0 + 0.6 * ll, 0.6 * (bv + low)),
                            (u0 - 0.2 * ll + o, low),
                        ],
                        lw,
                        fur,
                        paw,
                        -0.8,
                    );
                }
            }
            // head lying on the grass at the front, turned on its side
            lie_head(cv, &r, body, &d, hv, if a { 0.8 } else { -0.8 }, false);
        }
        RollPose::TwistA | RollPose::TwistB => {
            // half way over: belly turning up, legs bent and tucked against it
            let a = pose == RollPose::TwistA;
            let bv = rv + 0.4;
            let r = lie_rig(body, w, h, &d, bv, rv);
            let b = r.br;
            let paw = paw_col(b);
            lie_tail(&r, cv, p, (bu - ru + 1.0, 0.8), ww);
            let top = bv + rv;
            let fur = shade(b.coat, if a { 0.15 } else { -0.6 }, TINT);
            let pc = if a { paw } else { shade(paw, -0.4, TINT) };
            let fold = 0.5 * ll;
            let legs = |cv: &mut Canvas| {
                // front legs folded toward the chest, hind legs bent at the hock
                for (i, u0) in [0.5f32, 0.25].iter().enumerate() {
                    let u0 = bu + u0 * ru;
                    let o = 2.0 * i as f32;
                    chunky_leg(
                        &r,
                        cv,
                        &[(u0, top - 2.0), (u0 + 2.0 + o, top + fold)],
                        lw,
                        fur,
                        pc,
                        -1.5,
                    );
                }
                seat_haunch(
                    &r,
                    cv,
                    (rump, top - 0.1 * d.hh),
                    &d,
                    if a { -0.5 } else { -1.0 },
                );
                for (i, u0) in [-0.55f32, -0.75].iter().enumerate() {
                    let u0 = bu + u0 * ru;
                    let o = 2.0 * i as f32;
                    chunky_leg(
                        &r,
                        cv,
                        &[(u0 + 2.0, top + 0.5), (u0 + 4.0 - o, top + fold + 0.5)],
                        lw,
                        fur,
                        pc,
                        -1.5,
                    );
                }
            };
            if !a {
                legs(cv);
            }
            lie_torso(&r, cv, (bu, bv), (ru, rv), if a { 1.55 } else { 1.2 });
            if a {
                legs(cv);
            }
            lie_head(cv, &r, body, &d, hv, if a { 1.3 } else { -1.3 }, false);
        }
        RollPose::Back => {
            let bv = rv + 0.2;
            let r = lie_rig(body, w, h, &d, bv, rv);
            let b = r.br;
            let paw = paw_col(b);
            lie_tail(&r, cv, p, (bu - ru + 1.0, 0.8), ww);
            let top = bv + rv;
            let far = shade(b.coat, -0.6, TINT);
            let fur = shade(b.coat, 0.15, TINT);
            let s = |i: f32| (0.5 * wig(i * 1.9)).round();
            let fold = (0.5 * ll).max(2.0);
            // forelegs: upper arm up from the chest, forearm folded back, paw curled
            let front = |cv: &mut Canvas, u0: f32, i: f32, fur: Rgb, pc: Rgb| {
                let knee = (u0 + 2.0, top + fold + s(i));
                chunky_leg(&r, cv, &[(u0, top - 1.0), knee], lw, fur, pc, -2.0);
            };
            // hind legs: the thigh (the seated haunch) up, shin bent back toward the tail
            let hind = |cv: &mut Canvas, u0: f32, i: f32, fur: Rgb, pc: Rgb, dk: f32| {
                seat_haunch(&r, cv, (u0, top), &d, dk);
                let knee = (u0 + 2.0, top + 0.1 * d.hh + 1.5);
                chunky_leg(
                    &r,
                    cv,
                    &[knee, (u0 - 0.6 * ll, top + fold + 1.0 + s(i))],
                    lw,
                    fur,
                    pc,
                    -0.8,
                );
            };
            front(cv, bu + 0.7 * ru, 0.0, far, shade(paw, -0.4, TINT));
            hind(cv, rump + 3.0, 1.0, far, shade(paw, -0.4, TINT), -1.0);
            lie_torso(&r, cv, (bu, bv), (ru, rv), 1.9);
            front(cv, bu + 0.45 * ru, 2.0, fur, paw);
            hind(cv, rump, 3.0, fur, paw, -0.5);
            // head tilted back on the grass, upside down, tongue out
            lie_head(cv, &r, body, &d, hv, 0.0, true);
        }
        RollPose::Stand | RollPose::Sit => {}
    }
}

/// The body moved sideways, if needed, so the lying dog stays clear of the doghouse and
/// inside the pane.
pub(crate) fn roll_body(body: &Body, w: u16, h: u16) -> Body {
    let full = roll_body_full(body, w, h);
    // shuffle over while lying down, and back while sitting up, so nothing jumps
    let s = match body.dpose.roll_pose() {
        Some((RollPose::Down, k)) => ease_k(k / 0.6),
        Some((RollPose::Sit, k)) => 1.0 - ease_k(k / 0.8),
        _ => 1.0,
    };
    Body {
        dx: body.dx + (full.dx - body.dx) * s,
        ..body.clone()
    }
}

fn ease_k(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn roll_body_full(body: &Body, w: u16, h: u16) -> Body {
    let face = if body.dpose.spin < 0.0 { -1.0 } else { 1.0 };
    let (l, r) = roll_extent(w, h, body.scale, face);
    let (x0, hw, _, _) = house(w, h);
    let c = body.cx as f32 + body.dx;
    let mut dx = body.dx;
    let min_c = (x0 + hw + 1) as f32 - l;
    let max_c = (w as f32 - 2.0) - r;
    if c < min_c {
        dx += min_c - c;
    } else if c > max_c && max_c >= min_c {
        dx -= c - max_c;
    }
    Body { dx, ..body.clone() }
}

/// Screen columns the roll pose covers (left, right) relative to the dog's centre column,
/// so the lying dog can be kept clear of the doghouse.
fn roll_extent(w: u16, h: u16, scale: f32, face: f32) -> (f32, f32) {
    let d = lie_dims(w, h, scale, &BREEDS[0]);
    let back = d.bu - d.ru - 0.32 * d.ww - 1.0;
    let front = (d.hc + d.hru * 1.35).max(0.29 * d.ww + d.hru + 3.0);
    if face > 0.0 {
        (back, front)
    } else {
        (-front, -back)
    }
}

// ------------------------------------------------------------ standing, side view
