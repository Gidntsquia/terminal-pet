//! Animation state machine. No rendering here; `art` draws from this state.
use crate::art::{Body, PRESETS, Palette, geo_s, lerp_pal};
use crate::link::Msg;
use crate::social::{Fx, Guest, Home, In, Peer};
use crate::{capybara, cat, dog};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Yawn,
    LookLeft,
    LookRight,
    InkPuff,
    Stretch,
    Groom,
    SlowBlink,
    // dog idles
    Sniff,
    Dig,
    Nap,
    EarScratch,
    TailSpin,
    Bark,
    // capybara idles
    Graze,
    Soak,
    Flop,
    Bird,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Squid,
    Cat,
    Dog,
    Capybara,
}

/// Idle-time state. Key reactions are layered separately (`React`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    IdleBehavior(Behavior),
}

/// The three stackable key reactions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Feed,
    Pet,
    Play,
}

impl Key {
    fn idx(self) -> usize {
        self as usize
    }
    pub fn msg_for(self, kind: Kind) -> &'static str {
        match kind.pet() {
            Some(p) => p.msg_for(self),
            None => self.msg(),
        }
    }
    pub fn base(self) -> f32 {
        match self {
            Key::Feed => 3.0,
            Key::Pet => 2.6,
            Key::Play => 3.4,
        }
    }
    pub fn msg(self) -> &'static str {
        match self {
            Key::Feed => "Yum!",
            Key::Pet => "Blub blub \u{2665}",
            Key::Play => "Wheee!",
        }
    }
}

/// A running reaction: seconds in, and total length (grows with repeat presses).
#[derive(Clone, Copy, Default, Debug)]
pub struct React {
    pub on: bool,
    pub st: f32,
    pub dur: f32,
}

/// A fish on its way to the mouth; `born` is in feed-reaction time.
pub struct Fish {
    pub born: f32,
    pub from: (f32, f32),
}

/// A thing flying sideways across the screen (tossed fish or ink puff).
pub struct Flyer {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub ink: bool,
    /// A cat's toy mouse (draws `~o`/`o~`).
    pub mouse: bool,
    /// Incoming ink: bursts and startles the squid on reaching this x.
    pub hit_x: Option<f32>,
    /// A local toy mouse / ink aimed at this guest (pid): reaches it when passing its x.
    pub target: Option<u32>,
}

pub struct Bubble {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub ch: char,
    pub phase: f32,
}
pub struct Heart {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub life: f32,
}
pub struct Ink {
    /// A cat's pounce flash rather than squid ink.
    pub spark: bool,
    /// A brown mud cloud (a capybara's splash) rather than squid ink.
    pub mud: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub life: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorChoice {
    Preset(usize),
    Random,
}

pub fn color_list() -> String {
    let mut v: Vec<&str> = PRESETS.iter().map(|p| p.0).collect();
    v.push("random");
    v.join(", ")
}

/// Case-insensitive color name lookup.
pub fn parse_color(s: &str) -> Option<ColorChoice> {
    let s = s.to_ascii_lowercase();
    if s == "random" {
        return Some(ColorChoice::Random);
    }
    PRESETS
        .iter()
        .position(|p| p.0 == s)
        .map(ColorChoice::Preset)
}

/// Preset picked by `--color random` for a seed.
pub fn random_preset(seed: u64) -> usize {
    StdRng::seed_from_u64(seed).random_range(0..PRESETS.len())
}

/// Mouse reaction state for one squid (the host's or a guest's).
#[derive(Clone, Copy, Default, Debug)]
pub struct Touch {
    /// Seconds left in a boop bounce.
    pub boop: f32,
    /// 0..1 curl toward the pointer; follows `held`.
    pub touch: f32,
    pub held: bool,
    pub at: (f32, f32),
    /// -1..1: pointer side relative to the squid's center.
    pub dir: f32,
    /// 0..1: how far the cat tail has swung to the far side (eased).
    pub flip: f32,
    /// Side the tail is heading to (0 or 1); kept after release.
    pub flip_want: f32,
    /// Seconds of ruffle left, and where.
    pub ruffle: f32,
    pub ruffle_at: (f32, f32),
    /// 0..1 smoothed ruffle strength; eases in and out.
    pub ruffle_lvl: f32,
    /// Guests only: seconds of closed eyes and blush left.
    pub stroke: f32,
    /// Purr phase, advances while stroked.
    pub phase: f32,
}

pub const BOOP: f32 = 0.5;
/// Seconds a squid stays puffed after a toy mouse startles it.
pub const STARTLE_T: f32 = 0.6;
/// Seconds for the cat tail to swing fully from one side to the other.
pub const TAIL_SWING: f32 = 0.4;
pub const RUFFLE_NOTCH: f32 = 0.8;

impl Touch {
    pub fn update(&mut self, dt: f32) {
        self.boop = (self.boop - dt).max(0.0);
        self.ruffle = (self.ruffle - dt).max(0.0);
        let rate = if self.ruffle > 0.0 {
            dt / 1.0
        } else {
            -dt / 1.6
        };
        self.ruffle_lvl = (self.ruffle_lvl + rate).clamp(0.0, 1.0);
        self.stroke = (self.stroke - dt).max(0.0);
        let d = if self.held { dt / 0.25 } else { -dt };
        self.touch = (self.touch + d).clamp(0.0, 1.0);
        self.phase += dt * 16.0;
        // The tail follows the pointer side while held and stays put on release.
        if self.held {
            self.flip_want = if self.dir < 0.0 { 1.0 } else { 0.0 };
        }
        // Keep swinging after release so the tail always finishes on one side.
        let step = dt / TAIL_SWING;
        self.flip += (self.flip_want - self.flip).clamp(-step, step);
    }
    /// Cat tail side in -1..1 (1 = rest side); sweeps continuously.
    pub fn tail_side(&self) -> f32 {
        1.0 - 2.0 * self.flip
    }
    /// Downward dip (cells) of the boop bounce.
    pub fn dy(&self) -> f32 {
        // stroke: quick purr wobble while held
        let purr = 0.7 * ease(self.touch) * self.phase.sin();
        if self.boop <= 0.0 {
            return purr;
        }
        // boop: big dip that springs back with a small rebound
        let u = 1.0 - self.boop / BOOP;
        purr + 3.5 * (std::f32::consts::PI * u).sin() * (1.0 - 0.5 * u)
    }
    pub fn lean(&self) -> f32 {
        -self.dir * ease(self.touch)
    }
    pub fn ruffle_k(&self) -> f32 {
        ease(self.ruffle_lvl)
    }
}

/// A mouse event the app reacts to (left button only for Down/Up/Drag).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ptr {
    Down,
    Up,
    Drag,
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Host,
    Guest(usize),
}

struct Drag {
    start: Option<Who>,
    origin: (u16, u16),
    moved: bool,
    on: Option<Who>,
    counted: bool,
    last: (u16, u16),
    acc: f32,
}

const FADE: f32 = 0.5;
/// Counted presses per key within `PRESS_WINDOW` seconds.
pub const PRESS_CAP: usize = 5;
pub const PRESS_WINDOW: f32 = 3.0;
/// Seconds a repeat press adds to a running reaction.
pub const EXTEND: f32 = 1.0;

pub struct App {
    pub mono: bool,
    /// Color-name message and seconds left.
    pub cmsg: Option<(String, f32)>,
    /// Timed message from the visit/message system.
    pub note: Option<(String, f32)>,
    pub kind: Kind,
    pub cat: cat::CatState,
    pub dog: dog::DogState,
    pub capy: capybara::CapyState,
    pub breed_from: usize,
    color: usize,
    pal_from: Palette,
    pub(crate) fade: f32,
    pub state: State,
    pub st: f32,
    pub t: f32,
    pub w: u16,
    pub h: u16,
    pub msg: Option<&'static str>,
    pub bubbles: Vec<Bubble>,
    pub hearts: Vec<Heart>,
    pub ink: Vec<Ink>,
    pub flyers: Vec<Flyer>,
    pub feed: React,
    pub pet: React,
    pub play: React,
    pub fish: Vec<Fish>,
    presses: [Vec<f32>; 6],
    pub(crate) dart_s: f32,
    pub(crate) dart_from: (f32, f32),
    pub target: (f32, f32),
    pub jolt: f32,
    /// Seconds left of a squid's startle at a toy mouse, and the mouse's direction.
    pub startle: f32,
    pub startle_dir: f32,
    /// Ink splat on a cat's fur: (seconds left, x offset from cat centre).
    pub splat: Option<(f32, f32)>,
    /// Seconds left of a squid jetting away from a bark.
    pub scare: f32,
    pub next_idle: f32,
    pub next_blink: f32,
    pub quit: bool,
    /// Horizontal drift: position in -1..=1, current burst (from, to, seconds in).
    pos: f32,
    pub(crate) burst: (f32, f32, f32),
    pub(crate) next_burst: f32,
    pub(crate) rng: StdRng,
    // ---- shared window / visits (see social.rs) ----
    pub scale: f32,
    pub host_dx: f32,
    pub fx: Fx,
    pub social: bool,
    pub pid: u32,
    pub peers: BTreeMap<u32, Peer>,
    pub home: Home,
    pub guests: Vec<Guest>,
    pub reserved: Vec<(u32, f32)>,
    pub inbox: Vec<(f32, In)>,
    pub outbox: Vec<(Option<u32>, Msg)>,
    pub(crate) vrng: StdRng,
    pub(crate) next_visit: f32,
    pub(crate) next_bubble: f32,
    pub(crate) last_fish_send: f32,
    pub(crate) last_ink_send: f32,
    pub(crate) hello_t: f32,
    pub(crate) play_ctl: Option<crate::social::PlayCtl>,
    pub(crate) bag: Vec<crate::social::Mv>,
    pub touch: Touch,
    drag: Option<Drag>,
    msg_t: f32,
    /// Which body drew each cell in the last frame (see `art::Canvas::owner`).
    hit: Vec<u8>,
    /// Session stats (memory only) and whether the `i` info card is open.
    pub stats: crate::stats::Stats,
    pub card: bool,
}

pub(crate) const BURST: f32 = 1.8;

pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl App {
    pub fn new(w: u16, h: u16, seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let next_idle = rng.random_range(10.0..25.0);
        let next_blink = rng.random_range(3.0..7.0);
        App {
            mono: false,
            cmsg: None,
            note: None,
            kind: Kind::Squid,
            cat: cat::CatState::default(),
            dog: dog::DogState::default(),
            capy: capybara::CapyState::default(),
            breed_from: 0,
            color: 0,
            pal_from: PRESETS[0].1,
            fade: 1.0,
            state: State::Idle,
            st: 0.0,
            t: 0.0,
            w,
            h,
            msg: None,
            bubbles: vec![],
            hearts: vec![],
            ink: vec![],
            flyers: vec![],
            feed: React::default(),
            pet: React::default(),
            play: React::default(),
            fish: vec![],
            presses: Default::default(),
            dart_s: 99.0,
            dart_from: (0.0, 0.0),
            target: (0.0, 0.0),
            jolt: 0.0,
            startle: 0.0,
            startle_dir: 0.0,
            splat: None,
            scare: 0.0,
            next_idle,
            next_blink,
            quit: false,
            pos: 0.0,
            burst: (0.0, 0.0, BURST),
            next_burst: 6.0,
            rng,
            scale: 1.0,
            host_dx: 0.0,
            fx: Fx::default(),
            social: false,
            pid: 0,
            peers: BTreeMap::new(),
            home: Home::Home,
            guests: vec![],
            reserved: vec![],
            inbox: vec![],
            outbox: vec![],
            vrng: StdRng::seed_from_u64(seed ^ 0x5eed_5eed_5eed),
            next_visit: f32::MAX,
            next_bubble: f32::MAX,
            last_fish_send: -1000.0,
            last_ink_send: -1000.0,
            hello_t: 0.0,
            play_ctl: None,
            bag: vec![],
            touch: Touch::default(),
            drag: None,
            msg_t: 0.0,
            hit: vec![],
            stats: crate::stats::Stats::default(),
            card: false,
        }
    }

    /// The pet trait object for this process; `None` for the squid.
    pub fn pet(&self) -> Option<&'static dyn crate::pet::Pet> {
        self.kind.pet()
    }

    pub fn geo(&self) -> crate::art::Geo {
        match self.pet() {
            Some(p) => p.geo(self.w, self.h, self.scale),
            None => geo_s(self.w, self.h, self.scale),
        }
    }

    /// Set the starting preset; `announce` shows "I'm <name> today!".
    pub fn init_color(&mut self, idx: usize, announce: bool) {
        self.color = idx;
        self.breed_from = idx;
        self.pal_from = PRESETS[idx.min(PRESETS.len() - 1)].1;
        self.fade = 1.0;
        if announce {
            self.cmsg = Some((format!("I'm {} today!", self.kind_name(idx)), 2.0));
        }
    }

    /// Fade to the next preset (the `c` key).
    pub fn next_color(&mut self) {
        if let Some(p) = self.pet() {
            self.breed_from = self.color;
            self.color = (self.color + 1) % p.breeds().len();
            self.fade = 0.0;
            self.cmsg = Some((format!("I'm a {} today!", self.kind_name(self.color)), 2.0));
            if let Home::Away { host, .. } = self.home {
                self.outbox.push((Some(host), Msg::Color(self.color as u8)));
            }
            return;
        }
        self.pal_from = self.palette();
        self.color = (self.color + 1) % PRESETS.len();
        self.fade = 0.0;
        self.cmsg = Some((format!("{}!", PRESETS[self.color].0), 2.0));
        if let Home::Away { host, .. } = self.home {
            self.outbox.push((Some(host), Msg::Color(self.color as u8)));
        }
    }

    fn kind_name(&self, i: usize) -> &'static str {
        match self.pet() {
            Some(p) => p.breeds()[i],
            None => PRESETS[i].0,
        }
    }

    /// Info-card label for drag seconds: per pet via the `Pet` trait, "Cuddled" for the squid.
    pub fn drag_label(&self) -> &'static str {
        self.pet().map_or("Cuddled", |p| p.drag_label())
    }

    /// The drag gesture as a verb ("cuddle" for the squid).
    pub fn drag_verb(&self) -> &'static str {
        self.pet().map_or("cuddle", |p| p.drag_verb())
    }

    /// Info-card title: pet kind and color / breed, e.g. "Dog · golden".
    pub fn card_title(&self, ascii: bool) -> String {
        let name = self.pet().map_or("squid", |p| p.name());
        let mut c = name.chars();
        let cap = c
            .next()
            .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
            .unwrap_or_default();
        let dot = if ascii { "-" } else { "\u{b7}" };
        format!("{cap} {dot} {}", self.kind_name(self.color))
    }

    /// Current preset index (the target one while fading).
    pub fn color_idx(&self) -> usize {
        self.color
    }

    pub fn palette(&self) -> Palette {
        if self.pet().is_some() {
            return PRESETS[0].1;
        }
        if self.fade >= 1.0 {
            PRESETS[self.color].1
        } else {
            lerp_pal(&self.pal_from, &PRESETS[self.color].1, ease(self.fade))
        }
    }

    fn react_flash(r: &React) -> f32 {
        if !r.on {
            return 0.0;
        }
        ease(r.st / 0.3) * (1.0 - ease((r.st - (r.dur - 0.3)) / 0.3))
    }

    /// 0..1 ring brightness: ramps in 0.3 s on pet/play, out at the end.
    pub fn flash(&self) -> f32 {
        Self::react_flash(&self.pet).max(Self::react_flash(&self.play))
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        self.w = w;
        self.h = h;
        self.hit.clear();
        self.drag = None;
        self.touch.held = false;
        for g in &mut self.guests {
            g.touch.held = false;
        }
    }

    /// Record which body drew each cell in the frame just drawn.
    pub fn set_hit(&mut self, owner: Vec<u8>) {
        self.hit = owner;
    }

    /// Like `owner_at`, but while a squid is ruffling its tentacles sway faster than the
    /// hit map refreshes, so accept a click within 2 cells of it.
    fn who_at(&self, col: u16, row: u16) -> Option<Who> {
        if let Some(w) = self.owner_at(col, row) {
            return Some(w);
        }
        let swaying =
            self.touch.ruffle_lvl > 0.0 || self.guests.iter().any(|g| g.touch.ruffle_lvl > 0.0);
        if !swaying {
            return None;
        }
        for r in 1..=2i32 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let (c, y) = (col as i32 + dx, row as i32 + dy);
                    if c >= 0
                        && y >= 0
                        && let Some(w) = self.owner_at(c as u16, y as u16)
                    {
                        return Some(w);
                    }
                }
            }
        }
        None
    }

    fn owner_at(&self, col: u16, row: u16) -> Option<Who> {
        if col >= self.w || row >= self.h || self.hit.len() != self.w as usize * self.h as usize {
            return None;
        }
        let o = self.hit[row as usize * self.w as usize + col as usize];
        if o == crate::art::NONE {
            return None;
        }
        let o = o as usize;
        if o < self.guests.len() {
            Some(Who::Guest(o))
        } else if matches!(self.home, Home::Away { .. } | Home::Leaving { .. }) {
            None
        } else {
            Some(Who::Host)
        }
    }

    fn touch_of(&mut self, w: Who) -> &mut Touch {
        match w {
            Who::Host => &mut self.touch,
            Who::Guest(i) => &mut self.guests[i].touch,
        }
    }

    pub(crate) fn set_msg(&mut self, m: &'static str) {
        self.msg = Some(m);
        self.msg_t = 1.5;
    }

    fn add_heart(&mut self, col: u16, row: u16) {
        if self.hearts.len() < 60 {
            self.hearts.push(Heart {
                x: col as f32,
                y: row as f32,
                age: 0.0,
                life: 1.2,
            });
        }
    }

    /// A mouse event at a cell. Misses (water, text, effects) do nothing.
    pub fn pointer(&mut self, ev: Ptr, col: u16, row: u16) {
        let who = self.who_at(col, row);
        match ev {
            Ptr::Down => {
                self.drag = Some(Drag {
                    start: who,
                    origin: (col, row),
                    moved: false,
                    on: None,
                    counted: false,
                    last: (col, row),
                    acc: 0.0,
                });
            }
            Ptr::Drag => {
                let Some(mut d) = self.drag.take() else {
                    return;
                };
                // a one-cell wobble of the hand is still a click
                if col.abs_diff(d.origin.0).max(row.abs_diff(d.origin.1)) > 1 {
                    d.moved = true;
                }
                if let Some(w) = who {
                    if d.on != Some(w) {
                        if let Some(old) = d.on {
                            self.touch_of(old).held = false;
                        }
                        d.on = Some(w);
                        d.counted = self.count_slot(4);
                        d.acc = 0.0;
                        d.last = (col, row);
                        if d.counted {
                            self.add_heart(col, row);
                        }
                    }
                    let (cx, half) = match w {
                        Who::Host => (self.geo().cx as f32 + self.offset().0, self.geo().maxw),
                        Who::Guest(i) => (self.guests[i].x, self.geo().maxw),
                    };
                    let t = self.touch_of(w);
                    t.held = true;
                    t.at = (col as f32, row as f32);
                    t.dir = ((col as f32 - cx) / half).clamp(-1.0, 1.0);
                    if d.counted {
                        let step = (col.abs_diff(d.last.0)).max(row.abs_diff(d.last.1));
                        d.acc += step as f32;
                        d.last = (col, row);
                        while d.acc >= 2.0 {
                            d.acc -= 2.0;
                            self.add_heart(col, row);
                        }
                        self.set_msg(Key::Pet.msg_for(self.kind));
                        match w {
                            Who::Host => {
                                self.stats.drag_left = 1.0;
                                let p = &mut self.pet;
                                if p.on {
                                    p.dur = p.dur.max(p.st + 1.0);
                                } else {
                                    *p = React {
                                        on: true,
                                        st: 0.0,
                                        dur: 1.0,
                                    };
                                }
                            }
                            Who::Guest(i) => self.guests[i].touch.stroke = 1.0,
                        }
                    }
                } else if let Some(old) = d.on.take() {
                    self.touch_of(old).held = false;
                }
                self.drag = Some(d);
            }
            Ptr::Up => {
                let Some(d) = self.drag.take() else {
                    return;
                };
                if let Some(w) = d.on {
                    self.touch_of(w).held = false;
                }
                if !d.moved
                    && let Some(w) = d.start
                    && self.count_slot(3)
                {
                    if w == Who::Host {
                        self.stats.booped += 1;
                    }
                    self.touch_of(w).boop = BOOP;
                    self.add_heart(col, row);
                    self.set_msg(self.pet().map_or("Boop!", |p| p.boop_msg()));
                }
            }
            Ptr::Scroll => {
                let Some(w) = who else {
                    return;
                };
                if !self.count_slot(5) {
                    return;
                }
                let t = self.touch_of(w);
                t.ruffle = (t.ruffle + RUFFLE_NOTCH).min(3.0 * RUFFLE_NOTCH);
                t.ruffle_at = (col as f32, row as f32);
                if let Some(p) = self.pet() {
                    p.on_ruffle(self, col, row);
                    return;
                }
                self.set_msg("Hehe~");
                for _ in 0..self.rng.random_range(1..=2) {
                    self.bubbles.push(Bubble {
                        x: col as f32 + self.rng.random_range(-1.0..=1.0),
                        y: row as f32,
                        vy: self.rng.random_range(2.0..5.0),
                        ch: ['o', 'O', '\u{b0}'][self.rng.random_range(0..3)],
                        phase: self.rng.random_range(0.0..std::f32::consts::TAU),
                    });
                }
            }
        }
    }

    pub fn any_react(&self) -> bool {
        self.feed.on || self.pet.on || self.play.on
    }

    fn react(&mut self, k: Key) -> &mut React {
        match k {
            Key::Feed => &mut self.feed,
            Key::Pet => &mut self.pet,
            Key::Play => &mut self.play,
        }
    }

    /// Seconds of unused window: true if the press counts (at most 5 per key per 3 s).
    fn count_press(&mut self, k: Key) -> bool {
        self.count_slot(k.idx())
    }

    /// Mouse gestures (3 = boop, 4 = stroke, 5 = ruffle) have their own caps so they combine.
    fn count_slot(&mut self, slot: usize) -> bool {
        let t = self.t;
        let p = &mut self.presses[slot];
        p.retain(|&x| t - x < PRESS_WINDOW);
        if p.len() >= PRESS_CAP {
            return false;
        }
        p.push(t);
        true
    }

    /// A feed / pet / play key press. Reactions layer; repeats add and extend.
    /// Returns whether the press counted.
    pub fn press(&mut self, k: Key) -> bool {
        if matches!(self.home, Home::Away { .. } | Home::Leaving { .. }) {
            return false;
        }
        if !self.count_press(k) {
            return false;
        }
        match k {
            Key::Feed => self.stats.fed += 1,
            Key::Pet => self.stats.petted += 1,
            Key::Play => {}
        }
        self.msg = Some(k.msg_for(self.kind));
        self.state = State::Idle;
        if let Some(p) = self.pet() {
            p.on_press(self, k);
        } else {
            self.squid_press(k);
        }
        if self.social {
            self.after_press(k);
        }
        true
    }

    /// The squid's own key reactions (not routed through the `Pet` trait).
    fn squid_press(&mut self, k: Key) {
        let g = self.geo();
        match k {
            Key::Feed => {
                let from = (self.mouth_x(), -1.0);
                self.add_fish(from);
            }
            Key::Pet => {
                self.bump(k, 0.0);
                let n = self.rng.random_range(3..=6);
                for _ in 0..n {
                    let x = self.spawn_x() + self.rng.random_range(-g.hwh..=g.hwh);
                    let y = (g.top + g.mh / 2) as f32;
                    let age = -self.rng.random_range(0.0..0.6);
                    self.hearts.push(Heart {
                        x,
                        y,
                        age,
                        life: 2.0,
                    });
                }
            }
            Key::Play => {
                self.bump(k, 3.4);
                let (px, py) = self.dart_offset();
                self.dart_from = (px, py);
                self.dart_s = 0.0;
                let lim = (self.w as f32 / 2.0 - g.maxw * 2.2).max(0.0);
                self.target = (
                    self.rng.random_range(-lim..=lim),
                    self.rng.random_range(-1.0..=2.0),
                );
                self.spawn_ink(self.spawn_x(), (g.top + g.mh) as f32, 50, 1.0);
            }
        }
    }

    /// Start the reaction, or extend a running one. `need` = minimum seconds left.
    pub(crate) fn bump(&mut self, k: Key, need: f32) {
        let base = k.base();
        let r = self.react(k);
        if r.on {
            r.dur = (r.dur + EXTEND).max(r.st + need);
        } else {
            *r = React {
                on: true,
                st: 0.0,
                dur: base,
            };
        }
    }

    pub(crate) fn add_fish(&mut self, from: (f32, f32)) {
        self.bump(Key::Feed, 3.0);
        let born = self.feed.st;
        self.fish.push(Fish { born, from });
    }

    fn spawn_ink(&mut self, x: f32, y: f32, n: usize, speed: f32) {
        for _ in 0..n {
            let a = self.rng.random_range(0.0..std::f32::consts::TAU);
            let s = self.rng.random_range(3.0..14.0) * speed;
            self.ink.push(Ink {
                spark: false,
                mud: false,
                x,
                y,
                vx: a.cos() * s * 2.0,
                vy: a.sin() * s,
                age: 0.0,
                life: self.rng.random_range(1.0..2.2),
            });
        }
    }

    /// Ink puff for effects that are not tied to the main rng stream.
    pub(crate) fn spawn_ink_v(&mut self, x: f32, y: f32, n: usize, vx: f32, spread: f32) {
        for _ in 0..n {
            let s = self.vrng.random_range(0.6..1.0);
            self.ink.push(Ink {
                spark: false,
                mud: false,
                x,
                y,
                vx: vx * s + self.vrng.random_range(-spread..=spread),
                vy: self.vrng.random_range(-4.0..4.0),
                age: 0.0,
                life: self.vrng.random_range(1.0..1.8),
            });
        }
    }

    /// Where a spawned effect appears: the squid's resting center.
    pub fn spawn_x(&self) -> f32 {
        self.geo().cx as f32 + self.host_dx + self.wander()
    }

    fn start_idle(&mut self, b: Behavior) {
        self.state = State::IdleBehavior(b);
        self.st = 0.0;
        let g = self.geo();
        if let Some(p) = self.pet() {
            p.start_idle(self, b);
        } else if b == Behavior::InkPuff {
            self.spawn_ink(self.spawn_x(), (g.top + g.mh) as f32, 14, 0.5)
        }
    }

    pub fn idle_duration(b: Behavior) -> f32 {
        match b {
            Behavior::InkPuff => 1.4,
            Behavior::Stretch => 2.6,
            Behavior::Groom => 3.0,
            Behavior::SlowBlink => 1.4,
            Behavior::Sniff => 3.0,
            Behavior::Dig => 4.0,
            Behavior::Nap => 8.0,
            Behavior::EarScratch => 2.2,
            Behavior::TailSpin => 3.0,
            Behavior::Bark => 1.8,
            Behavior::Graze => 5.0,
            Behavior::Soak => 14.0,
            Behavior::Flop => 9.0,
            Behavior::Bird => 6.5,
            _ => 1.8,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.stats.update(dt, self.touch.ruffle > 0.0);
        self.t += dt;
        self.st += dt;
        if self.fade < 1.0 {
            self.fade = (self.fade + dt / FADE).min(1.0);
        }
        if let Some((_, left)) = &mut self.cmsg {
            *left -= dt;
            if *left <= 0.0 {
                self.cmsg = None;
            }
        }
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left <= 0.0 {
                self.note = None;
            }
        }
        // Fish-like drift: mostly still, an occasional short burst to a new spot.
        if self.burst.2 < BURST {
            self.burst.2 += dt;
            self.pos = self.burst.0 + (self.burst.1 - self.burst.0) * ease(self.burst.2 / BURST);
            if self.burst.2 >= BURST {
                self.pos = self.burst.1;
                self.next_burst = self.t + self.rng.random_range(10.0..25.0);
            }
        } else if self.t >= self.next_burst {
            let mut to = self.rng.random_range(-1.0..=1.0f32);
            if (to - self.pos).abs() < 0.4 {
                to = if self.pos > 0.0 {
                    self.pos - 0.6
                } else {
                    self.pos + 0.6
                };
            }
            self.burst = (self.pos, to.clamp(-1.0, 1.0), 0.0);
        }
        if let State::IdleBehavior(b) = self.state
            && self.st >= Self::idle_duration(b)
        {
            self.state = State::Idle;
            self.st = 0.0;
            self.next_idle = self.t + self.rng.random_range(10.0..25.0);
        }
        // Layered key reactions: each runs its own clock.
        let was = self.any_react();
        for r in [&mut self.feed, &mut self.pet, &mut self.play] {
            if r.on {
                r.st += dt;
                if r.st >= r.dur {
                    r.on = false;
                }
            }
        }
        self.dart_s += dt;
        if self.feed.on {
            let st = self.feed.st;
            self.fish.retain(|f| st - f.born <= 2.9);
        } else {
            self.fish.clear();
        }
        if was && !self.any_react() {
            self.msg = None;
            self.next_idle = self.t + self.rng.random_range(10.0..25.0);
        }
        if self.state == State::Idle && !self.any_react() && self.t >= self.next_idle {
            let b = if let Some(p) = self.pet() {
                p.pick_idle(self)
            } else {
                match self.rng.random_range(0..4) {
                    0 => Behavior::Yawn,
                    1 => Behavior::LookLeft,
                    2 => Behavior::LookRight,
                    _ => Behavior::InkPuff,
                }
            };
            self.start_idle(b);
        }
        if self.t >= self.next_blink + 0.15 {
            self.next_blink = self.t + self.rng.random_range(3.0..7.0);
        }
        // bubbles
        let g = self.geo();
        if let Some(p) = self.pet() {
            p.update(self, dt);
        } else if self.bubbles.len() < 40 && self.rng.random_range(0.0..1.0) < 3.0 * dt {
            let x = self.spawn_x() + self.rng.random_range(-g.maxw * 1.4..=g.maxw * 1.4);
            self.bubbles.push(Bubble {
                x,
                y: (g.top + g.mh) as f32,
                vy: self.rng.random_range(2.0..5.0),
                ch: ['o', 'O', '\u{b0}'][self.rng.random_range(0..3)],
                phase: self.rng.random_range(0.0..std::f32::consts::TAU),
            });
        }
        if self.kind == Kind::Squid {
            for b in &mut self.bubbles {
                b.y -= b.vy * dt;
            }
        }
        self.bubbles.retain(|b| b.y >= -1.0);
        for h in &mut self.hearts {
            h.age += dt;
            if h.age > 0.0 {
                h.y -= 4.0 * dt;
            }
        }
        self.hearts.retain(|h| h.age < h.life);
        for i in &mut self.ink {
            i.age += dt;
            i.x += i.vx * dt;
            i.y += i.vy * dt;
            let k = (1.0 - 2.5 * dt).max(0.0);
            i.vx *= k;
            i.vy *= k;
        }
        self.ink.retain(|i| i.age < i.life);
        self.jolt = (self.jolt - dt).max(0.0);
        self.scare = (self.scare - dt).max(0.0);
        self.startle = (self.startle - dt).max(0.0);
        if let Some((l, x)) = self.splat {
            self.splat = (l > dt).then_some((l - dt, x));
        }
        self.touch.update(dt);
        for g in &mut self.guests {
            g.touch.update(dt);
        }
        if self.msg_t > 0.0 {
            self.msg_t -= dt;
            if self.msg_t <= 0.0 && !self.any_react() {
                self.msg = None;
            }
        }
        self.update_flyers(dt);
        if self.social {
            self.social_update(dt);
        }
    }

    // ---- derived animation parameters ----
    pub fn fish_age(&self, f: &Fish) -> f32 {
        self.feed.st - f.born
    }
    pub fn puff(&self) -> f32 {
        let sp = if self.startle > 0.0 && self.pet().is_none() {
            1.0 + 0.3 * (std::f32::consts::PI * (1.0 - self.startle / STARTLE_T)).sin()
        } else {
            1.0
        };
        if !self.feed.on {
            return sp;
        }
        self.fish
            .iter()
            .map(|f| self.fish_age(f))
            .filter(|a| (1.2..2.2).contains(a))
            .map(|a| 1.0 + 0.25 * (std::f32::consts::PI * (a - 1.2)).sin())
            .fold(sp, f32::max)
    }
    pub fn curl(&self) -> f32 {
        if !self.feed.on {
            return 0.0;
        }
        self.fish
            .iter()
            .map(|f| {
                let a = self.fish_age(f);
                ease((a - 1.0) / 0.4) * (1.0 - ease((a - 2.4) / 0.5))
            })
            .fold(0.0, f32::max)
    }
    pub fn blush(&self) -> f32 {
        let r = &self.pet;
        if !r.on {
            return 0.0;
        }
        ease(r.st / 0.3) * (1.0 - ease((r.st - (r.dur - 0.5)) / 0.5))
    }
    pub fn eyes_closed(&self) -> bool {
        self.pet.on
    }
    pub fn blinking(&self) -> bool {
        self.t >= self.next_blink && self.t < self.next_blink + 0.15
    }
    pub fn look(&self) -> i32 {
        match self.state {
            State::IdleBehavior(Behavior::LookLeft) if (0.2..1.6).contains(&self.st) => -1,
            State::IdleBehavior(Behavior::LookRight) if (0.2..1.6).contains(&self.st) => 1,
            _ => 0,
        }
    }
    pub fn yawning(&self) -> bool {
        matches!(self.state, State::IdleBehavior(Behavior::Yawn)) && (0.2..1.6).contains(&self.st)
    }
    /// Dart offset in cells from the play reaction.
    fn dart_offset(&self) -> (f32, f32) {
        if !self.play.on {
            return (0.0, 0.0);
        }
        let s = self.dart_s;
        let k = if s < 0.3 {
            0.0
        } else if s < 0.7 {
            ease((s - 0.3) / 0.4)
        } else if s < 1.2 {
            1.0
        } else {
            1.0 - ease((s - 1.2) / 2.0)
        };
        let keep = 1.0 - ease(s / 0.5);
        (
            self.target.0 * k + self.dart_from.0 * keep,
            self.target.1 * k + self.dart_from.1 * keep,
        )
    }
    /// (dx, dy) in cells: play dart offset plus idle bob.
    pub fn offset(&self) -> (f32, f32) {
        if let Some(p) = self.pet() {
            return p.offset(self);
        }
        let bob = 1.0 + 0.6 * (self.t * 0.35).sin();
        let (px, py) = self.dart_offset();
        let jolt = if self.jolt > 0.0 {
            -2.0 * (self.jolt / 0.4).min(1.0)
        } else {
            0.0
        };
        let jerk = if self.startle > 0.0 {
            -self.startle_dir * 2.0 * ease(((STARTLE_T - self.startle) / 0.15).min(1.0))
        } else {
            0.0
        };
        (
            px + self.wander()
                + self.host_dx
                + self.home_ox()
                + self.fx.dx
                + jerk
                + self.scare_dx(),
            bob + py + jolt + self.fx.dy + self.touch.dy(),
        )
    }
    /// Sideways offset while the squid jets off-screen and back after a bark.
    fn scare_dx(&self) -> f32 {
        if self.scare <= 0.0 {
            return 0.0;
        }
        let u = 1.0 - self.scare / crate::social::SCARE_T;
        let k = if u < 0.2 {
            ease(u / 0.2)
        } else if u < 0.6 {
            1.0
        } else {
            1.0 - ease((u - 0.6) / 0.4)
        };
        let side = if self.pos >= 0.0 { 1.0 } else { -1.0 };
        side * k * (self.w as f32 / 2.0 + 3.0 * self.geo().maxw + self.h as f32 * 0.5 + 4.0)
    }
    /// Horizontal offset in cells: rests, then drifts in a short burst.
    pub fn wander(&self) -> f32 {
        let g = self.geo();
        let n = 1 + self.guests.len();
        let room = (self.w as f32 / n as f32 / 2.0 - g.maxw * 2.2).max(0.0);
        room * self.pos
    }
    /// Diagonal lean in columns per row; tilts toward the swim direction.
    pub fn lean(&self) -> f32 {
        let (from, to, t) = self.burst;
        let bell = if t < BURST {
            (std::f32::consts::PI * t / BURST).sin()
        } else {
            0.0
        };
        0.2 + 0.4 * (to - from).signum() * bell
    }
    /// Where the host squid's mouth is (columns).
    pub fn mouth_x(&self) -> f32 {
        self.geo().cx as f32 + self.offset().0
    }
    /// Food positions while feeding (one per fish still on screen).
    pub fn foods(&self) -> Vec<(f32, f32)> {
        match self.pet() {
            Some(p) => p.foods(self),
            None => self.default_foods(),
        }
    }
    /// Food on its way to the host's mouth (the shared fall-and-eat path).
    pub fn default_foods(&self) -> Vec<(f32, f32)> {
        if !self.feed.on {
            return vec![];
        }
        let g = self.geo();
        let fy = (g.top + g.mh + g.hh) as f32 + g.al as f32 * 0.5;
        let mx = self.mouth_x();
        self.fish
            .iter()
            .filter_map(|f| {
                let a = self.fish_age(f);
                if !(0.0..=2.4).contains(&a) {
                    return None;
                }
                let k = ease(a / 1.2);
                Some((
                    f.from.0 + (mx - f.from.0) * k,
                    f.from.1 + (fy - f.from.1) * k,
                ))
            })
            .collect()
    }
    /// Draw data for the host squid.
    pub fn host_body(&self) -> Body {
        if let Some(p) = self.pet() {
            return p.host_body(self);
        }
        let g = self.geo();
        let (dx, dy) = self.offset();
        Body {
            pal: self.palette(),
            cx: g.cx,
            dx,
            dy,
            scale: self.scale,
            puff: self.puff(),
            curl: self.curl(),
            blush: self.blush(),
            flash: self.flash(),
            bright: self.fx.bright,
            dark: self.fx.dark,
            look: self.look(),
            closed: self.eyes_closed(),
            blink: self.blinking(),
            yawn: self.yawning(),
            lean: self.lean() + self.touch.lean(),
            food_x: self.foods().last().map_or(g.cx as f32 + dx, |f| f.0),
            t: self.t,
            touch: ease(self.touch.touch),
            touch_at: self.touch.at,
            ruffle: self.touch.ruffle_k(),
            ruffle_at: self.touch.ruffle_at,
            tag: None,
            bang: self.startle > 0.0,
            ..Body::default()
        }
    }
}

#[cfg(test)]
mod tests {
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
}
