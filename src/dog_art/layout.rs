//! Where the ground, the doghouse, the tree and the fence sit in a pane.
use crate::art::Geo;

pub fn ground(w: u16, h: u16) -> (i32, i32) {
    let _ = w;
    let cat = (h as f32 * 0.68).round() as i32;
    let h = h as i32;
    let fh = if h < 20 { 2 } else { 4 };
    let fence_top = h - 2 - fh;
    let feet = (3 + cat).min(h - 3).max(5);
    (feet, fence_top)
}

pub fn horizon(w: u16, h: u16) -> i32 {
    let (feet, _) = ground(w, h);
    ((h as f32 * 0.55).round() as i32).min(feet - 3).max(3)
}

pub fn seat_dims(w: u16, h: u16, scale: f32) -> (f32, f32) {
    let feet = ground(w, h).0;
    let frac = 0.70 + 0.11 * ((38.0 - h as f32) / 10.0).clamp(0.0, 1.0);
    let hh = ((h as f32 * frac * scale).round() as i32).clamp(6, (feet - 2).max(6)) as f32;
    let wide = 1.2 + 0.3 * ((40.0 - h as f32) / 18.0).clamp(0.0, 1.0);
    let ww = (hh * wide).min(w as f32 * 0.45).max(8.0);
    (ww, hh)
}

pub fn geo_dog(w: u16, h: u16, scale: f32) -> Geo {
    let (feet, _) = ground(w, h);
    let (_, total) = seat_dims(w, h, scale);
    let stand = (1.5 * total).min(w as f32 * 0.6).max(8.0);
    let total = total as i32;
    let mh = (total as f32 * 0.35).round() as i32;
    let hh = (total as f32 * 0.30).round() as i32;
    let maxw = stand / 1.6;
    Geo {
        cx: w as i32 / 2,
        top: feet - total,
        mh,
        hh,
        al: (total - mh - hh).max(1),
        maxw,
        hwh: maxw * 0.7,
    }
}

pub const NAP_SCALE: f32 = 0.45;

pub(crate) fn house(w: u16, h: u16) -> (i32, i32, i32, i32) {
    let (ww, hh) = seat_dims(w, h, 1.0);
    let t = ((ww * 0.1).round() as i32).max(2);
    let (_, dw, dh) = door(w, h);
    let hw = dw + 2 * t;
    let total = ((hh * 0.6).round() as i32).max(6);
    let roof = ((hw as f32 * 0.14).round() as i32).clamp(2, 10);
    let wall = (total - roof).max(dh + 2);
    (1, hw, wall, roof)
}

pub fn door(w: u16, h: u16) -> (i32, i32, i32) {
    let (ww, _) = seat_dims(w, h, 1.0);
    let t = ((ww * 0.1).round() as i32).max(2);
    let (wn, hn) = seat_dims(w, h, NAP_SCALE);
    let dw = (0.9 * wn).ceil() as i32 + 1;
    let dh = (0.53 * hn).ceil() as i32 + 2;
    (1 + t, dw, dh)
}

pub(crate) fn in_door(w: u16, h: u16, x: i32, y: i32) -> bool {
    let (dx0, dw, dh) = door(w, h);
    let base = horizon(w, h) - 1;
    let i = base - y;
    if !(0..dh).contains(&i) {
        return false;
    }
    let inset = (i - (dh - 3)).max(0);
    (dx0 + inset..dx0 + dw - inset).contains(&x)
}

pub fn house_right(w: u16, h: u16) -> i32 {
    let (x0, hw, _, _) = house(w, h);
    x0 + hw
}

pub(crate) fn house_covers(w: u16, h: u16, x: i32, y: i32) -> bool {
    let (x0, hw, wall, roof) = house(w, h);
    let base = horizon(w, h) - 1;
    if y > base {
        return false;
    }
    if y > base - wall {
        return (x0..x0 + hw).contains(&x) && !in_door(w, h, x, y);
    }
    let r = base - wall - y;
    if r >= roof {
        return false;
    }
    let (xs, wd) = roof_row(hw, x0, roof, r);
    (xs..xs + wd).contains(&x)
}

pub(crate) fn roof_row(hw: i32, x0: i32, roof: i32, r: i32) -> (i32, i32) {
    let shrink = ((hw + 2) as f32 - 4.0) / roof as f32;
    let wd = ((hw + 2) as f32 - shrink * r as f32).round() as i32;
    (x0 - 1 + ((hw + 2) - wd) / 2, wd)
}

pub fn door_x(w: u16, h: u16) -> f32 {
    let (dx0, dw, _) = door(w, h);
    dx0 as f32 + (dw - 1) as f32 / 2.0
}

pub fn seat_half(w: u16, h: u16) -> f32 {
    0.56 * seat_dims(w, h, 1.0).0
}

pub(crate) fn tree(w: u16, h: u16) -> (i32, i32, f32, f32, f32) {
    let (ww, hh) = seat_dims(w, h, 1.0);
    let feet = horizon(w, h);
    let wi = w as i32;
    let tw = ((ww * 0.13).round() as i32).max(3);
    let tx = wi - 2 - tw / 2;
    let rv = 0.41 * hh;
    let bottom = (feet - 1) as f32 - 0.2 * hh;
    let ccy = bottom - rv;
    let dog_right = wi as f32 / 2.0 + idle_room(w, h) + 0.95 * ww;
    let ru = (1.2 * rv).min((tx as f32 - dog_right - 1.0).max(tw as f32 + 2.0));
    (tx, tw, ccy, rv, ru)
}

pub fn tree_left(w: u16, h: u16) -> i32 {
    let (tx, _, _, _, ru) = tree(w, h);
    (tx as f32 - ru).floor() as i32
}

pub(crate) fn idle_room(w: u16, h: u16) -> f32 {
    let g = geo_dog(w, h, 1.0);
    (w as f32 / 2.0 - g.maxw * 2.2).max(0.0)
}

pub(crate) fn fence(w: u16, h: u16) -> (i32, i32) {
    let (_, hh) = seat_dims(w, h, 1.0);
    let horizon = self::horizon(w, h);
    let fh = ((0.3 * hh).round() as i32).clamp(2, horizon);
    (horizon - fh, horizon - 1)
}
