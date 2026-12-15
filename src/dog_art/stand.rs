use super::rig::{Rig, coat};
use super::roll::paw_col;
use super::sit::{fat_seg, head_sprite, paste, seat_lw, seat_paw};
use super::{TINT, TONGUE, seat_dims};
use crate::art::{Body, Canvas, Rgb};
use crate::dog::{Breed, Pat};
use crate::util::{shade, smooth};

/// Leg length as a share of the withers height (the top of the back): short for the dachshund
/// and corgi, long for the shepherd, dalmatian and poodle.
pub fn leg_frac(b: &Breed) -> f32 {
    match b.pat {
        Pat::Corgi | Pat::Dachshund => 0.3,
        Pat::Shepherd | Pat::Dalmatian | Pat::Poodle => 0.52,
        _ => 0.41,
    }
}

/// The standing dog is the seated dog on its feet: the same head at the same size and
/// height, a body as long as the seated dog is wide (haunch to haunch) and legs as thick as
/// the seated front leg. Local `u` runs forward (columns), `v` up from the grass (rows);
/// `ll` is the leg length below the chest, `vb`/`rv` the body's middle and half-depth at
/// the chest, so the withers sit at `vb + rv`.
pub(crate) fn stand_rig<'a>(body: &Body, w: u16, h: u16) -> Rig<'a> {
    let mut r = Rig::new(body, w, h);
    let (ww, hh) = seat_dims(w, h, body.scale);
    let p = &body.dpose;
    let hru = (0.42 * ww).max(4.0);
    let hrv = 0.18 * hh;
    // chibi like the seated dog: a big round head on a round body with stubby legs
    let withers = 0.54 * hh;
    let ll = (leg_frac(r.br) * withers).max(2.0);
    // as long as the seated dog is wide across the haunches, for every breed
    let ru = 0.46 * ww;
    r.m = ru / 0.42;
    r.ru = ru;
    r.ll = ll;
    r.rv = (withers - ll) / 2.0;
    r.vb = ll + r.rv;
    r.hru = hru;
    r.hrv = hrv;
    let hv0 = 0.745 * hh;
    let hd = p.head_down.max(0.5 * p.crouch);
    let low = hrv * 0.95 + 0.5;
    r.hv = hv0 + p.look_up * 0.03 * hh - hd * (hv0 - low);
    r.hu = 0.6 * ru + hd * 0.25 * hru;
    // a bouncy, happy step: the body and head rise twice per stride, paws stay down
    if p.walking || p.running {
        let amp = if p.running { 1.0 } else { 0.7 };
        let bob = amp * (0.5 - 0.5 * (2.0 * p.step).cos());
        r.ll += bob;
        r.vb += bob;
        r.hv += bob;
    }
    r.flip = false;
    r
}

/// Facing the way it goes (profile) while moving or spinning; facing the viewer otherwise.
pub(crate) fn profile(p: &crate::dog::DogPose) -> bool {
    p.walking || p.running || p.spin.abs() < 0.999
}

/// The profile snout, relative to the head centre: (centre u, centre v, half-width,
/// half-height). It is the seated muzzle seen from the side, poking `1–2` columns past the
/// round head.
fn snout(r: &Rig) -> (f32, f32, f32, f32) {
    let (mru, mrv) = (r.hru * 0.38, (r.hrv * 0.36).max(1.0));
    let tip = r.hru + 1.6;
    (tip - mru, -0.42 * r.hrv, mru, mrv)
}

/// Socks: breeds with white feet get light lower legs.
fn socks(b: &Breed) -> bool {
    matches!(
        b.pat,
        Pat::Corgi | Pat::Beagle | Pat::Husky | Pat::Heeler | Pat::Dachshund
    )
}

/// Colour of the far legs in profile (darker, behind the body).
pub(crate) fn far_leg(b: &Breed) -> Rgb {
    shade(b.coat, -1.1, TINT)
}

/// Colour of the far paws in profile.
pub(crate) fn far_paw(b: &Breed) -> Rgb {
    shade(paw_col(b), -0.9, TINT)
}

/// One leg in profile, jointed: the front leg runs from the shoulder past the elbow, nearly
/// straight down with a slight bend at the wrist; the hind leg is the seated haunch with
/// the shin going back to the hock, then down. Every leg is as thick as the seated front
/// leg and ends in the seated paw, toes forward. `ph` is the walk phase; walking swings the
/// leg from its top joint and lifts the paw on the way forward.
pub(crate) fn stand_leg(
    r: &Rig,
    cv: &mut Canvas,
    p: &crate::dog::DogPose,
    front: bool,
    u0: f32,
    ph: f32,
    far: bool,
) {
    let b = r.br;
    let l = r.ll;
    let d = 2.0 * r.rv;
    // the seated width and height, from the seated head this rig carries
    let (ww, hh) = (r.hru.max(4.0) / 0.42, r.hrv / 0.18);
    let moving = p.running || p.walking;
    let amp = if p.running {
        0.55
    } else if moving {
        0.3
    } else {
        0.0
    };
    let s = (p.step + ph).sin();
    let a = amp * s;
    let lift = if moving {
        (p.step + ph).cos().max(0.0) * if p.running { 0.35 } else { 0.22 }
    } else {
        0.0
    };
    // joints: anchor, upper joint, lower joint, paw (u columns, v rows)
    let j = if front {
        [
            (u0, l + 0.45 * d),
            (u0 - 0.4, l - 0.2),
            (u0 + 0.1, 0.22 * l),
            (u0 + 0.6, 0.0),
        ]
    } else {
        [
            (u0, l + 0.5 * d),
            (u0 + 0.25 * l + 0.8, 0.62 * l),
            (u0 - 0.35 * l - 1.0, 0.3 * l),
            (u0 - 0.25 * l - 0.6, 0.0),
        ]
    };
    // swing about the anchor in visual space (a row is two columns tall)
    let (sa, ca) = a.sin_cos();
    let rot = |q: (f32, f32)| {
        let (dx, dy) = (q.0 - j[0].0, 2.0 * (q.1 - j[0].1));
        (
            j[0].0 + dx * ca - dy * sa,
            j[0].1 + (dx * sa + dy * ca) / 2.0,
        )
    };
    let mut q = [j[0], rot(j[1]), rot(j[2]), rot(j[3])];
    // the paw comes up and folds back while the leg swings forward
    q[2].1 += lift * l * 0.6;
    q[3].1 += lift * l;
    q[3].0 -= lift * l * if front { 1.4 } else { 0.4 };
    let floor = q[3].1.min(q[2].1 - 1.0).min(0.0);
    for k in q.iter_mut() {
        k.1 -= floor;
    }
    let fur = if far {
        far_leg(b)
    } else {
        shade(b.coat, 0.15, TINT)
    };
    let sock = socks(b);
    let lower = move |v: f32| -> Rgb {
        if sock && v < 0.45 * l {
            if far {
                shade(b.light, -0.9, TINT)
            } else {
                b.light
            }
        } else {
            fur
        }
    };
    let lw = seat_lw(ww);
    let leg = |_: f32, v: f32, _: i32, _: i32| ('\u{2588}', lower(v));
    if !front {
        // the seated haunch at the hip, its top at the withers
        let dk = if far { -1.1 } else { -0.5 };
        let (hu, hv) = (q[0].0, (l + d - 0.2 * hh).max(0.2 * hh));
        r.ell(cv, (hu, hv), (0.2 * ww, 0.2 * hh), &|u, v, x, y| {
            let (c, col) = coat(r, u, v, x, y);
            (c, shade(col, dk, TINT))
        });
    } else {
        // the upper leg is mostly hidden in the body
        fat_seg(r, cv, q[0], q[1], lw, &leg);
    }
    fat_seg(r, cv, q[1], q[2], lw, &leg);
    fat_seg(r, cv, q[2], q[3], lw, &leg);
    // the seated paw: two rows on the grass, toes forward
    let pc = if far { far_paw(b) } else { paw_col(b) };
    let (pu, pv) = q[3];
    seat_paw(r, cv, (pu + 0.6, pv + 0.5), lw, pc);
    if b.pat == Pat::Poodle {
        // pompoms at the ankle
        let pom = if far {
            shade(b.light, -0.6, TINT)
        } else {
            b.light
        };
        r.ell(
            cv,
            (q[2].0, q[2].1 * 0.6 + 1.0),
            (lw + 1.0, 1.0),
            &|_, _, x, y| (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, pom),
        );
    }
}

/// Body in profile: chest deeper than the belly (the belly line rises toward the hind legs),
/// the back sloping a little down to the tail, round at both ends.
pub(crate) fn stand_body(r: &Rig, cv: &mut Canvas) {
    let (ll, d, ru) = (r.ll, 2.0 * r.rv, r.ru);
    let wh = ll + d;
    let croup = wh - (0.06 * d).max(0.8);
    let tuck = (0.18 * d).max(1.0);
    let cf = (0.55 * ru).min(1.2 * d);
    let cb = (0.5 * ru).min(1.2 * d);
    let (uf, ub) = (ru - cf, -ru + cb);
    let t_of = |u: f32| ((u - ub) / (uf - ub)).clamp(0.0, 1.0);
    let top = |u: f32| croup + (wh - croup) * t_of(u);
    let bot = |u: f32| ll + tuck * (1.0 - smooth(0.3, 0.8, t_of(u)));
    let rear_bot = bot(ub);
    let under = shade(r.br.coat, -0.2, TINT);
    r.fill(cv, (-ru, ru), (ll, wh), &|u, v, x, y| {
        let inside = if u > uf {
            let (a, b) = ((u - uf) / cf, (v - (ll + wh) / 2.0) / (d / 2.0));
            a * a + b * b <= 1.0
        } else if u < ub {
            let (cy, ry) = ((rear_bot + croup) / 2.0, (croup - rear_bot) / 2.0);
            let (a, b) = ((u - ub) / cb, (v - cy) / ry);
            a * a + b * b <= 1.0
        } else {
            v >= bot(u) - 0.5 && v <= top(u) + 0.5
        };
        inside.then(|| {
            if v < bot(u.clamp(ub, uf)) + 0.5 {
                ('\u{2588}', under)
            } else {
                coat(r, u, v, x, y)
            }
        })
    });
    // the seated dog's light chest bib, seen from the side
    let light = r.br.light;
    let (bu, bv) = (ru - 0.3 * cf, ll + 0.45 * d);
    r.ell(cv, (bu, bv), (0.32 * cf, 0.32 * d), &|_, v, _, _| {
        ('\u{2588}', shade(light, ((v - bv) / d) * 0.6, TINT))
    });
}

/// The standing head: the seated head pasted at its seated size, facing the viewer, or the
/// chibi profile on a short neck.
pub(crate) fn draw_stand_head(r: &Rig, cv: &mut Canvas, body: &Body, side: bool) {
    let (w, h) = (cv.w as u16, cv.h as u16);
    if side {
        // neck: from the withers up into the back of the head
        let (nu0, nv0) = (0.5 * r.ru, r.vb + 0.4 * r.rv);
        let (nu1, nv1) = (r.hu - 0.3 * r.hru, r.hv - 0.35 * r.hrv);
        for k in 0..=6 {
            let a = k as f32 / 6.0;
            r.ell(
                cv,
                (nu0 + (nu1 - nu0) * a, nv0 + (nv1 - nv0) * a),
                (0.3 * r.ru, (0.4 * r.rv).max(1.5)),
                &|u, v, x, y| coat(r, u, v.min(r.vb + r.rv), x, y),
            );
        }
    }
    let s = head_sprite(body, w, h, cv.ascii, side, r.f);
    let u = r.hu;
    let r1 = Rig { sq: 1.0, ..*r };
    paste(&r1, cv, &s, (u * r.sq, r.hv), false, -100.0);
}

/// The chibi head in profile, drawn on the seated rig (`hu`, `hv`, `f` set by the caller):
/// the seated round head and colouring, the seated muzzle seen from the side as a short
/// snout poking 1–2 columns past the head and ending in the small dark nose, one seated eye
/// with its white shine, the blush, and one seated ear (floppy or upright, same size).
pub(crate) fn draw_profile_head(r: &Rig, cv: &mut Canvas, body: &Body, hh: f32) {
    let b = r.br;
    let p = &body.dpose;
    let (hu, hv, hru, hrv) = (r.hu, r.hv, r.hru, r.hrv);
    let ear_c = shade(b.dark, -0.8, TINT);
    let up_ear = |cv: &mut Canvas, eu: f32, c: Rgb| {
        // the seated pointed ear, leaning back a little
        let eh = (0.17 * hh).max(2.0);
        let n = eh.ceil() as i32;
        for i in 0..n {
            let wd = ((n - i) as f32 / n as f32 * (hru * 0.45).max(1.5)).max(1.0);
            let lean = p.tilt * i as f32 * 0.3 - 0.2 * i as f32;
            r.fill(
                cv,
                (eu - wd + lean, eu + wd + lean),
                (
                    hv + hrv * 0.55 + i as f32 - 0.5,
                    hv + hrv * 0.55 + i as f32 + 0.5,
                ),
                &|u, _, _, _| ((u - eu - lean).abs() <= wd * 0.5 + 0.4).then_some(('\u{2593}', c)),
            );
        }
    };
    // the far ear peeks up behind
    if b.ears_up {
        up_ear(cv, hu + 0.2 * hru, shade(ear_c, -0.6, TINT));
    }
    // the seated round head
    r.ell(cv, (hu, hv), (hru, hrv), &|_, v, x, y| {
        let rel = ((v - hv) / hrv).clamp(-1.0, 1.0);
        match b.pat {
            Pat::Husky => {
                if rel < 0.2 {
                    ('\u{2588}', b.light)
                } else {
                    ('\u{2593}', b.coat)
                }
            }
            Pat::Poodle => (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, b.light),
            _ => ('\u{2588}', shade(b.coat, rel * 0.5, TINT)),
        }
    });
    if b.pat == Pat::Poodle {
        r.ell(
            cv,
            (hu - 0.1 * hru, hv + hrv * 0.9),
            (hru * 0.6, hrv * 0.5),
            &|_, _, x, y| (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, b.light),
        );
    }
    if b.pat == Pat::Dalmatian {
        r.stamp(cv, hu - hru * 0.25, hv + hrv * 0.4, '\u{25cf}', b.dark);
    }
    // the seated muzzle, seen from the side
    let muz = if b.pat == Pat::Shepherd {
        b.dark
    } else {
        b.light
    };
    let (mcu, mcv, mru, mrv) = snout(r);
    let (mu, mv) = (hu + mcu, hv + mcv);
    r.ell(cv, (mu, mv), (mru, mrv), &|_, _, _, _| ('\u{2588}', muz));
    let tip = mu + mru;
    // mouth: a short line under the snout; open, a dark grin with the tongue out
    let mouth = (0x70, 0x20, 0x30);
    let low = mv - mrv + 0.2;
    if p.open > 0.15 || p.tongue > 0.3 {
        for k in 0..3 {
            r.stamp(cv, tip - 1.5 - k as f32, low, '\u{2584}', mouth);
        }
        if p.tongue > 0.3 {
            r.stamp(cv, tip - 2.5, low - 1.0, '\u{2588}', TONGUE);
            r.stamp(cv, tip - 3.5, low - 1.0, '\u{2588}', TONGUE);
        }
    } else if !cv.ascii {
        r.stamp(cv, tip - 2.0, low + 0.6, '\u{2581}', mouth);
    }
    // the small dark nose at the top of the snout tip ('▇' is left alone by the edge pass)
    let nose = if cv.ascii { '#' } else { '\u{2587}' };
    let nv = mv + mrv * 0.55;
    r.stamp(cv, tip - 0.4, nv, nose, b.nose);
    r.stamp(cv, tip - 1.4, nv, nose, b.nose);
    // the seated eye with its white shine, and the blush below and behind it
    let (eu, ev) = (hu + 0.42 * hru, hv + 0.12 * hrv);
    let dark = (0x18, 0x12, 0x14);
    // on the move the eye stays open with its shine (no blink mid-stride)
    let moving = p.walking || p.running;
    if (body.closed || body.blink) && !moving {
        r.stamp(cv, eu - 0.5, ev, '\u{2580}', dark);
        r.stamp(cv, eu + 0.5, ev, '\u{2580}', dark);
    } else {
        let iris = if b.eye.0 as u32 + b.eye.1 as u32 + b.eye.2 as u32 > 200 {
            b.eye
        } else {
            dark
        };
        let (eru, erv) = ((0.11 * hru).max(1.0), (0.13 * hrv).max(1.0));
        r.ell(cv, (eu, ev), (eru, erv), &|_, _, _, _| ('\u{2588}', iris));
        r.stamp(
            cv,
            eu - 0.4 * r.f,
            ev + erv * 0.6,
            '\u{25cf}',
            (255, 255, 255),
        );
    }
    r.stamp(
        cv,
        hu + 0.12 * hru,
        hv - 0.3 * hrv,
        '\u{2592}',
        (0xF0, 0x90, 0xA0),
    );
    // the near ear at the back of the head, the seated size
    if b.ears_up {
        up_ear(cv, hu - 0.3 * hru, ear_c);
    } else if b.pat == Pat::Poodle {
        r.ell(
            cv,
            (hu - 0.6 * hru, hv - hrv * 0.2),
            (hru * 0.32, hrv * 0.8),
            &|_, _, x, y| (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, ear_c),
        );
    } else {
        let dach = b.pat == Pat::Dachshund;
        let swing = if p.running { 0.6 * p.step.sin() } else { 0.0 };
        r.ell(
            cv,
            (
                hu - 0.62 * hru - swing,
                hv - hrv * (if dach { 0.9 } else { 0.35 } + p.tilt * 0.2),
            ),
            if dach {
                (hru * 0.34, hrv * 1.6)
            } else {
                (hru * 0.3, hrv * 0.95)
            },
            &|_, _, _, _| ('\u{2593}', ear_c),
        );
    }
    if p.bark > 0.25 {
        for k in 0..3 {
            r.stamp(
                cv,
                tip + 2.0 + 2.2 * k as f32,
                nv - 0.5 + 0.4 * k as f32,
                ')',
                (0xFF, 0xF0, 0xA0),
            );
        }
    }
}

/// Where the standing dog's mouth is (local coordinates).
pub(crate) fn stand_mouth(r: &Rig, p: &crate::dog::DogPose) -> (f32, f32) {
    if profile(p) || p.turn < 0.15 {
        let (mcu, mcv, mru, mrv) = snout(r);
        (r.hu + mcu + mru - 2.0, r.hv + mcv - mrv - 0.3)
    } else {
        (r.hu, r.hv - 0.42 * r.hrv - 0.6)
    }
}
