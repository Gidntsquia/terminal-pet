//! The `Pet` trait every pet but the squid implements, so the engine never matches on a kind.
use crate::app::{App, Behavior, Kind};
use crate::art::{Body, Canvas, Geo};
use crate::link::Msg;
use crate::social::Guest;
use rand::{Rng, SeedableRng};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Throw {
    Mouse,
    Bark,
    Splash,
}

pub trait Pet: Sync {
    fn kind(&self) -> Kind;
    fn name(&self) -> &'static str;
    fn breeds(&self) -> Vec<&'static str>;

    fn init(&self, app: &mut App);
    fn geo(&self, w: u16, h: u16, scale: f32) -> Geo;
    fn pick_idle(&self, app: &mut App) -> Behavior;
    fn start_idle(&self, app: &mut App, b: Behavior);
    fn update(&self, app: &mut App, dt: f32);

    fn msg_for(&self, k: crate::app::Key) -> &'static str;
    fn boop_msg(&self) -> &'static str;
    fn mote_chars(&self) -> [char; 3];
    fn stream_char(&self) -> char;
    fn hints(&self, social: bool) -> &'static str;
    fn drag_label(&self) -> &'static str;
    fn drag_verb(&self) -> &'static str;

    fn on_press(&self, app: &mut App, k: crate::app::Key);
    fn on_ruffle(&self, app: &mut App, col: u16, row: u16);
    fn foods(&self, app: &App) -> Vec<(f32, f32)> {
        app.default_foods()
    }

    fn arrive_msg(&self, breed: u8) -> Msg;
    fn throws(&self) -> Throw;
    fn on_mouse(&self, app: &mut App, dir: f32);
    fn on_ink(&self, app: &mut App, ox: f32);
    fn on_bark(&self, app: &mut App);
    fn on_splash(&self, app: &mut App);

    fn offset(&self, app: &App) -> (f32, f32);
    fn host_body(&self, app: &App) -> Body;
    fn guest_body(&self, app: &App, g: &Guest) -> Body;
    fn guest_fit(&self, _app: &App, _guest: Kind) -> (f32, f32) {
        (1.0, 0.0)
    }
    fn stage(&self, app: &App) -> (f32, f32) {
        (0.0, app.w as f32)
    }
    fn visit_scale(&self, _app: &App, target: f32) -> f32 {
        target
    }
    fn host_x(&self, _app: &App, x: f32) -> f32 {
        x
    }
    fn guest_x(&self, _app: &App, _guest: Kind, x: f32) -> f32 {
        x
    }
    fn guest_drift(&self, _app: &App, _guest: Kind, _x: f32, dx: f32) -> f32 {
        dx
    }
    fn draw_scene(&self, cv: &mut Canvas, app: &App);
    fn draw_body(&self, cv: &mut Canvas, body: &Body, app: &App, id: u8);
    fn draw_fx(&self, cv: &mut Canvas, app: &App);
    fn treat_glyph(&self) -> &'static str;
}

impl Kind {
    pub fn pet(self) -> Option<&'static dyn Pet> {
        match self {
            Kind::Squid => None,
            Kind::Cat => Some(&crate::cat::CAT),
            Kind::Dog => Some(&crate::dog::DOG),
            Kind::Capybara => Some(&crate::capybara::CAPY),
        }
    }

    pub const ALL: [Kind; 4] = [Kind::Squid, Kind::Cat, Kind::Dog, Kind::Capybara];

    pub fn breed_names(self) -> Vec<&'static str> {
        match self.pet() {
            Some(p) => p.breeds(),
            None => crate::art::PRESETS.iter().map(|p| p.0).collect(),
        }
    }
}

pub fn breed_list(p: &dyn Pet) -> String {
    let mut v = p.breeds();
    v.push("random");
    v.join(", ")
}

pub fn parse_breed(p: &dyn Pet, s: &str) -> Option<Result<usize, ()>> {
    let norm = |x: &str| x.to_ascii_lowercase().replace(['-', '_'], " ");
    let s = norm(s);
    if s == "random" {
        return Some(Err(()));
    }
    p.breeds().iter().position(|b| norm(b) == s).map(Ok)
}

pub fn random_breed(p: &dyn Pet, seed: u64) -> usize {
    rand::rngs::StdRng::seed_from_u64(seed).random_range(0..p.breeds().len())
}

#[cfg(test)]
mod tests;
