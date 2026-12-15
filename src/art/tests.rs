use super::*;

fn squid_rows(w: u16, h: u16) -> (usize, usize, Vec<usize>) {
    let app = App::new(w, h, 7);
    let cv = render(&app, false);
    let mut rows = vec![];
    let (mut lo, mut hi) = (usize::MAX, 0);
    for y in 0..cv.h {
        let mut xs = vec![];
        for x in 0..cv.w {
            let c = cv.cells[y * cv.w + x];
            if matches!(c.fg, Some(MANTLE) | Some(ARM)) {
                xs.push(x);
            }
        }
        if !xs.is_empty() {
            lo = lo.min(y);
            hi = hi.max(y);
            rows.push(xs[0] + xs[xs.len() - 1]);
        }
    }
    (lo, hi, rows)
}

#[test]
fn fills_about_80_percent_and_centered() {
    for (w, h) in [(80u16, 24u16), (120, 40), (200, 60), (300, 80), (40, 12)] {
        let (lo, hi, sums) = squid_rows(w, h);
        let span = (hi - lo + 1) as f32 / h as f32;
        assert!((0.6..=0.92).contains(&span), "{w}x{h}: span {span}");
        let mid: i32 = sums.iter().map(|&s| s as i32).sum::<i32>() / sums.len() as i32;
        assert!(
            (mid - w as i32).abs() <= w as i32 / 3,
            "{w}x{h}: center {mid}"
        );
    }
}

fn ring_count(app: &App, ascii: bool) -> usize {
    let ch = if ascii { 'o' } else { '\u{25cb}' };
    let cv = render(app, ascii);
    cv.cells
        .iter()
        .filter(|c| c.ch == ch && c.fg.is_some_and(|f| f.2 > f.0))
        .count()
}

#[test]
fn blue_ringed_has_about_60_rings_and_flashes() {
    let mut app = App::new(120, 40, 7);
    app.init_color(7, false);
    let n = ring_count(&app, false);
    assert!((50..=70).contains(&n), "rings {n}");
    let small = App::new(80, 24, 7);
    let mut small = small;
    small.init_color(7, false);
    assert!(ring_count(&small, false) < n);
    let rc = |app: &App| {
        let cv = render(app, false);
        cv.cells
            .iter()
            .find(|c| c.ch == '\u{25cb}')
            .unwrap()
            .fg
            .unwrap()
    };
    let before = rc(&app);
    app.press(crate::app::Key::Pet);
    for _ in 0..8 {
        app.update(0.0625);
    }
    let after = rc(&app);
    assert!(
        after.2 > before.2 && after.0 < before.0,
        "{before:?} {after:?}"
    );
    app.mono = true;
    assert_eq!(ring_count(&app, false), 0);
}

#[test]
fn red_is_the_old_constants() {
    let p = PRESETS[0].1;
    assert_eq!(
        (p.mantle, p.arm, p.peach, p.flush),
        (
            (0xB5, 0x40, 0x1F),
            (0xD4, 0x52, 0x1E),
            (0xE8, 0xA0, 0x80),
            (0xFF, 0x5A, 0x2A)
        )
    );
}

#[test]
fn presets_are_shaded_and_distinct_in_256() {
    let lum = |c: Rgb| 0.3 * c.0 as f32 + 0.59 * c.1 as f32 + 0.11 * c.2 as f32;
    let mut seen = std::collections::HashSet::new();
    for (name, p) in PRESETS {
        assert!(lum(p.mantle) < lum(p.arm), "{name}");
        assert!(lum(p.peach) > lum(p.arm) + 15.0, "{name}");
        let sat = |c: Rgb| c.0.max(c.1).max(c.2) as i32 - c.0.min(c.1).min(c.2) as i32;
        assert!(sat(p.flush) >= sat(p.arm), "{name}");
        assert!(
            seen.insert((to_indexed(p.mantle), to_indexed(p.arm), to_indexed(p.peach))),
            "{name}"
        );
    }
}

#[test]
fn too_small_message() {
    let app = App::new(30, 10, 1);
    let cv = render(&app, false);
    assert!(cv.cells.iter().any(|c| c.ch == 'm'));
}

#[test]
fn ascii_mode_has_no_unicode() {
    let mut app = App::new(100, 30, 1);
    app.press(crate::app::Key::Pet);
    for _ in 0..20 {
        app.update(0.05);
    }
    let cv = render(&app, true);
    assert!(cv.cells.iter().all(|c| c.ch.is_ascii()));
}

/// (rx, ry) of the pre-9cec593 eyes.
fn old_eyes(g: &Geo) -> (i32, i32) {
    let ry = (((g.hh - 1) as f32 / 3.0).round() as i32).max(1);
    let rx = if g.hh <= 4 { 2 } else { g.hh - 1 };
    (rx, ry)
}
fn inset(hwh: f32, rx: i32, ry: i32) -> i32 {
    if ry == 1 {
        (hwh * 0.95).round() as i32
    } else {
        (hwh - rx as f32 * 0.4).round() as i32
    }
}
#[test]
fn clamp_leaves_normal_sizes_alone() {
    // (w, h, rx, ry, inset) of the pre-9cec593 eyes
    for (w, h, rx, ry, ins) in [
        (40, 40, 2, 1, 6),
        (80, 24, 2, 1, 8),
        (120, 40, 2, 1, 13),
        (200, 50, 5, 2, 15),
        (300, 80, 8, 3, 24),
    ] {
        let g = geo_s(w, h, 1.0);
        assert_eq!(old_eyes(&g), (rx, ry), "{w}x{h} old formula");
        let (rx2, ry2) = narrow_eye_clamp(g.hwh, rx, ry);
        assert_eq!((rx2, ry2), (rx, ry), "{w}x{h} clamp must not fire");
        assert_eq!(inset(g.hwh, rx2, ry2), ins, "{w}x{h} inset");
    }
}
#[test]
fn clamp_fits_two_eyes_in_a_narrow_head() {
    for (w, h) in [(40, 50), (40, 60), (40, 70), (45, 80), (40, 100), (60, 60)] {
        let g = geo_s(w, h, 1.0);
        let (rx, ry) = old_eyes(&g);
        let (rx2, ry2) = narrow_eye_clamp(g.hwh, rx, ry);
        assert!(rx2 < rx, "{w}x{h} clamp fires");
        assert!(
            (2 * rx2 + 1) as f32 <= 0.36 * (2.0 * g.hwh + 1.0),
            "{w}x{h} eye too big"
        );
        let i = inset(g.hwh, rx2, ry2);
        assert!(i - rx2 >= 1, "{w}x{h} eyes touch");
        // eye centre on the head (head half-width on the eye row, it narrows)
        let n = (g.hwh * (1.0 - 0.25 * (g.hh / 2) as f32 / g.hh as f32)).round() as i32;
        assert!(i <= n + 1, "{w}x{h} eye off the head");
        assert!(rx2 >= 1 && (1..=ry).contains(&ry2));
    }
}

/// Solo with a seed must render exactly as the build before visits existed.
#[test]
fn solo_seed_matches_old_build() {
    let mut app = App::new(120, 40, 42);
    let mut h: u64 = 1469598103934665603;
    for i in 0..(60 * 16) {
        app.update(1.0 / 16.0);
        if i % 8 == 0 {
            let cv = render(&app, false);
            for c in &cv.cells {
                let v = c.ch as u64
                    ^ c.fg.map_or(0, |f| {
                        ((f.0 as u64) << 16) | ((f.1 as u64) << 8) | f.2 as u64
                    }) << 8;
                h = (h ^ v).wrapping_mul(1099511628211);
            }
        }
    }
    assert_eq!(h, 5248091251924366442);
}

#[test]
fn mantle_scroll_wobbles_mantle() {
    let mut a = App::new(120, 40, 7);
    let base = render(&a, false);
    let g = geo_s(120, 40, 1.0);
    a.touch.ruffle = 1.0;
    a.touch.ruffle_lvl = 1.0;
    a.touch.ruffle_at = (60.0, (g.top + g.mh / 2) as f32);
    let r = render(&a, false);
    let rows = (g.top as usize)..((g.top + g.mh) as usize);
    assert!(
        rows.into_iter()
            .any(|y| (0..r.w).any(|x| r.cells[y * r.w + x].fg != base.cells[y * r.w + x].fg))
    );
}
