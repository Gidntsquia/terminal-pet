use crate::util::ease;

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
