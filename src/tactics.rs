// What soldiers do with their surroundings: boxes pushed into cover, and
// flashbangs, smoke and gas before they go in. The player throws the first two.

use crate::hunt::*;
use crate::math::*;
use crate::sim::*;
use crate::squad::*;

/// Pushing a crate to where it covers somebody.
pub const T_SHOVE: u8 = 18;

/// What a throw does when it lands; 0 is a grenade.
pub const FLASH: u8 = 1;
pub const SMOKE: u8 = 2;
pub const GAS: u8 = 3;
/// The mark of a flash and of a cloud in an `EV_BLAST`, in place of an owner.
pub const BLAST_FLASH: f32 = 8.0;
pub const BLAST_CLOUD: f32 = 9.0;

/// What is called out, after the names of the rooms.
pub const SAY_BOX: u8 = 44;
pub const SAY_FLASH: u8 = 45;
pub const SAY_SMOKE: u8 = 46;
pub const SAY_GAS: u8 = 47;
pub const SAY_IN: u8 = 48;
pub const SAY_EYES: u8 = 49;
pub const SAY_SHUT: u8 = 50;

pub const MAX_CLOUDS: usize = 26;
const FLASH_REACH: f32 = 10.0;
/// Seconds of blindness from a flash in the face.
pub const BLIND: f32 = 2.6;
const TICK: f32 = 0.4;
const SHOVE: f32 = 1.6;

#[derive(Clone, Copy)]
pub struct Cloud { pub live: bool, pub p: V2, pub t: f32, pub gas: bool,
    /// Off something that burns, how large and for how long: `blaze`.
    pub haze: bool, pub size: f32, pub long: f32,
    /// From white to black: only the dark kind chokes.
    pub soot: f32 }
pub const CLOUD0: Cloud = Cloud { live: false, p: V2::ZERO, t: 0.0, gas: false, haze: false, size: 0.0, long: 0.0, soot: 0.0 };
impl Cloud {
    pub fn life(&self) -> f32 { if self.haze { self.long } else if self.gas { 7.0 } else { 15.0 } }
    /// Grows for a second, thins out over the last two.
    pub fn r(&self) -> f32 { let r = if self.haze { self.size * (0.7 + 0.5 * self.t / self.long.max(0.1)) } else if self.gas { 2.7 } else { 3.9 }; r * (self.t / 1.3).min(1.0).sqrt() * ((self.life() - self.t) / 2.0).clamp(0.0, 1.0).sqrt() }
}
#[derive(Clone, Copy)]
pub struct Tactics { pub clouds: [Cloud; MAX_CLOUDS],
    /// Seconds until the next crate, the next flash, and from a throw until
    /// they go in.
    box_t: f32, flash_t: f32, storm: f32, gas_t: f32 }
pub const TACTICS0: Tactics = Tactics { clouds: [CLOUD0; MAX_CLOUDS], box_t: 0.0, flash_t: 3.0, storm: 0.0, gas_t: 0.0 };

impl World {
    // ---- smoke and flashes ------------------------------------------------

    /// `los` for eyes: smoke is in the way as well.
    pub fn sight(&self, a: V2, b: V2, z: f32, pad: f32) -> bool { self.clear_air(a, b) && self.los(a, b, z, pad) }
    pub(crate) fn clear_air(&self, a: V2, b: V2) -> bool {
        let d = b - a;
        let l = d.len();
        if l < 1.4 { return true }
        !self.tactics.clouds.iter().any(|c| c.live && {
            let k = ((c.p - a).dot(d) / (l * l)).clamp(0.0, 1.0);
            (a + d * k - c.p).len() < c.r() * 0.8
        })
    }
    /// A throw that is not a grenade.
    pub fn toss(&mut self, from: V2, z: f32, to: V2, time: f32, kind: u8, owner: u8) {
        self.throw(from, z, to, time, 1.2, 0.0, owner, 0, false);
        if let Some(b) = self.bombs.iter_mut().find(|b| b.live && b.t == 0.0 && b.target == to) { b.kind = kind }
    }
    pub fn go_off(&mut self, p: V2, kind: u8, owner: u8) {
        if kind != FLASH {
            let k = (0..MAX_CLOUDS).max_by(|&a, &b| { let age = |k: usize| { let c = &self.tactics.clouds[k]; if !c.live { 99.0 } else if c.haze { 50.0 + c.t } else { c.t } }; age(a).total_cmp(&age(b)) }).unwrap_or(0);
            self.tactics.clouds[k] = Cloud { live: true, p, gas: kind == GAS, ..CLOUD0 };
            self.emit(EV_BLAST, p, 0.2, V2::ZERO, 1.0, BLAST_CLOUD);
            return;
        }
        self.emit(EV_BLAST, p, 0.3, V2::ZERO, 3.0, BLAST_FLASH);
        self.noise(p, 12.0);
        // Nobody is blinded behind a wall, nor low behind a crate, and less
        // with their back to it.
        let me = self.pl.p;
        let d = p - me;
        if self.pl.alive && d.len() < FLASH_REACH && self.los(p, me, self.eye(), 0.0) {
            let k = Self::glare(d, self.pl.face);
            self.pl.blind = self.pl.blind.max(BLIND * k);
            if k > 0.5 { self.pl.focus = 0.0 }
        }
        // The second human in co-op is blinded the same way, by their own place and sight.
        if self.remote.on {
            let g = self.mates[crate::coop::SLOT];
            if g.live && g.down <= 0.0 { self.remote.blind = self.remote.blind.max(self.flash_blind(p, g.p, from_angle(g.face), CHEST)) }
        }
        if owner != OWN_PLAYER { return }
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            let d = p - e.p;
            if !e.live || !e.foe || e.spawn > 0.0 || matches!(e.kind, BOSS | TURRET | DUMMY) || d.len() > FLASH_REACH || !self.los(p, e.p, if e.state == T_HIDE { 0.6 } else { CHEST }, 0.0) { continue }
            let k = Self::glare(d, from_angle(e.face));
            self.en[i].stun = self.en[i].stun.max(3.0 * k);
            if k > 0.4 && human(e.kind) { self.en[i].spot = 0.0; self.say(e.p, SAY_EYES) }
        }
    }
    /// Seconds of blindness a flash at `at` gives whoever stands at `who` looking
    /// along `face` with eyes at height `eye`: none behind a wall or a crate.
    pub fn flash_blind(&self, at: V2, who: V2, face: V2, eye: f32) -> f32 {
        let d = at - who;
        if d.len() >= FLASH_REACH || !self.los(at, who, eye, 0.0) { return 0.0 }
        BLIND * Self::glare(d, face)
    }
    /// How much of a flash gets into the eyes: by the distance, and by where
    /// they look.
    fn glare(d: V2, face: V2) -> f32 {
        let near = 1.0 - ((d.len() - 4.0) / (FLASH_REACH - 4.0)).clamp(0.0, 1.0) * 0.7;
        near * (0.18 + 0.82 * ((d.norm().dot(face) + 0.35) / 0.6).clamp(0.0, 1.0))
    }
    pub fn step_tactics(&mut self, dt: f32) {
        self.pl.blind = (self.pl.blind - dt).max(0.0);
        let mut choke = false;
        for k in 0..MAX_CLOUDS {
            // What is thrown is heavier and stays longer where it is.
            let c = self.tactics.clouds[k];
            if c.live { self.tactics.clouds[k].p += self.wind_at(c.p) * (dt * if c.haze { 1.0 } else { 0.15 }) }
        }
        for c in self.tactics.clouds.iter_mut().filter(|c| c.live) {
            c.t += dt;
            if c.t > c.life() { c.live = false }
            choke |= c.gas && c.t > 0.5 && (c.p - self.pl.p).len() < c.r() * 0.85;
        }
        // Gas: out of it within a second and a half, or it hurts.
        let choke = choke && !self.masked();
        let g = &mut self.tactics.gas_t;
        *g = if choke { *g + dt } else { (*g - dt).max(0.0) };
        if *g > 1.5 { *g = 0.7; self.by = BY_GAS; self.nick(V2::ZERO, 0.34) }
    }

    // ---- going in ----------------------------------------------------------

    /// They know where the player went to ground and nobody sees them. Nobody
    /// runs in: first something goes over, then those who flank go in at once.
    pub fn storm_in(&mut self, t: f32) { self.tactics.storm = t; self.tactics.flash_t = 15.0; self.squad.flush = self.squad.flush.max(6.0) }
    pub fn go_in(&mut self, who: &[usize], at: V2, fresh: f32) {
        let t = &mut self.tactics;
        t.flash_t -= TICK;
        if t.storm > 0.0 {
            t.storm -= TICK;
            if t.storm > 0.0 { return }
            let mut first = None;
            for &i in who {
                let e = &mut self.en[i];
                if e.kind == GUARD || e.task == TASK_COVER || (e.p - at).len() > 13.0 || matches!(e.state, T_AIM | T_FIRE | T_SHOVE | crate::wits::T_STACK | crate::wits::T_DRAG) { continue }
                (e.state, e.fear, e.cd, e.role) = (T_PICK, e.fear * 0.3, 0.0, R_PUSH);
                first = first.or(Some(e.p));
            }
            if let Some(p) = first { self.say(p, SAY_IN) }
            return;
        }
        if self.wave < 2 || who.len() < 2 || t.flash_t > 0.0 || !(1.2..10.0).contains(&fresh) { return }
        let fit = |w: &World, i: usize| { let e = &w.en[i]; let l = (e.p - at).len(); l > 3.5 && l < 10.0 && !matches!(e.kind, CHARGER | WARDEN | SPITTER) && !matches!(e.state, T_AIM | T_FIRE | T_SHOVE) && w.los(e.p, at, HIGH - 0.1, 0.0) };
        let Some(&i) = who.iter().find(|&&i| fit(self, i)) else { return };
        let r = self.rng.f();
        let kind = if self.wave >= 7 && r < 0.25 { GAS } else if self.wave >= 4 && r < 0.5 { SMOKE } else { FLASH };
        self.tactics.flash_t = 15.0;
        self.tactics.storm = 1.5;
        self.squad.flush = self.squad.flush.max(6.0);
        let from = self.en[i].p;
        let to = if kind == SMOKE { at + (from - at).clamp_len(4.4) } else { at + self.rng.dir() * 0.8 };
        let to = self.lob_clamp(to);
        self.toss(from, 0.9, to, 1.15, kind, OWN_ENEMY);
        self.emit(EV_LOB, from, 0.9, to, 1.0, 0.0);
        self.say(from, match kind { FLASH => SAY_FLASH, SMOKE => SAY_SMOKE, _ => SAY_GAS });
        self.emit(EV_ORDER, from, 1.2, V2::ZERO, self.en[i].kind as f32, 1.0);
    }

    // ---- boxes -------------------------------------------------------------

    /// They have heard that the player is coming, but do not see them yet: a
    /// crate goes where it covers whoever pushes it.
    pub fn fortify(&mut self) {
        self.tactics.box_t -= TICK;
        if self.tactics.box_t > 0.0 || self.wave < 2 { return }
        self.tactics.box_t = 0.8;
        if self.en.iter().filter(|e| e.live && e.state == T_SHOVE).count() >= 2 { return }
        let Some(at) = self.en.iter().filter(|e| e.live && e.foe && human(e.kind) && e.info < FORGET).min_by(|a, b| a.info.total_cmp(&b.info)).map(|e| e.last) else { return };
        let mut best = (6.0f32, 0usize, 0usize, V2::ZERO);
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || e.spawn > 0.0 || !matches!(e.kind, DRIFTER | SPLITTER | GUARD) || e.wound || e.shown || e.info < 1.5 || e.fear > e.nerve || matches!(e.role, R_PUSH | R_HUNT | R_SNEAK) || matches!(e.state, T_AIM | T_FIRE | T_SNEAK | T_STAB | T_FETCH | T_SHOVE | T_GIVE | T_HURT | crate::watch::T_CALL) || (e.p - at).len() < 5.0 { continue }
            for k in 0..self.top.min(256) {
                let c = self.cover[k];
                let l = (c.p - e.p).len();
                if !c.live || c.surf != Surf::Crate || (c.hx - c.hy).abs() > 0.1 || l > 6.5 || (c.p - at).len() < 6.0 { continue }
                let toward = (at - c.p).norm();
                for turn in [0.0, 0.5, -0.5, 0.9, -0.9] { for run in [1.0f32, 2.0, 3.2] {
                    let to = c.p + toward.rot(turn) * run;
                    let score = l * 0.5 + run * 0.5 + turn.abs() + self.lonely(k, to);
                    if score < best.0 && (e.kind != GUARD || (to - self.portal.p).len() < 5.5) && self.slides(k, to) { best = (score, i, k, to) }
                } }
            }
        }
        let (score, i, k, to) = best;
        if score >= 6.0 { return }
        // Never so that it closes a way.
        let was = self.cover[k].p;
        let before = self.shut_in();
        self.cover[k].p = to;
        let after = self.shut_in();
        self.cover[k].p = was;
        self.map_walls();
        if after > before { return }
        let e = &mut self.en[i];
        (e.state, e.n, e.goal, e.t, e.way_t) = (T_SHOVE, k as u8, to, 9.0, 0.0);
        let p = e.p;
        self.tactics.box_t = 4.0;
        self.say(p, SAY_BOX);
    }
    /// A box next to other cover makes a wall, one alone is only a box.
    fn lonely(&self, k: usize, to: V2) -> f32 {
        if self.cover[..self.top].iter().enumerate().any(|(j, o)| j != k && o.live && o.surf == Surf::Crate && (0.9..1.6).contains(&(o.p - to).len())) { -1.5 } else { 0.0 }
    }
    /// Room all the way for crate `k`, and no door where it stops.
    fn slides(&self, k: usize, to: V2) -> bool {
        let c = &self.cover[k];
        let d = to - c.p;
        let n = (d.len() / 0.4).ceil().max(1.0) as i32;
        if to.x.abs() + c.hx > self.hw || to.y.abs() + c.hy > self.hh || self.half_cover(to, to + d.norm() * 3.0).is_some_and(|j| j != k) { return false }
        if self.cover[..self.top].iter().any(|o| o.live && o.door() && (o.p - to).len() < 2.0) || (to - self.portal.p).len() < 1.8 || (to - self.pl.p).len() < 2.0 { return false }
        (1..=n).all(|s| self.room_for(k, c.p + d * (s as f32 / n as f32)))
    }
    fn room_for(&self, k: usize, p: V2) -> bool {
        let c = &self.cover[k];
        !self.cover[..self.top].iter().enumerate().any(|(j, o)| j != k && o.live && (p.x - o.p.x).abs() < c.hx + o.hx + 0.02 && (p.y - o.p.y).abs() < c.hy + o.hy + 0.02)
            && !self.barrels.iter().any(|b| b.live && (b.p.x - p.x).abs() < c.hx + 0.45 && (b.p.y - p.y).abs() < c.hy + 0.45)
            && (self.pl.p - p).len() > 1.0
    }
    pub fn think_shove(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let k = e.n as usize;
        let c = self.cover[k];
        let speed = STATS[e.kind as usize].speed;
        let left = e.goal - c.p;
        let stop = |w: &mut World, s: u8| { let o = &mut w.en[i]; (o.state, o.n, o.goal, o.peek, o.t, o.way_t) = (s, 3, e.p, e.p, 0.8, 0.0) };
        if !c.live || c.surf != Surf::Crate || e.t <= 0.0 || e.info < 0.3 && (self.pl.p - e.p).len() < 7.0 { stop(self, T_PICK); return V2::ZERO }
        if left.len() < 0.06 {
            // Built to be held.
            if e.kind != GUARD { self.en[i].post = Some(e.p) }
            stop(self, T_HIDE);
            return V2::ZERO;
        }
        let dir = left.norm();
        self.en[i].face = e.face + wrap_angle(dir.angle() - e.face).clamp(-8.0 * dt, 8.0 * dt);
        let behind = c.p - dir * (c.hx * if dir.x.abs().max(dir.y.abs()) > 0.9 { 1.0 } else { 1.25 } + e.r + 0.06);
        let d = behind - e.p;
        if d.len() > 0.3 {
            if d.len() < 1.2 && self.walkable(e.p, behind, 0.2) { return d.norm() * speed }
            // Round the crate, not through it.
            let side = (e.p - c.p).norm();
            if (e.p - c.p).len() < 1.5 { let t = side.perp() * if side.perp().dot(-dir) >= 0.0 { 1.0 } else { -1.0 }; return (t + side * 0.35).norm() * speed }
            let near = self.open_near(behind);
            return self.walk(i, near) * (speed * 1.1);
        }
        let p = c.p + dir * (SHOVE * dt).min(left.len());
        if !self.room_for(k, p) { stop(self, T_HIDE); return V2::ZERO }
        self.cover[k].p = p;
        if (e.t * 3.0).floor() != ((e.t - dt) * 3.0).floor() { self.grid_t = 0.0; self.emit(EV_STEP, p, 0.2, V2::ZERO, (1.0 - (p - self.pl.p).len() / 14.0).max(0.0), 1.0) }
        dir * SHOVE + d * 3.0
    }
}
