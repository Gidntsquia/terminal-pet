//! Procedural drawing of the squid and its world onto a `Canvas`.
use crate::app::App;

pub type Rgb = (u8, u8, u8);
pub const MANTLE: Rgb = (0xB5, 0x40, 0x1F);
pub const ARM: Rgb = (0xD4, 0x52, 0x1E);
pub const PEACH: Rgb = (0xE8, 0xA0, 0x80);
pub const FLUSH: Rgb = (0xFF, 0x5A, 0x2A);

/// A full body palette. `rings` > 0 means blue rings are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub mantle: Rgb,
    pub arm: Rgb,
    pub peach: Rgb,
    pub flush: Rgb,
    pub ring: Rgb,
    pub ring_hi: Rgb,
    pub edge: Rgb,
    pub rings: f32,
}

const fn body(mantle: Rgb, arm: Rgb, peach: Rgb, flush: Rgb) -> Palette {
    Palette {
        mantle,
        arm,
        peach,
        flush,
        ring: arm,
        ring_hi: arm,
        edge: mantle,
        rings: 0.0,
    }
}

/// Cycle order for the `c` key (random is not a preset).
pub const PRESETS: [(&str, Palette); 8] = [
    ("red", body(MANTLE, ARM, PEACH, FLUSH)),
    (
        "purple",
        body(
            (0x6A, 0x2A, 0x9E),
            (0x8A, 0x44, 0xC4),
            (0xD8, 0xB4, 0xF0),
            (0xB8, 0x3C, 0xFF),
        ),
    ),
    (
        "blue",
        body(
            (0x1C, 0x3E, 0x9C),
            (0x2C, 0x62, 0xD4),
            (0x9C, 0xC4, 0xF4),
            (0x2A, 0x7A, 0xFF),
        ),
    ),
    (
        "pink",
        body(
            (0xC0, 0x3C, 0x7C),
            (0xE0, 0x58, 0x98),
            (0xF8, 0xC0, 0xD8),
            (0xFF, 0x3C, 0x9C),
        ),
    ),
    (
        "green",
        body(
            (0x2A, 0x82, 0x2E),
            (0x3C, 0xB0, 0x3C),
            (0xA8, 0xE0, 0xA0),
            (0x2A, 0xE0, 0x50),
        ),
    ),
    (
        "gold",
        body(
            (0xB0, 0x84, 0x10),
            (0xD8, 0xA8, 0x20),
            (0xF8, 0xE4, 0x98),
            (0xFF, 0xC8, 0x00),
        ),
    ),
    (
        "ghost",
        body(
            (0xBE, 0xC4, 0xDA),
            (0xDC, 0xDE, 0xEE),
            (0xFF, 0xFF, 0xFF),
            (0xFF, 0xB0, 0xD0),
        ),
    ),
    (
        "blue-ringed",
        Palette {
            mantle: (0xA8, 0x78, 0x14),
            arm: (0xE0, 0xB4, 0x30),
            peach: (0xFA, 0xE6, 0x9A),
            flush: (0xFF, 0xCC, 0x20),
            ring: (0x34, 0x58, 0xA8),
            ring_hi: (0x10, 0x90, 0xFF),
            edge: (0x4A, 0x2C, 0x10),
            rings: 1.0,
        },
    ),
];

pub fn lerp_pal(a: &Palette, b: &Palette, t: f32) -> Palette {
    Palette {
        mantle: lerp(a.mantle, b.mantle, t),
        arm: lerp(a.arm, b.arm, t),
        peach: lerp(a.peach, b.peach, t),
        flush: lerp(a.flush, b.flush, t),
        ring: lerp(a.ring, b.ring, t),
        ring_hi: lerp(a.ring_hi, b.ring_hi, t),
        edge: lerp(a.edge, b.edge, t),
        rings: a.rings + (b.rings - a.rings) * t.clamp(0.0, 1.0),
    }
}

/// 256-color cube index for an RGB value.
pub fn to_indexed((r, g, b): Rgb) -> u8 {
    let q = |v: u8| (v as f32 / 255.0 * 5.0).round() as u8;
    16 + 36 * q(r) + 6 * q(g) + q(b)
}

const EYE: Rgb = (0x12, 0x08, 0x06);
const EYE_RING: Rgb = (0x40, 0x16, 0x0A);
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const HEART: Rgb = (0xE0, 0x20, 0x30);
const BUBBLE: Rgb = (0x9F, 0xE8, 0xF0);
const WEED: Rgb = (0x1E, 0x6B, 0x35);
const WAVE: Rgb = (0x24, 0x44, 0x8C);
const INK: Rgb = (0x50, 0x50, 0x58);
const FOOD: Rgb = (0xF0, 0x9A, 0x3C);
const DIM: Rgb = (0x80, 0x80, 0x80);

#[derive(Clone, Copy)]
pub struct Cell {
    pub ch: char,
    pub fg: Option<Rgb>,
    /// What shows behind a part-filled glyph; `None` is the terminal's own background.
    pub bg: Option<Rgb>,
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<Cell>,
    pub ascii: bool,
    /// Which body (index into `App::bodies`) drew each cell; `NONE` for none.
    pub owner: Vec<u8>,
}

pub const NONE: u8 = 255;

impl Canvas {
    pub fn new(w: u16, h: u16, ascii: bool) -> Self {
        Canvas {
            w: w as usize,
            h: h as usize,
            cells: vec![
                Cell {
                    ch: ' ',
                    fg: None,
                    bg: None
                };
                w as usize * h as usize
            ],
            ascii,
            owner: vec![NONE; w as usize * h as usize],
        }
    }
    pub fn put(&mut self, x: i32, y: i32, ch: char, c: Rgb) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let ch = if self.ascii { asciify(ch) } else { ch };
        self.cells[y as usize * self.w + x as usize] = Cell {
            ch,
            fg: Some(c),
            bg: None,
        };
    }
    pub fn text_center(&mut self, y: i32, s: &str, c: Rgb) {
        let n = s.chars().count() as i32;
        let x0 = (self.w as i32 - n) / 2;
        for (i, ch) in s.chars().enumerate() {
            self.put(x0 + i as i32, y, ch, c);
        }
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: Rgb) {
        for (i, ch) in s.chars().enumerate() {
            self.put(x + i as i32, y, ch, c);
        }
    }
}

fn asciify(c: char) -> char {
    match c {
        '\u{2588}' => '#',
        '\u{2593}' => '%',
        '\u{2592}' => ':',
        '\u{2591}' => '.',
        '\u{2665}' => 'v',
        '\u{25e0}' => '^',
        '\u{25cf}' => '*',
        '\u{25bc}' => 'v',
        '\u{25cb}' => 'o',
        '\u{b0}' => '\'',
        c if c.is_ascii() => c,
        _ => '?',
    }
}

pub fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

/// Squid layout for a terminal size. Pure function of (w, h).
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub cx: i32,
    pub top: i32,
    pub mh: i32,
    pub hh: i32,
    pub al: i32,
    pub maxw: f32,
    pub hwh: f32,
}

pub fn geo(w: u16, h: u16) -> Geo {
    geo_s(w, h, 1.0)
}

/// The squid's eyes sit on the head edge, sized from head height. In a tall, narrow pane the
/// head is narrow but tall, so those eyes become huge for the head (over a third of its width,
/// up to touching each other). Only then shrink them, keeping their shape and their place on
/// the head edge, to the size they have at normal pane sizes relative to the head.
/// Returns (rx, ry) unchanged at every size where the eyes already fit.
pub fn narrow_eye_clamp(hwh: f32, rx: i32, ry: i32) -> (i32, i32) {
    let head_w = 2.0 * hwh + 1.0;
    let max_w = EYE_HEAD_MAX * head_w;
    if (2 * rx + 1) as f32 <= max_w {
        return (rx, ry);
    }
    let rx2 = (((max_w - 1.0) / 2.0).floor() as i32).clamp(1, rx);
    let ry2 = ((ry * rx2) as f32 / rx as f32).round() as i32;
    (rx2, ry2.clamp(1, ry))
}

/// Largest eye width / head width at which the old eye size is kept (normal panes are
/// 0.19-0.32; 40x40 is 0.38 but already at the smallest round eye).
const EYE_HEAD_MAX: f32 = 0.36;

/// Layout at a size factor (1.0 = solo size; smaller when guests share the window).
pub fn geo_s(w: u16, h: u16, scale: f32) -> Geo {
    let total = ((h as f32 * 0.8 * scale).round() as i32).max(8);
    let mh = (total as f32 * 0.42).round() as i32;
    let hh = ((total as f32 * 0.14).round() as i32).max(3);
    let al = (total - mh - hh).max(2);
    let maxw = (w as f32 * 0.24 * scale).min(total as f32 * 0.6).max(3.0);
    Geo {
        cx: w as i32 / 2,
        top: 0,
        mh,
        hh,
        al,
        maxw,
        hwh: maxw * 0.7,
    }
}

/// Everything needed to draw one squid (the host's or a guest's).
#[derive(Clone, Debug)]
pub struct Body {
    pub pal: Palette,
    pub cx: i32,
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub puff: f32,
    pub curl: f32,
    pub blush: f32,
    pub flash: f32,
    pub bright: f32,
    pub dark: f32,
    pub look: i32,
    pub closed: bool,
    pub blink: bool,
    pub yawn: bool,
    pub lean: f32,
    pub food_x: f32,
    pub t: f32,
    /// Mouse touch: curl strength, pointer cell, ruffle strength, ruffle cell.
    pub touch: f32,
    pub touch_at: (f32, f32),
    pub ruffle: f32,
    pub ruffle_at: (f32, f32),
    /// Floating label (e.g. "guest") and its top-row x.
    pub tag: Option<&'static str>,
    // ---- cat only ----
    pub kind: crate::app::Kind,
    pub breed: usize,
    pub breed_from: usize,
    pub bfade: f32,
    pub boop: f32,
    pub pose: crate::cat::CatPose,
    pub head_dy: f32,
    pub dir: f32,
    /// Cat tail side, -1..1.
    pub tail: f32,
    /// Startled: show `!` above the head.
    pub bang: bool,
    /// Ink splat on the fur: (seconds left, x offset).
    pub splat: Option<(f32, f32)>,
    /// 0..1 mud flecks on the coat (after a capybara's splash or roll).
    pub mud: f32,
    // ---- dog only ----
    pub dpose: crate::dog::DogPose,
    // ---- capybara only ----
    pub cpose: crate::capybara::CapyPose,
}

impl Default for Body {
    fn default() -> Self {
        Body {
            pal: PRESETS[0].1,
            cx: 0,
            dx: 0.0,
            dy: 0.0,
            scale: 1.0,
            puff: 1.0,
            curl: 0.0,
            blush: 0.0,
            flash: 0.0,
            bright: 0.0,
            dark: 0.0,
            look: 0,
            closed: false,
            blink: false,
            yawn: false,
            lean: 0.0,
            food_x: 0.0,
            t: 0.0,
            touch: 0.0,
            touch_at: (0.0, 0.0),
            ruffle: 0.0,
            ruffle_at: (0.0, 0.0),
            tag: None,
            kind: crate::app::Kind::Squid,
            breed: 0,
            breed_from: 0,
            bfade: 1.0,
            boop: 0.0,
            pose: Default::default(),
            head_dy: 0.0,
            dir: 0.0,
            tail: 1.0,
            bang: false,
            splat: None,
            mud: 0.0,
            dpose: Default::default(),
            cpose: Default::default(),
        }
    }
}

fn tone(p: &Palette, bright: f32, dark: f32) -> Palette {
    let f = |c: Rgb| {
        let c = lerp(c, WHITE, 0.4 * bright);
        lerp(c, (0x30, 0x30, 0x38), 0.8 * dark)
    };
    Palette {
        mantle: f(p.mantle),
        arm: f(p.arm),
        peach: f(p.peach),
        flush: f(p.flush),
        ring: f(p.ring),
        ring_hi: f(p.ring_hi),
        edge: f(p.edge),
        rings: p.rings,
    }
}

pub fn render(app: &App, ascii: bool) -> Canvas {
    let (w, h) = (app.w, app.h);
    let mut cv = Canvas::new(w, h, ascii);
    if w < 40 || h < 12 {
        cv.text_center(h as i32 / 2, "terminal too small (min 40x12)", PEACH);
        return cv;
    }
    let pet = app.pet();
    if let Some(p) = pet {
        p.draw_scene(&mut cv, app);
    } else {
        draw_world(&mut cv, app);
    }
    draw_bubbles(&mut cv, app);
    let bodies = app.bodies();
    for (i, b) in bodies.iter().enumerate() {
        if let Some(p) = b.kind.pet() {
            p.draw_body(&mut cv, b, app, i as u8);
        } else {
            draw_squid(&mut cv, b, app, i as u8);
        }
    }
    draw_fx(&mut cv, app);
    for b in &bodies {
        if let Some(tag) = b.tag {
            let x = b.cx + b.dx.round() as i32 - tag.len() as i32 / 2;
            cv.text(x, 0, tag, PEACH);
        }
    }
    let hh = h as i32;
    if let Some((m, _)) = &app.cmsg {
        cv.text_center(hh - 2, m, PEACH);
    } else if let Some((m, _)) = &app.note {
        cv.text_center(hh - 2, m, PEACH);
    } else if let Some(m) = app.msg {
        cv.text_center(hh - 2, m, PEACH);
    } else if app.is_away() {
        cv.text_center(hh - 2, "Out visiting!", PEACH);
    }
    cv.text_center(hh - 1, hints(app), DIM);
    cv
}

/// The bottom key hint line of the scene (without the info-card additions).
fn hints(app: &App) -> &'static str {
    match (app.pet(), app.social) {
        (None, true) => "[f] feed   [p] pet   [space] play   [v] visit   [c] color   [q] quit",
        (None, false) => "[f] feed   [p] pet   [space] play   [c] color   [q] quit",
        (Some(p), social) => p.hints(social),
    }
}

/// A full frame: the scene from `render`, then the footer with `[i] info` and the age, and
/// the info card when it is open. Kept apart from `render` so the squid scene stays
/// byte-identical (golden test).
pub fn frame(app: &App, ascii: bool) -> Canvas {
    let mut cv = render(app, ascii);
    if app.w < 40 || app.h < 12 {
        return cv;
    }
    draw_footer(&mut cv, app);
    if app.card {
        draw_card(&mut cv, app);
    }
    cv
}

/// Footer pieces that fit in `room` columns: drops the piece left of `[i] info` (breed,
/// visit, play...) until they fit, joined with 3 spaces, or 2 when that is what fits.
pub fn footer_line(app: &App, room: usize) -> String {
    let mut parts: Vec<String> = hints(app).split("   ").map(str::to_string).collect();
    let q = parts.len() - 1;
    parts.insert(q, "[i] info".into());
    parts.insert(q, format!("[drag] {}", app.drag_verb()));
    loop {
        for sep in ["   ", "  "] {
            let s = parts.join(sep);
            if s.chars().count() <= room {
                return s;
            }
        }
        let i = parts.len() - 2; // `[i] info`
        if i == 0 {
            return parts.join(" ").chars().take(room).collect();
        }
        parts.remove(i - 1);
    }
}

fn draw_footer(cv: &mut Canvas, app: &App) {
    let (w, y) = (cv.w as i32, cv.h as i32 - 1);
    for x in 0..w {
        cv.cells[y as usize * cv.w + x as usize] = Cell {
            ch: ' ',
            fg: None,
            bg: None,
        };
    }
    let age = format!("age {}", crate::stats::short(app.stats.age));
    let ax = w - age.chars().count() as i32 - 1;
    cv.text(ax, y, &age, DIM);
    let line = footer_line(app, (ax - 2).max(0) as usize);
    let n = line.chars().count() as i32;
    let x0 = ((w - n) / 2).min(ax - 2 - n).max(0);
    cv.text(x0, y, &line, DIM);
}

/// Rows and columns of the info card.
pub const CARD_H: i32 = 9;
pub const CARD_W: i32 = 30;

/// The `i` info card, centered over the scene: kind and breed, then the session stats.
fn draw_card(cv: &mut Canvas, app: &App) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    let x0 = (w - CARD_W) / 2;
    let y0 = ((h - 1 - CARD_H) / 2).max(0);
    let a = cv.ascii;
    let (hz, vt, tl, tr, bl, br) = if a {
        ('-', '|', '+', '+', '+', '+')
    } else {
        (
            '\u{2500}', '\u{2502}', '\u{256d}', '\u{256e}', '\u{2570}', '\u{256f}',
        )
    };
    for y in y0..y0 + CARD_H {
        for x in x0..x0 + CARD_W {
            let edge_y = y == y0 || y == y0 + CARD_H - 1;
            let edge_x = x == x0 || x == x0 + CARD_W - 1;
            let ch = match (edge_y, edge_x) {
                (true, true) => match (y == y0, x == x0) {
                    (true, true) => tl,
                    (true, false) => tr,
                    (false, true) => bl,
                    (false, false) => br,
                },
                (true, false) => hz,
                (false, true) => vt,
                _ => ' ',
            };
            cv.put(x, y, ch, DIM);
            if x >= 0 && y >= 0 && (x as usize) < cv.w && (y as usize) < cv.h {
                cv.owner[y as usize * cv.w + x as usize] = NONE;
            }
        }
    }
    let close = " [i] close ";
    cv.text(
        x0 + CARD_W - 2 - close.len() as i32,
        y0 + CARD_H - 1,
        close,
        DIM,
    );
    let inner = (CARD_W - 4) as usize;
    let title: String = app.card_title(a).chars().take(inner).collect();
    cv.text(x0 + 2, y0 + 1, &title, PEACH);
    let s = &app.stats;
    let rows = [
        ("Age", crate::stats::long(s.age)),
        ("Fed", s.fed.to_string()),
        ("Petted", s.petted.to_string()),
        ("Booped", s.booped.to_string()),
        ("Ruffled", crate::stats::secs(s.ruffled)),
        (app.drag_label(), crate::stats::secs(s.dragged)),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = y0 + 2 + i as i32;
        cv.text(x0 + 2, y, k, DIM);
        cv.text(x0 + CARD_W - 2 - v.chars().count() as i32, y, v, PEACH);
    }
}

fn draw_world(cv: &mut Canvas, app: &App) {
    let (w, h) = (cv.w as i32, cv.h as i32);
    let t = app.t;
    for x in 0..w {
        if ((x as f32) * 0.6 + t * 2.0).sin() > 0.0 {
            cv.put(x, h - 3, '~', WAVE);
        }
    }
    let mut x = 3;
    let mut i = 0;
    while x < w - 2 {
        let sw = ((t * 1.3 + i as f32).sin() * 1.2).round() as i32;
        cv.put(x + sw, h - 5, '(', WEED);
        cv.put(x, h - 4, ')', WEED);
        x += 8 + (i % 3) * 2;
        i += 1;
    }
}

fn draw_bubbles(cv: &mut Canvas, app: &App) {
    for b in &app.bubbles {
        let x = b.x + (b.y * 0.7 + b.phase).sin() * 0.8;
        cv.put(x.round() as i32, b.y.round() as i32, b.ch, BUBBLE);
    }
}

fn draw_fx(cv: &mut Canvas, app: &App) {
    for i in &app.ink {
        let k = i.age / i.life;
        let ch = if k < 0.4 {
            '\u{2588}'
        } else if k < 0.7 {
            '\u{2593}'
        } else {
            '\u{2592}'
        };
        if i.spark {
            let c = lerp((0xFF, 0xF0, 0xA0), (0xC0, 0x60, 0x20), k);
            cv.put(
                i.x.round() as i32,
                i.y.round() as i32,
                if k < 0.5 { '*' } else { '\'' },
                c,
            );
            continue;
        }
        if i.mud {
            cv.put(
                i.x.round() as i32,
                i.y.round() as i32,
                ch,
                lerp((0x7A, 0x52, 0x30), (0x3A, 0x28, 0x18), k),
            );
            continue;
        }
        cv.put(
            i.x.round() as i32,
            i.y.round() as i32,
            ch,
            lerp(INK, (0x18, 0x18, 0x1c), k),
        );
    }
    for hr in &app.hearts {
        if hr.age >= 0.0 {
            let c = lerp(HEART, (0x40, 0x08, 0x10), (hr.age - 1.0) / 1.0);
            cv.put(hr.x.round() as i32, hr.y.round() as i32, '\u{2665}', c);
        }
    }
    if let Some(p) = app.pet() {
        p.draw_fx(cv, app);
    }
    for (fx, fy) in app.foods().into_iter().filter(|_| app.pet().is_none()) {
        let (x, y) = (fx.round() as i32 - 2, fy.round() as i32);
        cv.text(x, y, "~(o>", FOOD);
        cv.put(x + 2, y, 'o', WHITE);
    }
    for b in app.bodies() {
        let g = app.geo();
        let x = g.cx + b.dx.round() as i32;
        let top = g.top as f32 + b.dy;
        if b.bang {
            cv.text(x, top.round() as i32 - 1, "!", (0xFF, 0xE0, 0x80));
        }
        if let Some((left, ox)) = b.splat {
            let y = top.round() as i32 + g.mh / 2;
            let ch = if left > 1.0 {
                "\u{2593}\u{2588}\u{2592}"
            } else {
                "\u{2592}\u{2591}"
            };
            cv.text(x + ox.round() as i32 - 1, y, ch, INK);
            cv.text(x + ox.round() as i32, y + 1, "\u{2592}", INK);
        }
    }
    for f in &app.flyers {
        let (x, y) = (f.x.round() as i32, f.y.round() as i32);
        if f.mouse {
            let (txt, dx) = if f.vx >= 0.0 { ("~o", -1) } else { ("o~", -1) };
            cv.text(x + dx, y, txt, (0xF0, 0xF0, 0xFF));
        } else if let (Some(p), false) = (app.pet(), f.ink) {
            cv.text(x - 1, y, p.treat_glyph(), (0xE0, 0xA0, 0x50));
        } else if f.ink {
            cv.text(x - 1, y, "\u{2592}\u{2593}\u{2588}", INK);
        } else if f.vx > 0.0 {
            cv.text(x - 2, y, "~(o>", FOOD);
        } else {
            cv.text(x - 2, y, "<o)~", FOOD);
        }
    }
}

/// Draw the squid on a scratch canvas, then shear it (diagonal lean) onto `cv`.
fn draw_squid(cv: &mut Canvas, body: &Body, app: &App, id: u8) {
    let mut sq = Canvas::new(app.w, app.h, cv.ascii);
    draw_squid_upright(&mut sq, body, app.mono);
    let mid = app.h as f32 * 0.4;
    let lean = body.lean;
    for y in 0..sq.h {
        let s = ((y as f32 - mid) * lean).round() as i32;
        for x in 0..sq.w {
            let c = sq.cells[y * sq.w + x];
            if c.fg.is_some() {
                let nx = x as i32 + s;
                if nx >= 0 && (nx as usize) < cv.w {
                    cv.cells[y * cv.w + nx as usize] = c;
                    cv.owner[y * cv.w + nx as usize] = id;
                }
            }
        }
    }
}

fn draw_squid_upright(cv: &mut Canvas, body: &Body, mono: bool) {
    let g = geo_s(cv.w as u16, cv.h as u16, body.scale);
    let (dx, dy) = (body.dx, body.dy);
    let cx = body.cx + dx.round() as i32;
    let top = g.top + dy.round() as i32;
    let puff = body.puff;
    let blush = body.blush;
    let pal = tone(&body.pal, body.bright, body.dark);
    let rings_on = pal.rings > 0.0 && !mono;
    let ring = lerp(pal.ring, pal.ring_hi, body.flash.max(body.bright));
    let mantle = lerp(pal.mantle, pal.flush, blush);
    let arm = lerp(pal.arm, pal.flush, blush * 0.6);
    let t = body.t;
    // mantle wobble: rows near the ruffle pointer shift sideways
    let wob_amp = (g.maxw * 0.12).max(1.0);
    let wob = |y: i32| -> f32 {
        if body.ruffle <= 0.0 {
            return 0.0;
        }
        let prox = (1.0 - (y as f32 - body.ruffle_at.1).abs() / (g.mh as f32 * 0.9)).max(0.0);
        body.ruffle * prox * wob_amp * (t * 14.0 + y as f32 * 0.9).sin()
    };

    // mantle + fins
    let mh = g.mh as f32;
    for r in 0..g.mh {
        let tt = (r as f32 + 0.5) / mh;
        let hw = (g.maxw * puff * tt.powf(0.5) * (1.0 - 0.3 * tt * tt)).max(0.5);
        let y = top + r;
        let off = wob(y);
        let wi = off.round() as i32;
        let n = hw.round() as i32;
        for x in (-n - 2)..=(n + 2) {
            // sub-cell shift: edge cells fade in and out instead of jumping
            let d = x as f32 - off;
            let edge = hw - d.abs();
            if edge <= -0.5 {
                continue;
            }
            let ch = if r == g.mh - 1 || edge < 1.0 {
                if x.abs() > n { '\u{2591}' } else { '\u{2592}' }
            } else if (r + x).rem_euclid(7) == 0 {
                '\u{2593}'
            } else {
                '\u{2588}'
            };
            let c = if r == g.mh - 1 { pal.peach } else { mantle };
            cv.put(cx + x, y, ch, c);
        }
        let cx = cx + wi;
        if rings_on && r < g.mh - 1 {
            for x in (1 - n)..n {
                if (x + 3 * r).rem_euclid(7) == 0 {
                    cv.put(cx + x - 1, y, '\u{2593}', pal.edge);
                    cv.put(cx + x + 1, y, '\u{2593}', pal.edge);
                    cv.put(cx + x, y, '\u{25cb}', ring);
                }
            }
        }
        if tt < 0.55 {
            let fw = g.maxw * 0.4 * puff * (1.0 - (tt - 0.28).abs() / 0.28).max(0.0);
            for k in 1..=(fw.round() as i32) {
                cv.put(cx - n - k, y, '\u{2592}', arm);
                cv.put(cx + n + k, y, '\u{2592}', arm);
            }
        }
    }

    // head
    let y0 = top + g.mh + g.hh;
    let hwh = g.hwh * (1.0 + 0.5 * (puff - 1.0));
    for r in 0..g.hh {
        let t2 = r as f32 / g.hh as f32;
        let hwr = hwh * (1.0 - 0.25 * t2);
        let n = hwr.round() as i32;
        let off = wob(top + g.mh + r);
        for x in (-n - 2)..=(n + 2) {
            let cover = n as f32 + 1.0 - (x as f32 - off).abs();
            if cover <= 0.0 {
                continue;
            }
            let ch = if cover >= 1.0 {
                '\u{2588}'
            } else if cover >= 0.5 {
                '\u{2592}'
            } else {
                '\u{2591}'
            };
            cv.put(cx + x, top + g.mh + r, ch, mantle);
        }
    }
    if blush > 0.0 {
        let ry = (g.hh / 2).max(1);
        for s in [-1, 1] {
            let bx = cx + s * (hwh * 0.9).round() as i32;
            cv.put(bx, top + g.mh + ry + 1, '\u{25cf}', pal.flush);
        }
    }

    // eyes
    // slit eyes on the head edge: round ring, dark centre, shine; scaled by head height
    let ry = (((g.hh - 1) as f32 / 3.0).round() as i32).max(1);
    let rx = if g.hh <= 4 { 2 } else { g.hh - 1 };
    let (rx, ry) = narrow_eye_clamp(hwh, rx, ry);
    let ring_at = 0.7;
    let ey = top + g.mh + g.hh / 2;
    let look = body.look;
    for s in [-1i32, 1] {
        let inset = if ry == 1 {
            (hwh * 0.95).round() as i32
        } else {
            (hwh - rx as f32 * 0.4).round() as i32
        };
        let ex = cx + wob(ey).round() as i32 + s * inset;
        if body.closed {
            for x in -rx..=rx {
                cv.put(ex + x, ey, '\u{25e0}', EYE);
            }
        } else if body.blink {
            for x in -rx..=rx {
                cv.put(ex + x, ey, '-', EYE);
            }
        } else {
            for y in -ry..=ry {
                for x in -rx..=rx {
                    let ryf = if ry == 1 { 1.0 } else { ry as f32 + 0.5 };
                    let d = (x as f32 / rx as f32).powi(2) + (y as f32 / ryf).powi(2);
                    if d <= if ry == 1 { 1.15 } else { 1.0 } {
                        let c = if d > ring_at { EYE_RING } else { EYE };
                        cv.put(ex + x, ey + y, '\u{2588}', c);
                    }
                }
            }
            if ry == 1 {
                cv.put(ex - rx / 2 + look, ey - ry / 2, '\u{25cf}', WHITE);
            } else {
                // pill-shaped shine, kept inside the oval
                let sx = ex - rx / 2 + look - (rx / 4).min(1) + 1;
                for y in 0..(ry / 2).max(1) {
                    for x in 0..(rx / 2) {
                        cv.put(sx + x, ey - ry / 2 + y, '\u{2588}', WHITE);
                    }
                }
            }
        }
    }
    if body.yawn {
        cv.put(cx, y0 - 1, 'O', EYE);
    }

    // arms + 2 long tentacles
    let curl = body.curl;
    let fx = body.food_x;
    // pointer columns in the unsheared drawing (the lean shear is applied afterwards)
    let unshear = |at: (f32, f32)| at.0 - ((at.1 - cv.h as f32 * 0.4) * body.lean).round();
    let pxu = unshear(body.touch_at);
    let rxu = unshear(body.ruffle_at);
    for i in 0..10 {
        let tentacle = i >= 8;
        let (base, len) = if tentacle {
            let s = if i == 8 { -0.3 } else { 0.3 };
            (s * hwh, g.al as f32)
        } else {
            let b = (i as f32 - 3.5) / 3.5 * hwh * 0.9;
            (b, g.al as f32 * (0.7 + 0.05 * (i % 3) as f32))
        };
        let n = len.round() as i32;
        let amp = g.maxw * 0.5;
        let mut prev = cx as f32 + base;
        for k in 0..n {
            let d = k as f32 / len;
            let mut x = cx as f32
                + base * (1.0 + 2.4 * d)
                + amp * d * (t * 2.2 - d * 5.0 + i as f32 * 0.9).sin();
            x += (fx - x) * curl * d;
            let y = y0 + k;
            if body.touch > 0.0 {
                let prox = (1.0 - (x - pxu).abs() / (g.maxw * 0.8)).max(0.0);
                x += (pxu - x) * body.touch * prox * d.sqrt();
            }
            if body.ruffle > 0.0 {
                let prox = (1.0 - (x - rxu).abs() / (g.maxw * 1.6))
                    .max(0.0)
                    .sqrt()
                    .max(0.35)
                    * if body.ruffle_at.1 < y0 as f32 {
                        1.0
                    } else {
                        (1.0 - (y as f32 - body.ruffle_at.1).abs() / (g.al as f32 * 1.5))
                            .max(0.0)
                            .sqrt()
                            .max(0.35)
                    };
                x += body.ruffle
                    * prox
                    * 4.0
                    * d.sqrt()
                    * (t * 14.0 + k as f32 * 0.9 + i as f32).sin();
            }
            let xi = x.round() as i32;
            let slope = x - prev;
            prev = x;
            let club = tentacle && d > 0.85;
            let (ch, c) = if k % 3 == 2 && d > 0.2 {
                if rings_on {
                    ('\u{25cb}', ring)
                } else {
                    ('o', pal.peach)
                }
            } else if d > 0.8 {
                ('\u{2593}', arm)
            } else {
                let _ = slope;
                ('\u{2588}', arm)
            };
            cv.put(xi, y, ch, c);
            if club {
                cv.put(xi - 1, y, '\u{2593}', arm);
                cv.put(xi + 1, y, '\u{2593}', arm);
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
}

#[cfg(test)]
mod eye_tests {
    use super::*;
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
}

#[cfg(test)]
mod golden {
    use super::*;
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
}

#[cfg(test)]
mod ruffle_tests {
    use super::*;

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
}
