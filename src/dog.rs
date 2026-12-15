//! The dog: breeds, per-dog animation state and the `App` methods that drive it.
//! Drawing lives in `dog_art`. Everything here only runs when `App::kind` is `Dog`.
//! `DogPet` implements the shared `Pet` trait and routes the engine to the methods below.
//! (Step 2 of the wiki's Adding-a-pet.md: this is the `src/<pet>.rs` file.)
use self::pet::{guest_drawn_x, guest_reach};
use crate::app::{App, Behavior, Bubble, Kind, State, ease};
use crate::art::Body;
use crate::social::GPhase;
use rand::Rng;
use rand::seq::SliceRandom;

mod breeds;
mod pet;
mod pose;

pub use breeds::{BREEDS, Breed, Pat, Tail};
pub use pet::{DOG, DogPet};

/// Marker in `Fish::from.1`: the biscuit is tossed to be caught in the air...
pub const TOSS_CATCH: f32 = -1.0;
/// ... or tossed to land on the grass.
pub const TOSS_LAND: f32 = -2.0;
/// Seconds the dog fetches the ball for.
pub const PLAY_LEN: f32 = 7.0;
/// Seconds a dug hole stays open before it fills back in, and the filling time.
pub const HOLE_STAY: f32 = 6.0;
pub const HOLE_FILL: f32 = 1.5;
/// Seconds the dog chases a toy mouse.
pub const CHASE_T: f32 = 2.4;
/// Shear (columns per row above the feet) of a scritched dog at full lean, like the cat's.
pub const DRAG_LEAN: f32 = 0.25;

/// Seconds the head takes to turn from the side view to the front face after stopping.
pub const TURN_T: f32 = 0.25;

/// Per-dog animation state that the squid does not have.
#[derive(Default)]
pub struct DogState {
    pub bag: Vec<Behavior>,
    /// Facing: 1 right, -1 left.
    pub face: f32,
    prev_x: f32,
    /// A dug hole: (x in cells, seconds since digging began, seconds the dig lasted or 0 while digging).
    pub hole: Option<(f32, f32, f32)>,
    /// Seconds of panting left after play.
    pub warm: f32,
    /// Chasing a toy mouse: (direction, seconds left).
    pub chase: (f32, f32),
    /// Seconds left of a bark pose.
    pub bark_t: f32,
    /// How far (0..1) the dog has gone into the doghouse.
    pub nap_k: f32,
    /// `--nap`: stay asleep in the doghouse until something wakes the dog.
    pub nap_hold: bool,
    /// Play: ball target in cells from the start spot, and the side the ball was thrown to.
    pub ball_dx: f32,
    pub was_play: bool,
    /// Biscuits alternate between catch-in-the-air and landing on the grass.
    pub toss_flip: bool,
    pub next_wag: f32,
    /// Columns the standing dog is pushed right so it never overlaps the doghouse.
    pub clear_dx: f32,
    /// Widest reach (columns left and right of its centre, per unit of the visit scale
    /// `App::scale`) each kind of guest was seen drawn at, and the pane size.
    pub guest_half: Vec<(Kind, u16, u16, f32, f32)>,
    /// 1 right after a side-view frame, easing to 0 as the head turns to face the viewer.
    pub sideways: f32,
    /// The side view came from walking or running (stay on its feet while turning), not
    /// from a roll-over (which sits down by itself).
    pub turn_up: bool,
    /// Pet-reaction time at which a `p` press started the roll-over; a drag never sets it.
    pub roll_base: Option<f32>,
    /// Seconds of mud flecks left after rolling in a capybara's splash.
    pub mud: f32,
}

/// Everything about the dog's pose that is not already in `Body`.
#[derive(Clone, Copy, Debug)]
pub struct DogPose {
    pub walking: bool,
    pub running: bool,
    pub step: f32,
    /// Tail wag amplitude 0..1 and phase.
    pub wag: f32,
    pub wag_ph: f32,
    /// 0..1 nose to the ground.
    pub head_down: f32,
    /// -1..1 head up (+) or down a little (-): tracking a flying object.
    pub look_up: f32,
    /// -1..1 head tilt (boop).
    pub tilt: f32,
    pub open: f32,
    pub tongue: f32,
    pub bark: f32,
    /// Front paws digging, hind leg scratching the ear: 0..1 and a fast phase.
    pub dig: f32,
    pub scratch: f32,
    pub fast_ph: f32,
    /// Horizontal squash for a turn (1 facing right, -1 facing left).
    pub spin: f32,
    /// Roll-over flipbook: 0 when not rolling, else `pose + progress` with pose 1..=5
    /// (see [`RollPose`]) and progress 0..1 through that pose.
    pub roll: f32,
    /// Whole-body shake amplitude.
    pub shake: f32,
    /// Inside the doghouse: only the head and tail show.
    pub inside: bool,
    /// 0 nothing, 1 biscuit, 2 ball in the mouth.
    pub carry: u8,
    pub crouch: f32,
    pub sniff: f32,
    /// 0..1 how far into the doghouse the dog has gone.
    pub nap: f32,
    /// Held on its feet (roll-over, pet) even when nothing else says so.
    pub up: bool,
    /// 0..1 how far the head has turned from the side view to the front face after the
    /// dog stops (1 = facing the viewer).
    pub turn: f32,
}

impl DogPose {
    /// The default idle pose is sitting, facing the viewer; the dog gets up (side view)
    /// to walk, sniff, dig, fetch, spin or roll.
    /// A happy dog on the move: panting smile, tongue out, tail wagging.
    pub fn happy_on_the_move(&mut self) {
        if self.walking || self.running {
            self.wag = self.wag.max(0.8);
            self.open = self.open.max(0.45);
            self.tongue = 1.0;
        }
    }

    pub fn seated(&self) -> bool {
        !(self.walking
            || self.running
            || self.up
            || self.inside
            || self.head_down > 0.05
            || self.dig > 0.0
            || self.crouch > 0.0
            || self.roll > 0.0
            || self.carry == 2
            || self.spin.abs() < 0.999)
    }
}

/// The hand-drawn poses of the `p` roll-over, played in this order after the seated pose.
/// It follows how a real dog rolls: down on its belly, flop onto one side, over the back
/// with the legs bent and tucked, onto the other side, up, and sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollPose {
    /// Lying down on its belly (sphinx): front legs forward, hind legs tucked, head up.
    Down,
    /// Flat on its side, belly toward the viewer, legs out to that side.
    SideA,
    /// Half way over: back partly down, legs bent and tucked toward the belly.
    TwistA,
    /// On its back, belly up, head tilted back, paws curled, hind legs bent and splayed.
    Back,
    /// Half way over the other way.
    TwistB,
    /// Flat on the other side, back toward the viewer, paws peeking over the belly.
    SideB,
    /// Up on its feet, seen from the side.
    Stand,
    /// Sitting back down (the seated pose).
    Sit,
}

/// Seconds in each roll pose, in order. Down and up take their time; the roll itself
/// (side, over the back, other side) is one quick, continuous flop with only a short
/// wiggle belly-up, so nothing stalls in the middle.
pub const ROLL_TIMES: [f32; 8] = [0.45, 0.3, 0.2, 0.35, 0.2, 0.3, 0.35, 0.4];
/// Whole roll-over (about 2.55 s).
pub const ROLL_LEN: f32 = 0.45 + 0.3 + 0.2 + 0.35 + 0.2 + 0.3 + 0.35 + 0.4;
const ROLL_POSES: [RollPose; 8] = [
    RollPose::Down,
    RollPose::SideA,
    RollPose::TwistA,
    RollPose::Back,
    RollPose::TwistB,
    RollPose::SideB,
    RollPose::Stand,
    RollPose::Sit,
];

impl DogPose {
    /// The roll pose being shown and how far through it (0..1), or None when not rolling.
    pub fn roll_pose(&self) -> Option<(RollPose, f32)> {
        if self.roll < 1.0 {
            return None;
        }
        let i = (self.roll as usize - 1).min(ROLL_POSES.len() - 1);
        Some((ROLL_POSES[i], self.roll.fract()))
    }
}

/// Flipbook position (`DogPose::roll`) at `st` seconds into a pet reaction: pose index + 1
/// plus the progress through that pose; 0 when not rolling. More petting while it rolls
/// makes the reaction longer but never holds a roll pose longer: the dog finishes the roll
/// and wags seated for the rest.
pub fn roll_at(st: f32) -> f32 {
    let t = ROLL_TIMES;
    let mut start = 0.0;
    if st < 0.0 {
        return 0.0;
    }
    for (i, d) in t.iter().enumerate() {
        if st < start + d {
            return (i + 1) as f32 + ((st - start) / d).min(0.999);
        }
        start += d;
    }
    0.0
}

impl Default for DogPose {
    fn default() -> Self {
        DogPose {
            walking: false,
            running: false,
            step: 0.0,
            wag: 0.0,
            wag_ph: 0.0,
            head_down: 0.0,
            look_up: 0.0,
            tilt: 0.0,
            open: 0.0,
            tongue: 0.0,
            bark: 0.0,
            dig: 0.0,
            scratch: 0.0,
            fast_ph: 0.0,
            spin: 1.0,
            roll: 0.0,
            shake: 0.0,
            inside: false,
            carry: 0,
            crouch: 0.0,
            sniff: 0.0,
            nap: 0.0,
            up: false,
            turn: 1.0,
        }
    }
}

/// Smooth in at `a`, out at `b` (each over `r` seconds).
fn window(s: f32, a: f32, b: f32, r: f32) -> f32 {
    ease((s - a) / r) * (1.0 - ease((s - (b - r)) / r))
}

impl App {
    /// Switch this process to the dog (call right after `App::new`).
    pub fn init_dog(&mut self) {
        self.kind = Kind::Dog;
        self.dog.face = 1.0;
        self.dog.next_wag = self.t + self.rng.random_range(2.0..6.0);
    }

    fn dog_pick_idle(&mut self) -> Behavior {
        if self.dog.bag.is_empty() {
            let mut v = vec![
                Behavior::Sniff,
                Behavior::Dig,
                Behavior::Nap,
                Behavior::EarScratch,
                Behavior::TailSpin,
                Behavior::Bark,
            ];
            v.shuffle(&mut self.rng);
            self.dog.bag = v;
        }
        self.dog.bag.pop().unwrap_or(Behavior::Sniff)
    }

    /// Start asleep in the doghouse (`--nap`).
    pub fn dog_start_asleep(&mut self) {
        self.state = State::IdleBehavior(Behavior::Nap);
        self.st = 0.0;
        self.dog_start_idle(Behavior::Nap);
        self.dog.nap_k = 1.0;
        self.dog.nap_hold = true;
    }

    fn dog_start_idle(&mut self, b: Behavior) {
        let ox = self.offset().0;
        let x = self.geo().cx as f32 + ox;
        match b {
            Behavior::Dig => {
                // the hole opens just ahead of the front paws
                self.dog.hole = Some((x + self.dog.face * self.geo().maxw * 1.25, 0.0, 0.0));
            }
            Behavior::Bark => {
                self.dog.bark_t = 1.0;
                self.set_msg("Woof!");
            }
            Behavior::Nap => self.set_msg("Zzz..."),
            _ => {}
        }
    }

    /// Dust motes and seeds drifting through the yard.
    fn dog_motes(&mut self, dt: f32) {
        if self.bubbles.len() < 24 && self.rng.random_range(0.0..1.0) < 1.2 * dt {
            let y = self.rng.random_range(4.0..(self.h as f32 - 12.0).max(5.0));
            self.bubbles.push(Bubble {
                x: self.rng.random_range(0.0..self.w as f32),
                y,
                vy: self.rng.random_range(0.6..1.6),
                ch: ['.', '*', '\u{b0}'][self.rng.random_range(0..3)],
                phase: self.rng.random_range(0.0..std::f32::consts::TAU),
            });
        }
        for b in &mut self.bubbles {
            b.y -= b.vy * dt * 0.3;
            b.x += 0.8 * b.vy * dt;
        }
        let w = self.w as f32;
        self.bubbles.retain(|b| b.y > 2.0 && b.x < w + 2.0);
    }

    fn dog_update(&mut self, dt: f32) {
        let t = self.t;
        self.dog.bark_t = (self.dog.bark_t - dt).max(0.0);
        self.dog.mud = (self.dog.mud - dt).max(0.0);
        self.dog.warm = (self.dog.warm - dt).max(0.0);
        self.dog.chase.1 = (self.dog.chase.1 - dt).max(0.0);
        if self.dog.nap_hold {
            if matches!(self.state, State::IdleBehavior(Behavior::Nap)) {
                self.st = 0.0;
            } else {
                self.dog.nap_hold = false;
            }
        }
        // nap: walk to the door, stay in, walk out
        let want = match self.state {
            State::IdleBehavior(Behavior::Nap) => {
                f32::from(self.st < App::idle_duration(Behavior::Nap) - 1.4)
            }
            _ => 0.0,
        };
        let step = dt / 1.4;
        self.dog.nap_k += (want - self.dog.nap_k).clamp(-step, step);
        // the hole fills back in after a while
        if let Some((x, age, len)) = self.dog.hole {
            let digging = matches!(self.state, State::IdleBehavior(Behavior::Dig));
            let age = age + dt;
            let len = if digging {
                0.0
            } else if len == 0.0 {
                age
            } else {
                len
            };
            self.dog.hole = if age - len > HOLE_STAY + HOLE_FILL {
                None
            } else {
                Some((x, age, len))
            };
        }
        // the ball is over: pant for a while
        if self.play.on {
            self.dog.was_play = true;
        } else if self.dog.was_play {
            self.dog.was_play = false;
            self.dog.warm = 9.0;
        }
        // facing: follow the direction of travel, or the biscuit
        let x = self.geo().cx as f32 + self.offset().0 - self.dog.clear_dx;
        if (x - self.dog.prev_x).abs() > 0.03 {
            self.dog.face = (x - self.dog.prev_x).signum();
        }
        self.dog.prev_x = x;
        if self.feed.on
            && let Some(f) = self.fish.last()
            && self.fish_age(f) < 1.2
        {
            self.dog.face = (f.from.0 - x).signum();
        }
        if self.dog.chase.1 > 0.0 {
            self.dog.face = self.dog.chase.0;
        }
        let _ = t;
    }

    /// Where the dog's play offset is (cells): runs to the ball, picks it up, brings it back.
    pub fn dog_play_dx(&self) -> f32 {
        if !self.play.on {
            return 0.0;
        }
        let s = self.dart_s;
        let from = self.dart_from.0;
        let t = self.dog.ball_dx;
        if s < 0.9 {
            from * (1.0 - ease(s / 0.6))
        } else if s < 2.8 {
            let k = ease((s - 0.9) / 1.9);
            from * (1.0 - ease(s / 0.6)) + (t - from * (1.0 - ease(s / 0.6))) * k
        } else if s < 3.4 {
            t
        } else if s < 5.3 {
            t * (1.0 - ease((s - 3.4) / 1.9))
        } else {
            0.0
        }
    }

    fn dog_nap_dx(&self) -> f32 {
        // the dog naps where it sits, at its full size
        0.0
    }

    /// Offset of the dog's resting spot: the idle drift, the guest layout shift and the
    /// walk off screen, kept so the seated dog (paws and haunches) is clear of the doghouse.
    fn dog_seat_dx(&self) -> f32 {
        let free = self.wander() + self.host_dx + self.fx.dx;
        let min = (crate::dog_art::house_right(self.w, self.h) + 2) as f32
            + crate::dog_art::seat_half(self.w, self.h)
            - self.geo().cx as f32;
        free.max(min) + self.home_ox()
    }

    fn dog_chase_dx(&self) -> f32 {
        let (dir, left) = self.dog.chase;
        if left <= 0.0 {
            return 0.0;
        }
        let u = 1.0 - left / CHASE_T;
        let reach = self.w as f32 * 0.28;
        let k = if u < 0.45 {
            ease(u / 0.45)
        } else if u < 0.6 {
            1.0
        } else {
            1.0 - ease((u - 0.6) / 0.4)
        };
        dir * reach * k
    }

    pub fn dog_dx(&self) -> f32 {
        self.dog_seat_dx()
            + self.dog_play_dx()
            + self.dog_chase_dx()
            + self.dog_nap_dx()
            + self.dog.clear_dx
    }

    /// First column clear of the doghouse.
    fn house_left(&self) -> f32 {
        (crate::dog_art::house_right(self.w, self.h) + 2) as f32
    }

    /// First column the standing dog may reach on the left past a guest (a floating squid,
    /// a cat on the lawn) between the house and the dog, or past the house without one.
    fn guest_left(&self) -> f32 {
        // the walking dog passes in front of the doghouse: only the pane edge limits it
        let mut left: f32 = 1.0;
        let dog_x = self.geo().cx as f32 + self.host_dx;
        for g in &self.guests {
            let x = guest_drawn_x(g);
            if x < dog_x {
                left = left.max(x + guest_reach(self, g.kind).1 + 2.0);
            }
        }
        left
    }

    /// Leftmost and rightmost columns of the dog drawn as `body` (without `clear_dx`),
    /// measured past the pane edges by probing it shifted back into view.
    fn dog_extent(&self, body: &Body) -> (f32, f32) {
        let w = self.w as f32;
        let probe = |shift: f32| {
            let mut b = body.clone();
            b.dx += shift - self.dog.clear_dx;
            let mut cv = crate::art::Canvas::new(self.w, self.h, false);
            crate::dog_art::draw_dog(&mut cv, &b);
            let col = |x: usize| (0..cv.h).any(|y| cv.cells[y * cv.w + x].fg.is_some());
            let l = (0..cv.w).find(|&x| col(x));
            let r = (0..cv.w).rev().find(|&x| col(x));
            (l, r)
        };
        let (mut left, mut right) = (w, 0.0);
        // the unshifted drawing answers both edges when the dog is in view: draw it once
        let here = probe(0.0);
        let probe = |shift: f32| if shift == 0.0 { here } else { probe(shift) };
        for k in 0..4 {
            let shift = k as f32 * w * 0.5;
            match probe(shift).0 {
                Some(0) => continue,
                Some(x) => left = x as f32 - shift,
                None => {}
            }
            break;
        }
        for k in 0..4 {
            let shift = -(k as f32) * w * 0.5;
            match probe(shift).1 {
                Some(x) if x + 1 == self.w as usize => continue,
                Some(x) => right = x as f32 - shift,
                None => {}
            }
            break;
        }
        (left, right)
    }

    /// Columns a ball at play offset `ball_dx` must move (right +, left -) so the dog
    /// fetching it (running there, then nose down at it) stays clear of the doghouse and
    /// inside the pane.
    fn ball_shift(&self, ball_dx: f32, side: f32) -> f32 {
        let mut b = self.dog_host_body();
        b.dx = self.dog_dx() - self.dog_play_dx() + ball_dx;
        b.dpose.roll = 0.0;
        b.dpose.inside = false;
        b.dpose.nap = 0.0;
        b.dpose.spin = side;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for (run, down) in [(true, 0.0), (false, 1.0)] {
            b.dpose.walking = run;
            b.dpose.running = run;
            b.dpose.head_down = down;
            let (l, r) = self.dog_extent(&b);
            lo = lo.min(l);
            hi = hi.max(r);
        }
        // the house always wins; a guest only as far as the dog still fits the pane (a
        // squid playing with the dog drifts toward it for a moment)
        let edge = self.w as f32 - 1.0;
        let clear = self.guest_left().min(edge - (hi - lo));
        if lo < clear {
            clear - lo
        } else if hi > edge {
            edge - hi
        } else {
            0.0
        }
    }

    /// Keep the standing dog clear of the doghouse: step right at once when its pose would
    /// reach over the house, drift back while it walks once it no longer needs to.
    /// Measure how wide each guest is drawn: the columns left of the dog that change when
    /// the guest is taken out of the scene. Keeps the widest seen per kind and pane size.
    fn measure_guests(&mut self) {
        for i in 0..self.guests.len() {
            self.measure_guest(i);
        }
    }

    fn measure_guest(&mut self, i: usize) {
        let g = &self.guests[i];
        if g.phase != GPhase::Present || g.startle > 0.0 {
            return;
        }
        let kind = g.kind;
        let mut dv = crate::art::Canvas::new(self.w, self.h, false);
        crate::dog_art::draw_dog(&mut dv, &self.dog_host_body());
        let dog_left = (0..dv.w)
            .find(|&x| (0..dv.h).any(|y| dv.cells[y * dv.w + x].fg.is_some()))
            .unwrap_or(dv.w);
        let x0 = self.guests[i].x;
        let gx = guest_drawn_x(&self.guests[i]);
        if gx + 1.0 >= dog_left as f32 {
            return;
        }
        // the dog may stand somewhere else once the guest is gone (it keeps clear of
        // guests): only columns left of the dog in both scenes count
        let drawn_left = |app: &App| {
            let mut cv = crate::art::Canvas::new(app.w, app.h, false);
            crate::dog_art::draw_dog(&mut cv, &app.host_body());
            (0..cv.w)
                .find(|&x| (0..cv.h).any(|y| cv.cells[y * cv.w + x].fg.is_some()))
                .unwrap_or(cv.w)
        };
        let with = crate::art::render(self, false);
        let left_with = drawn_left(self);
        self.guests[i].x = -10_000.0;
        let without = crate::art::render(self, false);
        let left_without = drawn_left(self);
        self.guests[i].x = x0;
        let n = dog_left
            .min(left_with)
            .min(left_without)
            .saturating_sub(1)
            .min(with.w);
        let changed = |x: usize| {
            (0..with.h).any(|y| {
                let k = y * with.w + x;
                with.cells[k].ch != without.cells[k].ch || with.cells[k].fg != without.cells[k].fg
            })
        };
        // the run of changed columns around the guest (gaps of up to 2, e.g. between tentacles)
        let c = (gx.round().max(0.0) as usize).min(n.saturating_sub(1));
        let (mut lo, mut hi) = (c, c);
        let mut x = c;
        while x > 0 && (1..=3).any(|d| x >= d && changed(x - d)) {
            x = (1..=3)
                .find(|&d| x >= d && changed(x - d))
                .map_or(x, |d| x - d);
            lo = x;
        }
        let mut x = c;
        while x + 1 < n && (1..=3).any(|d| x + d < n && changed(x + d)) {
            x = (1..=3)
                .find(|&d| x + d < n && changed(x + d))
                .map_or(x, |d| x + d);
            hi = x;
        }
        let k = self.scale.max(0.05);
        let (l, r) = ((gx - lo as f32 + 1.0) / k, (hi as f32 - gx + 1.0) / k);
        let (w, h) = (self.w, self.h);
        let list = &mut self.dog.guest_half;
        list.retain(|e| (e.1, e.2) == (w, h));
        match list.iter_mut().find(|e| e.0 == kind) {
            Some(e) => (e.3, e.4) = (e.3.max(l), e.4.max(r)),
            None => list.push((kind, w, h, l, r)),
        }
    }

    fn dog_keep_clear(&mut self, dt: f32) {
        self.measure_guests();
        let body = self.dog_host_body();
        let p = &body.dpose;
        let free = p.seated() || p.inside || p.roll > 0.0 || self.dog.nap_k > 0.0;
        if free {
            if p.inside || self.dog.nap_k > 0.0 {
                self.dog.clear_dx = 0.0;
            } else {
                // seated, the resting spot already fits the lawn: scoot back from a push
                // left over from standing up (e.g. past a guest), never onto the house
                let c = self.dog.clear_dx;
                let lo = self.house_left() - self.dog_extent(&body).0;
                self.dog.clear_dx = (c - c.signum() * (6.0 * dt).min(c.abs())).max(lo.min(c));
            }
            return;
        }
        let (lo, hi) = self.yard_range(&body);
        let c = self.dog.clear_dx;
        // drift back toward no push while walking, never out of the allowed range
        let relaxed = if c > 0.0 {
            (c - 6.0 * dt).max(0.0)
        } else {
            (c + 6.0 * dt).min(0.0)
        };
        self.dog.clear_dx = relaxed.min(hi).max(lo);
    }

    /// The range of pushes (columns, right +) that keep the dog drawn as `body` (without
    /// `clear_dx`) clear of the doghouse, a guest, the tree and the right edge, in that order.
    fn yard_range(&self, body: &Body) -> (f32, f32) {
        let (left, right) = self.dog_extent(body);
        // inside the right edge, and off the tree unless a guest leaves no room
        let tree = crate::dog_art::tree_left(self.w, self.h) as f32 + 1.0;
        let hi_free = self.w as f32 - 2.0 - right;
        let lo = (self.guest_left() - left).min(hi_free);
        let hi = (tree - right).min(hi_free).max(lo);
        (lo, hi)
    }

    /// The thrown ball in cell coordinates while it is on screen and not in the mouth.
    pub fn ball_pos(&self) -> Option<(f32, f32)> {
        if !self.play.on || self.kind != Kind::Dog {
            return None;
        }
        let s = self.dart_s;
        let g = self.geo();
        let feet = (g.top + g.mh + g.hh + g.al) as f32;
        let base = g.cx as f32 + self.dog_seat_dx();
        let start = (
            base + self.dart_from.0 + self.dog.face * g.maxw * 0.5,
            feet - g.maxw * 0.8,
        );
        let land = (base + self.dog.ball_dx, feet - 1.0);
        if s < 1.0 {
            let u = s / 1.0;
            let x = start.0 + (land.0 - start.0) * u;
            let y = start.1 + (land.1 - start.1) * u - 9.0 * 4.0 * u * (1.0 - u);
            Some((x, y))
        } else if s < 1.7 {
            // bounce and roll a little further
            let u = (s - 1.0) / 0.7;
            let dir = (land.0 - start.0).signum();
            Some((
                land.0 + dir * 4.0 * ease(u),
                land.1 - 2.5 * 4.0 * u * (1.0 - u),
            ))
        } else if s < 2.9 {
            let dir = (land.0 - start.0).signum();
            Some((land.0 + dir * 4.0, land.1))
        } else if s < 5.3 {
            None
        } else if s < 5.7 {
            // dropped at the feet
            let u = (s - 5.3) / 0.4;
            let m = self.dog_mouth_now();
            let drop = (base + self.dog.face * g.maxw * 1.1, feet - 1.0);
            Some((
                m.0 + (drop.0 - m.0) * u,
                m.1 + (drop.1 - m.1) * u - 2.0 * 4.0 * u * (1.0 - u),
            ))
        } else {
            Some((base + self.dog.face * g.maxw * 1.1, feet - 1.0))
        }
    }

    /// Where the dog's mouth is right now (cell coordinates).
    pub fn dog_mouth_now(&self) -> (f32, f32) {
        crate::dog_art::mouth_pos(self, &self.dog_host_body())
    }
}

#[cfg(test)]
mod tests;
