// What a weapon asks of itself. The laser gun fires in bursts, gets hot, beeps,
// and may take its battery and its owner with it. With the Hunter core it looks
// for several targets first and then serves them one after the other.
use crate::forge::*;
use crate::math::*;
use crate::sim::*;

/// The heat of one beam, and how much goes in a second.
const HEAT: f32 = 0.1;
const COOL: f32 = 0.3;
/// From here on it beeps, and from 1 on every beam may be the last.
pub const WARM: f32 = 0.65;
pub const MOST_LOCKS: usize = 4;
const LOCK_FAR: f32 = 17.0;

impl World {
    pub fn cool(&mut self, dt: f32) {
        let rate = COOL * (1.0 + 0.35 * self.mods[LASER_GUN].lv[MAGAZINE] as f32);
        let hot = self.pl.heat;
        self.pl.heat = (hot - rate * dt).max(0.0);
        if hot <= WARM || self.pl.weapon != LASER_GUN { return }
        self.pl.beep -= dt;
        if self.pl.beep <= 0.0 {
            let k = ((hot - WARM) / (1.0 - WARM)).min(1.4);
            self.pl.beep = 0.42;
            self.emit(EV_HEAT, self.pl.p, 0.8, V2::ZERO, k, 0.0);
        }
    }
    /// Whether a beam leaves the gun now, with `cmd` turned to where it goes.
    pub fn laser_trigger(&mut self, cmd: &mut Cmd, dt: f32) -> bool {
        let fit = self.mods[LASER_GUN];
        if self.pl.volley > 0 { return self.volley(cmd) }
        if (fit.core == HUNTER || self.pl.trial) && self.pl.salvo == 0 && self.pl.gun_cd <= 0.0 && self.look_for(cmd, dt) { return false }
        let held = cmd.gun && cmd.aim.len2() > 0.01;
        if self.pl.gun_cd > 0.0 || !held && self.pl.salvo == 0 { return false }
        if self.pl.salvo == 0 { self.pl.salvo = 3 + fit.lv[ACTION] }
        if !held { cmd.aim = self.pl.face }
        self.pl.salvo -= 1;
        // A burst, and a breath.
        self.pl.gun_cd = if self.pl.salvo == 0 { 0.42 * (1.0 - 0.13 * fit.lv[ACTION] as f32) } else { 0.075 };
        true
    }
    /// Hunting: every quarter of a second one more is marked. True while it looks.
    fn look_for(&mut self, cmd: &Cmd, dt: f32) -> bool {
        let n = self.pl.lock_n as usize;
        if !cmd.gun {
            self.pl.lock_t = 0.0;
            if n > 0 { self.pl.volley = n as u8 * 3; return true }
            return false;
        }
        self.pl.lock_t += dt;
        if self.pl.lock_t < 0.24 { return true }
        self.pl.lock_t = 0.0;
        let me = self.pl.p;
        let aim = if cmd.aim.len2() > 0.01 { cmd.aim.norm() } else { self.pl.face };
        let mut best = (0.45f32, None);
        for e in self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE && e.kind != DUMMY || e.live && e.kind == DUMMY && (self.lab || self.range.on)) {
            let d = e.p - me;
            let score = d.norm().dot(aim) - d.len() * 0.012;
            if score > best.0 && d.len() < LOCK_FAR && !self.pl.locks[..n].contains(&e.id) && !Self::blocked(e, d.norm()) && self.sight(me, e.p, CHEST, 0.0) { best = (score, Some(e.id)) }
        }
        let Some(id) = best.1 else {
            // Nobody else: fire at those it has, or like any other.
            if n > 0 { self.pl.volley = n as u8 * 3; return true }
            return false;
        };
        self.pl.locks[n] = id;
        self.pl.lock_n += 1;
        self.emit(EV_LOCK, me, 0.8, V2::ZERO, n as f32, 0.0);
        if self.pl.lock_n as usize == MOST_LOCKS { self.pl.volley = MOST_LOCKS as u8 * 3 }
        true
    }
    fn volley(&mut self, cmd: &mut Cmd) -> bool {
        while self.pl.volley > 0 {
            let k = (self.pl.volley as usize - 1) / 3;
            let me = self.pl.p;
            let at = self.by_id(self.pl.locks[k]).map(|j| self.en[j].p).filter(|q| self.los(me, *q, CHEST, 0.0));
            let Some(q) = at else { self.pl.volley = k as u8 * 3; continue };
            if self.pl.gun_cd > 0.0 { return false }
            self.pl.volley -= 1;
            cmd.aim = (q - me).norm();
            let last = self.pl.volley == 0;
            if last { self.pl.lock_n = 0 }
            self.pl.gun_cd = if last { 0.8 } else { 0.055 };
            return true;
        }
        (self.pl.lock_n, self.pl.gun_cd) = (0, 0.3);
        false
    }
    /// After each beam.
    pub fn heat_up(&mut self) {
        self.pl.heat += HEAT * (1.0 - 0.13 * self.mods[LASER_GUN].lv[MAGAZINE] as f32) * (1.0 - 0.1 * self.mods[LASER_GUN].lv[ACTION] as f32) * if self.pl.lock_n > 0 { 0.6 } else { 1.0 };
        let over = self.pl.heat - 1.0;
        if over < 0.0 || self.rng.f() > 0.08 + over * 0.9 { return }
        // The battery goes.
        let (p, face) = (self.pl.p, self.pl.face);
        (self.pl.heat, self.pl.mag, self.pl.salvo, self.pl.volley, self.pl.lock_n) = (0.0, 0, 0, 0, 0);
        self.pl.gun_cd = 0.8;
        self.emit(EV_BLAST, p + face * 0.4, 0.8, V2::ZERO, 1.5, OWN_BARREL as f32);
        self.noise(p, 12.0);
        self.pl.v -= face * 9.0;
        self.pl.slide = 0.4;
        self.pl.focus = 0.0;
        let at = p + face * 0.9;
        if self.rng.f() < 0.5 { self.ignite(at, 5.0) }
        self.by = BY_BLAST;
        self.hurt_player(1, face * -1.0);
    }
}
