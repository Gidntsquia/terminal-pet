//! Pointer contact with a pet: boops, ruffles and the lean under a drag.
use crate::util::ease;

#[derive(Clone, Copy, Default, Debug)]
pub struct Touch {
    pub boop: f32,
    pub touch: f32,
    pub held: bool,
    pub at: (f32, f32),
    pub dir: f32,
    pub flip: f32,
    pub flip_want: f32,
    pub ruffle: f32,
    pub ruffle_at: (f32, f32),
    pub ruffle_lvl: f32,
    pub stroke: f32,
    pub phase: f32,
}

pub const BOOP: f32 = 0.5;
pub const STARTLE_T: f32 = 0.6;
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
        if self.held {
            self.flip_want = if self.dir < 0.0 { 1.0 } else { 0.0 };
        }
        let step = dt / TAIL_SWING;
        self.flip += (self.flip_want - self.flip).clamp(-step, step);
    }
    pub fn tail_side(&self) -> f32 {
        1.0 - 2.0 * self.flip
    }
    pub fn dy(&self) -> f32 {
        let purr = 0.7 * ease(self.touch) * self.phase.sin();
        if self.boop <= 0.0 {
            return purr;
        }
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
