// What a laser and a rocket leave behind: scorch marks, wood that smolders and
// smokes, and now and then a fire, which eats what it stands at and spreads.
use crate::knobs::*;
use crate::level::*;
use crate::math::*;
use crate::sim::*;
use crate::tactics::*;

pub const MAX_MARKS: usize = 40;
/// Not on anything that can go away: the outer wall.
const RIM: u16 = u16::MAX;
/// A burnt patch: on what (moving with it), which way it faces, how high, how
/// long ago and how large.
#[derive(Clone, Copy)]
pub struct Mark { on: u16, d: V2, pub n: V2, pub z: f32, pub t: f32, pub r: f32 }
const MARK0: Mark = Mark { on: 0, d: V2::ZERO, n: V2::ZERO, z: 0.0, t: 0.0, r: 0.0 };
/// What a beam has met.
#[derive(Clone, Copy)]
struct Met { on: u16, p: V2, n: V2, tinder: f32, top: f32 }

pub const MAX_EMBERS: usize = 16;
/// Out of a hundred hits with a laser this many start something, on wood.
const SMOLDER: f32 = 0.16;
/// A place that smolders turns into a fire this often a second when it is new,
/// and up to four times as often the more it has been shot at.
const CATCH: f32 = 0.014;
/// How often a second a fire jumps to something next to it, on wood.
const SPREAD: f32 = 0.13;
const TICK: f32 = 0.5;
/// The wind outdoors, in metres a second. Indoors a third of it is left.
const WIND: (f32, f32) = (0.35, 2.3);
const DRAUGHT: f32 = 0.33;
/// Smoke darker than this chokes, and for how long one can hold out in the
/// blackest of it.
pub const CHOKES: f32 = 0.3;
pub const BREATH: f32 = 3.0;

/// A place that smolders.
#[derive(Clone, Copy)]
pub struct Ember { pub t: f32, on: u16, d: V2, n: V2, hot: f32, cloud: f32, tinder: f32 }
pub const EMBER0: Ember = Ember { t: 0.0, on: 0, d: V2::ZERO, n: V2::ZERO, hot: 0.0, cloud: 0.0, tinder: 0.0 };
#[derive(Clone, Copy)]
pub struct Blaze { pub embers: [Ember; MAX_EMBERS], tick: f32, pub marks: [Mark; MAX_MARKS], next: usize,
    /// The wind now, where it is turning to, and until it turns again.
    pub wind: V2, pub turn: V2, turn_t: f32,
    /// Seconds of smoke in the player's lungs, the others' and the enemies'.
    pub air: f32, chest: [f32; crate::mate::SLOTS], lungs: [f32; MAX_ENEMIES], cough: f32 }
pub const BLAZE0: Blaze = Blaze { embers: [EMBER0; MAX_EMBERS], tick: 0.0, marks: [MARK0; MAX_MARKS], next: 0, wind: V2::ZERO, turn: V2::ZERO, turn_t: 0.0, air: 0.0, chest: [0.0; crate::mate::SLOTS], lungs: [0.0; MAX_ENEMIES], cough: 0.0 };

/// How well it burns, 0 to 1.
pub fn tinder(s: Surf) -> f32 {
    match s {
        Surf::Crate | Surf::Bed | Surf::Shelf | Surf::Tree => 1.0,
        Surf::Wood | Surf::Desk | Surf::Door => 0.9,
        Surf::Gear | Surf::Bumper | Surf::Truck => 0.45,
        Surf::Brick | Surf::Block => 0.35,
        Surf::Wall | Surf::Tall => 0.25,
        _ => 0.0,
    }
}

#[cfg(lab)]
impl Blaze { pub fn hold_wind(&mut self, w: V2) { (self.wind, self.turn, self.turn_t) = (w, w, 600.0) } }
impl World {
    /// Where something is that sits on a piece of cover, while that stands.
    fn on_cover(&self, on: u16, d: V2) -> Option<V2> {
        if on == RIM { return Some(d) }
        self.cover.get(on as usize).filter(|c| c.live).map(|c| c.p + d)
    }
    pub fn mark_at(&self, m: &Mark) -> Option<V2> { if m.r > 0.0 { self.on_cover(m.on, m.d) } else { None } }
    fn met(&self, p: V2, dir: V2) -> Option<Met> {
        let q = p + dir * 0.12;
        let k = self.each(q.y - 0.3, q.y + 0.3, |_, c| c.live && c.h > 0.5 && (q.x - c.p.x).abs() < c.hx + 0.2 && (q.y - c.p.y).abs() < c.hy + 0.2);
        let Some(k) = k else {
            // The outer wall.
            let n = if self.hw - q.x.abs() < 0.4 { v2(-q.x.signum(), 0.0) } else if self.hh - q.y.abs() < 0.4 { v2(0.0, -q.y.signum()) } else { return None };
            let q = if n.x != 0.0 { v2(self.hw * p.x.signum(), p.y) } else { v2(p.x, self.hh * p.y.signum()) };
            return Some(Met { on: RIM, p: q, n, tinder: 0.25, top: HIGH });
        };
        let c = &self.cover[k];
        let d = p - c.p;
        if c.round || c.surf == Surf::Tree { let n = d.norm(); return Some(Met { on: k as u16, p: c.p + n * c.hx, n, tinder: tinder(c.surf), top: c.h }) }
        let (gx, gy) = (d.x.abs() - c.hx, d.y.abs() - c.hy);
        let (n, at) = if gx > gy { let s = d.x.signum(); (v2(s, 0.0), v2(c.p.x + s * c.hx, p.y.clamp(c.p.y - c.hy, c.p.y + c.hy))) } else { let s = d.y.signum(); (v2(0.0, s), v2(p.x.clamp(c.p.x - c.hx, c.p.x + c.hx), c.p.y + s * c.hy)) };
        Some(Met { on: k as u16, p: at, n, tinder: tinder(c.surf), top: c.h })
    }
    /// The end of a beam, or of something as hot.
    pub fn scorch(&mut self, end: V2, dir: V2, z: f32, k: f32) {
        let Some(m) = self.met(end, dir) else { return };
        let d = if m.on == RIM { m.p } else { m.p - self.cover[m.on as usize].p };
        let z = z.min(m.top - 0.1).max(0.15);
        // Marks in one place grow into each other.
        let b = &mut self.blaze;
        if let Some(o) = b.marks.iter_mut().find(|o| o.r > 0.0 && o.on == m.on && o.n == m.n && (o.d - d).len2() < 0.03 && (o.z - z).abs() < 0.2) {
            (o.t, o.r) = (0.0, (o.r + 0.025).min(0.34));
        } else {
            b.marks[b.next] = Mark { on: m.on, d, n: m.n, z, t: 0.0, r: 0.13 + 0.05 * k };
            b.next = (b.next + 1) % MAX_MARKS;
        }
        if !self.portal.live { return }
        if let Some(e) = self.blaze.embers.iter_mut().find(|e| e.t > 0.0 && e.on == m.on && (e.d - d).len() < 0.9) {
            // Again at the same place: it only gets worse.
            e.hot = (e.hot + 0.1 * k).min(1.0);
            e.t = e.t.max(7.0);
            return;
        }
        if self.rng.f() < SMOLDER * crate::knobs::k(CATCHES) * m.tinder * k { self.kindle(m.on, d, m.n, m.tinder, 0.0) }
    }
    fn kindle(&mut self, on: u16, d: V2, n: V2, tinder: f32, hot: f32) {
        let t = self.rng.range(9.0, 15.0);
        if let Some(e) = self.blaze.embers.iter_mut().min_by(|a, b| a.t.total_cmp(&b.t)) { *e = Ember { t, on, d, n, hot, cloud: 0.8, tinder } }
    }
    /// A rocket: fire on whatever burns, and a good deal of smoke.
    pub fn blast_burns(&mut self, p: V2, r: f32) {
        self.haze(p, 2.3, 7.0, 0.25);
        let mut most = 3;
        for k in 0..self.top {
            let c = self.cover[k];
            if !c.live || c.h < 0.5 || most == 0 { continue }
            let q = v2(p.x.clamp(c.p.x - c.hx, c.p.x + c.hx), p.y.clamp(c.p.y - c.hy, c.p.y + c.hy));
            let burns = tinder(c.surf);
            if burns <= 0.0 || (q - p).len() > r || self.rng.f() > (0.25 + burns * 0.5) * crate::knobs::k(CATCHES) { continue }
            most -= 1;
            let n = (p - q).norm();
            if self.rng.f() < burns * 0.6 * crate::knobs::k(CATCHES) { let t = self.rng.range(7.0, 12.0); self.ignite(q + n * 0.6, t) } else { self.kindle(k as u16, q - c.p, n, burns, 0.5) }
        }
    }
    /// Smoke nobody has thrown: smaller, thinner at first.
    pub fn haze(&mut self, p: V2, size: f32, life: f32, soot: f32) {
        let size = size * k(FIRE_SMOKE);
        if size <= 0.0 { return }
        // Never in place of what somebody has thrown.
        if let Some(c) = self.tactics.clouds.iter_mut().filter(|c| !c.live || c.haze).max_by(|a, b| { let k = |c: &Cloud| if c.live { c.t / c.long } else { 9.0 }; k(a).total_cmp(&k(b)) }) {
            *c = Cloud { live: true, p, t: 0.0, gas: false, haze: true, size, long: life, soot };
        }
    }
    fn near_fire(&self, p: V2, r: f32) -> bool { self.fires.iter().any(|f| f.t > 0.0 && (f.p - p).len() < r) }

    pub fn step_blaze(&mut self, dt: f32) {
        for m in self.blaze.marks.iter_mut() { m.t += dt }
        if !self.portal.live { return }
        self.step_wind(dt);
        self.breathe(dt);
        for i in 0..MAX_EMBERS {
            let mut e = self.blaze.embers[i];
            if e.t <= 0.0 { continue }
            let Some(p) = self.on_cover(e.on, e.d) else { self.blaze.embers[i].t = 0.0; continue };
            e.t -= dt;
            e.cloud -= dt;
            e.hot = (e.hot - 0.02 * dt).max(0.0);
            if e.cloud <= 0.0 {
                // A thread of smoke, or enough of it to be in the way.
                e.cloud = if e.hot > 0.3 { 2.6 } else { 0.7 };
                self.emit(EV_LOB, p + e.n * 0.15, 0.7, V2::ZERO, 1.0, 3.0);
                if e.hot > 0.3 { self.haze(p + e.n * 0.9, 1.1 + 1.5 * e.hot, 6.5, 0.1) }
            }
            if self.rng.f() < CATCH * k(CATCHES) * e.tinder * (1.0 + 3.0 * e.hot) * dt {
                e.t = 0.0;
                let t = self.rng.range(8.0, 14.0);
                self.ignite(p + e.n * 0.6, t);
            }
            self.blaze.embers[i] = e;
        }
        // People and dogs keep out of the flames.
        for f in 0..crate::light::MAX_FIRES {
            let f = self.fires[f];
            if f.t <= 0.0 { continue }
            for e in self.en.iter_mut().filter(|e| e.live && e.spawn <= 0.0 && e.z < 0.6 && !matches!(e.kind, IMP | DEMON | TURRET | BOSS)) {
                let d = e.p - f.p;
                if d.len2() < 2.4 { let v = e.v; let out = d.norm(); e.v += (out + out.perp() * if out.perp().dot(v) > 0.0 { 0.8 } else { -0.8 }) * (13.0 * dt) }
            }
            for k in 0..crate::mate::SLOTS {
                let d = self.mates[k].p - f.p;
                if self.mates[k].live && self.mates[k].down <= 0.0 && d.len2() < 1.7 { self.mates[k].p += (d.norm() + d.norm().perp() * 0.6) * (3.2 * dt); let mut p = self.mates[k].p; self.push_out(&mut p, 0.32, 0.0); self.mates[k].p = p }
            }
        }
        self.blaze.tick -= dt;
        if self.blaze.tick > 0.0 { return }
        self.blaze.tick = TICK;
        for i in 0..crate::light::MAX_FIRES {
            let f = self.fires[i];
            if f.t <= 0.0 { continue }
            // The more burns in one place and the longer, the more smoke and the
            // blacker. A big fire makes few large clouds, not many small ones.
            let heat = self.fires.iter().filter(|o| o.t > 0.0 && (o.p - f.p).len() < 3.2).count() as f32;
            if self.rng.f() < 0.42 / (0.6 + 0.4 * heat) {
                let o = self.rng.dir() * 0.4;
                let soot = (0.1 + 0.13 * heat + 0.022 * f.age).min(1.0);
                self.haze(f.p + self.wind_at(f.p) * 0.8 + o, (1.3 + 0.3 * heat).min(3.4), 5.5 + (0.9 * heat).min(5.0), soot);
            }
            let mut near = [(0usize, V2::ZERO); 6];
            let mut n = 0;
            for k in 0..self.top {
                let c = &self.cover[k];
                if !c.live || (c.p.x - f.p.x).abs() > c.hx + 2.0 || (c.p.y - f.p.y).abs() > c.hy + 2.0 { continue }
                let q = v2(f.p.x.clamp(c.p.x - c.hx, c.p.x + c.hx), f.p.y.clamp(c.p.y - c.hy, c.p.y + c.hy));
                if n < 6 && tinder(c.surf) > 0.0 { near[n] = (k, q); n += 1 }
            }
            // Boards feed it until they are gone.
            let fed = near[..n].iter().any(|&(k, q)| matches!(self.cover[k].surf, Surf::Wood | Surf::Tree) && (q - f.p).len() < 1.0);
            self.fires[i].fed = fed;
            if fed { self.fires[i].t = f.t.max(3.0) }
            for &(k, q) in &near[..n] {
                let c = self.cover[k];
                let l = (q - f.p).len();
                // It eats boards, boxes and doors.
                if l < 1.0 && !c.locked && (c.frail() || c.surf == Surf::Door) && self.rng.f() < if c.surf == Surf::Wood { 0.32 } else { 0.45 } { self.hit_solid(k, if c.door() { 9.0 } else { 5.0 }) }
                if l < 1.0 && c.surf == Surf::Tree && self.rng.f() < 0.05 { self.fell(k, false) }
                // And goes on along it, or over to the next thing.
                if l < 1.9 && self.rng.f() < SPREAD * crate::knobs::k(SPREADS) * TICK * tinder(c.surf).powi(2) * if c.surf == Surf::Wood { 2.2 } else { f.fresh } {
                    let along = if c.hx > c.hy { v2(1.0, 0.0) } else { v2(0.0, 1.0) } * if self.rng.f() < 0.5 { 1.5 } else { -1.5 };
                    // A little past its end, where the next board often begins.
                    let (ex, ey) = if c.hx > c.hy { (0.35, 0.0) } else { (0.0, 0.35) };
                    let to = v2((q.x + along.x).clamp(c.p.x - c.hx - ex, c.p.x + c.hx + ex), (q.y + along.y).clamp(c.p.y - c.hy - ey, c.p.y + c.hy + ey));
                    // On the side it came from, clear of what burns.
                    let d = f.p - c.p;
                    let side = if c.hx > c.hy * 1.5 { false } else if c.hy > c.hx * 1.5 { true } else { d.x.abs() - c.hx > d.y.abs() - c.hy };
                    let off = if side { v2(d.x.signum(), 0.0) } else { v2(0.0, d.y.signum()) };
                    let far = if self.wall[Self::cell(to + off * 0.6)] { 1.0 } else { 0.6 };
                    self.catch_on(to + off * far, if c.surf == Surf::Wood { f.fresh / 0.86 } else { f.fresh });
                }
            }
            // Dry grass and what lies under the trees.
            if self.site.on && matches!(self.place[Self::cell(f.p)], GRASS | WOODS) && self.rng.f() < SPREAD * k(SPREADS) * 0.7 * TICK * f.fresh { let to = f.p + self.rng.dir() * 1.5; self.catch_on(to, f.fresh) }
        }
    }
    // ---- wind and breath --------------------------------------------------

    /// The wind blows from somewhere for a while, then turns, and it comes in gusts.
    fn step_wind(&mut self, dt: f32) {
        // Its own dice: the weather changes nothing else.
        let mut dice = self.rng;
        let b = &mut self.blaze;
        b.turn_t -= dt;
        if b.turn_t <= 0.0 {
            let first = b.wind == V2::ZERO;
            b.turn_t = dice.range(9.0, 24.0);
            // Mostly it only veers; now and then it comes from somewhere else.
            let a = if first || dice.f() < 0.2 { dice.range(-3.14, 3.14) } else { b.turn.angle() + dice.range(-0.9, 0.9) };
            let k = dice.f();
            b.turn = from_angle(a) * (WIND.0 + (WIND.1 - WIND.0) * k * k);
            if first { b.wind = b.turn }
        }
        b.wind += (b.turn - b.wind) * (0.35 * dt);
    }
    pub fn wind_at(&self, p: V2) -> V2 {
        let out = matches!(self.place[Self::cell(p)], YARD | OUTSIDE | WOODS | ROAD | GRASS);
        self.blaze.wind * (k(WIND_FAST) * (1.0 + 0.3 * (self.t * 0.9 + p.x * 0.2).sin()) * if out { 1.0 } else { DRAUGHT })
    }
    /// How black the smoke is there, 0 where one can breathe.
    pub fn soot_at(&self, p: V2) -> f32 {
        self.tactics.clouds.iter().filter(|c| c.live && c.haze && c.soot > CHOKES && c.t > 0.6 && (c.p - p).len() < c.r() * 0.75).fold(0.0, |m, c| m.max(c.soot))
    }
    /// The way to better air: out of the cloud, and rather against the wind.
    pub fn out_of_smoke(&self, p: V2) -> V2 {
        let w = self.wind_at(p);
        let mut d = w.norm() * -0.6;
        for c in self.tactics.clouds.iter().filter(|c| c.live && c.haze && c.soot > CHOKES && (c.p - p).len() < c.r()) { d += (p - c.p).norm() }
        d.norm()
    }
    /// The player has something over the face.
    pub fn masked(&self) -> bool { self.load.has(crate::perks::MASK) || matches!(self.craft(), crate::team::FIXER | crate::team::DOCTOR) }
    fn breathe(&mut self, dt: f32) {
        let me = self.pl.p;
        // It gathers under the ceiling: low down there is still some air.
        let low = match self.pl.stance { 0 => 1.0, 1 => 0.7, _ => 0.25 };
        let soot = if self.pl.alive && !self.masked() { self.soot_at(me) * low } else { 0.0 };
        self.blaze.air = if soot > 0.2 { self.blaze.air + soot * dt } else { (self.blaze.air - 1.2 * dt).max(0.0) };
        self.blaze.cough -= dt;
        if self.blaze.air > 0.8 && self.blaze.cough <= 0.0 {
            self.blaze.cough = 1.3;
            self.emit(EV_COUGH, me, 1.2, V2::ZERO, 1.0, 0.0);
            self.noise(me, 6.0);
        }
        if self.blaze.air > BREATH { self.blaze.air = BREATH - 0.7; self.by = BY_SMOKE; self.nick(V2::ZERO, 0.5) }
        if !self.tactics.clouds.iter().any(|c| c.live && c.haze && c.soot > CHOKES) { return }
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            // Machines and things from the other side do not breathe, and the
            // guards of the portal wear masks.
            if !e.live || e.spawn > 0.0 || !human(e.kind) || e.kind == GUARD || e.rank == crate::chief::ROBOT { continue }
            let soot = self.soot_at(e.p);
            if soot <= 0.0 { self.blaze.lungs[i] = (self.blaze.lungs[i] - dt).max(0.0); continue }
            let was = self.blaze.lungs[i];
            self.blaze.lungs[i] = was + soot * dt;
            self.en[i].v += self.out_of_smoke(e.p) * (9.0 * dt);
            if was < 1.0 && was + soot * dt >= 1.0 { self.emit(EV_COUGH, e.p, 1.2, V2::ZERO, 0.7, (i % 3) as f32); self.say(e.p, crate::wits::SAY_CHOKE) }
            if self.blaze.lungs[i] > BREATH + 1.0 { self.blaze.lungs[i] = BREATH; self.en[i].fear += 0.5; self.hurt(i, 14.0, S_ORB, V2::ZERO, 0) }
        }
        for k in 0..crate::mate::SLOTS {
            let m = self.mates[k];
            if !m.live || m.down > 0.0 || m.kind == TURRET { continue }
            let mask = self.fighter(&m) && matches!(self.site.team[m.f as usize].craft, crate::team::FIXER | crate::team::DOCTOR);
            let soot = if mask { 0.0 } else { self.soot_at(m.p) };
            if soot <= 0.0 { self.blaze.chest[k] = (self.blaze.chest[k] - dt).max(0.0); continue }
            let was = self.blaze.chest[k];
            self.blaze.chest[k] = was + soot * dt;
            let mut p = m.p + self.out_of_smoke(m.p) * (2.4 * dt);
            self.push_out(&mut p, 0.32, 0.0);
            self.mates[k].p = p;
            if was < 1.0 && was + soot * dt >= 1.0 { self.emit(EV_COUGH, p, 1.2, V2::ZERO, 0.8, 2.0); self.say(p, crate::wits::SAY_CHOKE) }
            if self.blaze.chest[k] > BREATH + 1.5 { self.blaze.chest[k] = BREATH; self.hit_mate(p, 0.0, 1.0, V2::ZERO); }
        }
    }
    /// Each fire that comes from another has a little less in it, so that no
    /// base burns down altogether.
    fn catch_on(&mut self, p: V2, fresh: f32) {
        if self.near_fire(p, 1.3) { return }
        let t = self.rng.range(7.0, 12.0);
        self.ignite(p, t);
        if let Some(f) = self.fires.iter_mut().find(|f| f.t == t * k(LASTS) && (f.p - p).len2() < 0.01) { f.fresh = fresh * 0.86 }
    }
}
