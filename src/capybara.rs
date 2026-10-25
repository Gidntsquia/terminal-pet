//! The capybara: variants, per-capybara animation state and the `App` methods that drive
//! it. Drawing lives in `capybara_art`. Everything here only runs when `App::kind` is
//! `Capybara` (or for a capybara guest's `Body`). `CapyPet` implements the shared `Pet`
//! trait. (Step 2 of the wiki's Adding-a-pet.md: this is the `src/<pet>.rs` file.)
use super::{App, BOOP, Behavior, Heart, Key, Kind, State, ease};
use crate::art::{Body, Canvas, Geo, Rgb};
use crate::capybara_art as art;
use crate::link::Msg;
use crate::pet::{Pet, Throw};
use crate::social::Guest;
use rand::Rng;
use rand::seq::SliceRandom;

/// Something worn or carried that sets a variant apart (all drawn in their own glyphs, so
/// variants stay distinct under `--ascii` and `NO_COLOR=1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    None,
    Yuzu,
    Hat,
    Bow,
    Scarf,
    Glasses,
    Crown,
}

#[derive(Clone, Copy, Debug)]
pub struct Variant {
    pub name: &'static str,
    pub coat: Rgb,
    /// Chest and muzzle.
    pub light: Rgb,
    /// Ears, far legs and feet.
    pub dark: Rgb,
    /// Fur glyph.
    pub fill: char,
    /// Speckle glyph scattered through the fur.
    pub speck: Option<char>,
    pub size: f32,
    pub pup: bool,
    /// Eyes always closed (the snowy one dozes through everything).
    pub sleepy: bool,
    pub extra: Extra,
}

const BROWN: Rgb = (0x9A, 0x66, 0x3C);
const LIGHT: Rgb = (0xC8, 0x98, 0x68);
const DARK: Rgb = (0x5A, 0x3A, 0x22);

const fn v(name: &'static str, extra: Extra) -> Variant {
    Variant {
        name,
        coat: BROWN,
        light: LIGHT,
        dark: DARK,
        fill: '\u{2588}',
        speck: None,
        size: 1.0,
        pup: false,
        sleepy: false,
        extra,
    }
}

/// Cycle order for `c`; the index is the wire value in `Msg::ArriveCapybara`.
pub const VARIANTS: [Variant; 12] = [
    v("brown", Extra::None),
    Variant {
        coat: (0xC8, 0x94, 0x58),
        light: (0xE8, 0xC8, 0x98),
        fill: '\u{2593}',
        ..v("tan", Extra::None)
    },
    Variant {
        coat: (0x5A, 0x3C, 0x26),
        light: (0x7A, 0x58, 0x3A),
        dark: (0x30, 0x20, 0x14),
        speck: Some('@'),
        ..v("dark", Extra::None)
    },
    Variant {
        coat: (0x8A, 0x84, 0x7C),
        light: (0xB0, 0xAA, 0xA0),
        dark: (0x50, 0x4C, 0x48),
        fill: '\u{2593}',
        speck: Some('\u{2592}'),
        ..v("grey", Extra::None)
    },
    Variant {
        coat: (0xB0, 0x7A, 0x48),
        size: 0.72,
        pup: true,
        speck: Some('\u{2593}'),
        ..v("pup", Extra::None)
    },
    v("yuzu", Extra::Yuzu),
    Variant {
        coat: (0xEE, 0xEA, 0xE4),
        light: (0xFF, 0xFF, 0xFF),
        dark: (0xB0, 0xA8, 0xA0),
        speck: Some('\u{2592}'),
        sleepy: true,
        ..v("snowy", Extra::None)
    },
    v("hat", Extra::Hat),
    v("bow", Extra::Bow),
    v("scarf", Extra::Scarf),
    v("glasses", Extra::Glasses),
    v("flower crown", Extra::Crown),
];

/// The roll-over flipbook at the mud patch, one pose per `ROLL_STEP` seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollPose {
    Loaf,
    Side,
    Back,
    Other,
    Belly,
    Sit,
}
pub const ROLL_POSES: [RollPose; 6] = [
    RollPose::Loaf,
    RollPose::Side,
    RollPose::Back,
    RollPose::Other,
    RollPose::Belly,
    RollPose::Sit,
];
pub const ROLL_STEP: f32 = 0.55;
/// Seconds of mud flecks on the coat after a roll or a splash.
pub const MUD_T: f32 = 6.0;
/// Seconds a melon slice flies before the chewing starts.
pub const CHEW_FROM: f32 = 1.0;
/// Seconds of chewing (three bites).
pub const CHEW_T: f32 = 1.5;
/// Seconds a slow blink keeps the eye shut.
const BLINK: f32 = 0.35;
/// Columns per second the capybara waddles.
const WALK: f32 = 12.0;
/// Columns per second while grazing.
const GRAZE_WALK: f32 = 0.8;
/// Lean (columns per row) toward a scratching hand.
const DRAG_LEAN: f32 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CapyPose {
    /// 1 facing right, -1 facing left.
    pub face: f32,
    pub walking: bool,
    pub step: f32,
    /// 0..1 head lowered to the grass (grazing).
    pub head_down: f32,
    /// 0..1 jaw open (chewing grass or melon).
    pub jaw: f32,
    /// 0..1 sunk into the hot spring.
    pub sink: f32,
    /// 0..1 flopped onto its side.
    pub flop: f32,
    pub asleep: bool,
    /// Roll-over flipbook: 0 off, else 1 + seconds / `ROLL_STEP`.
    pub roll: f32,
    /// 0..1 chin lifted for a scratch.
    pub chin: f32,
    pub bliss: bool,
    pub yawn: f32,
    /// -1 looking back, 1 looking ahead, 0 straight.
    pub look: f32,
    pub wide: bool,
    /// Seconds of nose wiggle left (after a boop).
    pub nose: f32,
    /// Ear twitch / flick, -1..1.
    pub ear: f32,
    /// Seconds into the bird-on-head visit.
    pub bird: Option<f32>,
    /// Seconds of dripping left after climbing out of the pool.
    pub drip: f32,
}

impl CapyPose {
    /// Current roll-over pose and progress through it (0..1).
    pub fn roll_pose(&self) -> Option<(RollPose, f32)> {
        if self.roll < 1.0 {
            return None;
        }
        let u = self.roll - 1.0;
        let i = u.floor() as usize;
        ROLL_POSES.get(i).map(|&r| (r, u - i as f32))
    }
}

#[derive(Clone, Debug, Default)]
pub struct CapyState {
    bag: Vec<Behavior>,
    /// Core idles (graze, soak, nap, bird) go first so they all show up early.
    core_done: bool,
    pub face: f32,
    /// Current column of the body centre (0 = not placed yet).
    pub x: f32,
    walking: bool,
    step: f32,
    /// 0..1 sunk into the pool; 0..1 flopped over.
    pub sink: f32,
    pub flop: f32,
    /// Seconds into the roll at the mud patch, once there.
    roll_t: Option<f32>,
    /// Space was pressed: on the way to the mud.
    to_mud: bool,
    pub mud: f32,
    /// A toy mouse to watch: (direction, seconds left).
    watch: (f32, f32),
    flick: f32,
    /// Inked: soaking to wash it off.
    wash: bool,
    head_down: f32,
    chin: f32,
    graze_dir: f32,
    /// Seconds of dripping left after a soak.
    drip: f32,
    /// Next slow blink (seconds) and how many blinks so far.
    blink_at: f32,
    blink_n: u32,
    /// `CAPY_IDLE=graze|soak|nap|bird|yawn`: start that idle soon and repeat it (for showing).
    force: Option<Behavior>,
}

fn tri(s: f32, a: f32, b: f32) -> f32 {
    if s > a && s < b {
        (std::f32::consts::PI * (s - a) / (b - a)).sin()
    } else {
        0.0
    }
}

impl App {
    pub fn init_capy(&mut self) {
        self.kind = Kind::Capybara;
        // facing the pool on its left
        self.capy.face = -1.0;
        self.capy.blink_at = 3.0;
        self.capy.force = std::env::var("CAPY_IDLE")
            .ok()
            .and_then(|s| match s.as_str() {
                "graze" => Some(Behavior::Graze),
                "soak" => Some(Behavior::Soak),
                "nap" | "flop" => Some(Behavior::Flop),
                "bird" => Some(Behavior::Bird),
                "yawn" => Some(Behavior::Yawn),
                _ => None,
            });
        if self.capy.force.is_some() {
            self.next_idle = self.next_idle.min(1.5);
        }
    }

    fn capy_variant(&self) -> &'static Variant {
        art::variant(self.color_idx())
    }

    fn capy_pick_idle(&mut self) -> Behavior {
        if let Some(b) = self.capy.force {
            return b;
        }
        if self.capy.bag.is_empty() {
            let mut core = vec![
                Behavior::Graze,
                Behavior::Soak,
                Behavior::Flop,
                Behavior::Bird,
            ];
            core.shuffle(&mut self.rng);
            let mut rest = vec![
                Behavior::Yawn,
                Behavior::LookLeft,
                Behavior::LookRight,
                Behavior::Graze,
                Behavior::Soak,
                Behavior::Flop,
                Behavior::Bird,
            ];
            rest.shuffle(&mut self.rng);
            // popped from the end: the core four first, the first time round
            self.capy.bag = if self.capy.core_done {
                rest
            } else {
                rest.into_iter().chain(core).collect()
            };
            self.capy.core_done = true;
        }
        let b = self.capy.bag.pop().unwrap_or(Behavior::Graze);
        // with guests on the bank it stays up and out of the water
        match b {
            Behavior::Soak | Behavior::Flop if !self.guests.is_empty() => Behavior::Graze,
            b => b,
        }
    }

    fn capy_start_idle(&mut self, b: Behavior) {
        match b {
            Behavior::Graze => {
                self.capy.graze_dir = self.capy.face;
                self.set_msg("*munch munch*");
            }
            Behavior::Soak => self.set_msg("Hot spring time..."),
            Behavior::Flop => self.set_msg("*flop* Zzz..."),
            Behavior::Bird => self.set_msg("Tweet!"),
            Behavior::Yawn => self.set_msg("*yaaawn*"),
            _ => {}
        }
    }

    /// The column the capybara sits at when nothing calls it elsewhere.
    fn capy_home(&self) -> f32 {
        if self.guests.is_empty() {
            art::home_x(self.w, self.h, self.scale)
        } else {
            self.geo().cx as f32 + self.host_dx
        }
    }

    fn capy_size(&self) -> f32 {
        self.scale * self.capy_variant().size
    }

    /// Where the capybara sits in the hot spring.
    fn pool_x(&self) -> f32 {
        art::soak_x(self.w, self.h, self.capy_size())
    }

    fn soaking(&self) -> bool {
        matches!(self.state, State::IdleBehavior(Behavior::Soak))
    }

    fn capy_target(&self) -> (f32, f32) {
        let home = self.capy_home();
        if self.capy.to_mud || self.capy.roll_t.is_some() {
            return (art::mud_x(self.w, self.h, self.capy_size()), WALK);
        }
        if self.soaking() && self.st < App::idle_duration(Behavior::Soak) - 1.8 {
            return (self.pool_x(), WALK);
        }
        if matches!(self.state, State::IdleBehavior(Behavior::Graze)) && self.st < 4.0 {
            let dx = self.capy.graze_dir * GRAZE_WALK * self.st;
            return (home + dx, GRAZE_WALK * 2.0);
        }
        (home, WALK)
    }

    /// A slow blink: the eye shuts for `BLINK` s every 4-8 s. The gaps come from a hash of
    /// the blink count, so the shared rng stream is never drawn from.
    fn capy_blinking(&self) -> bool {
        self.t >= self.capy.blink_at && self.t < self.capy.blink_at + BLINK
    }

    fn capy_update(&mut self, dt: f32) {
        let c = &mut self.capy;
        if self.t >= c.blink_at + BLINK {
            c.blink_n += 1;
            let mut k = c.blink_n.wrapping_mul(2_654_435_761) ^ 0x9E37_79B9;
            k = (k ^ (k >> 15)).wrapping_mul(2_246_822_519);
            k ^= k >> 13;
            c.blink_at = self.t + 4.0 + 4.0 * (k % 1000) as f32 / 1000.0;
        }
        c.mud = (c.mud - dt).max(0.0);
        c.flick = (c.flick - dt).max(0.0);
        c.watch.1 = (c.watch.1 - dt).max(0.0);
        if self.capy.x == 0.0 {
            self.capy.x = self.capy_home();
        }
        // company: a napping host gets up and a soaking one climbs out (the guests
        // line up on the bank beside a sitting capybara); a wash soak still runs
        let hosting = !self.guests.is_empty();
        let lying = matches!(self.state, State::IdleBehavior(Behavior::Flop))
            || (self.soaking() && !self.capy.wash);
        if hosting && lying {
            self.state = State::Idle;
            self.st = 0.0;
            self.next_idle = self.t + self.rng.random_range(6.0..12.0);
        }
        // a drag wakes the nap
        let flop = matches!(self.state, State::IdleBehavior(Behavior::Flop));
        if flop && self.pet.on && self.capy.flop > 0.5 {
            self.state = State::Idle;
            self.st = 0.0;
            self.next_idle = self.t + self.rng.random_range(10.0..25.0);
            self.set_msg("Mrr? *stretch*");
        }
        let flop = matches!(self.state, State::IdleBehavior(Behavior::Flop));
        let want_flop = flop && self.st < App::idle_duration(Behavior::Flop) - 0.8;
        self.capy.flop = step_to(self.capy.flop, f32::from(want_flop), dt / 0.8);
        // walk toward where the capybara wants to be (only once it is up from a flop)
        let (tx, speed) = self.capy_target();
        let d = tx - self.capy.x;
        let can_walk = self.capy.flop == 0.0 && self.capy.sink < 0.05;
        let moving = can_walk && d.abs() > 0.3 && self.capy.roll_t.is_none();
        if moving {
            let s = (speed * dt).min(d.abs());
            self.capy.x += s * d.signum();
            self.capy.face = d.signum();
            self.capy.step += dt * if speed < WALK { 4.0 } else { 9.0 };
        }
        self.capy.walking = moving;
        // settled at home alone, it turns back to face the pool on its left
        if !moving
            && self.guests.is_empty()
            && matches!(self.state, State::Idle)
            && !self.capy.to_mud
        {
            self.capy.face = -1.0;
        }
        // in the pool: sink once there, climb out near the end
        let in_pool = self.soaking()
            && !moving
            && (self.capy.x - self.pool_x()).abs() < 0.6
            && self.st < App::idle_duration(Behavior::Soak) - 2.0;
        let was = self.capy.sink;
        self.capy.sink = step_to(self.capy.sink, f32::from(in_pool), dt / 1.2);
        self.capy.drip = (self.capy.drip - dt).max(0.0);
        if was > 0.0 && self.capy.sink == 0.0 {
            self.capy.drip = art::DRIP_SECS;
        }
        if self.capy.sink > 0.9 && self.capy.wash {
            self.capy.wash = false;
            self.splat = None;
            self.note = Some(("*washed clean*".to_string(), 2.0));
        }
        if self.capy.wash && self.splat.is_some() {
            // the splat stays until the soak washes it off
            if let Some((l, x)) = self.splat {
                self.splat = Some((l.max(1.5), x));
            }
        }
        // roll at the mud: start once there
        if self.capy.to_mud && !moving && (self.capy.x - tx).abs() <= 0.3 {
            self.capy.to_mud = false;
            self.capy.roll_t = Some(0.0);
        }
        if let Some(r) = &mut self.capy.roll_t {
            *r += dt;
            let total = ROLL_POSES.len() as f32 * ROLL_STEP;
            if *r >= total {
                self.capy.roll_t = None;
                self.capy.mud = MUD_T;
                self.note = Some(("Muddy and happy.".to_string(), 2.0));
            }
        }
        if self.capy.to_mud || self.capy.roll_t.is_some() {
            self.play.dur = self.play.dur.max(self.play.st + 0.6);
        }
        // grazing head, chin scratch
        let graze = matches!(self.state, State::IdleBehavior(Behavior::Graze))
            && self.st < App::idle_duration(Behavior::Graze) - 0.6;
        self.capy.head_down = step_to(self.capy.head_down, f32::from(graze), dt / 0.6);
        let scratch = self.pet.on && self.capy.roll_t.is_none() && self.capy.flop < 0.5;
        self.capy.chin = step_to(self.capy.chin, f32::from(scratch), dt / 0.35);
    }

    pub fn capy_pose(&self) -> CapyPose {
        let st = self.st;
        let b = match self.state {
            State::IdleBehavior(b) => Some(b),
            State::Idle => None,
        };
        let c = &self.capy;
        let chewing = self.capy_melons().iter().any(|m| m.2 >= CHEW_FROM);
        let jaw = if chewing {
            0.5 + 0.5 * (self.t * 9.0).sin()
        } else if c.head_down > 0.7 {
            0.5 + 0.5 * (self.t * 6.0).sin()
        } else {
            0.0
        };
        let yawn = if b == Some(Behavior::Yawn) {
            tri(st, 0.2, 1.6)
        } else {
            0.0
        };
        let look = match b {
            Some(Behavior::LookLeft) if (0.2..1.6).contains(&st) => -self.capy.face,
            Some(Behavior::LookRight) if (0.2..1.6).contains(&st) => self.capy.face,
            _ if c.watch.1 > 0.0 && c.watch.0 * c.face < 0.0 => -1.0,
            _ => 0.0,
        };
        let ear = if c.flick > 0.0 {
            (self.t * 30.0).sin()
        } else if c.watch.1 > 0.0 {
            (self.t * 14.0).sin()
        } else {
            0.0
        };
        CapyPose {
            face: c.face,
            walking: c.walking,
            step: c.step,
            head_down: ease(c.head_down),
            jaw,
            sink: ease(c.sink),
            drip: c.drip,
            flop: ease(c.flop),
            asleep: c.flop > 0.9,
            roll: c.roll_t.map_or(0.0, |r| 1.0 + r / ROLL_STEP),
            chin: ease(c.chin),
            bliss: self.pet.on,
            yawn,
            look,
            wide: self.touch.boop > 0.0 || c.watch.1 > 0.0,
            nose: self.touch.boop,
            ear,
            bird: (b == Some(Behavior::Bird)).then_some(st),
        }
    }

    /// Melon slices: (x, y, age) while flying in and being chewed.
    pub fn capy_melons(&self) -> Vec<(f32, f32, f32)> {
        if self.kind != Kind::Capybara || !self.feed.on {
            return vec![];
        }
        let mut body = self.capy_body_raw();
        body.cpose.jaw = 0.0;
        let mouth = art::mouth_pos(&body, self.w, self.h);
        self.fish
            .iter()
            .filter_map(|f| {
                let a = self.fish_age(f);
                if !(0.0..CHEW_FROM + CHEW_T).contains(&a) {
                    return None;
                }
                if a >= CHEW_FROM {
                    return Some((mouth.0, mouth.1, a));
                }
                let u = a / CHEW_FROM;
                let x = f.from.0 + (mouth.0 - f.from.0) * u;
                let y = f.from.1 + (mouth.1 - f.from.1) * u - 4.0 * 4.0 * u * (1.0 - u);
                Some((x, y.max(1.0), a))
            })
            .collect()
    }

    /// The host body without the melon (so the melon can be aimed at its mouth).
    fn capy_body_raw(&self) -> Body {
        let g = self.geo();
        let (dx, dy) = self.offset();
        Body {
            kind: Kind::Capybara,
            breed: self.color_idx(),
            breed_from: self.breed_from,
            bfade: ease(self.fade),
            cx: g.cx,
            dx,
            dy,
            scale: self.scale,
            t: self.t,
            cpose: CapyPose {
                face: self.capy.face,
                chin: ease(self.capy.chin),
                head_down: ease(self.capy.head_down),
                ..Default::default()
            },
            ..Body::default()
        }
    }

    pub fn capy_host_body(&self) -> Body {
        let g = self.geo();
        let (dx, dy) = self.offset();
        let pose = self.capy_pose();
        let upright = pose.roll == 0.0 && pose.flop == 0.0 && pose.sink == 0.0;
        Body {
            kind: Kind::Capybara,
            breed: self.color_idx(),
            breed_from: self.breed_from,
            bfade: ease(self.fade),
            boop: (self.touch.boop / BOOP).clamp(0.0, 1.0),
            cpose: pose,
            cx: g.cx,
            dx,
            dy,
            scale: self.scale,
            blush: self.blush(),
            flash: self.flash(),
            bright: self.fx.bright,
            dark: self.fx.dark,
            closed: self.eyes_closed() || pose.asleep,
            blink: self.capy_blinking(),
            lean: if upright {
                -DRAG_LEAN * (self.touch.dir * 3.0).clamp(-1.0, 1.0) * ease(self.touch.touch)
            } else {
                0.0
            },
            food_x: g.cx as f32 + dx,
            t: self.t,
            touch: ease(self.touch.touch),
            touch_at: self.touch.at,
            ruffle: self.touch.ruffle_k(),
            ruffle_at: self.touch.ruffle_at,
            head_dy: self.touch.dy(),
            dir: self.touch.dir,
            splat: self.splat,
            mud: (self.capy.mud / 2.0).min(1.0),
            ..Body::default()
        }
    }

    pub(crate) fn capy_msg(k: Key) -> &'static str {
        match k {
            Key::Feed => "Mmm... melon!",
            Key::Pet => "Chin scritch \u{2665}",
            Key::Play => "Mud roll!",
        }
    }
}

fn step_to(v: f32, to: f32, step: f32) -> f32 {
    v + (to - v).clamp(-step, step)
}

pub struct CapyPet;
pub static CAPY: CapyPet = CapyPet;

impl Pet for CapyPet {
    fn kind(&self) -> Kind {
        Kind::Capybara
    }
    fn name(&self) -> &'static str {
        "capybara"
    }
    fn breeds(&self) -> Vec<&'static str> {
        VARIANTS.iter().map(|v| v.name).collect()
    }
    fn init(&self, app: &mut App) {
        app.init_capy();
    }
    fn geo(&self, w: u16, h: u16, scale: f32) -> Geo {
        art::geo_capy(w, h, scale)
    }
    fn pick_idle(&self, app: &mut App) -> Behavior {
        app.capy_pick_idle()
    }
    fn start_idle(&self, app: &mut App, b: Behavior) {
        app.capy_start_idle(b);
    }
    fn update(&self, app: &mut App, dt: f32) {
        app.capy_update(dt);
    }
    fn msg_for(&self, k: Key) -> &'static str {
        App::capy_msg(k)
    }
    fn boop_msg(&self) -> &'static str {
        "Mrrp?"
    }
    fn mote_chars(&self) -> [char; 3] {
        ['\u{b0}', '.', '~']
    }
    fn stream_char(&self) -> char {
        '\u{b0}'
    }
    fn drag_label(&self) -> &'static str {
        "Scratched"
    }
    fn drag_verb(&self) -> &'static str {
        "scratch"
    }
    fn hints(&self, social: bool) -> &'static str {
        if social {
            "[f] melon   [p] pet   [space] roll   [v] visit   [c] breed   [q] quit"
        } else {
            "[f] melon   [p] pet   [space] roll   [c] breed   [q] quit"
        }
    }
    fn on_press(&self, app: &mut App, k: Key) {
        let g = app.geo();
        match k {
            Key::Feed => {
                // a slice arcs in from the side the capybara faces
                let x = app.capy.x;
                let side = app.capy.face;
                let sx = (x + side * app.w as f32 * 0.4).clamp(2.0, app.w as f32 - 3.0);
                app.add_fish((sx, (g.top + g.mh) as f32));
                app.feed.dur = app.feed.dur.max(app.feed.st + CHEW_FROM + CHEW_T + 0.3);
                app.capy.flop = app.capy.flop.min(0.5);
            }
            Key::Pet => {
                app.bump(k, 3.0);
                let (hx, hy) = art::head_top(&app.capy_host_body(), app.w, app.h);
                let n = app.rng.random_range(3..=5);
                for _ in 0..n {
                    let x = hx + app.rng.random_range(-g.hwh..=g.hwh);
                    let age = -app.rng.random_range(0.0..0.6);
                    app.hearts.push(Heart {
                        x,
                        y: hy - 1.0,
                        age,
                        life: 2.0,
                    });
                }
            }
            Key::Play => {
                app.bump(k, 1.0);
                if app.capy.roll_t.is_none() {
                    app.capy.to_mud = true;
                }
            }
        }
    }
    fn on_ruffle(&self, app: &mut App, _col: u16, _row: u16) {
        app.set_msg("Fluff!");
    }
    fn foods(&self, app: &App) -> Vec<(f32, f32)> {
        app.capy_melons().into_iter().map(|m| (m.0, m.1)).collect()
    }
    fn arrive_msg(&self, breed: u8) -> Msg {
        Msg::ArriveCapybara(breed)
    }
    fn throws(&self) -> Throw {
        Throw::Splash
    }
    fn on_mouse(&self, app: &mut App, dir: f32) {
        // watches the toy mouse go by, ears twitching
        app.capy.watch = (dir, 3.0);
        app.note = Some(("*watches the mouse*".to_string(), 2.0));
    }
    fn on_ink(&self, app: &mut App, ox: f32) {
        // inked: wear the splat to the hot spring and soak it off
        app.splat = Some((3.0, ox));
        app.capy.wash = true;
        app.note = Some(("Pfft! Bath time.".to_string(), 2.0));
        app.state = State::IdleBehavior(Behavior::Soak);
        app.st = 0.0;
    }
    fn on_bark(&self, app: &mut App) {
        // one ear flick, nothing more
        app.capy.flick = 0.6;
        app.note = Some(("*ear flick*".to_string(), 1.5));
    }
    fn on_splash(&self, app: &mut App) {
        app.capy.mud = MUD_T;
        app.note = Some(("Mud? Nice.".to_string(), 2.0));
    }
    fn offset(&self, app: &App) -> (f32, f32) {
        let x = if app.capy.x == 0.0 {
            app.capy_home()
        } else {
            app.capy.x
        };
        let jolt = if app.jolt > 0.0 {
            -(app.jolt / 0.4).min(1.0)
        } else {
            0.0
        };
        (x - app.geo().cx as f32, jolt + app.fx.dy)
    }
    fn host_body(&self, app: &App) -> Body {
        app.capy_host_body()
    }
    fn guest_fit(&self, app: &App, guest: Kind) -> (f32, f32) {
        // guests stand on the bank beside the pool, a little smaller than the host
        let ground = crate::dog_art::ground(app.w, app.h).0;
        let (_, hh) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
        match guest {
            Kind::Cat => {
                let total = ((hh * 0.75).round() as i32).max(6);
                let fit = total as f32 / (app.h as f32 * 0.68 * app.scale).max(1.0);
                (fit, (ground - (3 + total) + 1) as f32)
            }
            Kind::Squid => {
                let s = 0.7 * (hh + 1.0) * 0.75 / 0.8 / (app.h as f32 * 0.8);
                let total = ((app.h as f32 * 0.8 * s).round() as i32).max(8);
                (s / app.scale.max(0.05), (ground - 4 - total) as f32 - 1.0)
            }
            Kind::Dog => (0.78, 0.0),
            Kind::Capybara => (0.85, 0.0),
        }
    }
    fn stage(&self, app: &App) -> (f32, f32) {
        // the bank right of the hot spring
        let pl = art::pool(app.w, app.h);
        (pl.x1 as f32 + 2.0, app.w as f32 - 1.0)
    }
    fn visit_scale(&self, app: &App, target: f32) -> f32 {
        let (l, r) = self.stage(app);
        let (back, front) = art::reach(app.w, app.h, art::capy_h(app.w, app.h, 1.0));
        let mut need = back + front;
        for g in &app.guests {
            let (gb, gf) = art::reach(
                app.w,
                app.h,
                art::capy_h(app.w, app.h, app.guest_fit(g.kind).0),
            );
            need += gb + gf + 2.0;
        }
        let fit = (r - l) / need;
        (if fit >= 0.85 { 1.0 } else { fit }).min(1.0).max(target)
    }
    fn host_x(&self, app: &App, x: f32) -> f32 {
        let (l, r) = self.stage(app);
        let (back, front) = art::reach(app.w, app.h, art::capy_h(app.w, app.h, app.scale));
        let (lo, hi) = (l + back, r - front);
        if lo <= hi {
            x.clamp(lo, hi)
        } else {
            (lo + hi) / 2.0
        }
    }
    fn guest_body(&self, app: &App, g: &Guest) -> Body {
        let cx = app.geo().cx;
        let tt = app.t + g.t0;
        let fit = app.guest_fit(Kind::Capybara);
        let face = if g.side < 0.0 { 1.0 } else { -1.0 };
        let stroked = g.touch.stroke > 0.0;
        let ear = if g.bark > 0.0 || g.startle > 0.0 {
            (tt * 30.0).sin()
        } else {
            0.0
        };
        Body {
            kind: Kind::Capybara,
            breed: g.color,
            breed_from: g.color,
            bfade: 1.0,
            boop: (g.touch.boop / BOOP).clamp(0.0, 1.0),
            head_dy: g.touch.dy(),
            dir: g.touch.dir,
            cpose: CapyPose {
                face,
                chin: if stroked { 1.0 } else { 0.0 },
                bliss: stroked,
                nose: g.touch.boop,
                wide: g.touch.boop > 0.0 || g.startle > 0.0,
                ear,
                // a passing toy mouse: the head turns to watch it
                look: if g.startle > 0.0 && g.startle_dir * face < 0.0 {
                    -1.0
                } else {
                    0.0
                },
                ..Default::default()
            },
            splat: g.splat,
            mud: (g.splash / 2.0).min(1.0),
            cx,
            dx: g.x - cx as f32 + g.fx.dx,
            dy: g.fx.dy + fit.1,
            scale: app.scale * fit.0,
            blush: (g.touch.stroke / 0.5).min(1.0),
            bright: g.fx.bright,
            dark: g.fx.dark,
            closed: stroked,
            blink: tt % 5.0 < 0.15,
            lean: 0.0,
            food_x: g.x,
            t: tt,
            touch: ease(g.touch.touch),
            touch_at: g.touch.at,
            ruffle: g.touch.ruffle_k(),
            ruffle_at: g.touch.ruffle_at,
            tag: (g.tag > 0.0).then_some("guest"),
            ..Body::default()
        }
    }
    fn draw_scene(&self, cv: &mut Canvas, app: &App) {
        art::draw_bank(cv, app);
    }
    fn draw_body(&self, cv: &mut Canvas, body: &Body, app: &App, id: u8) {
        let pool = (body.kind == Kind::Capybara && app.kind == Kind::Capybara)
            .then(|| art::pool(app.w, app.h));
        art::draw_capy_into(cv, body, id, app.w, app.h, pool);
    }
    fn draw_fx(&self, cv: &mut Canvas, app: &App) {
        art::draw_props(cv, app);
    }
    fn treat_glyph(&self) -> &'static str {
        "\\%/"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Ptr;
    use crate::pet;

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

    fn frame(a: &App) -> crate::art::Canvas {
        crate::art::render(a, false)
    }

    fn text(cv: &crate::art::Canvas) -> String {
        let mut s = String::new();
        for y in 0..cv.h {
            for x in 0..cv.w {
                s.push(cv.cells[y * cv.w + x].ch);
            }
            s.push('\n');
        }
        s
    }

    /// Sextant pixels of the open eye: the largest patch of pixels left out of body cells
    /// that have body on all four sides (the slit shows the dark night through the fur).
    fn eye_holes(cv: &Canvas, c: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let set: std::collections::HashSet<_> = c.iter().copied().collect();
        let mut holes = std::collections::HashSet::new();
        for &(x, y) in c {
            if ![(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .all(|&(a, b)| set.contains(&(x + a, y + b)))
            {
                continue;
            }
            let ch = cv.cells[y as usize * cv.w + x as usize].ch;
            let bits = if ch == ' ' {
                0
            } else {
                art::sextant_bits(ch).unwrap_or(63)
            };
            for bit in 0..6 {
                if bits & (1 << bit) == 0 {
                    holes.insert((2 * x + bit % 2, 3 * y + bit / 2));
                }
            }
        }
        let mut best: Vec<(i32, i32)> = vec![];
        let mut seen = std::collections::HashSet::new();
        for &h in &holes {
            if !seen.insert(h) {
                continue;
            }
            let (mut part, mut todo) = (vec![], vec![h]);
            while let Some((x, y)) = todo.pop() {
                part.push((x, y));
                for q in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                    if holes.contains(&q) && seen.insert(q) {
                        todo.push(q);
                    }
                }
            }
            if part.len() > best.len() {
                best = part;
            }
        }
        best
    }

    fn capy_cells(a: &App) -> Vec<(i32, i32)> {
        let cv = frame(a);
        let mut v = vec![];
        for y in 0..cv.h {
            for x in 0..cv.w {
                if cv.owner[y * cv.w + x] == 0 {
                    v.push((x as i32, y as i32));
                }
            }
        }
        v
    }

    #[test]
    fn twelve_variants_in_order_and_parse() {
        let names: Vec<_> = VARIANTS.iter().map(|v| v.name).collect();
        assert_eq!(
            names,
            [
                "brown",
                "tan",
                "dark",
                "grey",
                "pup",
                "yuzu",
                "snowy",
                "hat",
                "bow",
                "scarf",
                "glasses",
                "flower crown"
            ]
        );
        assert_eq!(pet::parse_breed(&CAPY, "Flower-Crown"), Some(Ok(11)));
        assert_eq!(pet::parse_breed(&CAPY, "random"), Some(Err(())));
        assert_eq!(crate::parse_pet("capy"), Some(Kind::Capybara));
        assert_eq!(crate::parse_pet("capybara"), Some(Kind::Capybara));
    }

    #[test]
    fn c_cycles_through_all_twelve_with_a_message() {
        let mut a = capy(96, 22, 1);
        for i in 1..=12 {
            a.next_color();
            let want = VARIANTS[i % 12].name;
            let m = a.cmsg.clone().unwrap().0;
            assert!(m.contains(want), "{m} should name {want}");
        }
    }

    #[test]
    fn variants_differ_in_ascii_glyphs() {
        let mut seen: Vec<String> = vec![];
        for i in 0..VARIANTS.len() {
            let mut a = capy(96, 22, 1);
            a.init_color(i, false);
            a.mono = true;
            run(&mut a, 0.5);
            let mut body = Canvas::new(96, 22, true);
            art::draw_capy_into(&mut body, &a.host_body(), 0, 96, 22, None);
            let s = text(&body);
            assert!(!s.contains('?'), "variant {i} has unprintable glyphs:\n{s}");
            assert!(
                !seen.contains(&s),
                "variant {i} looks like an earlier one:\n{s}"
            );
            seen.push(s);
        }
    }

    #[test]
    fn seated_sprite_size_matches_the_cat_and_fits() {
        for (w, h) in [(96, 22), (86, 22), (60, 20), (120, 40)] {
            let mut a = capy(w, h, 2);
            run(&mut a, 1.0);
            a.next_idle = 1e9;
            let c = capy_cells(&a);
            let top = c.iter().map(|p| p.1).min().unwrap();
            let bot = c.iter().map(|p| p.1).max().unwrap();
            let l = c.iter().map(|p| p.0).min().unwrap();
            let r = c.iter().map(|p| p.0).max().unwrap();
            // the cat at the same size, for height
            let mut cat = App::new(w, h, 2);
            cat.init_cat();
            run(&mut cat, 1.0);
            let cc = capy_cells(&cat);
            let cat_h =
                cc.iter().map(|p| p.1).max().unwrap() - cc.iter().map(|p| p.1).min().unwrap() + 1;
            let hgt = bot - top + 1;
            assert!(hgt >= cat_h, "{w}x{h}: capybara {hgt} rows, cat {cat_h}");
            let frac = hgt as f32 / h as f32;
            assert!(
                (0.70..=0.81).contains(&frac),
                "{w}x{h}: {hgt} rows is {frac} of the pane"
            );
            // the photo's proportions: about 2.1 cells across per row of height
            let k = (r - l + 1) as f32 / hgt as f32;
            assert!(
                (1.9..=2.4).contains(&k),
                "{w}x{h}: {}x{hgt} cells, ratio {k}",
                r - l + 1
            );
            assert!(l >= 0 && r < w as i32, "{w}x{h}: {l}..{r}");
            assert_eq!(
                bot,
                art::feet_row(w, h),
                "{w}x{h}: feet row {:?}",
                c.iter().filter(|p| p.1 == bot).collect::<Vec<_>>()
            );
            // clear of the pool
            assert!(
                l > art::pool(w, h).x1,
                "{w}x{h}: in the pool at rest: {l}..{r} k {k} pool {}",
                art::pool(w, h).x1
            );
            // the hint row is one line
            let cv = frame(&a);
            let hint = &text(&cv).lines().nth(h as usize - 1).unwrap().to_string();
            assert!(hint.contains("[f] melon"), "{w}x{h}: {hint}");
        }
    }

    #[test]
    fn the_eye_is_a_sideways_slit_and_a_big_capybara_has_no_lone_tone_specks() {
        for (w, h) in [(60, 20), (86, 22), (96, 22), (120, 40)] {
            let mut a = capy(w, h, 2);
            run(&mut a, 0.3);
            a.next_idle = 1e9;
            let cv = frame(&a);
            let c = capy_cells(&a);
            let fg = |x: i32, y: i32| cv.cells[y as usize * cv.w + x as usize].fg;
            let set: std::collections::HashSet<_> = c.iter().copied().collect();
            // the open eye is a slit of sextant pixels left out of the fur, 4 x 2 pixels
            // per size step (as big as one tall cell turned on its side)
            let holes = eye_holes(&cv, &c);
            assert!(!holes.is_empty(), "{w}x{h}: no eye");
            let (x0, x1) = (
                holes.iter().map(|p| p.0).min().unwrap(),
                holes.iter().map(|p| p.0).max().unwrap(),
            );
            let (y0, y1) = (
                holes.iter().map(|p| p.1).min().unwrap(),
                holes.iter().map(|p| p.1).max().unwrap(),
            );
            let n = if h >= 40 { 2 } else { 1 };
            assert_eq!(
                (x1 - x0 + 1, y1 - y0 + 1, holes.len() as i32),
                (4 * n, 2 * n, 8 * n * n),
                "{w}x{h}: eye pixels {holes:?}"
            );
            // fur above it: the eye is not a notch in the crown
            let (ex, ey) = (x0 / 2, y0 / 3);
            assert!(set.contains(&(ex, ey - 1)), "{w}x{h}: no fur over the eye");
            // a fur cell whose four neighbours all share one other colour is a speck
            let set: std::collections::HashSet<_> = c.iter().copied().collect();
            let specks = c
                .iter()
                .filter(|&&(x, y)| {
                    let n: Vec<_> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .map(|&(a, b)| (x + a, y + b))
                        .filter(|p| set.contains(p))
                        .map(|(x, y)| fg(x, y))
                        .collect();
                    n.len() == 4 && n.iter().all(|&q| q == n[0]) && n[0] != fg(x, y)
                })
                .count();
            if h >= 40 {
                assert!(specks <= 3, "{w}x{h}: {specks} lone tone specks");
            }
        }
    }

    #[test]
    fn seated_head_is_rounded_with_the_nose_in_front_and_dark_features() {
        for (w, h) in [(96, 22), (86, 22), (60, 20), (120, 40)] {
            let mut a = capy(w, h, 2);
            run(&mut a, 0.3);
            a.next_idle = 1e9;
            let cv = frame(&a);
            let c = capy_cells(&a);
            let top = c.iter().map(|p| p.1).min().unwrap();
            // leftmost body cell of each row (the capybara faces left at rest)
            let front = |y: i32| c.iter().filter(|p| p.1 == y).map(|p| p.0).min();
            let fg = |x: i32, y: i32| cv.cells[y as usize * cv.w + x as usize].fg;
            let find = |col: Rgb| -> Vec<(i32, i32)> {
                c.iter()
                    .copied()
                    .filter(|&(x, y)| fg(x, y) == Some(col))
                    .collect()
            };
            let nose = find(art::NOSE);
            let holes = eye_holes(&cv, &c);
            let mut eye: Vec<(i32, i32)> = holes.iter().map(|p| (p.0 / 2, p.1 / 3)).collect();
            eye.sort();
            eye.dedup();
            assert!(!nose.is_empty(), "{w}x{h}: no nostril cell");
            assert!(holes.len() >= 8, "{w}x{h}: no dark eye: {holes:?}");
            let (nx, ny) = nose[0];
            let head_rows = (top..ny + (ny - top)).collect::<Vec<_>>();
            let tip = head_rows.iter().filter_map(|&y| front(y)).min().unwrap();
            let profile: Vec<_> = head_rows.iter().map(|&y| front(y)).collect();
            // the nose is on the front-most column, and nothing below it juts further out
            assert!(
                nx - tip <= 1,
                "{w}x{h}: nose at {nx}, front {tip}: {profile:?}"
            );
            for y in ny..ny + (ny - top) {
                assert!(front(y).unwrap() >= tip, "{w}x{h}: chin ahead of the nose");
            }
            // no 90-degree corner: the forehead slopes back from the nose to the crown
            let crown = front(top).unwrap();
            assert!(crown - tip >= 3, "{w}x{h}: square head {profile:?}");
            for y in top + 1..=ny {
                assert!(
                    front(y).unwrap() <= front(y - 1).unwrap(),
                    "{w}x{h}: forehead steps forward at row {y}: {profile:?}"
                );
            }
            // the eye sits in the fur: a fur pixel right above and right below every
            // column of the slit, so it is not a notch in the crown or the cheek
            let ex = eye.iter().map(|p| p.0).min().unwrap();
            let filled = |px: i32, py: i32| {
                let (x, y) = (px / 2, py / 3);
                c.contains(&(x, y)) && {
                    let ch = cv.cells[y as usize * cv.w + x as usize].ch;
                    let b = art::sextant_bits(ch).unwrap_or(0);
                    b & (1 << ((py % 3) * 2 + px % 2)) != 0
                }
            };
            let (py0, py1) = (
                holes.iter().map(|p| p.1).min().unwrap(),
                holes.iter().map(|p| p.1).max().unwrap(),
            );
            for &(px, _) in &holes {
                for py in [py0 - 1, py1 + 1] {
                    assert!(filled(px, py), "{w}x{h}: eye {holes:?} open at ({px},{py})");
                }
            }
            // the ear stands up: the top row is a short nub well behind the eye, and the
            // skull a row or two lower carries on ahead of it toward the nose
            // (cells of the top row with fur in their top third: the skull may fill the
            // bottom of that row on a small capybara)
            let bits = |ch: char| (0u8..64).find(|&b| art::sextant(b) == ch).unwrap_or(0);
            let ear: Vec<i32> = c
                .iter()
                .filter(|p| p.1 == top)
                .filter(|p| bits(cv.cells[top as usize * cv.w + p.0 as usize].ch) & 0b11 != 0)
                .map(|p| p.0)
                .collect();
            let (ea, eb) = (*ear.iter().min().unwrap(), *ear.iter().max().unwrap());
            let skull = front(top + 2).unwrap();
            assert!(ea > ex + 1, "{w}x{h}: ear top at {ea}, eye at {ex}");
            assert!(
                eb - ea < (nx - eb).abs() / 3,
                "{w}x{h}: ear {ea}..={eb} is not a nub"
            );
            assert!(skull < ea - 1, "{w}x{h}: no skull ahead of the ear");
            // and it rises at least two sextant rows (a third of a cell each) above the
            // skull just in front of it
            let sub_top = |x: i32| {
                c.iter()
                    .filter(|p| p.0 == x)
                    .filter_map(|&(x, y)| {
                        let b = bits(cv.cells[y as usize * cv.w + x as usize].ch);
                        (0..3).find(|j| b >> (2 * j) & 0b11 != 0).map(|j| 3 * y + j)
                    })
                    .min()
                    .unwrap()
            };
            let ear_top = (ea..=eb).map(sub_top).min().unwrap();
            let rise = sub_top(ea - 2) - ear_top;
            assert!(rise >= 2, "{w}x{h}: the ear rises {rise} sextant rows");
            // the ear inside is a dark cell near the crown, behind the eye
            let dark = c
                .iter()
                .filter(|&&(x, y)| x > ex && y <= top + 2)
                .filter_map(|&(x, y)| fg(x, y))
                .any(|f| (f.0 as u32 + f.1 as u32 + f.2 as u32) < 3 * 0x50);
            assert!(dark, "{w}x{h}: no dark ear cell behind the eye");
        }
    }

    /// Cells of the capybara inside its bounding box that are not block glyphs.
    fn stray_glyphs(a: &App) -> String {
        let cv = frame(a);
        let c = capy_cells(a);
        let (l, r) = (
            c.iter().map(|p| p.0).min().unwrap(),
            c.iter().map(|p| p.0).max().unwrap(),
        );
        let (t, b) = (
            c.iter().map(|p| p.1).min().unwrap(),
            c.iter().map(|p| p.1).max().unwrap(),
        );
        let mut out = String::new();
        for y in t..=b {
            for x in l..=r {
                let i = y as usize * cv.w + x as usize;
                if cv.owner[i] == 0 && !art::is_block(cv.cells[i].ch) {
                    out.push(cv.cells[i].ch);
                }
            }
        }
        out
    }

    #[test]
    fn body_is_all_block_glyphs_in_every_still_pose() {
        type Go = fn(&mut App);
        let poses: [(&str, Go); 5] = [
            ("seated", |_| {}),
            ("graze", |a| {
                start(a, Behavior::Graze);
                run(a, 2.0);
            }),
            ("nap", |a| {
                start(a, Behavior::Flop);
                run(a, 2.5);
            }),
            ("melon", |a| {
                a.press(Key::Feed);
                run(a, 1.3);
            }),
            ("soak", |a| {
                start(a, Behavior::Soak);
                run(a, 8.0);
            }),
        ];
        for (i, var) in VARIANTS.iter().enumerate() {
            for (name, go) in poses {
                let mut a = capy(96, 22, 5);
                a.init_color(i, false);
                run(&mut a, 0.3);
                a.next_idle = 1e9;
                go(&mut a);
                let s = stray_glyphs(&a);
                assert!(
                    s.is_empty(),
                    "{} {name}: {s:?}\n{}",
                    var.name,
                    text(&frame(&a))
                );
            }
        }
    }

    #[test]
    fn idles_graze_soak_flop_bird_within_three_minutes() {
        let mut a = capy(96, 22, 7);
        let mut seen = vec![];
        for _ in 0..(180.0 / 0.05) as usize {
            a.update(0.05);
            if let State::IdleBehavior(b) = a.state
                && !seen.contains(&b)
            {
                seen.push(b);
            }
        }
        for b in [
            Behavior::Graze,
            Behavior::Soak,
            Behavior::Flop,
            Behavior::Bird,
        ] {
            assert!(seen.contains(&b), "{b:?} not seen in {seen:?}");
        }
    }

    fn start(a: &mut App, b: Behavior) {
        a.state = State::IdleBehavior(b);
        a.st = 0.0;
        a.capy_start_idle(b);
    }

    #[test]
    fn soak_walks_into_the_pool_sinks_and_climbs_out() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        let home = a.capy.x;
        start(&mut a, Behavior::Soak);
        run(&mut a, 7.0);
        assert!(a.capy_pose().sink > 0.9);
        assert!((a.capy.x - a.pool_x()).abs() < 1.0);
        let bot = capy_cells(&a).iter().map(|p| p.1).max().unwrap();
        let feet = art::feet_row(96, 22);
        assert!(bot < feet - 1, "body is under water: {bot} vs feet {feet}");
        run(&mut a, 12.0);
        assert_eq!(a.capy_pose().sink, 0.0);
        assert!((a.capy.x - home).abs() < 0.5);
    }

    #[test]
    fn flop_naps_and_a_drag_wakes_it() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        start(&mut a, Behavior::Flop);
        run(&mut a, 2.0);
        assert!(a.capy_pose().asleep);
        let s = text(&frame(&a));
        assert!(s.contains('z') || s.contains('Z'));
        let cv = frame(&a);
        a.set_hit(cv.owner.clone());
        let (x, y) = capy_cells(&a)[capy_cells(&a).len() / 2];
        a.pointer(Ptr::Down, x as u16, y as u16);
        a.pointer(Ptr::Drag, x as u16 + 3, y as u16);
        a.update(0.05);
        assert_eq!(a.state, State::Idle);
        run(&mut a, 1.0);
        assert!(!a.capy_pose().asleep);
        assert!(a.stats.dragged > 0.0);
    }

    #[test]
    fn a_key_wakes_the_nap() {
        let mut a = capy(96, 22, 3);
        start(&mut a, Behavior::Flop);
        run(&mut a, 2.0);
        assert!(a.capy_pose().asleep);
        a.press(Key::Pet);
        run(&mut a, 1.0);
        assert!(!a.capy_pose().asleep);
    }

    #[test]
    fn bird_lands_hops_and_flies_off() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        start(&mut a, Behavior::Bird);
        run(&mut a, 2.5);
        let s = text(&frame(&a));
        assert!(
            s.contains('<') && s.contains(')'),
            "bird sits on the head:\n{s}"
        );
        run(&mut a, 4.5);
        assert!(a.capy_pose().bird.is_none());
    }

    #[test]
    fn melon_arcs_in_and_is_chewed() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        assert!(a.press(Key::Feed));
        assert_eq!(a.msg, Some("Mmm... melon!"));
        run(&mut a, 0.5);
        assert_eq!(a.capy_melons().len(), 1);
        let s = text(&frame(&a));
        assert!(
            s.contains("\\\u{2593}.\u{2593}/"),
            "melon slice:\n{s}\n{:?}",
            a.capy_melons()
        );
        run(&mut a, 0.8);
        assert!(a.capy_pose().jaw > 0.0 || a.capy_melons()[0].2 > CHEW_FROM);
        run(&mut a, 2.0);
        assert!(a.capy_melons().is_empty());
        let mut hint = String::new();
        let cv = frame(&a);
        for x in 0..cv.w {
            hint.push(cv.cells[(cv.h - 1) * cv.w + x].ch);
        }
        assert!(hint.contains("[f] melon"));
    }

    #[test]
    fn p_lifts_the_chin_closes_eyes_with_hearts() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        a.press(Key::Pet);
        assert_eq!(a.msg, Some("Chin scritch \u{2665}"));
        run(&mut a, 0.5);
        let p = a.capy_pose();
        assert!(p.chin > 0.9 && p.bliss);
        assert!(a.host_body().closed);
        assert!(!a.hearts.is_empty());
        let d0 = a.pet.dur;
        a.press(Key::Pet);
        assert!(a.pet.dur > d0, "a repeat extends the scratch");
    }

    #[test]
    fn space_waddles_to_the_mud_rolls_and_comes_back_muddy() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        let home = a.capy.x;
        a.press(Key::Play);
        assert_eq!(a.msg, Some("Mud roll!"));
        let mut shapes = vec![];
        let mut muddy = false;
        for _ in 0..200 {
            a.update(0.05);
            muddy |= a.capy.mud > 0.0 && a.host_body().mud > 0.0;
            let s = art::shape(&a.capy_pose()).0;
            if shapes.last() != Some(&s) {
                shapes.push(s);
            }
        }
        assert!(shapes.contains(&art::Shape::Back), "{shapes:?}");
        assert!(shapes.contains(&art::Shape::Side), "{shapes:?}");
        assert!(muddy, "muddy after the roll");
        run(&mut a, 4.0);
        assert!((a.capy.x - home).abs() < 0.5);
        assert_eq!(art::shape(&a.capy_pose()).0, art::Shape::Sit);
    }

    #[test]
    fn roll_flipbook_has_every_pose() {
        assert_eq!(
            art::roll_shapes(),
            [
                art::Shape::Loaf,
                art::Shape::Side,
                art::Shape::Back,
                art::Shape::Side,
                art::Shape::Loaf,
                art::Shape::Sit
            ]
        );
    }

    #[test]
    fn click_boops_and_scroll_puffs() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        let cv = frame(&a);
        a.set_hit(cv.owner.clone());
        let (x, y) = capy_cells(&a)[capy_cells(&a).len() / 2];
        a.pointer(Ptr::Down, x as u16, y as u16);
        a.pointer(Ptr::Up, x as u16, y as u16);
        assert_eq!(a.msg, Some("Mrrp?"));
        assert!(a.capy_pose().nose > 0.0);
        a.pointer(Ptr::Scroll, x as u16, y as u16);
        assert_eq!(a.msg, Some("Fluff!"));
        run(&mut a, 0.6);
        assert!(a.host_body().ruffle > 0.0);
    }

    #[test]
    fn drag_is_a_scratch_and_never_rolls() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        let cv = frame(&a);
        a.set_hit(cv.owner.clone());
        // the middle of the back, so the stroke stays on the fur
        let c = capy_cells(&a);
        let x = (c.iter().map(|p| p.0).min().unwrap() + c.iter().map(|p| p.0).max().unwrap()) / 2;
        let y = c.iter().filter(|p| p.0 == x).map(|p| p.1).min().unwrap() + 2;
        a.pointer(Ptr::Down, x as u16, y as u16);
        for i in 0..40 {
            a.pointer(Ptr::Drag, x as u16 + 2 * (i % 2) as u16, y as u16 + 2);
            a.update(0.05);
            assert_eq!(a.capy_pose().roll, 0.0);
        }
        assert!(a.host_body().closed && a.capy_pose().bliss);
        assert!(!a.hearts.is_empty());
        assert!(a.stats.dragged > 1.0);
        assert_eq!(a.drag_label(), "Scratched");
        a.pointer(Ptr::Up, x as u16, y as u16);
    }

    #[test]
    fn reactions_to_visitors() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        CAPY.on_mouse(&mut a, 1.0);
        assert!(a.capy_pose().ear != 0.0 || a.capy.watch.1 > 0.0);
        CAPY.on_bark(&mut a);
        assert!(a.capy.flick > 0.0);
        assert_eq!(a.state, State::Idle, "a bark does not startle");
        CAPY.on_splash(&mut a);
        assert!(a.host_body().mud > 0.0);
        CAPY.on_ink(&mut a, 0.0);
        assert!(a.splat.is_some());
        assert_eq!(a.state, State::IdleBehavior(Behavior::Soak));
        run(&mut a, 8.0);
        assert!(a.splat.is_none(), "the soak washed the ink off");
    }

    #[test]
    fn a_guest_gets_the_host_up_and_out_of_the_pool() {
        for b in [Behavior::Flop, Behavior::Soak] {
            let mut a = capy(96, 22, 3);
            run(&mut a, 0.3);
            start(&mut a, b);
            run(&mut a, 7.0);
            a.enable_social(1);
            a.on_msg(
                2,
                crate::link::Msg::Hello {
                    away: false,
                    accept: true,
                },
            );
            a.on_msg(2, crate::link::Msg::ArriveCat(0));
            for _ in 0..64 {
                a.update(1.0 / 16.0);
                a.on_msg(
                    2,
                    crate::link::Msg::Hello {
                        away: false,
                        accept: true,
                    },
                );
            }
            assert_eq!(a.guests.len(), 1);
            assert_eq!(a.state, State::Idle, "{b:?}");
            assert_eq!(a.capy_pose().flop, 0.0);
            assert_eq!(a.capy_pose().sink, 0.0);
            for _ in 0..40 {
                assert!(!matches!(
                    a.capy_pick_idle(),
                    Behavior::Soak | Behavior::Flop
                ));
            }
        }
    }

    #[test]
    fn calm_pool_with_ripples_yuzu_steam_and_stones() {
        let mut a = capy(96, 22, 3);
        let pl = art::pool(96, 22);
        let mut moved = false;
        let mut last = String::new();
        for k in 0..30 {
            run(&mut a, 1.0);
            let cv = frame(&a);
            let mut inside = String::new();
            let mut rim = String::new();
            for y in pl.top - 1..=pl.bot + 1 {
                for x in pl.x0..=pl.x1 {
                    let c = cv.cells[y as usize * cv.w + x as usize];
                    if pl.contains(x, y) {
                        inside.push(c.ch);
                    } else if pl.d(x, y) < 1.6 {
                        rim.push(c.ch);
                    }
                }
            }
            assert!(
                !inside.contains('\u{2591}') && !inside.contains('|'),
                "{inside}"
            );
            let rip = inside.matches('~').count();
            assert!((2..=3).contains(&rip), "ripples {rip} at {k}s");
            assert_eq!(inside.matches('o').count(), 3, "yuzu at {k}s");
            assert!(
                rim.contains('(') && rim.contains(')') && !rim.contains('|'),
                "{rim}"
            );
            // steam over the water
            let above: String = (1..pl.top - 1)
                .flat_map(|y| (pl.x0..=pl.x1).map(move |x| (x, y)))
                .map(|(x, y)| cv.cells[y as usize * cv.w + x as usize].ch)
                .collect();
            assert!(above.contains(['(', ')', '~', '\'']), "no steam at {k}s");
            moved |= !last.is_empty() && last != inside;
            last = inside;
        }
        assert!(moved, "the water never moves");
    }

    #[test]
    fn soak_keeps_the_head_above_water_and_drips_after() {
        let mut a = capy(96, 22, 3);
        run(&mut a, 0.5);
        start(&mut a, Behavior::Soak);
        run(&mut a, 7.0);
        let cv = frame(&a);
        let face: String = capy_cells(&a)
            .iter()
            .map(|&(x, y)| cv.cells[y as usize * cv.w + x as usize].ch)
            .collect();
        // the eye is shut to fur in the hot water; the dark nostril stays above it
        let cols: Vec<_> = capy_cells(&a)
            .iter()
            .map(|&(x, y)| cv.cells[y as usize * cv.w + x as usize].fg)
            .collect();
        assert!(
            !cols.contains(&Some((0x1A, 0x10, 0x0A))),
            "eye shut while soaking: {face}"
        );
        assert!(
            cols.contains(&Some(art::NOSE)),
            "nostril above water: {face}"
        );
        let mut drips = false;
        for _ in 0..400 {
            run(&mut a, 0.05);
            if a.capy_pose().drip > 0.0 && a.capy_pose().sink == 0.0 {
                let cv = frame(&a);
                drips = (0..cv.cells.len())
                    .filter(|&i| {
                        cv.cells[i].ch == '.' && cv.cells[i].fg == Some((0x9C, 0xD8, 0xF0))
                    })
                    .count()
                    >= 2;
                break;
            }
        }
        assert!(drips, "no drips after climbing out");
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
                    start(a, Behavior::Graze);
                    run(a, 2.0);
                }),
            ),
            (
                "soak",
                Box::new(|a| {
                    start(a, Behavior::Soak);
                    run(a, 8.0);
                }),
            ),
            (
                "nap",
                Box::new(|a| {
                    start(a, Behavior::Flop);
                    run(a, 2.5);
                }),
            ),
            (
                "bird",
                Box::new(|a| {
                    start(a, Behavior::Bird);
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
                        if art::shape(&a.capy_pose()).0 == art::Shape::Back {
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
            a.next_idle = 1e9;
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
}
