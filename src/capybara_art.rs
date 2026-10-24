//! Capybara and riverbank drawing (step 4 of the wiki's Adding-a-pet.md: `src/<pet>_art.rs`).
//! The capybara is a side view built from ellipses and rounded boxes in a local frame:
//! `p` runs forward along the facing direction and `q` up from the feet, both in units of
//! the seated height `H` (one unit of `p` is two columns, since cells are about twice as
//! tall as they are wide).
use crate::app::{App, Kind};
use crate::art::{Body, Canvas, Cell, Geo, Rgb, lerp};
use crate::capybara::{CapyPose, Extra, ROLL_POSES, RollPose, VARIANTS, Variant};

const GRASS: Rgb = (0x4E, 0xA0, 0x48);
const GRASS_D: Rgb = (0x2E, 0x70, 0x34);
const REED: Rgb = (0x5A, 0x94, 0x3C);
const CATTAIL: Rgb = (0x7A, 0x4E, 0x2A);
const WATER: Rgb = (0x4C, 0xA8, 0xC0);
const WATER_D: Rgb = (0x2C, 0x78, 0x98);
const RIPPLE: Rgb = (0xC8, 0xF0, 0xF8);
const STONE: Rgb = (0x9A, 0x96, 0x90);
const STONE_D: Rgb = (0x6E, 0x6A, 0x66);
const STEAM: Rgb = (0xD8, 0xE0, 0xE8);
const MUD: Rgb = (0x6A, 0x48, 0x2C);
const MUD_D: Rgb = (0x4A, 0x32, 0x1E);
const YUZU: Rgb = (0xF2, 0xC0, 0x30);
const RIND: Rgb = (0x48, 0xA8, 0x48);
const MELON: Rgb = (0xF0, 0x50, 0x58);
const SEED: Rgb = (0x20, 0x18, 0x18);
const SUN: Rgb = (0xF8, 0xD0, 0x50);
const CLOUD: Rgb = (0xC8, 0xD0, 0xE0);
const NOSE: Rgb = (0x2C, 0x1C, 0x14);
const EYE: Rgb = (0x1A, 0x10, 0x0A);
const FLUSH: Rgb = (0xF0, 0x70, 0x80);
const ZZZ: Rgb = (0xB0, 0xC0, 0xF0);
const BIRD: Rgb = (0x58, 0x88, 0xD8);
const BEAK: Rgb = (0xF0, 0xA0, 0x30);

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn shade(c: Rgb, k: f32) -> Rgb {
    if k >= 0.0 {
        lerp(c, (255, 255, 255), k * 0.18)
    } else {
        lerp(c, (0, 0, 0), -k * 0.25)
    }
}

/// `unicode` normally, `ascii` under `--ascii` (for glyphs `asciify` would turn into `?`).
fn g(cv: &Canvas, unicode: char, ascii: char) -> char {
    if cv.ascii { ascii } else { unicode }
}

// ------------------------------------------------------------ layout

/// Row the capybara's feet touch: the cat's paw row, the dog's feet row.
pub fn feet_row(w: u16, h: u16) -> i32 {
    crate::dog_art::ground(w, h).0 - 1
}

/// Seated height in rows (head top to feet) at a size factor: the seated dog's height, so
/// it is at least as tall as the cat and about 70-81% of the pane.
pub fn capy_h(w: u16, h: u16, scale: f32) -> f32 {
    crate::dog_art::seat_dims(w, h, scale).1
}

/// Columns the seated capybara reaches (behind, in front) of its centre at height `hh`.
pub fn reach(hh: f32) -> (f32, f32) {
    (2.0 * 0.49 * hh, 2.0 * 0.55 * hh)
}

pub fn geo_capy(w: u16, h: u16, scale: f32) -> Geo {
    let hh = capy_h(w, h, scale);
    let feet = feet_row(w, h) + 1;
    let total = hh.round() as i32;
    let mh = (total as f32 * 0.35).round() as i32;
    let head = (total as f32 * 0.30).round() as i32;
    let maxw = reach(hh).1 * 0.8;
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
    fn cy(&self) -> f32 {
        (self.top + self.bot) as f32 / 2.0 + 0.5
    }
    fn rx(&self) -> f32 {
        (self.x1 - self.x0) as f32 / 2.0 + 0.5
    }
    fn ry(&self) -> f32 {
        (self.bot - self.top + 1) as f32 / 2.0
    }
    /// 0 at the centre, 1 on the edge.
    fn d(&self, x: i32, y: i32) -> f32 {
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
    let x1 = ((w as f32 * 0.34).round() as i32)
        .clamp(16, 36)
        .min(w as i32 / 2);
    Pool {
        x0: 1,
        x1,
        top: hz + 1,
        bot: feet,
    }
}

/// Column the capybara rolls at: the mud patch just right of the pool.
pub fn mud_x(w: u16, h: u16, scale: f32) -> f32 {
    // the rolling capybara reaches about 1.55 heights each way: clear of the pool
    // when the pane is wide enough, never past the right edge
    let hh = capy_h(w, h, scale);
    let clear = pool(w, h).x1 as f32 + 2.0 + 1.55 * hh;
    clear
        .min(w as f32 - 1.0 - 1.55 * hh)
        .max(pool(w, h).x1 as f32 + 2.0)
}

/// Column the capybara sits at alone in its scene: on the bank right of the pool and
/// the mud, so the walk to either shows.
pub fn home_x(w: u16, h: u16, scale: f32) -> f32 {
    let (back, front) = reach(capy_h(w, h, scale));
    let hh = capy_h(w, h, scale);
    let mud_end = mud_x(w, h, scale) + 0.35 * hh + 2.0;
    let lo = (pool(w, h).x1 as f32 + 3.0).max(mud_end) + back;
    let hi = w as f32 - 2.0 - front;
    (w as f32 * 0.62).max(lo).min(hi)
}

// ------------------------------------------------------------ scene

pub fn draw_bank(cv: &mut Canvas, app: &App) {
    let (w, h) = (app.w, app.h);
    let (wi, hi) = (w as i32, h as i32);
    let t = app.t;
    let hz = crate::dog_art::horizon(w, h);
    let ground_bot = hi - 3;
    // sun and two slow clouds
    cv.put(wi - 7, 1, '\u{25cf}', SUN);
    cv.text(wi - 9, 1, "-", SUN);
    cv.text(wi - 5, 1, "-", SUN);
    for (i, y) in [(0, 2), (1, 4)] {
        let span = wi + 20;
        let x = ((i as f32 * 37.0 + t * (0.6 + 0.3 * i as f32)) as i32).rem_euclid(span) - 10;
        let shape = if i == 0 { "(~~~)" } else { "(~~)" };
        if y < hz - 1 {
            cv.text(x, y, shape, CLOUD);
        }
    }
    // the far bank: a line of grass tufts along the horizon
    for x in 0..wi {
        let k = hash(x, hz);
        cv.put(
            x,
            hz,
            if k.is_multiple_of(3) { '"' } else { ',' },
            if k.is_multiple_of(2) { GRASS_D } else { GRASS },
        );
    }
    // the grassy bank down to the message rows
    for y in hz + 1..=ground_bot {
        for x in 0..wi {
            let k = hash(x + 3, y * 7);
            if k.is_multiple_of(5) {
                let ch = ['\'', ',', '"', '`'][(k as usize >> 4) % 4];
                cv.put(x, y, ch, if k.is_multiple_of(3) { GRASS_D } else { GRASS });
            }
        }
    }
    // mud patch beside the pool
    let mx = mud_x(w, h, 1.0).round() as i32;
    let feet = feet_row(w, h);
    let mw = (capy_h(w, h, 1.0) * 0.35).round() as i32 + 1;
    for dx in -mw..=mw {
        let edge = dx.abs() > mw - 2;
        cv.put(
            mx + dx,
            feet + 1,
            if edge { '\u{2591}' } else { '\u{2592}' },
            if edge { MUD } else { MUD_D },
        );
        if dx.abs() < mw - 2 && hash(mx + dx, 9).is_multiple_of(3) {
            cv.put(mx + dx, feet, '\u{2591}', MUD);
        }
    }
    // the hot spring
    let pl = pool(w, h);
    let sink = if app.kind == Kind::Capybara {
        app.capy.sink
    } else {
        0.0
    };
    for y in pl.top - 1..=pl.bot + 1 {
        for x in pl.x0 - 2..=pl.x1 + 2 {
            let d = pl.d(x, y);
            if d <= 1.0 {
                let ripple = ((x as f32) * 0.55 + t * 1.6 + y as f32 * 2.3).sin() > 0.82;
                let (ch, c) = if ripple {
                    ('~', RIPPLE)
                } else {
                    ('\u{2591}', lerp(WATER, WATER_D, d))
                };
                cv.put(x, y, ch, c);
            } else if d <= 1.0 + 1.6 / pl.rx().min(pl.ry() * 2.0) {
                let k = hash(x, y + 11);
                let ch = if k.is_multiple_of(3) { 'O' } else { 'o' };
                cv.put(x, y, ch, if k.is_multiple_of(2) { STONE } else { STONE_D });
            }
        }
    }
    // floating yuzu and a melon rind
    let bob = (t * 0.8).sin();
    let yx = (pl.cx() - pl.rx() * 0.45 + 1.2 * bob).round() as i32;
    let yy = pl.cy().round() as i32;
    cv.put(yx, yy, '\u{25cf}', YUZU);
    cv.put(yx + 1, yy - 1, ',', RIND);
    let rx = (pl.cx() + pl.rx() * 0.35 - 0.8 * bob).round() as i32;
    cv.text(rx, yy + 1, "\\_/", RIND);
    // steam wisps over the water, thicker while the capybara soaks
    let n = 4 + (8.0 * sink) as i32;
    for i in 0..n {
        let k = hash(i, 77);
        let speed = 0.5 + (k % 7) as f32 * 0.08;
        let u = (t * speed * 0.25 + (k % 100) as f32 / 100.0) % 1.0;
        let x0 = pl.x0 as f32 + 2.0 + (k % (pl.x1 - pl.x0 - 3).max(1) as u32) as f32;
        let x = x0 + (u * 6.0 + i as f32).sin() * 1.2;
        let y = pl.top as f32 + 1.0 - u * (pl.top as f32 - 1.0).min(7.0);
        let ch = if u < 0.5 { '~' } else { '\u{b0}' };
        cv.put(
            x.round() as i32,
            y.round() as i32,
            ch,
            lerp(STEAM, WATER, u),
        );
    }
    // reeds at both ends of the pool
    let tall = ((hi as f32) * 0.32).round() as i32;
    for (i, (x, base)) in [
        (pl.x0, pl.top + 1),
        (pl.x0 + 2, pl.top + 2),
        (pl.x1 - 2, pl.bot - 1),
        (pl.x1, pl.bot - 2),
        (pl.x1 + 2, pl.bot),
    ]
    .into_iter()
    .enumerate()
    {
        let hgt = tall - (i as i32 % 3);
        let sway = ((t * 0.9 + i as f32).sin() * 1.2).round() as i32;
        for j in 0..hgt {
            let y = base - j;
            let top = j >= hgt - 2;
            let xx = x + if j > hgt / 2 { sway } else { 0 };
            let ch = if top && i % 2 == 0 {
                '\u{2588}'
            } else if j > hgt / 2 && sway != 0 {
                if sway > 0 { '/' } else { '\\' }
            } else {
                '|'
            };
            cv.put(xx, y, ch, if ch == '\u{2588}' { CATTAIL } else { REED });
        }
    }
}

// ------------------------------------------------------------ body rig

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Coat,
    Light,
    Dark,
    Foot,
}

#[derive(Clone, Copy)]
struct Part {
    c: (f32, f32),
    r: (f32, f32),
    rot: f32,
    pw: f32,
    role: Role,
}

const fn part(c: (f32, f32), r: (f32, f32), role: Role) -> Part {
    Part {
        c,
        r,
        rot: 0.0,
        pw: 2.0,
        role,
    }
}

impl Part {
    fn inside(&self, p: f32, q: f32) -> bool {
        let (dp, dq) = (p - self.c.0, q - self.c.1);
        let (sn, cs) = self.rot.sin_cos();
        let s = dp * cs + dq * sn;
        let r = -dp * sn + dq * cs;
        (s / self.r.0).abs().powf(self.pw) + (r / self.r.1).abs().powf(self.pw) <= 1.0
    }
}

/// The head: a rounded box with a frame for the face features. `dir` is -1 when the head
/// is turned back over the shoulder; `flip` when the capybara lies on its back.
#[derive(Clone, Copy)]
struct Head {
    c: (f32, f32),
    pitch: f32,
    len: f32,
    ht: f32,
    dir: f32,
    flip: bool,
}

impl Head {
    fn rot(&self) -> f32 {
        self.pitch * self.dir
    }
    /// Body-frame point of head-frame (s forward along the snout, r up).
    fn at(&self, s: f32, r: f32) -> (f32, f32) {
        let r = if self.flip { -r } else { r };
        let s = s * self.dir;
        let (sn, cs) = self.rot().sin_cos();
        (self.c.0 + s * cs - r * sn, self.c.1 + s * sn + r * cs)
    }
    fn local(&self, p: f32, q: f32) -> (f32, f32) {
        let (dp, dq) = (p - self.c.0, q - self.c.1);
        let (sn, cs) = self.rot().sin_cos();
        let s = (dp * cs + dq * sn) * self.dir;
        let r = -dp * sn + dq * cs;
        (s, if self.flip { -r } else { r })
    }
    fn part(&self) -> Part {
        Part {
            c: self.c,
            r: (self.len, self.ht),
            rot: self.rot(),
            pw: 3.0,
            role: Role::Coat,
        }
    }
}

struct Rig {
    cx: f32,
    /// Bottom edge of the feet row (rows).
    fy: f32,
    f: f32,
    hh: f32,
}

impl Rig {
    fn xy(&self, p: f32, q: f32) -> (i32, i32) {
        (
            (self.cx + self.f * p * self.hh * 2.0).round() as i32,
            (self.fy - q * self.hh - 0.5).round() as i32,
        )
    }
    fn pq(&self, x: i32, y: i32) -> (f32, f32) {
        (
            (x as f32 - self.cx) * self.f / (2.0 * self.hh),
            (self.fy - (y as f32 + 0.5)) / self.hh,
        )
    }
}

/// What the body is doing, from the pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Sit,
    Stand,
    Loaf,
    Side,
    Back,
}

pub fn shape(p: &CapyPose) -> (Shape, f32) {
    if let Some((r, k)) = p.roll_pose() {
        return match r {
            RollPose::Loaf | RollPose::Belly => (Shape::Loaf, 1.0),
            RollPose::Side => (Shape::Side, 1.0),
            RollPose::Back => (Shape::Back, 1.0),
            RollPose::Other => (Shape::Side, -1.0),
            RollPose::Sit => {
                if k < 0.4 {
                    (Shape::Loaf, 1.0)
                } else {
                    (Shape::Sit, 1.0)
                }
            }
        };
    }
    if p.flop > 0.55 {
        (Shape::Side, 1.0)
    } else if p.flop > 0.0 {
        (Shape::Loaf, 1.0)
    } else if p.sink > 0.0 {
        // sits in the water: head and back above it, short enough to fit the pool
        (Shape::Sit, 1.0)
    } else if p.walking || p.head_down > 0.0 {
        (Shape::Stand, 1.0)
    } else {
        (Shape::Sit, 1.0)
    }
}

pub fn variant(i: usize) -> &'static Variant {
    &VARIANTS[i.min(VARIANTS.len() - 1)]
}

fn rig(body: &Body, w: u16, h: u16) -> (Rig, f32) {
    let v = variant(body.breed);
    let hh = capy_h(w, h, body.scale * v.size).max(4.0);
    let face = if body.cpose.face < 0.0 { -1.0 } else { 1.0 };
    let (_, flip) = shape(&body.cpose);
    (
        Rig {
            cx: body.cx as f32 + body.dx,
            fy: (feet_row(w, h) + 1) as f32 + body.dy,
            f: face * flip,
            hh,
        },
        hh,
    )
}

/// Body parts in painting order, and the head.
fn build(body: &Body) -> (Vec<Part>, Head) {
    let p = &body.cpose;
    let v = variant(body.breed);
    let pup = v.pup;
    let (len, ht) = if pup { (0.21, 0.15) } else { (0.27, 0.15) };
    let (sh, _) = shape(p);
    let mut parts = vec![];

    let head = match sh {
        Shape::Sit => {
            let bw = if pup { 0.31 } else { 0.34 };
            parts.push(part((-0.21, 0.25), (0.27, 0.25), Role::Coat));
            parts.push(Part {
                rot: 0.45,
                pw: 2.2,
                ..part((-0.02, 0.38), (bw, 0.26), Role::Coat)
            });
            parts.push(part((0.15, 0.42), (0.15, 0.24), Role::Light));
            parts.push(Part {
                pw: 3.0,
                ..part((0.20, 0.17), (0.055, 0.17), Role::Coat)
            });
            parts.push(Part {
                pw: 2.5,
                ..part((0.225, 0.035), (0.08, 0.04), Role::Foot)
            });
            parts.push(Part {
                pw: 2.5,
                ..part((-0.10, 0.035), (0.14, 0.045), Role::Foot)
            });
            parts.push(part((0.13, 0.62), (0.14, 0.14), Role::Coat));
            // chin up for a scratch; a yawn tips the nose up too
            let pitch = -0.12 + 0.45 * p.chin + 0.25 * p.yawn;
            let mut c = (if pup { 0.22 } else { 0.26 }, 0.78);
            c.1 -= 0.03 * body.head_dy.clamp(-1.0, 4.0) / 4.0;
            c.1 += 0.04 * p.chin;
            Head {
                c,
                pitch,
                len,
                ht,
                dir: 1.0,
                flip: false,
            }
        }
        Shape::Stand => {
            let sw = if p.walking { p.step.sin() } else { 0.0 };
            let lift = |ph: f32| 0.035 * ph.max(0.0);
            let legs = [(0.26, sw), (-0.28, -sw), (0.20, -sw), (-0.22, sw)];
            for (i, (lp, s)) in legs.into_iter().enumerate() {
                let role = if i < 2 { Role::Dark } else { Role::Coat };
                let lp = lp + 0.05 * s;
                parts.push(Part {
                    pw: 3.0,
                    ..part((lp, 0.14 + lift(s)), (0.05, 0.13), role)
                });
                parts.push(Part {
                    pw: 2.5,
                    ..part((lp + 0.02, 0.03 + lift(s)), (0.07, 0.035), Role::Foot)
                });
                if i == 1 {
                    parts.push(Part {
                        pw: 2.2,
                        ..part((-0.02, 0.42), (0.44, 0.22), Role::Coat)
                    });
                    parts.push(part((0.18, 0.36), (0.16, 0.14), Role::Light));
                }
            }
            parts.push(part((0.30, 0.50), (0.12, 0.13), Role::Coat));
            let d = p.head_down;
            let c = (0.50 + 0.04 * d, 0.56 - 0.38 * d);
            Head {
                c,
                pitch: -0.15 - 0.75 * d,
                len,
                ht,
                dir: 1.0,
                flip: false,
            }
        }
        Shape::Loaf => {
            parts.push(Part {
                pw: 2.5,
                ..part((0.22, 0.03), (0.08, 0.035), Role::Foot)
            });
            parts.push(Part {
                pw: 2.5,
                ..part((-0.30, 0.03), (0.10, 0.035), Role::Foot)
            });
            parts.push(Part {
                pw: 2.2,
                ..part((-0.02, 0.22), (0.46, 0.21), Role::Coat)
            });
            parts.push(part((0.18, 0.16), (0.16, 0.12), Role::Light));
            parts.push(part((0.30, 0.30), (0.12, 0.12), Role::Coat));
            Head {
                c: (0.50, 0.32),
                pitch: -0.05 + 0.2 * p.chin,
                len,
                ht,
                dir: 1.0,
                flip: false,
            }
        }
        Shape::Side => {
            parts.push(Part {
                rot: -0.25,
                ..part((0.30, 0.10), (0.12, 0.04), Role::Coat)
            });
            parts.push(Part {
                rot: -0.25,
                ..part((-0.20, 0.08), (0.13, 0.045), Role::Coat)
            });
            parts.push(part((0.41, 0.07), (0.05, 0.04), Role::Foot));
            parts.push(part((-0.09, 0.05), (0.05, 0.04), Role::Foot));
            parts.push(Part {
                pw: 2.2,
                ..part((-0.02, 0.19), (0.47, 0.17), Role::Coat)
            });
            parts.push(part((0.30, 0.18), (0.12, 0.10), Role::Coat));
            Head {
                c: (0.52, 0.15),
                pitch: 0.04,
                len,
                ht,
                dir: 1.0,
                flip: false,
            }
        }
        Shape::Back => {
            for lp in [-0.28, -0.15, 0.12, 0.25] {
                parts.push(Part {
                    pw: 3.0,
                    ..part((lp, 0.43), (0.04, 0.09), Role::Coat)
                });
                parts.push(part((lp, 0.52), (0.05, 0.035), Role::Foot));
            }
            parts.push(Part {
                pw: 2.2,
                ..part((0.0, 0.22), (0.44, 0.20), Role::Light)
            });
            parts.push(Part {
                pw: 2.2,
                ..part((0.0, 0.12), (0.44, 0.12), Role::Coat)
            });
            Head {
                c: (0.50, 0.16),
                pitch: 0.1,
                len,
                ht,
                dir: 1.0,
                flip: true,
            }
        }
    };
    // looking back over the shoulder turns the head around the neck
    let mut head = head;
    if p.look * body.cpose.face.signum() < -0.5 && sh != Shape::Back {
        let pivot = 0.10;
        head.c.0 = pivot - (head.c.0 - pivot) * 0.8;
        head.c.1 += 0.04;
        head.dir = -1.0;
    } else if p.look * body.cpose.face.signum() > 0.5 {
        head.c.0 += 0.03;
        head.pitch += 0.12;
    }
    (parts, head)
}

/// The head part and the ear, painted after the body.
fn head_parts(head: &Head) -> [Part; 2] {
    let ear = head.at(-0.18 * head.len / 0.27, head.ht * 0.92);
    [
        Part {
            pw: 2.0,
            ..part(ear, (0.045, 0.05), Role::Dark)
        },
        head.part(),
    ]
}

/// Glyph and color of the fur at a cell.
fn fur(v: &Variant, coat: Rgb, role: Role, q: f32, x: i32, y: i32) -> (char, Rgb) {
    let base = match role {
        Role::Coat => coat,
        Role::Light => lerp(coat, v.light, 0.55),
        Role::Dark => shade(lerp(coat, v.dark, 0.6), -0.3),
        Role::Foot => lerp(v.dark, NOSE, 0.4),
    };
    let c = shade(base, (q - 0.45) * 0.9);
    if role == Role::Foot {
        return ('\u{2588}', c);
    }
    if let Some(sp) = v.speck
        && hash(x, y).is_multiple_of(7)
    {
        // a soft fleck in the coat: the glyph keeps variants apart in --ascii
        return (sp, shade(c, -0.15));
    }
    (v.fill, c)
}

/// Brown mud flecks over a body painted on scratch canvas `sc`; `k` (0..1) is how many.
pub fn mud_flecks(sc: &mut Canvas, k: f32) {
    if k <= 0.0 {
        return;
    }
    // splashes on the lower body only (legs, belly, haunch), sparse and soft
    let (mut y0, mut y1) = (i32::MAX, i32::MIN);
    for y in 0..sc.h as i32 {
        if (0..sc.w).any(|x| sc.cells[y as usize * sc.w + x].fg.is_some()) {
            (y0, y1) = (y0.min(y), y1.max(y));
        }
    }
    if y0 > y1 {
        return;
    }
    let from = y0 + (y1 - y0) * 9 / 20;
    for y in from..=y1 {
        for x in 0..sc.w as i32 {
            let i = y as usize * sc.w + x as usize;
            let hsh = hash(x * 3 + 1, y * 5 + 2);
            if sc.cells[i].fg.is_some()
                && hsh.is_multiple_of(7)
                && ((hsh >> 8) % 100) as f32 / 100.0 < k
            {
                let ch = if (hsh >> 4).is_multiple_of(3) {
                    '\u{2593}'
                } else {
                    '\u{2592}'
                };
                sc.put(x, y, g(sc, ch, '%'), MUD_D);
            }
        }
    }
}

/// Soft darker rim on block cells that border empty space.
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
                };
            }
        }
    }
}

/// Paint the capybara's body on `sc` (a scratch canvas the size of the pane).
pub fn draw_capy(sc: &mut Canvas, body: &Body, w: u16, h: u16) {
    let v = variant(body.breed);
    let from = variant(body.breed_from);
    let coat = lerp(from.coat, v.coat, body.bfade);
    let coat = lerp(coat, (255, 255, 255), 0.3 * body.bright);
    let coat = lerp(coat, (0x30, 0x30, 0x38), 0.8 * body.dark);
    let (r, hh) = rig(body, w, h);
    let (mut parts, head) = build(body);
    parts.extend(head_parts(&head));
    let span = (hh * 2.6) as i32 + 4;
    let cxi = r.cx.round() as i32;
    let y0 = (r.fy - hh * 1.35) as i32 - 1;
    let y1 = r.fy.ceil() as i32 + 1;
    for y in y0.max(0)..=y1.min(sc.h as i32 - 1) {
        for x in (cxi - span).max(0)..=(cxi + span).min(sc.w as i32 - 1) {
            let (p, q) = r.pq(x, y);
            if let Some(pt) = parts.iter().rev().find(|pt| pt.inside(p, q)) {
                let (ch, c) = fur(v, coat, pt.role, q, x, y);
                sc.put(x, y, ch, c);
            }
        }
    }
    // a lighter muzzle line and the dark blunt nose pad at the front of the snout
    for y in y0.max(0)..=y1.min(sc.h as i32 - 1) {
        for x in (cxi - span).max(0)..=(cxi + span).min(sc.w as i32 - 1) {
            let (p, q) = r.pq(x, y);
            if !head.part().inside(p, q) {
                continue;
            }
            let (s, rr) = head.local(p, q);
            if s > head.len * 0.80 && rr > -0.03 {
                sc.put(x, y, '\u{2588}', lerp(coat, NOSE, 0.55));
            }
        }
    }
    edge_pass(sc);
    draw_face(sc, body, &r, &head, coat);
    draw_extra(sc, body, &r, &head, &parts, coat);
    mud_flecks(sc, body.mud);
    // fur puffs where the scroll wheel ruffles it
    if body.ruffle > 0.05 {
        let (rx, ry) = body.ruffle_at;
        let ph = (body.t * 8.0) as i32;
        for dy in -2..=2i32 {
            for dx in -4..=4i32 {
                let (x, y) = (rx.round() as i32 + dx, ry.round() as i32 + dy);
                if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
                    continue;
                }
                let i = y as usize * sc.w + x as usize;
                let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| {
                    let (nx, ny) = (x + a, y + b);
                    nx >= 0
                        && ny >= 0
                        && nx < sc.w as i32
                        && ny < sc.h as i32
                        && sc.cells[ny as usize * sc.w + nx as usize].fg.is_some()
                });
                let k = hash(x + ph, y);
                if sc.cells[i].fg.is_none() && near && (k % 3) as f32 <= 2.0 * body.ruffle {
                    sc.put(
                        x,
                        y,
                        if k.is_multiple_of(2) { '"' } else { '\'' },
                        shade(coat, 0.6),
                    );
                } else if sc.cells[i].fg.is_some() && k.is_multiple_of(4) {
                    sc.put(x, y, '"', shade(coat, 0.4));
                }
            }
        }
    }
}

fn draw_face(sc: &mut Canvas, body: &Body, r: &Rig, head: &Head, coat: Rgb) {
    let p = &body.cpose;
    let v = variant(body.breed);
    let big = r.hh >= 13.0;
    let fwd = r.f * head.dir;
    let ls = head.len / 0.27;
    // eye
    let (ex, ey) = r.xy_of(head.at(-0.02 * ls, 0.055));
    let closed = body.closed
        || v.sleepy
        || body.blink
        || p.bliss
        || p.asleep
        || p.yawn > 0.3
        || p.sink > 0.5;
    let n = if big { 2 } else { 1 };
    for i in 0..n {
        let x = ex + i * fwd as i32;
        let ch = if closed {
            g(sc, '\u{25e1}', '-')
        } else if p.wide {
            g(sc, '\u{25cf}', 'o')
        } else {
            g(sc, '\u{25ac}', '=')
        };
        sc.put(x, ey, ch, if closed { shade(coat, -0.9) } else { EYE });
    }
    if v.extra == Extra::Glasses {
        let fx = |d: f32| ex + (d * fwd).round() as i32;
        // bright round frames so they show on every coat
        let frame = (0xF4, 0xEC, 0xD8);
        let (l, rr) = if fwd > 0.0 { ('(', ')') } else { (')', '(') };
        let back = -1.0;
        let front = if big { 2.0 } else { 1.0 };
        sc.put(fx(back), ey, l, frame);
        sc.put(fx(front), ey, rr, frame);
        sc.put(fx(back - 1.0), ey, '-', frame);
        sc.put(fx(back - 2.0), ey, '-', frame);
    }
    // nostril, wiggling after a boop
    let (nx, ny) = r.xy_of(head.at(head.len * 0.9, 0.06));
    let wig = p.nose > 0.0 && ((body.t * 18.0) as i32) % 2 == 0;
    sc.put(
        nx,
        ny - wig as i32,
        if wig { ':' } else { '.' },
        lerp(NOSE, (0xD0, 0xB0, 0xA0), 0.5),
    );
    // whisker dots
    for (s, rr) in [(0.62, -0.01), (0.70, 0.02)] {
        let (wx, wy) = r.xy_of(head.at(head.len * s, rr));
        sc.put(wx, wy, g(sc, '\u{b7}', '.'), shade(coat, 0.9));
    }
    // mouth: calm smile, blissed grin, chewing or a yawn
    let (mx, my) = r.xy_of(head.at(head.len * 0.74, -0.085));
    let open = p.jaw.max(p.yawn);
    if open > 0.25 {
        let ch = if open > 0.7 { 'O' } else { 'o' };
        sc.put(mx, my, ch, (0x50, 0x18, 0x20));
        if open > 0.7 && big {
            sc.put(mx + fwd as i32, my, ch, (0x50, 0x18, 0x20));
        }
    } else {
        let c = shade(coat, -0.9);
        let smile = g(sc, '\u{203f}', '_');
        sc.put(mx, my, smile, c);
        if p.bliss || body.blush > 0.3 {
            sc.put(mx - fwd as i32, my, smile, c);
        }
    }
    // rosy cheek
    if body.blush > 0.2 {
        let (bx, by) = r.xy_of(head.at(head.len * 0.25, -0.05));
        sc.put(bx, by, g(sc, '\u{25cf}', '*'), FLUSH);
    }
}

impl Rig {
    fn xy_of(&self, pq: (f32, f32)) -> (i32, i32) {
        self.xy(pq.0, pq.1)
    }
}

fn draw_extra(sc: &mut Canvas, body: &Body, r: &Rig, head: &Head, parts: &[Part], _coat: Rgb) {
    let v = variant(body.breed);
    let ls = head.len / 0.27;
    let p = &body.cpose;
    // a flicking ear: the tip twitches up a row
    if p.ear.abs() > 0.3 {
        let (x, y) = r.xy_of(head.at(-0.18 * ls, head.ht * 0.92 + 0.06));
        sc.put(x, y, '\'', shade(v.dark, -0.2));
    }
    let top = |s: f32| r.xy_of(head.at(s * ls, head.ht + 0.035));
    match v.extra {
        Extra::None | Extra::Glasses => {}
        Extra::Yuzu => {
            let (x, y) = top(0.0);
            let y = y - 1;
            let n = if r.hh >= 13.0 { 1 } else { 0 };
            for dx in -n..=n {
                sc.put(x + dx, y, '@', YUZU);
            }
            sc.put(x, y - 1, '\'', RIND);
        }
        Extra::Hat => {
            let (x, y) = top(-0.04);
            let straw = (0xE8, 0xC8, 0x70);
            let half = (r.hh * 0.30).round() as i32;
            for dx in -half..=half {
                sc.put(x + dx, y, '=', straw);
            }
            let ch = (half / 2).max(1);
            for dx in -ch..=ch {
                sc.put(x + dx, y - 1, '-', (0xD0, 0x40, 0x40));
                if r.hh >= 11.0 {
                    sc.put(x + dx, y - 2, '\u{2588}', straw);
                }
            }
        }
        Extra::Bow => {
            let (x, y) = r.xy_of(head.at(-0.18 * ls, head.ht + 0.07));
            let pink = (0xF0, 0x70, 0xA8);
            sc.text(x - 1, y, ">o<", pink);
        }
        Extra::Crown => {
            let n = (r.hh * 0.35).round() as i32;
            let (x, y) = top(-0.06);
            let y = y - 1;
            for i in -n..=n {
                let (ch, c) = match (i + n) % 4 {
                    0 => ('*', (0xF0, 0x70, 0xA8)),
                    2 => ('@', (0xF8, 0xE0, 0x70)),
                    _ => (',', RIND),
                };
                sc.put(x + i, y, ch, c);
            }
        }
        Extra::Scarf => {
            // a striped band around the neck part, its end hanging down the chest
            let neck = parts
                .iter()
                .rev()
                .find(|pt| pt.role == Role::Coat && pt.r.0 < 0.16 && pt.r.1 < 0.16)
                .copied();
            if let Some(nk) = neck {
                let (cxn, cyn) = r.xy(nk.c.0, nk.c.1);
                let half = (nk.r.0 * r.hh * 2.0).round() as i32;
                for dx in -half..=half {
                    let (ch, c) = if (dx + cxn).rem_euclid(2) == 0 {
                        ('\u{2593}', (0xD0, 0x40, 0x40))
                    } else {
                        ('\u{2591}', (0xF4, 0xE8, 0xD8))
                    };
                    sc.put(cxn + dx, cyn, ch, c);
                }
                let fx = (r.f * (half as f32 * 0.4)).round() as i32;
                for dy in 1..=2 {
                    sc.put(cxn + fx, cyn + dy, '\u{2593}', (0xD0, 0x40, 0x40));
                }
            }
        }
    }
}

/// Paint the capybara onto `cv` with owner `id`: through a scratch canvas, leaning toward a
/// scratching hand (sheared about the feet row) and, while it soaks, sunk into the water up
/// to its back.
pub fn draw_capy_into(cv: &mut Canvas, body: &Body, id: u8, w: u16, h: u16, pool: Option<Pool>) {
    let mut sc = Canvas::new(w, h, cv.ascii);
    draw_capy(&mut sc, body, w, h);
    let (r, hh) = rig(body, w, h);
    let p = &body.cpose;
    let feet = r.fy - 1.0;
    // the water line: everything below it is under water. In its own pool the
    // capybara also drops into the water so only the back and head stay above it.
    let (dy, clip) = soak_shift(&sc, p.sink, pool, r.fy, hh);
    if dy > 0 {
        let mut moved = Canvas::new(w, h, cv.ascii);
        for y in 0..sc.h.saturating_sub(dy as usize) {
            let (a, b) = (y * sc.w, (y + dy as usize) * sc.w);
            moved.cells[b..b + sc.w].copy_from_slice(&sc.cells[a..a + sc.w]);
        }
        sc = moved;
    }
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
            let i = y * cv.w + nx as usize;
            if let Some(cl) = clip
                && y as i32 >= cl
            {
                // under water: the pool shows through; past its rim the bank hides it
                if pool.is_some_and(|pl| !pl.contains(nx, y as i32)) {
                    continue;
                }
                let ripple = y as i32 == cl && (nx + (body.t * 3.0) as i32) % 3 == 0;
                cv.cells[i] = Cell {
                    ch: if ripple { '~' } else { '\u{2591}' },
                    fg: Some(if ripple { RIPPLE } else { WATER }),
                };
                continue;
            }
            cv.cells[i] = c;
            cv.owner[i] = id;
        }
    }
    if p.asleep {
        let (hx, hy) = r.xy_of(head_of(body).at(0.0, 0.2));
        for i in 0..3 {
            let k = (body.t / 1.5 + i as f32 * 0.33) % 1.0;
            cv.put(
                hx + (k * 4.0) as i32 + i * 2,
                hy - 1 - (k * 3.0) as i32 - i,
                ['z', 'Z', 'z'][i as usize],
                ZZZ,
            );
        }
    }
    if let Some(st) = p.bird {
        draw_bird(cv, body, &r, st);
    }
    let _ = hh;
}

/// Rows to drop the soaking body by and the water line, both scaled by `sink`.
fn soak_shift(sc: &Canvas, sink: f32, pool: Option<Pool>, fy: f32, hh: f32) -> (i32, Option<i32>) {
    if sink <= 0.0 {
        return (0, None);
    }
    let Some(pl) = pool else {
        return (0, Some((fy - 0.30 * hh * sink).round() as i32));
    };
    // the head's top pokes just above the far rim; the water covers all but the
    // head and the top of the back
    let Some(top) = (0..sc.h).find(|&y| {
        sc.cells[y * sc.w..(y + 1) * sc.w]
            .iter()
            .any(|c| c.fg.is_some())
    }) else {
        return (0, None);
    };
    let top = top as i32;
    let dy = (((pl.top - 1 - top).max(0)) as f32 * sink).round() as i32;
    let line = top + dy + (0.28 * hh).round().max(3.0) as i32;
    (
        dy,
        Some(line.min((fy - 0.30 * hh * sink).round() as i32 + dy)),
    )
}

fn head_of(body: &Body) -> Head {
    build(body).1
}

/// The little bird: flies in, sits on the head, hops once and flies off.
fn draw_bird(cv: &mut Canvas, body: &Body, r: &Rig, st: f32) {
    let head = head_of(body);
    let (tx, ty) = r.xy_of(head.at(-0.04 * head.len / 0.27, head.ht + 0.03));
    let (tx, ty) = (tx as f32, ty as f32 - 1.0);
    let from = (tx + 34.0, -2.0);
    let to = (tx - 34.0, -3.0);
    let flap = ((body.t * 7.0) as i32) % 2 == 0;
    let (x, y, flying, right) = if st < 1.6 {
        let u = st / 1.6;
        (
            from.0 + (tx - from.0) * u,
            from.1 + (ty - from.1) * u - 3.0 * (std::f32::consts::PI * u).sin(),
            true,
            false,
        )
    } else if st < 4.8 {
        let hop = if (3.0..3.4).contains(&st) {
            (std::f32::consts::PI * (st - 3.0) / 0.4).sin()
        } else {
            0.0
        };
        (tx, ty - hop.round(), false, st >= 3.2)
    } else {
        let u = ((st - 4.8) / 1.5).min(1.0);
        (
            tx + (to.0 - tx) * u,
            ty + (to.1 - ty) * u - 2.0 * (std::f32::consts::PI * u).sin(),
            true,
            false,
        )
    };
    let (xi, yi) = (x.round() as i32, y.round() as i32);
    let eye = g(cv, '\u{b0}', '\'');
    if flying {
        let (l, rr) = if flap { ('\\', '/') } else { ('-', '-') };
        cv.put(xi - 1, yi, l, BIRD);
        cv.put(xi, yi, eye, BIRD);
        cv.put(xi + 1, yi, rr, BIRD);
    } else if right {
        cv.put(xi - 1, yi, '(', BIRD);
        cv.put(xi, yi, eye, BIRD);
        cv.put(xi + 1, yi, '>', BEAK);
    } else {
        cv.put(xi - 1, yi, '<', BEAK);
        cv.put(xi, yi, eye, BIRD);
        cv.put(xi + 1, yi, ')', BIRD);
    }
}

/// Where the capybara's mouth is (cell coordinates), for the melon.
pub fn mouth_pos(body: &Body, w: u16, h: u16) -> (f32, f32) {
    let (r, _) = rig(body, w, h);
    let head = head_of(body);
    let (x, y) = r.xy_of(head.at(head.len * 0.95, -0.06));
    (x as f32, y as f32)
}

/// The top of the head (cell coordinates), where hearts rise from.
pub fn head_top(body: &Body, w: u16, h: u16) -> (f32, f32) {
    let (r, _) = rig(body, w, h);
    let head = head_of(body);
    let (x, y) = r.xy_of(head.at(0.0, head.ht));
    (x as f32, y as f32)
}

// ------------------------------------------------------------ props

/// Watermelon slices in flight and being chewed, crumbs, grass bits while grazing, and
/// grass tufts over the feet.
pub fn draw_props(cv: &mut Canvas, app: &App) {
    if app.kind != Kind::Capybara {
        return;
    }
    let body = app.host_body();
    let p = body.cpose;
    let feet = feet_row(app.w, app.h);
    // grass in front of the feet (not in the pool)
    if p.sink == 0.0 && feet >= 0 && (feet as usize) < cv.h {
        for x in 0..cv.w as i32 {
            let i = feet as usize * cv.w + x as usize;
            if cv.owner[i] != crate::art::NONE {
                let k = hash(x + 5, feet);
                if k.is_multiple_of(3) {
                    cv.put(x, feet, if k.is_multiple_of(2) { '"' } else { ',' }, GRASS);
                }
            }
        }
    }
    let (mx, my) = mouth_pos(&body, app.w, app.h);
    let f = if p.face < 0.0 { -1 } else { 1 };
    // grass bits flicked up while grazing
    if p.head_down > 0.7 && p.jaw > 0.0 {
        for i in 0..2 {
            let k = (app.t * 1.7 + i as f32 * 0.5) % 1.0;
            let x = mx.round() as i32 + f * (1 + i + (k * 2.0) as i32);
            let y = my.round() as i32 - (k * 2.0) as i32;
            cv.put(x, y, if i == 0 { '\'' } else { ',' }, GRASS);
        }
    }
    for (x, y, age) in app.capy_melons() {
        let (xi, yi) = (x.round() as i32, y.round() as i32);
        let chew = age - crate::capybara::CHEW_FROM;
        let full = chew < 0.0;
        let left = if full { 3 } else { 3 - (chew / 0.5) as i32 };
        let fl = g(cv, '\u{2593}', '%');
        match left {
            3.. => {
                cv.put(xi - 2, yi, '\\', RIND);
                cv.put(xi - 1, yi, fl, MELON);
                cv.put(xi, yi, '.', SEED);
                cv.put(xi + 1, yi, fl, MELON);
                cv.put(xi + 2, yi, '/', RIND);
            }
            2 => {
                cv.put(xi - 1, yi, '\\', RIND);
                cv.put(xi, yi, fl, MELON);
                cv.put(xi + 1, yi, '/', RIND);
            }
            1 => {
                cv.put(xi, yi, '\\', RIND);
                cv.put(xi + 1, yi, '/', RIND);
            }
            _ => {}
        }
        if !full {
            // crumbs dropping from the chewing mouth
            for i in 0..3 {
                let k = (chew * 1.6 + i as f32 * 0.33) % 1.0;
                let cx = mx.round() as i32 - f * (i - 1);
                let cy = my.round() as i32 + 1 + (k * 3.0) as i32;
                if cy < feet {
                    cv.put(cx, cy, if i % 2 == 0 { '.' } else { ',' }, MELON);
                }
            }
        }
    }
}

/// The roll-over's hand-drawn poses, used by tests.
pub fn roll_shapes() -> Vec<Shape> {
    ROLL_POSES
        .iter()
        .map(|&r| {
            let p = CapyPose {
                roll: 1.0 + ROLL_POSES.iter().position(|&x| x == r).unwrap() as f32 + 0.5,
                ..Default::default()
            };
            shape(&p).0
        })
        .collect()
}
