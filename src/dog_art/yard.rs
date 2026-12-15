use super::layout::{fence, house, idle_room, in_door, roof_row, tree};
use super::{
    CLOUD, FLOWER, FLOWER2, GRASS, GRASS_D, HOUSE, LEAF, LEAF2, ROOF, SUN, TRUNK, WOOD, WOOD_D,
    ground, horizon, seat_dims,
};
use crate::app::App;
use crate::art::{Canvas, Cell};
use crate::util::hash;

pub fn draw_yard(cv: &mut Canvas, app: &App) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    let (dfeet, _) = ground(app.w, app.h);
    let feet = horizon(app.w, app.h);
    let (ww, hh) = seat_dims(app.w, app.h, 1.0);
    let t = app.t;
    let (tx, tw, ccy, rv, ru) = tree(app.w, app.h);
    // sun: a disc with rays, in the sky between the dog and the tree, about 0.2 of the
    // seated height (5 rows at 120x40)
    let sr = (0.07 * hh).max(1.0);
    let head_right = w as f32 / 2.0 + idle_room(app.w, app.h) + 0.5 * ww;
    let sx = (head_right + tx as f32 - ru) / 2.0;
    let sy = sr + 1.0;
    for y in 0..=((sy + sr).ceil() as i32) {
        for x in ((sx - sr * 2.0 - 1.0) as i32)..=((sx + sr * 2.0 + 1.0) as i32) {
            let (dx, dy) = ((x as f32 - sx) / 2.0, y as f32 - sy);
            let d = (dx * dx + dy * dy).sqrt();
            if d <= sr {
                cv.put(x, y, if d <= sr * 0.6 { '@' } else { '\u{2588}' }, SUN);
            }
        }
    }
    // eight rays, each two cells long
    for (ux, uy, ch) in [
        (1.0, 0.0, '-'),
        (-1.0, 0.0, '-'),
        (0.0, 1.0, '|'),
        (0.0, -1.0, '|'),
        (0.7, -0.7, '/'),
        (-0.7, 0.7, '/'),
        (0.7, 0.7, '\\'),
        (-0.7, -0.7, '\\'),
    ] {
        for r in [sr + 0.8, sr + 1.6] {
            let x = (sx + ux * r * 2.0).round() as i32;
            let y = (sy + uy * r).round() as i32;
            cv.put(x, y, ch, SUN);
        }
    }
    // clouds drifting across the sky, about twice as wide as before
    let cl = (0.55 * ww).round().clamp(10.0, 32.0) as i32;
    for (i, row) in [(0, 2), (1, 5)] {
        let span = w as f32 + cl as f32 * 2.0;
        let cx =
            ((t * (1.1 - 0.3 * i as f32) + w as f32 * (0.2 + 0.5 * i as f32)) % span) as i32 - cl;
        let top: String = format!(" .{}. ", "-~".repeat(((cl - 4) / 2).max(1) as usize));
        let bot: String = format!("({})", "_".repeat((cl - 2).max(1) as usize));
        cv.text(
            cx + 1,
            row,
            &format!("({})", " ".repeat((cl - 4).max(1) as usize)),
            CLOUD,
        );
        cv.text(cx, row - 1, &top, CLOUD);
        cv.text(cx, row + 1, &bot, CLOUD);
    }
    // back fence on the horizon, behind everything in the yard
    let horizon = feet;
    let (ftop, fbot) = fence(app.w, app.h);
    let fh = fbot - ftop + 1;
    for y in ftop..=fbot {
        for x in 0..w {
            let board = x % 4 < 2;
            let rail = y == ftop + fh / 4 + 1 || y == fbot - fh / 4;
            if board {
                let ch = if y == ftop { '^' } else { '\u{2588}' };
                cv.put(x, y, ch, if x % 4 == 0 { WOOD } else { WOOD_D });
            } else if rail {
                cv.put(x, y, '=', WOOD_D);
            }
        }
    }
    // grass: a horizon line, then tufts down to just above the message row
    for x in 0..w {
        cv.put(x, horizon, '\u{2591}', GRASS_D);
    }
    for y in (horizon + 1)..(h - 2) {
        for x in 0..w {
            let k = hash(x, y, 0);
            let ch = match k % 13 {
                0 => '"',
                1 => ',',
                2 => '\'',
                3 => '`',
                _ => continue,
            };
            let c = if k % 5 < 2 { GRASS } else { GRASS_D };
            cv.put(x, y, ch, c);
        }
    }
    // shadow under the seated dog: darker, denser tufts one row high at the paw row
    {
        let cx = w / 2 + app.dog_dx() as i32;
        let half = (0.5 * ww) as i32;
        for x in (cx - half)..=(cx + half) {
            let k = hash(x + 77, dfeet, 0);
            cv.put(
                x,
                dfeet - 1,
                if k.is_multiple_of(3) { '"' } else { ',' },
                GRASS_D,
            );
        }
    }
    // tree on the right
    for y in (ccy as i32).max(0)..(feet - 1) {
        for x in 0..tw {
            cv.put(tx - tw / 2 + x, y, '\u{2588}', TRUNK);
        }
    }
    cv.text(tx - tw / 2 - 1, feet - 2, "/", TRUNK);
    cv.text(tx - tw / 2 + tw, feet - 2, "\\", TRUNK);
    for y in ((ccy - rv).floor() as i32).max(0)..=((ccy + rv).ceil() as i32) {
        let dy = (y as f32 - ccy) / rv;
        if dy.abs() > 1.0 {
            continue;
        }
        let half = ru * (1.0 - dy * dy).sqrt();
        for x in ((tx as f32 - half).round() as i32)..=((tx as f32 + half).round() as i32) {
            let k = hash(x, y, 0);
            let (ch, c) = match k % 4 {
                0 => ('@', LEAF2),
                1 => ('#', LEAF),
                2 => ('\u{2593}', LEAF),
                _ => ('\u{2588}', LEAF),
            };
            cv.put(x, y, ch, c);
        }
    }
    // a flowering bush at the foot of the tree, on the dog's side
    let br = (0.3 * hh).max(2.0);
    let bu = (br * 2.4)
        .min((tx - tw / 2) as f32 - (w as f32 / 2.0 + 0.6 * ww))
        .max(br);
    let bx = (tx - tw / 2) as f32 - bu * 0.55;
    let by = (feet - 1) as f32;
    for y in ((by - br).floor() as i32)..=(feet - 1) {
        let dy = (y as f32 - by) / br;
        if dy.abs() > 1.0 {
            continue;
        }
        let half = bu * (1.0 - dy * dy).sqrt();
        for x in ((bx - half).round() as i32)..=((bx + half).round() as i32) {
            let k = hash(x + 911, y, 0);
            let (ch, c) = match k % 9 {
                0 => ('*', FLOWER),
                1 => ('o', FLOWER2),
                2 | 3 => ('#', LEAF),
                4 => ('@', LEAF2),
                _ => ('\u{2593}', LEAF),
            };
            cv.put(x, y, ch, c);
        }
    }
    // doghouse on the left
    let (x0, hw, wall, roof) = house(app.w, app.h);
    let base = feet - 1;
    for y in (base - wall + 1)..=base {
        for x in x0..(x0 + hw) {
            // board seams, kept off the door's rounded corners
            let plank = (x - x0) % 4 == 3
                && !in_door(app.w, app.h, x - 1, y)
                && !in_door(app.w, app.h, x + 1, y);
            cv.put(
                x,
                y,
                if plank { '|' } else { '\u{2588}' },
                if plank { WOOD_D } else { HOUSE },
            );
        }
    }
    for r in 0..roof {
        let (xs, wd) = roof_row(hw, x0, roof, r);
        let y = base - wall - r;
        for x in xs..(xs + wd) {
            cv.put(x, y, '\u{2593}', ROOF);
        }
    }
    for y in (base - wall + 1)..=base {
        for x in x0..(x0 + hw) {
            if in_door(app.w, app.h, x, y) {
                let (xx, yy) = (x as usize, y as usize);
                if xx < cv.w && yy < cv.h {
                    cv.cells[yy * cv.w + xx] = Cell {
                        ch: ' ',
                        fg: None,
                        bg: None,
                    };
                }
            }
        }
    }
}

// ------------------------------------------------------------ the dog
