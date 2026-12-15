use super::{
    BREEDS, CHASE_T, DogPose, PLAY_LEN, ROLL_LEN, RollPose, TOSS_CATCH, TOSS_LAND, TURN_T, roll_at,
};
use crate::app::{App, BOOP, Behavior, Heart, Key, Kind, State, ease};
use crate::art::{Body, Canvas, Geo};
use crate::link::Msg;
use crate::pet::{Pet, Throw};
use crate::social::Guest;
use rand::Rng;

pub struct DogPet;
pub static DOG: DogPet = DogPet;

/// Column a guest is drawn centred on (a squid also jerks aside when startled).
pub(crate) fn guest_drawn_x(g: &Guest) -> f32 {
    match g.kind {
        Kind::Squid => g.x + g.fx.dx - g.startle_dir * g.jerk(),
        _ => g.x + g.fx.dx,
    }
}

/// How far (columns) a guest of `kind` reaches left and right of its centre (a cat's tail
/// makes it lopsided): as measured on screen, or a generous estimate before that.
pub(crate) fn guest_reach(app: &App, kind: Kind) -> (f32, f32) {
    if let Some(e) = app
        .dog
        .guest_half
        .iter()
        .find(|e| e.0 == kind && (e.1, e.2) == (app.w, app.h))
    {
        let k = app.scale.max(0.05);
        return (e.3 * k, e.4 * k);
    }
    let half = guest_half_estimate(app, kind);
    (half, half)
}

/// A guest's drawn width (columns, at the current scale), from the half that faces away
/// from the dog: the measured half towards the dog can run into the dog's own cells.
fn guest_span(app: &App, g: &Guest) -> f32 {
    let (l, r) = guest_reach(app, g.kind);
    2.0 * if g.side < 0.0 { l } else { r }
}

/// How far (in seated widths, `seat_dims().0`) the seated dog reaches from its centre to
/// the left (floppy ears and paws); the tail reaches a little further right.
const SEAT_REACH: f32 = 0.65;

/// Half the seated dog's whole drawn width (ears, paws and tail), in seated widths.
const DOG_REACH: f32 = 0.72;

fn guest_half_estimate(app: &App, kind: Kind) -> f32 {
    if kind == Kind::Squid {
        let (s, _) = squid_guest_size(app);
        let g = crate::art::geo_s(app.w, app.h, s);
        (g.hwh * 0.9 * 3.4 + g.maxw * 0.5).max(g.maxw + 2.0)
    } else {
        app.w as f32 * 0.12
    }
}

/// A squid guest's size factor (absolute, not relative to the host's) and height in rows:
/// about 0.8 of the seated dog's height.
fn squid_guest_size(app: &App) -> (f32, i32) {
    let (_, hh) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
    let s = 0.7 * (hh + 1.0) * 0.75 / 0.8 / (app.h as f32 * 0.8);
    let total = ((app.h as f32 * 0.8 * s).round() as i32).max(8);
    (s, total)
}

impl Pet for DogPet {
    fn kind(&self) -> Kind {
        Kind::Dog
    }
    fn name(&self) -> &'static str {
        "dog"
    }
    fn breeds(&self) -> Vec<&'static str> {
        BREEDS.iter().map(|b| b.name).collect()
    }
    fn init(&self, app: &mut App) {
        app.init_dog();
    }
    fn geo(&self, w: u16, h: u16, scale: f32) -> Geo {
        crate::dog_art::geo_dog(w, h, scale)
    }
    fn pick_idle(&self, app: &mut App) -> Behavior {
        app.dog_pick_idle()
    }
    fn start_idle(&self, app: &mut App, b: Behavior) {
        app.dog_start_idle(b);
    }
    fn update(&self, app: &mut App, dt: f32) {
        app.dog_motes(dt);
        // no wander across the yard during an action or right after it: the dog sits a
        // moment first, so e.g. a roll-over does not run on into a walk
        if app.any_react() || app.state != State::Idle {
            app.next_burst = app.next_burst.max(app.t + 2.5);
        }
        if !app.pet.on {
            app.dog.roll_base = None;
        }
        app.dog_update(dt);
        // side view while moving, spinning or rolling; then the head turns to the front
        let p = app.dog_pose();
        let moving = p.walking || p.running || p.spin.abs() < 0.999;
        let side = moving || p.roll_pose().is_some_and(|(r, _)| r != RollPose::Sit);
        if side {
            app.dog.turn_up = moving;
        }
        app.dog.sideways = if side {
            1.0
        } else {
            (app.dog.sideways - dt / TURN_T).max(0.0)
        };
        if app.t >= app.dog.next_wag + 0.8 {
            app.dog.next_wag = app.t + app.rng.random_range(3.0..8.0);
        }
        // last, once facing and pose for this frame are settled
        app.dog_keep_clear(dt);
    }
    fn msg_for(&self, k: Key) -> &'static str {
        App::dog_msg(k)
    }
    fn boop_msg(&self) -> &'static str {
        "Arf?"
    }
    fn mote_chars(&self) -> [char; 3] {
        ['.', '*', '\u{b0}']
    }
    fn stream_char(&self) -> char {
        '*'
    }
    fn drag_label(&self) -> &'static str {
        "Scritched"
    }
    fn drag_verb(&self) -> &'static str {
        "scritch"
    }
    fn hints(&self, social: bool) -> &'static str {
        if social {
            "[f] biscuit   [p] pet   [space] ball   [v] visit   [c] breed   [q] quit"
        } else {
            "[f] biscuit   [p] pet   [space] ball   [c] breed   [q] quit"
        }
    }
    fn on_press(&self, app: &mut App, k: Key) {
        let g = app.geo();
        match k {
            Key::Feed => {
                // toss from a random side; alternate catching it and letting it land
                let x = g.cx as f32 + app.dog_dx();
                let side = if app.rng.random_bool(0.5) { 1.0 } else { -1.0 };
                let sx = (x + side * app.w as f32 * 0.42).clamp(2.0, app.w as f32 - 3.0);
                app.dog.toss_flip = !app.dog.toss_flip;
                let mode = if app.dog.toss_flip {
                    TOSS_CATCH
                } else {
                    TOSS_LAND
                };
                app.add_fish((sx, mode));
            }
            Key::Pet => {
                let fresh = !app.pet.on || app.dog.roll_base.is_none();
                app.bump(k, 3.0);
                if fresh {
                    app.dog.roll_base = Some(app.pet.st);
                    app.pet.dur = app.pet.dur.max(app.pet.st + ROLL_LEN);
                }
                let n = app.rng.random_range(3..=5);
                for _ in 0..n {
                    let x = app.spawn_x() + app.rng.random_range(-g.hwh..=g.hwh);
                    let age = -app.rng.random_range(0.0..0.6);
                    app.hearts.push(Heart {
                        x,
                        y: (g.top + g.mh / 2) as f32,
                        age,
                        life: 2.0,
                    });
                }
            }
            Key::Play => {
                app.bump(k, PLAY_LEN);
                app.dart_from = (app.dog_play_dx(), 0.0);
                app.dart_s = 0.0;
                let lim = (app.w as f32 / 2.0 - g.maxw * 1.3).max(0.0);
                let first = if app.rng.random_bool(0.5) { 1.0 } else { -1.0 };
                let r = app.rng.random_range(0.6..=1.0);
                // the ball lands where the dog can fetch it without covering the doghouse or
                // running out of the pane; the other side when that leaves too short a run
                let mut best = (f32::MIN, first, 0.0);
                for side in [first, -first] {
                    let d = side * lim * r;
                    let d = d + app.ball_shift(d, side);
                    if side * d > best.0 {
                        best = (side * d, side, d);
                    }
                    if side * d >= 0.3 * lim {
                        break;
                    }
                }
                let (_, side, d) = best;
                app.dog.ball_dx = d;
                app.dog.face = side;
                app.dog.bark_t = 0.6;
                app.play.dur = app.play.dur.max(app.play.st + PLAY_LEN);
            }
        }
    }
    fn on_ruffle(&self, app: &mut App, _col: u16, _row: u16) {
        app.set_msg("Brrrr!");
    }
    fn foods(&self, app: &App) -> Vec<(f32, f32)> {
        if !app.feed.on {
            return vec![];
        }
        let body = app.dog_host_body();
        let mouth = crate::dog_art::mouth_pos(app, &body);
        let g = app.geo();
        let feet = (g.top + g.mh + g.hh + g.al) as f32;
        let x = g.cx as f32 + app.offset().0;
        app.fish
            .iter()
            .filter_map(|f| {
                let a = app.fish_age(f);
                if !(0.0..=2.4).contains(&a) {
                    return None;
                }
                let start = (f.from.0, feet - g.maxw * 0.9);
                let land = f.from.1 == TOSS_LAND;
                let (end_t, carry_t) = if land { (0.9, 1.4) } else { (1.1, 1.1) };
                if land {
                    let side = (f.from.0 - x).signum();
                    let mut hb = body.clone();
                    hb.dpose.head_down = 1.0;
                    hb.dpose.look_up = 0.0;
                    hb.dpose.spin = side;
                    let gp = crate::dog_art::mouth_pos(app, &hb);
                    let ground = (gp.0, feet);
                    if a < end_t {
                        let u = a / end_t;
                        Some((
                            start.0 + (ground.0 - start.0) * u,
                            start.1 + (ground.1 - start.1) * u - 8.0 * 4.0 * u * (1.0 - u),
                        ))
                    } else if a < carry_t {
                        Some(ground)
                    } else {
                        Some(mouth)
                    }
                } else if a < end_t {
                    let u = a / end_t;
                    Some((
                        start.0 + (mouth.0 - start.0) * u,
                        start.1 + (mouth.1 - start.1) * u - 8.0 * 4.0 * u * (1.0 - u),
                    ))
                } else {
                    Some(mouth)
                }
            })
            .collect()
    }
    fn arrive_msg(&self, breed: u8) -> Msg {
        Msg::ArriveDog(breed)
    }
    fn throws(&self) -> Throw {
        Throw::Bark
    }
    fn on_mouse(&self, app: &mut App, dir: f32) {
        // chase the toy mouse across the yard
        app.dog.chase = (dir, CHASE_T);
        app.set_msg("Woof woof!");
    }
    fn on_ink(&self, app: &mut App, ox: f32) {
        // inked: a splat on the coat, shaken off
        app.splat = Some((2.0, ox));
        app.note = Some(("Pfft!".to_string(), 2.0));
    }
    fn on_bark(&self, app: &mut App) {
        // another dog barks: tilt the head and bark back
        app.touch.boop = BOOP;
        app.dog.bark_t = 0.6;
    }
    fn on_splash(&self, app: &mut App) {
        // mud! roll in it happily, and wear the flecks a while
        let fresh = !app.pet.on || app.dog.roll_base.is_none();
        app.bump(Key::Pet, 3.0);
        if fresh {
            app.dog.roll_base = Some(app.pet.st);
            app.pet.dur = app.pet.dur.max(app.pet.st + ROLL_LEN);
        }
        app.dog.mud = crate::social::SPLASH_T + 2.0;
        app.note = Some(("Mud! Wheee!".to_string(), 2.0));
    }
    fn offset(&self, app: &App) -> (f32, f32) {
        let jolt = if app.jolt > 0.0 {
            -(app.jolt / 0.4).min(1.0)
        } else {
            0.0
        };
        (app.dog_dx(), jolt + app.fx.dy)
    }
    fn host_body(&self, app: &App) -> Body {
        let mut body = app.dog_host_body();
        // the pose may have moved on since the last update measured it: top up the step
        // away from the doghouse for this frame
        let p = &body.dpose;
        if !(p.seated() || p.inside || p.roll > 0.0 || app.dog.nap_k > 0.0) {
            let (lo, hi) = app.yard_range(&body);
            let c = app.dog.clear_dx;
            body.dx += c.min(hi).max(lo) - c;
        }
        body
    }
    fn guest_fit(&self, app: &App, guest: Kind) -> (f32, f32) {
        let ground = crate::dog_art::ground(app.w, app.h).0;
        match guest {
            // a visiting cat is smaller than the host and stands on the lawn
            Kind::Cat => {
                let (_, hh) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
                let total = ((hh * 0.75).round() as i32).max(6);
                let fit = total as f32 / (app.h as f32 * 0.68 * app.scale).max(1.0);
                (fit, (ground - (3 + total) + 1) as f32)
            }
            // a visiting squid floats over the lawn, about 0.8 of the seated dog's height
            // (as in the cat room) with all its tentacles above the grass
            Kind::Squid => {
                let (s, total) = squid_guest_size(app);
                let fit = s / app.scale.max(0.05);
                (fit, (ground - 4 - total) as f32 - 1.0)
            }
            Kind::Dog => (1.0, 0.0),
            // a visiting capybara sits on the lawn, about 3/4 of the dog's height
            Kind::Capybara => (0.75, 0.0),
        }
    }
    fn guest_drift(&self, app: &App, guest: Kind, x: f32, dx: f32) -> f32 {
        let dog_x = app.geo().cx as f32 + app.host_dx;
        if x >= dog_x {
            return dx;
        }
        // a guest between the doghouse and the dog keeps to its stretch of lawn: never
        // over the house, never into the room the dog runs and fetches in
        let (l, r) = guest_reach(app, guest);
        let (ww, _) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
        let gap = if guest == Kind::Squid { 5.0 } else { 3.0 };
        let lo = (1.0 + l + gap).min(x);
        let hi = (dog_x - SEAT_REACH * ww - r - 1.0).max(x);
        (x + dx).clamp(lo, hi) - x
    }
    fn visit_scale(&self, app: &App, target: f32) -> f32 {
        // the dog and its guests keep their solo size while they fit side by side across
        // the pane; only a crowd shrinks, and never below the engine's `target`
        let k = app.scale.max(0.05);
        let (ww, _) = crate::dog_art::seat_dims(app.w, app.h, 1.0);
        let mut need = 2.0 * DOG_REACH * ww;
        for g in &app.guests {
            need += guest_span(app, g) / k + 2.0;
        }
        let room = app.w as f32 - 2.0;
        // small overlaps are not worth a size change: stay full size unless it clearly
        // does not fit, so the dog never flickers between sizes as a guest moves
        let fit = room / need;
        (if fit >= 0.85 { 1.0 } else { fit }).min(1.0).max(target)
    }
    fn host_x(&self, app: &App, x: f32) -> f32 {
        // keep the seated dog on the pane with room for the guests on each side of it
        let (ww, _) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
        let half = DOG_REACH * ww;
        let (mut left, mut right) = (0.0, 0.0);
        for g in &app.guests {
            let span = guest_span(app, g) + 1.0;
            if g.side < 0.0 {
                left += span;
            } else {
                right += span;
            }
        }
        let lo = 1.0 + left + half;
        let hi = app.w as f32 - 2.0 - right - half;
        if lo <= hi {
            x.clamp(lo, hi)
        } else {
            (lo + hi) / 2.0
        }
    }

    fn stage(&self, app: &App) -> (f32, f32) {
        (1.0, app.w as f32 - 1.0)
    }
    fn guest_x(&self, app: &App, guest: Kind, x: f32) -> f32 {
        // keep the guest (a squid's tentacle tips, a cat's tail included) on the open
        // lawn, clear of the doghouse and of the seated dog
        let (l, r) = guest_reach(app, guest);
        let (ww, _) = crate::dog_art::seat_dims(app.w, app.h, app.scale);
        let dog_x = app.geo().cx as f32 + app.host_dx;
        let dog_half = SEAT_REACH * ww;
        if x < dog_x {
            let (lo, hi) = (1.0 + l, dog_x - dog_half - r - 1.0);
            if lo <= hi {
                // next to the house, leaving the standing dog the most room to play
                lo
            } else {
                (lo + hi) / 2.0
            }
        } else {
            x.max(dog_x + dog_half + l + 1.0)
        }
    }
    fn guest_body(&self, app: &App, g: &Guest) -> Body {
        let cx = app.geo().cx;
        let tt = app.t + g.t0;
        let running = g.startle > 0.0;
        let dir = if g.side < 0.0 { 1.0 } else { -1.0 };
        let face = if running { -g.startle_dir } else { dir };
        let face = if face == 0.0 { dir } else { face };
        let shake: f32 = g
            .splat
            .map_or(0.0, |(l, _)| if l < 1.4 { 0.8 } else { 0.0 });
        let barked = g.bark > 0.0;
        Body {
            kind: Kind::Dog,
            breed: g.color,
            breed_from: g.color,
            bfade: 1.0,
            boop: (g.touch.boop / BOOP).clamp(0.0, 1.0),
            head_dy: g.touch.dy(),
            dir: g.touch.dir,
            dpose: DogPose {
                walking: false,
                running,
                step: tt * 20.0,
                wag: if g.touch.stroke > 0.0 || (tt % 7.0) < 1.5 {
                    0.8
                } else {
                    0.0
                },
                wag_ph: tt * 14.0,
                fast_ph: tt * 30.0,
                shake: shake.max(g.touch.ruffle_k()),
                tilt: if barked {
                    0.8
                } else {
                    (g.touch.boop / BOOP).clamp(0.0, 1.0) * 0.8
                },
                spin: face,
                // rolling in a capybara's mud splash
                roll: if g.splash > 0.0 {
                    roll_at(crate::social::SPLASH_T - g.splash)
                } else {
                    0.0
                },
                tongue: running as u8 as f32,
                open: if running { 0.5 } else { 0.0 },
                ..Default::default()
            },
            splat: g.splat,
            mud: (g.splash / 2.0).min(1.0),
            cx,
            dx: g.x - cx as f32 + g.fx.dx,
            dy: g.fx.dy,
            scale: app.scale,
            blush: (g.touch.stroke / 0.5).min(1.0),
            bright: g.fx.bright,
            dark: g.fx.dark,
            closed: g.touch.stroke > 0.0,
            blink: tt % 5.0 < 0.15,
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
        crate::dog_art::draw_yard(cv, app);
    }
    fn draw_body(&self, cv: &mut Canvas, body: &Body, app: &App, id: u8) {
        crate::dog_art::draw_dog_into(cv, body, app.mono, id, app.w, app.h);
    }
    fn draw_fx(&self, cv: &mut Canvas, app: &App) {
        crate::dog_art::draw_props(cv, app);
    }
    fn treat_glyph(&self) -> &'static str {
        "(o)"
    }
}
