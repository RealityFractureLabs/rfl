// The seeker disc: one of a kind. Held, it measures everybody in sight and
// plans a way past all of them. Let go, it flies that way, comes back to the
// hand and has to charge again.
use crate::kit::SCAN_RANGE;
use crate::math::*;
use crate::perks::*;
use crate::sim::*;
use crate::tune::*;

/// Alone, and with the base's cameras.
pub const MAX_LOCKS: usize = 10;
pub const FILM_LOCKS: usize = 40;
const MAX_PATH: usize = 240;
/// Seconds to measure one target, and to charge after a flight.
pub const LOCK_TIME: f32 = 0.5;
pub const CHARGE_TIME: f32 = 12.0;
const SPEED: f32 = 21.0;
/// A flight that takes longer than this is lost.
const LOST: f32 = 12.0;
const FILM_LOST: f32 = 40.0;

pub const D_READY: u8 = 0;
pub const D_LOCK: u8 = 1;
pub const D_FLY: u8 = 2;
pub const D_BACK: u8 = 3;
pub const D_CHARGE: u8 = 4;

#[derive(Clone, Copy)]
pub struct Seeker {
    pub state: u8,
    /// Time into measuring `next`, by enemy id; 0 is nobody.
    pub t: f32, pub next: u16,
    pub locks: [u16; FILM_LOCKS], pub n: usize,
    /// The planned way, from the player and back to the player.
    pub path: [V2; MAX_PATH], pub path_n: usize, plan_t: f32,
    /// The next plan, a leg at a time: many corners are a lot of work.
    draft: [V2; MAX_PATH], draft_n: usize, leg: usize,
    /// It sees through the cameras.
    pub link: bool,
    pub p: V2, pub v: V2, way: V2, way_t: f32, at: usize, pub hits: i32, age: f32,
    pub trail: [V2; TRAIL], trail_t: f32,
    /// Seconds until it is charged.
    pub cd: f32,
}
pub const SEEKER0: Seeker = Seeker {
    state: D_READY, t: 0.0, next: 0, locks: [0; FILM_LOCKS], n: 0, path: [V2::ZERO; MAX_PATH], path_n: 0, plan_t: 0.0, draft: [V2::ZERO; MAX_PATH], draft_n: 0, leg: 0, link: false,
    p: V2::ZERO, v: V2::ZERO, way: V2::ZERO, way_t: 0.0, at: 0, hits: 0, age: 0.0, trail: [V2::ZERO; TRAIL], trail_t: 0.0, cd: 0.0,
};

impl World {
    pub fn max_locks(&self) -> usize { if self.term.link { FILM_LOCKS } else { (6 + 2 * self.load.n[LONG_BANK] as usize).min(MAX_LOCKS) } }
    pub fn lock_time(&self) -> f32 { LOCK_TIME * 0.75f32.powi(self.load.n[HOT_BANK] as i32) * if self.term.link { 0.3 } else { 1.0 } }
    pub fn charge_time(&self) -> f32 { CHARGE_TIME * 0.8f32.powi(self.load.n[EXTRA_DISC] as i32) }
    pub fn by_id(&self, id: u16) -> Option<usize> { if id == 0 { None } else { self.en.iter().position(|e| e.live && e.id == id) } }

    /// The next one to measure: the nearest to the last, so the way is short.
    pub fn next_lock(&self) -> u16 {
        let s = &self.seeker;
        let from = if s.n > 0 { self.by_id(s.locks[s.n - 1]).map_or(self.pl.p, |i| self.en[i].p) } else { self.pl.p };
        let deep = self.load.has(SPLIT_BANK);
        self.en.iter().filter(|e| {
            if !e.live || !e.foe || e.spawn > 0.0 || e.id == 0 || e.state == T_GIVE { return false }
            // A boss takes several.
            let times = s.locks[..s.n].iter().filter(|&&k| k == e.id).count();
            if times >= if e.kind == BOSS { 3 } else { 1 } { return false }
            let l = (e.p - self.pl.p).len();
            self.term.link || e.shown && l < SIGHT || deep && l < SCAN_RANGE && e.v.len() > 0.4
        }).min_by(|a, b| (a.p - from).len2().total_cmp(&(b.p - from).len2())).map_or(0, |e| e.id)
    }

    /// Follows the same way the disc will fly, corner by corner, one target
    /// each time it is called.
    fn plan_path(&mut self) {
        let mut s = self.seeker;
        if s.leg == 0 { s.draft[0] = self.pl.p; s.draft_n = 1 }
        let goal = if s.leg >= s.n { Some(self.pl.p) } else { self.by_id(s.locks[s.leg]).map(|i| self.en[i].p) };
        if let Some(goal) = goal {
            for _ in 0..14 {
                if s.draft_n == MAX_PATH { break }
                let from = s.draft[s.draft_n - 1];
                if (goal - from).len2() < 0.01 { break }
                s.draft[s.draft_n] = self.route(from, goal, 0.3);
                s.draft_n += 1;
            }
        }
        s.leg += 1;
        if s.leg > s.n { (s.path, s.path_n, s.leg, s.plan_t) = (s.draft, s.draft_n, 0, 0.12) }
        self.seeker = s;
    }

    pub fn step_seeker(&mut self, cmd: &Cmd, dt: f32) {
        match self.seeker.state {
            D_READY => if cmd.seek && self.pl.alive { self.seeker = Seeker { state: D_LOCK, next: self.next_lock(), ..SEEKER0 } },
            D_LOCK => {
                if !self.pl.alive { self.seeker = SEEKER0; return }
                // Whoever died meanwhile is taken off the list.
                let mut n = 0;
                for k in 0..self.seeker.n { let id = self.seeker.locks[k]; if self.by_id(id).is_some() { self.seeker.locks[n] = id; n += 1 } }
                self.seeker.n = n;
                if !cmd.seek {
                    if n == 0 { self.seeker = SEEKER0; self.emit(EV_EMPTY, self.pl.p, 0.4, V2::ZERO, 0.0, 0.0); return }
                    let p = self.pl.p;
                    let s = &mut self.seeker;
                    (s.state, s.p, s.at, s.way_t, s.trail) = (D_FLY, p, 0, 0.0, [p; TRAIL]);
                    self.seeker.link = self.term.link;
                    self.emit(EV_SEEK, p, 0.6, V2::ZERO, 0.0, n as f32);
                    return;
                }
                if n < self.max_locks() {
                    let still = self.by_id(self.seeker.next).is_some_and(|i| self.en[i].shown || self.term.link || self.load.has(SPLIT_BANK));
                    if !still { self.seeker.next = self.next_lock(); self.seeker.t = 0.0 }
                    if self.seeker.next != 0 {
                        self.seeker.t += dt;
                        if self.seeker.t >= self.lock_time() {
                            let id = self.seeker.next;
                            let at = self.by_id(id).map_or(self.pl.p, |i| self.en[i].p);
                            self.seeker.locks[n] = id;
                            self.seeker.n = n + 1;
                            self.seeker.t = 0.0;
                            self.seeker.next = self.next_lock();
                            // A plan under way takes the new one along.
                            self.seeker.plan_t = 0.0;
                            self.emit(EV_LOCK, at, 0.6, V2::ZERO, n as f32, 0.0);
                        }
                    }
                } else { self.seeker.next = 0 }
                self.seeker.plan_t -= dt;
                if self.seeker.plan_t <= 0.0 { self.plan_path() }
            }
            D_FLY | D_BACK => self.fly_seeker(dt),
            _ => {
                self.seeker.cd -= dt * (1.0 + 0.03 * self.pl.flow);
                if self.seeker.cd <= 0.0 { self.seeker = SEEKER0; self.emit(EV_SEEK, self.pl.p, 0.6, V2::ZERO, 3.0, 0.0) }
            }
        }
    }

    fn fly_seeker(&mut self, dt: f32) {
        let mut s = self.seeker;
        s.age += dt;
        let target = if s.state == D_FLY { self.by_id(s.locks[s.at]) } else { None };
        if s.state == D_FLY && target.is_none() {
            s.at += 1;
            s.way_t = 0.0;
            if s.at >= s.n { s.state = D_BACK }
            self.seeker = s;
            return;
        }
        let goal = target.map_or(self.pl.p, |i| self.en[i].p);
        let lost = if s.link { FILM_LOST } else { LOST };
        s.way_t -= dt;
        if s.way_t <= 0.0 || (s.way - s.p).len2() < 0.02 { s.way = self.route(s.p, goal, 0.3); s.way_t = 0.05 }
        let d = s.way - s.p;
        let go = (SPEED * if s.link { 1.3 } else { 1.0 } * (1.0 + 0.35 * self.load.c(SEEKER)) * dt).min(d.len());
        s.v = d.norm() * (go / dt.max(1e-4));
        s.p += d.norm() * go;
        s.trail_t -= dt;
        if s.trail_t <= 0.0 { s.trail_t += 0.014; s.trail.copy_within(0..TRAIL - 1, 1) }
        s.trail[0] = s.p;
        self.seeker = s;
        // A wooden door gives way, a shut steel one lets nothing be seen behind it.
        if let Some(c) = (0..self.top).find(|&c| { let c = &self.cover[c]; c.live && c.surf == Surf::Door && c.h > 0.5 && seg_box(s.p, s.p, c, 0.1) }) { self.hit_solid(c, 999.0) }
        if self.load.has(CRYO) { for e in self.en.iter_mut().filter(|e| e.live && (e.p - s.p).len2() < 6.0) { e.chill = 2.6 } }
        if let Some(i) = target {
            let e = self.en[i];
            if (e.p - s.p).len() > e.r + 0.25 { if s.age > lost { self.seeker.state = D_BACK; self.seeker.age = lost - 4.0 } return }
            let dir = d.norm();
            self.seeker.hits += 1;
            self.seeker.at += 1;
            self.seeker.way_t = 0.0;
            if self.seeker.at >= self.seeker.n { self.seeker.state = D_BACK }
            let heavy = 1.0 + 0.4 * self.load.c(HEAVY);
            let dmg = match e.kind { BOSS => 45.0 * heavy, DEMON | TURRET => 55.0 * heavy, _ => e.hp + 1.0 };
            self.emit(EV_SEEK, e.p, 0.7, dir, 1.0, self.seeker.hits as f32);
            self.en[i].v += dir * (9.0 * heavy * self.tune[KNOCKBACK] / e.mass);
            self.en[i].kb = 0.32;
            self.hitstop = self.hitstop.max(0.04 * self.tune[HITSTOP]);
            self.add_flow(1.0);
            let hits = self.seeker.hits;
            self.hurt(i, dmg, S_DISC, dir, hits.min(5));
            if self.load.has(ARC) { let k = if self.load.con(TESLA) { 2.0 } else { 1.0 }; self.zap(e.p, 9.0 * self.load.c(ARC) * k) }
        } else {
            let home = (self.pl.p - s.p).len() < 0.6;
            if !home && s.age < lost { return }
            let cd = self.charge_time() * if home && self.load.has(MITT) { 0.67 } else { 1.0 };
            self.seeker = Seeker { state: D_CHARGE, cd, ..SEEKER0 };
            if home { self.add_flow(2.0) }
            self.emit(EV_SEEK, s.p, 0.6, V2::ZERO, 2.0, 0.0);
        }
    }
}
