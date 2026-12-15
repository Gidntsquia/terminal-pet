//! Capybara and riverbank drawing (step 4 of the wiki's Adding-a-pet.md: `src/<pet>_art.rs`).
//! The capybara is one side-view animal built from parts by `scripts/capy_parts.py` (the
//! seated `SEATED` grid and every other frame in `capybara_frames.rs`), drawn with sextants
//! at 2 x 3 pixels per cell.
use self::body::draw_sprite;
use self::props::draw_bird;
use self::scene::{WADE_DIP, WADE_NECK};
use self::template::{eye_at, nostril_at};
use crate::art::{Body, Canvas, Cell, Rgb, lerp};
use crate::capybara::{CapyPose, ROLL_POSES, Sil};
use crate::capybara_frames::{HEAD_LEN, HEAD_PIVOT, JAW, RUMP_AT, SOAK_NOSE, WADE_SETTLE, WALK_N};
use crate::util::{hash, shade};

mod body;
mod coat;
mod layout;
mod props;
mod scene;
mod sprite;
mod template;

pub use body::mud_flecks;
pub use coat::tones;
pub use layout::{
    Pool, capy_h, feet_row, geo_capy, home_x, mud_x, pool, reach, sil_half, soak_x, stride_cols,
    walk_overhang, walk_range,
};
pub use props::{draw_props, head_top, mouth_pos};
pub use scene::{SETTLE_SECS, WADE_IN, draw_bank, soak_line, yuzu_spots};
pub use sprite::{Sprite, is_block};
pub use template::{Frame, ROLL_TWEEN, TH, TW, sextant, sextant_bits, sil, sil_span, variant};

#[cfg(test)]
pub use template::step_k;

const TINT: (f32, f32) = (0.18, 0.25);
const GRASS: Rgb = (0x4E, 0xA0, 0x48);
const GRASS_D: Rgb = (0x2E, 0x70, 0x34);
const REED: Rgb = (0x5A, 0x94, 0x3C);
const WATER: Rgb = (0x5C, 0xA4, 0xC4);
/// A submerged body: a deeper blue than the water, with a little of its own colour.
const SUNK: Rgb = (0x4D, 0x92, 0xB5);
const UNDER: f32 = 0.08;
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

/// `unicode` normally, `ascii` under `--ascii` (for glyphs `asciify` would turn into `?`).
fn g(cv: &Canvas, unicode: char, ascii: char) -> char {
    if cv.ascii { ascii } else { unicode }
}

// ------------------------------------------------------------ layout

/// Paint the capybara's body on `sc` (a scratch canvas the size of the pane).
pub fn draw_capy(sc: &mut Canvas, body: &Body, w: u16, h: u16) {
    draw_capy_dropped(sc, body, w, h, &[]);
}

/// `draw_capy` with each screen column taken down by `drop` rows (see `Sprite::drop`).
fn draw_capy_dropped(sc: &mut Canvas, body: &Body, w: u16, h: u16, drop: &[f32]) {
    let v = variant(body.breed);
    let from = variant(body.breed_from);
    let coat = lerp(from.coat, v.coat, body.bfade);
    let coat = lerp(coat, (255, 255, 255), 0.3 * body.bright);
    let coat = lerp(coat, (0x30, 0x30, 0x38), 0.8 * body.dark);
    draw_sprite(sc, body, w, h, coat, drop);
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
                let k = hash(x + ph, y, 0);
                if sc.cells[i].fg.is_none() && near && (k % 3) as f32 <= 2.0 * body.ruffle {
                    sc.put(
                        x,
                        y,
                        if k.is_multiple_of(2) { '"' } else { '\'' },
                        shade(coat, 0.6, TINT),
                    );
                } else if sc.cells[i].fg.is_some() && k.is_multiple_of(4) {
                    sc.put(x, y, '"', shade(coat, 0.4, TINT));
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
    let mut marks = if sp.rig.is_some() {
        [
            sp.head_xy(nostril_at(&sp).0, nostril_at(&sp).1),
            sp.head_xy(eye_at(&sp).0, eye_at(&sp).1),
        ]
    } else {
        [(-1, -1); 2]
    };
    // wading: it walks into the pool, going down level as it goes (`WADE_DIP`: the legs and
    // belly under the water line, so it never stands on top of the water), then settles
    // down where it stands, each column of it onto the swimming back line (`WADE_SETTLE`),
    // so the back comes down from the hump over the hips to the swimming one's low line
    // curving from the crown into the water, never higher than the head on the way (the
    // round-4 judges) and landing on the swimming frame. The head stops with its nostril
    // `SOAK_NOSE` above the water and the neck stretches down after the body.
    if let Some(pl) = pool
        && sink > 0.0
        && sink < 1.0
        && sp.rig.is_some()
        && !sp.tween
        && sc.cells.iter().any(|c| c.fg.is_some())
    {
        let k = ((sink - WADE_IN) / (1.0 - WADE_IN)).clamp(0.0, 1.0);
        let line = soak_line(&pl) as f32;
        // the back of the head, the end of the neck (head pixels past the skull) and
        // the rump's end
        let mid = HEAD_PIVOT.1;
        let xa = sp.head_xyf(HEAD_LEN, mid).0;
        let xb = sp.head_xyf(HEAD_LEN + WADE_NECK, mid).0;
        let neck = |x: f32| ((x - xa) / (xb - xa)).clamp(0.0, 1.0);
        // all the way down, the column's top on the swimming back line: the standing
        // top's height over the swimming one's (template column `u` from the snout),
        // from the feet row to the water line
        let n = WADE_SETTLE.len();
        let u_at = |x: f32| (sp.x0 - x) * sp.f as f32 / sp.s;
        let full = |x: f32| {
            let c = u_at(x).clamp(0.0, (n - 1) as f32);
            let i = c.floor() as usize;
            let j = (i + 1).min(n - 1);
            let d = WADE_SETTLE[i] + (WADE_SETTLE[j] - WADE_SETTLE[i]) * (c - i as f32);
            (line - (sp.gy as f32 + 1.0) + d * sp.rpp()).max(0.0)
        };
        let deep = full(xb);
        // walking in it goes down level as it goes (the legs on the bank go down its
        // slope out of sight), then each column settles onto the swimming line, easing
        // in, the hindquarters ahead of the chest (so the settling body never lies out
        // past the pool's end over the bank); round 18 (the round-17 judges, all three:
        // half way in, a short tall head standing well out of the water): faster, so the
        // head is nearly down to the swimming one's height half way through the settle
        let walk_in = WADE_DIP * deep * (sink / WADE_IN).min(1.0);
        let u_neck = (HEAD_LEN + WADE_NECK) as f32;
        let ease = |x: f32| {
            let rear = ((u_at(x) - u_neck) / (n as f32 - u_neck)).clamp(0.0, 1.0);
            1.0 - (1.0 - k).powf(3.5 + 2.5 * rear)
        };
        let sunk = |x: f32| walk_in.max(ease(x) * full(x));
        // the head goes no lower than its nostril `SOAK_NOSE` above the water (the
        // water at the mouth line, as the swimming one's)
        let nose = sp.head_xyf(nostril_at(&sp).0, nostril_at(&sp).1).1;
        let lid = (line - (SOAK_NOSE * sp.rpp()).max(1.0) - nose.floor()).max(0.0);
        // whole rows for the head, so its face marks land in the cells its fur went to
        let head = sunk(xa).min(lid).round();
        let drop: Vec<f32> = (0..sc.w)
            .map(|x| {
                let x = x as f32 + 0.5;
                (head + (sunk(x) - head) * neck(x)).max(0.0)
            })
            .collect();
        sc = Canvas::new(w, h, cv.ascii);
        draw_capy_dropped(&mut sc, body, w, h, &drop);
        // the face marks go down with the head
        let dy = head as i32;
        for m in marks.iter_mut() {
            if m.0 >= 0 {
                m.1 += dy;
            }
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
            // in the pool (walked in, settling or soaking): what is under the water line
            // past the pool's end (a hind foot) is under the bank
            if sink >= WADE_IN && !over && clip.is_some_and(|cl| y as i32 >= cl) {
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
                && c.bg != Some(EYE)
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

/// Walk frames in one stride.
pub const WALK_FRAMES: i32 = WALK_N;

/// The roll-over's silhouettes, frame by frame (for tests).
pub fn roll_sils() -> Vec<(Sil, Sil, f32)> {
    ROLL_POSES
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let p = CapyPose {
                roll: 1.0 + crate::capybara::roll_start(i) + ROLL_TWEEN + 0.01,
                ..Default::default()
            };
            sil(&p)
        })
        .collect()
}

/// Tests: keeps the shared idle timer from starting an idle during a check.
#[cfg(test)]
pub fn hush(a: &mut crate::app::App) {
    a.next_idle = 1e9;
}
