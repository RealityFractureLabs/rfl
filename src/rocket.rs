// What flies slowly enough to be seen: the bazooka's rocket, which goes off on
// the first thing it meets, and the shells of the grenade launcher.
use crate::math::*;
use crate::sim::*;
use crate::tactics::{FLASH, SMOKE};

pub const MAX_ROCKETS: usize = 10;
const SPEED: f32 = 21.0;

/// What the grenade launcher is loaded with, and the rocket.
pub const IMPACT: u8 = 0;
pub const BOUNCER: u8 = 1;
pub const SMOKER: u8 = 2;
pub const FLASHER: u8 = 3;
pub const ROCKET: u8 = 9;
pub const ROUNDS: [&str; 4] = ["Impact", "Bouncing", "Smoke", "Flash"];
pub const ROUND_COL: [u32; 4] = [0xffb040, 0xff6a5a, 0xb8c4d0, 0xf4faff];
const SHELL: f32 = 20.0;
const FALL: f32 = 13.0;

#[derive(Clone, Copy)]
pub struct Rocket { pub live: bool, pub p: V2, pub v: V2, pub z: f32, pub vz: f32, pub kind: u8, life: f32, puff: f32,
    /// Fired by whoever is being played.
    mine: bool }
pub const ROCKET0: Rocket = Rocket { live: false, p: V2::ZERO, v: V2::ZERO, z: 0.0, vz: 0.0, kind: ROCKET, life: 0.0, puff: 0.0, mine: false };

impl World {
    pub fn launch(&mut self, from: V2, dir: V2, z: f32, mine: bool) {
        let p = from + dir * 0.7;
        if let Some(r) = self.rockets.iter_mut().find(|r| !r.live) { *r = Rocket { live: true, p, v: dir * SPEED * 0.55, z, life: 2.2, mine, ..ROCKET0 } }
    }
    /// A shell in a low arc that comes down `far` metres off.
    pub fn shell(&mut self, from: V2, dir: V2, far: f32, kind: u8, mine: bool) {
        let t = (far / SHELL).max(0.12);
        let r = Rocket { live: true, p: from + dir * 0.55, v: dir * SHELL, z: 0.95, vz: 0.5 * FALL * t - 0.6 / t.max(0.3), kind, life: if kind == BOUNCER { 1.5 } else { 3.0 }, puff: 0.0, mine };
        if let Some(o) = self.rockets.iter_mut().find(|r| !r.live) { *o = r }
        self.emit(EV_LOB, from, 0.8, dir, 0.0, 4.0);
    }
    /// How far off the first one is that the launcher points at.
    pub fn shell_range(&self, me: V2, dir: V2) -> f32 {
        self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE).filter_map(|e| { let d = e.p - me; (d.len() < 17.0 && d.norm().dot(dir) > 0.97 && self.sight(me, e.p, HIGH - 0.1, 0.0)).then_some(d.len()) }).fold(99.0, f32::min).min(if self.site.on { 13.0 } else { 9.0 }).max(2.0)
    }
    pub fn step_rockets(&mut self, dt: f32) {
        for i in 0..MAX_ROCKETS {
            let mut r = self.rockets[i];
            if !r.live { continue }
            r.life -= dt;
            let shell = r.kind != ROCKET;
            let mut hit = r.life <= 0.0;
            r.puff -= dt;
            if shell {
                r.vz -= FALL * dt;
                r.z += r.vz * dt;
                if r.puff <= 0.0 { r.puff = 0.05; self.emit(EV_LOB, r.p, r.z, r.v.norm(), 1.0, 3.0) }
                if r.z <= 0.05 {
                    r.z = 0.05;
                    if r.kind == BOUNCER { r.vz = r.vz.abs() * 0.5; r.v = r.v * 0.7; if r.vz > 0.8 { self.emit(EV_BOUNCE, r.p, 0.0, V2::ZERO, 0.0, 0.0) } } else { hit = true }
                }
            } else {
                // The motor takes hold after it has left the tube.
                r.v = r.v.norm() * (r.v.len() + 40.0 * dt).min(SPEED * 1.3);
                if r.puff <= 0.0 { r.puff = 0.03; self.emit(EV_LOB, r.p, r.z, r.v.norm(), 0.0, 3.0) }
            }
            r.p += r.v * dt;
            let mut q = r.p;
            if let Some((n, _)) = self.push_out(&mut q, 0.12, r.z) {
                if r.kind == BOUNCER {
                    let vn = r.v.dot(n);
                    if vn < 0.0 { r.v = (r.v - n * (vn * 1.7)) * 0.85; self.emit(EV_BOUNCE, q, r.z, V2::ZERO, 0.0, 0.0) }
                    r.p = q;
                } else { hit = true }
            }
            hit |= self.en.iter().any(|e| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE && (e.p - r.p).len() < e.r + 0.2 && r.z < e.z + 1.7);
            hit |= self.swarm.n > 0 && r.z < 0.9 && self.nearest_bug(r.p, 0.5, None).is_some();
            if hit {
                r.live = false;
                let (radius, m) = (self.tune[crate::tune::BLAST_RADIUS], 1.0 + 0.2 * self.load.c(crate::perks::BIG_BOOM));
                let p = r.p - r.v.norm() * 0.15;
                let b = Blast { live: true, t: 0.0, p, z: r.z.min(0.5), r: radius * 1.15, dmg: 95.0 * m, owner: OWN_PLAYER, big: true, shock: if r.mine { 1 } else { 2 } };
                match r.kind {
                    SMOKER => self.go_off(p, SMOKE, OWN_PLAYER),
                    FLASHER => self.go_off(p, FLASH, OWN_PLAYER),
                    k => {
                        if k == ROCKET { self.blast_burns(p, radius) } else { self.haze(p, 1.4, 5.0, 0.15) }
                        let b = if k == ROCKET { b } else { Blast { r: radius * 0.78, dmg: self.shell_dmg(m), big: false, shock: 0, ..b } };
                        if let Some(o) = self.blasts.iter_mut().find(|b| !b.live) { *o = b }
                    }
                }
            }
            self.rockets[i] = r;
        }
    }
    fn shell_dmg(&self, m: f32) -> f32 { crate::knobs::gun(LAUNCHER).dmg * self.mods[LAUNCHER].dmg() * m }
}
