//! Capybara and riverbank drawing (step 4 of the wiki's Adding-a-pet.md: `src/<pet>_art.rs`).
//! The capybara is one hand-drawn seated side view (`SPRITE`, a cell template) scaled to
//! the pane by nearest neighbour; every pose is a small edit of it.
use crate::app::{App, Kind};
use crate::art::{Body, Canvas, Cell, Geo, Rgb, lerp};
use crate::capybara::{CapyPose, Extra, ROLL_POSES, RollPose, VARIANTS, Variant};

const GRASS: Rgb = (0x4E, 0xA0, 0x48);
const GRASS_D: Rgb = (0x2E, 0x70, 0x34);
const REED: Rgb = (0x5A, 0x94, 0x3C);
const WATER: Rgb = (0x5C, 0xA4, 0xC4);
const RIPPLE: Rgb = (0xC8, 0xF0, 0xF8);
const STONE: Rgb = (0x9A, 0x96, 0x90);
const STONE_D: Rgb = (0x6E, 0x6A, 0x66);
const STEAM: Rgb = (0xD8, 0xE0, 0xE8);
const MUD: Rgb = (0x6A, 0x48, 0x2C);
const MUD_D: Rgb = (0x4A, 0x32, 0x1E);
const YUZU: Rgb = (0xF2, 0xC0, 0x30);
const YUZU_O: Rgb = (0xF4, 0x9A, 0x30);
const GLINT: Rgb = (0xC8, 0xEC, 0xF4);
const DRIP: Rgb = (0x9C, 0xD8, 0xF0);
/// Seconds the capybara drips after climbing out of the pool.
pub const DRIP_SECS: f32 = 2.4;
const RIND: Rgb = (0x48, 0xA8, 0x48);
const MELON: Rgb = (0xF0, 0x50, 0x58);
const SEED: Rgb = (0x20, 0x18, 0x18);
const SUN: Rgb = (0xF8, 0xD0, 0x50);
const CLOUD: Rgb = (0xC8, 0xD0, 0xE0);
pub const NOSE: Rgb = (0x2C, 0x1C, 0x14);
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
/// On a narrow pane it is capped so the bank right of the smallest pool still holds it.
pub fn capy_h(w: u16, h: u16, scale: f32) -> f32 {
    let fit = (w as f32 - 16.0) * BODY_ROWS / SW as f32;
    crate::dog_art::seat_dims(w, h, scale).1.min(fit * scale)
}

/// Columns the seated capybara reaches (behind, in front) of its centre at height `hh`.
pub fn reach(_w: u16, _h: u16, hh: f32) -> (f32, f32) {
    let half = (SW as f32 * unit(hh.max(4.0))).round() / 2.0 + 1.0;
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
    // narrower where the bank would otherwise be too short for the capybara
    let room = w as i32 - (2.0 * reach(w, h, capy_h(w, h, 1.0)).1).round() as i32 - 5;
    let x1 = ((w as f32 * 0.34).round() as i32)
        .clamp(16, 36)
        .min(w as i32 / 2)
        .min(room)
        .max(12);
    Pool {
        x0: 1,
        x1,
        top: hz + 1,
        bot: feet,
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
    let (back, front) = reach(w, h, capy_h(w, h, scale));
    let lo = pool(w, h).x1 as f32 + 3.0 + back;
    let hi = w as f32 - 2.0 - front;
    (w as f32 * 0.62).max(lo).min(hi).max(back)
}

/// Column the capybara sits at in the hot spring: its head over the middle of the pool.
pub fn soak_x(w: u16, h: u16, scale: f32) -> f32 {
    let hh = capy_h(w, h, scale).max(4.0);
    let s = unit(hh);
    let width = (SW as f32 * s).round();
    pool(w, h).cx() + width / 2.0 - HEAD_LEN as f32 * s / 2.0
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
    // the hot spring: calm water, a ring of rounded stones, steam and floating yuzu
    let pl = pool(w, h);
    let sink = if app.kind == Kind::Capybara {
        app.capy.sink
    } else {
        0.0
    };
    let ring = 1.0 + 1.6 / pl.rx().min(pl.ry() * 2.0);
    for y in pl.top - 1..=pl.bot + 1 {
        for x in pl.x0 - 2..=pl.x1 + 2 {
            if pl.contains(x, y) {
                cv.put(x, y, g(cv, '\u{2588}', ' '), WATER);
            }
        }
    }
    draw_rim(cv, &pl, ring);
    // one bright glint of sky on the water
    let (gx, gy) = (
        (pl.cx() - pl.rx() * 0.45).round() as i32,
        pl.top + ((pl.bot - pl.top) / 3).max(1),
    );
    cv.put(gx, gy, g(cv, '\u{2588}', '*'), GLINT);
    // three slow ripples, each sliding a cell every second or so
    for (i, (fx, fy)) in [(0.30, 0.45), (0.62, 0.30), (0.50, 0.75)]
        .into_iter()
        .enumerate()
    {
        let span = 4;
        let k = ((t * 0.8) as i32 + i as i32 * 3).rem_euclid(span * 2);
        let dx = if k < span { k } else { 2 * span - k } - span / 2;
        let x = pl.x0 + ((pl.x1 - pl.x0) as f32 * fx).round() as i32 + dx;
        let y = pl.top + ((pl.bot - pl.top) as f32 * fy).round() as i32;
        if pl.contains(x, y) {
            cv.put(x, y, '~', RIPPLE);
        }
    }
    // three yuzu bobbing on the water, drifting a cell now and then; while the
    // capybara soaks one of them floats beside its nose
    for (i, (fx, fy)) in yuzu_spots(app).into_iter().enumerate() {
        let drift = ((t * 0.35 + i as f32 * 2.1).sin() * 1.2).round() as i32;
        let x = fx + if i == 0 && sink > 0.5 { 0 } else { drift };
        if pl.contains(x, fy) {
            cv.put(x, fy, 'o', if i == 1 { YUZU_O } else { YUZU });
        }
    }
    // thin steam wisps rising off the water a row at a time and fading 3-4 rows up;
    // their phases are spread so one is always in the air, more while it soaks
    let n = 3 + (3.0 * sink).round() as i32;
    for i in 0..n {
        let x0 = pl.x0
            + 3
            + ((pl.x1 - pl.x0 - 6) as f32 * (i as f32 + 0.5) / n as f32) as i32
            + (hash(i, 5) % 3) as i32
            - 1;
        let step = (t / 0.8) as i32 + i * 2 + i / 3;
        let k = step.rem_euclid(6);
        if k > 3 {
            continue;
        }
        let base = pl.top - 1;
        let fade = |k: i32| lerp(STEAM, (0x40, 0x48, 0x52), k as f32 / 4.0);
        // a little s-curve: ( then ) then ~ then '
        let puff = [(0, '('), (1, ')'), (1, '~'), (2, '\'')];
        for j in 0..=k.min(1) {
            let kk = k - j;
            let (dx, ch) = puff[kk as usize];
            cv.put(x0 + dx, base - kk, ch, fade(kk + j));
        }
    }
    // two reeds standing behind the far rim
    let tall = ((hi as f32) * 0.22).round() as i32;
    for (i, x) in [pl.x0 + 1, pl.x0 + 3].into_iter().enumerate() {
        let base = pl.top - 2;
        let hgt = tall - i as i32;
        let sway = ((t * 0.5 + i as f32).sin() * 1.2).round() as i32;
        for j in 0..hgt {
            let y = base - j;
            let bend = j > hgt / 2 && sway != 0;
            let xx = x + if bend { sway } else { 0 };
            let (ch, c) = if bend {
                (if sway > 0 { '/' } else { '\\' }, REED)
            } else {
                ('|', REED)
            };
            cv.put(xx, y, ch, c);
        }
    }
}

/// Where the three yuzu float: (column, row). The first one sits by the soaking
/// capybara's nose.
pub fn yuzu_spots(app: &App) -> [(i32, i32); 3] {
    let pl = pool(app.w, app.h);
    let at = |fx: f32, fy: f32| {
        (
            pl.x0 + ((pl.x1 - pl.x0) as f32 * fx).round() as i32,
            pl.top + ((pl.bot - pl.top) as f32 * fy).round() as i32,
        )
    };
    let mut s = [at(0.20, 0.60), at(0.45, 0.50), at(0.75, 0.62)];
    if app.kind == Kind::Capybara && app.capy.sink > 0.5 {
        let body = app.host_body();
        let sp = Sprite::new(&body, app.w, app.h);
        let (nx, _) = sp.head_xy(0, 1);
        let line = soak_line(&pl);
        let f = sp.f;
        s[0] = (nx + 2 * f, line);
    }
    s
}

/// The row the soaking capybara's water line sits on (the eyes and nose just above it).
pub fn soak_line(pl: &Pool) -> i32 {
    (pl.cy().round() as i32).max(pl.top + 2)
}

/// A ring of rounded grey stones around the pool: `(__)` along the near and far rims,
/// `(` and `)` up the ends, and one flat rock on the bank side.
fn draw_rim(cv: &mut Canvas, pl: &Pool, ring: f32) {
    for y in pl.top - 2..=pl.bot + 2 {
        let cells: Vec<i32> = (pl.x0 - 3..=pl.x1 + 3)
            .filter(|&x| {
                let d = pl.d(x, y);
                d > 1.0 && d <= ring
            })
            .collect();
        // split the row into runs, each a stone (or a few)
        let mut runs: Vec<(i32, i32)> = vec![];
        for &x in &cells {
            match runs.last_mut() {
                Some((_, e)) if *e == x - 1 => *e = x,
                _ => runs.push((x, x)),
            }
        }
        for (a, b) in runs {
            let left = (a as f32) < pl.cx();
            if b - a < 2 {
                for x in a..=b {
                    let ch = if left { '(' } else { ')' };
                    cv.put(
                        x,
                        y,
                        ch,
                        if hash(x, y).is_multiple_of(2) {
                            STONE
                        } else {
                            STONE_D
                        },
                    );
                }
                continue;
            }
            // stones 3 to 5 cells long
            let mut x = a;
            let mut n = 0;
            while x <= b {
                let len = (3 + (hash(x, y * 3) % 3) as i32).min(b - x + 1);
                let c = if n % 2 == 0 { STONE } else { STONE_D };
                for k in 0..len {
                    let ch = if len == 1 {
                        'o'
                    } else if k == 0 {
                        '('
                    } else if k == len - 1 {
                        ')'
                    } else {
                        '_'
                    };
                    cv.put(x + k, y, ch, c);
                }
                x += len;
                n += 1;
            }
        }
    }
    // the flat rock on the bank side, where the capybara climbs in
    let y = (pl.cy() + pl.ry() * 0.55).round() as i32;
    let x = pl.x1 - 1;
    for dx in 0..6 {
        cv.put(x + dx, y, g(cv, '\u{2584}', '='), STONE);
    }
}

// ------------------------------------------------------------ the sprite

/// The seated capybara as a hand-drawn template, facing left (snout in column 0), one
/// character per half cell at 1x (two template rows per screen row, so its pixels are square
/// and the outline can curve through `▀`/`▄` half blocks): `B` back fur, `d`/`e` the dithered edge between the back
/// and belly tones, `L` belly, `C` the chin strip, `H` the tucked hind leg (haunch), `h` the
/// dithered rim around it, `F` feet. The eye, its highlight, the nostril and the ear are single
/// cells laid on top (`EYE_AT` and friends, in screen rows), so they stay one cell at every
/// size. Screen row 0 is the ear's row. Every pose is a small edit of this drawing.
const SPRITE: [&str; 32] = [
    ".................................................",
    ".................................................",
    ".................................................",
    "BBBBBBBBBBBB.....................................",
    "BBBBBBBBBBBBBB...................................",
    "BBBBBBBBBBBBBBB..................................",
    "BBBBBBBBBBBBBBBB.................BBBBBBB.........",
    "BBBBBBBBBBBBBBBBBBB..........BBBBBBBBBBBBBB......",
    "BBBBBBBBBBBBBBBBBBBBBBB....BBBBBBBBBBBBBBBBB.....",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB...",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB...",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB..",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB.",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB.",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB.",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB.",
    "CCCCCCCCCCCCBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
    "CCCCCCCCCCCCBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
    "...........ddddddddddddddddddddddddddddddddddddd.",
    "...........dddddddddddddddddddddddddhhhddddddddd.",
    "...........eeeeeeeeeeeeeeeeeeeeeehhhhhhhhheeeeee.",
    "............eeeeeeeeeeeeeeeeeeeehhhHHHHHhhheeeee.",
    "............LLLLLLLLLLLLLLLLLLLhhhHHHHHHHhhhLLL..",
    "............LLLLLLLLLLLLLLLLLLLhhHHHHHHHHHhhLLL..",
    "............LLLLLLLLLLLLLLLLLLLhHHHHHHHHHHHhLL...",
    "............LLLLLLLLLLLLLLLLLLLhHHHHHHHHHHHhLL...",
    "............LL..LL......LLLLLLLhhHHHHHHHHHhhL....",
    "............LL..LL.......LLLLLLhhhHHHHHHHhhh.....",
    "............LL..LL.........LLLLLhhhHHHHHhhh......",
    "............LL..LL..........LLLLLhhhhhhhhh.......",
    "............FF..FF........FFFFFFLLLLLLLLL........",
    "............FF..FF........FFFFFFLLLLLLLL.........",
];
/// Template width (cells at 1x) and height (screen rows at 1x; `SHP` template rows).
pub const SW: i32 = 49;
pub const SH: i32 = 16;
const SHP: i32 = 2 * SH;
/// Template rows from the head's top to the feet (the ear sits above them).
const BODY_ROWS: f32 = 14.5;

/// Cells per template column for a capybara whose head-to-feet height is `hh` rows.
fn unit(hh: f32) -> f32 {
    hh / BODY_ROWS
}
/// The head: template columns `0..HEAD_LEN`, screen rows 1 to `JAW`.
pub const HEAD_LEN: i32 = 16;
pub const JAW: i32 = 8;
const EYE_AT: (i32, i32) = (6, 2);
const EAR_AT: (i32, i32) = (11, 0);
const NOSTRIL_AT: (i32, i32) = (0, 1);
const CHEEK_AT: (i32, i32) = (10, 5);
/// Template columns of the back that rise when it breathes in.
const BACK: (i32, i32) = (16, 44);
/// Top of the rump, where the bird perches.
const RUMP_AT: (i32, i32) = (37, 2);
/// The two front legs (template columns) and the row they start on.
const LEG_A: (i32, i32) = (12, 13);
const LEG_B: (i32, i32) = (16, 17);
const LEG_ROW: i32 = 13;

/// Template character at column `u`, half-row `v` (0..SHP).
fn tmpl(u: i32, v: i32) -> u8 {
    if !(0..SW).contains(&u) || !(0..SHP).contains(&v) {
        return b'.';
    }
    SPRITE[v as usize].as_bytes()[u as usize]
}

fn is_head(u: i32, v: i32) -> bool {
    u < HEAD_LEN && v <= JAW
}

/// What the body is doing, from the pose: the roll-over squashes, tilts and flips the
/// seated sprite; everything else draws it upright.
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
    if p.walking || p.head_down > 0.0 {
        (Shape::Stand, 1.0)
    } else {
        (Shape::Sit, 1.0)
    }
}

pub fn variant(i: usize) -> &'static Variant {
    &VARIANTS[i.min(VARIANTS.len() - 1)]
}

/// The sprite placed on screen for one body: where its snout and ground row are, its
/// scale, and the pose's edits (head shift, stepping legs, open mouth, roll transform).
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    /// +1 snout on the right, -1 snout on the left.
    pub f: i32,
    /// Column of the snout's front edge (template column 0).
    sx: i32,
    /// The ground row (template row `SH - 1`).
    pub gy: i32,
    /// Cells per template cell.
    s: f32,
    /// Roll-over: vertical squash, tilt (template columns per row of height), legs up.
    ky: f32,
    shear: f32,
    flip: bool,
    /// Head shift in template cells: forward (toward the snout) and down.
    hf: i32,
    hd: i32,
    /// Front legs stepping (template columns, opposite for the two legs).
    step: i32,
    /// Mouth open: the chin strip drops a row.
    open: bool,
}

impl Sprite {
    pub fn new(body: &Body, w: u16, h: u16) -> Sprite {
        let v = variant(body.breed);
        let p = &body.cpose;
        let hh = capy_h(w, h, body.scale * v.size).max(4.0);
        let s = unit(hh);
        let f = if p.face < 0.0 { -1 } else { 1 };
        let width = (SW as f32 * s).round() as i32;
        let cx = (body.cx as f32 + body.dx).round() as i32;
        let sx = cx + f * (width / 2);
        let (sh, side) = shape(p);
        let (ky, shear, flip) = match sh {
            Shape::Loaf => (0.8, 0.0, false),
            Shape::Side => (0.62, 0.45 * side, false),
            Shape::Back => (0.7, 0.0, true),
            _ => (1.0, 0.0, false),
        };
        let upright = matches!(sh, Shape::Sit | Shape::Stand);
        let (mut hf, mut hd) = (0, 0);
        if upright {
            let look = p.look * f as f32;
            if p.head_down > 0.5 {
                hd = 1;
            } else if p.chin > 0.5 {
                // chin up, toward the scratching hand (forward for a `p` press)
                hd = -1;
                let hx = sx as f32 - f as f32 * HEAD_LEN as f32 * s / 2.0;
                hf = if body.touch > 0.05 && (body.touch_at.0 - hx) * (f as f32) < 0.0 {
                    -1
                } else {
                    1
                };
            } else if look > 0.5 {
                hf = 1;
            } else if look < -0.5 {
                hf = -1;
            }
        }
        let step = match (p.walking, p.step.sin() >= 0.0) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => -1,
        };
        Sprite {
            f,
            sx,
            gy: feet_row(w, h) + body.dy.round() as i32,
            s,
            ky,
            shear,
            flip,
            hf,
            hd,
            step,
            open: upright && (p.jaw > 0.5 || p.yawn > 0.3),
        }
    }

    /// The template character at (u, half-row v) after the pose edits.
    fn cell(&self, u: i32, v: i32) -> u8 {
        let moved = self.hf != 0 || self.hd != 0;
        let (hu, hv) = (u + self.hf, v - 2 * self.hd);
        if (0..HEAD_LEN).contains(&hu) {
            if moved && hv / 2 <= JAW && tmpl(hu, hv) != b'.' {
                return tmpl(hu, hv);
            }
            // chewing or yawning: the chin strip drops, opening the mouth
            if self.open && hv.div_euclid(2) == JAW + 1 && (1..=8).contains(&hu) {
                return b'C';
            }
        }
        if v / 2 >= LEG_ROW && self.step != 0 {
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
        // a moved head leaves its old place empty, except where it joins the shoulder
        if moved && is_head(u, v / 2) && (u < 10 || v < 8 || tmpl(u, v) == b'C') {
            return b'.';
        }
        // a moved head pulls the top of the shoulder down with it, so no lone column of the
        // old outline sticks up beside it
        if moved && (HEAD_LEN - 6..HEAD_LEN + 10).contains(&u) {
            let below = |d: i32| tmpl(u, v - d) == b'.';
            if (u <= HEAD_LEN + 8 && v < 9) || v < 8 || (self.hd > 0 && below(2 * self.hd)) {
                return b'.';
            }
        }
        tmpl(u, v)
    }

    /// Template column and half-row under the top (`lower` false) or bottom half of screen
    /// cell (x, y).
    fn uv(&self, x: i32, y: i32, lower: bool) -> (i32, i32) {
        let hy = (self.gy - y) as f32 + if lower { 0.25 } else { 0.75 };
        let mut hv = (hy / (self.s * self.ky * 0.5)).floor() as i32;
        if self.flip {
            hv = SHP - 1 - hv;
        }
        let d = ((self.sx - x) * self.f) as f32;
        let u = ((d + 0.5) / self.s - self.shear * hv as f32 * 0.5).floor() as i32;
        (u, SHP - 1 - hv)
    }

    /// The pose-edited template character under each half of screen cell (x, y).
    fn halves(&self, x: i32, y: i32) -> ((i32, i32, u8), (i32, i32, u8)) {
        let (ut, vt) = self.uv(x, y, false);
        let (ub, vb) = self.uv(x, y, true);
        ((ut, vt, self.cell(ut, vt)), (ub, vb, self.cell(ub, vb)))
    }

    /// Screen cell of template cell (u, v).
    pub fn xy(&self, u: i32, v: i32) -> (i32, i32) {
        let hv = SH - 1 - v;
        let hvv = if self.flip { SH - 1 - hv } else { hv };
        let hy = ((hvv as f32 + 0.5) * self.s * self.ky - 0.5).round() as i32;
        let d = ((u as f32 + 0.5 + self.shear * hv as f32) * self.s - 0.5).round() as i32;
        (self.sx - self.f * d, self.gy - hy)
    }

    /// Screen cell of head cell (u, v), following the head's shift.
    pub fn head_xy(&self, u: i32, v: i32) -> (i32, i32) {
        self.xy(u - self.hf, v + self.hd)
    }

    /// Columns and rows the sprite can cover (inclusive).
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let (a, _) = self.xy(-4, 0);
        let (b, _) = self.xy(SW + 4, 0);
        let lean = (self.shear.abs() * SH as f32 * self.s).ceil() as i32;
        let top = self.gy - ((SH + 3) as f32 * self.s).ceil() as i32;
        (a.min(b) - lean, a.max(b) + lean, top, self.gy + 1)
    }

    fn upright(&self) -> bool {
        !self.flip && self.ky == 1.0
    }
}

pub fn is_block(c: char) -> bool {
    matches!(
        c,
        '\u{2588}' | '\u{2593}' | '\u{2592}' | '\u{2591}' | '\u{2580}' | '\u{2584}'
    )
}

/// The ear flicks one column for a moment every 10-20 s. The gaps come from a hash of the
/// flick count, so neither rng stream is drawn from.
fn ear_flick(t: f32) -> bool {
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

/// The back is raised (inhaling) for 0.8 s of every 3.2 s.
fn breath(t: f32) -> bool {
    t.rem_euclid(3.2) < 0.8
}

fn ch_at(sc: &Canvas, x: i32, y: i32) -> char {
    if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
        return ' ';
    }
    sc.cells[y as usize * sc.w + x as usize].ch
}

/// The topmost painted cell in column `x` between rows `from` and `to`.
fn top_in(sc: &Canvas, x: i32, from: i32, to: i32) -> Option<i32> {
    if x < 0 || x >= sc.w as i32 {
        return None;
    }
    (from.max(0)..=to.min(sc.h as i32 - 1))
        .find(|&y| sc.cells[y as usize * sc.w + x as usize].fg.is_some())
}

/// A one-cell face feature at (x, y): drawn as `full` normally, or as the half block the
/// outline already has there, so it never sticks out past the curve.
fn put_feature(sc: &mut Canvas, x: i32, y: i32, full: char, col: Rgb) {
    if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
        return;
    }
    let cur = sc.cells[y as usize * sc.w + x as usize].ch;
    let ch = if full == '\u{2588}' && matches!(cur, '\u{2584}' | '\u{2580}') {
        cur
    } else {
        full
    };
    sc.put(x, y, ch, col);
}

/// Paint the sprite for `body` on scratch canvas `sc`.
fn draw_sprite(sc: &mut Canvas, body: &Body, w: u16, h: u16, coat0: Rgb) {
    let v = variant(body.breed);
    let p = &body.cpose;
    let sp = Sprite::new(body, w, h);
    // napping: the whole capybara dims a little
    let dim = 0.3 * p.flop;
    let night = (0x10, 0x10, 0x18);
    let back_c = lerp(coat0, night, dim);
    let belly_c = lerp(lerp(coat0, v.light, 0.5), night, dim);
    let haunch_c = lerp(belly_c, (0xFF, 0xF0, 0xD8), 0.14);
    let foot_c = lerp(lerp(v.dark, NOSE, 0.4), night, dim);
    let dark_c = shade(lerp(back_c, v.dark, 0.7), -0.4);
    let speck = v.speck.map(|sp| {
        if sc.ascii || is_block(sp) {
            sp
        } else {
            '\u{2592}'
        }
    });
    let fill = v.fill;
    let dith = '\u{2593}';
    let (x0, x1, y0, y1) = sp.bounds();
    for y in y0.max(0)..=y1.min(sc.h as i32 - 1) {
        for x in x0.max(0)..=x1.min(sc.w as i32 - 1) {
            let ((ut, vt, ct), (ub, vb, cb)) = sp.halves(x, y);
            if ct == b'.' && cb == b'.' {
                continue;
            }
            // a half-filled cell is a `▀`/`▄` half block on the curve of the outline
            let half = match (ct == b'.', cb == b'.') {
                (true, _) => Some(g(sc, '\u{2584}', fill)),
                (_, true) => Some(g(sc, '\u{2580}', fill)),
                _ => None,
            };
            let (u, vv, c) = if ct == b'.' {
                (ub, vb, cb)
            } else {
                (ut, vt, ct)
            };
            let inner = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .all(|&(a, b)| sp.cell(u + a, vv + 2 * b) != b'.');
            let fur = |col: Rgb| match speck {
                Some(s) if inner && hash(x, y).is_multiple_of(7) => (s, shade(col, -0.15)),
                _ => (fill, col),
            };
            // the dithered edge between the tones: scattered, not a checkerboard
            let k = hash(x * 5 + 11, y * 3 + 7) % 3;
            let (ch, col) = match c {
                b'B' => fur(back_c),
                b'd' if k == 0 => (fill, belly_c),
                b'd' if k == 1 => (fill, back_c),
                b'd' => (dith, back_c),
                b'e' if k == 0 => (dith, back_c),
                b'e' => (fill, belly_c),
                b'L' => fur(belly_c),
                b'C' => (fill, belly_c),
                b'H' => (fill, haunch_c),
                b'h' => (dith, belly_c),
                _ => ('\u{2588}', foot_c),
            };
            sc.put(x, y, half.unwrap_or(ch), col);
        }
    }
    // breathing in: the back's top edge rises half a cell
    if sp.upright() && breath(body.t) {
        let (a, _) = sp.xy(BACK.0, 0);
        let (b, _) = sp.xy(BACK.1, 0);
        for x in a.min(b)..=a.max(b) {
            if x < 0 || x >= sc.w as i32 {
                continue;
            }
            let top = (y0.max(0)..=y1.min(sc.h as i32 - 1))
                .find(|&y| sc.cells[y as usize * sc.w + x as usize].fg.is_some());
            if let Some(t) = top {
                let i = t as usize * sc.w + x as usize;
                if sc.cells[i].ch == '\u{2584}' {
                    sc.cells[i].ch = '\u{2588}';
                } else {
                    sc.put(x, t - 1, g(sc, '\u{2584}', '.'), back_c);
                }
            }
        }
    }
    // grazing: a green sprig at the lowered snout
    if p.head_down > 0.5 && sp.upright() {
        let (x, y) = sp.head_xy(-1, JAW);
        sc.put(x, y, g(sc, '\u{2584}', ','), GRASS);
    }
    // nostril (it twitches after a boop), on the top front corner of the snout
    let wig = p.nose > 0.0 && ((body.t * 18.0) as i32) % 2 == 0;
    let (nx, ny) = sp.head_xy(NOSTRIL_AT.0, NOSTRIL_AT.1);
    let ny = if sp.flip {
        ny
    } else {
        top_in(sc, nx, y0, ny).unwrap_or(ny)
    };
    let nch = if wig ^ sp.flip {
        g(sc, '\u{2580}', '\'')
    } else {
        g(sc, '\u{2584}', '.')
    };
    sc.put(nx, ny, nch, NOSE);
    // the ear on the row above the head's back corner, flicking now and then
    let shift = if p.ear.abs() > 0.3 {
        p.ear.signum() as i32
    } else {
        ear_flick(body.t) as i32
    };
    // it stands on the head's outline: a dark cell over the outline's top half block, or a
    // dark half block on top of a full cell, touching the fur either way
    let (ex, ey) = sp.head_xy(EAR_AT.0 + shift, EAR_AT.1);
    let (ey, ech) = if sp.flip {
        (ey, g(sc, '\u{2584}', 'v'))
    } else {
        let (ax, hy) = sp.head_xy(EAR_AT.0, 2);
        match top_in(sc, ax, y0, hy) {
            Some(t) if ch_at(sc, ax, t) == '\u{2584}' => (t, g(sc, '\u{2588}', '^')),
            Some(t) => (t - 1, g(sc, '\u{2584}', '^')),
            None => (ey, g(sc, '\u{2584}', '^')),
        }
    };
    sc.put(ex, ey, ech, dark_c);
    // the eye: one dark cell on the head's top row with a light glint behind it; shut
    // (fur) for a blink, a nap, a scratch, a yawn and in the hot water
    let closed = body.closed
        || v.sleepy
        || body.blink
        || p.asleep
        || p.bliss
        || p.yawn > 0.3
        || p.sink > 0.5;
    // on the head's top full row, under the outline's half block
    let (ex, ey) = sp.head_xy(EYE_AT.0, EYE_AT.1);
    let ey = if sp.flip {
        ey
    } else {
        top_in(sc, ex, y0, ey).map_or(ey, |t| t + (ch_at(sc, ex, t) == '\u{2584}') as i32)
    };
    if !closed {
        put_feature(sc, ex, ey, g(sc, '\u{2588}', '*'), EYE);
        let (gx, _) = sp.head_xy(EYE_AT.0 + 1, EYE_AT.1);
        let gy = ey;
        let glint = lerp(belly_c, (0xFF, 0xFF, 0xFF), 0.45);
        put_feature(sc, gx, gy, g(sc, '\u{2588}', fill), glint);
    } else {
        // shut: a dark lid line, so the eye never leaves the face
        let lid = lerp(back_c, EYE, 0.55);
        put_feature(sc, ex, ey, g(sc, '\u{2588}', fill), lid);
    }
    if body.blush > 0.2 {
        let (bx, by) = sp.head_xy(CHEEK_AT.0, CHEEK_AT.1);
        sc.put(bx, by, '\u{2588}', FLUSH);
    }
    draw_sprite_extra(sc, body, &sp, (ex, ey));
}

/// Hats, bows, glasses and the rest on the head.
fn draw_sprite_extra(sc: &mut Canvas, body: &Body, sp: &Sprite, eye: (i32, i32)) {
    let v = variant(body.breed);
    let big = sp.s >= 1.3;
    let up = |sc: &Canvas, a: char| if sp.flip { a } else { g(sc, '\u{2584}', a) };
    let at = |u: i32, v: i32| sp.head_xy(u, v);
    match v.extra {
        Extra::None => {}
        Extra::Glasses => {
            // a bright frame in front of the eye and the arm back to the ear
            let frame = (0xF4, 0xEC, 0xD8);
            let ch = g(sc, '\u{2580}', '=');
            let (fx, _) = at(EYE_AT.0 - 1, EYE_AT.1);
            sc.put(fx, eye.1, ch, frame);
            for u in EYE_AT.0 + 2..EAR_AT.0 {
                let (x, y) = at(u, EYE_AT.1);
                sc.put(x, y, ch, lerp(frame, (0x80, 0x70, 0x60), 0.4));
            }
        }
        Extra::Yuzu => {
            let (x, y) = at(5, 0);
            let n = if big { 1 } else { 0 };
            for dx in -n..=n {
                sc.put(x + dx, y, g(sc, '\u{2588}', '@'), YUZU);
            }
            sc.put(x, y - 1, up(sc, '\''), RIND);
        }
        Extra::Hat => {
            let straw = (0xE8, 0xC8, 0x70);
            for u in 1..=11 {
                let (x, y) = at(u, 0);
                sc.put(x, y, up(sc, '='), straw);
            }
            for u in 4..=8 {
                let (x, y) = at(u, 0);
                sc.put(x, y - 1, up(sc, '-'), (0xD0, 0x40, 0x40));
                if big {
                    sc.put(x, y - 2, g(sc, '\u{2588}', '#'), straw);
                }
            }
        }
        Extra::Bow => {
            let pink = (0xF0, 0x70, 0xA8);
            let (x, y) = at(9, 0);
            let (x2, _) = at(10, 0);
            let (x3, _) = at(8, 0);
            sc.put(x3, y, g(sc, '\u{2588}', '>'), pink);
            sc.put(x, y, up(sc, 'o'), shade(pink, -0.3));
            sc.put(x2, y, g(sc, '\u{2588}', '<'), pink);
        }
        Extra::Crown => {
            for u in 1..=10 {
                let (x, y) = at(u, 0);
                let (ch, c) = match u % 4 {
                    0 => ('*', (0xF0, 0x70, 0xA8)),
                    2 => ('@', (0xF8, 0xE0, 0x70)),
                    _ => (',', RIND),
                };
                sc.put(x, y, up(sc, ch), c);
            }
        }
        Extra::Scarf => {
            // a striped band where the head meets the shoulder
            for vv in 4..=JAW {
                for u in [HEAD_LEN - 1, HEAD_LEN] {
                    let (x, y) = sp.xy(u, vv);
                    let (ch, c, a) = if (vv + u).rem_euclid(2) == 0 {
                        ('\u{2588}', (0xD0, 0x40, 0x40), '#')
                    } else {
                        ('\u{2593}', (0xF4, 0xE8, 0xD8), '%')
                    };
                    sc.put(x, y, g(sc, ch, a), c);
                }
            }
        }
    }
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

/// Paint the capybara's body on `sc` (a scratch canvas the size of the pane).
pub fn draw_capy(sc: &mut Canvas, body: &Body, w: u16, h: u16) {
    let v = variant(body.breed);
    let from = variant(body.breed_from);
    let coat = lerp(from.coat, v.coat, body.bfade);
    let coat = lerp(coat, (255, 255, 255), 0.3 * body.bright);
    let coat = lerp(coat, (0x30, 0x30, 0x38), 0.8 * body.dark);
    draw_sprite(sc, body, w, h, coat);
    mud_flecks(sc, body.mud);
    ruffle_puffs(sc, body, coat);
}

/// Fur puffs where the scroll wheel ruffles it.
fn ruffle_puffs(sc: &mut Canvas, body: &Body, coat: Rgb) {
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

/// Paint the capybara onto `cv` with owner `id`: through a scratch canvas, leaning toward a
/// scratching hand (sheared about the feet row) and, while it soaks, sunk into the water up
/// to its back.
pub fn draw_capy_into(cv: &mut Canvas, body: &Body, id: u8, w: u16, h: u16, pool: Option<Pool>) {
    let mut sc = Canvas::new(w, h, cv.ascii);
    draw_capy(&mut sc, body, w, h);
    let sp = Sprite::new(body, w, h);
    let hh = capy_h(w, h, body.scale * variant(body.breed).size).max(4.0);
    let p = &body.cpose;
    let feet = sp.gy as f32;
    // the water line: everything below it is under water. In its own pool the
    // capybara also drops into the water so only the back and head stay above it.
    // only while its head is over the water: on the bank it walks in or out whole
    let hx = sp.head_xy(HEAD_LEN / 2, 2).0;
    let sink = if pool.is_some_and(|pl| hx < pl.x0 || hx > pl.x1) {
        0.0
    } else {
        p.sink
    };
    let (dy, clip) = soak_shift(&sc, sink, pool, feet + 1.0, hh);
    if dy > 0 {
        let mut moved = Canvas::new(w, h, cv.ascii);
        for y in 0..sc.h.saturating_sub(dy as usize) {
            let (a, b) = (y * sc.w, (y + dy as usize) * sc.w);
            moved.cells[b..b + sc.w].copy_from_slice(&sc.cells[a..a + sc.w]);
        }
        sc = moved;
    }
    let in_pool = sink > 0.3;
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
            // sitting in the pool: the bank and the near rim hide what is past the water
            // sunk into it: what hangs past the pool's ends is hidden by the bank
            if let Some(pl) = pool
                && ((in_pool && y as i32 >= pl.top && !pl.contains(nx, y as i32))
                    || (dy > 0 && (nx < pl.x0 - 1 || nx > pl.x1 + 1)))
            {
                continue;
            }
            if let Some(cl) = clip
                && y as i32 >= cl
            {
                // under water: the pool shows through; past its rim the bank hides it
                if pool.is_some_and(|pl| !pl.contains(nx, y as i32)) {
                    continue;
                }
                cv.cells[i] = Cell {
                    ch: g(cv, '\u{2588}', ' '),
                    fg: Some(WATER),
                };
                continue;
            }
            cv.cells[i] = c;
            cv.owner[i] = id;
        }
    }
    if p.asleep {
        // drifting up and out past the snout, clear of the body, kept on screen
        let (hx, hy) = sp.head_xy(0, 1);
        let hy = hy + dy;
        for i in 0..3 {
            let k = (body.t / 1.5 + i as f32 * 0.33) % 1.0;
            cv.put(
                hx + sp.f * (2 + (k * 3.0) as i32 + i * 2),
                (hy - (k * 2.0) as i32 - i).max(0),
                ['z', 'Z', 'z'][i as usize],
                ZZZ,
            );
        }
    }
    if let Some(st) = p.bird {
        // it lands on the top of the rump
        let (bx, by) = sp.xy(RUMP_AT.0, RUMP_AT.1);
        let top = (0..cv.h as i32)
            .find(|&y| {
                bx >= 0 && (bx as usize) < cv.w && cv.owner[y as usize * cv.w + bx as usize] == id
            })
            .unwrap_or(by);
        draw_bird(cv, body, (bx, top), st);
    }
    // fresh out of the water: a few drops fall off the chin and belly
    if p.drip > 0.0 && p.sink == 0.0 {
        let xs = [sp.head_xy(4, JAW).0, sp.xy(24, 0).0, sp.xy(40, 0).0];
        let k = ((DRIP_SECS - p.drip) * 5.0) as i32;
        for (i, x) in xs.into_iter().enumerate() {
            if x < 0 || x as usize >= cv.w {
                continue;
            }
            let col = |y: usize| y * cv.w + x as usize;
            // the lowest cell of the capybara in this column
            let Some(bot) = (0..cv.h).rev().find(|&y| cv.owner[col(y)] == id) else {
                continue;
            };
            let yy = bot as i32 + 1 + (k + i as i32).rem_euclid(3);
            if (yy as usize) < cv.h {
                cv.put(x, yy, '.', DRIP);
            }
        }
    }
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

/// The little bird: flies in, sits on the head, hops once and flies off.
fn draw_bird(cv: &mut Canvas, body: &Body, at: (i32, i32), st: f32) {
    let (tx, ty) = at;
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

/// Where the capybara's mouth is (cell coordinates), for the melon: just in front of the
/// jaw, so the slice sits at the snout.
pub fn mouth_pos(body: &Body, w: u16, h: u16) -> (f32, f32) {
    let sp = Sprite::new(body, w, h);
    let (x, y) = sp.head_xy(-3, JAW);
    (x as f32, y as f32)
}

/// The top of the head (cell coordinates), where hearts rise from.
pub fn head_top(body: &Body, w: u16, h: u16) -> (f32, f32) {
    let sp = Sprite::new(body, w, h);
    let (x, y) = sp.head_xy(HEAD_LEN / 2, 0);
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
