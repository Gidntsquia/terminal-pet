//! Paints the sampled capybara and what it wears.
use super::coat::{
    EYE_GLINT, LIE_DRY, cut_px, fur_bits, fur_px, lying, muzzle_grey, put_feature, ramp, sandy,
    wet_fur,
};
use super::sprite::{ear_flick, top_in};
use super::template::{EYE_AT, eye_at, nostril_at};
use super::{
    EYE, FLUSH, GRASS, MUD_D, NOSE, RIND, Sprite, TINT, YUZU, feet_row, g, is_block, sextant,
    tones, variant,
};
use crate::art::{Body, Canvas, Cell, Rgb, lerp};
use crate::capybara::Extra;
use crate::capybara_frames::{CHEEK_AT, EAR_AT, HEAD_LEN, JAW, MOUTH_AT, MUZZLE};
use crate::util::{hash, shade};

pub(crate) fn draw_sprite(sc: &mut Canvas, body: &Body, w: u16, h: u16, coat0: Rgb, drop: &[f32]) {
    let v = variant(body.breed);
    let p = &body.cpose;
    let mut sp = Sprite::new(body, w, h);
    sp.drop = drop.to_vec();
    let dim = 0.12 * p.flop;
    let night = (0x10, 0x10, 0x18);
    let wet = p.sink.clamp(0.0, 1.0);
    let dry = LIE_DRY * lying(p);
    let tone = tones(coat0, v).map(|c| lerp(wet_fur(lerp(c, sandy(c), dry), wet), night, dim));
    let back_c = tone[1];
    let belly_c = tone[3];
    let dark_c = shade(lerp(back_c, v.dark, 0.7), -0.4, TINT);
    let leg_c = lerp(tone[0], lerp(v.dark, night, 0.5), 0.8);
    let speck = v.speck.map(|sp| {
        if sc.ascii || is_block(sp) {
            sp
        } else {
            '\u{2592}'
        }
    });
    let fill = v.fill;
    let (x0, x1, y0, y1) = sp.bounds();
    let (xa, xb) = (x0.max(0), x1.min(sc.w as i32 - 1));
    let (ya, yb) = (y0.max(0), y1.min(sc.h as i32 - 1));
    let eye_cell = sp.head_xy(eye_at(&sp).0, eye_at(&sp).1);
    for y in ya..=yb {
        for x in xa..=xb {
            let (bits, m, grey) = sp.sample(x, y);
            if bits == 0 {
                continue;
            }
            let (u, w) = sp.uv(x as f32 + 0.5, y as f32 + 0.5);
            let mut m = m.unwrap_or(4.5);
            if u < MUZZLE && w < JAW {
                m = m.min(6.75);
            }
            let col = ramp(m, &tone, leg_c);
            let col = if grey > 0.0 {
                lerp(col, muzzle_grey(col), grey)
            } else {
                col
            };
            let full = bits == 63;
            let ch = if sc.ascii {
                if full { fill } else { '\u{2593}' }
            } else {
                if full { fill } else { sextant(bits) }
            };
            let inner = full
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .all(|&(a, b)| sp.sample(x + a, y + b).0 == 63);
            let (ch, col) = match speck {
                Some(s)
                    if inner
                        && hash(x, y, 0).is_multiple_of(7)
                        && ((x - eye_cell.0).abs() > 2 || (y - eye_cell.1).abs() > 1) =>
                {
                    (s, shade(col, -0.15, TINT))
                }
                _ => (ch, col),
            };
            sc.put(x, y, ch, col);
        }
    }
    if p.head_down > 0.5 {
        let (x, y) = sp.head_xy(-1, JAW);
        sc.put(x, y.min(feet_row(w, h)), g(sc, '\u{2584}', ','), GRASS);
    }
    let wig = p.nose > 0.0 && ((body.t * 18.0) as i32) % 2 == 0;
    let (nu, nv) = nostril_at(&sp);
    let nv = nv + if wig { 3 } else { 0 };
    let (nx, ny) = sp.head_xy(nu, nv);
    let in_pane = nx >= 0 && ny >= 0 && nx < sc.w as i32 && ny < sc.h as i32;
    if !sp.ears_show() {
    } else if !sc.ascii && in_pane {
        let (fx, fy) = sp.head_xyf(nu, nv);
        let mut px0 = (fx * 2.0 - 1.0).round() as i32;
        let mut py = (fy * 3.0 - 0.5).round() as i32;
        let back = if sp.f < 0 { 1 } else { -1 };
        let front = |x: i32| if back > 0 { x - 1 } else { x + 2 };
        'spot: for dy in 0..3 {
            for dx in 0..3 {
                let (x, y) = (px0 + back * dx, py + dy);
                if (x..x + 2).all(|px| fur_px(sc, px, y) && fur_px(sc, px, y - 1))
                    && fur_px(sc, front(x), y)
                {
                    (px0, py) = (x, y);
                    break 'spot;
                }
            }
        }
        let pxs: Vec<i32> = if p.sink > 0.5 {
            vec![if sp.f < 0 { px0 } else { px0 + 1 }]
        } else {
            vec![px0, px0 + 1]
        };
        for _ in 0..2 {
            if pxs.iter().all(|&px| fur_px(sc, px, py - 1)) {
                break;
            }
            py += 1;
        }
        for px in pxs {
            let (x, y) = (px.div_euclid(2), py.div_euclid(3));
            if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
                continue;
            }
            let i = y as usize * sc.w + x as usize;
            let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
            if let (Some(fur), Some(_)) = (fur_bits(sc.cells[i].ch), sc.cells[i].fg) {
                let left = fur & !bit;
                if left != 0 {
                    sc.cells[i].ch = sextant(left);
                }
            }
        }
    } else {
        put_feature(sc, nx, ny, g(sc, '\u{2584}', '.'), NOSE);
    }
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
        && sp.ears_show()
    {
        let i = ey as usize * sc.w + ex as usize;
        match sc.cells[i].fg {
            Some(fur) if !sc.ascii => {
                sc.cells[i].fg = Some(lerp(fur, dark_c, 0.55));
            }
            _ => put_feature(sc, ex, ey, '\u{2588}', dark_c),
        }
    }
    let closed = body.closed || body.blink || p.asleep || p.bliss || p.yawn > 0.3;
    let (ex, ey) = sp.head_xy(eye_at(&sp).0, eye_at(&sp).1);
    let size = sp.tone_k().round().max(1.0) as i32;
    let wide = size;
    let rows = if closed { 1 } else { size };
    let lid = lerp(back_c, EYE, 0.55);
    if !closed && !sc.ascii {
        let (fx, fy) = sp.head_xyf(eye_at(&sp).0, eye_at(&sp).1);
        let (sw, sh) = (2 * size, 2 * size);
        let px0 = (fx * 2.0 - sw as f32 / 2.0).round() as i32;
        let mut py0 = (fy * 3.0 - sh as f32 / 2.0).round() as i32;
        let flip = sp.flipped();
        let furry = |px: i32, py: i32| {
            if flip {
                let low = py + sh - 1;
                fur_px(sc, px, low + 1)
                    && fur_px(sc, px, low)
                    && (0..2)
                        .any(|k| fur_px(sc, px.div_euclid(2) * 2 + k, low.div_euclid(3) * 3 + 3))
            } else {
                fur_px(sc, px, py - 1)
                    && fur_px(sc, px, py)
                    && (0..2)
                        .any(|k| fur_px(sc, px.div_euclid(2) * 2 + k, py.div_euclid(3) * 3 - 1))
            }
        };
        for _ in 0..3 {
            if (px0..px0 + sw).all(|px| furry(px, py0)) {
                break;
            }
            py0 += if flip { -1 } else { 1 };
        }
        let mut cells: Vec<((i32, i32), u8)> = Vec::new();
        for px in px0..px0 + sw {
            for py in py0..py0 + sh {
                let key = (px.div_euclid(2), py.div_euclid(3));
                let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
                match cells.iter_mut().find(|c| c.0 == key) {
                    Some(c) => c.1 |= bit,
                    None => cells.push((key, bit)),
                }
            }
        }
        for &((x, y), eye) in &cells {
            if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
                continue;
            }
            let i = y as usize * sc.w + x as usize;
            let Some(fur) = fur_bits(sc.cells[i].ch) else {
                continue;
            };
            if sc.cells[i].fg.is_none() {
                continue;
            }
            let left = fur & !eye;
            if left == 0 {
                sc.cells[i] = Cell {
                    ch: ' ',
                    fg: Some(EYE),
                    bg: None,
                };
            } else {
                sc.cells[i].ch = sextant(left);
                if p.sink > 0.0 {
                    sc.cells[i].bg = Some(EYE);
                }
            }
        }
        let luma = |c: Rgb| 0.299 * c.0 as f32 + 0.587 * c.1 as f32 + 0.114 * c.2 as f32;
        if luma(v.coat) < 80.0 {
            let ahead = if sp.f < 0 { px0 + sw } else { px0 - 1 };
            let behind = if sp.f < 0 { px0 - 1 } else { px0 + sw };
            let spots = [
                (ahead, py0),
                (ahead, py0 + sh - 1),
                (behind, py0),
                (behind, py0 + sh - 1),
                (px0, py0 + sh),
                (px0 + sw - 1, py0 + sh),
            ];
            for (px, py) in spots {
                let key = (px.div_euclid(2), py.div_euclid(3));
                if cells.iter().any(|c| c.0 == key) || !fur_px(sc, px, py) {
                    continue;
                }
                let i = key.1 as usize * sc.w + key.0 as usize;
                let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
                let left = fur_bits(sc.cells[i].ch).unwrap_or(63) & !bit;
                if left == 0 {
                    continue;
                }
                sc.cells[i].ch = sextant(left);
                sc.cells[i].bg = Some(EYE_GLINT);
                break;
            }
        }
    } else if closed && !sc.ascii {
        let (fx, fy) = sp.head_xyf(eye_at(&sp).0, eye_at(&sp).1);
        let px0 = (fx * 2.0 - 2.0).round() as i32;
        let mut py0 = (fy * 3.0 - 0.5).round() as i32;
        let arc = [(0, 0), (1, 0), (2, 0), (3, 0)];
        let flip = sp.flipped();
        let side = if flip { 1 } else { -1 };
        for _ in 0..2 {
            if arc
                .iter()
                .all(|&(dx, dy)| fur_px(sc, px0 + dx, py0 + dy + side))
            {
                break;
            }
            py0 -= side;
        }
        for (dx, dy) in arc {
            let (px, py) = (px0 + dx, py0 + dy);
            let (x, y) = (px.div_euclid(2), py.div_euclid(3));
            if x < 0 || y < 0 || x >= sc.w as i32 || y >= sc.h as i32 {
                continue;
            }
            let i = y as usize * sc.w + x as usize;
            let bit = 1u8 << (py.rem_euclid(3) * 2 + px.rem_euclid(2));
            if let (Some(fur), Some(_)) = (fur_bits(sc.cells[i].ch), sc.cells[i].fg) {
                let left = fur & !bit;
                sc.cells[i].ch = if left == 0 { ' ' } else { sextant(left) };
                if p.sink > 0.0 {
                    sc.cells[i].bg = Some(EYE);
                }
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
    if sp.open && !sc.ascii {
        let (cx, cy) = sp.head_xyf(MOUTH_AT.0, MOUTH_AT.1);
        let (lx, ly) = sp.head_xyf(MOUTH_AT.0 - 9, MOUTH_AT.1);
        let (cx, cy, lx, ly) = (cx * 2.0, cy * 3.0, lx * 2.0, ly * 3.0);
        let n = ((lx - cx).abs().max((ly - cy).abs()).ceil() as i32).max(1);
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let px = (cx + (lx - cx) * t).floor() as i32;
            let py = (cy + (ly - cy) * t).floor() as i32;
            for dy in 0..1 + i32::from(t > 0.5) {
                cut_px(sc, px, py + dy);
            }
        }
    } else if sp.open {
        let (mx, my) = sp.head_xy(MOUTH_AT.0, MOUTH_AT.1);
        put_feature(sc, mx, my, g(sc, '\u{2588}', 'o'), shade(NOSE, 0.1, TINT));
    }
    if body.blush > 0.2 {
        let (bx, by) = sp.head_xy(CHEEK_AT.0, CHEEK_AT.1);
        put_feature(sc, bx, by, '\u{2588}', FLUSH);
    }
    draw_sprite_extra(sc, body, &sp, (ex, ey), (y0, y1));
}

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
    let top = |sc: &Canvas, u: i32, room: i32| {
        let (x, y) = sp.head_xy(u, 9);
        (x, top_in(sc, x, rows.0, y).unwrap_or(y).max(room))
    };
    let cols = |a: i32, b: i32| {
        let (xa, _) = sp.head_xy(a, 9);
        let (xb, _) = sp.head_xy(b, 9);
        xa.min(xb)..=xa.max(xb)
    };
    match v.extra {
        Extra::None => {}
        Extra::Glasses => {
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
            let (x, y) = top(sc, 20, 2);
            let n = if big { 1 } else { 0 };
            for dx in -n..=n {
                sc.put(x + dx, y - 1, g(sc, '\u{2588}', '@'), YUZU);
            }
            sc.put(x, y - 2, up(sc, '\''), RIND);
        }
        Extra::Hat => {
            let straw = (0xE8, 0xC8, 0x70);
            let (_, y) = top(sc, 22, if big { 3 } else { 2 });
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
            let (x, y) = top(sc, 28, 1);
            sc.put(x - 1, y - 1, g(sc, '\u{2588}', '>'), pink);
            sc.put(x, y - 1, up(sc, 'o'), shade(pink, -0.3, TINT));
            sc.put(x + 1, y - 1, g(sc, '\u{2588}', '<'), pink);
        }
        Extra::Crown => {
            let (_, y) = top(sc, 22, 1);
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

pub fn mud_flecks(sc: &mut Canvas, k: f32) {
    if k <= 0.0 {
        return;
    }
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
            let hsh = hash(x * 3 + 1, y * 5 + 2, 0);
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
