use super::rig::{Rig, coat};
use super::roll::LieDims;
use super::stand::draw_profile_head;
use super::{BISCUIT, INK, TINT, TONGUE, ground, seat_dims};
use crate::art::{Body, Canvas, Cell, Rgb};
use crate::dog::{Pat, Tail};
use crate::util::{shade, smooth};

/// A rig for the seated front view: `u` is columns from the centre, `v` rows up from the
/// feet; everything is sized from the seated width and height.
pub(crate) fn sit_rig<'a>(body: &Body, w: u16, h: u16) -> Rig<'a> {
    let mut r = Rig::new(body, w, h);
    let (ww, hh) = seat_dims(w, h, body.scale);
    let p = &body.dpose;
    let (feet, _) = ground(w, h);
    r.m = ww;
    r.vb = 0.34 * hh;
    r.rv = 0.30 * hh;
    r.ru = 0.40 * ww;
    r.ll = 0.0;
    r.flip = false;
    r.sq = 1.0;
    r.f = 1.0;
    r.hru = (0.42 * ww).max(4.0);
    r.hrv = 0.18 * hh;
    // the head turns toward a scritching hand
    r.hu = p.tilt * 0.04 * ww + body.dir * body.touch * 0.12 * ww;
    r.hv = 0.745 * hh + p.look_up * 0.03 * hh - p.tilt.abs() * 0.5;
    r.ox = body.cx as f32 + body.dx;
    r.oy = (feet - 1) as f32 + body.dy;
    r
}

fn draw_sit_tail(r: &Rig, cv: &mut Canvas, p: &crate::dog::DogPose, side: f32, hh: f32) {
    let b = r.br;
    let ww = r.m;
    let wag = p.wag_ph.sin() * p.wag.clamp(0.0, 1.0) * 0.5;
    let (bu, bv) = (0.40 * ww, 0.06 * hh + 0.5);
    let (len, thick, ch, col) = match b.tail {
        Tail::Straight => (0.34 * ww, false, '\u{2588}', b.coat),
        Tail::Plume => (0.40 * ww, true, '\u{2593}', shade(b.coat, -0.2, TINT)),
        Tail::Curl => (0.26 * ww, true, '\u{2588}', b.coat),
        Tail::Stub => (0.12 * ww, true, '\u{2588}', b.coat),
        Tail::Pom => (0.22 * ww, false, '\u{2588}', b.coat),
        Tail::Bushy => (0.42 * ww, true, '\u{2593}', shade(b.coat, -0.2, TINT)),
    };
    let n = (len * 1.6).max(3.0) as i32;
    let mut end = (bu, bv);
    for k in 0..=n {
        let t = k as f32 / n as f32;
        // out along the grass, then curling up
        let ang = t * 1.5 + wag;
        let u = bu + len * ang.sin() * 0.9 * (0.4 + 0.6 * t);
        let v = bv + 0.22 * hh * (1.0 - ang.cos()) * if b.tail == Tail::Curl { 1.5 } else { 1.0 };
        r.stamp(cv, side * u, v, ch, col);
        if thick {
            r.stamp(cv, side * (u + 0.7), v, ch, col);
            r.stamp(cv, side * u, v + 1.0, ch, col);
        }
        end = (u, v);
    }
    if b.tail == Tail::Pom {
        r.ell(
            cv,
            (side * end.0, end.1 + 0.5),
            (1.6, 1.0),
            &|_, _, x, y| (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, b.light),
        );
    }
    if matches!(b.tail, Tail::Curl) {
        r.stamp(cv, side * end.0, end.1 + 0.5, '\u{2588}', b.light);
    }
}

pub(crate) fn draw_sit(cv: &mut Canvas, body: &Body) {
    let (w, h) = (cv.w as u16, cv.h as u16);
    let r = sit_rig(body, w, h);
    let (ww, hh) = seat_dims(w, h, body.scale);
    let p = &body.dpose;
    let b = r.br;
    let side = if p.spin < 0.0 { -1.0 } else { 1.0 };
    draw_sit_tail(&r, cv, p, side, hh);
    // haunches (the hind thighs), then the body, chest bib and front legs
    let tu = 0.26 * ww;
    for s in [-1.0f32, 1.0] {
        r.ell(
            cv,
            (s * tu, 0.2 * hh),
            (0.2 * ww, 0.2 * hh),
            &|u, v, x, y| {
                let (c, col) = coat(&r, u, v, x, y);
                (c, shade(col, -0.5, TINT))
            },
        );
        // hind paws poke out to the sides
        r.ell(
            cv,
            (s * (tu + 0.12 * ww), 0.04 * hh + 0.5),
            (0.1 * ww + 0.5, 0.5),
            &|_, _, _, _| {
                (
                    '\u{2588}',
                    if b.pat == Pat::Plain { b.coat } else { b.light },
                )
            },
        );
    }
    r.ell(
        cv,
        (0.0, 0.44 * hh),
        (0.3 * ww, 0.24 * hh),
        &|u, v, x, y| coat(&r, u, v, x, y),
    );
    // chest bib
    r.ell(
        cv,
        (0.0, 0.46 * hh),
        (0.13 * ww, 0.17 * hh),
        &|_, v, _, _| {
            (
                '\u{2588}',
                shade(b.light, ((v - 0.38 * hh) / (0.16 * hh)) * 0.3, TINT),
            )
        },
    );
    // front legs and paws
    let ls = (0.14 * ww).max(2.3);
    let lw = (0.05 * ww).max(1.0);
    let paw = (0.06 * hh).max(1.0);
    for s in [-1.0f32, 1.0] {
        r.fill(
            cv,
            (s * ls - lw - 0.8, s * ls + lw + 0.8),
            (0.0, 0.42 * hh),
            &|u, v, x, y| {
                let du = (u - s * ls).abs();
                let is_paw = v < paw;
                if du > lw + if is_paw { 0.7 } else { 0.0 } {
                    return None;
                }
                if is_paw {
                    let c = if matches!(
                        b.pat,
                        Pat::Corgi | Pat::Beagle | Pat::Husky | Pat::Heeler | Pat::Dachshund
                    ) {
                        b.light
                    } else {
                        shade(b.coat, 0.6, TINT)
                    };
                    return Some(('\u{2588}', c));
                }
                let (c, col) = coat(&r, u, v.min(0.3 * hh), x, y);
                Some((c, shade(col, 0.4, TINT)))
            },
        );
    }
    // scratching: a hind foot lifted to the ear
    if p.scratch > 0.0 {
        let k = (p.fast_ph * 0.5).sin() * 0.5 + 0.5;
        for i in 0..7 {
            let a = i as f32 / 6.0 * p.scratch;
            let (u, v) = (
                tu + (r.hu + r.hru * 0.9 - tu + 0.8 * k) * a,
                0.3 * hh + (r.hv - 0.3 * hh) * a,
            );
            r.stamp(cv, u, v, '\u{2588}', b.coat);
        }
    }
    draw_sit_head(&r, cv, body, hh);
    // ink on the coat
    if let Some((left, ox)) = body.splat {
        let k = if left > 1.4 {
            1.0
        } else {
            (left / 1.4).clamp(0.0, 1.0)
        };
        if k > 0.0 {
            r.ell(
                cv,
                (ox.clamp(-0.2 * ww, 0.2 * ww), 0.38 * hh),
                (0.14 * ww * k, (0.08 * hh * k).max(0.6)),
                &|_, _, _, _| ('\u{2593}', INK),
            );
        }
    }
    if p.carry == 1 {
        r.stamp(cv, r.hu, r.hv - r.hrv * 0.9, '\u{25cf}', BISCUIT);
    }
}

fn draw_sit_head(r: &Rig, cv: &mut Canvas, body: &Body, hh: f32) {
    let b = r.br;
    let p = &body.dpose;
    let (hu, hv, hru, hrv) = (r.hu, r.hv, r.hru, r.hrv);
    let face = if p.spin < 0.0 { -1.0 } else { 1.0 };
    // turning from the side view: the face slides toward `face` (three-quarter view) and
    // the eyes close up, easing back to the front face as `turn` reaches 1
    let q = 1.0 - smooth(0.0, 1.0, p.turn.clamp(0.0, 1.0));
    let fo = face * q * 0.45 * hru;
    let squeeze = 1.0 - 0.5 * q;
    // ears behind the head: pointed and up, or floppy at the sides
    let eard = 0.0;
    for s in [-1.0f32, 1.0] {
        let tilt = if s == face { p.tilt * 0.8 } else { 0.0 };
        let c = shade(b.dark, -0.8, TINT);
        let hu = hu - 0.5 * fo;
        if b.ears_up {
            let eh = (0.17 * hh).max(2.0);
            let eu = hu + s * hru * 0.6;
            let n = eh.ceil() as i32;
            for i in 0..n {
                let wd = ((n - i) as f32 / n as f32 * (hru * 0.45).max(1.5)).max(1.0);
                r.fill(
                    cv,
                    (eu - wd, eu + wd),
                    (
                        hv + hrv * 0.55 + i as f32 - 0.5 + eard,
                        hv + hrv * 0.55 + i as f32 + 0.5,
                    ),
                    &|u, _, _, _| ((u - eu).abs() <= wd * 0.5 + 0.4).then_some(('\u{2593}', c)),
                );
            }
        } else if b.pat == Pat::Poodle {
            r.ell(
                cv,
                (hu + s * hru * 1.05, hv - hrv * 0.2),
                (hru * 0.32, hrv * 0.8),
                &|_, _, x, y| (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, c),
            );
        } else {
            r.ell(
                cv,
                (
                    hu + s * hru * 1.0,
                    hv - hrv * (if b.pat == Pat::Dachshund { 0.9 } else { 0.35 } + tilt * 0.2),
                ),
                if b.pat == Pat::Dachshund {
                    (hru * 0.34, hrv * 1.6)
                } else {
                    (hru * 0.3, hrv * 0.95)
                },
                &|_, _, _, _| ('\u{2593}', c),
            );
        }
    }
    // head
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
            (hu, hv + hrv * 0.9),
            (hru * 0.6, hrv * 0.5),
            &|_, _, x, y| (if (x + y) % 2 == 0 { '@' } else { '\u{2588}' }, b.light),
        );
    }
    if b.pat == Pat::Dalmatian {
        r.stamp(cv, hu - hru * 0.6, hv + hrv * 0.4, '\u{25cf}', b.dark);
    }
    // muzzle, nose, mouth
    let muz = if b.pat == Pat::Shepherd {
        b.dark
    } else {
        b.light
    };
    let (mv, mru, mrv) = (hv - hrv * 0.42, hru * 0.38, (hrv * 0.36).max(1.0));
    let hu = hu + fo;
    r.ell(cv, (hu, mv), (mru, mrv), &|_, _, _, _| ('\u{2588}', muz));
    let nv = mv + mrv * 0.55;
    r.stamp(cv, hu - 0.5, nv, '\u{2588}', b.nose);
    r.stamp(cv, hu + 0.5, nv, '\u{2588}', b.nose);
    // the nose's screen columns and row (the nap keeps the lids clear of it)
    let (nx0, ny) = r.xy(hu - 0.5, r.fv(nv));
    let nx1 = r.xy(hu + 0.5, r.fv(nv)).0;
    if p.open > 0.15 || p.tongue > 0.3 {
        let m = (0x70, 0x20, 0x30);
        r.stamp(cv, hu - 0.5, mv - mrv + 0.2, '\u{2584}', m);
        r.stamp(cv, hu + 0.5, mv - mrv + 0.2, '\u{2584}', m);
        if p.tongue > 0.3 {
            r.stamp(cv, hu - 0.5, mv - mrv - 0.8, '\u{2588}', TONGUE);
            r.stamp(cv, hu + 0.5, mv - mrv - 0.8, '\u{2588}', TONGUE);
        }
    }
    // big wide-set eyes with a shine, rosy cheeks; eyes follow the look direction
    // eye offset snapped to half columns so both eyes land on the same cell grid offset
    // (otherwise one eye's ellipse samples a cell fewer than the other)
    let ex = ((0.5 * hru).max(2.0) * squeeze * 2.0).round() / 2.0;
    let ev = hv + 0.12 * hrv;
    let nap = body.closed;
    // asleep the eyes look nowhere: centred on the face
    let shift = if nap { 0.0 } else { 0.5 * face };
    let dark = (0x18, 0x12, 0x14);
    let iris = if b.eye.0 as u32 + b.eye.1 as u32 + b.eye.2 as u32 > 200 {
        b.eye
    } else {
        dark
    };
    for s in [-1.0f32, 1.0] {
        let eu = hu + s * ex + shift;
        if nap {
            // asleep: a dark `u` lid line per eye, 3 cells on a wide head, 2, or one
            let wide = if ex >= 3.0 {
                8.0
            } else if ex >= 2.5 {
                5.0
            } else {
                0.0
            };
            let cells: &[(f32, char, char)] = if wide >= 8.0 {
                &[
                    (-1.0, '\u{2580}', '\\'),
                    (0.0, '\u{2580}', '_'),
                    (1.0, '\u{2580}', '/'),
                ]
            } else if wide >= 5.0 {
                &[(-0.5, '\u{2580}', '\\'), (0.5, '\u{2580}', '/')]
            } else {
                &[(0.0, '\u{2580}', 'u')]
            };
            // screen columns of the lid; on a small head it is pushed outward so at least
            // one fur column stays between the lid and the nose
            let (_, ey) = r.xy(eu, r.fv(ev));
            let mut cols: Vec<(i32, char, char)> = cells
                .iter()
                .map(|&(du, ch, a)| (r.xy(eu + du, r.fv(ev)).0, ch, a))
                .collect();
            if (ey - ny).abs() <= 1 {
                let lo = cols.iter().map(|c| c.0).min().unwrap_or(0);
                let hi = cols.iter().map(|c| c.0).max().unwrap_or(0);
                let (a0, a1) = (nx0.min(nx1), nx0.max(nx1));
                let d = if s < 0.0 {
                    -(hi - (a0 - 2)).max(0)
                } else {
                    (a1 + 2 - lo).max(0)
                };
                for c in cols.iter_mut() {
                    c.0 += d;
                }
            }
            // no cell background: put fur above and below so the dark lid has fur around it
            let fur = shade(b.coat, 0.0, TINT);
            for &(x, _, _) in &cols {
                for dy in [-1, 1] {
                    if (ey + dy - ny).abs() > 0 || x < nx0.min(nx1) || x > nx0.max(nx1) {
                        cv.put(x, ey + dy, '\u{2588}', fur);
                    }
                }
            }
            // and fur between the lid and the nose on the lid's row
            if (ey - ny).abs() <= 1 {
                let (a0, a1) = (nx0.min(nx1), nx0.max(nx1));
                for &(x, _, _) in &cols {
                    let gap = if s < 0.0 { x + 1..a0 } else { a1 + 1..x };
                    for gx in gap {
                        if gx != x {
                            cv.put(gx, ey, '\u{2588}', fur);
                        }
                    }
                }
            }
            for &(x, ch, a) in &cols {
                cv.put(
                    x,
                    ey,
                    if cv.ascii { a } else { ch },
                    if cv.ascii { dark } else { fur },
                );
            }
        } else if body.closed || body.blink {
            // closed lid: the cell is lid skin with a thin dark gap along its top edge (the lash line), so
            // it reads as a slit under a lid, not a hole; one `-` per eye in ascii
            let skin = shade(b.coat, 1.0, TINT);
            for du in [-0.5f32, 0.5] {
                let ch = if cv.ascii { '-' } else { '\u{2586}' };
                r.stamp(cv, eu + du, ev, ch, if cv.ascii { dark } else { skin });
            }
        } else {
            let (eru, erv) = ((0.11 * hru).max(1.0), (0.13 * hrv).max(1.0));
            r.ell(cv, (eu, ev), (eru, erv), &|_, _, _, _| ('\u{2588}', iris));
            // the shine up-left in both eyes (one light source), as before the eye-size fix
            r.stamp(cv, eu - 0.4, ev + erv * 0.6, '\u{25cf}', (255, 255, 255));
        }
        r.stamp(
            cv,
            hu + s * (ex + 0.28 * hru * squeeze),
            hv - 0.3 * hrv,
            '\u{2592}',
            (0xF0, 0x90, 0xA0),
        );
    }
    if p.bark > 0.25 {
        for k in 0..3 {
            r.stamp(
                cv,
                hu + face * (hru + 1.5 + 2.2 * k as f32),
                mv + 0.4 * k as f32,
                ')',
                (0xFF, 0xF0, 0xA0),
            );
        }
    }
}

// ------------------------------------------------------------ the seated head, anywhere

/// One head, drawn alone: cells relative to the head's centre cell.
type Sprite = Vec<(i32, i32, Cell)>;

/// The seated dog's head drawn on its own at the seated size, as cells relative to its
/// centre, so every pose pastes exactly the seated head: the same rows and columns, eyes,
/// blush, nose, ears and markings. `side` draws the chibi profile facing `face`.
pub(crate) fn head_sprite(
    body: &Body,
    w: u16,
    h: u16,
    ascii: bool,
    side: bool,
    face: f32,
) -> Sprite {
    let mut b = body.clone();
    b.dx = 0.0;
    b.dy = 0.0;
    b.cx = w as i32 / 2;
    b.dpose.shake = 0.0;
    b.dpose.look_up = 0.0;
    b.dpose.spin = face;
    let (_, hh) = seat_dims(w, h, body.scale);
    let mut r = sit_rig(&b, w, h);
    r.hu = 0.0;
    r.hv = 0.745 * hh;
    r.shake = 0.0;
    let mut tmp = Canvas::new(w, h, ascii);
    if side {
        r.f = face;
        draw_profile_head(&r, &mut tmp, &b, hh);
    } else {
        draw_sit_head(&r, &mut tmp, &b, hh);
    }
    let (cx, cy) = (r.ox.round() as i32, (r.oy - r.hv).round() as i32);
    let mut out = vec![];
    for y in 0..tmp.h as i32 {
        for x in 0..tmp.w as i32 {
            let c = tmp.cells[(y * tmp.w as i32 + x) as usize];
            if c.fg.is_some() {
                out.push((x - cx, y - cy, c));
            }
        }
    }
    out
}

/// Paste a head sprite with its centre at local (`u`, `v`) of `r`. `flip` turns it upside
/// down (on its back); cells that would land below `floor` (local v) fold up onto it.
pub(crate) fn paste(
    r: &Rig,
    cv: &mut Canvas,
    s: &Sprite,
    (u, v): (f32, f32),
    flip: bool,
    floor: f32,
) {
    let x0 = (r.ox + r.f * r.sq * u).round() as i32;
    let y0 = (r.oy - v).round() as i32;
    let ground = (r.oy - floor).round() as i32;
    for &(dx, dy, c) in s {
        let Some(col) = c.fg else { continue };
        let (y, ch) = if flip {
            let ch = match c.ch {
                '\u{2580}' => '\u{2584}',
                '\u{2584}' => '\u{2580}',
                k => k,
            };
            (y0 - dy, ch)
        } else {
            (y0 + dy, c.ch)
        };
        let y = y.min(ground);
        let x = x0 + dx + r.shear(y);
        cv.put(x, y, ch, col);
    }
}

/// The seated front leg's half-width (columns): every leg in every pose is this thick.
pub(crate) fn seat_lw(ww: f32) -> f32 {
    (0.05 * ww).max(1.0)
}

/// A straight piece of leg from `a` to `b` (local), as thick as the seated front leg: a
/// cell is in when it is within `lw` columns or 0.8 rows of the line.
pub(crate) fn fat_seg(
    r: &Rig,
    cv: &mut Canvas,
    a: (f32, f32),
    b: (f32, f32),
    lw: f32,
    paint: &dyn Fn(f32, f32, i32, i32) -> (char, Rgb),
) {
    let tv = 0.8;
    let (ax, ay, bx, by) = (a.0 / lw, a.1 / tv, b.0 / lw, b.1 / tv);
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = (dx * dx + dy * dy).max(1e-6);
    r.fill(
        cv,
        (a.0.min(b.0) - lw - 1.0, a.0.max(b.0) + lw + 1.0),
        (a.1.min(b.1) - 1.0, a.1.max(b.1) + 1.0),
        &|u, v, x, y| {
            let (px, py) = (u / lw - ax, v / tv - ay);
            let t = ((px * dx + py * dy) / l2).clamp(0.0, 1.0);
            let (ex, ey) = (px - t * dx, py - t * dy);
            (ex * ex + ey * ey <= 1.0).then(|| paint(u, v, x, y))
        },
    );
}

/// The seated dog's rounded paw (5 columns by 2 rows at the seated size), centred at local
/// (`u`, `v`); `v` should sit half way between two rows.
pub(crate) fn seat_paw(r: &Rig, cv: &mut Canvas, (u, v): (f32, f32), lw: f32, c: Rgb) {
    r.ell(cv, (u, v), (lw + 1.0, 1.0), &|_, _, _, _| ('\u{2588}', c));
}

/// A chunky leg through `pts` (local) with the seated paw at the end, toes `toe` columns
/// forward of the last point.
pub(crate) fn chunky_leg(
    r: &Rig,
    cv: &mut Canvas,
    pts: &[(f32, f32)],
    lw: f32,
    fur: Rgb,
    paw: Rgb,
    toe: f32,
) {
    for s in pts.windows(2) {
        fat_seg(r, cv, s[0], s[1], lw, &|_, _, _, _| ('\u{2588}', fur));
    }
    if let Some(&(u, v)) = pts.last() {
        seat_paw(r, cv, (u + toe, v), lw, paw);
    }
}

/// The seated haunch (hind thigh), the same size and shade as on the seated dog.
pub(crate) fn seat_haunch(r: &Rig, cv: &mut Canvas, at: (f32, f32), d: &LieDims, dk: f32) {
    r.ell(cv, at, (0.2 * d.ww, 0.2 * d.hh), &|u, v, x, y| {
        let (c, col) = coat(r, u, v, x, y);
        (c, shade(col, dk, TINT))
    });
}

// ------------------------------------------------------------ rolling over
