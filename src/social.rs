//! Visits, messages between pets, the shared-window layout and play moves.
//! Pure state logic: sockets live in `link`, drawing in `art`.
use crate::app::{App, Flyer, Heart, Key, Kind, ease};
use crate::art::{Body, PRESETS};
use crate::link::Msg;
use crate::pet::{Pet, Throw};
use rand::Rng;
use rand::seq::SliceRandom;

mod messages;

/// Seconds to swim out of / into a window.
pub const LEAVE_T: f32 = 1.5;
/// Seconds a guest stays (from arrival) before swimming home.
pub const VISIT_LEN: f32 = 18.0;
const MOVE_LEN: f32 = 4.0;
/// Width of one squid at rest, in multiples of `maxw`, used to decide when to shrink.
const FOOT: f32 = 3.7;
const HELLO: f32 = 0.3;
const PEER_TIMEOUT: f32 = 1.0;
/// Minimum seconds between sent fish, and between sent ink puffs.
pub const SEND_GAP: f32 = 5.0;
/// Seconds a pet reacts to a bark.
pub const BARK_T: f32 = 1.6;
/// Seconds a pet reacts to a mud splash.
pub const SPLASH_T: f32 = 4.0;
/// Seconds a squid spends jetting away from a bark.
pub const SCARE_T: f32 = 4.0;
const AWAY_FAILSAFE: f32 = 45.0;

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(
    clippy::enum_variant_names,
    reason = "`Home::Home` is the pet at home, the state the others leave and return to"
)]
pub enum Home {
    Home,
    Pending { to: u32, t0: f32 },
    Leaving { to: u32, u: f32, side: f32 },
    Away { host: u32, since: f32 },
    Returning { u: f32, dur: f32, side: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Peer {
    pub seen: f32,
    pub away: bool,
    pub accept: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GPhase {
    Entering,
    Present,
    Leaving,
}

/// Per-squid play offsets for the current move.
#[derive(Clone, Copy, Default, Debug)]
pub struct Fx {
    pub dx: f32,
    pub dy: f32,
    pub bright: f32,
    pub dark: f32,
}

pub struct Guest {
    pub pid: u32,
    pub kind: Kind,
    pub color: usize,
    pub phase: GPhase,
    pub side: f32,
    pub u: f32,
    pub age: f32,
    pub x: f32,
    pub from_x: f32,
    pub to_x: f32,
    pub t0: f32,
    pub tag: f32,
    pub fx: Fx,
    pub touch: crate::app::Touch,
    /// Seconds left of a startle at a toy mouse, and the mouse's direction.
    pub startle: f32,
    pub startle_dir: f32,
    /// Ink splat on a cat guest: (seconds left, x offset).
    pub splat: Option<(f32, f32)>,
    /// Seconds left of a reaction to a bark.
    pub bark: f32,
    /// Seconds left of a reaction to a capybara's mud splash.
    pub splash: f32,
}

pub enum In {
    Fish,
    Ink,
    Mouse,
    Bark,
    Splash,
    Bubbles(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mv {
    Chase,
    HighFive,
    InkTag,
    Flash,
}

pub struct PlayCtl {
    pub mv: Mv,
    pub u: f32,
    /// Participants left to right; 0 is the host.
    parts: Vec<u32>,
    lead: usize,
    dir: f32,
    a: usize,
    fired: u8,
}

/// Own-visit interval (seconds) and cooldown after any visit.
const VISIT_MIN: f32 = 1200.0;
const VISIT_MAX: f32 = 1800.0;
const VISIT_COOLDOWN: f32 = 600.0;

pub(crate) fn sin_pulse(s: f32, len: f32) -> f32 {
    if (0.0..len).contains(&s) {
        (std::f32::consts::PI * s / len).sin()
    } else {
        0.0
    }
}

impl Guest {
    /// Sideways jerk (cells) of a startle.
    pub(crate) fn jerk(&self) -> f32 {
        if self.startle > 0.0 {
            2.0 * ease(((crate::app::STARTLE_T - self.startle) / 0.15).min(1.0))
        } else {
            0.0
        }
    }
}

impl App {
    /// Turn on visits and messages for this process.
    pub fn enable_social(&mut self, pid: u32) {
        self.social = true;
        self.pid = pid;
        self.next_visit = self.t + self.vrng.random_range(VISIT_MIN..VISIT_MAX);
        self.next_bubble = self.t + self.vrng.random_range(45.0..90.0);
        let h = self.hello();
        self.outbox.push((None, h));
    }

    /// Tell neighbors we are going (quit): guests are sent home, hosts drop us.
    pub fn shutdown(&mut self) {
        if self.social {
            self.outbox.push((None, Msg::Bye));
        }
    }

    fn hello(&self) -> Msg {
        Msg::Hello {
            away: self.home != Home::Home,
            accept: self.w >= 40 && self.h >= 12,
        }
    }

    pub fn is_away(&self) -> bool {
        matches!(self.home, Home::Away { .. })
    }

    /// Unscaled layout of this process's own pet.
    fn geo_full(&self) -> crate::art::Geo {
        match self.pet() {
            Some(p) => p.geo(self.w, self.h, 1.0),
            None => crate::art::geo(self.w, self.h),
        }
    }

    pub fn kind_of(&self, pid: u32) -> Kind {
        if pid == 0 {
            self.kind
        } else {
            self.guests
                .iter()
                .find(|g| g.pid == pid)
                .map_or(self.kind, |g| g.kind)
        }
    }

    fn note(&mut self, s: &str, secs: f32) {
        self.note = Some((s.to_string(), secs));
    }

    fn rand_side(&mut self) -> f32 {
        if self.vrng.random_bool(0.5) {
            1.0
        } else {
            -1.0
        }
    }

    /// Cells beyond the window edge where a squid is fully out of sight.
    fn margin(&self) -> f32 {
        3.0 * self.geo_full().maxw + self.h as f32 * 0.5 + 4.0
    }

    fn off_x(&self, side: f32) -> f32 {
        if side < 0.0 {
            -self.margin()
        } else {
            self.w as f32 + self.margin()
        }
    }

    fn exit_dist(&self) -> f32 {
        let g = self.geo_full();
        let room = (self.w as f32 / 2.0 - g.maxw * 2.2).max(0.0);
        self.w as f32 / 2.0 + self.margin() + room
    }

    /// Host squid's extra horizontal offset while swimming out of / into its window.
    pub fn home_ox(&self) -> f32 {
        match self.home {
            Home::Leaving { u, side, .. } => side * self.exit_dist() * ease(u / LEAVE_T),
            Home::Returning { u, dur, side } => side * self.exit_dist() * (1.0 - ease(u / dur)),
            _ => 0.0,
        }
    }

    fn cands(&self) -> Vec<u32> {
        self.peers
            .iter()
            .filter(|(_, p)| !p.away && p.accept)
            .map(|(k, _)| *k)
            .collect()
    }

    fn pick_cand(&mut self) -> Option<u32> {
        let c = self.cands();
        if c.is_empty() {
            None
        } else {
            Some(c[self.vrng.random_range(0..c.len())])
        }
    }

    // ---- keys ----

    /// The `v` key.
    pub fn visit_key(&mut self) {
        if !self.social {
            self.note("No one around...", 2.0);
            return;
        }
        match self.home {
            Home::Home => {
                if !self.guests.is_empty() {
                    self.recall_guests();
                } else if self.reserved.is_empty() {
                    match self.pick_cand() {
                        Some(p) => self.begin_visit(p),
                        None => self.note("No one around...", 2.0),
                    }
                }
            }
            Home::Away { host, .. } => self.outbox.push((Some(host), Msg::Recall)),
            _ => {}
        }
    }

    fn begin_visit(&mut self, to: u32) {
        self.home = Home::Pending { to, t0: self.t };
        self.outbox.push((Some(to), Msg::Req));
    }

    fn recall_guests(&mut self) {
        for i in 0..self.guests.len() {
            self.leave_guest(i);
        }
    }

    fn leave_guest(&mut self, i: usize) {
        let to_x = self.off_x(self.guests[i].side);
        let g = &mut self.guests[i];
        if g.phase != GPhase::Leaving {
            g.phase = GPhase::Leaving;
            g.u = 0.0;
            g.from_x = g.x;
            g.to_x = to_x;
        }
    }

    /// Called after a counted feed / space press: maybe send something to a neighbor.
    pub(crate) fn after_press(&mut self, k: Key) {
        if self.home != Home::Home {
            return;
        }
        let g = self.geo();
        let y = (g.top + g.mh + g.hh / 2) as f32;
        match k {
            Key::Feed => {
                if self.t - self.last_fish_send >= SEND_GAP
                    && !self.cands().is_empty()
                    && self.vrng.random_range(0..3) == 0
                {
                    self.last_fish_send = self.t;
                    let side = self.rand_side();
                    self.flyers.push(Flyer {
                        x: self.mouth_x(),
                        y,
                        vx: side * 45.0,
                        ink: false,
                        mouse: false,
                        hit_x: None,
                        target: None,
                    });
                    if let Some(p) = self.pick_cand() {
                        self.outbox.push((Some(p), Msg::Fish));
                    }
                }
            }
            Key::Play => match self.pet().map(Pet::throws) {
                Some(Throw::Bark) => self.send_bark(),
                Some(Throw::Splash) => self.send_splash(),
                thrown => self.send_thrown(thrown == Some(Throw::Mouse), y),
            },
            Key::Pet => {}
        }
    }

    pub(crate) fn update_flyers(&mut self, dt: f32) {
        if self.flyers.is_empty() {
            return;
        }
        let w = self.w as f32;
        let mut hits = vec![];
        let mut mice = vec![];
        for f in &mut self.flyers {
            f.x += f.vx * dt;
            if let Some(hx) = f.hit_x
                && ((f.vx > 0.0 && f.x >= hx) || (f.vx < 0.0 && f.x <= hx))
            {
                f.hit_x = None;
                if f.mouse {
                    // the mouse keeps running off-screen
                    mice.push(f.vx.signum());
                } else {
                    f.vx = 0.0;
                    hits.push((f.x, f.y));
                }
            }
        }
        let mut gh = vec![];
        for f in &mut self.flyers {
            if let Some(pid) = f.target
                && let Some(g) = self.guests.iter().find(|g| g.pid == pid)
                && ((f.vx > 0.0 && f.x >= g.x) || (f.vx < 0.0 && f.x <= g.x))
            {
                f.target = None;
                if !f.mouse {
                    f.vx = 0.0;
                }
                gh.push((pid, f.vx.signum(), f.mouse));
            }
        }
        for (pid, d, mouse) in gh {
            if let Some(g) = self.guests.iter_mut().find(|g| g.pid == pid) {
                if mouse {
                    g.startle = crate::app::STARTLE_T;
                    g.startle_dir = d;
                } else {
                    g.splat = Some((2.0, 0.0));
                    self.note = Some(("Pfft!".to_string(), 2.0));
                }
            }
        }
        for d in mice {
            self.startle = crate::app::STARTLE_T;
            self.startle_dir = d;
            if let Some(p) = self.pet() {
                p.on_mouse(self, d);
            }
        }
        self.flyers
            .retain(|f| (f.vx != 0.0 || f.hit_x.is_some()) && f.x > -8.0 && f.x < w + 8.0);
        for (x, y) in hits {
            if let Some(p) = self.pet() {
                p.on_ink(self, x - self.mouth_x());
                continue;
            }
            self.spawn_ink_v(x, y, 16, 0.0, 14.0);
            self.jolt = 0.4;
            self.note("Eep!", 2.0);
        }
    }

    pub(crate) fn social_update(&mut self, dt: f32) {
        let t = self.t;
        self.hello_t -= dt;
        if self.hello_t <= 0.0 {
            self.hello_t = HELLO;
            let h = self.hello();
            self.outbox.push((None, h));
        }
        // Neighbors that stopped talking are gone.
        let lost: Vec<u32> = self
            .peers
            .iter()
            .filter(|(_, p)| t - p.seen > PEER_TIMEOUT)
            .map(|(k, _)| *k)
            .collect();
        for k in lost {
            self.peers.remove(&k);
            self.drop_peer(k);
        }
        self.reserved.retain(|r| r.1 > t);
        self.home_update(dt);
        self.guests_update(dt);
        self.play_update(dt);
        self.inbox_update(dt);
        self.timers_update();
    }

    fn home_update(&mut self, dt: f32) {
        match self.home {
            Home::Home => {}
            Home::Pending { to, t0 } => {
                if self.t - t0 > 0.8 || !self.peers.contains_key(&to) {
                    self.home = Home::Home;
                }
            }
            Home::Leaving { to, u, side } => {
                let u = u + dt;
                if u < LEAVE_T {
                    self.home = Home::Leaving { to, u, side };
                } else if self.peers.contains_key(&to) {
                    let m = match self.pet() {
                        Some(p) => p.arrive_msg(self.color_idx() as u8),
                        None => Msg::Arrive(self.color_idx() as u8),
                    };
                    self.outbox.push((Some(to), m));
                    self.home = Home::Away {
                        host: to,
                        since: self.t,
                    };
                    self.go_away();
                } else {
                    self.home = Home::Returning {
                        u: 0.0,
                        dur: 0.5,
                        side,
                    };
                }
            }
            Home::Away { host, since } => {
                if !self.peers.contains_key(&host) || self.t - since > AWAY_FAILSAFE {
                    let side = self.rand_side();
                    self.home = Home::Returning {
                        u: 0.0,
                        dur: 0.5,
                        side,
                    };
                }
            }
            Home::Returning { u, dur, side } => {
                let u = u + dt;
                if u >= dur {
                    self.home = Home::Home;
                    self.next_visit = self.t + self.vrng.random_range(VISIT_MIN..VISIT_MAX);
                } else {
                    self.home = Home::Returning { u, dur, side };
                }
            }
        }
    }

    /// Left-to-right layout: `None` is the host, `Some(i)` is `guests[i]`.
    pub fn order(&self) -> Vec<Option<usize>> {
        let mut v: Vec<Option<usize>> = (0..self.guests.len())
            .filter(|&i| self.guests[i].side < 0.0)
            .rev()
            .map(Some)
            .collect();
        v.push(None);
        v.extend(
            (0..self.guests.len())
                .filter(|&i| self.guests[i].side >= 0.0)
                .map(Some),
        );
        v
    }

    fn guests_update(&mut self, dt: f32) {
        let t = self.t;
        // Drop guests whose home went quiet.
        let gone: Vec<u32> = self
            .guests
            .iter()
            .filter(|g| !self.peers.contains_key(&g.pid))
            .map(|g| g.pid)
            .collect();
        self.guests.retain(|g| !gone.contains(&g.pid));
        let _ = t;
        for i in 0..self.guests.len() {
            let g = &mut self.guests[i];
            g.age += dt;
            g.tag = (g.tag - dt).max(0.0);
            g.startle = (g.startle - dt).max(0.0);
            g.bark = (g.bark - dt).max(0.0);
            g.splash = (g.splash - dt).max(0.0);
            if let Some((l, x)) = g.splat {
                g.splat = (l > dt).then_some((l - dt, x));
            }
            if g.phase == GPhase::Present && g.age >= VISIT_LEN {
                self.leave_guest(i);
            }
        }
        let w = self.w as f32;
        let n = 1 + self.guests.len();
        let cx = self.geo().cx as f32;
        let order = self.order();
        let (s0, s1) = self.pet().map_or((0.0, w), |p| p.stage(self));
        let mut done = vec![];
        for (k, who) in order.iter().enumerate() {
            let sx = s0 + (s1 - s0) * (k as f32 + 0.5) / n as f32;
            match who {
                None => {
                    let sx = self.pet().map_or(sx, |p| p.host_x(self, sx));
                    let target = if n == 1 { 0.0 } else { sx - cx };
                    self.host_dx += (target - self.host_dx) * (1.0 - (-6.0 * dt).exp());
                    if (target - self.host_dx).abs() < 0.01 {
                        self.host_dx = target;
                    }
                }
                Some(i) => {
                    let kind = self.guests[*i].kind;
                    let sx = self.pet().map_or(sx, |p| p.guest_x(self, kind, sx));
                    let g = &mut self.guests[*i];
                    match g.phase {
                        GPhase::Entering => {
                            g.u += dt;
                            g.x = g.from_x + (sx - g.from_x) * ease(g.u / LEAVE_T);
                            if g.u >= LEAVE_T {
                                g.phase = GPhase::Present;
                            }
                        }
                        GPhase::Present => {
                            g.x += (sx - g.x) * (1.0 - (-6.0 * dt).exp());
                        }
                        GPhase::Leaving => {
                            g.u += dt;
                            g.x = g.from_x + (g.to_x - g.from_x) * ease(g.u / LEAVE_T);
                            if g.u >= LEAVE_T {
                                done.push(g.pid);
                            }
                        }
                    }
                }
            }
        }
        for pid in done {
            self.outbox.push((Some(pid), Msg::Home));
            self.guests.retain(|g| g.pid != pid);
        }
        // Shrink so everyone fits; ease about 0.7 s.
        let n = 1 + self.guests.len();
        let full = self.geo_full().maxw;
        let target = if n == 1 {
            1.0
        } else {
            let t = (w / (n as f32 * FOOT * full)).min(1.0);
            self.pet().map_or(t, |p| p.visit_scale(self, t))
        };
        self.scale = target + (self.scale - target) * (-6.5 * dt).exp();
        if (self.scale - target).abs() < 0.002 {
            self.scale = target;
        }
    }

    fn pos_of(&self, pid: u32) -> f32 {
        if pid == 0 {
            self.geo().cx as f32 + self.host_dx
        } else {
            self.guests
                .iter()
                .find(|g| g.pid == pid)
                .map_or(0.0, |g| g.x)
        }
    }

    fn start_move(&mut self) {
        if self.bag.is_empty() {
            let mut b = vec![Mv::Chase, Mv::HighFive, Mv::InkTag, Mv::Flash];
            b.shuffle(&mut self.vrng);
            self.bag = b;
        }
        let mv = self.bag.pop().unwrap_or(Mv::Chase);
        let mut parts = vec![];
        for who in self.order() {
            match who {
                None => parts.push(0),
                Some(i) if self.guests[i].phase == GPhase::Present => {
                    parts.push(self.guests[i].pid)
                }
                _ => {}
            }
        }
        let n = parts.len().max(2);
        let lead = self.vrng.random_range(0..n);
        let dir = if self.vrng.random_bool(0.5) {
            1.0
        } else {
            -1.0
        };
        let a = self.vrng.random_range(0..(parts.len().max(2) - 1));
        self.play_ctl = Some(PlayCtl {
            mv,
            u: 0.0,
            parts,
            lead,
            dir,
            a,
            fired: 0,
        });
    }

    fn play_update(&mut self, dt: f32) {
        let present = self.guests.iter().any(|g| g.phase == GPhase::Present);
        self.fx = Fx::default();
        for g in &mut self.guests {
            g.fx = Fx::default();
        }
        if !present || self.home != Home::Home {
            self.play_ctl = None;
            self.bag.clear();
            return;
        }
        if self.play_ctl.is_none() {
            self.start_move();
        }
        let Some(mut ctl) = self.play_ctl.take() else {
            return;
        };
        // Someone may have left since the move began.
        ctl.parts.retain(|&p| {
            p == 0
                || self
                    .guests
                    .iter()
                    .any(|g| g.pid == p && g.phase == GPhase::Present)
        });
        ctl.u += dt;
        let n = ctl.parts.len();
        if n >= 2 {
            let pos: Vec<f32> = ctl.parts.iter().map(|&p| self.pos_of(p)).collect();
            let g = self.geo();
            let slotw = self.w as f32 / (1 + self.guests.len()) as f32;
            let amp = (slotw * 0.3).max(4.0);
            self.move_events(&mut ctl, &pos);
            for i in 0..n {
                let fx = mv_fx(&ctl, i, &pos, amp, 2.6 * g.maxw);
                let pid = ctl.parts[i];
                if pid == 0 {
                    self.fx = fx;
                } else if let Some(gi) = self.guests.iter().position(|g| g.pid == pid) {
                    let (kind, x) = (self.guests[gi].kind, self.guests[gi].x);
                    let mut fx = fx;
                    if let Some(p) = self.pet() {
                        fx.dx = p.guest_drift(self, kind, x, fx.dx);
                    }
                    self.guests[gi].fx = fx;
                }
            }
        }
        if ctl.u < MOVE_LEN {
            self.play_ctl = Some(ctl);
        }
    }

    /// A bark lands on `pid` (the host or a guest in this scene).
    fn bark_at(&mut self, pid: u32) {
        if pid == self.pid {
            if let Some(p) = self.pet() {
                p.on_bark(self);
            } else {
                self.scare = SCARE_T;
            }
        } else if let Some(g) = self.guests.iter_mut().find(|g| g.pid == pid) {
            g.bark = BARK_T;
        }
    }

    /// Squid ink lands on `pid`: pets get a splat and react; a squid is just inked.
    fn ink_at(&mut self, pid: u32) {
        if self.kind_of(pid).pet().is_none() {
            return;
        }
        if pid == self.pid {
            if let Some(p) = self.pet() {
                p.on_ink(self, 0.0);
            }
        } else if let Some(gu) = self.guests.iter_mut().find(|gu| gu.pid == pid) {
            gu.splat = Some((2.0, 0.0));
            self.note("Pfft!", 2.0);
        }
    }

    fn move_events(&mut self, ctl: &mut PlayCtl, pos: &[f32]) {
        let n = ctl.parts.len();
        let g = self.geo();
        let a = ctl.a.min(n - 2);
        let b = a + 1;
        match ctl.mv {
            Mv::HighFive => {
                let mid = (pos[a] + pos[b]) / 2.0;
                let y = (g.top + g.mh + g.hh) as f32 + g.al as f32 * 0.45;
                for (bit, at, count) in [(1u8, 1.3, 5), (2u8, 2.2, 4)] {
                    if ctl.u >= at && ctl.fired & bit == 0 {
                        ctl.fired |= bit;
                        for _ in 0..count {
                            let x = mid + self.vrng.random_range(-3.0..=3.0);
                            let age = -self.vrng.random_range(0.0..0.5);
                            self.hearts.push(Heart {
                                x,
                                y,
                                age,
                                life: 2.0,
                            });
                        }
                    }
                }
            }
            Mv::InkTag => {
                let y = (g.top + g.mh + g.hh / 2) as f32;
                for (bit, at, from, to) in [(1u8, 0.3, a, b), (2u8, 2.3, b, a)] {
                    if ctl.u >= at && ctl.fired & bit == 0 {
                        ctl.fired |= bit;
                        let d = pos[to] - pos[from];
                        let sign = if d >= 0.0 { 1.0 } else { -1.0 };
                        let dist = d.abs().max(10.0);
                        let from_pid = ctl.parts[from];
                        let to_pid = ctl.parts[to];
                        let thrown = self.kind_of(from_pid).pet().map(Pet::throws);
                        match thrown {
                            Some(Throw::Mouse) => {
                                // the cat's turn: it throws the toy mouse
                                self.flyers.push(Flyer {
                                    x: pos[from] + sign * g.maxw * 0.6,
                                    y: g_floor(self) as f32,
                                    vx: sign * 45.0,
                                    ink: false,
                                    mouse: true,
                                    hit_x: (to_pid == self.pid).then_some(pos[to]),
                                    target: (to_pid != self.pid).then_some(to_pid),
                                });
                            }
                            Some(Throw::Bark) => self.bark_at(to_pid),
                            Some(Throw::Splash) => self.splash_at(to_pid),
                            None => {
                                self.spawn_ink_v(
                                    pos[from] + sign * g.maxw * 0.6,
                                    y,
                                    26,
                                    sign * dist * 2.4,
                                    3.0,
                                );
                                self.ink_at(to_pid);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn timers_update(&mut self) {
        let t = self.t;
        if self.home != Home::Home || !self.guests.is_empty() || !self.reserved.is_empty() {
            // Involved in a visit (as guest or host): no own visit for the cooldown after it.
            self.next_visit = self.next_visit.max(t + VISIT_COOLDOWN);
        }
        if t >= self.next_visit {
            let free = self.home == Home::Home
                && self.guests.is_empty()
                && self.reserved.is_empty()
                && !self.any_react();
            match if free { self.pick_cand() } else { None } {
                Some(p) => {
                    self.begin_visit(p);
                    self.next_visit = t + self.vrng.random_range(VISIT_MIN..VISIT_MAX);
                }
                None => self.next_visit = t + 3.0,
            }
        }
        if t >= self.next_bubble {
            self.next_bubble = t + self.vrng.random_range(45.0..90.0);
            if self.home == Home::Home
                && let Some(p) = self.pick_cand()
            {
                let xf = self.vrng.random_range(0.15..0.85f32);
                self.outbox.push((Some(p), Msg::Bubbles(xf)));
                let g = self.geo();
                for k in 0..6 {
                    let x = self.spawn_x() + self.vrng.random_range(-2.0..=2.0);
                    self.bubbles.push(crate::app::Bubble {
                        x,
                        y: (g.top + g.mh) as f32 + k as f32 * 1.6,
                        vy: self.vrng.random_range(3.0..5.0),
                        ch: self.stream_char(),
                        phase: self.vrng.random_range(0.0..std::f32::consts::TAU),
                    });
                }
            }
        }
    }

    // ---- drawing data ----

    pub fn bodies(&self) -> Vec<Body> {
        let mut v: Vec<Body> = self.guests.iter().map(|g| self.guest_body(g)).collect();
        if !self.is_away() {
            v.push(self.host_body());
        }
        v
    }

    pub fn mote_chars(&self) -> [char; 3] {
        self.pet().map_or(['o', 'O', '\u{b0}'], Pet::mote_chars)
    }

    pub fn stream_char(&self) -> char {
        self.pet().map_or('o', Pet::stream_char)
    }

    /// Size factor and row shift for a guest of kind `k` in this pet's scene.
    pub fn guest_fit(&self, k: Kind) -> (f32, f32) {
        self.kind.pet().map_or((1.0, 0.0), |p| p.guest_fit(self, k))
    }

    fn guest_body(&self, g: &Guest) -> Body {
        let cx = self.geo().cx;
        let tt = self.t + g.t0;
        if let Some(p) = g.kind.pet() {
            return p.guest_body(self, g);
        }
        let fit = self.guest_fit(g.kind);
        Body {
            pal: PRESETS[g.color].1,
            cx,
            dx: g.x - cx as f32 + g.fx.dx - g.startle_dir * g.jerk(),
            bang: g.startle > 0.0,
            dy: 1.0 + 0.6 * (tt * 0.35).sin() + g.fx.dy + g.touch.dy() + fit.1,
            scale: self.scale * fit.0,
            puff: 1.0
                + 0.3
                    * sin_pulse(crate::app::STARTLE_T - g.startle, crate::app::STARTLE_T)
                    * (g.startle > 0.0) as u8 as f32,
            curl: 0.0,
            blush: (g.touch.stroke / 0.5).min(1.0),
            flash: 0.0,
            bright: g.fx.bright,
            dark: g.fx.dark,
            look: 0,
            closed: g.touch.stroke > 0.0,
            blink: tt % 5.0 < 0.15,
            yawn: false,
            lean: 0.2 + g.touch.lean(),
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
}

/// Where participant `i` is in the current play move.
fn mv_fx(ctl: &PlayCtl, i: usize, pos: &[f32], amp: f32, want: f32) -> Fx {
    let n = ctl.parts.len();
    let u = ctl.u;
    let mut fx = Fx::default();
    let a = ctl.a.min(n - 2);
    let b = a + 1;
    match ctl.mv {
        Mv::Chase => {
            let ph = (u >= 2.0) as usize;
            let local = u - 2.0 * ph as f32;
            let leader = (ctl.lead % n + ph) % n;
            let d = if ph == 1 { -ctl.dir } else { ctl.dir };
            let sh = |x: f32| ease(x / 0.6) * (1.0 - ease((x - 1.4) / 0.6));
            if i == leader {
                let s = sh(local);
                fx.dx = d * amp * s;
                fx.dy = -s;
            } else {
                let rank = ((i + n - leader) % n) as f32;
                let s = sh(local - 0.35 * rank);
                fx.dx = d * amp * 0.8 * s;
                fx.dy = -0.5 * s;
            }
        }
        Mv::HighFive => {
            if i == a || i == b {
                let other = if i == a { b } else { a };
                let sep = pos[other] - pos[i];
                let shape = ease(u / 1.2) * (1.0 - ease((u - 3.0) / 0.8));
                let mv = (sep.abs() - want).max(0.0) / 2.0;
                fx.dx = sep.signum() * mv * shape;
                fx.dy = -0.5 * shape;
                fx.bright = 0.5 * sin_pulse(u - 1.2, 1.4);
            }
        }
        Mv::InkTag => {
            let env = |s: f32| ease((u - s) / 0.2) * (1.0 - ease((u - s - 0.8) / 0.3));
            if i == b {
                fx.dark = env(0.7);
                fx.dy = 1.5 * fx.dark;
            } else if i == a {
                fx.dark = env(2.7);
                fx.dy = 1.5 * fx.dark;
            }
        }
        Mv::Flash => {
            let turn = 0.7;
            let cycle = turn * n as f32;
            fx.bright = sin_pulse((u - 0.2 - turn * i as f32).rem_euclid(cycle), turn);
            if u < 0.2 {
                fx.bright = 0.0;
            }
        }
    }
    fx
}

/// Row the toy mouse runs along (the floor, just above the status lines).
fn g_floor(a: &App) -> i32 {
    a.h as i32 - 5
}

#[cfg(test)]
mod tests;
