use super::*;
use crate::Key;

pub fn capy(w: u16, h: u16, seed: u64) -> App {
    let mut a = App::new(w, h, seed);
    a.init_capy();
    a.init_color(0, false);
    a
}

fn run(a: &mut App, secs: f32) {
    let n = (secs / 0.05).round() as usize;
    for _ in 0..n {
        a.update(0.05);
    }
}

fn start(a: &mut App, i: Idle) {
    let b = i.carrier();
    a.state = State::IdleBehavior(b);
    a.st = 0.0;
    a.capy_start_idle(b);
}

fn ansi_rows(cv: &crate::art::Canvas) -> Vec<String> {
    (0..cv.h)
        .map(|y| {
            let mut out = String::new();
            for x in 0..cv.w {
                let c = cv.cells[y * cv.w + x];
                match c.fg {
                    Some((r, g, b)) => {
                        out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}\x1b[0m", c.ch))
                    }
                    None => out.push(' '),
                }
            }
            out
        })
        .collect()
}

type Set = Box<dyn Fn(&mut CapyPose)>;

/// Every rig pose: rest silhouettes, walk frames, transitions, the big poses.
fn rig_sets() -> Vec<(String, Set)> {
    let mut sets: Vec<(String, Set)> = vec![
        ("sit".into(), Box::new(|_| {})),
        (
            "stand".into(),
            Box::new(|p| p.sil = (Sil::Stand, Sil::Stand, 0.0)),
        ),
    ];
    for q in 0..art::WALK_FRAMES {
        sets.push((
            format!("walk{q}"),
            Box::new(move |p| {
                p.sil = (Sil::Stand, Sil::Stand, 0.0);
                p.walking = true;
                p.step = q as f32;
            }),
        ));
    }
    // the three quarter steps: in-betweens 2, 4 and 6 of the 7
    for k in [0.25f32, 0.5, 0.75] {
        sets.push((
            format!("sit>stand {k}"),
            Box::new(move |p| p.sil = (Sil::Sit, Sil::Stand, art::step_k((k * 8.0) as u8))),
        ));
    }
    sets.push((
        "lie".into(),
        Box::new(|p| p.sil = (Sil::Lie, Sil::Lie, 0.0)),
    ));
    for k in [0.25f32, 0.5, 0.75] {
        sets.push((
            format!("stand>lie {k}"),
            Box::new(move |p| p.sil = (Sil::Stand, Sil::Lie, art::step_k((k * 8.0) as u8))),
        ));
    }
    sets.push((
        "nap".into(),
        Box::new(|p| {
            p.sil = (Sil::Lie, Sil::Lie, 0.0);
            p.asleep = true;
            p.flop = 1.0;
        }),
    ));
    sets.push((
        "graze".into(),
        Box::new(|p| {
            p.sil = (Sil::Stand, Sil::Stand, 0.0);
            p.head_down = 1.0;
        }),
    ));
    sets.push((
        "stretch".into(),
        Box::new(|p| {
            p.sil = (Sil::Stand, Sil::Stand, 0.0);
            p.stretch = 1.0;
        }),
    ));
    sets.push((
        "soak".into(),
        Box::new(|p| {
            p.sil = (Sil::Soak, Sil::Soak, 0.0);
            p.sink = 1.0;
        }),
    ));
    sets.push((
        "stand>soak 0.5".into(),
        Box::new(|p| {
            p.sil = (Sil::Stand, Sil::Soak, 0.5);
            p.sink = 0.5;
        }),
    ));
    sets.push((
        "stand>soak 0.75".into(),
        Box::new(|p| {
            p.sil = (Sil::Stand, Sil::Soak, 0.75);
            p.sink = 0.75;
        }),
    ));
    for (i, _) in ROLL_POSES.iter().enumerate() {
        sets.push((
            format!("roll{i}"),
            Box::new(move |p| p.roll = 1.0 + i as f32 + 0.5),
        ));
    }
    sets.push(("turn".into(), Box::new(|p| p.turn = 1.0)));
    sets.push((
        "walk mirrored".into(),
        Box::new(|p| {
            p.sil = (Sil::Stand, Sil::Stand, 0.0);
            p.walking = true;
            p.face = -p.face;
        }),
    ));
    sets
}

/// The body of one rig pose: a soak over the pool.
fn rig_body(a: &App, name: &str, set: &Set, w: u16, h: u16) -> crate::art::Body {
    let mut body = a.capy_host_body();
    set(&mut body.cpose);
    if name.contains("soak") {
        body.cx = art::soak_x(w, h, 1.0) as _;
        body.dx = 0.0;
    }
    body
}

/// One rig pose drawn alone (the soak at the pool over drawn water).
fn rig_canvas(a: &App, name: &str, set: &Set, w: u16, h: u16) -> crate::art::Canvas {
    let pool = Some(art::pool(w, h));
    let body = rig_body(a, name, set, w, h);
    let mut cv = crate::art::Canvas::new(w, h, false);
    if name.contains("soak") {
        let pl = art::pool(w, h);
        for y in art::soak_line(&pl)..h as i32 {
            for x in pl.vx0()..=pl.x1 {
                cv.put(x, y, '~', (0x30, 0x70, 0xA0));
            }
        }
    }
    art::draw_capy_into(&mut cv, &body, 1, w, h, pool);
    cv
}

/// Rig silhouettes, one per panel: `RIG=file.ans SIZE=96x22 cargo test --lib dump_rig`.
#[test]
fn dump_rig() {
    let Ok(path) = std::env::var("RIG") else {
        return;
    };
    let size = std::env::var("SIZE").unwrap_or("96x22".into());
    let (w, h) = size.split_once('x').unwrap();
    let (w, h): (u16, u16) = (w.parse().unwrap(), h.parse().unwrap());
    let sets = rig_sets();
    let mut a = capy(w, h, 5);
    run(&mut a, 0.3);
    let mut out = String::new();
    for (name, set) in &sets {
        let cv = rig_canvas(&a, name, set, w, h);
        out.push_str(&format!(" {name}\n"));
        for r in ansi_rows(&cv) {
            out.push_str(&r);
            out.push('\n');
        }
    }
    std::fs::write(path, out).unwrap();
}

/// The judge panel's frames (`scripts/capy_panel.sh`): `CAPY_PANEL=dir cargo test --lib
/// capybara::tests::dump_panel` writes `<animation>-<i>.ans`, one 96x22 capture per frame
/// with only the capybara drawn (snout left), for seated, walk, roll, getting up, lying
/// down, graze, stretch and wading into the pool.
#[test]
fn dump_panel() {
    let Ok(dir) = std::env::var("CAPY_PANEL") else {
        return;
    };
    let (w, h) = (96u16, 22u16);
    let mut a = capy(w, h, 5);
    run(&mut a, 0.3);
    art::hush(&mut a);
    let stand = (Sil::Stand, Sil::Stand, 0.0);
    let lie = (Sil::Lie, Sil::Lie, 0.0);
    type Anim = (&'static str, Vec<Set>);
    let mut anims: Vec<Anim> = vec![("seated", vec![Box::new(|_| {})])];
    anims.push((
        "walk",
        (0..8)
            .map(|q| {
                Box::new(move |p: &mut CapyPose| {
                    p.sil = stand;
                    p.walking = true;
                    // the eight frames the judges passed: every other one of the 16
                    p.step = (2 * q) as f32;
                }) as Set
            })
            .collect(),
    ));
    anims.push((
        "roll",
        (0..ROLL_POSES.len())
            .map(|i| Box::new(move |p: &mut CapyPose| p.roll = 1.0 + roll_start(i) + 0.2) as Set)
            .collect(),
    ));
    let change = |from: Sil, to: Sil| -> Vec<Set> {
        let mut v: Vec<Set> = vec![Box::new(move |p: &mut CapyPose| p.sil = (from, from, 0.0))];
        for q in [2u8, 4, 6] {
            v.push(Box::new(move |p: &mut CapyPose| {
                p.sil = (from, to, art::step_k(q))
            }));
        }
        v.push(Box::new(move |p: &mut CapyPose| p.sil = (to, to, 0.0)));
        v
    };
    anims.push(("getup", change(Sil::Sit, Sil::Stand)));
    anims.push(("liedown", change(Sil::Stand, Sil::Lie)));
    anims.push(("situp", change(Sil::Lie, Sil::Sit)));
    anims.push((
        "graze",
        vec![
            Box::new(move |p: &mut CapyPose| p.sil = stand),
            Box::new(move |p: &mut CapyPose| {
                p.sil = stand;
                p.head_down = 1.0;
            }),
        ],
    ));
    anims.push((
        "stretch",
        [0.0f32, 0.5, 1.0]
            .into_iter()
            .map(|k| {
                Box::new(move |p: &mut CapyPose| {
                    p.sil = stand;
                    p.stretch = k;
                }) as Set
            })
            .collect(),
    ));
    anims.push((
        "nap",
        vec![Box::new(move |p: &mut CapyPose| {
            p.sil = lie;
            p.asleep = true;
        })],
    ));
    for (name, sets) in &anims {
        for (i, set) in sets.iter().enumerate() {
            let mut body = a.capy_host_body();
            set(&mut body.cpose);
            body.cpose.face = -1.0;
            let mut cv = crate::art::Canvas::new(w, h, false);
            art::draw_capy_into(&mut cv, &body, 1, w, h, Some(art::pool(w, h)));
            std::fs::write(
                format!("{dir}/{name}-{i}.ans"),
                panel_rows(&cv, |i| cv.owner[i] == 1).join("\n") + "\n",
            )
            .unwrap();
        }
    }
    // wading in: the real soak idle, caught as it goes in, only the capybara kept
    let mut a = capy(w, h, 5);
    run(&mut a, 0.3);
    art::hush(&mut a);
    start(&mut a, Idle::Soak);
    let mut k = 0;
    for _ in 0..2000 {
        a.update(0.02);
        let sink = a.capy_pose().sink;
        if k < 4 && sink >= [0.01, 0.4, 0.75, 1.0][k] {
            let cv = crate::art::frame(&a, false);
            // the capybara and the whole pool it walks into (the same water in every
            // frame, so a piece of it never floats beside the animal)
            let pool = art::pool(w, h);
            let wet = |i: usize| {
                let (x, y) = ((i % cv.w) as i32, (i / cv.w) as i32);
                let blue = |c: Option<(u8, u8, u8)>| c.is_some_and(|(r, _, b)| b > r);
                (blue(cv.cells[i].fg) || blue(cv.cells[i].bg))
                    && !"()_".contains(cv.cells[i].ch)
                    && (pool.x0..=pool.x1).contains(&x)
                    && (pool.top..=pool.bot).contains(&y)
            };
            std::fs::write(
                format!("{dir}/wade-{k}.ans"),
                panel_rows(&cv, |i| cv.owner[i] == 0 || wet(i)).join("\n") + "\n",
            )
            .unwrap();
            k += 1;
        }
    }
    assert_eq!(k, 4, "the soak never went all the way in");
}

/// ANSI rows of the cells `keep` picks (foreground and background colours).
fn panel_rows(cv: &crate::art::Canvas, keep: impl Fn(usize) -> bool) -> Vec<String> {
    (0..cv.h)
        .map(|y| {
            let mut out = String::new();
            for x in 0..cv.w {
                let i = y * cv.w + x;
                let c = cv.cells[i];
                if !keep(i) {
                    out.push(' ');
                    continue;
                }
                if let Some((r, g, b)) = c.bg {
                    out.push_str(&format!("\x1b[48;2;{r};{g};{b}m"));
                }
                match c.fg {
                    Some((r, g, b)) => {
                        out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{}\x1b[0m", c.ch))
                    }
                    None => out.push_str(&format!("{}\x1b[0m", c.ch)),
                }
            }
            out
        })
        .collect()
}

/// Frames for the docs: `DUMP=dir cargo test --lib capybara::tests::dump_frames`
/// writes `poses.ans` (seated, graze, soak, nap, bird, melon, p, roll, muddy side by
/// side) and `capybara-<variant>.ans` for each variant.
#[test]
fn dump_frames() {
    let Ok(dir) = std::env::var("DUMP") else {
        return;
    };
    let (w, h) = (96u16, 22u16);
    type Go = Box<dyn Fn(&mut App)>;
    let shots: Vec<(&str, Go)> = vec![
        ("seated", Box::new(|_| {})),
        (
            "graze",
            Box::new(|a| {
                start(a, Idle::Graze);
                run(a, 2.0);
            }),
        ),
        (
            "soak",
            Box::new(|a| {
                start(a, Idle::Soak);
                run(a, 8.0);
            }),
        ),
        (
            "nap",
            Box::new(|a| {
                start(a, Idle::Nap);
                run(a, 2.5);
            }),
        ),
        (
            "bird",
            Box::new(|a| {
                start(a, Idle::Bird);
                run(a, 2.4);
            }),
        ),
        (
            "melon",
            Box::new(|a| {
                a.press(Key::Feed);
                run(a, 1.3);
            }),
        ),
        (
            "p",
            Box::new(|a| {
                a.press(Key::Pet);
                run(a, 0.6);
            }),
        ),
        (
            "roll",
            Box::new(|a| {
                a.press(Key::Play);
                for _ in 0..400 {
                    a.update(0.05);
                    if art::sil(&a.capy_pose()).0 == Sil::Back {
                        break;
                    }
                }
            }),
        ),
        (
            "muddy",
            Box::new(|a| {
                a.press(Key::Play);
                run(a, 8.0);
            }),
        ),
    ];
    let mut panels = vec![];
    for (name, go) in &shots {
        let mut a = capy(w, h, 5);
        run(&mut a, 0.3);
        art::hush(&mut a);
        go(&mut a);
        let cv = crate::art::frame(&a, false);
        panels.push((name.to_string(), ansi_rows(&cv)));
    }
    let mut out = String::new();
    for row in panels.chunks(3) {
        for (name, _) in row {
            out.push_str(&format!("{:<97}", format!(" {name}")));
        }
        out.push('\n');
        for y in 0..h as usize {
            for (_, rows) in row {
                out.push_str(&rows[y]);
                out.push(' ');
            }
            out.push('\n');
        }
    }
    std::fs::write(format!("{dir}/poses.ans"), out).unwrap();
    for (i, v) in VARIANTS.iter().enumerate() {
        let mut a = capy(w, h, 5);
        a.init_color(i, false);
        run(&mut a, 0.3);
        let cv = crate::art::frame(&a, false);
        let name = v.name.replace(' ', "-");
        std::fs::write(
            format!("{dir}/capybara-{name}.ans"),
            ansi_rows(&cv).join("\n") + "\n",
        )
        .unwrap();
    }
}
