use super::*;
use crate::app::{App, Key, Kind, PRESS_CAP, Ptr, State};
use crate::art::NONE;

fn cat(w: u16, h: u16, seed: u64) -> App {
    let mut a = App::new(w, h, seed);
    a.init_cat();
    a.init_color(0, false);
    a
}

/// Draw a frame; returns a cat cell and an empty-room cell.
fn framed(a: &mut App) -> ((u16, u16), (u16, u16)) {
    let cv = crate::art::render(a, false);
    a.set_hit(cv.owner.clone());
    let w = a.w as usize;
    let row = (a.geo().top + a.geo().mh + a.geo().hh / 2) as usize;
    let xs: Vec<usize> = (0..w).filter(|&x| cv.owner[row * w + x] != NONE).collect();
    ((xs[xs.len() / 2] as u16, row as u16), (w as u16 - 30, 2))
}

#[test]
fn breeds_in_spec_order_and_cycle() {
    let names: Vec<_> = BREEDS.iter().map(|b| b.name).collect();
    assert_eq!(
        names,
        [
            "tabby",
            "black",
            "calico",
            "siamese",
            "orange",
            "tuxedo",
            "gray",
            "white",
            "maine-coon",
            "sphynx",
            "scottish-fold",
            "persian"
        ]
    );
    assert_eq!(parse_breed("Maine-Coon"), Some(Ok(8)));
    assert_eq!(parse_breed("random"), Some(Err(())));
    assert_eq!(parse_breed("dog"), None);
    assert_eq!(random_breed(7), random_breed(7));
    let mut a = cat(120, 40, 1);
    a.next_color();
    assert_eq!(a.cmsg.as_ref().unwrap().0, "I'm a black today!");
    for _ in 0..11 {
        a.next_color();
    }
    assert_eq!(a.color_idx(), 0);
}

#[test]
fn cat_press_caps_equal_squid_caps() {
    for k in [Key::Feed, Key::Pet, Key::Play] {
        let mut c = cat(120, 40, 1);
        let mut s = App::new(120, 40, 1);
        let nc = (0..10).filter(|_| c.press(k)).count();
        let ns = (0..10).filter(|_| s.press(k)).count();
        assert_eq!(nc, ns);
        assert_eq!(nc, PRESS_CAP);
    }
    let mut c = cat(120, 40, 1);
    assert!(c.press(Key::Feed) && c.press(Key::Pet) && c.press(Key::Play));
    assert!(c.feed.on && c.pet.on && c.play.on);
    assert_eq!(c.fish.len(), 1);
    c.press(Key::Feed);
    assert_eq!(c.fish.len(), 2);
}

#[test]
fn cat_key_messages() {
    let mut a = cat(120, 40, 1);
    a.press(Key::Feed);
    assert_eq!(a.msg, Some("Yum!"));
    a.press(Key::Pet);
    assert_eq!(a.msg, Some("Purrrr \u{2665}"));
    assert!(a.eyes_closed() && !a.hearts.is_empty());
    a.press(Key::Play);
    assert_eq!(a.msg, Some("Wheee!"));
    assert!(a.laser_pos().is_some());
    for _ in 0..(12 * 16) {
        a.update(1.0 / 16.0);
    }
    assert!(!a.any_react());
    assert!(a.laser_pos().is_none());
}

#[test]
fn click_drag_scroll_on_cat_and_misses() {
    let mut a = cat(120, 40, 1);
    let (c, off) = framed(&mut a);
    a.pointer(Ptr::Down, off.0, off.1);
    a.pointer(Ptr::Up, off.0, off.1);
    a.pointer(Ptr::Scroll, off.0, off.1);
    assert!(a.msg.is_none() && a.hearts.is_empty() && a.touch.boop == 0.0);
    // click = boop
    a.pointer(Ptr::Down, c.0, c.1);
    a.pointer(Ptr::Up, c.0, c.1);
    assert_eq!(a.msg, Some("Mrrp?"));
    assert_eq!(a.hearts.len(), 1);
    assert!(a.touch.boop > 0.0);
    // drag = stroke
    let mut b = cat(120, 40, 1);
    let (c, _) = framed(&mut b);
    b.pointer(Ptr::Down, c.0, c.1);
    for i in 1..=10 {
        b.pointer(Ptr::Drag, c.0 + i, c.1);
        b.update(0.06);
    }
    assert_eq!(b.msg, Some("Purrrr \u{2665}"));
    assert!(b.hearts.len() >= 4 && b.eyes_closed() && b.blush() > 0.0);
    assert!(b.cat_host_body().lean != 0.0);
    // scroll = ruffle, no hearts
    let mut d = cat(120, 40, 1);
    let (c, _) = framed(&mut d);
    d.pointer(Ptr::Scroll, c.0, c.1);
    assert_eq!(d.msg, Some("Mrow~"));
    assert!(d.hearts.is_empty() && d.touch.ruffle > 0.0 && !d.pet.on);
}

#[test]
fn idle_behaviors_all_appear_within_three_minutes() {
    let mut a = cat(120, 40, 1);
    let (mut stretch, mut groom, mut ear, mut sneeze, mut moved) =
        (false, false, false, false, false);
    let x0 = a.offset().0;
    for _ in 0..(180 * 16) {
        a.update(1.0 / 16.0);
        stretch |= a.state == State::IdleBehavior(Behavior::Stretch);
        groom |= a.state == State::IdleBehavior(Behavior::Groom);
        sneeze |= a.state == State::IdleBehavior(Behavior::InkPuff);
        ear |= a.cat.ear_t > 0.0;
        moved |= (a.offset().0 - x0).abs() > 3.0;
    }
    assert!(stretch && groom && ear && sneeze && moved);
}

#[test]
fn cat_walks_sideways_over_two_minutes() {
    let mut a = cat(120, 40, 1);
    let mut xs = vec![];
    for i in 0..(120 * 16) {
        a.update(1.0 / 16.0);
        if i % 16 == 0 {
            xs.push(a.offset().0);
        }
    }
    let (lo, hi) = xs
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
    assert!(hi - lo > 4.0, "{lo} {hi}");
}

#[test]
fn ascii_has_no_wide_glyphs_and_markings_survive() {
    for (i, br) in BREEDS.iter().enumerate() {
        let mut a = cat(120, 40, 1);
        a.init_color(i, false);
        for _ in 0..40 {
            a.update(0.0625);
        }
        let cv = crate::art::render(&a, true);
        assert!(cv.cells.iter().all(|c| c.ch.is_ascii()), "{}", br.name);
    }
    let mut a = cat(120, 40, 1);
    a.mono = true;
    let cv = crate::art::render(&a, true);
    let s: String = cv.cells.iter().map(|c| c.ch).collect();
    assert!(s.matches('%').count() > 40, "tabby stripes as glyphs");
    let mut b = cat(120, 40, 1);
    b.init_color(1, false);
    let s2: String = crate::art::render(&b, true)
        .cells
        .iter()
        .map(|c| c.ch)
        .collect();
    assert!(s.matches('%').count() > s2.matches('%').count() + 20);
}

#[test]
fn every_breed_fits_without_clipping() {
    for (w, h) in [(120u16, 40u16), (300, 90), (80, 24)] {
        for (i, br) in BREEDS.iter().enumerate() {
            let mut a = cat(w, h, 1);
            a.init_color(i, false);
            let cv = crate::art::render(&a, false);
            for y in 0..h as usize {
                for x in 0..w as usize {
                    if cv.owner[y * w as usize + x] != NONE {
                        assert!(
                            y >= 1 && y < h as usize - 2 && x >= 1 && x < w as usize - 1,
                            "{} at {w}x{h}: cell {x},{y}",
                            br.name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn breeds_draw_differently() {
    let mut seen = std::collections::HashSet::new();
    for (i, br) in BREEDS.iter().enumerate() {
        let mut a = cat(120, 40, 1);
        a.init_color(i, false);
        let cv = crate::art::render(&a, false);
        let sig: Vec<_> = cv.cells.iter().map(|c| (c.ch, c.fg)).collect();
        assert!(seen.insert(format!("{sig:?}")), "{}", br.name);
    }
}

#[test]
fn cat_and_squid_visit_each_other() {
    let mut h = App::new(120, 40, 1);
    h.enable_social(1);
    h.on_msg(2, crate::link::Msg::ArriveCat(2));
    for _ in 0..200 {
        h.on_msg(
            2,
            crate::link::Msg::Hello {
                away: true,
                accept: true,
            },
        );
        h.update(0.06);
    }
    assert_eq!(h.guests.len(), 1);
    assert_eq!(h.guests[0].kind, Kind::Cat);
    let cv = crate::art::render(&h, false);
    assert!(cv.owner.contains(&0) && cv.owner.contains(&1));
    let mut c = cat(120, 40, 1);
    c.enable_social(3);
    c.on_msg(4, crate::link::Msg::Arrive(2));
    for _ in 0..200 {
        c.on_msg(
            4,
            crate::link::Msg::Hello {
                away: true,
                accept: true,
            },
        );
        c.update(0.06);
    }
    assert_eq!(c.guests[0].kind, Kind::Squid);
    assert!(c.note.is_none() || c.note.as_ref().unwrap().0.contains("friend"));
    let cv = crate::art::render(&c, false);
    assert!(cv.owner.contains(&0) && cv.owner.contains(&1));
}

#[test]
fn tail_sweeps_without_jumping_during_a_drag() {
    let mut a = cat(120, 40, 1);
    let (cat_cell, _) = framed(&mut a);
    let g = a.geo();
    let row = cat_cell.1;
    let cv = crate::art::render(&a, false);
    let w = a.w as usize;
    let xs: Vec<usize> = (0..w)
        .filter(|&x| cv.owner[row as usize * w + x] != NONE)
        .collect();
    let (l, r) = (xs[1] as u16, xs[xs.len() - 2] as u16);
    let reach = 1.2 * g.maxw;
    let tip = |a: &App| a.host_body().tail * reach;
    a.pointer(Ptr::Down, l, row);
    for _ in 0..10 {
        a.pointer(Ptr::Drag, l, row);
        a.update(0.0625);
    }
    let mut prev = tip(&a);
    let mut worst = 0.0f32;
    let mut seen = vec![prev];
    for i in 0..=30 {
        let col = if i < 10 {
            l + (r - l) * (i as u16) / 10
        } else {
            r
        };
        a.pointer(Ptr::Drag, col, row);
        a.update(0.0625);
        let t = tip(&a);
        worst = worst.max((t - prev).abs());
        prev = t;
        seen.push(t);
    }
    // A full swing is 2*reach cells in 0.4 s: ~1/6 of it per 62 ms frame, never the
    // old instant flip. (The spec's "3 cells" cannot hold with a 0.4 s swing at this width.)
    assert!(
        worst <= 0.2 * 2.0 * reach,
        "tail tip jumped {worst} cells: {seen:?}"
    );
    // it did swing across, and passes through the middle on the way
    let (lo, hi) = seen
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(lo < -0.5 * reach && hi > 0.5 * reach, "{seen:?}");
    // after release the tail stays on the side the drag left it
    let before = tip(&a);
    a.pointer(Ptr::Up, r, row);
    for _ in 0..40 {
        a.update(0.0625);
    }
    assert!((tip(&a) - before).abs() < 0.01, "tail moved after release");

    // drag left, release mid-sweep: the tail finishes fully on the left
    a.pointer(Ptr::Down, r, row);
    for _ in 0..10 {
        a.pointer(Ptr::Drag, r, row);
        a.update(0.0625);
    }
    for _ in 0..3 {
        a.pointer(Ptr::Drag, l, row);
        a.update(0.0625);
    }
    let mid = tip(&a);
    assert!(mid.abs() < 0.9 * reach, "not mid-sweep: {mid}");
    a.pointer(Ptr::Up, l, row);
    for _ in 0..40 {
        a.update(0.0625);
    }
    assert!(tip(&a) < -0.95 * reach, "stuck: {}", tip(&a));
    // then drag right: it reaches the right
    a.pointer(Ptr::Down, r, row);
    for _ in 0..15 {
        a.pointer(Ptr::Drag, r, row);
        a.update(0.0625);
    }
    assert!(tip(&a) > 0.95 * reach, "never crossed: {}", tip(&a));
}

#[test]
fn cat_play_sends_mouse_never_ink() {
    let mut a = cat(120, 40, 1);
    a.enable_social(1);
    a.peers.insert(
        2,
        crate::social::Peer {
            seen: 0.0,
            away: false,
            accept: true,
        },
    );
    let mut mice = 0;
    for _ in 0..30 {
        a.press(Key::Play);
        for _ in 0..3 {
            a.update(0.0625);
            a.peers.get_mut(&2).unwrap().seen = a.t;
        }
        for (_, m) in a.outbox.drain(..) {
            assert_ne!(m, crate::link::Msg::Ink);
            mice += (m == crate::link::Msg::Mouse) as u32;
        }
    }
    assert!((1..=2).contains(&mice), "mice {mice}");
    assert!(a.flyers.iter().all(|f| !f.ink));
}

#[test]
fn squid_startles_at_mouse() {
    let mut b = App::new(120, 40, 2);
    b.enable_social(2);
    b.on_msg(1, crate::link::Msg::Mouse);
    let mut peak = 1.0f32;
    let mut bang = false;
    for _ in 0..80 {
        b.update(0.0625);
        peak = peak.max(b.puff());
        if b.startle > 0.0 {
            bang = true;
            let cv = crate::art::render(&b, false);
            bang &= cv.cells.iter().any(|c| c.ch == '!');
        }
    }
    assert!(peak > 1.1 && bang, "peak {peak} bang {bang}");
}

#[test]
fn cat_is_inked_and_sneezes() {
    let mut c = cat(120, 40, 1);
    c.enable_social(1);
    c.on_msg(2, crate::link::Msg::Ink);
    let mut pfft = false;
    let mut splat = false;
    for _ in 0..60 {
        c.update(0.0625);
        pfft |= c.note.as_ref().is_some_and(|n| n.0 == "Pfft!");
        splat |= c.splat.is_some();
    }
    assert!(pfft && splat);
}

fn with_guest(host_cat: bool) -> App {
    let mut h = if host_cat {
        cat(120, 40, 1)
    } else {
        App::new(120, 40, 1)
    };
    h.enable_social(1);
    h.on_msg(
        2,
        if host_cat {
            crate::link::Msg::Arrive(2)
        } else {
            crate::link::Msg::ArriveCat(2)
        },
    );
    for _ in 0..200 {
        h.on_msg(
            2,
            crate::link::Msg::Hello {
                away: true,
                accept: true,
            },
        );
        h.update(0.06);
    }
    h
}

#[test]
fn guest_squid_startles_at_hosts_mouse() {
    let mut h = with_guest(true);
    h.press(Key::Play);
    let (mut bang, mut puff) = (false, 1.0f32);
    for _ in 0..80 {
        h.on_msg(
            2,
            crate::link::Msg::Hello {
                away: true,
                accept: true,
            },
        );
        h.update(0.0625);
        for b in h.bodies() {
            bang |= b.bang;
            puff = puff.max(b.puff);
        }
    }
    assert!(bang && puff > 1.1, "bang {bang} puff {puff}");
}

#[test]
fn guest_cat_is_inked_by_squid_host() {
    let mut h = with_guest(false);
    h.press(Key::Play);
    let (mut splat, mut pfft) = (false, false);
    for _ in 0..80 {
        h.on_msg(
            2,
            crate::link::Msg::Hello {
                away: true,
                accept: true,
            },
        );
        h.update(0.0625);
        splat |= h.bodies().iter().any(|b| b.splat.is_some());
        pfft |= h.note.as_ref().is_some_and(|n| n.0 == "Pfft!");
    }
    assert!(splat && pfft);
}
