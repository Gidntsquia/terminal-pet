//! The dog's timers and state. It sits by default and stands only for actions.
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

pub const TOSS_CATCH: f32 = -1.0;
pub const TOSS_LAND: f32 = -2.0;
pub const PLAY_LEN: f32 = 7.0;
pub const HOLE_STAY: f32 = 6.0;
pub const HOLE_FILL: f32 = 1.5;
pub const CHASE_T: f32 = 2.4;
pub const DRAG_LEAN: f32 = 0.25;

pub const TURN_T: f32 = 0.25;

#[derive(Default)]
pub struct DogState {
    pub bag: Vec<Behavior>,
    pub face: f32,
    prev_x: f32,
    pub hole: Option<(f32, f32, f32)>,
    pub warm: f32,
    pub chase: (f32, f32),
    pub bark_t: f32,
    pub nap_k: f32,
    pub nap_hold: bool,
    pub ball_dx: f32,
    pub was_play: bool,
    pub toss_flip: bool,
    pub next_wag: f32,
    pub clear_dx: f32,
    pub guest_half: Vec<(Kind, u16, u16, f32, f32)>,
    pub sideways: f32,
    pub turn_up: bool,
    pub roll_base: Option<f32>,
    pub mud: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DogPose {
    pub walking: bool,
    pub running: bool,
    pub step: f32,
    pub wag: f32,
    pub wag_ph: f32,
    pub head_down: f32,
    pub look_up: f32,
    pub tilt: f32,
    pub open: f32,
    pub tongue: f32,
    pub bark: f32,
    pub dig: f32,
    pub scratch: f32,
    pub fast_ph: f32,
    pub spin: f32,
    pub roll: f32,
    pub shake: f32,
    pub inside: bool,
    pub carry: u8,
    pub crouch: f32,
    pub sniff: f32,
    pub nap: f32,
    pub up: bool,
    pub turn: f32,
}

impl DogPose {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollPose {
    Down,
    SideA,
    TwistA,
    Back,
    TwistB,
    SideB,
    Stand,
    Sit,
}

pub const ROLL_TIMES: [f32; 8] = [0.45, 0.3, 0.2, 0.35, 0.2, 0.3, 0.35, 0.4];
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
    pub fn roll_pose(&self) -> Option<(RollPose, f32)> {
        if self.roll < 1.0 {
            return None;
        }
        let i = (self.roll as usize - 1).min(ROLL_POSES.len() - 1);
        Some((ROLL_POSES[i], self.roll.fract()))
    }
}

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

fn window(s: f32, a: f32, b: f32, r: f32) -> f32 {
    ease((s - a) / r) * (1.0 - ease((s - (b - r)) / r))
}

impl App {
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
        let want = match self.state {
            State::IdleBehavior(Behavior::Nap) => {
                f32::from(self.st < App::idle_duration(Behavior::Nap) - 1.4)
            }
            _ => 0.0,
        };
        let step = dt / 1.4;
        self.dog.nap_k += (want - self.dog.nap_k).clamp(-step, step);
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
        if self.play.on {
            self.dog.was_play = true;
        } else if self.dog.was_play {
            self.dog.was_play = false;
            self.dog.warm = 9.0;
        }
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
        self.dog_seat_dx() + self.dog_play_dx() + self.dog_chase_dx() + self.dog.clear_dx
    }

    fn house_left(&self) -> f32 {
        (crate::dog_art::house_right(self.w, self.h) + 2) as f32
    }

    fn guest_left(&self) -> f32 {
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
                let c = self.dog.clear_dx;
                let lo = self.house_left() - self.dog_extent(&body).0;
                self.dog.clear_dx = (c - c.signum() * (6.0 * dt).min(c.abs())).max(lo.min(c));
            }
            return;
        }
        let (lo, hi) = self.yard_range(&body);
        let c = self.dog.clear_dx;
        let relaxed = if c > 0.0 {
            (c - 6.0 * dt).max(0.0)
        } else {
            (c + 6.0 * dt).min(0.0)
        };
        self.dog.clear_dx = relaxed.min(hi).max(lo);
    }

    fn yard_range(&self, body: &Body) -> (f32, f32) {
        let (left, right) = self.dog_extent(body);
        let tree = crate::dog_art::tree_left(self.w, self.h) as f32 + 1.0;
        let hi_free = self.w as f32 - 2.0 - right;
        let lo = (self.guest_left() - left).min(hi_free);
        let hi = (tree - right).min(hi_free).max(lo);
        (lo, hi)
    }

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

    pub fn dog_mouth_now(&self) -> (f32, f32) {
        crate::dog_art::mouth_pos(self, &self.dog_host_body())
    }
}

#[cfg(test)]
mod tests;
