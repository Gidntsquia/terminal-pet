//! The capybara's idles, timers and state.
use crate::app::{App, Behavior, Kind, State, ease};
use crate::capybara_art as art;
use rand::Rng;
use rand::seq::SliceRandom;

mod pet;
mod pose;
mod variants;

pub use pet::{CAPY, CapyPet};
pub use variants::{Extra, VARIANTS, Variant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sil {
    #[default]
    Sit,
    Stand,
    Lie,
    Soak,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollPose {
    Belly,
    Tip,
    Side,
    Back,
    Twitch,
    TipBack,
    Settle,
}
pub const ROLL_POSES: [RollPose; 7] = [
    RollPose::Belly,
    RollPose::Tip,
    RollPose::Side,
    RollPose::Back,
    RollPose::Twitch,
    RollPose::TipBack,
    RollPose::Settle,
];
pub const ROLL_TIMES: [f32; 7] = [0.45, 0.3, 0.25, 0.7, 0.3, 0.3, 0.45];
pub const ROLL_T: f32 = 2.75;

pub fn roll_start(i: usize) -> f32 {
    ROLL_TIMES[..i.min(ROLL_TIMES.len())].iter().sum()
}
pub const MUD_T: f32 = 6.0;
pub const CHEW_FROM: f32 = 1.0;
pub const CHEW_T: f32 = 1.5;
const BLINK: f32 = 0.35;
const WALK: f32 = 4.0;
const WALK_FPS: f32 = 4.5;
const GAIT_T: f32 = 0.3;
const TURN_HOLD: f32 = 0.2;
const GRAZE_WALK: f32 = 0.8;
const DRAG_LEAN: f32 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CapyPose {
    pub face: f32,
    pub walking: bool,
    pub step: f32,
    pub head_down: f32,
    pub jaw: f32,
    pub sink: f32,
    pub flop: f32,
    pub asleep: bool,
    pub roll: f32,
    pub chin: f32,
    pub bliss: bool,
    pub yawn: f32,
    pub look: f32,
    pub wide: bool,
    pub nose: f32,
    pub ear: f32,
    pub bird: Option<f32>,
    pub drip: f32,
    pub sil: (Sil, Sil, f32),
    pub stretch: f32,
    pub turn: f32,
    pub shake: bool,
}

impl CapyPose {
    pub fn roll_pose(&self) -> Option<(RollPose, bool)> {
        if self.roll < 1.0 {
            return None;
        }
        let mut u = self.roll - 1.0;
        for (i, (&r, &d)) in ROLL_POSES.iter().zip(&ROLL_TIMES).enumerate() {
            if u < d {
                return Some((r, i > 0 && u < art::ROLL_TWEEN));
            }
            u -= d;
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    Walk,
    Graze,
    Lie,
    Nap,
    Soak,
    Bird,
    Stretch,
    Shiver,
    Turn,
    EarShake,
    Yawn,
    LookLeft,
    LookRight,
}

impl Idle {
    const ALL: [Idle; 13] = [
        Idle::Walk,
        Idle::Graze,
        Idle::Lie,
        Idle::Nap,
        Idle::Soak,
        Idle::Bird,
        Idle::Stretch,
        Idle::Shiver,
        Idle::Turn,
        Idle::EarShake,
        Idle::Yawn,
        Idle::LookLeft,
        Idle::LookRight,
    ];

    pub fn carrier(self) -> Behavior {
        match self {
            Idle::Walk => Behavior::Sniff,
            Idle::Graze => Behavior::Graze,
            Idle::Lie => Behavior::Nap,
            Idle::Nap => Behavior::Flop,
            Idle::Soak => Behavior::Soak,
            Idle::Bird => Behavior::Bird,
            Idle::Stretch => Behavior::Stretch,
            Idle::Shiver => Behavior::Groom,
            Idle::Turn => Behavior::TailSpin,
            Idle::EarShake => Behavior::EarScratch,
            Idle::Yawn => Behavior::Yawn,
            Idle::LookLeft => Behavior::LookLeft,
            Idle::LookRight => Behavior::LookRight,
        }
    }

    pub fn of(b: Behavior) -> Option<Idle> {
        Idle::ALL.into_iter().find(|i| i.carrier() == b)
    }

    fn length(self) -> Option<f32> {
        match self {
            Idle::Graze => Some(4.0),
            Idle::Lie | Idle::Nap => Some(8.0),
            Idle::Soak => Some(10.0),
            Idle::Stretch => Some(2.0),
            Idle::Shiver => Some(1.0),
            Idle::Turn => Some(1.6),
            Idle::EarShake => Some(1.2),
            Idle::Walk | Idle::Bird | Idle::Yawn | Idle::LookLeft | Idle::LookRight => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CapyState {
    bag: Vec<Idle>,
    core_done: bool,
    pub face: f32,
    pub x: f32,
    walking: bool,
    step: f32,
    pub sil: (Sil, Sil, f32),
    pub sink: f32,
    pub flop: f32,
    roll_t: Option<f32>,
    to_mud: bool,
    pub mud: f32,
    watch: (f32, f32),
    flick: f32,
    flick_at: f32,
    ear_rng: u32,
    gait: f32,
    turn_hold: f32,
    wash: bool,
    head_down: f32,
    chin: f32,
    graze_dir: f32,
    drip: f32,
    blink_at: f32,
    blink_n: u32,
    it: f32,
    walk_len: f32,
    walk_dir: f32,
    soaked: f32,
    soak_done: bool,
    shiver: f32,
    stretch: f32,
    turn: f32,
}

const SIL_T: f32 = 0.8;

impl App {
    pub fn init_capy(&mut self) {
        self.kind = Kind::Capybara;
        self.capy.face = -1.0;
        self.capy.blink_at = 3.0;
        self.capy.flick_at = 2.0;
        self.capy.ear_rng = 0x2545_F491;
    }

    fn capy_variant(&self) -> &'static Variant {
        art::variant(self.color_idx())
    }

    pub fn capy_idle(&self) -> Option<Idle> {
        match self.state {
            State::IdleBehavior(b) => Idle::of(b),
            State::Idle => None,
        }
    }

    fn capy_pick_idle(&mut self) -> Behavior {
        if self.capy.bag.is_empty() {
            let mut core = vec![
                Idle::Walk,
                Idle::Graze,
                Idle::Soak,
                Idle::Lie,
                Idle::Nap,
                Idle::Bird,
            ];
            core.shuffle(&mut self.rng);
            let mut rest = vec![
                Idle::Yawn,
                Idle::LookLeft,
                Idle::LookRight,
                Idle::Stretch,
                Idle::Turn,
                Idle::EarShake,
                Idle::Walk,
                Idle::Graze,
                Idle::Soak,
                Idle::Lie,
                Idle::Nap,
                Idle::Bird,
            ];
            rest.shuffle(&mut self.rng);
            self.capy.bag = if self.capy.core_done {
                rest
            } else {
                rest.into_iter().chain(core).collect()
            };
            self.capy.core_done = true;
        }
        let b = self.capy.bag.pop().unwrap_or(Idle::Graze);
        match b {
            Idle::Soak | Idle::Lie | Idle::Nap | Idle::Walk if !self.guests.is_empty() => {
                Behavior::Graze
            }
            b => b.carrier(),
        }
    }

    fn capy_start_idle(&mut self, b: Behavior) {
        let (lo, hi) = self.capy_walk_range();
        let c = &mut self.capy;
        c.it = 0.0;
        c.soaked = 0.0;
        c.soak_done = false;
        match Idle::of(b) {
            Some(Idle::Walk) => {
                c.walk_len = self.rng.random_range(4.0..8.0);
                c.walk_dir = if hi - c.x > c.x - lo { 1.0 } else { -1.0 };
                self.set_msg("*waddle waddle*");
            }
            Some(Idle::Graze) => {
                c.graze_dir = c.face;
                self.set_msg("*munch munch*");
            }
            Some(Idle::Soak) => self.set_msg("Hot spring time..."),
            Some(Idle::Lie) => self.set_msg("*flop*"),
            Some(Idle::Nap) => self.set_msg("*flop* Zzz..."),
            Some(Idle::Bird) => self.set_msg("Tweet!"),
            Some(Idle::Yawn) => self.set_msg("*yaaawn*"),
            Some(Idle::Stretch) => self.set_msg("*streeetch*"),
            Some(Idle::Shiver) => {
                c.shiver = 1.0;
                self.set_msg("*brrr*");
            }
            _ => {}
        }
    }

    fn capy_end_idle(&mut self) {
        if let State::IdleBehavior(b) = self.state {
            self.st = self.st.max(App::idle_duration(b));
        }
    }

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

    pub fn capy_walk_range(&self) -> (f32, f32) {
        art::walk_range(self.w, self.h, self.capy_size())
    }

    fn wade_x(&self, edge: f32) -> f32 {
        edge + (self.pool_x() - edge) * (self.capy.sink / art::WADE_IN).min(1.0)
    }

    fn wade_rate(&self, edge: f32) -> f32 {
        let dist = (edge - self.pool_x()).max(1.0);
        if self.capy.sink < art::WADE_IN {
            art::WADE_IN * WALK / dist
        } else {
            (1.0 - art::WADE_IN) / art::SETTLE_SECS
        }
    }

    fn pool_x(&self) -> f32 {
        art::soak_x(self.w, self.h, self.capy_size())
    }

    fn capy_steps(&self, cols: f32) -> f32 {
        cols / self.capy_frame_cols()
    }

    fn capy_frame_cols(&self) -> f32 {
        art::stride_cols(self.w, self.h, self.capy_size()).max(1.0) / art::WALK_FRAMES as f32
    }

    fn capy_pace(&self, speed: f32) -> f32 {
        (speed / WALK) * WALK_FPS.max(WALK / self.capy_frame_cols())
    }

    fn soaking(&self) -> bool {
        self.capy_idle() == Some(Idle::Soak)
    }

    fn capy_target(&self) -> (f32, f32, Sil) {
        let c = &self.capy;
        let home = self.capy_home();
        if c.to_mud || c.roll_t.is_some() {
            let x = art::mud_x(self.w, self.h, self.capy_size()).max(self.capy_walk_range().0);
            let want = if c.roll_t.is_some() {
                Sil::Lie
            } else {
                Sil::Stand
            };
            return (x, WALK, want);
        }
        let fuss = self.feed.on || self.pet.on || !self.capy_melons().is_empty();
        if self.capy_idle().is_none() && fuss && c.sink == 0.0 {
            let (a, b, k) = c.sil;
            let now = match if k >= 0.5 { b } else { a } {
                Sil::Soak | Sil::Back => Sil::Stand,
                s => s,
            };
            return (c.x, WALK, now);
        }
        match self.capy_idle() {
            Some(Idle::Walk) => {
                let (lo, hi) = self.capy_walk_range();
                (if c.walk_dir < 0.0 { lo } else { hi }, WALK, Sil::Stand)
            }
            Some(Idle::Soak) => (self.capy_walk_range().0, WALK, Sil::Stand),
            Some(Idle::Graze) => {
                let dx = c.graze_dir * GRAZE_WALK * c.it.min(4.0);
                let (lo, hi) = self.capy_walk_range();
                (
                    (home + dx).clamp(lo.min(home), hi.max(home)),
                    GRAZE_WALK * 2.0,
                    Sil::Stand,
                )
            }
            Some(Idle::Lie | Idle::Nap) => (home, WALK, Sil::Lie),
            Some(Idle::Stretch | Idle::Shiver) => (home, WALK, Sil::Stand),
            _ => (home, WALK, Sil::Sit),
        }
    }

    fn capy_blinking(&self) -> bool {
        self.t >= self.capy.blink_at && self.t < self.capy.blink_at + BLINK
    }

    fn capy_sil_toward(&mut self, want: Sil, dt: f32) {
        let (a, b, k) = self.capy.sil;
        self.capy.sil = if a == b {
            if a == want {
                (a, a, 0.0)
            } else {
                (a, want, (dt / SIL_T).min(0.99))
            }
        } else if b == want {
            let k = k + dt / SIL_T;
            if k >= 1.0 { (b, b, 0.0) } else { (a, b, k) }
        } else if a == want {
            (b, a, 1.0 - k)
        } else {
            let k = k + dt / SIL_T;
            if k >= 1.0 { (b, b, 0.0) } else { (a, b, k) }
        };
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
        if self.t >= c.flick_at {
            let mut k = c.ear_rng;
            k ^= k << 13;
            k ^= k >> 17;
            k ^= k << 5;
            c.ear_rng = k;
            c.flick_at = self.t + 3.0 + 4.0 * (k % 1000) as f32 / 1000.0;
            if c.flop <= 0.9 {
                c.flick = c.flick.max(0.25);
            }
        }
        c.watch.1 = (c.watch.1 - dt).max(0.0);
        c.drip = (c.drip - dt).max(0.0);
        if self.capy.x == 0.0 {
            self.capy.x = self.capy_home();
        }
        let idle = self.capy_idle();
        if let Some(i) = idle
            && (i.length().is_some() || i == Idle::Walk)
        {
            self.st = 0.0;
        }
        let hosting = !self.guests.is_empty();
        let lying = matches!(idle, Some(Idle::Lie | Idle::Nap))
            || (self.soaking() && !self.capy.wash && !self.capy.soak_done);
        if hosting && lying {
            if self.soaking() {
                self.capy.soak_done = true;
            } else {
                self.capy_end_idle();
            }
        }
        if idle == Some(Idle::Nap) && self.pet.on {
            self.capy_end_idle();
            self.set_msg("Mrr? *stretch*");
        }
        let asleep = idle == Some(Idle::Nap) && self.capy.sil == (Sil::Lie, Sil::Lie, 0.0);
        self.capy.flop = step_to(self.capy.flop, f32::from(asleep), dt / 0.5);
        let (tx, speed, want) = self.capy_target();
        let d = tx - self.capy.x;
        let wading = self.capy.sink > 0.0;
        let go = d.abs() > 0.3 && self.capy.roll_t.is_none() && !wading;
        let want_now = if go || wading { Sil::Stand } else { want };
        self.capy_sil_toward(want_now, dt);
        let standing = self.capy.sil == (Sil::Stand, Sil::Stand, 0.0);
        let seated = self.capy.sil == (Sil::Sit, Sil::Sit, 0.0);
        let active = match idle {
            Some(Idle::Graze | Idle::Stretch | Idle::Shiver) => standing,
            Some(Idle::Lie | Idle::Nap) => self.capy.sil == (Sil::Lie, Sil::Lie, 0.0),
            Some(Idle::Turn | Idle::EarShake) => seated,
            _ => true,
        };
        if active {
            self.capy.it += dt;
        }
        let mut moving = go && standing;
        if moving {
            let hi = self.capy_walk_range().1;
            if d > 0.0 && self.capy.x >= hi {
                self.capy.x = tx;
                moving = false;
                if want == Sil::Sit && self.guests.is_empty() && idle.is_none() {
                    self.capy.face = -1.0;
                }
            } else if d < 0.0 && self.capy.x > hi {
                self.capy.x = tx.max(hi);
                moving = self.capy.x > tx;
            }
        }
        if moving && d.signum() != self.capy.face && self.capy.turn_hold == 0.0 {
            self.capy.turn_hold = TURN_HOLD;
            self.capy.gait = 0.0;
        }
        if moving && self.capy.turn_hold > 0.0 {
            self.capy.turn_hold = (self.capy.turn_hold - dt).max(0.0);
            if self.capy.turn_hold > 0.0 {
                moving = false;
            } else {
                self.capy.face = d.signum();
            }
        }
        let turning = self.capy.turn_hold > 0.0;
        if moving {
            let col = self.capy_frame_cols();
            let fps = self.capy_pace(speed);
            self.capy.gait = (self.capy.gait + dt / GAIT_T).min(1.0);
            let left = d.abs() / col;
            let brake = (left / (fps * GAIT_T)).clamp(0.35, 1.0);
            let rate = fps * ease(self.capy.gait).max(0.15) * ease(brake);
            let was = self.capy.step;
            self.capy.step += rate * dt;
            let n = (self.capy.step.floor() - was.floor()).max(0.0);
            if n > 0.0 {
                if left <= n + 0.5 {
                    self.capy.x = tx;
                    self.capy.gait = 0.0;
                } else {
                    self.capy.x += n * col * d.signum();
                }
            }
        } else if !turning {
            self.capy.gait = 0.0;
        }
        if idle == Some(Idle::Walk) && standing && !moving && !turning {
            self.capy.walk_dir = -self.capy.walk_dir;
        }
        if idle == Some(Idle::Walk) && self.capy.it >= self.capy.walk_len {
            self.capy_end_idle();
        }
        if self.soaking() {
            let edge = self.capy_walk_range().0;
            let at_edge = (self.capy.x - edge).abs() <= 0.3 || self.capy.sink > 0.0;
            let stay = self.capy.wash || self.capy.soaked < Idle::Soak.length().unwrap_or(10.0);
            let want_in = at_edge && standing && !self.capy.soak_done && stay;
            if !stay && self.capy.sink >= 1.0 {
                self.capy.soak_done = true;
            }
            let rate = self.wade_rate(edge);
            let was = self.capy.sink;
            if want_in || (self.capy.sink > 0.0 && !self.capy.soak_done) {
                self.capy.sink = (self.capy.sink + dt * rate).min(1.0);
                self.capy.face = -1.0;
            } else if self.capy.sink > 0.0 {
                self.capy.sink = (self.capy.sink - dt * rate).max(0.0);
                self.capy.face = 1.0;
            }
            if self.capy.sink > 0.0 {
                self.capy.x = self.wade_x(edge);
                if self.capy.sink < art::WADE_IN {
                    self.capy.step += self.capy_steps(WALK * dt);
                }
            }
            if self.capy.sink >= 1.0 {
                self.capy.soaked += dt;
            }
            if was > 0.0 && self.capy.sink == 0.0 {
                self.capy.drip = art::DRIP_SECS;
                self.capy.shiver = 1.0;
                self.capy.soak_done = true;
            }
            if self.capy.soak_done && self.capy.sink == 0.0 && self.capy.shiver == 0.0 {
                self.capy_end_idle();
            }
        } else if self.capy.sink > 0.0 {
            let edge = self.capy_walk_range().0;
            self.capy.sink = (self.capy.sink - dt * self.wade_rate(edge)).max(0.0);
            self.capy.face = 1.0;
            self.capy.x = self.wade_x(edge);
            if self.capy.sink < art::WADE_IN {
                self.capy.step += self.capy_steps(WALK * dt);
            }
            if self.capy.sink == 0.0 {
                self.capy.drip = art::DRIP_SECS;
            }
        }
        self.capy.walking = moving || (self.capy.sink > 0.0 && self.capy.sink < 1.0);
        if self.capy.sink > 0.9 && self.capy.wash {
            self.capy.wash = false;
            self.splat = None;
            self.note = Some(("*washed clean*".to_string(), 2.0));
        }
        if self.capy.wash
            && let Some((l, x)) = self.splat
        {
            self.splat = Some((l.max(1.5), x));
        }
        if !moving && seated && self.guests.is_empty() && idle.is_none() && !self.capy.to_mud {
            self.capy.face = -1.0;
        }
        if self.capy.to_mud && standing && !moving && (self.capy.x - tx).abs() <= 0.3 {
            self.capy.to_mud = false;
            self.capy.roll_t = Some(0.0);
        }
        let lying_flat = self.capy.sil == (Sil::Lie, Sil::Lie, 0.0);
        if let Some(r) = &mut self.capy.roll_t
            && (lying_flat || *r > 0.0)
        {
            *r += dt;
            if *r >= ROLL_T {
                self.capy.roll_t = None;
                self.capy.mud = MUD_T;
                self.note = Some(("Muddy and happy.".to_string(), 2.0));
            }
        }
        if self.capy.to_mud || self.capy.roll_t.is_some() {
            self.play.dur = self.play.dur.max(self.play.st + 0.6);
        }
        let it = self.capy.it;
        let len = idle.and_then(Idle::length).unwrap_or(0.0);
        let stretch = idle == Some(Idle::Stretch) && standing && it < len - 0.4;
        self.capy.stretch = step_to(self.capy.stretch, f32::from(stretch), dt / 0.3);
        let turn = idle == Some(Idle::Turn) && seated && it < len - 0.3;
        self.capy.turn = step_to(self.capy.turn, f32::from(turn), dt / 0.25);
        if self.capy.shiver > 0.0 && standing {
            self.capy.shiver = (self.capy.shiver - dt).max(0.0);
        }
        match idle {
            Some(Idle::Stretch) if standing && it >= len => self.capy_end_idle(),
            Some(Idle::Turn | Idle::EarShake | Idle::Lie | Idle::Nap) if it >= len => {
                self.capy_end_idle();
            }
            Some(Idle::Shiver) if self.capy.shiver == 0.0 => self.capy_end_idle(),
            Some(Idle::Graze) if it >= len + 0.6 => self.capy_end_idle(),
            _ => {}
        }
        let graze = idle == Some(Idle::Graze) && standing && it < len;
        self.capy.head_down = step_to(self.capy.head_down, f32::from(graze), dt / 0.6);
        let scratch = self.pet.on && self.capy.roll_t.is_none();
        self.capy.chin = step_to(self.capy.chin, f32::from(scratch), dt / 0.35);
    }
}

fn step_to(v: f32, to: f32, step: f32) -> f32 {
    v + (to - v).clamp(-step, step)
}

#[cfg(test)]
mod dumps;
