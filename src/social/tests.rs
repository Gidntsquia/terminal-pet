use super::*;
use crate::app::{Behavior, State};
use crate::art::geo_s;

fn mk(pid: u32, w: u16, h: u16) -> App {
    let mut a = App::new(w, h, pid as u64);
    a.enable_social(pid);
    a
}

/// Deliver every queued message until the network is quiet.
fn pump(apps: &mut [App]) {
    loop {
        let mut msgs = vec![];
        for a in apps.iter_mut() {
            let me = a.pid;
            for (to, m) in a.outbox.drain(..) {
                msgs.push((me, to, m));
            }
        }
        if msgs.is_empty() {
            break;
        }
        for (from, to, m) in msgs {
            for a in apps.iter_mut() {
                if a.pid != from && to.is_none_or(|p| p == a.pid) {
                    a.on_msg(from, m);
                }
            }
        }
    }
}

fn step(apps: &mut [App], secs: f32) {
    for _ in 0..((secs / 0.0625).round() as usize) {
        for a in apps.iter_mut() {
            a.update(0.0625);
        }
        pump(apps);
    }
}

fn pair() -> Vec<App> {
    let mut v = vec![mk(10, 120, 40), mk(20, 120, 40)];
    step(&mut v, 1.0);
    v
}

fn app(v: &mut [App], pid: u32) -> &mut App {
    v.iter_mut().find(|a| a.pid == pid).unwrap()
}

#[test]
fn neighbors_found_within_2s() {
    let v = pair();
    assert!(v[0].peers.contains_key(&20) && v[1].peers.contains_key(&10));
}

#[test]
fn no_neighbor_says_no_one_around() {
    let mut a = mk(1, 120, 40);
    a.visit_key();
    assert_eq!(a.note.as_ref().unwrap().0, "No one around...");
    step(std::slice::from_mut(&mut a), 2.2);
    assert!(a.note.is_none());
    assert_eq!(a.home, Home::Home);
    assert!(a.bodies().len() == 1);
}

#[test]
fn visit_goes_out_plays_and_comes_home() {
    let mut v = pair();
    app(&mut v, 10).init_color(1, false);
    app(&mut v, 10).visit_key();
    step(&mut v, 0.5);
    // Swimming out: still drawn at home, not yet in B.
    assert!(matches!(v[0].home, Home::Leaving { .. }));
    assert!(v[1].guests.is_empty());
    step(&mut v, 1.3);
    // Never in two places: A has no body once B has the guest.
    assert!(v[0].is_away());
    assert_eq!(v[1].guests.len(), 1);
    assert!(v[0].bodies().is_empty());
    assert_eq!(v[1].bodies().len(), 2);
    assert_eq!(v[1].note.as_ref().unwrap().0, "A purple friend is here!");
    assert!(v[1].guests[0].tag > 0.0);
    // At no sampled moment is the squid present in both.
    let mut seen_moves = std::collections::HashSet::new();
    for _ in 0..(21.0 / 0.0625) as usize {
        step(&mut v, 0.0625);
        assert!(!(v[0].bodies().len() == 1 && v[0].home == Home::Home && !v[1].guests.is_empty()));
        if let Some(c) = &v[1].play_ctl {
            seen_moves.insert(c.mv);
        }
    }
    assert!(seen_moves.len() >= 3, "{seen_moves:?}");
    step(&mut v, 4.0);
    assert_eq!(v[0].home, Home::Home);
    assert!(v[1].guests.is_empty());
    assert!((v[1].scale - 1.0).abs() < 1e-6);
    assert_eq!(v[0].bodies().len(), 1);
}

#[test]
fn visit_ends_on_its_own_around_20s() {
    let mut v = pair();
    app(&mut v, 10).visit_key();
    step(&mut v, 3.0);
    let mut t = 3.0;
    while v[0].home != Home::Home && t < 40.0 {
        step(&mut v, 0.25);
        t += 0.25;
    }
    assert!((18.0..=26.0).contains(&(t - 1.5)), "ended at {t}");
}

#[test]
fn v_at_either_end_recalls_within_3s() {
    for host_presses in [false, true] {
        let mut v = pair();
        app(&mut v, 10).visit_key();
        step(&mut v, 6.0);
        assert!(v[0].is_away());
        let who = if host_presses { 20 } else { 10 };
        app(&mut v, who).visit_key();
        step(&mut v, 3.1);
        assert_eq!(v[0].home, Home::Home, "host_presses={host_presses}");
        assert!(v[1].guests.is_empty());
    }
}

#[test]
fn simultaneous_visits_send_exactly_one() {
    let mut v = pair();
    v[0].visit_key();
    v[1].visit_key();
    step(&mut v, 2.0);
    let away = v.iter().filter(|a| a.is_away()).count();
    let guests: usize = v.iter().map(|a| a.guests.len()).sum();
    assert_eq!((away, guests), (1, 1));
}

#[test]
fn host_killed_mid_visit_guest_is_home_within_2s() {
    let mut v = pair();
    v[0].visit_key();
    step(&mut v, 6.0);
    assert!(v[0].is_away());
    v.pop(); // kill -9: no goodbye
    step(&mut v, 2.0);
    assert_eq!(v[0].home, Home::Home);
    assert_eq!(v[0].bodies().len(), 1);
}

#[test]
fn guest_home_killed_guest_leaves_host_within_2s() {
    let mut v = pair();
    v[0].visit_key();
    step(&mut v, 6.0);
    assert_eq!(v[1].guests.len(), 1);
    v.remove(0);
    step(&mut v, 2.0);
    assert!(v[0].guests.is_empty());
    step(&mut v, 3.0);
    assert!((v[0].scale - 1.0).abs() < 1e-6);
    assert!(v[0].peers.is_empty());
}

#[test]
fn clean_quit_sends_guest_home_at_once() {
    let mut v = pair();
    v[0].visit_key();
    step(&mut v, 6.0);
    v[1].shutdown();
    pump(&mut v);
    assert!(matches!(v[0].home, Home::Returning { .. }));
}

#[test]
fn party_shrinks_and_recovers() {
    let mut v = vec![mk(1, 120, 40), mk(2, 120, 40), mk(3, 120, 40)];
    step(&mut v, 1.0);
    v[0].visit_key();
    v[2].visit_key();
    // Pick B (pid 2) for both: only B is a candidate once the others go away.
    step(&mut v, 8.0);
    let away: Vec<u32> = v.iter().filter(|a| a.is_away()).map(|a| a.pid).collect();
    assert!(!away.is_empty());
    let host = v.iter().find(|a| a.guests.len() == 2);
    if let Some(h) = host {
        assert!(h.scale < 0.9, "scale {}", h.scale);
        let xs: Vec<f32> = h
            .order()
            .iter()
            .map(|w| w.map_or(h.pos_of(0), |i| h.guests[i].x))
            .collect();
        assert!(xs.windows(2).all(|p| p[0] < p[1]));
    }
    step(&mut v, 30.0);
    assert!(
        v.iter()
            .all(|a| (a.scale - 1.0).abs() < 1e-6 && a.guests.is_empty())
    );
}

#[test]
fn two_stay_full_size_in_a_wide_window_but_shrink_in_a_normal_one() {
    for (w, h, full) in [(300u16, 80u16, true), (120, 40, false)] {
        let mut v = vec![mk(1, w, h), mk(2, w, h)];
        step(&mut v, 1.0);
        v[0].visit_key();
        step(&mut v, 6.0);
        assert_eq!(v[1].guests.len(), 1);
        assert_eq!(v[1].scale >= 0.999, full, "{w}x{h} scale {}", v[1].scale);
    }
}

#[test]
fn too_small_host_accepts_none() {
    let mut v = vec![mk(1, 120, 40), mk(2, 30, 10)];
    step(&mut v, 1.0);
    v[0].visit_key();
    step(&mut v, 1.0);
    assert_eq!(v[0].home, Home::Home);
    assert!(v[1].guests.is_empty());
}

#[test]
fn away_squid_ignores_reaction_keys_and_incoming() {
    let mut v = pair();
    v[0].visit_key();
    step(&mut v, 6.0);
    assert!(!v[0].press(Key::Feed));
    assert!(!v[0].any_react());
    v[0].on_msg(20, Msg::Fish);
    assert!(v[0].inbox.is_empty());
}

#[test]
fn auto_visit_happens_without_keys() {
    let mut v = pair();
    let mut visited = false;
    for _ in 0..(900.0 / 0.25) as usize {
        step(&mut v, 0.25);
        assert!(
            v.iter().all(|a| a.guests.is_empty()),
            "visited before 15 min"
        );
    }
    for _ in 0..(1000.0 / 0.25) as usize {
        step(&mut v, 0.25);
        visited |= v.iter().any(|a| !a.guests.is_empty());
    }
    assert!(visited);
}

#[test]
fn no_own_visit_for_10_min_after_a_visit() {
    let mut v = pair();
    for a in v.iter_mut() {
        a.next_visit = a.t + 1.0; // would visit on its own right away
    }
    v[0].visit_key();
    step(&mut v, 45.0); // visit runs and ends
    assert!(
        v.iter()
            .all(|a| a.guests.is_empty() && a.home == Home::Home)
    );
    for _ in 0..(540.0 / 0.25) as usize {
        step(&mut v, 0.25);
        assert!(
            v.iter()
                .all(|a| a.guests.is_empty() && a.home == Home::Home)
        );
    }
}

#[test]
fn fish_send_is_rate_limited_and_arrives_as_yum() {
    // Count Fish messages with a fresh run so we can see the outbox.
    let mut a = mk(1, 120, 40);
    a.peers.insert(
        2,
        Peer {
            seen: 0.0,
            away: false,
            accept: true,
        },
    );
    let mut fish = 0;
    for i in 0..20 {
        a.press(Key::Feed);
        a.peers.get_mut(&2).unwrap().seen = a.t;
        for _ in 0..4 {
            a.update(0.0625);
            a.peers.get_mut(&2).unwrap().seen = a.t;
        }
        let _ = i;
        fish += a.outbox.drain(..).filter(|(_, m)| *m == Msg::Fish).count();
    }
    assert!(fish <= 1, "sent {fish} fish in 5 s");
    // Spaced presses eventually send, and the receiver reacts with Yum!.
    let mut b = mk(2, 120, 40);
    b.on_msg(1, Msg::Fish);
    for _ in 0..16 {
        b.update(0.0625);
    }
    assert!(b.feed.on && b.msg == Some("Yum!"));
    let foods = b.foods();
    assert!(!foods.is_empty());
}

#[test]
fn ink_send_limited_and_receiver_startles() {
    let mut a = mk(1, 120, 40);
    a.peers.insert(
        2,
        Peer {
            seen: 0.0,
            away: false,
            accept: true,
        },
    );
    let mut n = 0;
    for _ in 0..30 {
        a.press(Key::Play);
        for _ in 0..3 {
            a.update(0.0625);
            a.peers.get_mut(&2).unwrap().seen = a.t;
        }
        n += a.outbox.drain(..).filter(|(_, m)| *m == Msg::Ink).count();
    }
    assert!(n <= 2, "ink sends {n} in ~5.6 s");
    assert!(n >= 1);
    let mut b = mk(2, 120, 40);
    b.on_msg(1, Msg::Ink);
    let mut got = false;
    for _ in 0..80 {
        b.update(0.0625);
        got |= b.note.as_ref().is_some_and(|n| n.0 == "Eep!");
    }
    assert!(got, "never startled");
}

#[test]
fn bubble_stream_arrives_and_squid_looks() {
    let mut b = mk(2, 120, 40);
    let before = b.bubbles.len();
    b.on_msg(1, Msg::Bubbles(0.2));
    for _ in 0..20 {
        b.update(0.0625);
    }
    assert!(b.bubbles.len() >= before + 5);
    assert!(matches!(
        b.state,
        State::IdleBehavior(Behavior::LookLeft | Behavior::LookRight)
    ));
}

#[test]
fn nothing_sent_without_neighbors_or_when_solo() {
    let mut a = App::new(120, 40, 5); // solo: social never enabled
    for _ in 0..50 {
        a.press(Key::Feed);
        a.press(Key::Play);
        a.update(0.25);
    }
    assert!(a.outbox.is_empty() && a.guests.is_empty() && a.home == Home::Home);
    let mut b = mk(9, 120, 40);
    b.press(Key::Play);
    assert!(
        b.outbox
            .iter()
            .all(|(_, m)| !matches!(m, Msg::Ink | Msg::Fish))
    );
}

#[test]
fn geo_scale_one_is_solo() {
    let a = crate::art::geo(120, 40);
    let b = geo_s(120, 40, 1.0);
    assert_eq!((a.mh, a.hh, a.al, a.maxw), (b.mh, b.hh, b.al, b.maxw));
}
