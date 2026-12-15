use super::*;
use crate::app::BURST;
use crate::{Key, pet};

pub fn dog(w: u16, h: u16, seed: u64) -> App {
    let mut a = App::new(w, h, seed);
    a.init_dog();
    a.init_color(0, false);
    a
}

#[test]
fn eleven_breeds_in_order_and_parse() {
    let names: Vec<_> = BREEDS.iter().map(|b| b.name).collect();
    assert_eq!(
        names,
        [
            "golden",
            "lab",
            "husky",
            "corgi",
            "dalmatian",
            "beagle",
            "poodle",
            "german shepherd",
            "dachshund",
            "bluey",
            "bingo"
        ]
    );
    assert_eq!(pet::parse_breed(&DOG, "Corgi"), Some(Ok(3)));
    assert_eq!(pet::parse_breed(&DOG, "random"), Some(Err(())));
    assert_eq!(pet::parse_breed(&DOG, "sphinx"), None);
    assert!(pet::breed_list(&DOG).starts_with("golden, lab, husky"));
    assert_eq!(pet::random_breed(&DOG, 7), pet::random_breed(&DOG, 7));
}

#[test]
fn c_cycles_through_all_eleven_with_a_message() {
    let mut a = dog(120, 40, 1);
    a.next_color();
    assert_eq!(a.cmsg.as_ref().unwrap().0, "I'm a lab today!");
    a.next_color();
    a.next_color();
    assert_eq!(a.cmsg.as_ref().unwrap().0, "I'm a corgi today!");
    for _ in 0..8 {
        a.next_color();
    }
    assert_eq!(a.color_idx(), 0);
}

#[test]
fn corgi_has_short_legs() {
    assert!(BREEDS[3].leg < 0.6 * BREEDS[0].leg);
    let pals: std::collections::HashSet<_> = BREEDS.iter().map(|b| (b.coat, b.dark)).collect();
    assert_eq!(pals.len(), 11);
}

#[test]
fn keys_produce_their_sequences_and_layer() {
    let mut a = dog(120, 40, 1);
    assert!(a.press(Key::Feed));
    assert_eq!(a.msg, Some("Crunch!"));
    assert_eq!(a.fish.len(), 1);
    assert_eq!(a.foods().len(), 1);
    assert!(a.press(Key::Pet));
    assert!(a.pet.on && !a.hearts.is_empty());
    assert!(a.press(Key::Play));
    assert!(a.play.on && a.feed.on && a.pet.on);
    // repeated presses add biscuits
    a.press(Key::Feed);
    assert_eq!(a.fish.len(), 2);
    for _ in 0..(14 * 16) {
        a.update(1.0 / 16.0);
    }
    assert!(!a.any_react());
    assert!(a.ball_pos().is_none());
}

#[test]
fn biscuit_is_caught_or_picked_off_the_grass() {
    for flip in 0..2 {
        let mut a = dog(120, 40, 1);
        a.dog.toss_flip = flip == 1;
        a.press(Key::Feed);
        let mut carried = false;
        for _ in 0..(2 * 16) {
            a.update(1.0 / 16.0);
            carried |= a.dog_pose().carry == 1;
        }
        assert!(carried, "flip {flip}");
    }
}

#[test]
fn nap_sleeps_in_place_at_full_size() {
    let mut a = dog(120, 40, 1);
    a.state = State::IdleBehavior(Behavior::Nap);
    a.st = 0.0;
    let before = extent(&dog_cells(&a));
    let x0 = a.geo().cx as f32 + a.offset().0;
    for _ in 0..60 {
        a.update(1.0 / 16.0);
        assert!((a.dog_host_body().scale - 1.0).abs() < 0.001);
    }
    assert!(a.dog.nap_k >= 1.0);
    assert!((a.geo().cx as f32 + a.offset().0 - x0).abs() < 4.0);
    assert!(a.dog_pose().inside);
    let after = extent(&dog_cells(&a));
    assert!(
        after.0 + 1 >= before.0,
        "napping dog shorter: {before:?} {after:?}"
    );
}

#[test]
fn nap_keeps_its_size_and_feeding_wakes_the_dog_before_it_eats() {
    let mut a = dog(120, 40, 1);
    a.state = State::IdleBehavior(Behavior::Nap);
    a.st = 0.0;
    a.dog_start_idle(Behavior::Nap);
    for _ in 0..30 {
        a.update(1.0 / 16.0);
        let sc = a.dog_host_body().scale;
        assert!((sc - 1.0).abs() < 0.01, "changed size on the way in: {sc}");
    }
    for _ in 0..40 {
        a.update(1.0 / 16.0);
    }
    assert!(a.dog_pose().inside);
    assert!((a.dog_host_body().scale - 1.0).abs() < 0.01);
    a.press(Key::Feed);
    for _ in 0..80 {
        a.update(1.0 / 16.0);
        let sc = a.dog_host_body().scale;
        assert!((sc - 1.0).abs() < 0.01, "changed size on the way out: {sc}");
    }
    assert_eq!(a.dog.nap_k, 0.0);
    assert!((a.dog_host_body().scale - 1.0).abs() < 0.01);
    assert!(a.stats.fed >= 1, "never ate");
}

/// Cells the dog occupies when drawn alone (owner id 1) on an empty pane.
fn dog_cells(a: &App) -> Vec<(i32, i32)> {
    let mut cv = crate::art::Canvas::new(a.w, a.h, false);
    crate::dog_art::draw_dog_into(&mut cv, &a.host_body(), false, 1, a.w, a.h);
    let mut out = vec![];
    for y in 0..cv.h {
        for x in 0..cv.w {
            if cv.owner[y * cv.w + x] == 1 {
                out.push((x as i32, y as i32));
            }
        }
    }
    out
}

/// (rows, columns, top row, bottom row) of the cells drawn with owner id 1.
fn extent(cells: &[(i32, i32)]) -> (i32, i32, i32, i32) {
    let top = cells.iter().map(|c| c.1).min().unwrap();
    let bottom = cells.iter().map(|c| c.1).max().unwrap();
    let l = cells.iter().map(|c| c.0).min().unwrap();
    let r = cells.iter().map(|c| c.0).max().unwrap();
    (bottom - top + 1, r - l + 1, top, bottom)
}

/// Dev helper: `SNAP_DIR=/tmp/x cargo test snap_poses` writes ANSI frames of each idle pose.
#[test]
fn snap_poses() {
    let Ok(dir) = std::env::var("SNAP_DIR") else {
        return;
    };
    let sz = |k: &str, d: u16| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (sw, sh) = (sz("SNAP_W", 120), sz("SNAP_H", 40));
    let ansi = |a: &App, name: &str| {
        let cv = crate::art::render(a, false);
        let mut out = String::new();
        for y in 0..cv.h {
            for x in 0..cv.w {
                let c = cv.cells[y * cv.w + x];
                match c.fg {
                    Some((r, g, b)) => out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}", c.ch)),
                    None => out.push_str(&format!("\x1b[0m{}", c.ch)),
                }
            }
            out.push_str("\x1b[0m\n");
        }
        std::fs::write(format!("{dir}/{name}.ans"), out).unwrap();
    };
    // walking into the doghouse and back out
    let d = App::idle_duration(Behavior::Nap);
    for (i, secs) in [0.3, 0.6, 0.9, 1.2, d - 1.2, d - 0.9, d - 0.6, d - 0.3]
        .into_iter()
        .enumerate()
    {
        let mut a = dog(sw, sh, 11);
        a.state = State::IdleBehavior(Behavior::Nap);
        a.st = 0.0;
        a.dog_start_idle(Behavior::Nap);
        for _ in 0..(secs * 16.0) as usize {
            a.update(1.0 / 16.0);
        }
        ansi(&a, &format!("nap_walk{i}"));
    }
    for (n, b, secs) in [
        ("nap", Behavior::Nap, 4.0),
        ("dig", Behavior::Dig, 2.0),
        ("sniff", Behavior::Sniff, 1.5),
        ("ear", Behavior::EarScratch, 1.1),
        ("spin", Behavior::TailSpin, 1.2),
        ("bark", Behavior::Bark, 0.6),
    ] {
        let mut a = dog(sw, sh, 11);
        a.state = State::IdleBehavior(b);
        a.st = 0.0;
        a.dog_start_idle(b);
        for _ in 0..(secs * 16.0) as usize {
            a.update(1.0 / 16.0);
        }
        ansi(&a, n);
    }
}

/// Dev helper: `SNAP_DIR=/tmp/x cargo test snap_roll` writes ANSI frames of every roll
/// pose (the real render at the pose's time) and seated / standing / walking stills.
#[test]
fn snap_roll() {
    let Ok(dir) = std::env::var("SNAP_DIR") else {
        return;
    };
    let breed: usize = std::env::var("SNAP_BREED")
        .ok()
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    let (w, h) = std::env::var("SNAP_SIZE")
        .ok()
        .and_then(|s| {
            let (a, b) = s.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((120u16, 40u16));
    let save = |cv: &crate::art::Canvas, name: &str| {
        let mut out = String::new();
        for y in 0..cv.h {
            for x in 0..cv.w {
                let c = cv.cells[y * cv.w + x];
                match c.fg {
                    Some((r, g, b)) => out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}", c.ch)),
                    None => out.push_str(&format!("\x1b[0m{}", c.ch)),
                }
            }
            out.push_str("\x1b[0m\n");
        }
        std::fs::write(format!("{dir}/{name}.ans"), out).unwrap();
    };
    let fresh = || {
        let mut a = dog(w, h, 5);
        a.init_color(breed, false);
        a.state = State::Idle;
        a.st = 0.0;
        a.dog.next_wag = 1e9;
        // no drift across the yard, so the frames line up
        a.burst.2 = 99.0;
        a.next_burst = 1e9;
        a
    };
    let mut a = fresh();
    a.press(Key::Pet);
    let mut t = 0.0;
    let names = [
        "roll1_down",
        "roll2_side",
        "roll3_twist",
        "roll4_back",
        "roll5_twist",
        "roll6_side",
        "roll7_stand",
        "roll8_sit",
    ];
    let mut start = 0.0;
    for (name, d) in names.into_iter().zip(ROLL_TIMES) {
        let at = start + 0.6 * d;
        start += d;
        while t < at {
            a.update(1.0 / 16.0);
            a.state = State::Idle;
            t += 1.0 / 16.0;
        }
        assert!(a.dog_pose().roll_pose().is_some(), "{name} not rolling");
        save(&crate::art::render(&a, false), name);
    }
    // stills of one body in three poses, drawn on the yard
    let a = fresh();
    let still = |name: &str, f: &dyn Fn(&mut DogPose)| {
        let mut body = a.dog_host_body();
        body.blink = false;
        body.closed = false;
        f(&mut body.dpose);
        let mut cv = crate::art::Canvas::new(w, h, false);
        crate::dog_art::draw_yard(&mut cv, &a);
        crate::dog_art::draw_dog_into(&mut cv, &body, false, 0, w, h);
        save(&cv, name);
    };
    still("pose_seated", &|_| {});
    still("pose_stand", &|p| p.up = true);
    still("pose_walk", &|p| {
        p.walking = true;
        p.step = 1.0;
        p.happy_on_the_move();
    });
    still("pose_run", &|p| {
        p.running = true;
        p.step = 2.5;
        p.happy_on_the_move();
    });
    still("pose_sniff", &|p| {
        p.head_down = 1.0;
        p.up = true;
    });
}

/// Standing is about as tall as sitting (within 10%) in every breed, measured on the
/// drawn cells at 120x40.
#[test]
fn drag_is_a_scritch_never_a_roll() {
    let mut a = dog(120, 40, 5);
    a.state = State::Idle;
    use crate::app::Ptr;
    let cv = crate::art::render(&a, false);
    a.set_hit(cv.owner.clone());
    let w = a.w as usize;
    let idx = cv
        .owner
        .iter()
        .position(|&o| o != crate::art::NONE)
        .expect("dog owns cells");
    let row = idx / w;
    let xs: Vec<usize> = (0..w)
        .filter(|&x| cv.owner[row * w + x] != crate::art::NONE)
        .collect();
    let (c, r) = (xs[xs.len() / 2] as u16 - 2, row as u16);
    a.pointer(Ptr::Down, c, r);
    let mut tongue = false;
    for i in 0..32 {
        a.pointer(Ptr::Drag, c + (i % 4), r);
        a.update(1.0 / 16.0);
        a.state = State::Idle;
        let p = a.dog_pose();
        assert!(p.roll_pose().is_none() && p.roll == 0.0, "roll during drag");
        tongue |= p.tongue > 0.0 && p.wag > 0.99;
    }
    assert!(tongue);
    a.pointer(Ptr::Up, c, r);
    // a p press still reaches every roll pose
    let mut a = dog(120, 40, 5);
    a.press(Key::Pet);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..(4 * 16) {
        a.update(1.0 / 16.0);
        a.state = State::Idle;
        if let Some((rp, _)) = a.dog_pose().roll_pose() {
            seen.insert(rp as u8);
        }
    }
    assert_eq!(seen.len(), ROLL_POSES.len());
}

#[test]
fn roll_never_runs_on_into_a_walk() {
    // a press just before the first wander burst (t = 6 s) used to end in a walk
    for at in [3.0f32, 4.0, 5.0, 5.9] {
        let mut a = dog(120, 40, 5);
        a.state = State::Idle;
        while a.t < at {
            a.update(1.0 / 16.0);
            a.state = State::Idle;
        }
        a.press(Key::Pet);
        let mut seated_since = None;
        for _ in 0..(10 * 16) {
            a.update(1.0 / 16.0);
            a.state = State::Idle;
            let p = a.dog_pose();
            if a.any_react() {
                continue;
            }
            let since = *seated_since.get_or_insert(a.t);
            if a.t - since < 2.0 {
                assert!(
                    p.seated() && a.burst.2 >= BURST,
                    "press at {at}: the dog got up {:.2} s after the roll",
                    a.t - since
                );
            }
        }
    }
}

use crate::link::Msg;

fn hello(a: &mut App, from: u32, away: bool) {
    a.on_msg(from, Msg::Hello { away, accept: true });
}

/// A squid guest in the yard after `secs` seconds (rendered for real).
fn squid_guest(w: u16, h: u16, secs: f32) -> App {
    guest_of(w, h, secs, Msg::Arrive(0))
}

/// A guest that arrived with `arrive` in the yard after `secs` seconds.
fn guest_of(w: u16, h: u16, secs: f32, arrive: Msg) -> App {
    let mut a = dog(w, h, 5);
    a.enable_social(1);
    hello(&mut a, 2, false);
    a.on_msg(2, arrive);
    a.state = State::Idle;
    a.dog.next_wag = 1e9;
    for _ in 0..(secs * 16.0) as usize {
        a.update(1.0 / 16.0);
        a.state = State::Idle;
        hello(&mut a, 2, false);
    }
    a
}

#[test]
fn a_cat_visiting_at_split_size_shrinks_nobody() {
    // the user's split panes: the dog keeps its solo size, the cat is about 3/4 of it
    for (w, h) in [(65u16, 23u16), (86, 22)] {
        let a = guest_of(w, h, 6.0, Msg::ArriveCat(0));
        assert_eq!(a.guests.len(), 1);
        assert!(a.scale > 0.99, "{w}x{h}: visit scale {}", a.scale);
        let (fit, _) = a.guest_fit(Kind::Cat);
        let (_, dog_h) = crate::dog_art::seat_dims(w, h, a.scale);
        let cat_h = h as f32 * 0.68 * a.scale * fit;
        let k = cat_h / dog_h;
        assert!((0.68..=0.82).contains(&k), "{w}x{h}: guest/dog height {k}");
    }
}

/// Dev helper: `SNAP_DIR=/tmp/x cargo test snap_guest` writes the dog hosting a squid.
#[test]
fn snap_guest() {
    let Ok(dir) = std::env::var("SNAP_DIR") else {
        return;
    };
    for (w, h) in [(120u16, 40u16), (200, 50)] {
        let a = squid_guest(w, h, 4.0);
        let cv = crate::art::render(&a, false);
        let mut out = String::new();
        for y in 0..cv.h {
            for x in 0..cv.w {
                let c = cv.cells[y * cv.w + x];
                match c.fg {
                    Some((r, g, b)) => out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}", c.ch)),
                    None => out.push_str(&format!("\x1b[0m{}", c.ch)),
                }
            }
            out.push_str("\x1b[0m\n");
        }
        std::fs::write(format!("{dir}/guest_{w}x{h}.ans"), out).unwrap();
    }
}

/// Dev helper: `SNAP_DIR=/tmp/x cargo test snap_social` writes the dog chasing a toy
/// mouse and fetching (barking) with a squid or a cat guest, a few frames each.
#[test]
fn snap_social() {
    let Ok(dir) = std::env::var("SNAP_DIR") else {
        return;
    };
    let save = |a: &App, name: &str| {
        let cv = crate::art::render(a, false);
        let mut out = String::new();
        for y in 0..cv.h {
            for x in 0..cv.w {
                let c = cv.cells[y * cv.w + x];
                match c.fg {
                    Some((r, g, b)) => out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}", c.ch)),
                    None => out.push_str(&format!("\x1b[0m{}", c.ch)),
                }
            }
            out.push_str("\x1b[0m\n");
        }
        std::fs::write(format!("{dir}/{name}.ans"), out).unwrap();
    };
    let mut a = dog(120, 40, 1);
    a.enable_social(1);
    a.on_msg(2, Msg::Mouse);
    for i in 0..40 {
        for _ in 0..3 {
            a.update(1.0 / 16.0);
        }
        save(&a, &format!("mouse{i:02}"));
    }
    for (name, arrive) in [("squid", Msg::Arrive(0)), ("cat", Msg::ArriveCat(2))] {
        let mut a = guest_of(120, 40, 8.0, arrive);
        a.press(Key::Play);
        for i in 0..16 {
            for _ in 0..3 {
                a.update(1.0 / 16.0);
                hello(&mut a, 2, false);
            }
            save(&a, &format!("bark_{name}{i:02}"));
        }
    }
}

#[test]
fn dog_space_with_neighbor_sends_bark_not_ink() {
    let mut a = dog(120, 40, 1);
    a.enable_social(1);
    hello(&mut a, 2, false);
    let mut barks = 0;
    for _ in 0..30 {
        a.press(Key::Play);
        for _ in 0..3 {
            a.update(0.0625);
            hello(&mut a, 2, false);
        }
        for (_, m) in a.outbox.drain(..) {
            assert!(!matches!(m, Msg::Ink | Msg::Mouse));
            barks += (m == Msg::Bark) as u32;
        }
    }
    assert!((1..=3).contains(&barks), "barks {barks}");
}

#[test]
fn cat_arches_at_bark() {
    let mut c = App::new(120, 40, 1);
    c.init_cat();
    c.init_color(0, false);
    c.enable_social(1);
    c.on_msg(2, Msg::Bark);
    let mut seen = false;
    for _ in 0..60 {
        c.update(0.0625);
        seen |= c.note.as_ref().is_some_and(|n| n.0 == "Hsss!");
    }
    assert!(seen);
}

#[test]
fn squid_jets_off_at_bark_and_returns() {
    let mut s = App::new(120, 40, 2);
    s.enable_social(2);
    s.on_msg(1, Msg::Bark);
    let mut far = 0.0f32;
    for _ in 0..200 {
        s.update(0.0625);
        far = far.max(s.offset().0.abs());
    }
    assert!(far > 10.0, "far {far}");
    assert!(s.scare == 0.0);
}

#[test]
fn dog_chases_mouse_and_shakes_off_ink() {
    let mut a = dog(120, 40, 1);
    a.enable_social(1);
    a.on_msg(2, Msg::Mouse);
    let mut chased = false;
    for _ in 0..80 {
        a.update(0.0625);
        chased |= a.dog.chase.1 > 0.0;
    }
    assert!(chased);
    a.on_msg(2, Msg::Ink);
    let (mut splat, mut shake, mut gone) = (false, false, false);
    for _ in 0..120 {
        a.update(0.0625);
        let had = splat;
        splat |= a.splat.is_some();
        shake |= a.dog_pose().shake > 0.0;
        gone |= had && a.splat.is_none();
    }
    assert!(splat && shake && gone, "{splat} {shake} {gone}");
}

#[test]
fn dog_guest_arrives_by_wire() {
    let mut h = App::new(120, 40, 1);
    h.enable_social(1);
    h.on_msg(2, Msg::ArriveDog(3));
    assert!(h.guests.iter().any(|g| g.kind == Kind::Dog));
}

/// Dev aid: `DUMP=/path BREED=0 cargo test dump_poses -- --ignored` writes the seated,
/// standing, walking and roll frames side by side as ANSI text for `scripts/ansi2png.py`.
#[test]
#[ignore]
fn dump_poses() {
    let Ok(path) = std::env::var("DUMP") else {
        return;
    };
    let breed: usize = std::env::var("BREED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let (w, h) = (120u16, 40u16);
    let mut a = dog(w, h, 5);
    a.init_color(breed, false);
    type Set = Box<dyn Fn(&mut DogPose)>;
    let poses: Vec<(&str, Set)> = vec![
        ("sit", Box::new(|_| {})),
        ("stand", Box::new(|p| p.up = true)),
        (
            "walk0",
            Box::new(|p| {
                p.walking = true;
                p.step = 0.0;
                p.happy_on_the_move();
            }),
        ),
        (
            "walk1",
            Box::new(|p| {
                p.walking = true;
                p.step = 1.6;
                p.happy_on_the_move();
            }),
        ),
        (
            "run",
            Box::new(|p| {
                p.running = true;
                p.step = 0.8;
                p.happy_on_the_move();
            }),
        ),
        (
            "carry",
            Box::new(|p| {
                p.running = true;
                p.step = 2.4;
                p.carry = 2;
            }),
        ),
        ("roll1", Box::new(|p| p.roll = 1.5)),
        ("roll2", Box::new(|p| p.roll = 2.5)),
        ("roll3", Box::new(|p| p.roll = 3.5)),
        ("roll4", Box::new(|p| p.roll = 4.5)),
        ("roll5", Box::new(|p| p.roll = 5.5)),
        ("roll6", Box::new(|p| p.roll = 6.5)),
        ("roll7", Box::new(|p| p.roll = 7.5)),
    ];
    let mut panels = vec![];
    for (name, f) in &poses {
        let mut body = a.dog_host_body();
        f(&mut body.dpose);
        let mut cv = crate::art::Canvas::new(w, h, false);
        crate::dog_art::draw_dog_into(&mut cv, &body, false, 0, w, h);
        let (mut x0, mut x1) = (usize::MAX, 0);
        for y in 0..cv.h {
            for x in 0..cv.w {
                if cv.cells[y * cv.w + x].fg.is_some() {
                    (x0, x1) = (x0.min(x), x1.max(x));
                }
            }
        }
        panels.push((name.to_string(), cv, x0, x1));
    }
    let mut out = String::new();
    for row in panels.chunks(3) {
        out.push_str(
            &row.iter()
                .map(|p| format!("{:<80}", p.0))
                .collect::<String>(),
        );
        out.push('\n');
        for y in 2..h as usize - 9 {
            for (_, cv, x0, x1) in row {
                let mut n = 0;
                for x in *x0..=(*x1).min(*x0 + 79) {
                    let c = cv.cells[y * cv.w + x];
                    match c.fg {
                        Some((r, g, b)) => {
                            out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}\x1b[0m", c.ch))
                        }
                        None => out.push(' '),
                    }
                    n += 1;
                }
                for _ in n..80 {
                    out.push(' ');
                }
            }
            out.push('\n');
        }
    }
    std::fs::write(path, out).unwrap();
}
