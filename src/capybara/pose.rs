use super::{CHEW_FROM, CHEW_T, CapyPose, DRAG_LEAN, Idle, Sil};
use crate::app::{App, BOOP, Behavior, Key, Kind, State, ease};
use crate::art::Body;
use crate::capybara_art as art;
use crate::util::tri;

impl App {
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
        let shake = self.capy_idle() == Some(Idle::EarShake);
        let ear = if c.flick > 0.0 || shake {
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
            sink: c.sink,
            drip: c.drip,
            flop: ease(c.flop),
            asleep: c.flop > 0.9,
            roll: match c.roll_t {
                Some(r) if r > 0.0 => 1.0 + r,
                _ => 0.0,
            },
            chin: ease(c.chin),
            bliss: self.pet.on,
            yawn,
            look,
            wide: self.touch.boop > 0.0 || c.watch.1 > 0.0,
            nose: self.touch.boop,
            ear,
            bird: (b == Some(Behavior::Bird)).then_some(st),
            sil: self.capy_sil(),
            stretch: ease(c.stretch),
            turn: ease(c.turn),
            shake,
        }
    }

    /// The silhouette as drawn: wading is the standing body going down into the water.
    fn capy_sil(&self) -> (Sil, Sil, f32) {
        let c = &self.capy;
        if c.sink >= 1.0 {
            (Sil::Soak, Sil::Soak, 0.0)
        } else if c.sink > 0.0 {
            (Sil::Stand, Sil::Soak, c.sink)
        } else {
            c.sil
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
                sil: self.capy_sil(),
                stretch: ease(self.capy.stretch),
                sink: self.capy.sink,
                walking: self.capy.walking,
                step: self.capy.step,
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
