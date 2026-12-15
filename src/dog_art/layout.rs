use crate::art::Geo;

/// (feet row, top row of the fence). The dog's feet touch row `feet - 1`, the cat's paw
/// row in a same-size pane (`geo_cat`: top row 3, about 68% of the rows tall), so a dog and
/// a cat side by side sit level.
pub fn ground(w: u16, h: u16) -> (i32, i32) {
    let _ = w;
    let cat = (h as f32 * 0.68).round() as i32;
    let h = h as i32;
    let fh = if h < 20 { 2 } else { 4 };
    let fence_top = h - 2 - fh;
    let feet = (3 + cat).min(h - 3).max(5);
    (feet, fence_top)
}

/// Row of the back horizon (grass line, fence bottom, house/tree/bush feet): about 55% of
/// the pane, at least 3 rows above the dog's feet row.
pub fn horizon(w: u16, h: u16) -> i32 {
    let (feet, _) = ground(w, h);
    ((h as f32 * 0.55).round() as i32).min(feet - 3).max(3)
}

/// Seated dog: (width in columns, height in rows). Height follows the pane rows like the
/// cat's `geo_cat`; width follows the height but never more than a third of the pane.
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
    // the standing side view is scaled so it is roughly as tall as the seated dog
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

/// Scale the napping dog shrinks to while it walks into the doghouse (its head then fits
/// the small door).
pub const NAP_SCALE: f32 = 0.45;

/// Doghouse: (left column, width, wall height, roof height). A small prop at the far left,
/// about two thirds of the seated dog's height; its door is only as big as the shrunken
/// napping head needs.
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

/// Doghouse door: (left column, width, height). Its bottom row is the dog's feet row
/// `ground().0 - 1`; the top two rows are rounded.
pub fn door(w: u16, h: u16) -> (i32, i32, i32) {
    let (ww, _) = seat_dims(w, h, 1.0);
    let t = ((ww * 0.1).round() as i32).max(2);
    let (wn, hn) = seat_dims(w, h, NAP_SCALE);
    let dw = (0.9 * wn).ceil() as i32 + 1;
    let dh = (0.53 * hn).ceil() as i32 + 2;
    (1 + t, dw, dh)
}

/// Is cell (x, y) inside the door opening?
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

/// Rightmost column of the doghouse (roof overhang included).
pub fn house_right(w: u16, h: u16) -> i32 {
    let (x0, hw, _, _) = house(w, h);
    x0 + hw
}

/// Is cell (x, y) covered by the doghouse drawing (walls and roof, not the open door)?
/// Cells beside the roof are open sky, so a dog behind the house still shows there.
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

/// Roof row `r` (0 = eave): (left column, width).
pub(crate) fn roof_row(hw: i32, x0: i32, roof: i32, r: i32) -> (i32, i32) {
    let shrink = ((hw + 2) as f32 - 4.0) / roof as f32;
    let wd = ((hw + 2) as f32 - shrink * r as f32).round() as i32;
    (x0 - 1 + ((hw + 2) - wd) / 2, wd)
}

/// Column of the doghouse door.
pub fn door_x(w: u16, h: u16) -> f32 {
    let (dx0, dw, _) = door(w, h);
    dx0 as f32 + (dw - 1) as f32 / 2.0
}

/// Half the width of the seated dog as drawn (paws and haunches, without the tail).
pub fn seat_half(w: u16, h: u16) -> f32 {
    0.56 * seat_dims(w, h, 1.0).0
}

/// Tree: (trunk centre column, trunk width, crown centre row, crown radii in rows / cols).
/// The crown is about 0.8x the seated dog's height and tops the dog's head; it
/// starts right of the seated dog (tail and idle drift included).
pub(crate) fn tree(w: u16, h: u16) -> (i32, i32, f32, f32, f32) {
    let (ww, hh) = seat_dims(w, h, 1.0);
    let feet = horizon(w, h);
    let wi = w as i32;
    let tw = ((ww * 0.13).round() as i32).max(3);
    let tx = wi - 2 - tw / 2;
    let rv = 0.41 * hh;
    let bottom = (feet - 1) as f32 - 0.2 * hh;
    let ccy = bottom - rv;
    // clear of the seated dog: centre + drift + seated half + tail
    let dog_right = wi as f32 / 2.0 + idle_room(w, h) + 0.95 * ww;
    let ru = (1.2 * rv).min((tx as f32 - dog_right - 1.0).max(tw as f32 + 2.0));
    (tx, tw, ccy, rv, ru)
}

/// Leftmost column of the tree's crown.
pub fn tree_left(w: u16, h: u16) -> i32 {
    let (tx, _, _, _, ru) = tree(w, h);
    (tx as f32 - ru).floor() as i32
}

/// How far (columns) the idle drift may take the seated dog from the centre with no guest
/// (as `App::wander` with no guests).
pub(crate) fn idle_room(w: u16, h: u16) -> f32 {
    let g = geo_dog(w, h, 1.0);
    (w as f32 / 2.0 - g.maxw * 2.2).max(0.0)
}

/// Back fence: (top row, bottom row). Pickets are about 0.3 of the seated dog's height and
/// stand on the horizon line behind the dog.
pub(crate) fn fence(w: u16, h: u16) -> (i32, i32) {
    let (_, hh) = seat_dims(w, h, 1.0);
    let horizon = self::horizon(w, h);
    let fh = ((0.3 * hh).round() as i32).clamp(2, horizon);
    (horizon - fh, horizon - 1)
}

// ------------------------------------------------------------ the yard
