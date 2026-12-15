use super::{CHEW_FROM, CHEW_T, CapyPose, MUD_T, VARIANTS};
use crate::app::{App, BOOP, Behavior, Heart, Key, Kind, State, ease};
use crate::art::{Body, Canvas, Geo};
use crate::capybara_art as art;
use crate::link::Msg;
use crate::pet::{Pet, Throw};
use crate::social::Guest;
use rand::Rng;

pub struct CapyPet;
pub static CAPY: CapyPet = CapyPet;

impl Pet for CapyPet {
    fn kind(&self) -> Kind {
        Kind::Capybara
    }
    fn name(&self) -> &'static str {
        "capybara"
    }
    fn breeds(&self) -> Vec<&'static str> {
        VARIANTS.iter().map(|v| v.name).collect()
    }
    fn init(&self, app: &mut App) {
        app.init_capy();
    }
    fn geo(&self, w: u16, h: u16, scale: f32) -> Geo {
        art::geo_capy(w, h, scale)
    }
    fn pick_idle(&self, app: &mut App) -> Behavior {
        app.capy_pick_idle()
    }
    fn start_idle(&self, app: &mut App, b: Behavior) {
        app.capy_start_idle(b);
    }
    fn update(&self, app: &mut App, dt: f32) {
        app.capy_update(dt);
    }
    fn msg_for(&self, k: Key) -> &'static str {
        App::capy_msg(k)
    }
    fn boop_msg(&self) -> &'static str {
        "Mrrp?"
    }
    fn mote_chars(&self) -> [char; 3] {
        ['\u{b0}', '.', '~']
    }
    fn stream_char(&self) -> char {
        '\u{b0}'
    }
    fn drag_label(&self) -> &'static str {
        "Scratched"
    }
    fn drag_verb(&self) -> &'static str {
        "scratch"
    }
    fn hints(&self, social: bool) -> &'static str {
        if social {
            "[f] melon   [p] pet   [space] roll   [v] visit   [c] breed   [q] quit"
        } else {
            "[f] melon   [p] pet   [space] roll   [c] breed   [q] quit"
        }
    }
    fn on_press(&self, app: &mut App, k: Key) {
        let g = app.geo();
        match k {
            Key::Feed => {
                // a slice arcs in from the side the capybara faces
                let x = app.capy.x;
                let side = app.capy.face;
                let sx = (x + side * app.w as f32 * 0.4).clamp(2.0, app.w as f32 - 3.0);
                app.add_fish((sx, (g.top + g.mh) as f32));
                app.feed.dur = app.feed.dur.max(app.feed.st + CHEW_FROM + CHEW_T + 0.3);
                app.capy.flop = app.capy.flop.min(0.5);
            }
            Key::Pet => {
                app.bump(k, 3.0);
                let (hx, hy) = art::head_top(&app.capy_host_body(), app.w, app.h);
                let n = app.rng.random_range(3..=5);
                for _ in 0..n {
                    let x = hx + app.rng.random_range(-g.hwh..=g.hwh);
                    let age = -app.rng.random_range(0.0..0.6);
                    app.hearts.push(Heart {
                        x,
                        y: hy - 1.0,
                        age,
                        life: 2.0,
                    });
                }
            }
            Key::Play => {
                app.bump(k, 1.0);
                if app.capy.roll_t.is_none() {
                    app.capy.to_mud = true;
                }
            }
        }
    }
    fn on_ruffle(&self, app: &mut App, _col: u16, _row: u16) {
        app.set_msg("Fluff!");
    }
    fn foods(&self, app: &App) -> Vec<(f32, f32)> {
        app.capy_melons().into_iter().map(|m| (m.0, m.1)).collect()
    }
    fn arrive_msg(&self, breed: u8) -> Msg {
        Msg::ArriveCapybara(breed)
    }
    fn throws(&self) -> Throw {
        Throw::Splash
    }
    fn on_mouse(&self, app: &mut App, dir: f32) {
        // watches the toy mouse go by, ears twitching
        app.capy.watch = (dir, 3.0);
        app.note = Some(("*watches the mouse*".to_string(), 2.0));
    }
    fn on_ink(&self, app: &mut App, ox: f32) {
        // inked: wear the splat to the hot spring and soak it off
        app.splat = Some((3.0, ox));
        app.capy.wash = true;
        app.note = Some(("Pfft! Bath time.".to_string(), 2.0));
        app.state = State::IdleBehavior(Behavior::Soak);
        app.st = 0.0;
        app.capy_start_idle(Behavior::Soak);
    }
    fn on_bark(&self, app: &mut App) {
        // one ear flick, nothing more
        app.capy.flick = 0.6;
        app.note = Some(("*ear flick*".to_string(), 1.5));
    }
    fn on_splash(&self, app: &mut App) {
        app.capy.mud = MUD_T;
        app.note = Some(("Mud? Nice.".to_string(), 2.0));
    }
    fn offset(&self, app: &App) -> (f32, f32) {
        let x = if app.capy.x == 0.0 {
            app.capy_home()
        } else {
            app.capy.x
        };
        let jolt = if app.jolt > 0.0 {
            -(app.jolt / 0.4).min(1.0)
        } else {
            0.0
        };
        // shivering after a soak: a one-column jitter
        let shiver = if app.capy.shiver > 0.0 {
            if (app.t * 14.0) as i32 % 2 == 0 {
                1.0
            } else {
                -1.0
            }
        } else {
            0.0
        };
        (x + shiver - app.geo().cx as f32, jolt + app.fx.dy)
    }
    fn host_body(&self, app: &App) -> Body {
        app.capy_host_body()
    }
    fn guest_fit(&self, app: &App, guest: Kind) -> (f32, f32) {
        // guests stand on the bank beside the pool, a little smaller than the host
        let ground = crate::dog_art::ground(app.w, app.h).0;
        let (_, hh) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
        match guest {
            Kind::Cat => {
                let total = ((hh * 0.75).round() as i32).max(6);
                let fit = total as f32 / (app.h as f32 * 0.68 * app.scale).max(1.0);
                (fit, (ground - (3 + total) + 1) as f32)
            }
            Kind::Squid => {
                let s = 0.7 * (hh + 1.0) * 0.75 / 0.8 / (app.h as f32 * 0.8);
                let total = ((app.h as f32 * 0.8 * s).round() as i32).max(8);
                (s / app.scale.max(0.05), (ground - 4 - total) as f32 - 1.0)
            }
            Kind::Dog => (0.78, 0.0),
            Kind::Capybara => (0.85, 0.0),
        }
    }
    fn stage(&self, app: &App) -> (f32, f32) {
        // the bank right of the hot spring
        let pl = art::pool(app.w, app.h);
        (pl.x1 as f32 + 2.0, app.w as f32 - 1.0)
    }
    fn visit_scale(&self, app: &App, target: f32) -> f32 {
        let (l, r) = self.stage(app);
        let (back, front) = art::reach(app.w, app.h, art::capy_h(app.w, app.h, 1.0));
        let mut need = back + front;
        for g in &app.guests {
            let (gb, gf) = art::reach(
                app.w,
                app.h,
                art::capy_h(app.w, app.h, app.guest_fit(g.kind).0),
            );
            need += gb + gf + 2.0;
        }
        let fit = (r - l) / need;
        (if fit >= 0.85 { 1.0 } else { fit }).min(1.0).max(target)
    }
    fn host_x(&self, app: &App, x: f32) -> f32 {
        let (l, r) = self.stage(app);
        let (back, front) = art::reach(app.w, app.h, art::capy_h(app.w, app.h, app.scale));
        let (lo, hi) = (l + back, r - front);
        if lo <= hi {
            x.clamp(lo, hi)
        } else {
            (lo + hi) / 2.0
        }
    }
    fn guest_body(&self, app: &App, g: &Guest) -> Body {
        let cx = app.geo().cx;
        let tt = app.t + g.t0;
        let fit = app.guest_fit(Kind::Capybara);
        let face = if g.side < 0.0 { 1.0 } else { -1.0 };
        let stroked = g.touch.stroke > 0.0;
        let ear = if g.bark > 0.0 || g.startle > 0.0 {
            (tt * 30.0).sin()
        } else {
            0.0
        };
        Body {
            kind: Kind::Capybara,
            breed: g.color,
            breed_from: g.color,
            bfade: 1.0,
            boop: (g.touch.boop / BOOP).clamp(0.0, 1.0),
            head_dy: g.touch.dy(),
            dir: g.touch.dir,
            cpose: CapyPose {
                face,
                chin: if stroked { 1.0 } else { 0.0 },
                bliss: stroked,
                nose: g.touch.boop,
                wide: g.touch.boop > 0.0 || g.startle > 0.0,
                ear,
                // a passing toy mouse: the head turns to watch it
                look: if g.startle > 0.0 && g.startle_dir * face < 0.0 {
                    -1.0
                } else {
                    0.0
                },
                ..Default::default()
            },
            splat: g.splat,
            mud: (g.splash / 2.0).min(1.0),
            cx,
            dx: g.x - cx as f32 + g.fx.dx,
            dy: g.fx.dy + fit.1,
            scale: app.scale * fit.0,
            blush: (g.touch.stroke / 0.5).min(1.0),
            bright: g.fx.bright,
            dark: g.fx.dark,
            closed: stroked,
            blink: tt % 5.0 < 0.15,
            lean: 0.0,
            food_x: g.x,
            t: tt,
            touch: ease(g.touch.touch),
            touch_at: g.touch.at,
            ruffle: g.touch.ruffle_k(),
            ruffle_at: g.touch.ruffle_at,
            tag: (g.tag > 0.0).then_some("guest"),
            ..Body::default()
        }
    }
    fn draw_scene(&self, cv: &mut Canvas, app: &App) {
        art::draw_bank(cv, app);
    }
    fn draw_body(&self, cv: &mut Canvas, body: &Body, app: &App, id: u8) {
        let pool = (body.kind == Kind::Capybara && app.kind == Kind::Capybara)
            .then(|| art::pool(app.w, app.h));
        art::draw_capy_into(cv, body, id, app.w, app.h, pool);
    }
    fn draw_fx(&self, cv: &mut Canvas, app: &App) {
        art::draw_props(cv, app);
    }
    fn treat_glyph(&self) -> &'static str {
        "\\%/"
    }
}
