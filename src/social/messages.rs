use super::{
    BARK_T, Fx, GPhase, Guest, Home, In, LEAVE_T, Peer, SCARE_T, SEND_GAP, SPLASH_T, g_floor,
};
use crate::app::{App, Behavior, Flyer, Kind, State};
use crate::link::Msg;
use rand::Rng;

impl App {
    /// The squid's ink or a cat's toy mouse, flung at a guest in the scene and a neighbor.
    pub(crate) fn send_thrown(&mut self, mouse: bool, y: f32) {
        // A guest of another kind in this scene is the local target.
        let kind = self.kind;
        let tgt = self
            .guests
            .iter()
            .find(|g| g.kind != kind)
            .map(|g| (g.pid, g.x));
        let cand = self.pick_cand();
        if self.t - self.last_ink_send >= SEND_GAP && (cand.is_some() || tgt.is_some()) {
            self.last_ink_send = self.t;
            let mx = self.mouth_x();
            let side = match tgt {
                Some((_, gx)) => {
                    if gx >= mx {
                        1.0
                    } else {
                        -1.0
                    }
                }
                None => self.rand_side(),
            };
            self.flyers.push(Flyer {
                x: mx,
                y: if mouse { g_floor(self) as f32 } else { y },
                vx: side * 45.0,
                ink: !mouse,
                mouse,
                hit_x: None,
                target: tgt.map(|t| t.0),
            });
            let m = if mouse { Msg::Mouse } else { Msg::Ink };
            if let Some(p) = cand {
                self.outbox.push((Some(p), m));
            }
        }
    }

    /// A bark: guests of other kinds in this scene react at once, neighbors get `Msg::Bark`.
    pub(crate) fn send_bark(&mut self) {
        let kind = self.kind;
        let any_guest = self.guests.iter().any(|g| g.kind != kind);
        let cand = self.pick_cand();
        if self.t - self.last_ink_send >= SEND_GAP && (cand.is_some() || any_guest) {
            self.last_ink_send = self.t;
            for g in self.guests.iter_mut().filter(|g| g.kind != kind) {
                g.bark = BARK_T;
            }
            if let Some(p) = cand {
                self.outbox.push((Some(p), Msg::Bark));
            }
        }
    }

    /// A mud splash: guests of other kinds in this scene react at once (a squid guest gets
    /// a brown cloud it puffs away), neighbors get `Msg::Splash`.
    pub(crate) fn send_splash(&mut self) {
        let kind = self.kind;
        let any_guest = self.guests.iter().any(|g| g.kind != kind);
        let cand = self.pick_cand();
        if self.t - self.last_ink_send >= SEND_GAP && (cand.is_some() || any_guest) {
            self.last_ink_send = self.t;
            let ids: Vec<u32> = self
                .guests
                .iter()
                .filter(|g| g.kind != kind)
                .map(|g| g.pid)
                .collect();
            for pid in ids {
                self.splash_at(pid);
            }
            if let Some(p) = cand {
                self.outbox.push((Some(p), Msg::Splash));
            }
        }
    }

    /// A brown mud cloud at column `x` that drifts off (not on the squid rng stream).
    pub(crate) fn mud_cloud(&mut self, x: f32, y: f32) {
        let n0 = self.ink.len();
        // a big, slow brown cloud that hangs around for a few seconds
        self.spawn_ink_v(x, y, 26, 0.0, 14.0);
        self.spawn_ink_v(x, y + 4.0, 18, 0.0, 18.0);
        for i in &mut self.ink[n0..] {
            i.mud = true;
            i.life += 1.2;
        }
    }

    /// The squid's reaction to a splash: a brown cloud that it puffs away with a jet.
    fn squid_splash(&mut self) {
        let g = self.geo();
        let y = (g.top + g.mh) as f32;
        self.mud_cloud(self.mouth_x(), y);
        self.jolt = 0.4;
        self.note("Blub?! *puff*", 2.0);
    }

    /// A splash lands on `pid` (the host or a guest in this scene).
    pub(crate) fn splash_at(&mut self, pid: u32) {
        if pid == self.pid {
            match self.pet() {
                Some(p) => p.on_splash(self),
                None => self.squid_splash(),
            }
        } else if let Some(i) = self.guests.iter().position(|g| g.pid == pid) {
            let g = &mut self.guests[i];
            g.splash = SPLASH_T;
            if g.kind.pet().is_none() {
                let g = self.geo();
                let x = self.guests[i].x;
                self.mud_cloud(x, (g.top + g.mh) as f32);
            }
        }
    }

    // ---- incoming messages ----

    pub fn on_msg(&mut self, from: u32, m: Msg) {
        if !self.social || from == self.pid {
            return;
        }
        let t = self.t;
        match m {
            Msg::Hello { away, accept } => {
                self.peers.insert(
                    from,
                    Peer {
                        seen: t,
                        away,
                        accept,
                    },
                );
                return;
            }
            Msg::Bye => {
                self.peers.remove(&from);
                self.drop_peer(from);
                return;
            }
            _ => {
                self.peers.entry(from).or_insert(Peer {
                    seen: t,
                    away: false,
                    accept: true,
                });
                if let Some(p) = self.peers.get_mut(&from) {
                    p.seen = t;
                }
            }
        }
        match m {
            Msg::Req => self.on_req(from),
            Msg::Ack => {
                if let Home::Pending { to, .. } = self.home
                    && to == from
                {
                    let side = self.rand_side();
                    self.home = Home::Leaving { to, u: 0.0, side };
                }
            }
            Msg::Nak => {
                if let Home::Pending { to, .. } = self.home
                    && to == from
                {
                    self.home = Home::Home;
                }
            }
            Msg::Arrive(c) => self.on_arrive(from, c as usize, Kind::Squid),
            Msg::ArriveCat(c) => self.on_arrive(from, c as usize, Kind::Cat),
            Msg::ArriveDog(c) => self.on_arrive(from, c as usize, Kind::Dog),
            Msg::ArriveCapybara(c) => self.on_arrive(from, c as usize, Kind::Capybara),
            Msg::Color(c) => {
                if let Some(g) = self.guests.iter_mut().find(|g| g.pid == from) {
                    let n = g.kind.breed_names().len();
                    g.color = (c as usize).min(n - 1);
                }
            }
            Msg::Recall => {
                if let Some(i) = self.guests.iter().position(|g| g.pid == from) {
                    self.leave_guest(i);
                }
            }
            Msg::Home => {
                if let Home::Away { host, .. } = self.home
                    && host == from
                {
                    let side = self.rand_side();
                    self.home = Home::Returning {
                        u: 0.0,
                        dur: LEAVE_T,
                        side,
                    };
                }
            }
            Msg::Fish => self.queue_in(In::Fish, 0.6),
            Msg::Ink => self.queue_in(In::Ink, 0.6),
            Msg::Mouse => self.queue_in(In::Mouse, 0.6),
            Msg::Bark => self.queue_in(In::Bark, 0.6),
            Msg::Splash => self.queue_in(In::Splash, 0.6),
            Msg::Bubbles(x) => self.queue_in(In::Bubbles(x), 0.8),
            Msg::Hello { .. } | Msg::Bye => {}
        }
    }

    fn queue_in(&mut self, i: In, delay: f32) {
        if self.home == Home::Home {
            self.inbox.push((delay, i));
        }
    }

    /// A neighbor is gone (quit or lost): bring guests / visitors home.
    pub(crate) fn drop_peer(&mut self, pid: u32) {
        self.guests.retain(|g| g.pid != pid);
        self.reserved.retain(|r| r.0 != pid);
        match self.home {
            Home::Away { host, .. } if host == pid => {
                let side = self.rand_side();
                self.home = Home::Returning {
                    u: 0.0,
                    dur: 0.5,
                    side,
                };
            }
            Home::Pending { to, .. } if to == pid => self.home = Home::Home,
            _ => {}
        }
    }

    fn can_host(&self) -> bool {
        self.w >= 40 && self.h >= 12
    }

    fn on_req(&mut self, from: u32) {
        let ack = match self.home {
            Home::Home => self.can_host(),
            Home::Pending { to, .. } if to == from => {
                // Both set off at once: the lower pid keeps its trip, the other hosts.
                if self.pid < from {
                    false
                } else {
                    self.home = Home::Home;
                    self.can_host()
                }
            }
            _ => false,
        };
        if ack {
            self.reserved.push((from, self.t + 4.0));
            self.outbox.push((Some(from), Msg::Ack));
        } else {
            self.outbox.push((Some(from), Msg::Nak));
        }
    }

    fn on_arrive(&mut self, from: u32, color: usize, kind: Kind) {
        if self.home != Home::Home || !self.can_host() {
            self.outbox.push((Some(from), Msg::Home));
            return;
        }
        self.reserved.retain(|r| r.0 != from);
        self.guests.retain(|g| g.pid != from);
        let names = kind.breed_names();
        let color = color.min(names.len() - 1);
        let left = self.guests.iter().filter(|g| g.side < 0.0).count();
        let right = self.guests.len() - left;
        let side = if left <= right { -1.0 } else { 1.0 };
        let x = self.off_x(side);
        let t0 = self.vrng.random_range(0.0..20.0);
        self.guests.push(Guest {
            pid: from,
            kind,
            color,
            phase: GPhase::Entering,
            side,
            u: 0.0,
            age: 0.0,
            x,
            from_x: x,
            to_x: x,
            t0,
            tag: 3.0,
            fx: Fx::default(),
            touch: Default::default(),
            startle: 0.0,
            startle_dir: 0.0,
            splat: None,
            bark: 0.0,
            splash: 0.0,
        });
        let name = names[color];
        self.note(&format!("A {name} friend is here!"), 3.0);
    }

    // ---- per-frame ----

    pub(crate) fn go_away(&mut self) {
        self.feed.on = false;
        self.pet.on = false;
        self.play.on = false;
        self.fish.clear();
        self.hearts.clear();
        self.ink.clear();
        self.flyers.clear();
        self.inbox.clear();
        self.msg = None;
        self.note = None;
        self.jolt = 0.0;
    }
}

impl App {
    pub(crate) fn inbox_update(&mut self, dt: f32) {
        if self.inbox.is_empty() {
            return;
        }
        let ready = self.home == Home::Home;
        let mut due = vec![];
        for (d, _) in &mut self.inbox {
            *d -= dt;
        }
        let mut i = 0;
        while i < self.inbox.len() {
            if self.inbox[i].0 <= 0.0 {
                due.push(self.inbox.remove(i).1);
            } else {
                i += 1;
            }
        }
        if !ready {
            return;
        }
        for item in due {
            self.receive(item);
        }
    }

    fn receive(&mut self, item: In) {
        let g = self.geo();
        let w = self.w as f32;
        let y = (g.top + g.mh + g.hh / 2) as f32;
        match item {
            In::Fish => {
                let side = self.rand_side();
                let x = if side < 0.0 { -3.0 } else { w + 3.0 };
                self.add_fish((x, y * 0.6));
                self.msg = Some("Yum!");
                self.state = State::Idle;
            }
            In::Ink => {
                let side = self.rand_side();
                let x = if side < 0.0 { -2.0 } else { w + 2.0 };
                let hit = self.mouth_x() - side * g.maxw * 1.4;
                self.flyers.push(Flyer {
                    x,
                    y,
                    vx: -side * 40.0,
                    ink: true,
                    mouse: false,
                    hit_x: Some(hit),
                    target: None,
                });
            }
            In::Bark => match self.pet() {
                Some(p) => p.on_bark(self),
                None => self.scare = SCARE_T,
            },
            In::Splash => match self.pet() {
                Some(p) => p.on_splash(self),
                None => self.squid_splash(),
            },
            In::Mouse => {
                let side = self.rand_side();
                let x = if side < 0.0 { -2.0 } else { w + 2.0 };
                let hit = self.mouth_x() - side * g.maxw * 1.4;
                self.flyers.push(Flyer {
                    x,
                    y: g_floor(self) as f32,
                    vx: -side * 45.0,
                    ink: false,
                    mouse: true,
                    hit_x: Some(hit),
                    target: None,
                });
            }
            In::Bubbles(xf) => {
                for k in 0..6 {
                    let x = w * xf.clamp(0.05, 0.95) + self.vrng.random_range(-4.0..=4.0);
                    self.bubbles.push(crate::app::Bubble {
                        x,
                        y: self.h as f32 - 3.0 + k as f32 * 1.6,
                        vy: self.vrng.random_range(2.5..5.0),
                        ch: self.mote_chars()[self.vrng.random_range(0..3)],
                        phase: self.vrng.random_range(0.0..std::f32::consts::TAU),
                    });
                }
                if self.state == State::Idle && !self.any_react() {
                    let b = if w * xf < self.mouth_x() {
                        Behavior::LookLeft
                    } else {
                        Behavior::LookRight
                    };
                    self.state = State::IdleBehavior(b);
                    self.st = 0.0;
                }
            }
        }
    }
}
