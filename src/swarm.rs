// The swarm: hundreds of small creatures that know nothing but the way to the
// machine and whoever is close. They are far lighter than an enemy in `en`: a
// place, a speed and what they are after. They follow one map of steps to the
// machine, keep apart by a table of who is in which square metre, and gnaw
// through barricades.
use crate::math::*;
use crate::mate::*;
use crate::side::*;
use crate::sim::*;
use crate::stand::*;

pub const MAX_BUGS: usize = 480;
/// Ways out of the hall: the middle, the left and the right.
pub const LANES: usize = 3;
pub const SMALL: u8 = 0;
/// Slow, stands a few rounds, bursts.
pub const FAT: u8 = 1;
const NONE: u16 = u16::MAX;
const TABLE: usize = 1024;
/// The maps say nothing about a place this far off.
const LOST: u8 = 255;
/// Seconds between bites, how near they notice somebody, and what a bite does.
const CHEW: f32 = 0.75;
const NOSE: f32 = 5.0;
const NIP: f32 = 4.0;
const ENGINE_NIP: f32 = 0.34;
/// How often a bite at a barricade costs a creature its life.
const STAKE: f32 = 0.12;
/// How often the gunners look for a new target, and how far they see one.
const LOOK: f32 = 0.22;
const GUN_FAR: f32 = 14.0;
const MAN_FAR: f32 = 11.5;

#[derive(Clone, Copy)]
pub struct Bug {
    pub live: bool, pub kind: u8, pub p: V2, pub v: V2, pub hp: f32,
    /// Until the next bite, and until it looks round again.
    pub cd: f32, pub look: f32, pub wob: f32,
    /// 0 the machine, 1 the player, 2 and on `mates`, 32 and on `en`.
    prey: u8,
    /// Which of the ways out of the hall it takes.
    lane: u8,
}
pub const BUG0: Bug = Bug { live: false, kind: SMALL, p: V2::ZERO, v: V2::ZERO, hp: 0.0, cd: 0.0, look: 0.0, wob: 0.0, prey: 0, lane: 0 };
#[derive(Clone, Copy)]
pub struct Swarm {
    pub bugs: [Bug; MAX_BUGS],
    pub n: usize, top: usize,
    head: [u16; TABLE], next: [u16; MAX_BUGS],
    pub flow: [[u8; CELLS]; LANES], flow_t: f32, hiss: f32, turn: usize, odd: bool,
    /// Until each gunner fires, looks again, and at which one they fire.
    gun: [(f32, f32, u16); SLOTS + MAX_ENEMIES],
}
pub const SWARM0: Swarm = Swarm { bugs: [BUG0; MAX_BUGS], n: 0, top: 0, head: [NONE; TABLE], next: [NONE; MAX_BUGS], flow: [[LOST; CELLS]; LANES], flow_t: 0.0, hiss: 0.0, turn: 0, odd: false, gun: [(0.0, 0.0, NONE); SLOTS + MAX_ENEMIES] };

fn slot(x: i32, y: i32) -> usize { (x.wrapping_mul(31).wrapping_add(y.wrapping_mul(57)) & (TABLE as i32 - 1)) as usize }
fn at(p: V2) -> (i32, i32) { (p.x.floor() as i32, p.y.floor() as i32) }

impl Swarm {
    /// Gunner `g` has one of them in the sights.
    pub fn aimed(&self, g: usize) -> bool { let at = self.gun[g].2; at != NONE && self.bugs[at as usize].live }
    pub fn add(&mut self, p: V2, kind: u8, wob: f32) {
        let Some(k) = self.bugs.iter().position(|b| !b.live) else { return };
        self.bugs[k] = Bug { live: true, kind, p, hp: if kind == FAT { 44.0 } else { 5.0 }, wob: wob * 6.28, look: wob * 0.3, cd: 0.4, lane: [0, 1, 0, 2, 0, 1, 2][(wob * 6.99) as usize % 7], ..BUG0 };
        self.n += 1;
        self.top = self.top.max(k + 1);
    }
    pub fn end(&mut self) { for b in self.bugs.iter_mut() { b.live = false } self.n = 0 }
    fn sort(&mut self) {
        self.head = [NONE; TABLE];
        while self.top > 0 && !self.bugs[self.top - 1].live { self.top -= 1 }
        for k in 0..self.top {
            if !self.bugs[k].live { continue }
            let (x, y) = at(self.bugs[k].p);
            let h = slot(x, y);
            self.next[k] = self.head[h];
            self.head[h] = k as u16;
        }
    }
    /// Asks about everybody within a metre or so of `p` until one says yes.
    fn near(&self, p: V2, mut f: impl FnMut(usize, &Bug) -> bool) -> Option<usize> {
        let (x, y) = at(p);
        for dy in -1..=1 { for dx in -1..=1 {
            let mut k = self.head[slot(x + dx, y + dy)];
            while k != NONE {
                let b = &self.bugs[k as usize];
                if b.live && at(b.p) == (x + dx, y + dy) && f(k as usize, b) { return Some(k as usize) }
                k = self.next[k as usize];
            }
        } }
        None
    }
}

impl World {
    pub fn map_flow(&mut self) { for k in 0..LANES { self.map_lane(k) } }
    /// Steps to the machine from everywhere, for those who come one way. Barricades do not count: the
    /// swarm comes the short way and eats what is in it.
    fn map_lane(&mut self, lane: usize) {
        let mut hard = [true; CELLS];
        let (hw, hh) = (self.hw, self.hh);
        for y in (-hh as i32)..hh as i32 { for x in (-hw as i32)..=hw as i32 { hard[Self::cell(v2(x as f32, y as f32))] = false } }
        for c in self.cover[..self.top].iter().filter(|c| c.live && !matches!(c.surf, Surf::Crate | Surf::Door | Surf::Window | Surf::Desk | Surf::Gear | Surf::Steel)) {
            let (a, b) = (Self::cell(c.p - v2(c.hx + 0.46, c.hy + 0.46)), Self::cell(c.p + v2(c.hx + 0.46, c.hy + 0.46)));
            for y in a / GW..=b / GW { for x in a % GW..=b % GW {
                let q = Self::centre(y * GW + x);
                if (q.x - c.p.x).abs() < c.hx + 0.46 && (q.y - c.p.y).abs() < c.hy + 0.46 { hard[y * GW + x] = true }
            } }
        }
        // Only their own way out of the hall is one.
        for x in -25..=25 { if (x + 10i32).div_euclid(20) != [0, -1, 1][lane] { hard[Self::cell(v2(x as f32, HALL_Y))] = true } }
        let flow = &mut self.swarm.flow[lane];
        *flow = [LOST; CELLS];
        let mut q = [0u16; CELLS];
        let (mut a, mut b) = (0, 0);
        for y in -2..=2 { for x in -2..=2 { let c = Self::cell(ENGINE + v2(x as f32, y as f32)); flow[c] = 0; q[b] = c as u16; b += 1 } }
        while a < b {
            let i = q[a] as usize;
            a += 1;
            let d = (flow[i] + 1).min(LOST - 1);
            for j in [i - 1, i + 1, i - GW, i + GW] {
                if j < GW || j >= CELLS - GW || flow[j] != LOST || hard[j] { continue }
                flow[j] = d;
                q[b] = j as u16;
                b += 1;
            }
        }
    }
    /// The way on from `p`: towards the neighbour nearest to the machine.
    fn flow_dir(&self, p: V2, lane: u8) -> V2 {
        let c = Self::cell(p);
        let f = &self.swarm.flow[lane as usize];
        let mut best = (f[c], V2::ZERO);
        for (dx, dy) in [(0i32, 1i32), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let j = c as i32 + dy * GW as i32 + dx;
            if j < 0 || j >= CELLS as i32 { continue }
            // Not round a corner that is in the way.
            if dx != 0 && dy != 0 && (f[(c as i32 + dx) as usize] == LOST || f[(c as i32 + dy * GW as i32) as usize] == LOST) { continue }
            if f[j as usize] < best.0 { best = (f[j as usize], Self::centre(j as usize) - p) }
        }
        if best.1 == V2::ZERO { ENGINE - p } else { best.1 }.norm()
    }
    fn prey_at(&self, prey: u8) -> Option<(V2, f32)> {
        match prey {
            0 => None,
            1 => (self.pl.alive && self.pl.z < 0.6).then_some((self.pl.p, self.pl.r)),
            k if k < 32 => { let m = &self.mates[k as usize - 2]; (m.live && m.down <= 0.0).then_some((m.p, 0.34)) }
            k => { let e = &self.en[k as usize - 32]; (e.live && e.side != BEYOND && e.spawn <= 0.0).then_some((e.p, e.r)) }
        }
    }
    fn smell(&self, p: V2) -> u8 {
        let mut best = (NOSE, 0);
        let mut take = |q: V2, k: u8, far: f32| { let l = (q - p).len() / far; if l < best.0 && self.los(p, q, 0.95, 0.0) { best = (l, k) } };
        if self.pl.alive { take(self.pl.p, 1, 1.2) }
        for (k, m) in self.mates.iter().enumerate() { if m.live && m.down <= 0.0 { take(m.p, 2 + k as u8, if m.kind == TURRET { 0.6 } else { 0.9 }) } }
        for (k, e) in self.en.iter().enumerate() { if e.live && e.side != BEYOND && e.spawn <= 0.0 { take(e.p, 32 + k as u8, 0.7) } }
        best.1
    }

    pub fn step_bugs(&mut self, dt: f32) {
        if self.swarm.n == 0 { return }
        self.swarm.flow_t -= dt;
        if self.swarm.flow_t <= 0.0 { self.swarm.flow_t = 0.5; self.swarm.turn = (self.swarm.turn + 1) % LANES; self.map_lane(self.swarm.turn) }
        // Every other step is often enough for them.
        self.swarm.odd = !self.swarm.odd;
        if self.swarm.odd { return }
        let dt = dt * 2.0;
        self.swarm.sort();
        self.swarm.hiss -= dt;
        if self.swarm.hiss <= 0.0 {
            // How many are within hearing, and where most of them are.
            let (mut n, mut mid) = (0, V2::ZERO);
            for b in self.swarm.bugs[..self.swarm.top].iter().filter(|b| b.live && (b.p - self.pl.p).len2() < 196.0) { n += 1; mid += b.p }
            self.swarm.hiss = 0.24;
            if n > 0 { self.emit(EV_SWARM, mid * (1.0 / n as f32), 0.2, V2::ZERO, (n as f32 / 90.0).min(1.0), 0.0) }
        }
        for k in 0..self.swarm.top {
            let mut b = self.swarm.bugs[k];
            if !b.live { continue }
            b.cd -= dt;
            b.look -= dt;
            b.wob += dt * (9.0 + b.wob.fract());
            if b.look <= 0.0 { b.look = 0.35; b.prey = self.smell(b.p) }
            let r = if b.kind == FAT { 0.42 } else { 0.24 };
            let speed = if b.kind == FAT { 2.5 } else { 4.3 + (k % 7) as f32 * 0.22 };
            let goal = self.prey_at(b.prey);
            let mut want = V2::ZERO;
            let mut bite = false;
            if let Some((q, qr)) = goal {
                let d = q - b.p;
                if d.len() < r + qr + 0.22 { bite = true } else { want = d.norm() }
            } else {
                let d = ENGINE - b.p;
                if d.len() < 1.3 + r + 0.25 {
                    if b.cd <= 0.0 && self.stand.act == SWARM {
                        b.cd = CHEW;
                        self.stand.engine -= if b.kind == FAT { 3.0 } else { 1.0 } * ENGINE_NIP;
                        if self.stand.engine_hit <= 0.0 && self.stand.line_t <= 0.0 { self.banner(11) }
                        self.stand.engine_hit = 1.2;
                        if k % 3 == 0 { self.emit(EV_SWARM, b.p, 0.4, V2::ZERO, 0.0, 1.0) }
                    }
                } else { want = self.flow_dir(b.p, b.lane) }
            }
            // Side by side, not on top of each other.
            let mut push = V2::ZERO;
            let mut m = 0;
            self.swarm.near(b.p, |j, o| {
                if j != k { let d = b.p - o.p; let l = d.len(); if l < 0.55 { push += if l > 0.02 { d * ((0.55 - l) / l) } else { from_angle(k as f32) * 0.5 }; m += 1 } }
                m >= 5
            });
            let to = want.rot((b.wob * 0.7).sin() * 0.35) * speed + push * 9.0;
            b.v += (to - b.v) * (1.0 - decay(9.0, dt));
            if bite && b.cd <= 0.0 { b.cd = CHEW; self.nip(b.prey, b.p, if b.kind == FAT { 3.0 } else { 1.0 }) }
            // A cell at a time, one way and then the other.
            let here = Self::cell(b.p);
            let stuck = self.wall[here];
            let mut held = None;
            for d in [v2(b.v.x, 0.0), v2(0.0, b.v.y)] {
                let q = b.p + d * dt;
                let c = Self::cell(q);
                if c != here && self.wall[c] && !stuck { held = Some(q + d.norm() * 0.3) } else { b.p = q }
            }
            if let (Some(q), true) = (held, b.cd <= 0.0) {
                let found = self.each(q.y - 1.0, q.y + 1.0, |_, c| c.live && (c.frail() || c.door() || c.surf == Surf::Window) && (c.p.x - q.x).abs() < c.hx + 0.6 && (c.p.y - q.y).abs() < c.hy + 0.6);
                if let Some(c) = found {
                    b.cd = CHEW;
                    self.gnaw(c, if b.kind == FAT { 4 } else { 1 });
                    // The stakes of a barricade bite back.
                    if self.cover[c].made && self.rng.f() < STAKE { self.squash(k, 6.0, -b.v.norm()); if !self.swarm.bugs[k].live { continue } }
                }
            }
            b.p = v2(b.p.x.clamp(-self.hw + 0.3, self.hw - 0.3), b.p.y.clamp(-self.hh + 0.3, self.hh - 0.3));
            if self.swarm.bugs[k].live { self.swarm.bugs[k] = b }
        }
        // Mines of the player go off under them.
        for i in 0..self.recon.mines.len() {
            let m = self.recon.mines[i];
            if !m.live || !m.own || self.swarm.near(m.p, |_, b| (b.p - m.p).len() < 0.6).is_none() { continue }
            self.recon.mines[i].live = false;
            self.blast(0.0, m.p, 0.3, 3.0, 70.0, OWN_PLAYER);
        }
    }
    fn gnaw(&mut self, c: usize, by: i32) {
        if self.cover[c].surf == Surf::Window { self.cover[c].live = false; self.grid_t = 0.0; return }
        let hp = self.cover[c].hp;
        // Bullets hardly get through a door, teeth do.
        let by = if self.cover[c].door() { by * 4 } else { by };
        if hp > by { if hp % 3 == 0 { let p = self.cover[c].p; self.emit(EV_SWARM, p, 0.4, V2::ZERO, 0.0, 2.0) } self.cover[c].hp -= by; self.cover[c].flash = 0.05 } else { self.cover[c].locked = false; self.cover[c].hp = 1; self.hit_solid(c, 99.0); self.swarm.flow_t = self.swarm.flow_t.min(0.2) }
    }
    fn nip(&mut self, prey: u8, from: V2, k: f32) {
        match prey {
            0 => {}
            // Three bites are a wound, so that one creature alone is no death.
            1 => { let d = (self.pl.p - from).norm(); self.nick(d, 0.34 * k) }
            j if j < 32 => { let m = self.mates[j as usize - 2]; if m.inv <= 0.0 && self.rng.f() < 0.3 * k { self.hit_mate(m.p, 0.1, 6.0, (m.p - from).norm()); } }
            j => { let i = j as usize - 32; let d = (self.en[i].p - from).norm(); self.hurt_by(i, NIP * k, d, BEYOND) }
        }
    }

    /// Something hurts the one at `k`.
    pub fn squash(&mut self, k: usize, dmg: f32, dir: V2) {
        let b = &mut self.swarm.bugs[k];
        if !b.live { return }
        b.hp -= dmg;
        b.v += dir * if b.kind == FAT { 1.5 } else { 5.0 };
        if b.hp > 0.0 { return }
        b.live = false;
        let (p, fat) = (b.p, b.kind == FAT);
        self.swarm.n -= 1;
        self.stand.killed += 1;
        self.score += if fat { 10 } else { 2 };
        if self.stand.killed % 12 == 0 { self.stand.parts += 1 }
        self.pl.flow = (self.pl.flow + 0.06).min(10.0);
        // Not one sound and splash for each of them in a blast.
        if fat { self.emit(EV_KILL, p, 0.4, dir, 6.0, 0.0) } else if self.ev_n < MAX_EVENTS / 2 { self.emit(EV_BLOOD, p, 0.35, dir, 14.0, 12.0) }
    }
    /// A round goes through the small ones and loses a little each time.
    pub fn bug_shot(&mut self, i: usize) -> bool {
        let b = self.shots[i];
        if b.z > 1.3 { return false }
        let Some(k) = self.swarm.near(b.p, |_, o| (o.p - b.p).len() < if o.kind == FAT { 0.5 } else { 0.36 }) else { return false };
        let had = self.swarm.bugs[k].hp;
        self.squash(k, b.dmg, b.v.norm());
        if b.core != crate::forge::PLAIN { self.core_hit(b.core, b.p, None, b.dmg) }
        self.shots[i].dmg -= if b.core == crate::forge::NEEDLE { 1.0 } else { had };
        if self.shots[i].dmg < 2.0 { self.shots[i].live = false; return true }
        false
    }
    pub fn bug_blast(&mut self, p: V2, z: f32, r: f32, dmg: f32) {
        for k in 0..self.swarm.top {
            let b = self.swarm.bugs[k];
            let d = b.p - p;
            if b.live && d.len() < r + 0.3 && self.los(p, b.p, z.max(0.0) + 0.5, 0.0) { self.squash(k, dmg * (1.0 - 0.6 * (d.len() / (r + 0.3))), d.norm()) }
        }
    }
    /// Everybody close to the line from `a` to `b`.
    pub fn bug_line(&mut self, a: V2, b: V2, wide: f32, dmg: f32) {
        let (dir, l) = ((b - a).norm(), (b - a).len());
        for k in 0..self.swarm.top {
            let o = self.swarm.bugs[k];
            let d = o.p - a;
            let x = d.dot(dir);
            if o.live && x > 0.0 && x < l && (d - dir * x).len() < wide + 0.25 { self.squash(k, dmg, dir) }
        }
    }
    /// The sword's swing.
    pub fn bug_swing(&mut self, dir: V2, far: f32, dmg: f32) -> bool {
        let me = self.pl.p;
        let mut hit = false;
        for k in 0..self.swarm.top {
            let d = self.swarm.bugs[k].p - me;
            if self.swarm.bugs[k].live && d.len() < far && (d.norm().dot(dir) > 0.2 || d.len() < 0.7) && self.los(me, me + d, 0.95, 0.0) { hit = true; self.squash(k, dmg, d.norm()) }
        }
        hit
    }
    pub fn nearest_bug(&self, p: V2, far: f32, face: Option<V2>) -> Option<usize> {
        let mut best = (far, None);
        for (k, b) in self.swarm.bugs[..self.swarm.top].iter().enumerate() {
            let d = b.p - p;
            let l = d.len();
            if b.live && l < best.0 && face.is_none_or(|f| d.norm().dot(f) > 0.8) && self.los(p, b.p, CHEST, 0.0) { best = (l, Some(k)) }
        }
        best.1
    }

    /// Whoever holds a gun and is no beast shoots at the swarm, by one simple
    /// rule: the nearest one in sight. Their own thinking goes on beside it.
    pub fn fire_at_bugs(&mut self, dt: f32) {
        if self.swarm.n == 0 { return }
        for g in 0..SLOTS + MAX_ENEMIES {
            let (p, far, gap, spread, ok) = if g < SLOTS {
                let m = &self.mates[g];
                let gun = m.kind == TURRET;
                (m.p, if gun { GUN_FAR } else { MAN_FAR }, if gun { 0.1 } else { 0.17 }, if gun { 0.05 } else { 0.06 }, m.live && m.down <= 0.0 && (gun || m.job != J_WALL && m.job != J_GUN))
            } else {
                let e = &self.en[g - SLOTS];
                (e.p, MAN_FAR, if e.kind == TURRET { 0.12 } else { 0.34 }, 0.09, e.live && e.spawn <= 0.0 && e.stun <= 0.0 && e.side != BEYOND && !matches!(e.state, T_GIVE | T_AIM | T_FIRE) && !matches!(e.kind, WARDEN | CHARGER | DUMMY))
            };
            if !ok { continue }
            let (mut cd, mut look, mut at) = self.swarm.gun[g];
            cd -= dt;
            look -= dt;
            if look <= 0.0 {
                look = LOOK + (g % 5) as f32 * 0.02;
                let old = at;
                // A sentry gun goes on with those before its barrel, as long as
                // none is right beside it.
                let ahead = if g < SLOTS && self.mates[g].kind == TURRET { self.nearest_bug(p, 3.0, None).or_else(|| self.nearest_bug(p, far, Some(from_angle(self.mates[g].face)))) } else { None };
                at = ahead.or_else(|| self.nearest_bug(p, far, None)).map_or(NONE, |k| k as u16);
                if old == NONE && at != NONE { cd = cd.max(0.25) }
                // A pause now and then to load.
                if at != NONE && self.rng.f() < 0.07 { cd = cd.max(1.1) }
            }
            if at != NONE && g < SLOTS && self.mates[g].kind == TURRET && self.swarm.bugs[at as usize].live {
                let q = self.swarm.bugs[at as usize].p;
                let m = &mut self.mates[g];
                m.face += wrap_angle((q - m.p).angle() - m.face).clamp(-7.0 * dt, 7.0 * dt);
                Self::swing_round(m, q, dt);
            }
            if at != NONE && cd <= 0.0 && self.swarm.bugs[at as usize].live {
                let b = self.swarm.bugs[at as usize];
                let d = b.p + b.v * ((b.p - p).len() / SHOT_SPEED) - p;
                let f = d.norm();
                let me = self.pl.p - p;
                let x = me.dot(f);
                // A sentry gun has to turn to them first.
                let gun = g < SLOTS && self.mates[g].kind == TURRET;
                let on = !gun || wrap_angle(f.angle() - self.mates[g].face).abs() < 0.3;
                let clear = on && !(self.pl.alive && x > 0.0 && x < d.len() && (me - f * x).len() < 0.5);
                if clear {
                    cd = gap;
                    let dir = f.rot(self.rng.range(-spread, spread));
                    self.friend_shot(p, dir, CHEST, if g < SLOTS { 7.0 } else { 6.0 });
                    if g < SLOTS { self.mates[g].face = f.angle(); self.mates[g].loud = 0.0 } else { self.en[g - SLOTS].face = f.angle() }
                }
            }
            self.swarm.gun[g] = (cd, look, at);
        }
    }
}
