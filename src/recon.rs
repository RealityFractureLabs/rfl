// Finding out what lies ahead: a scout who goes and comes back, the engineer's
// drone, the route they suggest, the mines the soldiers lay, and soldiers who
// have had enough and put their hands up.
use crate::level::*;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;

pub const MAX_MINES: usize = 20;
const MAX_SPOTS: usize = 16;
/// Most steps of the suggested route that are drawn.
pub const TRAIL_MAX: usize = 72;
/// Seconds a scout stays away at most, and how long the drone looks.
const SCOUT_TIME: f32 = 45.0;
const DRONE_LOOK: f32 = 9.0;
/// From how close a mine is noticed, and what sets it off.
/// For ordinary eyes. Keen ones see them from nearly twice as far, and so does
/// whoever lays mines for a living.
const MINE_SEEN: f32 = 4.6;
fn mine_eyes(b: &crate::team::Build, craft: u8) -> f32 { MINE_SEEN * if craft == crate::team::FIXER { 1.75 } else { 0.5 + 1.25 * b.sense } }
const MINE_REACH: f32 = 0.62;
/// Notes to the player, sent as `EV_DOOR` between the computer's own.
pub const RC_ROUTE: f32 = 15.0;
pub const RC_DRONE: f32 = 16.0;
pub const RC_NOTHING: f32 = 17.0;
pub const RC_MINE: f32 = 18.0;
pub const RC_SHOT: f32 = 19.0;

#[derive(Clone, Copy)]
pub struct Mine { pub live: bool, pub p: V2, pub known: bool, pub fuse: f32,
    /// The player's: the other end of a wire, where it was touched, who has
    /// looked for it already, and who is about to shoot it.
    pub own: bool, pub end: V2, pub hit: V2, pub tried: u64, pub seen: f32, pub by: u16 }
pub const MINE0: Mine = Mine { live: false, p: V2::ZERO, known: false, fuse: -1.0, own: false, end: V2::ZERO, hit: V2::ZERO, tried: 0, seen: 0.0, by: 0 };
#[derive(Clone, Copy)]
pub struct Drone { pub live: bool, pub p: V2, pub to: V2, pub look: f32, pub back: bool, pub seen: f32, pub cd: f32, way: V2, way_t: f32 }
const DRONE0: Drone = Drone { live: false, p: V2::ZERO, to: V2::ZERO, look: 0.0, back: false, seen: 0.0, cd: 0.0, way: V2::ZERO, way_t: 0.0 };

#[derive(Clone, Copy)]
pub struct Recon {
    pub mines: [Mine; MAX_MINES],
    pub drone: Drone,
    /// Where scouts and drones have seen somebody: the place, and who.
    pub spots: [(V2, u16); MAX_SPOTS], pub spot_n: usize,
    /// The suggested route: where to, and what it costs from every cell.
    pub on: bool, pub goal: V2, way: [u16; CELLS],
    again: f32, give_t: f32, clue: u8,
}
pub const RECON0: Recon = Recon { mines: [MINE0; MAX_MINES], drone: DRONE0, spots: [(V2::ZERO, 0); MAX_SPOTS], spot_n: 0, on: false, goal: V2::ZERO, way: [u16::MAX; CELLS], again: 0.0, give_t: 0.0, clue: 0 };

impl World {
    pub fn start_recon(&mut self, wave: u32) {
        let clue = self.recon.clue;
        self.recon = Recon { clue, ..RECON0 };
        if self.range.bare() { return }
        if self.range.on { for p in [v2(4.5, 0.2), v2(-4.5, 9.5), v2(13.5, 9.0)] { self.lay_mine(p) } }
        else if self.portal.live && wave >= 3 && !self.site.on { self.set_traps((1 + wave as usize / 3).min(6)) }
    }

    // ---- what is ahead ---------------------------------------------------

    /// What a scout is sent to find: the key card, then the portal. On the
    /// test ground, the far room of the house.
    fn prize(&self) -> V2 { if self.range.on { v2(16.5, -11.0) } else if self.locked && !self.card { self.card_p } else { self.portal.p } }
    fn found(&self, p: V2) -> bool { [V2::ZERO, v2(1.0, 0.0), v2(-1.0, 0.0), v2(0.0, 1.0), v2(0.0, -1.0)].iter().any(|&d| { let q = p + d; q.x.abs() < self.hw && q.y.abs() < self.hh && self.known[Self::cell(q)] }) }

    /// Remembers whoever can be seen from `p`.
    pub fn mark(&mut self, p: V2, range: f32) {
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || e.spawn > 0.0 || e.kind == DUMMY || (e.p - p).len() > range || !self.sight(p, e.p, CHEST, 0.0) { continue }
            if !e.shown { let o = &mut self.en[i]; (o.mist, o.mist_p, o.mist_v, o.mist_r) = (1.0, e.p, V2::ZERO, 0.7) }
            let r = &mut self.recon;
            if let Some(q) = r.spots[..r.spot_n].iter_mut().find(|q| q.1 == e.id) { q.0 = e.p } else if r.spot_n < MAX_SPOTS { r.spots[r.spot_n] = (e.p, e.id); r.spot_n += 1 }
        }
    }

    /// The scout's next step. Those who do not know better take a scout for
    /// one of their own, unless they come too close.
    pub fn scout(&mut self, m: &mut Mate, dt: f32) -> V2 {
        m.build += dt;
        self.mark(m.p, 10.0);
        if m.loud > 7.0 && m.build > 1.0 && self.en.iter().any(|e| e.live && e.foe && human(e.kind) && e.state != T_GIVE && (e.p - m.p).len() < 2.6) && self.rng.f() < dt * 0.8 { m.loud = 0.0 }
        let prize = self.prize();
        if !m.news && (m.loud < 4.0 || m.hp < MATE_HP || m.build > SCOUT_TIME || self.found(prize)) { m.news = true }
        if m.news {
            if (self.pl.p - m.p).len() < 2.4 { m.job = J_GO; m.news = false; self.report(m.p, RC_ROUTE) }
            return self.pl.p;
        }
        if m.job_d != V2::ZERO {
            // At a window: a good look, then on.
            if (m.job_p - m.p).len() < 0.5 {
                m.help += dt;
                if m.help > 0.9 { self.count_in(m.p, m.job_d); (m.job_p, m.job_d, m.help) = (V2::ZERO, V2::ZERO, 0.0) }
            }
            return m.job_p;
        }
        if m.job_p == V2::ZERO || (m.job_p - m.p).len() < 1.2 || self.found(m.job_p) {
            // The nearest room nobody has looked into. The scout has no idea where
            // the goal is, and rather goes on than back.
            let mut best = (999.0f32, prize);
            for r in self.plan.rooms[..self.plan.n].iter().filter(|r| r.kind != HALL || !self.locked || self.card) {
                let p = self.open_near(r.mid());
                if self.found(p) { continue }
                let l = (p - m.p).len() - 0.35 * (p - self.pl.p).len();
                if l < best.0 { best = (l, p) }
            }
            // Every room is known by now, or only the locked hall is left.
            if best.0 > 900.0 { m.news = true }
            m.job_p = best.1;
            // Rather through a window than through the door.
            if !m.news { if let Some((i, at, to)) = self.pick_window(m.p, 9.0f32.min((m.job_p - m.p).len() + 3.0), 254) { self.took_window(i); (m.job_p, m.job_d, m.help) = (at, to, 0.0) } }
        }
        m.job_p
    }

    /// Back with what was seen: the route, if there is somewhere to go.
    fn report(&mut self, p: V2, how: f32) {
        let ok = self.suggest();
        self.say(self.pl.p + (p - self.pl.p).clamp_len(1.5), if ok { SAY_WAY } else { SAY_NOTHING });
        self.emit(EV_DOOR, p, 1.0, V2::ZERO, if ok { how } else { RC_NOTHING }, 0.0);
    }

    /// Works out the way to the goal that keeps clear of whoever was seen and
    /// of known mines. False while nobody knows where the goal is.
    pub fn suggest(&mut self) -> bool {
        let goal = self.prize();
        self.recon.on = false;
        if !self.portal.live || !self.found(goal) { return false }
        let mut cost = [1u16; CELLS];
        for c in self.cells() { if !self.known[c] { cost[c] = 4 } }
        let r = &self.recon;
        let spots = r.spots[..r.spot_n].iter().filter(|q| self.by_id(q.1).is_some()).map(|q| (q.0, 6.0f32, 1.6));
        let mines = r.mines.iter().filter(|m| m.live && m.known && !m.own).map(|m| (m.p, 1.8f32, 14.0));
        for (p, reach, k) in spots.chain(mines) {
            for (c, w) in cost.iter_mut().enumerate() { let l = (Self::centre(c) - p).len(); if l < reach { *w += ((reach - l) * k) as u16 } }
        }
        let way = &mut self.recon.way;
        *way = [u16::MAX; CELLS];
        let mut q = [0u16; CELLS];
        let mut inq = [false; CELLS];
        let (mut a, mut n) = (0, 1);
        let s = Self::cell(goal);
        q[0] = s as u16;
        way[s] = 0;
        while n > 0 {
            let c = q[a] as usize;
            a = (a + 1) % CELLS;
            n -= 1;
            inq[c] = false;
            let (x, y) = (c % GW, c / GW);
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx >= GW || ny >= GH { continue }
                let j = ny * GW + nx;
                let d = way[c].saturating_add(cost[j]);
                if self.wall[j] || d >= way[j] { continue }
                way[j] = d;
                if !inq[j] { inq[j] = true; q[(a + n) % CELLS] = j as u16; n += 1 }
            }
        }
        self.recon.goal = goal;
        self.recon.on = true;
        self.recon.again = 1.5;
        true
    }
    /// The route from where the player stands, cell by cell.
    pub fn trail(&self, out: &mut [V2; TRAIL_MAX]) -> usize {
        if !self.recon.on { return 0 }
        let way = &self.recon.way;
        let c = Self::cell(self.pl.p);
        let (x, y) = ((c % GW) as i32, (c / GW) as i32);
        let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= GW as i32 || y >= GH as i32 { u16::MAX } else { way[y as usize * GW + x as usize] };
        let (mut p, mut d) = ((x, y), at(x, y));
        // Squeezed in somewhere: from the open cell beside them.
        if d == u16::MAX { for dy in -2..=2 { for dx in -2..=2 { if at(x + dx, y + dy) < d { d = at(x + dx, y + dy); p = (x + dx, y + dy) } } } }
        let mut n = 0;
        while n < TRAIL_MAX && d != u16::MAX {
            out[n] = Self::centre(p.1 as usize * GW + p.0 as usize);
            n += 1;
            if d == 0 { break }
            let mut best = (d, p);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                // Never across a corner.
                if dx != 0 && dy != 0 && (at(p.0 + dx, p.1) == u16::MAX || at(p.0, p.1 + dy) == u16::MAX) { continue }
                let v = at(p.0 + dx, p.1 + dy);
                if v < best.0 { best = (v, (p.0 + dx, p.1 + dy)) }
            }
            if best.0 == d { break }
            (d, p) = best;
        }
        n
    }

    /// The engineer lets the drone go toward a place. False while it charges.
    pub fn launch_drone(&mut self, from: V2, to: V2) -> bool {
        if self.recon.drone.live || self.recon.drone.cd > 0.0 || !self.portal.live { return false }
        self.recon.drone = Drone { live: true, p: from, to: self.open_near(to), way: from, ..DRONE0 };
        self.emit(EV_LOCK, from, 0.8, V2::ZERO, 2.0, 0.0);
        true
    }
    fn step_drone(&mut self, dt: f32) {
        let mut d = self.recon.drone;
        d.cd -= dt;
        d.way_t -= dt;
        if !d.live { self.recon.drone.cd = d.cd; return }
        let me = self.pl.p;
        let goal = if d.back { me } else { d.to };
        self.mark(d.p, 11.0);
        // Whoever sees it shoots at it, and two seconds of that bring it down.
        if self.en.iter().any(|e| e.live && e.foe && human(e.kind) && e.spawn <= 0.0 && e.state != T_GIVE && !matches!(e.kind, ENGINEER | MEDIC) && (e.p - d.p).len() < 6.5 && self.los(e.p, d.p, CHEST, 0.0)) { d.seen += dt }
        if d.seen > 2.6 {
            (d.live, d.cd) = (false, 40.0);
            self.emit(EV_SHATTER, d.p, 1.2, V2::ZERO, 0.0, 0.0);
            self.emit(EV_DOOR, d.p, 1.0, V2::ZERO, RC_SHOT, 0.0);
            self.noise(d.p, 8.0);
        } else if (goal - d.p).len() < if d.back { 1.2 } else { 0.7 } {
            if d.back { (d.live, d.cd) = (false, 20.0); self.recon.drone = d; self.report(d.p, RC_DRONE); return }
            d.look += dt;
            if d.look > DRONE_LOOK { d.back = true; d.way_t = 0.0 }
        } else {
            if d.way_t <= 0.0 || (d.way - d.p).len() < 0.2 { d.way = self.route(d.p, goal, 0.3); d.way_t = 0.25 }
            d.p += (d.way - d.p).clamp_len(7.0 * dt);
        }
        self.recon.drone = d;
    }

    // ---- traps -----------------------------------------------------------

    pub fn lay_mine(&mut self, p: V2) {
        if self.recon.mines.iter().any(|m| m.live && (m.p - p).len() < 2.5) { return }
        if let Some(m) = self.recon.mines.iter_mut().find(|m| !m.live) { *m = Mine { live: true, p, ..MINE0 } }
    }
    /// Beside doors, and here and there on the floor. Never near the start.
    fn set_traps(&mut self, count: usize) {
        let me = self.pl.p;
        let (mut n, mut tries) = (0, 0);
        while n < count && tries < 80 && self.plan.n > 2 {
            tries += 1;
            let mut p = V2::ZERO;
            let k = self.rng.below(self.top.max(1));
            let c = self.cover[k];
            if c.live && c.door() && !c.locked && self.rng.f() < 0.7 {
                let out = if c.hx > c.hy { v2(0.0, 1.3) } else { v2(1.3, 0.0) };
                p = c.p + if self.rng.f() < 0.5 { out } else { -out };
            } else if tries % 3 == 0 {
                let k = 1 + self.rng.below(self.plan.n - 1);
                let r = self.plan.rooms[k];
                p = self.cell_in(&r);
            }
            if p == V2::ZERO || (p - me).len() < 8.0 || (p - self.portal.p).len() < 5.0 || self.wall[Self::cell(p)] || (p - self.card_p).len() < 1.5 { continue }
            self.lay_mine(p);
            n += 1;
        }
    }
    fn step_mines(&mut self, dt: f32) {
        let me = self.pl.p;
        for k in 0..MAX_MINES {
            let mut m = self.recon.mines[k];
            if !m.live { continue }
            if !m.known && self.view[Self::cell(m.p)] {
                let ours = self.mates[..MAX_MATES].iter().filter(|o| o.live && o.down <= 0.0 && (o.p - m.p).len() < mine_eyes(&self.mate_build(o), if self.fighter(o) { self.site.team[o.f as usize].craft } else { 0 })).map(|o| o.p).next();
                let drone = self.recon.drone.live && (self.recon.drone.p - m.p).len() < 7.0;
                if (me - m.p).len() < mine_eyes(&self.me(), self.craft()) || ours.is_some() || drone {
                    m.known = true;
                    self.emit(EV_LOCK, m.p, 0.3, V2::ZERO, 0.0, 0.0);
                    if let Some(p) = ours { self.say(p, SAY_MINE) }
                }
            }
            if m.own && m.fuse < 0.0 { self.step_own(&mut m, dt) }
            else if m.fuse < 0.0 {
                let foot = self.pl.alive && self.pl.z < 0.3 && (me - m.p).len() < MINE_REACH || !m.known && self.mates[..MAX_MATES].iter().any(|o| o.live && o.down <= 0.0 && (o.p - m.p).len() < 0.5);
                if foot { m.fuse = 0.42; self.emit(EV_FUSE, m.p, 0.4, V2::ZERO, 0.0, 0.0) }
                // Seen in time, a round sets it off from a distance.
                else if m.known && self.shots.iter().any(|s| s.live && (s.p - m.p).len() < 0.45) { m.fuse = 0.0 }
            }
            if m.fuse >= 0.0 {
                m.fuse -= dt;
                if m.fuse <= 0.0 { m.live = false; let (p, who) = if m.own { (m.hit, OWN_PLAYER) } else { (m.p, OWN_ENEMY) }; self.blast(0.0, p, 0.1, 2.0, if m.own { 60.0 } else { 40.0 }, who); self.noise(p, 14.0) }
            }
            self.recon.mines[k] = m;
        }
    }
    /// A blast takes the mines near it along.
    pub fn shake_mines(&mut self, p: V2, r: f32) { for m in self.recon.mines.iter_mut() { if m.live && m.fuse < 0.0 && (m.p - p).len() < r { (m.fuse, m.hit) = (0.09, m.p) } } }
    /// A known mine near the player, for the engineer to deal with.
    pub fn near_mine(&self, reach: f32) -> Option<usize> {
        let me = self.pl.p;
        (0..MAX_MINES).filter(|&k| { let m = &self.recon.mines[k]; m.live && m.known && !m.own && m.fuse < 0.0 && (m.p - me).len() < reach }).min_by(|&a, &b| (self.recon.mines[a].p - me).len2().total_cmp(&(self.recon.mines[b].p - me).len2()))
    }
    pub fn defuse(&mut self, k: usize) {
        let p = self.recon.mines[k].p;
        self.recon.mines[k].live = false;
        self.pl.nades = (self.pl.nades + 1).min(9);
        self.emit(EV_DOOR, p, 0.5, V2::ZERO, RC_MINE, 0.0);
    }

    // ---- hands up --------------------------------------------------------

    /// Hurt or scared, alone, and with a gun or a squad in front of them, some
    /// give up.
    fn step_giving(&mut self, dt: f32) {
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            // Left alone, they slip away.
            if e.live && e.state == T_GIVE && e.t < 0.0 && !e.shown { self.en[i].live = false }
        }
        self.recon.give_t -= dt;
        if self.recon.give_t > 0.0 || !self.portal.live || !self.pl.alive { return }
        self.recon.give_t = 0.4;
        let me = self.pl.p;
        let squad = self.mates[..MAX_MATES].iter().filter(|m| m.live && m.down <= 0.0 && (m.p - me).len() < 8.0).count();
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || e.spawn > 0.0 || !e.shown || e.elite || !matches!(e.kind, DRIFTER | SPLITTER | SPITTER | MORTAR | ENGINEER | MEDIC) || e.state == T_GIVE { continue }
            let l = (e.p - me).len();
            let lost = e.wound || e.hp < e.max_hp * 0.5 || e.fear > e.nerve;
            if !lost || l > 9.0 || !self.los(me, e.p, CHEST, 0.0) { continue }
            if self.en.iter().any(|o| o.live && o.id != e.id && human(o.kind) && o.state != T_GIVE && !o.wound && (o.p - e.p).len() < 7.0) { continue }
            let aimed = (e.p - me).norm().dot(self.pl.face) > 0.94;
            if squad == 0 && !aimed || self.rng.f() > 0.2 + 0.08 * squad as f32 { continue }
            self.give_up(i);
        }
    }
    pub fn give_up(&mut self, i: usize) {
        let o = &mut self.en[i];
        (o.state, o.t, o.wound, o.mended, o.v, o.blind, o.role, o.task) = (T_GIVE, 16.0, false, true, V2::ZERO, false, 0, 0);
        let p = o.p;
        self.say(p, SAY_GIVE);
        self.emit(EV_CLANG, p, 0.2, V2::ZERO, 0.0, 0.0);
    }
    /// Somebody with their hands up within reach.
    pub fn giver(&self) -> usize {
        let me = self.pl.p;
        (0..MAX_ENEMIES).filter(|&i| { let e = &self.en[i]; e.live && e.state == T_GIVE && (e.p - me).len() < 2.4 && self.los(me, e.p, LOW + 0.05, 0.0) }).min_by(|&a, &b| (self.en[a].p - me).len2().total_cmp(&(self.en[b].p - me).len2())).unwrap_or(usize::MAX)
    }
    /// Taken along if there is room in the squad. Otherwise let go, for what
    /// they know about the place.
    pub fn accept(&mut self, i: usize) {
        let e = self.en[i];
        self.recon.clue = (self.recon.clue + 1) % CLUES;
        self.say(e.p, SAY_CLUE + self.recon.clue);
        if !self.site.on && self.mates[..MAX_MATES].iter().any(|m| !m.live) { self.pl.turners += 1; self.turn(i); return }
        self.en[i].live = false;
        self.score += STATS[e.kind as usize].score * 2;
        if self.site.on { return }
        let q = self.prize();
        for c in self.cells_near(q, 2.0) { if (Self::centre(c) - q).len() < 1.6 { self.known[c] = true; self.last[c] = self.t } }
        self.report(e.p, RC_ROUTE);
    }

    pub fn step_recon(&mut self, dt: f32) {
        self.step_drone(dt);
        self.step_mines(dt);
        self.step_giving(dt);
        if self.recon.on {
            self.recon.again -= dt;
            // There, or on to the next thing if somebody has seen it.
            let there = (self.recon.goal - self.pl.p).len() < 1.6;
            if self.recon.again <= 0.0 || there { let old = self.recon.goal; self.suggest(); if there && (self.recon.goal - old).len2() < 0.1 { self.recon.on = false } }
        }
    }
}
