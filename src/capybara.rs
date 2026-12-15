//! The capybara: variants, per-capybara animation state and the `App` methods that drive
//! it. Drawing lives in `capybara_art`. Everything here only runs when `App::kind` is
//! `Capybara` (or for a capybara guest's `Body`). `CapyPet` implements the shared `Pet`
//! trait. (Step 2 of the wiki's Adding-a-pet.md: this is the `src/<pet>.rs` file.)
use crate::app::{App, Behavior, Kind, State, ease};
use crate::capybara_art as art;
use rand::Rng;
use rand::seq::SliceRandom;

mod pet;
mod pose;
mod variants;

pub use pet::{CAPY, CapyPet};
pub use variants::{Extra, VARIANTS, Variant};

/// The rest silhouettes: seated (the photo), standing, lying flat, soaking and on its
/// back (traced torsos wearing the seated head; see `capybara_art::Frame`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sil {
    #[default]
    Sit,
    Stand,
    Lie,
    Soak,
    Back,
}

/// The belly-up flop at the mud patch, each pose for its `ROLL_TIMES` seconds once it is lying
/// down: on its belly, tipping, on its side, on its back with the legs loose, a hold with
/// one leg twitching, tipping back, and on its belly again.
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
/// Seconds each roll pose lasts: quick through the tip, a hold on its back.
pub const ROLL_TIMES: [f32; 7] = [0.45, 0.3, 0.25, 0.7, 0.3, 0.3, 0.45];
/// Seconds the whole roll takes.
pub const ROLL_T: f32 = 2.75;

/// Seconds into the roll at which pose `i` starts.
pub fn roll_start(i: usize) -> f32 {
    ROLL_TIMES[..i.min(ROLL_TIMES.len())].iter().sum()
}
/// Seconds of mud flecks on the coat after a roll or a splash.
pub const MUD_T: f32 = 6.0;
/// Seconds a melon slice flies before the chewing starts.
pub const CHEW_FROM: f32 = 1.0;
/// Seconds of chewing (three bites).
pub const CHEW_T: f32 = 1.5;
/// Seconds a slow blink keeps the eye shut.
const BLINK: f32 = 0.35;
/// Columns per second the capybara walks, at least (see `App::capy_pace`).
const WALK: f32 = 4.0;
/// Walk frames per second at full pace: a stride of `WALK_N` frames in about 3.6 s.
const WALK_FPS: f32 = 4.5;
/// Seconds the walk takes to reach its pace, and to slow to a stop.
const GAIT_T: f32 = 0.3;
/// Seconds it stands still at a turn-around before it walks back mirrored.
const TURN_HOLD: f32 = 0.2;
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
    /// Roll-over flipbook: 0 off, else 1 + seconds into it (`ROLL_TIMES`).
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
    /// The silhouette: changing from `.0` to `.1`, `.2` (0..1) of the way.
    pub sil: (Sil, Sil, f32),
    /// 0..1 front legs reaching forward in a stretch (standing, mouth shut).
    pub stretch: f32,
    /// 0..1 head turned toward the viewer.
    pub turn: f32,
    /// Shaking the ears (the head tosses too).
    pub shake: bool,
}

impl CapyPose {
    /// Current roll-over pose, and whether it is still on the in-between that leads into
    /// it (the first `ROLL_TWEEN` seconds of every pose after the first).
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

/// The capybara's own idles. Each rides on one of the shared `Behavior`s (so the shared
/// loop, visits and stats see an ordinary idle) and keeps its own clock and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    /// Stand up, waddle along the bank and back, sit down again.
    Walk,
    Graze,
    /// Lie flat, awake.
    Lie,
    /// Lie flat, asleep.
    Nap,
    /// Walk to the hot spring, wade in, soak, wade out, shiver, walk back.
    Soak,
    Bird,
    Stretch,
    Shiver,
    /// Head turned toward the viewer.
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

    /// The shared behaviour it rides on (one each, so the idle can be read back).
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

    /// Seconds it lasts on its own clock (`None`: the shared `idle_duration` of its
    /// carrier). Walk is 4-8 s (drawn when it starts); the soak's 10 s are in the water.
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
    /// Core idles (walk, graze, soak, lie, nap, bird) go first so they all show up early.
    core_done: bool,
    pub face: f32,
    /// Current column of the body centre (0 = not placed yet).
    pub x: f32,
    walking: bool,
    step: f32,
    /// The silhouette: settled on `sil.0` or changing to `sil.1`, `sil.2` (0..1) of the
    /// way.
    pub sil: (Sil, Sil, f32),
    /// 0..1 waded into the pool (0 on the bank, 1 soaking).
    pub sink: f32,
    /// 0..1 asleep (napping).
    pub flop: f32,
    /// Seconds into the roll at the mud patch, once there.
    roll_t: Option<f32>,
    /// Space was pressed: on the way to the mud.
    to_mud: bool,
    pub mud: f32,
    /// A toy mouse to watch: (direction, seconds left).
    watch: (f32, f32),
    flick: f32,
    /// Next ear flick (seconds) and the capybara's own generator for the gaps.
    flick_at: f32,
    ear_rng: u32,
    /// 0..1 how far the walk is up to its pace; seconds left standing at a turn-around.
    gait: f32,
    turn_hold: f32,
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
    /// Seconds into the current idle (its own clock), and the walk's length.
    it: f32,
    walk_len: f32,
    /// Which way the walk is heading (-1 to the pool, 1 to the right margin).
    walk_dir: f32,
    /// Seconds soaked so far, and whether the soak is over (wading out).
    soaked: f32,
    soak_done: bool,
    /// Seconds of shivering left; front legs reaching (0..1); head turned (0..1).
    shiver: f32,
    stretch: f32,
    turn: f32,
}

/// Seconds a change of silhouette takes (five in-between frames, eased).
const SIL_T: f32 = 0.8;

impl App {
    pub fn init_capy(&mut self) {
        self.kind = Kind::Capybara;
        // facing the pool on its left
        self.capy.face = -1.0;
        self.capy.blink_at = 3.0;
        self.capy.flick_at = 2.0;
        self.capy.ear_rng = 0x2545_F491;
    }

    fn capy_variant(&self) -> &'static Variant {
        art::variant(self.color_idx())
    }

    /// The capybara idle running now, if any.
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
            // popped from the end: the core ones first, the first time round
            self.capy.bag = if self.capy.core_done {
                rest
            } else {
                rest.into_iter().chain(core).collect()
            };
            self.capy.core_done = true;
        }
        let b = self.capy.bag.pop().unwrap_or(Idle::Graze);
        // with guests on the bank it stays up, by them and out of the water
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
                // off toward the farther end first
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

    /// Ends the running idle: the shared loop sees its clock run out on the next frame and
    /// sets the next idle time itself.
    fn capy_end_idle(&mut self) {
        if let State::IdleBehavior(b) = self.state {
            self.st = self.st.max(App::idle_duration(b));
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

    /// Columns the standing capybara's centre can walk between: from where its snout
    /// meets the pool's edge to where its rump meets the right margin.
    pub fn capy_walk_range(&self) -> (f32, f32) {
        art::walk_range(self.w, self.h, self.capy_size())
    }

    /// Where the wading capybara stands: it walks from the pool's edge (`edge`) to the
    /// middle of the pool over the first `art::WADE_IN` of the wade, then settles there.
    fn wade_x(&self, edge: f32) -> f32 {
        edge + (self.pool_x() - edge) * (self.capy.sink / art::WADE_IN).min(1.0)
    }

    /// How fast the wade moves on per second: at walking pace while it walks in or out,
    /// then over `art::SETTLE_SECS` while it settles into the water or rises out of it.
    fn wade_rate(&self, edge: f32) -> f32 {
        let dist = (edge - self.pool_x()).max(1.0);
        if self.capy.sink < art::WADE_IN {
            art::WADE_IN * WALK / dist
        } else {
            (1.0 - art::WADE_IN) / art::SETTLE_SECS
        }
    }

    /// Where the capybara soaks: its soaking body over the middle of the pool.
    fn pool_x(&self) -> f32 {
        art::soak_x(self.w, self.h, self.capy_size())
    }

    /// Walk frames for `cols` columns walked: the `WALK_N` frames carry the body one
    /// stride, so the planted feet stay put on the ground instead of sliding.
    fn capy_steps(&self, cols: f32) -> f32 {
        cols / self.capy_frame_cols()
    }

    /// Columns the body moves on per walk frame.
    fn capy_frame_cols(&self) -> f32 {
        art::stride_cols(self.w, self.h, self.capy_size()).max(1.0) / art::WALK_FRAMES as f32
    }

    /// Walk frames per second for a wish of `speed` columns per second: the full walk
    /// shows `WALK_FPS` frames a second (more on a pane so small that this would be under
    /// `WALK` columns a second), slower wishes (grazing) in proportion.
    fn capy_pace(&self, speed: f32) -> f32 {
        (speed / WALK) * WALK_FPS.max(WALK / self.capy_frame_cols())
    }

    fn soaking(&self) -> bool {
        self.capy_idle() == Some(Idle::Soak)
    }

    /// Where the capybara wants to be, how fast it goes there and which silhouette it
    /// wants once there.
    fn capy_target(&self) -> (f32, f32, Sil) {
        let c = &self.capy;
        let home = self.capy_home();
        if c.to_mud || c.roll_t.is_some() {
            let x = art::mud_x(self.w, self.h, self.capy_size()).max(self.capy_walk_range().0);
            // it walks there standing, lies down, and flops over from lying
            let want = if c.roll_t.is_some() {
                Sil::Lie
            } else {
                Sil::Stand
            };
            return (x, WALK, want);
        }
        // a melon, a pet or a chin scratch (which end the running idle) are taken where it
        // is, in the rest silhouette it is in or going to: lying, standing or seated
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
            // to the pool's edge, where it wades in (the wade moves it on) and comes out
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

    /// A slow blink: the eye shuts for `BLINK` s every 4-8 s. The gaps come from a hash of
    /// the blink count, so the shared rng stream is never drawn from.
    fn capy_blinking(&self) -> bool {
        self.t >= self.capy.blink_at && self.t < self.capy.blink_at + BLINK
    }

    /// Moves the silhouette toward `want`: a change runs over `SIL_T`, and turns back if
    /// the wish changes halfway.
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
            // a third wish: carry on to `b` first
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
            // an ear flick every 3-7 s, the gaps from the capybara's own generator
            // (xorshift), so the shared rng stream is never drawn from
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
        // its own idles keep their own clock; the shared one is held until they are done
        if let Some(i) = idle
            && (i.length().is_some() || i == Idle::Walk)
        {
            self.st = 0.0;
        }
        // company: a lying host gets up and a soaking one climbs out (the guests line up
        // on the bank beside a sitting capybara); a wash soak still runs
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
        // a drag wakes the nap
        if idle == Some(Idle::Nap) && self.pet.on {
            self.capy_end_idle();
            self.set_msg("Mrr? *stretch*");
        }
        // asleep once lying flat in a nap
        let asleep = idle == Some(Idle::Nap) && self.capy.sil == (Sil::Lie, Sil::Lie, 0.0);
        self.capy.flop = step_to(self.capy.flop, f32::from(asleep), dt / 0.5);
        // where it is going and how it wants to be there
        let (tx, speed, want) = self.capy_target();
        let d = tx - self.capy.x;
        let wading = self.capy.sink > 0.0;
        let go = d.abs() > 0.3 && self.capy.roll_t.is_none() && !wading;
        // walking needs standing, and so does wading
        let want_now = if go || wading { Sil::Stand } else { want };
        self.capy_sil_toward(want_now, dt);
        let standing = self.capy.sil == (Sil::Stand, Sil::Stand, 0.0);
        let seated = self.capy.sil == (Sil::Sit, Sil::Sit, 0.0);
        // an idle's clock runs once it is in its silhouette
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
            // right of the walk's range the standing body is drawn held in at the pane's
            // edge (home, where it sits, can lie further right): that stretch is no walk,
            // so it is crossed at once instead of stepping on the spot
            let hi = self.capy_walk_range().1;
            if d > 0.0 && self.capy.x >= hi {
                self.capy.x = tx;
                moving = false;
                if want == Sil::Sit && self.guests.is_empty() && idle.is_none() {
                    // home to sit down: it turns to face the pool while it still stands
                    self.capy.face = -1.0;
                }
            } else if d < 0.0 && self.capy.x > hi {
                self.capy.x = tx.max(hi);
                moving = self.capy.x > tx;
            }
        }
        if moving && d.signum() != self.capy.face && self.capy.turn_hold == 0.0 {
            // a turn-around: it stands still for a moment, then walks back mirrored
            self.capy.turn_hold = TURN_HOLD;
            self.capy.gait = 0.0;
        }
        if moving && self.capy.turn_hold > 0.0 {
            self.capy.turn_hold = (self.capy.turn_hold - dt).max(0.0);
            if self.capy.turn_hold > 0.0 {
                moving = false;
            } else {
                // turning round is a mirror of the sprite
                self.capy.face = d.signum();
            }
        }
        let turning = self.capy.turn_hold > 0.0;
        if moving {
            // the body moves on only when the legs change frame, one frame's share of the
            // stride at a time, so a planted foot stays on its column; the frame rate eases
            // up to its pace over `GAIT_T` and down again before it stops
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
                    // the last step lands on the spot
                    self.capy.x = tx;
                    self.capy.gait = 0.0;
                } else {
                    self.capy.x += n * col * d.signum();
                }
            }
        } else if !turning {
            self.capy.gait = 0.0;
        }
        // the walk turns at either end until its time is up, then heads home
        if idle == Some(Idle::Walk) && standing && !moving && !turning {
            self.capy.walk_dir = -self.capy.walk_dir;
        }
        if idle == Some(Idle::Walk) && self.capy.it >= self.capy.walk_len {
            self.capy_end_idle();
        }
        // the hot spring: at the pool's edge it wades in, soaks, wades out, shivers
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
                // out on the bank: a shake and a drip
                self.capy.drip = art::DRIP_SECS;
                self.capy.shiver = 1.0;
                self.capy.soak_done = true;
            }
            if self.capy.soak_done && self.capy.sink == 0.0 && self.capy.shiver == 0.0 {
                self.capy_end_idle();
            }
        } else if self.capy.sink > 0.0 {
            // the soak was cut short: wade out the way it came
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
        if self.capy.wash && self.splat.is_some() {
            // the splat stays until the soak washes it off
            if let Some((l, x)) = self.splat {
                self.splat = Some((l.max(1.5), x));
            }
        }
        // settled at home alone, it turns back to face the pool on its left
        if !moving && seated && self.guests.is_empty() && idle.is_none() && !self.capy.to_mud {
            self.capy.face = -1.0;
        }
        // roll at the mud: start once there and standing
        if self.capy.to_mud && standing && !moving && (self.capy.x - tx).abs() <= 0.3 {
            self.capy.to_mud = false;
            self.capy.roll_t = Some(0.0);
        }
        let lying_flat = self.capy.sil == (Sil::Lie, Sil::Lie, 0.0);
        if let Some(r) = &mut self.capy.roll_t
            && (lying_flat || *r > 0.0)
        {
            // the flop's clock starts once it is lying down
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
        // the timed wiggles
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
            Some(Idle::Turn | Idle::EarShake) if it >= len => self.capy_end_idle(),
            Some(Idle::Shiver) if self.capy.shiver == 0.0 => self.capy_end_idle(),
            Some(Idle::Graze) if it >= len + 0.6 => self.capy_end_idle(),
            Some(Idle::Lie | Idle::Nap) if it >= len => self.capy_end_idle(),
            _ => {}
        }
        // grazing head, chin scratch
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
