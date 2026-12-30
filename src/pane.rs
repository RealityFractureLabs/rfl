// Windows: a sill to crouch behind and a pane above it. Everybody can look
// through. Rounds, throws and whoever jumps go through too, and the glass
// breaks; from then on it is a half wall.
use crate::math::*;
use crate::sim::*;

/// How far breaking glass is heard.
const CRASH: f32 = 8.0;
/// Where to stand to look in, from the middle of the wall.
const STAND: f32 = 0.95;

impl World {
    /// Breaks whatever glass lies between `a` and `b`.
    pub fn crack(&mut self, a: V2, b: V2) {
        for i in 0..self.top {
            let c = self.cover[i];
            if !c.glass() || !seg_box(a, b, &c, 0.0) { continue }
            let on = v2(b.x.clamp(c.p.x - c.hx, c.p.x + c.hx), b.y.clamp(c.p.y - c.hy, c.p.y + c.hy));
            self.shatter(i, on);
        }
    }
    fn shatter(&mut self, i: usize, at: V2) {
        self.cover[i].hp = 0;
        self.cover[i].flash = 0.12;
        self.emit(EV_SHATTER, at, 1.1, V2::ZERO, 1.0, 0.0);
        self.noise(at, CRASH);
    }
    /// A blast takes the glass round it along.
    pub fn blow_out(&mut self, p: V2, r: f32) {
        for i in 0..self.top {
            let c = self.cover[i];
            let gap = v2(((p.x - c.p.x).abs() - c.hx).max(0.0), ((p.y - c.p.y).abs() - c.hy).max(0.0));
            if c.glass() && gap.len() < r { self.shatter(i, c.p) }
        }
    }
    /// Whatever has moved since the last step and may have gone through glass.
    pub fn step_panes(&mut self, dt: f32) {
        if !self.cover[..self.top].iter().any(|c| c.glass()) { return }
        for i in 0..self.shots.len() { let s = self.shots[i]; if s.live { self.crack(s.p - s.v * dt, s.p) } }
        for i in 0..self.orbs.len() { let o = self.orbs[i]; if o.live { self.crack(o.p - o.v * dt, o.p) } }
        for i in 0..self.discs.len() { let d = self.discs[i]; if d.live { self.crack(d.p - d.v * dt, d.p) } }
        for i in 0..self.bombs.len() { let b = self.bombs[i]; if b.live { self.crack(b.p - b.v * dt, b.p) } }
        for i in 0..self.rockets.len() { let r = self.rockets[i]; if r.live { self.crack(r.p - r.v * dt, r.p) } }
        if self.seeker.state == crate::seek::D_FLY { let p = self.seeker.p; self.crack(p, p) }
        let (p, z) = (self.pl.p, self.pl.z);
        if z > 0.1 { self.crack(p, p) }
        for i in 0..MAX_ENEMIES { let e = self.en[i]; if e.live && e.z > 0.1 { self.crack(e.p, e.p) } }
    }
    /// Where to stand at a window, and the way to look: from the side that
    /// can be reached on foot into a room nobody remembers.
    pub fn at_window(&self, i: usize) -> Option<(V2, V2)> {
        let c = &self.cover[i];
        if !c.live || c.surf != Surf::Window || !c.known { return None }
        let n = if c.hx > c.hy { v2(0.0, 1.0) } else { v2(1.0, 0.0) };
        [n, -n].into_iter().find_map(|n| {
            let (at, into) = (c.p + n * STAND, c.p - n * 1.5);
            let cell = Self::cell(at);
            if !self.open_cell(cell) || !self.known[cell] { return None }
            let r = &self.plan.rooms[self.room_at(into)?];
            if self.memory(Self::cell(self.open_near(r.mid()))) > 0.25 { return None }
            Some((at, -n))
        })
    }
}
