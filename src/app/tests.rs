use super::*;

#[test]
fn drift_is_mostly_still_with_short_bursts() {
    let mut a = App::new(120, 40, 3);
    let (mut moving, mut bursts, mut last) = (0, 0, a.wander());
    let mut was = false;
    for _ in 0..(300 * 16) {
        a.update(0.0625);
        let w = a.wander();
        let m = (w - last).abs() > 1e-4;
        moving += m as usize;
        bursts += (m && !was) as usize;
        was = m;
        last = w;
    }
    assert!(moving < 300 * 16 / 5, "moving {moving}");
    assert!((5..=30).contains(&bursts), "bursts {bursts}");
}

#[test]
fn color_parsing() {
    assert_eq!(parse_color("red"), Some(ColorChoice::Preset(0)));
    assert_eq!(parse_color("Blue-Ringed"), Some(ColorChoice::Preset(7)));
    assert_eq!(parse_color("RANDOM"), Some(ColorChoice::Random));
    assert_eq!(parse_color("teal"), None);
    assert_eq!(parse_color(""), None);
}

#[test]
fn random_is_deterministic_and_varies() {
    assert_eq!(random_preset(42), random_preset(42));
    let set: std::collections::HashSet<_> = (1..12).map(random_preset).collect();
    assert!(set.len() > 3);
}

#[test]
fn c_cycles_with_fade_and_wraps() {
    let mut a = App::new(80, 24, 1);
    a.next_color();
    assert_eq!(a.cmsg.as_ref().unwrap().0, "purple!");
    a.update(0.25);
    let mid = a.palette();
    assert!(mid != PRESETS[0].1 && mid != PRESETS[1].1);
    for _ in 0..7 {
        a.next_color();
    }
    a.update(0.6);
    assert_eq!(a.palette(), PRESETS[0].1);
    a.update(2.1);
    assert!(a.cmsg.is_none());
}

#[test]
fn keys_start_reactions_and_return_to_idle() {
    let mut a = App::new(80, 24, 1);
    for (k, msg) in [
        (Key::Feed, "Yum!"),
        (Key::Pet, "Blub blub \u{2665}"),
        (Key::Play, "Wheee!"),
    ] {
        assert!(a.press(k));
        assert_eq!(a.msg, Some(msg));
        assert!(a.any_react());
        for _ in 0..(12 * 16) {
            a.update(0.0625);
        }
        assert!(!a.any_react());
        assert_eq!(a.state, State::Idle);
        assert_eq!(a.msg, None);
    }
}

#[test]
fn restart_during_animation_never_panics() {
    let mut a = App::new(80, 24, 2);
    for i in 0..500 {
        a.press([Key::Feed, Key::Pet, Key::Play][i % 3]);
        a.update(0.03);
    }
}

#[test]
fn idle_behavior_within_30s() {
    let mut a = App::new(80, 24, 3);
    let mut seen = false;
    for _ in 0..(30 * 16) {
        a.update(1.0 / 16.0);
        seen |= matches!(a.state, State::IdleBehavior(_));
    }
    assert!(seen);
}

#[test]
fn bubbles_rise_and_leave() {
    let mut a = App::new(80, 24, 4);
    for _ in 0..800 {
        a.update(0.0625);
    }
    assert!(a.bubbles.len() <= 40);
    assert!(a.bubbles.iter().all(|b| b.y >= -1.0));
}

#[test]
fn presses_stack_extend_and_cap() {
    let mut a = App::new(80, 24, 7);
    assert!(a.press(Key::Feed));
    let d1 = a.feed.dur;
    assert!(a.press(Key::Pet));
    assert!(a.press(Key::Play));
    assert!(a.feed.on && a.pet.on && a.play.on, "reactions run together");
    assert!(a.press(Key::Feed));
    assert!(
        (a.feed.dur - d1 - EXTEND).abs() < 1e-4,
        "repeat extends ~1 s"
    );
    assert_eq!(a.fish.len(), 2);
    let hearts = a.hearts.len();
    a.press(Key::Pet);
    assert!(a.hearts.len() > hearts);
    // 5 counted per key per 3 s; the 6th is silently ignored.
    let mut b = App::new(80, 24, 8);
    let n = (0..10).filter(|_| b.press(Key::Feed)).count();
    assert_eq!(n, 5);
    assert_eq!(b.fish.len(), 5);
    for _ in 0..(3.2 * 16.0) as usize {
        b.update(0.0625);
    }
    assert!(b.press(Key::Feed), "counts again after the window");
    // The feelings line shows the latest counted press.
    let mut c = App::new(80, 24, 9);
    c.press(Key::Feed);
    c.press(Key::Pet);
    assert_eq!(c.msg, Some(Key::Pet.msg()));
    c.press(Key::Play);
    assert_eq!(c.msg, Some(Key::Play.msg()));
}

/// Draw a frame so the hit mask is current; returns a squid cell and a water cell.
fn framed(a: &mut App) -> ((u16, u16), (u16, u16)) {
    let cv = crate::art::render(a, false);
    a.set_hit(cv.owner.clone());
    let w = a.w as usize;
    let sq = cv
        .owner
        .iter()
        .position(|&o| o != crate::art::NONE)
        .unwrap();
    // the head row: middle of the widest squid span
    let row = (a.geo().top + a.geo().mh + 1) as usize;
    let xs: Vec<usize> = (0..w)
        .filter(|&x| cv.owner[row * w + x] != crate::art::NONE)
        .collect();
    let _ = sq;
    let mid = xs[xs.len() / 2];
    ((mid as u16, row as u16), (1, 1))
}

#[test]
fn misses_do_nothing() {
    let mut a = App::new(120, 40, 1);
    let (_, water) = framed(&mut a);
    a.pointer(Ptr::Down, water.0, water.1);
    a.pointer(Ptr::Up, water.0, water.1);
    a.pointer(Ptr::Scroll, water.0, water.1);
    a.pointer(Ptr::Down, water.0, water.1);
    a.pointer(Ptr::Drag, water.0 + 1, water.1);
    a.pointer(Ptr::Up, water.0 + 1, water.1);
    assert!(a.msg.is_none() && a.hearts.is_empty() && !a.pet.on);
    assert_eq!(a.touch.boop, 0.0);
}

#[test]
fn click_boops() {
    let mut a = App::new(120, 40, 1);
    let (sq, _) = framed(&mut a);
    a.pointer(Ptr::Down, sq.0, sq.1);
    assert!(a.msg.is_none());
    a.pointer(Ptr::Up, sq.0, sq.1);
    assert_eq!(a.msg, Some("Boop!"));
    assert_eq!(a.hearts.len(), 1);
    let y0 = a.offset().1;
    a.update(0.2);
    assert!(a.offset().1 > y0 + 1.0);
    a.update(0.3);
    assert_eq!(a.touch.dy(), 0.0);
    assert!(!a.pet.on);
}

#[test]
fn drag_strokes_and_eases_back() {
    let mut a = App::new(120, 40, 1);
    let (sq, _) = framed(&mut a);
    a.pointer(Ptr::Down, sq.0, sq.1);
    for i in 1..=10 {
        a.pointer(Ptr::Drag, sq.0 + i, sq.1);
        a.update(0.06);
    }
    assert!(a.hearts.len() >= 4, "{}", a.hearts.len());
    assert_eq!(a.msg, Some("Blub blub \u{2665}"));
    assert!(a.eyes_closed() && a.blush() > 0.0);
    assert!(a.touch.touch > 0.5 && a.touch.lean() != 0.0);
    a.pointer(Ptr::Up, sq.0 + 10, sq.1);
    let n = a.hearts.len();
    for _ in 0..20 {
        a.update(0.06);
    }
    assert!(!a.pet.on && a.touch.touch == 0.0);
    assert!(a.hearts.len() <= n);
    assert!(a.hearts.is_empty());
}

#[test]
fn drag_off_squid_stops_and_entry_starts() {
    let mut a = App::new(120, 40, 1);
    let (sq, water) = framed(&mut a);
    a.pointer(Ptr::Down, water.0, water.1);
    a.pointer(Ptr::Drag, water.0 + 1, water.1);
    assert!(a.hearts.is_empty());
    a.pointer(Ptr::Drag, sq.0, sq.1);
    assert!(!a.hearts.is_empty() && a.touch.held);
    a.pointer(Ptr::Drag, water.0, water.1);
    assert!(!a.touch.held);
}

#[test]
fn scroll_ruffles_without_hearts() {
    let mut a = App::new(120, 40, 1);
    let (sq, _) = framed(&mut a);
    a.pointer(Ptr::Scroll, sq.0, sq.1);
    assert_eq!(a.msg, Some("Hehe~"));
    assert!(a.hearts.is_empty() && !a.pet.on && a.blush() == 0.0);
    assert!(a.touch.ruffle > 0.0);
    for _ in 0..20 {
        a.update(0.06);
    }
    assert_eq!(a.touch.ruffle, 0.0);
}

#[test]
fn rapid_boops_are_capped_and_keys_still_work() {
    let mut a = App::new(120, 40, 1);
    let (sq, _) = framed(&mut a);
    for _ in 0..20 {
        a.pointer(Ptr::Down, sq.0, sq.1);
        a.pointer(Ptr::Up, sq.0, sq.1);
    }
    assert_eq!(a.hearts.len(), PRESS_CAP);
    assert_eq!(a.msg, Some("Boop!"));
    a.pointer(Ptr::Down, sq.0, sq.1);
    a.pointer(Ptr::Drag, sq.0 + 1, sq.1);
    assert!(a.press(Key::Feed));
    assert!(a.feed.on);
}

#[test]
fn session_stats_count_presses_boops_ruffle_and_drag() {
    let mut a = App::new(120, 40, 1);
    assert_eq!(a.stats, crate::stats::Stats::default());
    for _ in 0..3 {
        assert!(a.press(Key::Feed));
    }
    a.press(Key::Pet);
    a.press(Key::Play);
    assert_eq!((a.stats.fed, a.stats.petted), (3, 1));
    // capped presses don't count
    for _ in 0..5 {
        a.press(Key::Feed);
    }
    assert_eq!(a.stats.fed, PRESS_CAP as u32);
    let (sq, _) = framed(&mut a);
    for _ in 0..10 {
        a.pointer(Ptr::Down, sq.0, sq.1);
        a.pointer(Ptr::Up, sq.0, sq.1);
    }
    assert_eq!(a.stats.booped as usize, PRESS_CAP);
    a.pointer(Ptr::Scroll, sq.0, sq.1);
    for _ in 0..80 {
        a.update(0.05);
    }
    assert!(
        (a.stats.ruffled - RUFFLE_NOTCH).abs() < 0.1,
        "{}",
        a.stats.ruffled
    );
    let (sq, _) = framed(&mut a);
    a.pointer(Ptr::Down, sq.0, sq.1);
    for i in 0..30 {
        a.pointer(Ptr::Drag, sq.0 + (i % 2) * 3, sq.1);
        a.update(0.1);
    }
    a.pointer(Ptr::Up, sq.0, sq.1);
    for _ in 0..40 {
        a.update(0.05);
    }
    assert!(
        (3.0..=4.1).contains(&a.stats.dragged),
        "{}",
        a.stats.dragged
    );
    assert!(a.stats.age > 9.0);
}

#[test]
fn card_lists_six_rows_with_the_pet_word_and_fits_small() {
    for (k, word) in [
        (Kind::Squid, "Cuddled"),
        (Kind::Cat, "Scratched"),
        (Kind::Dog, "Scritched"),
        (Kind::Capybara, "Scratched"),
    ] {
        for (w, h, ascii) in [(120, 40, false), (60, 20, true), (40, 12, false)] {
            let mut a = App::new(w, h, 2);
            a.kind = k;
            if let Some(p) = k.pet() {
                p.init(&mut a);
            }
            a.init_color(0, false);
            a.card = true;
            let cv = crate::art::frame(&a, ascii);
            let rows: Vec<String> = (0..cv.h)
                .map(|y| (0..cv.w).map(|x| cv.cells[y * cv.w + x].ch).collect())
                .collect();
            let all = rows.join("\n");
            for l in ["Age", "Fed", "Petted", "Booped", "Ruffled", word] {
                assert!(all.contains(l), "{k:?} {w}x{h} missing {l}");
            }
            let top = rows
                .iter()
                .position(|r| r.contains(if ascii { "+---" } else { "\u{256d}" }))
                .unwrap();
            assert!(
                top + (crate::art::CARD_H as usize) < h as usize,
                "{w}x{h} card over footer"
            );
            assert!(
                rows[h as usize - 1].contains("[i] info")
                    && rows[h as usize - 1].contains("age 0m 00s")
            );
            if ascii {
                assert!(all.is_ascii());
            }
            a.card = false;
            let cv = crate::art::frame(&a, ascii);
            assert!(!cv.cells.iter().any(|c| c.ch == '\u{256d}'));
        }
    }
}

#[test]
fn resize_ends_drag_and_clears_hits() {
    let mut a = App::new(120, 40, 1);
    let (sq, _) = framed(&mut a);
    a.pointer(Ptr::Down, sq.0, sq.1);
    a.pointer(Ptr::Drag, sq.0 + 1, sq.1);
    a.resize(100, 30);
    assert!(!a.touch.held);
    a.pointer(Ptr::Drag, sq.0 + 2, sq.1);
    assert!(a.drag.is_none());
    let _ = framed(&mut a);
}

#[test]
fn guest_reacts_in_own_color_and_away_ignores() {
    let mut a = App::new(120, 40, 1);
    a.enable_social(1);
    a.on_msg(2, Msg::Arrive(2));
    for _ in 0..200 {
        a.on_msg(
            2,
            Msg::Hello {
                away: true,
                accept: true,
            },
        );
        a.update(0.06);
    }
    assert_eq!(a.guests.len(), 1);
    let cv = crate::art::render(&a, false);
    a.set_hit(cv.owner.clone());
    let p = cv.owner.iter().position(|&o| o == 0).unwrap();
    let (c, r) = ((p % 120) as u16, (p / 120) as u16);
    a.pointer(Ptr::Down, c, r);
    a.pointer(Ptr::Up, c, r);
    assert!(a.guests[0].touch.boop > 0.0 && a.touch.boop == 0.0);
    assert_eq!(a.guests[0].color, 2);
    a.outbox.clear();
    a.pointer(Ptr::Scroll, c, r);
    assert!(a.outbox.is_empty());
}
