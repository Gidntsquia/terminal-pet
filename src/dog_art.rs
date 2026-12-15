//! Dog and backyard drawing (step 3 of the wiki's Adding-a-pet.md: `src/<pet>_art.rs`).
//! The dog is a side view built from ellipses in a local frame: `u` runs forward along
//! the facing direction (columns), `v` runs up from the feet (rows).
use self::layout::{house, house_covers};
use self::rig::draw_tail;
use self::roll::{draw_roll, lie_dims, lie_head_v, lie_rig, roll_body};
use self::sit::{draw_sit, sit_rig};
use self::stand::{draw_stand_head, profile, stand_body, stand_leg, stand_mouth, stand_rig};
use crate::app::{App, Kind};
use crate::art::{Body, Canvas, Cell, Rgb, lerp};
use crate::dog::{BREEDS, HOLE_FILL, HOLE_STAY, RollPose};
use crate::util::{hash, smooth};

mod layout;
mod rig;
mod roll;
mod sit;
mod stand;
mod yard;

pub use layout::{
    NAP_SCALE, door, door_x, geo_dog, ground, horizon, house_right, seat_dims, seat_half, tree_left,
};
pub use stand::leg_frac;
pub use yard::draw_yard;

const TINT: (f32, f32) = (0.15, 0.22);
const GRASS: Rgb = (0x3E, 0x9B, 0x4A);
const GRASS_D: Rgb = (0x2A, 0x6E, 0x36);
const WOOD: Rgb = (0xB8, 0x8A, 0x5A);
const WOOD_D: Rgb = (0x84, 0x5E, 0x38);
const HOUSE: Rgb = (0xB0, 0x70, 0x40);
const ROOF: Rgb = (0x9A, 0x3C, 0x30);
const TRUNK: Rgb = (0x6B, 0x4A, 0x2A);
const LEAF: Rgb = (0x2E, 0x8B, 0x3E);
const LEAF2: Rgb = (0x44, 0xA8, 0x54);
pub(crate) const SUN: Rgb = (0xF8, 0xD0, 0x50);
const FLOWER: Rgb = (0xF0, 0x70, 0xA0);
const FLOWER2: Rgb = (0xF8, 0xE0, 0x70);
const CLOUD: Rgb = (0xC8, 0xD0, 0xE0);
const DIRT: Rgb = (0x6A, 0x46, 0x2C);
const BALL: Rgb = (0xE8, 0x50, 0x30);
const BISCUIT: Rgb = (0xE0, 0xA8, 0x60);
const TONGUE: Rgb = (0xE8, 0x6A, 0x7A);
const INK: Rgb = (0x38, 0x28, 0x68);
const ZZZ: Rgb = (0xB0, 0xC0, 0xF0);

// ------------------------------------------------------------ layout

pub fn draw_dog(cv: &mut Canvas, body: &Body) {
    let p = &body.dpose;
    if p.inside {
        draw_inside(cv, body);
        return;
    }
    if let Some((pose, k)) = p.roll_pose() {
        draw_roll(cv, body, pose, k);
        return;
    }
    if p.seated() {
        draw_sit(cv, body);
        return;
    }
    draw_stand(cv, body, profile(p) || p.turn < 0.15);
}

/// The standing dog; `side` draws the head in profile, else the seated front face.
fn draw_stand(cv: &mut Canvas, body: &Body, side: bool) {
    let (w, h) = (cv.w as u16, cv.h as u16);
    let p = &body.dpose;
    let mut r = stand_rig(body, w, h);
    if !side {
        // turning to face the viewer: the whole body narrows with the head (three-quarter)
        let q = 1.0 - smooth(0.0, 1.0, p.turn.clamp(0.0, 1.0));
        r.sq = (1.0 - 0.45 * q).max(0.5);
    }
    let r = r;
    let m = r.m;
    let (uf, uh) = (0.58 * r.ru, -0.6 * r.ru);
    // front legs: dig alternates them backwards
    let dig = if p.dig > 0.0 {
        (p.fast_ph).sin() * p.dig
    } else {
        0.0
    };
    // far legs (darker, a column behind), tail, body and thigh, near legs, head
    let pi = std::f32::consts::PI;
    stand_leg(&r, cv, p, true, uf - 1.0, pi, true);
    stand_leg(&r, cv, p, false, uh - 1.0, 0.0, true);
    draw_tail(&r, cv, p);
    stand_body(&r, cv);
    if p.scratch <= 0.0 {
        stand_leg(&r, cv, p, false, uh, pi, false);
    }
    stand_leg(&r, cv, p, true, uf - 0.06 * m * dig, 0.0, false);
    // hind leg raised to scratch the ear
    if p.scratch > 0.0 {
        let k = (p.fast_ph * 0.5).sin() * 0.5 + 0.5;
        for i in 0..6 {
            let a = i as f32 / 5.0 * p.scratch;
            let (u, v) = (
                uh + (r.hu - uh + 0.5 * k) * a,
                r.vb - 0.5 + (r.hv - r.vb - 0.5) * a,
            );
            r.stamp(cv, u, v, '\u{2588}', r.br.coat);
            r.stamp(cv, u + 1.0, v, '\u{2588}', r.br.coat);
        }
    }
    draw_stand_head(&r, cv, body, side);
    // dirt flying from the front paws
    if p.dig > 0.2 {
        for i in 0..5 {
            let k = (body.t * 9.0 + i as f32 * 1.7) % 2.0;
            let (u, v) = (
                uf - 1.0 - k * 2.4 - i as f32 * 0.8,
                r.ll * 0.4 + 2.5 * k * (2.0 - k),
            );
            r.stamp(cv, u, v, if i % 2 == 0 { '\'' } else { '.' }, DIRT);
        }
    }
    if p.carry == 2 {
        let (u, v) = stand_mouth(&r, p);
        r.stamp(cv, u, v, '\u{25cf}', BALL);
    }
    // ink on the coat: a blot that shrinks as it is shaken off, with flecks
    if let Some((left, ox)) = body.splat {
        let k = if left > 1.4 {
            1.0
        } else {
            (left / 1.4).clamp(0.0, 1.0)
        };
        if k > 0.0 {
            let u = ox * r.f / r.sq.max(0.3);
            r.ell(
                cv,
                (u - 0.02 * m, r.vb + r.rv * 0.2),
                (0.12 * m * k, (0.08 * m * k).max(0.6)),
                &|_, _, _, _| ('\u{2593}', INK),
            );
        }
        if left < 1.4 {
            for i in 0..6 {
                let a = i as f32 * 1.1 + body.t * 3.0;
                let rad = (1.4 - left) * 0.2 * m + i as f32;
                r.stamp(
                    cv,
                    ox + rad * a.cos(),
                    r.vb + rad * a.sin() * 0.6 + 1.0,
                    '*',
                    INK,
                );
            }
        }
    }
}

/// The napping dog: only its head, at the bottom of the door opening (chin on the house
/// floor), eyes closed, body hidden behind the wall.
fn inside_body(body: &Body, w: u16, h: u16) -> Body {
    let mut b2 = body.clone();
    let lift = (horizon(w, h) - ground(w, h).0) as f32;
    b2.dpose = crate::dog::DogPose {
        ..Default::default()
    };
    b2.closed = true;
    b2.blink = false;
    let _ = (w, h, lift);
    b2
}

fn draw_inside(cv: &mut Canvas, body: &Body) {
    let (w, h) = (cv.w as u16, cv.h as u16);
    draw_sit(cv, &inside_body(body, w, h));
}

/// Zzz drifting up from the napping dog's head.
fn draw_zzz(cv: &mut Canvas, body: &Body, w: u16, h: u16) {
    let r = sit_rig(body, w, h);
    let (hx, hy) = r.xy(r.hu + 0.6 * r.hru, r.hv + r.hrv);
    for i in 0..3 {
        let k = (body.t / 1.5 + i as f32 * 0.33) % 1.0;
        let ch = ['z', 'Z', 'z'][i as usize];
        cv.put(
            hx + (k * 4.0) as i32 + i * 2,
            hy - 1 - (k * 4.0) as i32 - i,
            ch,
            ZZZ,
        );
    }
}

/// Soft darker rim (`▒`) on cells that border empty space, like the cat's gray edge.
fn edge_pass(sc: &mut Canvas) {
    let (w, h) = (sc.w as i32, sc.h as i32);
    let src: Vec<Cell> = sc.cells.clone();
    let at = |x: i32, y: i32| -> bool {
        x >= 0 && y >= 0 && x < w && y < h && src[(y * w + x) as usize].fg.is_some()
    };
    for y in 0..h {
        for x in 0..w {
            let c = src[(y * w + x) as usize];
            let Some(col) = c.fg else { continue };
            if c.ch != '\u{2588}' && c.ch != '\u{2593}' {
                continue;
            }
            if !(at(x - 1, y) && at(x + 1, y) && at(x, y - 1) && at(x, y + 1)) {
                sc.cells[(y * w + x) as usize] = Cell {
                    ch: '\u{2592}',
                    fg: Some(lerp(col, (0, 0, 0), 0.28)),
                    bg: None,
                };
            }
        }
    }
}

pub fn draw_dog_into(cv: &mut Canvas, body: &Body, _mono: bool, id: u8, w: u16, h: u16) {
    let mut sc = Canvas::new(w, h, cv.ascii);
    draw_dog(&mut sc, body);
    edge_pass(&mut sc);
    crate::capybara_art::mud_flecks(&mut sc, body.mud);
    let p = &body.dpose;
    let (x0, _, _, _) = house(w, h);
    // walking into the house hides the body behind its walls and roof; asleep inside,
    // only what the door frames shows
    let hide = false;
    // a scritch leans the whole dog toward the hand, sheared about its feet as the cat is
    let feet = (ground(w, h).0 - 1) as f32 + body.dy;
    for y in 0..sc.h {
        let sh = ((y as f32 - feet) * body.lean).round() as i32;
        for x in 0..sc.w {
            let c = sc.cells[y * sc.w + x];
            if c.fg.is_none() {
                continue;
            }
            let nx = x as i32 + sh;
            if nx < 0 || nx as usize >= cv.w {
                continue;
            }
            let x = nx as usize;
            // walking into the house: the body vanishes behind its walls and roof
            // (the open sky beside the roof still shows the dog)
            let (xi, yi) = (x as i32, y as i32);
            let covered = house_covers(w, h, xi, yi) || xi < x0 - 1;
            if hide && covered {
                continue;
            }
            // asleep inside: nothing pokes out past the door (tail, paws)
            // asleep: everything at about half brightness
            let c = if p.inside {
                Cell {
                    ch: c.ch,
                    fg: c.fg.map(|f| lerp(f, (0, 0, 0), 0.5)),
                    bg: None,
                }
            } else {
                c
            };
            cv.cells[y * cv.w + x] = c;
            cv.owner[y * cv.w + x] = id;
        }
    }
    if p.inside {
        draw_zzz(cv, body, w, h);
    }
}

/// Where the dog's mouth is (cell coordinates), for biscuits and the ball.
pub fn mouth_pos(app: &App, body: &Body) -> (f32, f32) {
    if body.dpose.inside || body.dpose.seated() {
        let inside = inside_body(body, app.w, app.h);
        let body = if body.dpose.inside { &inside } else { body };
        let r = sit_rig(body, app.w, app.h);
        let (x, y) = r.xy(r.hu, r.hv - r.hrv * 0.4);
        return (x as f32, y as f32);
    }
    match body.dpose.roll_pose() {
        Some((RollPose::Sit, _)) => {
            let r = sit_rig(body, app.w, app.h);
            let (x, y) = r.xy(r.hu, r.hv - r.hrv * 0.4);
            return (x as f32, y as f32);
        }
        Some((RollPose::Stand, _)) => {
            let body = &roll_body(body, app.w, app.h);
            let r = stand_rig(body, app.w, app.h);
            let mut p = body.dpose;
            p.walking = true;
            let (u, v) = stand_mouth(&r, &p);
            let (x, y) = r.xy(u, v);
            return (x as f32, y as f32);
        }
        _ => {}
    }
    if let Some((pose, k)) = body.dpose.roll_pose() {
        let br = &BREEDS[body.breed.min(BREEDS.len() - 1)];
        let d = lie_dims(app.w, app.h, body.scale, br);
        let body = &roll_body(body, app.w, app.h);
        let r = lie_rig(body, app.w, app.h, &d, d.rv, d.rv);
        let hv = lie_head_v(pose, &d, k);
        let mv = if pose == RollPose::Back {
            hv + 0.42 * d.hrv
        } else {
            hv - 0.42 * d.hrv
        };
        // the profile snout pokes out toward the way the dog faces
        let (x, y) = r.xy(d.hc + 0.8 * d.hru, mv);
        return (x as f32, y as f32);
    }
    let r = stand_rig(body, app.w, app.h);
    let (u, v) = stand_mouth(&r, &body.dpose);
    let (x, y) = r.xy(u, v);
    (x as f32, y as f32)
}

// ------------------------------------------------------------ props

pub fn draw_props(cv: &mut Canvas, app: &App) {
    if app.kind != Kind::Dog {
        // a dog guest in a cat/squid room carries no props of its own
        return;
    }
    let (feet, _) = ground(app.w, app.h);
    // dug hole
    if let Some((x, age, len)) = app.dog.hole {
        let depth = if len == 0.0 {
            (age / 1.2).min(1.0)
        } else {
            let a = age - len;
            if a > HOLE_STAY {
                1.0 - ((a - HOLE_STAY) / HOLE_FILL).min(1.0)
            } else {
                1.0
            }
        };
        let wd = (2.0 + depth * 5.0).round() as i32;
        let xi = x.round() as i32;
        let y = feet;
        if depth > 0.05 {
            for i in -wd..=wd {
                cv.put(xi + i, y, '\u{2584}', (0x2A, 0x1C, 0x12));
            }
            for i in -(wd - 1)..=(wd - 1) {
                cv.put(xi + i, y - 1, '\u{2580}', DIRT);
            }
            if depth > 0.5 {
                cv.put(xi + wd + 2, y - 1, '.', DIRT);
                cv.put(xi + wd + 3, y, '\u{2584}', DIRT);
            }
        }
    }
    // grass in front: tufts over the bottom row of the paws so they sink into the lawn
    let y = feet - 1;
    if y >= 0 && (y as usize) < cv.h {
        for x in 0..cv.w as i32 {
            let i = y as usize * cv.w + x as usize;
            if cv.cells[i].fg.is_some() && cv.cells[i].ch != ' ' && cv.owner[i] != crate::art::NONE
            {
                let k = hash(x + 5, y, 0);
                if k.is_multiple_of(3) {
                    cv.put(x, y, if k.is_multiple_of(2) { '"' } else { ',' }, GRASS);
                }
            }
        }
    }
    if let Some((x, y)) = app.ball_pos() {
        cv.put(x.round() as i32, y.round() as i32, '\u{25cf}', BALL);
    }
    for (fx, fy) in app.foods() {
        cv.text(fx.round() as i32 - 1, fy.round() as i32, "(o)", BISCUIT);
    }
}
