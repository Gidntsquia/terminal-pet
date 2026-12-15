use super::{Behavior, Heart, Ink, STARTLE_T, State};
use crate::util::ease;
use crate::{App, Key};
use rand::Rng;

impl App {
    /// The squid's own key reactions (not routed through the `Pet` trait).
    pub(crate) fn squid_press(&mut self, k: Key) {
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
}

impl App {
    pub(crate) fn spawn_ink(&mut self, x: f32, y: f32, n: usize, speed: f32) {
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
}

impl App {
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
    pub(crate) fn dart_offset(&self) -> (f32, f32) {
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
}
