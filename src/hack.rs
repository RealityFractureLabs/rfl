// The base's computer. A marker runs along a bar for each of three locks: press
// while it is inside the green to get through. The first gives the cameras,
// the second all doors, the third lets the seeker disc see what they see.
use crate::level::*;
use crate::math::*;
use crate::sim::*;

pub const LOCKS: usize = 3;
/// Presses for each lock.
pub const HITS: u8 = 2;
/// Seconds the cameras stay on, and the computer stays shut after an alarm.
pub const CAM_TIME: f32 = 60.0;
const SHUT_TIME: f32 = 8.0;
const MISSES: u8 = 3;
const REACH: f32 = 1.3;
/// The doors open outward from the computer, this many metres a second.
const DOOR_WAVE: f32 = 16.0;
const RUN: [f32; LOCKS] = [0.62, 0.78, 0.94];
const ZONE: [f32; LOCKS] = [0.26, 0.21, 0.17];

/// What `EV_DOOR` tells about the computer, in `a`.
pub const HK_ON: f32 = 10.0;
pub const HK_HIT: f32 = 11.0;
pub const HK_MISS: f32 = 12.0;
pub const HK_ALARM: f32 = 13.0;
pub const HK_DARK: f32 = 14.0;
/// Plus the lock that gave way.
pub const HK_DONE: f32 = 20.0;

#[derive(Clone, Copy)]
pub struct Term {
    pub live: bool,
    /// It only opens the gate of the compound.
    pub gate: bool,
    /// The screen on the wall, the way it faces, and where to stand.
    pub p: V2, pub d: V2, pub at: V2,
    /// Somebody is at it.
    pub on: bool,
    /// The marker from 0 to 1, its direction, and the middle of the green.
    pub x: f32, pub run: f32, pub zone: f32,
    pub hits: u8, pub miss: u8,
    /// Seconds: shut after an alarm, cameras left, since the last press.
    pub shut: f32, pub cams: f32, pub since: f32, pub good: bool,
    /// The disc sees through the cameras.
    pub link: bool,
    /// Seconds since all doors were opened, below 0 while they are not.
    pub open: f32,
    /// The wires come first, once for each computer: `wires`.
    pub wires: crate::wires::Tangle, pub opened: bool,
}
pub const TERM0: Term = Term {
    live: false, gate: false, p: V2::ZERO, d: V2::ZERO, at: V2::ZERO, on: false, x: 0.0, run: 1.0, zone: 0.5, hits: 0, miss: 0,
    shut: 0.0, cams: 0.0, since: 9.0, good: false, link: false, open: -1.0, wires: crate::wires::TANGLE0, opened: false,
};
impl Term {
    pub fn done(&self, lock: usize) -> bool { match lock { 0 => self.cams > 0.0, 1 => self.open >= 0.0, _ => self.link } }
    /// The lock being worked on.
    pub fn lock(&self) -> Option<usize> { if self.gate { return if self.open < 0.0 { Some(1) } else { None } } (0..LOCKS).find(|&k| !self.done(k)) }
    pub fn half(&self) -> f32 { self.lock().map_or(0.0, |k| ZONE[k] * 0.5) }
}

impl World {
    /// Puts the computer against a wall of a room that can be reached without
    /// the key card, an office or a laboratory if there is one.
    pub fn place_term(&mut self) {
        self.term = TERM0;
        if !self.portal.live { return }
        let on = self.without_card();
        let mut best = (0.0f32, TERM0);
        for i in 2..self.plan.n {
            let r = self.plan.rooms[i];
            if r.kind == CORRIDOR || (r.mid() - self.pl.p).len() < 8.0 { continue }
            let room = match r.kind { OFFICE | LABORATORY => 3.0, _ => 1.0 } + self.rng.f() - if self.locked && self.place[Self::cell(self.card_p)] == r.kind && (self.card_p - r.mid()).len() < 6.0 { 2.5 } else { 0.0 } + 4.0;
            if room <= best.0 { continue }
            let Some((look, at, p, d)) = self.wall_spot(&r, &on) else { continue };
            let spot = Term { live: true, p, d, at, ..TERM0 };
            if look == 3 || !best.1.live { best = (if look == 3 { room } else { 0.0 }, spot) }
        }
        self.term = best.1;
    }

    /// Somewhere in a room to hang a thing on the wall: how well it can be seen
    /// there, where to stand, the place on the wall, and the way it faces.
    pub fn wall_spot(&mut self, r: &Room, on: &[bool; CELLS]) -> Option<(i32, V2, V2, V2)> {
        // Best where the front looks at whoever plays: on the far wall.
        let (mut n, mut spot, mut look) = (0, None, 0);
        for y in r.y0..=r.y1 { for x in r.x0..=r.x1 {
            let at = v2(x as f32, y as f32);
            let c = Self::cell(at);
            if self.wall[c] || !on[c] || !self.open_cell(c) || !self.walkable(at, at, 0.4) { continue }
            for (d, good) in [(v2(0.0, -1.0), 3), (v2(1.0, 0.0), 2), (v2(-1.0, 0.0), 2), (v2(0.0, 1.0), 1)] {
                if good < look { continue }
                // The whole of it hangs on one wall, clear of doors.
                let side = v2(d.y, d.x) * 0.45;
                let hit = |q: V2| self.cover[..self.top].iter().find(|c| c.live && c.h >= HIGH - 0.05 && seg_box(q, q + d * 1.1, c, 0.0));
                let (Some(a), Some(b)) = (hit(at + side), hit(at - side)) else { continue };
                if a.door() || b.door() { continue }
                if good > look { look = good; n = 0 }
                n += 1;
                if self.rng.below(n) != 0 { continue }
                let face = if d.x != 0.0 { v2(a.p.x - d.x * a.hx, at.y) } else { v2(at.x, a.p.y - d.y * a.hy) };
                spot = Some((look, at, face, d * -1.0));
            }
        } }
        spot
    }

    /// The player stands at the computer and there is something left to get.
    pub fn at_term(&self) -> bool {
        let t = &self.term;
        t.live && self.pl.alive && t.shut <= 0.0 && t.lock().is_some() && (self.pl.p - t.at).len() < REACH
    }
    /// Seen by a camera, whoever else sees them.
    pub fn filmed(&self) -> bool { self.term.cams > 0.0 }

    pub fn step_term(&mut self, dt: f32) {
        let mut t = self.term;
        if !t.live { return }
        t.since += dt;
        t.shut = (t.shut - dt).max(0.0);
        if t.open >= 0.0 { t.open += dt }
        if t.cams > 0.0 {
            t.cams -= dt;
            if t.cams <= 0.0 { (t.cams, t.link) = (0.0, false); self.emit(EV_DOOR, t.p, 1.0, V2::ZERO, HK_DARK, 0.0) }
        }
        self.term = t;
        if !self.at_term() { self.term.on = false; self.term.wires.held = None; return }
        if !t.wires.done { return }
        if let (true, Some(k)) = (t.on, t.lock()) {
            let t = &mut self.term;
            t.x += t.run * RUN[k] * dt;
            if t.x > 1.0 { t.x = 2.0 - t.x; t.run = -1.0 }
            if t.x < 0.0 { t.x = -t.x; t.run = 1.0 }
        }
    }

    /// A press at the computer.
    pub fn press_term(&mut self) {
        let Some(k) = self.term.lock() else { return };
        let (at, me) = (self.term.p, self.pl.p);
        if !self.term.on {
            self.term = Term { on: true, x: 0.0, run: 1.0, hits: 0, miss: 0, since: 9.0, ..self.term };
            self.move_zone();
            if !self.term.opened { self.term.opened = true; self.tangle_wires() }
            // A hacker has seen worse, the others get no second chance.
            if self.term.gate { if self.craft() == crate::team::HACKER { self.term.wires.done = true } else { self.term.miss = 2 } if !self.site.cut[2] && !self.site.knows { self.note(9, 0) } }
            self.emit(EV_DOOR, at, 1.0, V2::ZERO, HK_ON, 0.0);
            return;
        }
        // The keys and the pointer untangle the wires: `pick_pin`.
        if !self.term.wires.done { return }
        self.term.good = (self.term.x - self.term.zone).abs() <= self.term.half();
        self.term.since = 0.0;
        if !self.term.good {
            self.term.hits = 0;
            self.term.miss += 1;
            self.move_zone();
            if self.term.miss < MISSES { self.emit(EV_DOOR, at, 1.0, V2::ZERO, HK_MISS, 0.0); self.noise(me, 7.0); return }
            // Everybody hears where it comes from.
            (self.term.on, self.term.shut, self.term.miss) = (false, SHUT_TIME, 0);
            self.emit(EV_DOOR, at, 1.0, V2::ZERO, HK_ALARM, 0.0);
            self.raise(me, false);
            return;
        }
        self.term.hits += 1;
        self.move_zone();
        if self.term.hits < HITS { self.emit(EV_DOOR, at, 1.0, V2::ZERO, HK_HIT, k as f32); return }
        self.term.hits = 0;
        self.unlock(k);
    }
    /// One lock of the computer gives way.
    pub fn unlock(&mut self, k: usize) {
        let at = self.term.p;
        match k {
            0 => self.term.cams = CAM_TIME,
            1 if self.term.gate => self.gate_opens(),
            1 => { self.term.open = 0.0; self.unlock_hall() }
            _ => {
                self.term.link = true;
                self.term.cams = CAM_TIME;
                // Whatever it still had to charge, the computer gives it.
                if self.seeker.state == crate::seek::D_CHARGE { self.seeker = crate::seek::SEEKER0 }
            }
        }
        if self.term.lock().is_none() { self.term.on = false }
        self.emit(EV_DOOR, at, 1.0, V2::ZERO, HK_DONE + k as f32, 0.0);
    }

    /// The green jumps somewhere else.
    fn move_zone(&mut self) {
        let old = self.term.zone;
        for _ in 0..12 {
            self.term.zone = self.rng.range(0.16, 0.84);
            if (self.term.zone - old).abs() > 0.2 { break }
        }
    }

    /// A door the computer has opened.
    pub fn held_open(&self, p: V2) -> bool { self.term.open >= 0.0 && (p - self.term.p).len() < self.term.open * DOOR_WAVE }
}
