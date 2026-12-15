use super::{DRAG_LEAN, DogPose, TOSS_LAND, roll_at, window};
use crate::app::{App, BOOP, BURST, Behavior, Key, Kind, State, ease};
use crate::art::Body;
use crate::util::tri;

impl App {
    pub fn dog_pose(&self) -> DogPose {
        let t = self.t;
        let mut p = DogPose {
            // walks its bursts, and walks to the doghouse door and back out for a nap
            walking: self.burst.2 < BURST && self.home_ox() == 0.0 && self.dog.nap_k <= 0.0,
            step: t * 9.0,
            wag_ph: t * 14.0,
            fast_ph: t * 30.0,
            ..Default::default()
        };
        p.wag = if t < self.dog.next_wag + 0.8 && t >= self.dog.next_wag {
            0.5
        } else {
            0.0
        };
        if self.t >= self.dog.next_wag + 0.8 {
            // (scheduling is done in update; this keeps pose a pure function of state)
        }
        if self.dog.warm > 0.0 {
            p.open = 0.4 + 0.15 * (t * 9.0).sin();
            p.tongue = 1.0;
        }
        if let State::IdleBehavior(b) = self.state {
            let st = self.st;
            let d = App::idle_duration(b);
            match b {
                Behavior::Sniff => {
                    p.head_down = window(st, 0.0, d, 0.6);
                    p.sniff = p.head_down;
                }
                Behavior::Dig => {
                    p.head_down = 0.7 * window(st, 0.0, d, 0.5);
                    p.dig = window(st, 0.4, d - 0.4, 0.4);
                }
                Behavior::Nap => {
                    p.inside = self.dog.nap_k >= 1.0;
                }
                Behavior::EarScratch => {
                    p.scratch = window(st, 0.0, d, 0.4);
                    p.tilt = 0.5 * p.scratch;
                }
                Behavior::TailSpin => {
                    let k = window(st, 0.0, d, 0.5);
                    let ph = st * std::f32::consts::TAU * 1.7;
                    p.spin = if k > 0.0 { ph.cos() } else { 1.0 };
                    p.wag = 1.0;
                    p.running = false;
                }
                Behavior::Bark => {
                    p.bark = tri(st, 0.3, 0.9);
                    p.open = p.bark;
                    p.look_up = 0.5 * p.bark;
                }
                _ => {}
            }
        }
        if self.dog.bark_t > 0.0 && p.bark == 0.0 {
            p.bark = tri(0.6 - self.dog.bark_t.min(0.6), 0.0, 0.6).max(0.0);
            p.open = p.bark;
            p.look_up = 0.4 * p.bark;
        }
        // boop: head tilt
        if self.touch.boop > 0.0 {
            p.tilt += (self.touch.boop / BOOP).clamp(0.0, 1.0) * 0.8;
        }
        // stroke: wag and lean in
        if self.touch.touch > 0.0 {
            p.wag = p.wag.max(ease(self.touch.touch));
        }
        // shake-off after ink, and the scroll ruffle
        if let Some((left, _)) = self.splat
            && left < 1.4
        {
            p.shake = (left / 0.5).clamp(0.3, 1.0);
        }
        p.shake = p.shake.max(self.touch.ruffle_k());
        // pet: wag hard, roll over
        if self.pet.on {
            let r = &self.pet;
            p.wag = 1.0;
            if let Some(b) = self.dog.roll_base {
                p.roll = roll_at(r.st - b);
            }
            if p.roll > 0.0 || self.touch.touch > 0.0 {
                p.tongue = 1.0;
                p.open = p.open.max(0.3);
            }
        }
        // biscuit: watch it, catch it, or pick it off the grass
        if self.feed.on
            && let Some(f) = self.fish.last()
        {
            let a = self.fish_age(f);
            let land = f.from.1 == TOSS_LAND;
            if land {
                if a < 0.9 {
                    p.look_up = 0.5;
                } else if a < 1.9 {
                    p.head_down = ease((a - 0.9) / 0.5) * (1.0 - ease((a - 1.4) / 0.5));
                }
                if a >= 1.4 {
                    p.carry = 1;
                }
            } else {
                if a < 1.1 {
                    p.look_up = 0.8;
                    p.open = ease((a - 0.5) / 0.4);
                } else {
                    p.carry = 1;
                }
            }
            if p.carry == 1 {
                p.open = p.open.max(0.35 * (1.0 + (a * 22.0).sin()).abs() * 0.5);
            }
            p.wag = p.wag.max(0.6);
        }
        // ball: watch, run, pick up, bring back, drop, wag
        if self.play.on {
            let s = self.dart_s;
            p.crouch = tri(s, 0.1, 0.9);
            p.look_up = p.look_up.max(0.6 * tri(s, 0.0, 1.4));
            let moving = (0.9..2.8).contains(&s) || (3.4..5.3).contains(&s);
            if moving {
                p.running = true;
                p.walking = false;
                p.step = t * 20.0;
                p.open = 0.5;
                p.tongue = 1.0;
            }
            p.head_down = p.head_down.max(window(s, 2.6, 3.4, 0.25));
            if (2.9..5.4).contains(&s) {
                p.carry = 2;
            }
            if s >= 5.3 {
                p.wag = 1.0;
                p.open = 0.5;
                p.tongue = 1.0;
            }
        }
        if self.dog.chase.1 > 0.0 {
            p.running = true;
            p.walking = false;
            p.step = t * 20.0;
            p.open = 0.5;
            p.tongue = 1.0;
            p.wag = 0.7;
        }
        p.walking &= !p.running;
        p.happy_on_the_move();
        p.nap = self.dog.nap_k;
        // held up by the roll-over only while it plays (it ends sitting)
        p.up = self.pet.on && p.roll > 0.0;
        // after moving, the dog stays on its feet while its head turns to the viewer
        p.turn = 1.0 - self.dog.sideways;
        if p.roll == 0.0 && self.dog.sideways > 0.0 && self.dog.turn_up {
            p.up = true;
        }
        p
    }

    /// Draw data for the host dog.
    pub fn dog_host_body(&self) -> Body {
        let g = self.geo();
        let (dx, dy) = self.offset();
        let pose = self.dog_pose();
        Body {
            kind: Kind::Dog,
            breed: self.color_idx(),
            breed_from: self.breed_from,
            bfade: ease(self.fade),
            boop: (self.touch.boop / BOOP).clamp(0.0, 1.0),
            dpose: DogPose {
                // face is carried in `dir` of the pose via spin sign
                spin: pose.spin * self.dog.face,
                ..pose
            },
            cx: g.cx,
            dx,
            dy,
            scale: self.scale,
            blush: self.blush(),
            flash: self.flash(),
            bright: self.fx.bright,
            dark: self.fx.dark,
            // eyes stay open (the seated eye with its shine) through the whole roll-over
            closed: (self.eyes_closed() && pose.roll == 0.0) || pose.inside,
            blink: self.blinking(),
            // a scritch leans the dog toward the hand (the roll and the nap stay upright)
            lean: if pose.roll == 0.0 && !pose.inside {
                -DRAG_LEAN * self.lean_dir() * ease(self.touch.touch)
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
            dir: self.lean_dir(),
            splat: self.splat,
            mud: (self.dog.mud / 2.0).min(1.0),
            ..Body::default()
        }
    }

    /// -1..1: which way a scritch leans the dog; a hand a little off center is a full lean.
    fn lean_dir(&self) -> f32 {
        (self.touch.dir * 3.0).clamp(-1.0, 1.0)
    }

    pub(crate) fn dog_msg(k: Key) -> &'static str {
        match k {
            Key::Feed => "Crunch!",
            Key::Pet => "Good dog \u{2665}",
            Key::Play => "Fetch!",
        }
    }
}
