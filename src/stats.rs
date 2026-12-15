//! Session counters shown in the footer and on the info card; memory only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub age: f32,
    pub fed: u32,
    pub petted: u32,
    pub booped: u32,
    pub ruffled: f32,
    pub dragged: f32,
    pub drag_left: f32,
}

impl Stats {
    pub fn update(&mut self, dt: f32, ruffling: bool) {
        self.age += dt;
        if ruffling {
            self.ruffled += dt;
        }
        if self.drag_left > 0.0 {
            self.dragged += dt;
            self.drag_left = (self.drag_left - dt).max(0.0);
        }
    }
}

pub fn long(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    let (d, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}h {m:02}m {s:02}s")
    } else if h > 0 {
        format!("{h}h {m:02}m {s:02}s")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

pub fn secs(secs: f32) -> String {
    long(secs.max(0.0).round())
}

pub fn short(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    let (d, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m {s:02}s")
    }
}

#[cfg(test)]
mod tests;
