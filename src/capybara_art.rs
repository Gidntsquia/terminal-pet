//! Capybara and riverbank drawing (step 4 of the wiki's Adding-a-pet.md: `src/<pet>_art.rs`).
//! The capybara is a seated side view traced from a photo (`SEATED`, a pixel template made
//! by `scripts/trace_capy.py`) drawn with sextants at 2 x 3 pixels per cell.
use crate::app::{App, Kind};
use crate::art::{Body, Canvas, Cell, Geo, Rgb, lerp};
use crate::capybara::{CapyPose, Extra, ROLL_POSES, RollPose, Sil, VARIANTS, Variant};

const GRASS: Rgb = (0x4E, 0xA0, 0x48);
const GRASS_D: Rgb = (0x2E, 0x70, 0x34);
const REED: Rgb = (0x5A, 0x94, 0x3C);
const WATER: Rgb = (0x5C, 0xA4, 0xC4);
/// A submerged body: a deeper blue than the water, with a little of its own colour.
const SUNK: Rgb = (0x3E, 0x80, 0xA6);
const UNDER: f32 = 0.12;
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
pub const EYE: Rgb = (0x1A, 0x10, 0x0A);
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
    // the pool takes 45% of the pane: the seated capybara has to fit on the bank beside it
    // (the standing one, wider, may then stand with its snout over the pool's rim)
    let bank = w as f32 - (w as f32 * 0.45).ceil();
    let fit = (bank - 2.0) * TH as f32 / (2.0 * TW as f32);
    crate::dog_art::seat_dims(w, h, scale).1.min(fit * scale)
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
    let hi = w as f32 - 2.0 - front;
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
/// pane whose bank is shorter than the standing body plus 8 columns (60x20, 120x40, and a
/// couple of columns at 96x22) it wades in that far with its forefeet.
pub fn walk_overhang(w: u16, h: u16, scale: f32) -> i32 {
    let half = sil_half(Sil::Stand, capy_h(w, h, scale));
    let room = (w as f32 - 1.0 - half) - (pool(w, h).x1 as f32 + 1.0 + half);
    // 8 columns to walk (2 s between turns); never more than a quarter of the body over
    (8.0 - room).clamp(0.0, half / 2.0).ceil() as i32
}

/// Template pixels the standing or walking capybara reaches out on its longer side of
/// the rest frame's middle (the sprite sits on that middle; a walk frame may reach further
/// out on one side, the hind leg swung back).
fn stand_side() -> f32 {
    let (ra, rb) = sil_span(Sil::Stand);
    let (mut a, mut b) = (ra, rb);
    for k in 0..8 {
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
        for k in 0..8 {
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
        (pl.vcx() - (pl.x1 - pl.vx0()) as f32 * 0.22).round() as i32,
        pl.top + ((pl.bot - pl.top) / 3).max(1),
    );
    // (not while it soaks: beside the head it reads as part of it)
    if sink < 0.5 {
        cv.put(gx, gy, g(cv, '\u{2588}', '*'), GLINT);
    }
    // three slow ripples, each sliding a cell every second or so
    for (i, (fx, fy)) in [(0.30, 0.45), (0.62, 0.30), (0.50, 0.75)]
        .into_iter()
        .enumerate()
    {
        let span = 4;
        let k = ((t * 0.8) as i32 + i as i32 * 3).rem_euclid(span * 2);
        let dx = if k < span { k } else { 2 * span - k } - span / 2;
        let x = pl.vx0() + ((pl.x1 - pl.vx0()) as f32 * fx).round() as i32 + dx;
        let y = pl.top + ((pl.bot - pl.top) as f32 * fy).round() as i32;
        if pl.contains(x, y) {
            cv.put(x, y, '~', RIPPLE);
            wet(cv, x, y);
        }
    }
    // three yuzu bobbing on the water, drifting a cell now and then; while the
    // capybara soaks one of them floats beside its nose
    for (i, (fx, fy)) in yuzu_spots(app).into_iter().enumerate() {
        let drift = ((t * 0.35 + i as f32 * 2.1).sin() * 1.2).round() as i32;
        let x = fx + if i == 0 && sink > 0.5 { 0 } else { drift };
        if pl.contains(x, fy) {
            cv.put(x, fy, 'o', if i == 1 { YUZU_O } else { YUZU });
            wet(cv, x, fy);
        }
    }
    // thin steam wisps rising off the water a row at a time and fading 3-4 rows up;
    // their phases are spread so one is always in the air, more while it soaks
    let n = 3 + (3.0 * sink).round() as i32;
    for i in 0..n {
        let x0 = pl.vx0()
            + 3
            + ((pl.x1 - pl.vx0() - 6) as f32 * (i as f32 + 0.5) / n as f32) as i32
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
    for (i, x) in [pl.vx0() + 1, pl.vx0() + 3].into_iter().enumerate() {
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
            pl.vx0() + ((pl.x1 - pl.vx0()) as f32 * fx).round() as i32,
            pl.top + ((pl.bot - pl.top) as f32 * fy).round() as i32,
        )
    };
    let mut s = [at(0.20, 0.60), at(0.45, 0.50), at(0.75, 0.62)];
    if app.kind == Kind::Capybara && app.capy.sink >= 1.0 {
        let body = app.host_body();
        let sp = Sprite::new(&body, app.w, app.h);
        let (nx, _) = sp.head_xy(0, 1);
        let line = soak_line(&pl);
        let f = sp.f;
        s[0] = (nx + 2 * f, line);
    }
    s
}

/// Rows the wading capybara goes down by over the deep part of the pool: until only the
/// standing back's top, as tall as the soaking ridge, is above the water line.
pub fn wade_depth(pl: &Pool, s: f32, feet: i32) -> i32 {
    let deep = soak_line(pl) - 1 + ((STAND_GROUND - SOAK_WATER) as f32 * s / 2.0).round() as i32;
    (deep - feet).max(0)
}

/// A glyph floating on the pool has the water behind it, not the night.
fn wet(cv: &mut Canvas, x: i32, y: i32) {
    if !cv.ascii && x >= 0 && y >= 0 && (x as usize) < cv.w && (y as usize) < cv.h {
        cv.cells[y as usize * cv.w + x as usize].bg = Some(WATER);
    }
}

/// The row the soaking capybara's water line sits on (the eyes and nose just above it).
pub fn soak_line(pl: &Pool) -> i32 {
    (pl.cy().round() as i32).max(pl.top + 4).min(pl.bot)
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

// SOURCES (one photo per template, traced by `python3 -I scripts/trace_capy.py <name> PHOTO`):
// SEATED: https://commons.wikimedia.org/wiki/File:Capybara_Sitting_Sideways_(18114724916).jpg
//         (Eric Kilby, CC BY-SA 2.0)
// STAND:  https://commons.wikimedia.org/wiki/File:028_Capybara_and_Pink_Ip%C3%AA_trees_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg
//         (Giles Laurent, CC BY-SA 4.0)
// LIE:    https://commons.wikimedia.org/wiki/File:Capybara_Resting_(21995770022).jpg
//         (Eric Kilby, CC BY-SA 2.0)
// SOAK:   https://commons.wikimedia.org/wiki/File:055_Capybara_swimming_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg
//         (Giles Laurent, CC BY-SA 4.0)
// BACK:   the STAND photo's torso turned belly up and relit (`trace_capy.py back`); no
//         photo of a capybara on its back allows derivatives (pose reference only:
//         https://www.flickr.com/photos/8070463@N03/7555141102, CC BY-ND 2.0)

/// The seated capybara traced from a photo, facing left (snout in column 0): square
/// "pixels", `TH` of them from the ear tip to the feet, each one fur tone band `0`-`9` (dark
/// to light) or `.` for none. The renderer samples it at 2 x 3 pixels per terminal cell and
/// draws each cell as a Unicode sextant (or a half block / ASCII fallback) in one of the
/// look's five fur tones, dithering between them.
const SEATED: [&str; 93] = [
    ".................................77777.............................................................",
    "................................7777777............................................................",
    "................................77777777...........................................................",
    "................................77777777...........................................................",
    "................................77777777...........................................................",
    ".........................222234777777777...........................................................",
    "....................22222222334555665777...........................................................",
    "...................222222222334455555433...........................................................",
    "...............222222222222233444554433221.........................................................",
    "...........43333332222222222334444443322111........................................................",
    ".......766554444433222222223334444433222111........................................................",
    ".....887766655554433222222233334444332211111.......................................................",
    "...888888877665555432222223333334443322111111......................................................",
    "..88889888887766655433223333333333333222111111.....................................................",
    ".7788899999888776654433333333333333332221111111....................................................",
    "66677899999988777655544444433333333333222111111....................................................",
    "555667889998877776666555544332223333332222111111...................................................",
    "5555667888887776666666665443222233333332222111111..................................................",
    "44555677888776666667666554332222233333322222111111.................................................",
    "445556677777666666666665543322222333333222222211112................................................",
    "5555566777766666667666655433222223333332222222222222...............................................",
    "55556667776666667777666554332222333333332222222222222..............................................",
    ".66667777776666777776665543332233334443332222222222222.............................................",
    ".7777777777777777777666554433333334444433322222222222222...........................................",
    ".88887777777677777766665554433334445544433322222222222222..........................................",
    ".8888877766666666666666655544444445555544332222222222222222........................................",
    "..88877766665555555566666655444455555555443322222222222222222222...................................",
    "...87766655554444445556666555555555665555443322222222233333333333333...............................",
    "........555443333334556666655555556666555444333222233333333333333333344............................",
    ".........44332222233456666655555566666655544433333333333333333333334444444.........................",
    ".............2222223456666665555666666655554444444444444444444444444444444444......................",
    "..............22222345667666655666666666655555555555555555554444444444444444444....................",
    "................22234567766666666666666666655555555555555555555555554444444444444..................",
    ".................23456677666666667666666666666666666666665555555555555544444444444.................",
    "..................34567777666677777766777777777777776666666666665555555555544444444................",
    "..................456777777777777777777777778888888777766666666666655555555555444444...............",
    "..................6677787777777777767777888888888888777777666666666665555555555544444..............",
    "..................67788887778887776667788888888888888877777777776666665555555555444443.............",
    "...................788888888888776667778888899999988888877777777766666555555555554444333...........",
    "..................7888888888887776667788889999999998888888888877777666655555555554444333...........",
    "..................77888888888877666677888999999999998888888888887777666555555555544443333..........",
    "..................778888888888777677778889999999999998888888888888776665555555555444433332.........",
    "..................7778888888887777777888899999999999999988888888887776655555444444444333222........",
    "...................7777888888887777778888899899999999999999998888887766555554444444433332222.......",
    "...................77777788888888877788888888899999999999999999888877665555544444443333222222......",
    "...................67777778888888887778888888889999999999999999988887665555544444333332222221......",
    "....................66777778888888777788888888899999999999999999888876655555444433333322222111.....",
    "....................66677778888888777777778888899999999999999999888776665555444433333222222111.....",
    "....................666677788888877777777778888999999999999999998887766655554443333332222211111....",
    "....................6666777788888777677777778889999999999999999988877766655544433333322222111111...",
    ".....................666677777877766667777778889999999999999999988877766655544433333322221111111...",
    ".....................6666777777776666666777788899999999999999998888877766655444443333222211111111..",
    "......................666676666666666666677788899999999999999988888887776655544444333222211111111..",
    "......................6666666666555556666677888999999999999998888888887766555544443332221111111111.",
    ".......................766666555555555666677888999999999999888888888887766655554443322221111111100.",
    "........................666555544444555566677888999999899888888888988887766655554433222111111000000",
    "........................66655444434444555667788899999888888888888998888776666555443322211111000000.",
    ".........................6555443333334455566788889999999888888889998888777666555433222111110000000.",
    ".........................65544333333334455667788899999999988889998888877776665554332221111100000000",
    "..........................5544333223334455566788999999999999999998888877776665544322211111000000000",
    "..........................5544333223333445566788999999999999999998888777776665543322211111000000000",
    "...........................544333323333444556789999999999999999998888777776655433222111110000000000",
    "...........................544333333333444556789999999999999999998887777766554432222111110000000000",
    "............................44333333333444556799999999999999999988877776665544322221111100000000000",
    ".............................443333333444455689999999999999999998887766655544322221111110000000000.",
    ".............................444333334444455789999999999999999988776665555433222221111100000000000.",
    "..............................44444444444456789999999999999999887766555544332222111111100000000000.",
    "...............................4444444444456789999999999999998877665554433322221111111000000000000.",
    "...............................3344444444556789999999999999998776555444333222211111111000000000000.",
    "................................333444444556789999999999999988766554443322222111111110000000000000.",
    ".................................3334444455678999999999999998776554433322222111111111000000000000..",
    "................................33333444455668999999999999988766554433322221111111110000000000000..",
    ".................................333333444556789999999999998876655433322222111111110000000000000...",
    ".................................333333344456788999988888888776554433222221111111100000000000000...",
    "..................................33333344455678888888888877766554332222221111111100000000000000...",
    "..................................3333334445.677777776666666655543322222211111111000000000000000...",
    "..................................333333444...6666665555555555443322222221111111100000000000000....",
    "..................................333444444...6655555544454444333222222211111111000000000000000....",
    "..................................33444444....5555444333333333322222222211111111000000000000000....",
    "...................................4444444.....544333333333222222222222211111111000000000000000....",
    "...................................4444555.....433322222222222222222222211111111000000000000000....",
    "...................................3444555.....332222222222222222222222111111111000000000000000....",
    "...................................3444555.....222222111111111111122222111111111000000000000000....",
    "...................................334445......22211111111111111112222111111111000000000000000.....",
    "...................................333445.......1111111111111111112221111111111000000000000000.....",
    "...................................333445.......1111100011111111112221111111111000000000000000.....",
    "...................................333445........00000000111111111111111111111000000000000000......",
    "...................................334455........00000000011111111111111111111000000000000000......",
    "..................................333445.........0000000000111111111111111111000000000000000.......",
    "..................................334455.........0000000000111111111111111111000000000000000.......",
    "................................33344555..........0000000001111111111111111100000000000000.........",
    "................................3344455................0001111111111111111110000000000000..........",
    "..................................................................1111111111000000000..............",
];
const SEATED_EYE: (i32, i32) = (22, 12);
const SEATED_NOSTRIL: (i32, i32) = (1, 17);
/// The standing head's nostril: at the top front of its traced, blunter nose.
const STAND_NOSTRIL: (i32, i32) = (6, 7);
const SEATED_EAR: (i32, i32) = (33, 3);
/// The standing head's eye: high and back, just in front of and below the ear.
const STAND_EYE: (i32, i32) = (24, 6);
/// The soaking head's eye: up under the crown and back toward the ear, as a swimming
/// capybara's sits on top of its head (`capy_roto.py`'s SOAK_EYE).
const SOAK_EYE: (i32, i32) = (28, -3);
/// The soaking head's nostril: on the top front corner of the nose.
const SOAK_NOSTRIL: (i32, i32) = (0, -3);

/// Where the nostril cell is sampled.
fn nostril_at(sp: &Sprite) -> (i32, i32) {
    if sp.soak {
        SOAK_NOSTRIL
    } else if sp.rig.is_some() {
        STAND_NOSTRIL
    } else {
        NOSTRIL_AT
    }
}

/// Where the eye cell is sampled: EYE_DROP below the traced centre when seated.
fn eye_at(sp: &Sprite) -> (i32, i32) {
    if sp.soak {
        SOAK_EYE
    } else if sp.rig.is_some() {
        STAND_EYE
    } else {
        (EYE_AT.0, EYE_AT.1 + EYE_DROP)
    }
}

/// Rows tall (about the 96x22 capybara) above which the tones stop gaining detail.
const TONE_ROWS: f32 = 16.0;
/// Template width and height (pixels).
pub const TW: i32 = SEATED[0].len() as i32;
pub const TH: i32 = SEATED.len() as i32;
/// The head: template columns `0..HEAD_LEN`, rows down to `JAW`.
pub const HEAD_LEN: i32 = 40;
pub const JAW: i32 = 30;
/// Face features (template pixels, from the photo): eye, nostril, the dark inside of the
/// ear, the cheek and the mouth corner.
const EYE_AT: (i32, i32) = SEATED_EYE;
/// The open eye's sextant pixels at size 1: (toward the tail, down) from the top-left
/// pixel of the eye cell; a 4 x 2 slit in the upper two thirds of the cell (dropped one
/// step on a capybara twice as big or more).
const EYE_SLIT: [(i32, i32); 8] = [
    (-1, 0),
    (0, 0),
    (1, 0),
    (2, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
    (2, 1),
];
/// How far (template pixels) the eye cell is drawn below the traced eye centre.
const EYE_DROP: i32 = 2;
/// Template columns from the snout that count as the muzzle.
const MUZZLE: i32 = 14;
const NOSTRIL_AT: (i32, i32) = SEATED_NOSTRIL;
const EAR_AT: (i32, i32) = SEATED_EAR;
const CHEEK_AT: (i32, i32) = (12, 22);
const MOUTH_AT: (i32, i32) = (4, 27);
/// Template columns of the back that rise when it breathes in.
const BREATH_U: (i32, i32) = (48, 90);
/// Top of the rump, where the bird perches.
const RUMP_AT: (i32, i32) = (75, 30);
/// The front leg and the hind foot (template columns) and the row they start on.
const LEG_A: (i32, i32) = (31, 42);
const LEG_B: (i32, i32) = (46, 62);
const LEG_ROW: i32 = 75;

/// Template pixel at column `u`, row `v`: `b'.'` or a tone band `b'0'..=b'9'`.
fn tmpl(u: i32, v: i32) -> u8 {
    if !(0..TW).contains(&u) || !(0..TH).contains(&v) {
        return b'.';
    }
    SEATED[v as usize].as_bytes()[u as usize]
}

/// How cells are drawn: sextants (2 x 3 pixels per cell, the default), half blocks
/// (`TERM_PET_BLOCKS=half`, for fonts without sextants) or ASCII (`--ascii`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blocks {
    Sextant,
    Half,
}

pub fn blocks() -> Blocks {
    static B: std::sync::OnceLock<Blocks> = std::sync::OnceLock::new();
    *B.get_or_init(|| match std::env::var("TERM_PET_BLOCKS").as_deref() {
        Ok("half") => Blocks::Half,
        _ => Blocks::Sextant,
    })
}

/// The sextant for filled pixels `bits` (bit 0 top left, bit 1 top right, ... bit 5
/// bottom right), using `▌`, `▐` and `█` where Unicode has no sextant.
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

/// Where a pose sits between two silhouettes: (from, to, how far). The change is cut into
/// quarter steps, so it shows as three in-between frames; the roll-over has its own.
pub fn sil(p: &CapyPose) -> (Sil, Sil, f32) {
    if let Some((r, _)) = p.roll_pose() {
        return match r {
            RollPose::Crouch | RollPose::Up => (Sil::Stand, Sil::Stand, 0.0),
            RollPose::Tip | RollPose::Right => (Sil::Stand, Sil::Back, 0.5),
            RollPose::Back | RollPose::Kick => (Sil::Back, Sil::Back, 0.0),
        };
    }
    let (a, b, k) = p.sil;
    let k = (k * 4.0).floor() / 4.0;
    if a == b || k <= 0.0 {
        (a, a, 0.0)
    } else if k >= 1.0 {
        (b, b, 0.0)
    } else {
        (a, b, k)
    }
}

pub fn variant(i: usize) -> &'static Variant {
    &VARIANTS[i.min(VARIANTS.len() - 1)]
}

// ------------------------------------------------------------ the frames
//
// Every pose but the plain seated one is a drawn template from `capybara_frames.rs`, in the
// seated photo's pixel grid with the ground on row `TH - 1`. Nothing is blended or warped:
// the pose picks the template whose key it matches (see `Frame::cached`), and the sprite
// shows it. Each template carries where the seated head went, so the eye, ear and nostril
// land on the head the template was drawn with.

/// The head's pivot (seated template pixels): the back of the skull where it meets the
/// neck.
const HEAD_PIVOT: (i32, i32) = (38, 18);
/// The frame window (pixels): columns `RU0..RU0 + RW`, rows `RV0..RV0 + RH`.
const RU0: i32 = -64;
const RW: i32 = 256;
const RV0: i32 = -48;
/// Room under the ground row for the soaking body under the water.
const RH: i32 = TH + 60 - RV0;

/// Where the head sits in a template: turned `a` radians nose down after squashing it
/// across by `sx` and flipping it by `sy`, with its pivot at `at`.
#[derive(Clone, Copy, Debug)]
struct HeadP {
    a: f32,
    sx: f32,
    sy: f32,
    at: (f32, f32),
}

impl HeadP {
    /// Frame point of head pixel (u, v).
    fn map(&self, u: f32, v: f32) -> (f32, f32) {
        let (s, c) = self.a.sin_cos();
        let m = [c * self.sx, s * self.sy, -s * self.sx, c * self.sy];
        let (du, dv) = (u - HEAD_PIVOT.0 as f32, v - HEAD_PIVOT.1 as f32);
        (
            self.at.0 + m[0] * du + m[1] * dv,
            self.at.1 + m[2] * du + m[3] * dv,
        )
    }
}

/// One drawn frame, unpacked: tone bands (`b'.'` for none) over the window, where the head
/// is, and the columns and rows it covers.
#[derive(Debug)]
pub struct Frame {
    px: Vec<u8>,
    head: HeadP,
    ext: (i32, i32, i32, i32),
}

fn at(u: i32, v: i32) -> Option<usize> {
    ((RU0..RU0 + RW).contains(&u) && (RV0..RV0 + RH).contains(&v))
        .then(|| ((v - RV0) * RW + (u - RU0)) as usize)
}

type TplKey = (u8, u8, u8, i8, u8, bool, bool, bool);

thread_local! {
    /// The templates unpacked so far, by index.
    static UNPACKED: std::cell::RefCell<Vec<Option<std::rc::Rc<Frame>>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl Frame {
    /// The key of the template a pose shows.
    fn key(p: &CapyPose) -> TplKey {
        let (a, b, k) = sil(p);
        // wading in or out is the standing body going down under the water line (the sprite
        // lowers it)
        let (a, b, k) = if a != b && (a == Sil::Soak || b == Sil::Soak) {
            (Sil::Stand, Sil::Stand, 0.0)
        } else {
            (a, b, k)
        };
        (
            a as u8,
            b as u8,
            (k * 4.0).round() as u8,
            if p.walking {
                (p.step.floor() as i32).rem_euclid(8) as i8
            } else {
                -1
            },
            (p.stretch * 2.0).round() as u8,
            matches!(p.roll_pose(), Some((RollPose::Kick, _))),
            p.head_down > 0.5,
            p.chin > 0.5,
        )
    }

    /// Index of the template for `key`, dropping the pose's extras (graze, chin, stretch,
    /// walk frame) one at a time when no template was drawn for the combination.
    fn find(key: TplKey) -> usize {
        let tpls = crate::capybara_frames::TEMPLATES;
        let rest = (key.0, key.0, 0, -1, 0, false, false, false);
        let tries = [
            key,
            (key.0, key.1, key.2, key.3, key.4, key.5, false, false),
            (key.0, key.1, key.2, -1, key.4, key.5, key.6, key.7),
            (key.0, key.1, key.2, -1, 0, key.5, false, false),
            (key.0, key.1, key.2, -1, 0, false, false, false),
            rest,
        ];
        for t in tries {
            if let Some(i) = tpls.iter().position(|e| e.key == t) {
                return i;
            }
        }
        0
    }

    fn cached(p: &CapyPose) -> std::rc::Rc<Frame> {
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
            },
            ext,
        }
    }

    fn get(&self, u: i32, v: i32) -> u8 {
        at(u, v).map_or(b'.', |i| self.px[i])
    }
}

/// Template columns (first, last) silhouette `s` covers at rest; the seated one is the
/// template's.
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

/// Ground row of the standing template and the soaking one's water line (template rows).
const STAND_GROUND: i32 = 92;
const SOAK_WATER: i32 = 18;

/// The sprite placed on screen for one body: where its snout and ground row are, its
/// scale, and the pose's edits (head shift, stepping legs, open mouth), or the rig's frame
/// for any silhouette but the plain seated one.
#[derive(Clone, Debug)]
pub struct Sprite {
    /// +1 snout on the right, -1 snout on the left.
    pub f: i32,
    /// Screen x (continuous) of the snout's front edge.
    x0: f32,
    /// The ground row (the feet's row).
    pub gy: i32,
    /// Cells per template pixel across (rows per pixel are half that).
    pub s: f32,
    /// Head shift in template pixels: forward (toward the snout) and down.
    hf: i32,
    hd: i32,
    /// Front leg and hind foot stepping (template pixels, opposite ways).
    step: i32,
    /// Mouth open (chewing, yawning, stretching).
    open: bool,
    /// Breathing in: how many pixels the back rises.
    lift: i32,
    /// 0..1 head turned toward the viewer (seated).
    turn: f32,
    /// The put-together silhouette, for every pose but the plain seated one.
    rig: Option<std::rc::Rc<Frame>>,
    /// Soaking: the eye sits higher on the head, just under the crown.
    soak: bool,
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
        let cx = (body.cx as f32 + body.dx).round() + 0.5;
        // the body's middle on its column: each silhouette's own middle, moving between
        // two of them in a change (the seated one is the template's)
        let mid = |s: Sil| {
            let (a, b) = sil_span(s);
            (a + b + 1) as f32 / 2.0
        };
        let x0 = if seated {
            cx + f as f32 * (width / 2.0).round()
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
        let lift = if seated && breath(body.t) { px } else { 0 };
        let mut gy = feet_row(w, h) + body.dy.round() as i32;
        if sa == Sil::Soak && sb == Sil::Soak {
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
            open: p.jaw > 0.5 || p.yawn > 0.3 || p.stretch > 0.5,
            lift,
            turn: if seated {
                (p.turn * 2.0).round() / 2.0
            } else {
                0.0
            },
            rig,
            soak: sa == Sil::Soak && sb == Sil::Soak,
        }
    }

    /// Rows per template pixel.
    fn rpp(&self) -> f32 {
        self.s / 2.0
    }

    /// The template pixel at (u, v) after the pose edits.
    fn cell(&self, u: i32, v: i32) -> u8 {
        if let Some(fr) = &self.rig {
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
        if self.lift > 0 && (BREATH_U.0..=BREATH_U.1).contains(&u) && v < 53 {
            let k = (u - BREATH_U.0) as f32 / (BREATH_U.1 - BREATH_U.0) as f32;
            let d = (self.lift as f32 * 1.6 * (std::f32::consts::PI * k).sin()).round() as i32;
            return tmpl(u, v + d.min(self.lift));
        }
        tmpl(u, v)
    }

    /// Template pixel (u, v) under screen point (x, y) (continuous, cells).
    fn uv(&self, x: f32, y: f32) -> (i32, i32) {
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
        let y = self.gy as f32 + 1.0 - (TH as f32 - v) * self.rpp();
        let x = self.x0 - self.f as f32 * u * self.s;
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

    /// The head is upside down (on its back).
    fn flipped(&self) -> bool {
        self.rig.as_ref().is_some_and(|fr| fr.head.sy < 0.0)
    }

    /// Template column of the top of the rump, where the bird lands.
    fn rump_u(&self) -> i32 {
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
        (a.min(b), a.max(b), top, self.gy + 1 + under)
    }

    /// Cells (across and down) of the patch a cell's tone is averaged over: 1 up to a
    /// `TONE_ROWS`-tall capybara, growing with it beyond that.
    fn tone_k(&self) -> f32 {
        (self.s * TH as f32 / (2.0 * TONE_ROWS)).max(1.0)
    }

    /// Filled pixels of cell (x, y) as sextant bits, and the mean tone band (0..9) of the
    /// fur around it (see `tone_k`).
    fn sample(&self, x: i32, y: i32) -> (u8, Option<f32>) {
        let mut bits = 0u8;
        for j in 0..3 {
            for i in 0..2 {
                let (u, v) = self.uv(
                    x as f32 + (i as f32 + 0.5) / 2.0,
                    y as f32 + (j as f32 + 0.5) / 3.0,
                );
                if self.cell(u, v) != b'.' {
                    bits |= 1 << (j * 2 + i);
                }
            }
        }
        if bits == 0 {
            return (0, None);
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
        let (mut sum, mut n) = (0u32, 0u32);
        for &(v, nv) in &vs {
            for &(u, nu) in &us {
                let c = self.cell(u, v);
                if c != b'.' {
                    sum += (c - b'0') as u32 * nu * nv;
                    n += nu * nv;
                }
            }
        }
        let sum = sum as f32;
        (bits, (n > 0).then(|| sum / n as f32))
    }

    /// Top and bottom halves of cell (x, y) filled, for the half-block fallback.
    fn halves(&self, x: i32, y: i32) -> (bool, bool) {
        let hit = |dy: f32| {
            let (u, v) = self.uv(x as f32 + 0.5, y as f32 + dy);
            self.cell(u, v) != b'.'
        };
        (hit(0.25), hit(0.75))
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

/// The topmost painted cell in column `x` between rows `from` and `to`.
fn top_in(sc: &Canvas, x: i32, from: i32, to: i32) -> Option<i32> {
    if x < 0 || x >= sc.w as i32 {
        return None;
    }
    (from.max(0)..=to.min(sc.h as i32 - 1))
        .find(|&y| sc.cells[y as usize * sc.w + x as usize].fg.is_some())
}

/// Recolour body cell (x, y), keeping its glyph so the outline stays as traced; a cell
/// outside the body gets `full`.
fn put_feature(sc: &mut Canvas, x: i32, y: i32, full: char, col: Rgb) {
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

/// The five fur tones of a look, dark to light: shadow, back, flank, belly, highlight.
pub fn tones(coat: Rgb, v: &Variant) -> [Rgb; 5] {
    [
        shade(lerp(coat, v.dark, 0.6), -0.25),
        lerp(coat, v.dark, 0.3),
        coat,
        lerp(coat, v.light, 0.55),
        lerp(v.light, (0xFF, 0xF6, 0xE8), 0.3),
    ]
}

/// Tone index (0..4) for a cell whose fur is band `m` (0..9): a band between two tones
/// is a checkerboard of both, so the blends are dithered.
fn tone_at(m: f32, x: i32, y: i32, k: f32) -> usize {
    let t = (m / 9.0 * 4.0).clamp(0.0, 4.0);
    let lo = t.floor();
    let fr = t - lo;
    // the dithered band narrows as the shading spreads over more cells (`k`), so the
    // checkerboard stays about one cell wide at any size
    let half = 0.15 / (k * k);
    let up = if fr < 0.5 - half {
        false
    } else if fr > 0.5 + half {
        true
    } else {
        (x + y).rem_euclid(2) == 0
    };
    (lo as usize + up as usize).min(4)
}

/// The legs' tone index (past the five coat tones), for fur under `LEG_BAND`.
const LEG_TONE: usize = 5;
const LEG_BAND: f32 = 0.6;

/// Paint the sprite for `body` on scratch canvas `sc`.
fn draw_sprite(sc: &mut Canvas, body: &Body, w: u16, h: u16, coat0: Rgb) {
    let v = variant(body.breed);
    let p = &body.cpose;
    let sp = Sprite::new(body, w, h);
    // napping: the whole capybara dims a little
    let dim = 0.3 * p.flop;
    let night = (0x10, 0x10, 0x18);
    let tone = tones(coat0, v).map(|c| lerp(c, night, dim));
    let back_c = tone[1];
    let belly_c = tone[3];
    let dark_c = shade(lerp(back_c, v.dark, 0.7), -0.4);
    // a capybara's legs are its darkest fur, darker than the ridge: off the seated
    // sprite, fur of band 0 (the legs, the mouth line) takes this sixth tone
    let leg_c = lerp(tone[0], lerp(v.dark, night, 0.5), 0.65);
    let speck = v.speck.map(|sp| {
        if sc.ascii || is_block(sp) {
            sp
        } else {
            '\u{2592}'
        }
    });
    let fill = v.fill;
    let mode = blocks();
    let (x0, x1, y0, y1) = sp.bounds();
    let (xa, xb) = (x0.max(0), x1.min(sc.w as i32 - 1));
    let (ya, yb) = (y0.max(0), y1.min(sc.h as i32 - 1));
    // first pass: each cell's tone index (None off the body)
    let gw = (xb - xa + 1).max(0) as usize;
    let gh = (yb - ya + 1).max(0) as usize;
    let mut grid: Vec<Option<usize>> = vec![None; gw * gh];
    for y in ya..=yb {
        for x in xa..=xb {
            let (bits, m) = sp.sample(x, y);
            if bits == 0 {
                continue;
            }
            // the muzzle's sunlit fur stops at the flank tone, so no pale cell next to the
            // nose competes with the eye
            let (u, w) = sp.uv(x as f32 + 0.5, y as f32 + 0.5);
            let mut m = m.unwrap_or(4.5);
            if u < MUZZLE && w < JAW {
                m = m.min(6.75);
            }
            // the standing sprite's cells take their nearest tone: a checkerboard along the
            // ridge's edge reads as stripes across the back
            let k = if sp.rig.is_some() { 1e3 } else { sp.tone_k() };
            let ti = if sp.rig.is_some() && m < LEG_BAND {
                LEG_TONE
            } else {
                tone_at(m, x, y, k)
            };
            grid[(y - ya) as usize * gw + (x - xa) as usize] = Some(ti);
        }
    }
    // a capybara taller than TONE_ROWS: a lone cell whose tone none of its four
    // neighbours share takes theirs when they agree (no stray specks of light or dark)
    if sp.tone_k() > 1.0 {
        let at = |g: &Vec<Option<usize>>, x: i32, y: i32| {
            if (xa..=xb).contains(&x) && (ya..=yb).contains(&y) {
                g[(y - ya) as usize * gw + (x - xa) as usize]
            } else {
                None
            }
        };
        let old = grid.clone();
        for y in ya..=yb {
            for x in xa..=xb {
                let Some(t) = at(&old, x, y) else { continue };
                let n: Vec<usize> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .filter_map(|&(a, b)| at(&old, x + a, y + b))
                    .collect();
                if n.len() == 4 && !n.contains(&t) && n.iter().all(|&q| q == n[0]) {
                    grid[(y - ya) as usize * gw + (x - xa) as usize] = Some(n[0]);
                }
            }
        }
    }
    for y in ya..=yb {
        for x in xa..=xb {
            let Some(ti) = grid[(y - ya) as usize * gw + (x - xa) as usize] else {
                continue;
            };
            let bits = sp.sample(x, y).0;
            let col = if ti == LEG_TONE { leg_c } else { tone[ti] };
            let full = bits == 63;
            let ch = if sc.ascii {
                if full { fill } else { '\u{2593}' }
            } else {
                match mode {
                    Blocks::Sextant if full => fill,
                    Blocks::Sextant => sextant(bits),
                    Blocks::Half => match sp.halves(x, y) {
                        (true, true) => fill,
                        (true, false) => '\u{2580}',
                        (false, true) => '\u{2584}',
                        // a sliver too thin for half blocks
                        _ if bits & 0b001111 != 0 => '\u{2580}',
                        _ => '\u{2584}',
                    },
                }
            };
            let inner = full
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .all(|&(a, b)| sp.sample(x + a, y + b).0 == 63);
            let (ch, col) = match speck {
                Some(s) if inner && hash(x, y).is_multiple_of(7) => (s, shade(col, -0.15)),
                _ => (ch, col),
            };
            sc.put(x, y, ch, col);
        }
    }
    // grazing: a green sprig at the lowered snout
    if p.head_down > 0.5 {
        let (x, y) = sp.head_xy(-1, JAW);
        sc.put(x, y, g(sc, '\u{2584}', ','), GRASS);
    }
    // nostril (it twitches after a boop), at the top front of the snout
    let wig = p.nose > 0.0 && ((body.t * 18.0) as i32) % 2 == 0;
    let (nu, nv) = nostril_at(&sp);
    let (nx, ny) = sp.head_xy(nu, nv + if wig { 3 } else { 0 });
    let in_pane = nx >= 0 && ny >= 0 && nx < sc.w as i32 && ny < sc.h as i32;
    if sp.rig.is_some() && !sc.ascii && blocks() == Blocks::Sextant && in_pane {
        // standing, the nostril is a small notch of night in the fur: the cell's top
        // sextant row, not a whole dark cell that reads as an eye
        // soaking, only its front corner: a whole top row would read as a second eye
        let hole = if p.sink > 0.5 {
            if sp.f < 0 { 1 } else { 2 }
        } else {
            1 | 2
        };
        let i = ny as usize * sc.w + nx as usize;
        if let (Some(fur), Some(_)) = (sextant_bits(sc.cells[i].ch), sc.cells[i].fg) {
            let left = fur & !hole;
            sc.cells[i].ch = if left == 0 { ' ' } else { sextant(left) };
        }
    } else {
        put_feature(sc, nx, ny, g(sc, '\u{2584}', '.'), NOSE);
    }
    // the dark fold inside the ear's front, under its pale rim, flicking now and then (it
    // only darkens fur, so a flick never leaves a cell outside the ear)
    let shift = if p.ear.abs() > 0.3 {
        p.ear.signum() as i32
    } else {
        ear_flick(body.t) as i32
    };
    let (ex, ey) = sp.head_xy(EAR_AT.0, EAR_AT.1);
    let ex = ex + shift * sp.f;
    let fold = (0..3).map(|d| ey + d).find(|&y| {
        (0..sc.w as i32).contains(&ex)
            && (0..sc.h as i32).contains(&y)
            && sc.cells[y as usize * sc.w + ex as usize].fg.is_some()
    });
    if let Some(ey) = fold
        && !(sp.rig.is_some() && p.sink > 0.5)
    {
        // (soaking, the ear is the nub on the crown: a dark cell beside the eye's would
        // read as a second bar)
        put_feature(sc, ex, ey, '\u{2588}', dark_c);
    }
    // the eye: one tall dark cell (wider on a huge capybara, with a light glint); shut (a dark lid
    // line) for a blink, a nap, a scratch, a yawn and in the hot water
    let closed = body.closed
        || v.sleepy
        || body.blink
        || p.asleep
        || p.bliss
        || p.yawn > 0.3
        || p.sink > 0.5;
    // EYE_DROP pixels below the traced eye centre, so even a small capybara has fur all
    // round the eye cell and the eye does not read as a notch in the crown
    let (ex, ey) = sp.head_xy(eye_at(&sp).0, eye_at(&sp).1);
    // the open eye is a sideways slit, 4 sextant pixels wide by 2 high on a 16-row
    // capybara (as big as one tall cell, turned on its side) and scaled up with it: the
    // eye pixels are left out of the fur cells, so they show the dark night behind. The
    // half-block and ASCII fallbacks, and a shut eye, use whole cells: one tall dark cell
    // per size step (with a light glint once 3 cells wide), or one lid row.
    let size = sp.tone_k().round().max(1.0) as i32;
    let wide = size;
    let slit_k = if size >= 2 { size - 1 } else { size };
    let rows = if closed { 1 } else { size };
    let lid = lerp(back_c, EYE, 0.55);
    if !closed && !sc.ascii && blocks() == Blocks::Sextant {
        let front = if sp.head_xy(MOUTH_AT.0, MOUTH_AT.1).0 < ex {
            -1
        } else {
            1
        };
        let (ox, oy) = (2 * ex, 3 * (ey - (size - 1)));
        let mut cells: Vec<((i32, i32), u8)> = Vec::new();
        // standing, the eye is a small 2 x 2 dot: the head is a block, not a face
        let slit = EYE_SLIT
            .iter()
            .filter(|p| sp.rig.is_none() || (0..2).contains(&p.0));
        for &(u, v) in slit {
            for a in 0..slit_k {
                for b in 0..slit_k {
                    let uu = u * slit_k + a;
                    let px = if front < 0 { ox + uu } else { ox + 1 - uu };
                    // the small slit sits high in the fur; from 2x up it sits one
                    // slit-step lower, which reads better on the bigger head
                    let py = oy + (v + (size >= 2) as i32) * slit_k + b + (size - slit_k);
                    let key = (px.div_euclid(2), py.div_euclid(3));
                    let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
                    match cells.iter_mut().find(|c| c.0 == key) {
                        Some(c) => c.1 |= bit,
                        None => cells.push((key, bit)),
                    }
                }
            }
        }
        for ((x, y), eye) in cells {
            if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
                continue;
            }
            let i = y as usize * sc.w + x as usize;
            let Some(fur) = sextant_bits(sc.cells[i].ch) else {
                continue;
            };
            if sc.cells[i].fg.is_none() {
                continue;
            }
            let left = fur & !eye;
            if left == 0 {
                // a cell that is all eye is left blank too, so the whole slit is one dark
                sc.cells[i] = Cell {
                    ch: ' ',
                    fg: Some(EYE),
                    bg: None,
                };
            } else {
                sc.cells[i].ch = sextant(left);
            }
        }
    } else if closed && sp.rig.is_some() && !sc.ascii && blocks() == Blocks::Sextant {
        // standing, lying or soaking, a shut eye is a thin lid line across the cell (its
        // middle sextant row), not a tall dark cell that reads as a bar
        let in_pane = ex >= 0 && ey >= 0 && ex < sc.w as i32 && ey < sc.h as i32;
        if in_pane {
            let i = ey as usize * sc.w + ex as usize;
            if let (Some(fur), Some(_)) = (sextant_bits(sc.cells[i].ch), sc.cells[i].fg) {
                let left = fur & !(4 | 8);
                sc.cells[i].ch = if left == 0 { ' ' } else { sextant(left) };
            }
        }
    } else {
        for j in 0..rows {
            let y = ey - (rows - 1) + j;
            for k in 0..wide {
                let x = ex - sp.f * (k - wide / 2);
                let c = if closed {
                    lid
                } else if wide >= 3 && j == 0 && k == wide - 1 {
                    lerp(belly_c, (0xFF, 0xFF, 0xFF), 0.45)
                } else {
                    EYE
                };
                put_feature(sc, x, y, g(sc, '\u{2588}', '*'), c);
            }
        }
    }
    if sp.open {
        let (mx, my) = sp.head_xy(MOUTH_AT.0, MOUTH_AT.1);
        put_feature(sc, mx, my, g(sc, '\u{2588}', 'o'), shade(NOSE, 0.1));
    }
    if body.blush > 0.2 {
        let (bx, by) = sp.head_xy(CHEEK_AT.0, CHEEK_AT.1);
        put_feature(sc, bx, by, '\u{2588}', FLUSH);
    }
    draw_sprite_extra(sc, body, &sp, (ex, ey), (y0, y1));
}

/// Hats, bows, glasses and the rest on the head.
fn draw_sprite_extra(sc: &mut Canvas, body: &Body, sp: &Sprite, eye: (i32, i32), rows: (i32, i32)) {
    let v = variant(body.breed);
    let big = sp.s >= 0.6;
    let up = |sc: &Canvas, a: char| {
        if sp.flipped() {
            a
        } else {
            g(sc, '\u{2584}', a)
        }
    };
    // the head's top at template column u: (x, first row of fur)
    let top = |sc: &Canvas, u: i32| {
        let (x, y) = sp.head_xy(u, 9);
        (x, top_in(sc, x, rows.0, y).unwrap_or(y))
    };
    let cols = |a: i32, b: i32| {
        let (xa, _) = sp.head_xy(a, 9);
        let (xb, _) = sp.head_xy(b, 9);
        xa.min(xb)..=xa.max(xb)
    };
    match v.extra {
        Extra::None => {}
        Extra::Glasses => {
            // a bright frame in front of the eye and the arm back to the ear
            let frame = (0xF4, 0xEC, 0xD8);
            let ch = g(sc, '\u{2580}', '=');
            let (fx, _) = sp.head_xy(EYE_AT.0 - 4, EYE_AT.1);
            sc.put(fx, eye.1, ch, frame);
            let (ax, _) = sp.head_xy(EYE_AT.0 + 4, EYE_AT.1);
            let (bx, _) = sp.head_xy(EAR_AT.0 - 2, EYE_AT.1);
            for x in ax.min(bx)..=ax.max(bx) {
                sc.put(x, eye.1, ch, lerp(frame, (0x80, 0x70, 0x60), 0.4));
            }
        }
        Extra::Yuzu => {
            let (x, y) = top(sc, 20);
            let n = if big { 1 } else { 0 };
            for dx in -n..=n {
                sc.put(x + dx, y - 1, g(sc, '\u{2588}', '@'), YUZU);
            }
            sc.put(x, y - 2, up(sc, '\''), RIND);
        }
        Extra::Hat => {
            let straw = (0xE8, 0xC8, 0x70);
            let (_, y) = top(sc, 22);
            for x in cols(6, 36) {
                sc.put(x, y - 1, up(sc, '='), straw);
            }
            for x in cols(14, 28) {
                sc.put(x, y - 2, up(sc, '-'), (0xD0, 0x40, 0x40));
                if big {
                    sc.put(x, y - 3, g(sc, '\u{2588}', '#'), straw);
                }
            }
        }
        Extra::Bow => {
            let pink = (0xF0, 0x70, 0xA8);
            let (x, y) = top(sc, 28);
            sc.put(x - 1, y - 1, g(sc, '\u{2588}', '>'), pink);
            sc.put(x, y - 1, up(sc, 'o'), shade(pink, -0.3));
            sc.put(x + 1, y - 1, g(sc, '\u{2588}', '<'), pink);
        }
        Extra::Crown => {
            let (_, y) = top(sc, 22);
            for (i, x) in cols(8, 34).enumerate() {
                let (ch, c) = match i % 4 {
                    0 => ('*', (0xF0, 0x70, 0xA8)),
                    2 => ('@', (0xF8, 0xE0, 0x70)),
                    _ => (',', RIND),
                };
                sc.put(x, y - 1, up(sc, ch), c);
            }
        }
        Extra::Scarf => {
            // a striped band where the head meets the shoulder
            let (_, ya) = sp.xy(HEAD_LEN, 15);
            let (_, yb) = sp.xy(HEAD_LEN, JAW + 4);
            for y in ya.min(yb)..=ya.max(yb) {
                for x in cols(HEAD_LEN - 4, HEAD_LEN + 2) {
                    let i = y as usize * sc.w + x as usize;
                    if x < 0
                        || y < 0
                        || x >= sc.w as i32
                        || y >= sc.h as i32
                        || sc.cells[i].fg.is_none()
                    {
                        continue;
                    }
                    let (ch, c, a) = if (x + y).rem_euclid(2) == 0 {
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
    let p = &body.cpose;
    let feet = sp.gy as f32;
    // the water line: everything below it is under water. In its own pool the
    // capybara also drops into the water so only the back and head stay above it.
    // only while its head is over the water: on the bank it walks in or out whole
    let sink = p.sink;
    // the soaking rig sits on the water line (`Sprite::new` lifts it there); below it is
    // the water
    let clip = if sink > 0.0 {
        pool.map(|pl| soak_line(&pl))
    } else {
        None
    };
    let in_pool = sink > 0.3;
    // the nostril and the eye are notches in their fur cells: left as they are
    let marks = if sp.rig.is_some() {
        [
            sp.head_xy(nostril_at(&sp).0, nostril_at(&sp).1),
            sp.head_xy(eye_at(&sp).0, eye_at(&sp).1),
        ]
    } else {
        [(-1, -1); 2]
    };
    // wading: the standing body tips down the pool's side as one straight line, front
    // first: the front end goes down as soon as it is over the water, the rear once the
    // body is half in, so only its back stays above the water line
    if let Some(pl) = pool
        && sink > 0.0
        && sink < 1.0
    {
        let depth = wade_depth(&pl, sp.s, sp.gy) as f32;
        let tops: Vec<Option<usize>> = (0..sc.w)
            .map(|x| (0..sc.h).find(|&y| sc.cells[y * sc.w + x].fg.is_some()))
            .collect();
        let cols: Vec<usize> = (0..sc.w).filter(|&x| tops[x].is_some()).collect();
        if let (Some(&x0), Some(&x1)) = (cols.first(), cols.last()) {
            let len = (x1 - x0).max(1) as f32;
            let past = ((pl.x1 + 1 - x0 as i32) as f32 / len).clamp(0.0, 1.0);
            let front = depth * (past * 2.0).min(1.0);
            let rear = depth * (past * 2.0 - 1.0).max(0.0);
            let drop = |x: usize| front + (rear - front) * (x - x0) as f32 / len;
            // never so deep that a column's top (the head's, at the front) goes under: it
            // keeps three rows above the water line, as the soaking head does; the whole
            // line is scaled back together so it stays straight
            let mut scale = 1.0f32;
            for &x in &cols {
                let room = (soak_line(&pl) - 3 - tops[x].unwrap_or(0) as i32).max(0) as f32;
                if drop(x) > room {
                    scale = scale.min(room / drop(x));
                }
            }
            let mut moved = Canvas::new(w, h, cv.ascii);
            for &x in &cols {
                let dy = (drop(x) * scale).round() as usize;
                for y in 0..sc.h.saturating_sub(dy) {
                    moved.cells[(y + dy) * sc.w + x] = sc.cells[y * sc.w + x];
                }
            }
            sc = moved;
        }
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
            // sitting in the pool: the bank and the near rim hide what is past the water
            // sunk into it: what hangs past the pool's ends is hidden by the bank
            let over = pool.is_some_and(|pl| nx <= pl.x1 + 1);
            // wading: the legs of the half still on the bank go down the bank's slope out
            // of sight, never below the feet row onto the grass in front
            if pool.is_some() && sink > 0.0 && !over && y as i32 > feet_row(w, h) {
                continue;
            }
            if let Some(pl) = pool
                && in_pool
                && over
                && y as i32 > soak_line(&pl)
                && !pl.contains(nx, y as i32)
            {
                continue;
            }
            if let Some(cl) = clip
                && over
                && y as i32 >= cl
            {
                // under water: the pool shows through; past its rim the bank hides it
                if pool.is_some_and(|pl| !pl.contains(nx, y as i32)) {
                    continue;
                }
                // what is under the surface shows through it, dim and blue, so the line
                // where the fur comes out of the water reads as the water line
                cv.cells[i] = if cv.ascii {
                    Cell {
                        ch: ' ',
                        fg: Some(WATER),
                        bg: None,
                    }
                } else {
                    Cell {
                        ch: c.ch,
                        fg: c.fg.map(|f| lerp(SUNK, f, UNDER)),
                        bg: Some(WATER),
                    }
                };
                continue;
            }
            let mut c = c;
            if in_pool
                && clip.is_some()
                && pool.is_some_and(|pl| pl.contains(nx, y as i32))
                && !marks.contains(&(nx, y as i32))
            {
                // over the water the part-filled edges have the pool behind them; the eye
                // and nostril keep the dark
                c.bg = Some(WATER);
            }
            cv.cells[i] = c;
            cv.owner[i] = id;
        }
    }
    if p.asleep {
        // drifting up and out past the snout, clear of the body, kept on screen
        let (hx, hy) = sp.head_xy(0, 9);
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
        let (bx, by) = sp.xy(sp.rump_u(), RUMP_AT.1);
        let top = (0..cv.h as i32)
            .find(|&y| {
                bx >= 0 && (bx as usize) < cv.w && cv.owner[y as usize * cv.w + bx as usize] == id
            })
            .unwrap_or(by);
        draw_bird(cv, body, (bx, top), st);
    }
    // fresh out of the water: a few drops fall off the chin and belly
    if p.drip > 0.0 && p.sink == 0.0 {
        let xs = [
            sp.head_xy(6, JAW).0,
            sp.xy(50, TH - 1).0,
            sp.xy(80, TH - 1).0,
        ];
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
    let (x, y) = sp.head_xy(0, JAW - 4);
    ((x + 3 * sp.f) as f32, y as f32)
}

/// The top of the head (cell coordinates), where hearts rise from.
pub fn head_top(body: &Body, w: u16, h: u16) -> (f32, f32) {
    let sp = Sprite::new(body, w, h);
    let (x, y) = sp.head_xy(HEAD_LEN / 2, 6);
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

/// The roll-over's silhouettes, frame by frame (for tests).
pub fn roll_sils() -> Vec<(Sil, Sil, f32)> {
    ROLL_POSES
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let p = CapyPose {
                roll: 1.0 + i as f32 + 0.5,
                ..Default::default()
            };
            sil(&p)
        })
        .collect()
}

/// Tests: keeps the shared idle timer from starting an idle during a check.
#[cfg(test)]
pub fn hush(a: &mut App) {
    a.next_idle = 1e9;
}

/// Tests: the cells of the eye, the nostril and the dark inside of the ear.
#[cfg(test)]
pub fn head_marks(sp: &Sprite) -> [(i32, i32); 3] {
    [
        sp.head_xy(eye_at(sp).0, eye_at(sp).1),
        {
            let (u, v) = nostril_at(sp);
            sp.head_xy(u, v)
        },
        sp.head_xy(EAR_AT.0, EAR_AT.1),
    ]
}
