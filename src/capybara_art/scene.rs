//! Drawing the riverbank and the hot spring.
use super::{
    CLOUD, GLINT, GRASS, GRASS_D, MUD, MUD_D, Pool, REED, RIPPLE, STEAM, STONE, STONE_D, SUN,
    Sprite, WATER, YUZU, YUZU_O, capy_h, feet_row, g, mud_x, pool,
};
use crate::app::{App, Kind};
use crate::art::{Canvas, lerp};
use crate::util::hash;

pub fn draw_bank(cv: &mut Canvas, app: &App) {
    let (w, h) = (app.w, app.h);
    let (wi, hi) = (w as i32, h as i32);
    let t = app.t;
    let hz = crate::dog_art::horizon(w, h);
    let ground_bot = hi - 3;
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
    for x in 0..wi {
        let k = hash(x, hz, 0);
        cv.put(
            x,
            hz,
            if k.is_multiple_of(3) { '"' } else { ',' },
            if k.is_multiple_of(2) { GRASS_D } else { GRASS },
        );
    }
    for y in hz + 1..=ground_bot {
        for x in 0..wi {
            let k = hash(x + 3, y * 7, 0);
            if k.is_multiple_of(5) {
                let ch = ['\'', ',', '"', '`'][(k as usize >> 4) % 4];
                cv.put(x, y, ch, if k.is_multiple_of(3) { GRASS_D } else { GRASS });
            }
        }
    }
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
        if dx.abs() < mw - 2 && hash(mx + dx, 9, 0).is_multiple_of(3) {
            cv.put(mx + dx, feet, '\u{2591}', MUD);
        }
    }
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
    let (gx, gy) = (
        (pl.vcx() - (pl.x1 - pl.vx0()) as f32 * 0.22).round() as i32,
        pl.top + ((pl.bot - pl.top) / 3).max(1),
    );
    if sink < 0.5 {
        cv.put(gx, gy, g(cv, '\u{2588}', '*'), GLINT);
    }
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
    for (i, (fx, fy)) in yuzu_spots(app).into_iter().enumerate() {
        let drift = ((t * 0.35 + i as f32 * 2.1).sin() * 1.2).round() as i32;
        let x = fx + if i == 0 && sink > 0.5 { 0 } else { drift };
        if pl.contains(x, fy) {
            cv.put(x, fy, 'o', if i == 1 { YUZU_O } else { YUZU });
            wet(cv, x, fy);
        }
    }
    let n = 3 + (3.0 * sink).round() as i32;
    for i in 0..n {
        let x0 = pl.vx0()
            + 3
            + ((pl.x1 - pl.vx0() - 6) as f32 * (i as f32 + 0.5) / n as f32) as i32
            + (hash(i, 5, 0) % 3) as i32
            - 1;
        let step = (t / 0.8) as i32 + i * 2 + i / 3;
        let k = step.rem_euclid(6);
        if k > 3 {
            continue;
        }
        let base = pl.top - 1;
        let fade = |k: i32| lerp(STEAM, (0x40, 0x48, 0x52), k as f32 / 4.0);
        let puff = [(0, '('), (1, ')'), (1, '~'), (2, '\'')];
        for j in 0..=k.min(1) {
            let kk = k - j;
            let (dx, ch) = puff[kk as usize];
            cv.put(x0 + dx, base - kk, ch, fade(kk + j));
        }
    }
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

pub(crate) const WADE_NECK: i32 = 16;
pub(crate) const WADE_DIP: f32 = 0.2;
pub const WADE_IN: f32 = 0.4;
pub const SETTLE_SECS: f32 = 2.1;

fn wet(cv: &mut Canvas, x: i32, y: i32) {
    if !cv.ascii && x >= 0 && y >= 0 && (x as usize) < cv.w && (y as usize) < cv.h {
        cv.cells[y as usize * cv.w + x as usize].bg = Some(WATER);
    }
}

pub fn soak_line(pl: &Pool) -> i32 {
    (pl.cy().round() as i32).max(pl.top + 4).min(pl.bot)
}

fn draw_rim(cv: &mut Canvas, pl: &Pool, ring: f32) {
    for y in pl.top - 2..=pl.bot + 2 {
        let cells: Vec<i32> = (pl.x0 - 3..=pl.x1 + 3)
            .filter(|&x| {
                let d = pl.d(x, y);
                d > 1.0 && d <= ring
            })
            .collect();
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
                        if hash(x, y, 0).is_multiple_of(2) {
                            STONE
                        } else {
                            STONE_D
                        },
                    );
                }
                continue;
            }
            let mut x = a;
            let mut n = 0;
            while x <= b {
                let len = (3 + (hash(x, y * 3, 0) % 3) as i32).min(b - x + 1);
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
    let y = (pl.cy() + pl.ry() * 0.55).round() as i32;
    let x = pl.x1 - 1;
    for dx in 0..6 {
        cv.put(x + dx, y, g(cv, '\u{2584}', '='), STONE);
    }
}
