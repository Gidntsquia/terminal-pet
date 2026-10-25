//! Capybara and riverbank drawing (step 4 of the wiki's Adding-a-pet.md: `src/<pet>_art.rs`).
//! The capybara is a seated side view traced from a photo (`SEATED`, a pixel template made
//! by `scripts/trace_capy.py`) drawn with sextants at 2 x 3 pixels per cell.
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
    let fit = (w as f32 - 16.0) * TH as f32 / (2.0 * TW as f32);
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
    let s = 2.0 * hh / TH as f32;
    let width = (TW as f32 * s).round();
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

// SOURCES (one photo per template, traced by `python3 -I scripts/trace_capy.py <name> PHOTO`):
// SEATED: https://commons.wikimedia.org/wiki/File:Capybara_Sitting_Sideways_(18114724916).jpg
//         (Eric Kilby, CC BY-SA 2.0)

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
const SEATED_EAR: (i32, i32) = (33, 3);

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
const EYE_DROP: i32 = 6;
/// Template columns from the snout that count as the muzzle.
const MUZZLE: i32 = 14;
const NOSTRIL_AT: (i32, i32) = SEATED_NOSTRIL;
const EAR_AT: (i32, i32) = SEATED_EAR;
const CHEEK_AT: (i32, i32) = (12, 22);
const MOUTH_AT: (i32, i32) = (4, 27);
/// Template columns of the back that rise when it breathes in.
const BACK: (i32, i32) = (48, 90);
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
    /// Screen x (continuous) of the snout's front edge.
    x0: f32,
    /// The ground row (the feet's row).
    pub gy: i32,
    /// Cells per template pixel across (rows per pixel are half that).
    pub s: f32,
    /// Roll-over: vertical squash, tilt (template columns per row of height), legs up.
    ky: f32,
    shear: f32,
    flip: bool,
    /// Head shift in template pixels: forward (toward the snout) and down.
    hf: i32,
    hd: i32,
    /// Front leg and hind foot stepping (template pixels, opposite ways).
    step: i32,
    /// Mouth open (chewing, yawning).
    open: bool,
    /// Breathing in: how many pixels the back rises.
    lift: i32,
}

impl Sprite {
    pub fn new(body: &Body, w: u16, h: u16) -> Sprite {
        let v = variant(body.breed);
        let p = &body.cpose;
        let hh = capy_h(w, h, body.scale * v.size).max(4.0);
        let s = 2.0 * hh / TH as f32;
        let f = if p.face < 0.0 { -1 } else { 1 };
        let width = TW as f32 * s;
        let cx = (body.cx as f32 + body.dx).round() + 0.5;
        let x0 = cx + f as f32 * (width / 2.0).round();
        let (sh, side) = shape(p);
        let (ky, shear, flip) = match sh {
            Shape::Loaf => (0.8, 0.0, false),
            Shape::Side => (0.62, 0.45 * side, false),
            Shape::Back => (0.7, 0.0, true),
            _ => (1.0, 0.0, false),
        };
        let upright = matches!(sh, Shape::Sit | Shape::Stand);
        // one pixel of the template in sextant rows: shifts move at least one of those
        let px = (TH as f32 / (3.0 * hh)).ceil() as i32;
        let (mut hf, mut hd) = (0, 0);
        if upright {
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
            }
        }
        let step = match (p.walking, p.step.sin() >= 0.0) {
            (false, _) => 0,
            (true, true) => 2 * px,
            (true, false) => -2 * px,
        };
        let lift = if upright && breath(body.t) { px } else { 0 };
        Sprite {
            f,
            x0,
            gy: feet_row(w, h) + body.dy.round() as i32,
            s,
            ky,
            shear,
            flip,
            hf,
            hd,
            step,
            open: upright && (p.jaw > 0.5 || p.yawn > 0.3),
            lift,
        }
    }

    /// Rows per template pixel (after the roll's squash).
    fn rpp(&self) -> f32 {
        self.s / 2.0 * self.ky
    }

    /// The template pixel at (u, v) after the pose edits.
    fn cell(&self, u: i32, v: i32) -> u8 {
        let moved = self.hf != 0 || self.hd != 0;
        if moved {
            let (hu, hv) = (u + self.hf, v - self.hd);
            if (0..HEAD_LEN - 6).contains(&hu) && hv <= JAW + 2 && tmpl(hu, hv) != b'.' {
                return tmpl(hu, hv);
            }
            // the head's old place is empty, except where the neck joins the shoulder
            if u < HEAD_LEN - 6 && v <= JAW + 2 {
                return b'.';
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
        if self.lift > 0 && (BACK.0..=BACK.1).contains(&u) && v < 53 {
            let k = (u - BACK.0) as f32 / (BACK.1 - BACK.0) as f32;
            let d = (self.lift as f32 * 1.6 * (std::f32::consts::PI * k).sin()).round() as i32;
            return tmpl(u, v + d.min(self.lift));
        }
        tmpl(u, v)
    }

    /// Template pixel (u, v) under screen point (x, y) (continuous, cells).
    fn uv(&self, x: f32, y: f32) -> (i32, i32) {
        let vb = (self.gy as f32 + 1.0 - y) / self.rpp();
        let v = if self.flip { vb } else { TH as f32 - vb };
        let d = (self.x0 - x) * self.f as f32 / self.s;
        let u = d - self.shear * vb;
        (u.floor() as i32, v.floor() as i32)
    }

    /// Screen cell of template pixel (u, v).
    pub fn xy(&self, u: i32, v: i32) -> (i32, i32) {
        let vb = if self.flip {
            v as f32 + 0.5
        } else {
            TH as f32 - v as f32 - 0.5
        };
        let y = self.gy as f32 + 1.0 - vb * self.rpp();
        let x = self.x0 - self.f as f32 * (u as f32 + 0.5 + self.shear * vb) * self.s;
        (x.floor() as i32, y.floor() as i32)
    }

    /// Screen cell of head pixel (u, v), following the head's shift.
    pub fn head_xy(&self, u: i32, v: i32) -> (i32, i32) {
        self.xy(u - self.hf, v + self.hd)
    }

    /// Columns and rows the sprite can cover (inclusive).
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let (a, _) = self.xy(-8, 0);
        let (b, _) = self.xy(TW + 8, 0);
        let lean = (self.shear.abs() * TH as f32 * self.s).ceil() as i32;
        let top = self.gy - ((TH + 12) as f32 * self.s / 2.0).ceil() as i32;
        (a.min(b) - lean, a.max(b) + lean, top, self.gy + 1)
    }

    fn upright(&self) -> bool {
        !self.flip && self.ky == 1.0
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
        let (mut sum, mut n) = (0.0, 0);
        for j in 0..nj {
            for i in 0..ni {
                let (u, v) = self.uv(
                    cx + (i as f32 + 0.5) / ni as f32 * k,
                    cy + (j as f32 + 0.5) / nj as f32 * k,
                );
                let c = self.cell(u, v);
                if c != b'.' {
                    sum += (c - b'0') as f32;
                    n += 1;
                }
            }
        }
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
            grid[(y - ya) as usize * gw + (x - xa) as usize] = Some(tone_at(m, x, y, sp.tone_k()));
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
            let col = tone[ti];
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
    if p.head_down > 0.5 && sp.upright() {
        let (x, y) = sp.head_xy(-1, JAW);
        sc.put(x, y, g(sc, '\u{2584}', ','), GRASS);
    }
    // nostril (it twitches after a boop), at the top front of the snout
    let wig = p.nose > 0.0 && ((body.t * 18.0) as i32) % 2 == 0;
    let (nx, ny) = sp.head_xy(NOSTRIL_AT.0, NOSTRIL_AT.1 + if wig { 3 } else { 0 });
    put_feature(sc, nx, ny, g(sc, '\u{2584}', '.'), NOSE);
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
    if let Some(ey) = fold {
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
    let (ex, ey) = sp.head_xy(EYE_AT.0, EYE_AT.1 + EYE_DROP);
    // the open eye is a sideways slit, 4 sextant pixels wide by 2 high on a 16-row
    // capybara (as big as one tall cell, turned on its side) and scaled up with it: the
    // eye pixels are left out of the fur cells, so they show the dark night behind. The
    // half-block and ASCII fallbacks, and a shut eye, use whole cells: one tall dark cell
    // per size step (with a light glint once 3 cells wide), or one lid row.
    let size = sp.tone_k().round().max(1.0) as i32;
    let wide = size;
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
        for &(u, v) in &EYE_SLIT {
            for a in 0..size {
                for b in 0..size {
                    let uu = u * size + a;
                    let px = if front < 0 { ox + uu } else { ox + 1 - uu };
                    // the small slit sits high in the fur; from 2x up it sits one
                    // slit-step lower, which reads better on the bigger head
                    let py = oy + (v + (size >= 2) as i32) * size + b;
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
                };
            } else {
                sc.cells[i].ch = sextant(left);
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
    let up = |sc: &Canvas, a: char| if sp.flip { a } else { g(sc, '\u{2584}', a) };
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
    let hh = capy_h(w, h, body.scale * variant(body.breed).size).max(4.0);
    let p = &body.cpose;
    let feet = sp.gy as f32;
    // the water line: everything below it is under water. In its own pool the
    // capybara also drops into the water so only the back and head stay above it.
    // only while its head is over the water: on the bank it walks in or out whole
    let hx = sp.head_xy(HEAD_LEN / 2, 11).0;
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
        let (hx, hy) = sp.head_xy(0, 9);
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
