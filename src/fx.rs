// Presentation effects: particles, rings, sparks, damage digits, floor light
// and tile ripples. Reads simulation events and never writes back.
use crate::math::*;
use crate::mesh::*;
use crate::sim::*;

pub const MAX_P: usize = 420;
pub const MAX_LIGHTS: usize = 24;
pub const MAX_WAVES: usize = 6;

#[derive(Clone, Copy)]
pub struct Part { pub p: P3, pub v: P3, pub life: f32, pub max: f32, pub size: f32, pub col: u32, pub kind: u8 }
#[derive(Clone, Copy)]
pub struct Ring { pub p: V2, pub z: f32, pub t: f32, pub max: f32, pub r: f32, pub w: f32, pub col: u32 }
#[derive(Clone, Copy)]
pub struct Num { pub p: V2, pub z: f32, pub t: f32, pub v: u32, pub col: u32, pub s: f32 }
#[derive(Clone, Copy)]
pub struct Bolt { pub a: V2, pub b: V2, pub t: f32, pub seed: u32 }
#[derive(Clone, Copy)]
pub struct Light { pub p: V2, pub t: f32, pub max: f32, pub r: f32, pub k: f32, pub col: u32 }
#[derive(Clone, Copy)]
pub struct Wave { pub p: V2, pub t: f32, pub a: f32 }

/// Directions the pressure wave is traced along.
pub const RAYS: usize = 32;
#[derive(Clone, Copy)]
pub struct Shock { pub p: V2, pub t: f32, pub r: f32, pub reach: [f32; RAYS] }

/// Blood on the floor. It stays until the next level.
#[derive(Clone, Copy)]
pub struct Stain { pub p: V2, pub r: f32, pub col: u32, pub t: f32, pub seed: u32 }
pub const MAX_STAINS: usize = 90;

#[derive(Clone, Copy)]
pub struct Beam { pub a: V2, pub b: V2, pub t: f32, pub max: f32, pub col: u32 }

pub struct Fx {
    pub beams: [Beam; 14],
    pub stains: [Stain; MAX_STAINS],
    pub stain_n: usize,
    /// The camera is thrown the way the gun kicks.
    pub push: V2,
    pub shocks: [Shock; 5],
    pub part: [Part; MAX_P], pub next: usize, pub rings: [Ring; 20], pub nums: [Num; 20], pub bolts: [Bolt; 14],
    pub lights: [Light; 12], pub waves: [Wave; MAX_WAVES], pub rng: Rng, pub shake: f32, pub shake_t: f32, pub hurt: f32,
    pub flash: f32, pub density: f32,
}
const NP: Part = Part { p: [0.0; 3], v: [0.0; 3], life: 0.0, max: 1.0, size: 0.0, col: 0, kind: 0 };
pub const AMBER: u32 = 0xffdf79;
pub const MINT: u32 = 0x76e8b3;
pub const KIND_COL: [u32; KINDS] = [0xff6b5e, 0xc58bff, 0xff8a3d, 0x5ec8ff, 0xf2c14e, 0xff5fa2, 0xff9d8f, 0xff4664, 0xb9c4cc, 0xffd34d, 0x20222e, 0xeef6f4, 0x6a4a9c, 0x8a2436, 0x2f9468, 0x6a1638, 0x66728c];
/// Nobody here bleeds red.
pub const BLOOD: [u32; KINDS] = [0x8b3dff, 0x3a6bff, 0xc93dff, 0x20c4f0, 0x5a4bff, 0xb04dff, 0x9dff3a, 0xff4664, 0xb9c4cc, 0x6a5bff, 0x2b46e0, 0xb98cff, 0xff3dd0, 0x7dff2f, 0xffd23a, 0xff7a1e, 0xffe08a];

/// Disc colour by heat, shared by the disc, its trail, light and numbers.
pub fn heat_col(banks: i32) -> u32 { [AMBER, 0xffb03a, 0xff7a35, 0xff4a6a, 0xff62e0, 0xa9f1ff][banks.clamp(0, 5) as usize] }

impl Fx {
    pub const fn new() -> Fx {
        Fx {
            beams: [Beam { a: V2::ZERO, b: V2::ZERO, t: 9.0, max: 0.26, col: 0 }; 14],
            stains: [Stain { p: V2::ZERO, r: 0.0, col: 0, t: 0.0, seed: 0 }; MAX_STAINS], stain_n: 0, push: V2::ZERO,
            shocks: [Shock { p: V2::ZERO, t: 9.0, r: 0.0, reach: [0.0; RAYS] }; 5],
            part: [NP; MAX_P], next: 0, rings: [Ring { p: V2::ZERO, z: 0.0, t: 9.0, max: 1.0, r: 0.0, w: 0.0, col: 0 }; 20],
            nums: [Num { p: V2::ZERO, z: 0.0, t: 9.0, v: 0, col: 0, s: 1.0 }; 20], bolts: [Bolt { a: V2::ZERO, b: V2::ZERO, t: 9.0, seed: 0 }; 14],
            lights: [Light { p: V2::ZERO, t: 9.0, max: 1.0, r: 0.0, k: 0.0, col: 0 }; 12], waves: [Wave { p: V2::ZERO, t: 9.0, a: 0.0 }; MAX_WAVES],
            rng: Rng::new(77), shake: 0.0, shake_t: 0.0, hurt: 0.0, flash: 0.0, density: 1.0,
        }
    }
    pub fn busy(&self) -> bool { self.part.iter().any(|p| p.life > 0.0) || self.shake > 0.01 }
    fn spray(&mut self, n: usize, p: V2, z: f32, dir: V2, spread: f32, speed: f32, life: f32, size: f32, col: u32, kind: u8) {
        let n = (n as f32 * self.density).round() as usize;
        for _ in 0..n {
            let d = if dir == V2::ZERO { self.rng.dir() } else { let a = self.rng.range(-spread, spread); dir.norm().rot(a) };
            let s = speed * self.rng.range(0.25, 1.0);
            let l = life * self.rng.range(0.5, 1.0);
            let up = self.rng.range(0.5, 5.0) * speed * 0.12;
            self.part[self.next] = Part { p: [p.x, z, p.y], v: [d.x * s, up, d.y * s], life: l, max: l, size: size * self.rng.range(0.6, 1.2), col, kind };
            self.next = (self.next + 1) % MAX_P;
        }
    }
    fn ring(&mut self, p: V2, z: f32, r: f32, max: f32, w: f32, col: u32) {
        let i = oldest(&self.rings, |r| r.t / r.max);
        self.rings[i] = Ring { p, z, t: 0.0, max, r, w, col };
    }
    fn light(&mut self, p: V2, max: f32, r: f32, k: f32, col: u32) {
        let i = oldest(&self.lights, |l| l.t / l.max);
        self.lights[i] = Light { p, t: 0.0, max, r, k, col };
    }
    fn num(&mut self, p: V2, z: f32, v: f32, col: u32, s: f32) {
        let i = oldest(&self.nums, |n| n.t);
        let j = self.rng.range(-0.25, 0.25);
        self.nums[i] = Num { p: p + v2(j, 0.0), z, t: 0.0, v: v.round().max(1.0) as u32, col, s };
    }
    fn stain(&mut self, p: V2, r: f32, col: u32) {
        let seed = self.rng.next();
        self.stains[self.stain_n % MAX_STAINS] = Stain { p, r, col, t: 0.0, seed };
        self.stain_n += 1;
    }
    fn kick(&mut self, a: f32) { self.shake = (self.shake + a).min(1.0) }

    pub fn event(&mut self, e: &Ev) {
        match e.k {
            EV_SHOT => { self.spray(4, e.p + e.n * 0.5, 0.45, e.n, 0.5, 7.0, 0.16, 0.09, AMBER, 0); self.light(e.p, 0.12, 3.0, 0.5, AMBER) }
            EV_BANK => {
                let c = heat_col(e.a as i32);
                self.spray(5 + e.a as usize * 2, e.p, 0.45, e.n, 1.1, 8.0, 0.28, 0.08, c, 0);
                self.ring(e.p, 0.45, 0.5 + 0.12 * e.a, 0.2, 0.08, c);
                self.light(e.p, 0.22, 3.2 + 0.3 * e.a, 0.8, c);
                if e.b > 0.0 { self.kick(0.05) }
            }
            EV_HIT => {
                let c = if e.b > 0.0 { heat_col(e.b as i32) } else { 0xffffff };
                self.spray(4 + (e.a / 6.0).min(8.0) as usize, e.p, e.z, e.n, 0.8, 9.0, 0.26, 0.09, c, 0);
                // Machine gun hits come too fast for numbers.
                if e.a >= 9.0 { self.num(e.p, e.z + 0.5, e.a, c, (0.8 + e.a / 60.0).min(1.6)) }
                self.kick((e.a / 260.0).min(0.14));
            }
            EV_KILL => {
                let k = (e.a as usize).min(KINDS - 1);
                let big: f32 = if k == BOSS as usize { 5.0 } else { 1.0 };
                self.spray((14.0 * big) as usize, e.p, e.z, V2::ZERO, 0.0, 7.0 * big.sqrt(), 0.6, 0.17, KIND_COL[k], 1);
                self.spray(6, e.p, e.z, V2::ZERO, 0.0, 9.0, 0.3, 0.08, 0xffffff, 0);
                self.ring(e.p, 0.2, 1.1 * big, 0.3, 0.14, KIND_COL[k]);
                self.light(e.p, 0.35, 3.6 * big.sqrt(), 0.8, KIND_COL[k]);
                self.kick(0.07 * big);
                if big > 1.0 { self.wave(e.p, 1.4); self.flash = 0.35 }
            }
            EV_CLANG => { self.spray(7, e.p, 0.6, e.n, 0.7, 9.0, 0.2, 0.07, 0xfff3c4, 0); self.ring(e.p, 0.6, 0.6, 0.16, 0.07, 0xf2c14e) }
            // A flash is mostly light, smoke mostly a pop.
            EV_BLAST if e.b == crate::tactics::BLAST_FLASH => { self.spray(18, e.p, 0.4, V2::ZERO, 0.0, 11.0, 0.3, 0.12, 0xffffff, 0); self.light(e.p, 0.5, 15.0, 3.0, 0xffffff); self.ring(e.p, 0.4, 3.0, 0.22, 0.3, 0xffffff); self.kick(0.12) }
            EV_BLAST if e.b == crate::tactics::BLAST_CLOUD => self.spray(12, e.p, 0.3, V2::ZERO, 0.0, 3.5, 0.6, 0.35, 0xb8c0c8, 2),
            EV_BLAST => {
                let c = if e.b as u8 == OWN_ENEMY { 0xff5fa2 } else if e.b as u8 == OWN_BARREL { 0xff7a35 } else { 0xffc14d };
                self.spray(22, e.p, e.z + 0.2, V2::ZERO, 0.0, e.a * 4.2, 0.45, 0.22, c, 0);
                self.spray(8, e.p, e.z + 0.2, V2::ZERO, 0.0, e.a * 1.6, 0.8, 0.5, 0x4a5566, 2);
                self.light(e.p, 0.5, e.a * 2.4, 1.5, c);
                self.wave(e.p, (e.a / 2.7).min(1.3));
                self.kick(0.16 * e.a.min(3.5) / 2.7);
            }
            EV_LOB if e.b == 2.0 => {
                self.spray(16, e.p + e.n * 0.8, 0.7, e.n, 0.4, 8.0, 0.2, 0.14, AMBER, 0);
                self.spray(14, e.p - e.n * 0.6, 0.7, -e.n, 0.5, 5.0, 0.8, 0.4, 0x8a8f96, 2);
                self.light(e.p, 0.25, 6.0, 1.0, AMBER);
                self.kick(0.35);
            }
            EV_LOB if e.b == 4.0 => { self.spray(8, e.p + e.n * 0.7, 0.8, e.n, 0.4, 4.0, 0.5, 0.26, 0x9aa0a8, 2); self.spray(5, e.p + e.n * 0.7, 0.8, e.n, 0.3, 7.0, 0.12, 0.12, AMBER, 0); self.light(e.p, 0.12, 3.5, 0.6, AMBER); self.kick(0.16) }
            EV_LOB if e.b == 3.0 && e.a > 0.0 => self.spray(1, e.p, e.z, V2::ZERO, 0.0, 0.3, 0.5, 0.13, 0x9aa0a8, 2),
            EV_LOB if e.b == 3.0 => { self.spray(2, e.p - e.n * 0.3, e.z, -e.n, 0.4, 1.2, 0.7, 0.24, 0x9aa0a8, 2); self.spray(2, e.p - e.n * 0.3, e.z, -e.n, 0.3, 4.0, 0.14, 0.12, AMBER, 0); self.light(e.p, 0.07, 3.2, 0.6, AMBER) }
            EV_DASH => { self.spray(9, e.p, 0.25, -e.n, 0.5, 6.0, 0.3, 0.12, MINT, 0); self.light(e.p, 0.2, 2.6, 0.5, MINT) }
            EV_HURT => { self.hurt = 0.45; self.kick(0.42); self.spray(14, e.p, 0.4, V2::ZERO, 0.0, 8.0, 0.4, 0.12, 0xff4664, 0); self.ring(e.p, 0.3, 1.6, 0.3, 0.16, 0xff4664) }
            EV_CATCH => { self.ring(e.p, 0.4, 0.9, 0.24, 0.12, MINT); self.spray(6, e.p, 0.4, V2::ZERO, 0.0, 4.0, 0.3, 0.08, MINT, 0) }
            EV_FIZZLE => self.spray(4, e.p, e.z, V2::ZERO, 0.0, 2.5, 0.25, 0.08, if e.a > 0.0 { 0xff9ec4 } else { 0x8a8f86 }, 0),
            EV_SLAM => {
                self.spray(12, e.p, 0.4, e.n, 0.9, 8.0, 0.35, 0.12, 0xdfe8ee, 1);
                self.ring(e.p, 0.4, 1.1, 0.2, 0.18, 0xffffff);
                self.kick((0.06 + e.a / 260.0).min(0.2));
                self.wave(e.p, 0.35);
            }
            EV_ZAP => {
                let i = oldest(&self.bolts, |b| b.t);
                let seed = self.rng.next();
                self.bolts[i] = Bolt { a: e.p, b: e.n, t: 0.0, seed };
                self.light(e.n, 0.16, 2.6, 0.9, 0x8fe9ff);
            }
            EV_BREAK if e.a == 2.0 => { self.spray(14, e.p, 1.2, e.n, 1.2, 5.0, 0.5, 0.09, 0xffe9a8, 1); self.light(e.p, 0.16, 4.0, 0.9, 0xfff0c0) }
            EV_BREAK => self.spray(16, e.p, 0.5, V2::ZERO, 0.0, 6.0, 0.6, 0.2, 0xa98a63, 1),
            EV_SPAWN => self.ring(e.p, 0.06, 0.9, 0.5, 0.08, KIND_COL[(e.a as usize).min(KINDS - 1)]),
            EV_WAVE => { self.wave(e.p, 0.6); for s in self.stains.iter_mut() { s.r = 0.0 } }
            EV_CLEAR => { self.ring(e.p, 0.1, 9.0, 0.7, 0.3, MINT); self.light(e.p, 0.8, 9.0, 0.8, MINT) }
            EV_HEAL => { self.ring(e.p, 0.3, 1.2, 0.4, 0.12, 0xff7d9c); self.spray(8, e.p, 0.4, V2::ZERO, 0.0, 2.5, 0.6, 0.1, 0xff7d9c, 0) }
            EV_GIB => {
                // Bits that fly a good way, red mist, and what stays on the floor.
                let c = if e.a > 90.0 { MINT } else { KIND_COL[(e.a as usize).min(KINDS - 1)] };
                self.spray(16, e.p, 0.7, e.n, 1.5, 10.0, 1.1, 0.24, 0x9c1626, 1);
                self.spray(9, e.p, 0.7, e.n, 1.3, 8.0, 1.1, 0.3, c, 1);
                self.spray(14, e.p, 0.7, V2::ZERO, 0.0, 4.0, 0.7, 0.42, 0x7a1420, 2);
                for k in 0..5 { let at = e.p + e.n.rot((k as f32 - 2.0) * 0.55) * (0.5 + 0.45 * k as f32); self.stain(at, 0.3 + 0.12 * (k % 3) as f32, 0x7a0f1c) }
                self.kick(0.2);
            }
            EV_DEATH => { self.spray(40, e.p, 0.4, V2::ZERO, 0.0, 11.0, 1.0, 0.16, MINT, 1); self.ring(e.p, 0.2, 5.0, 0.6, 0.4, MINT); self.kick(0.7); self.wave(e.p, 1.2) }
            EV_SHATTER => { self.spray(18, e.p, 0.6, V2::ZERO, 0.0, 9.0, 0.5, 0.13, 0xbdf3ff, 1); self.ring(e.p, 0.4, 1.8, 0.25, 0.2, 0xbdf3ff) }
            EV_REFLECT => self.ring(e.p, 0.5, 0.7, 0.2, 0.1, MINT),
            EV_CHARGE => self.ring(e.p, 0.1, if e.a > 0.0 { 2.6 } else { 1.3 }, 0.4, 0.08, 0xff8a3d),
            EV_BOUNCE => self.ring(e.p, 0.1, 0.8, 0.2, 0.1, 0xffc14d),
            EV_GUN => {
                // From a pistol to the Magnum and the heavy gun: more fire, more kick.
                let arm = if e.a as usize == crate::sim::MINIGUN { 3 } else { (e.a as usize).min(3) };
                // A silencer hides the flash.
                if e.a as usize == crate::sim::SNIPER { self.spray(2, e.p + e.n * 0.4, e.z, e.n, 0.3, 2.0, 0.4, 0.16, 0x6a7788, 2); self.kick(0.06); self.push -= e.n * e.b * 1.3; return }
                let (core, barrel) = crate::forge::Mod::heard(e.a);
                let hush = core == crate::forge::HUSH;
                let k = [1.0, 2.6, 1.0, 1.7][arm] * (1.0 + 0.2 * barrel as f32) * if hush { 0.4 } else { 1.0 };
                let flame = if core == crate::forge::PLAIN || hush { 0xfff1c0 } else { crate::forge::CORE_COL[core as usize % crate::forge::CORES] };
                self.spray((2.0 * k) as usize, e.p + e.n * 0.35, e.z, e.n, 0.35, 9.0, 0.1, 0.08 + 0.03 * k, flame, 0);
                if core == crate::forge::EMBER { self.spray(2, e.p + e.n * 0.5, e.z, e.n, 0.5, 5.0, 0.35, 0.1, 0xff5a1e, 0) }
                // The case hops out to the side.
                self.spray(1, e.p, e.z, e.n.perp(), 0.3, 3.5, 0.45, 0.035 + 0.012 * k, 0xffc14d, 1);
                self.light(e.p + e.n * 0.6, 0.06 + 0.02 * k, if hush { 0.8 } else { 2.2 + 0.7 * k }, 0.4 + 0.15 * k, mix(flame, 0xffd890, 0.4));
                if k > 2.0 { self.spray(3, e.p + e.n * 0.6, e.z, e.n, 0.5, 2.5, 0.5, 0.28, 0x6a7788, 2) }
                self.kick([0.03, 0.2, 0.022, 0.05][arm]);
                self.push -= e.n * e.b * 1.3;
            }
            EV_SHOTGUN => {
                self.spray(9, e.p + e.n * 0.35, e.z, e.n, 0.4, 10.0, 0.13, 0.12, 0xfff1c0, 0);
                self.spray(3, e.p + e.n * 0.5, e.z, e.n, 0.4, 2.5, 0.5, 0.3, 0x6a7788, 2);
                self.spray(1, e.p, e.z, e.n.perp(), 0.3, 3.0, 0.5, 0.08, 0xff5a4a, 1);
                self.light(e.p + e.n * 0.8, 0.12, 4.2, 0.9, 0xffd890);
                self.kick(0.24);
                self.push -= e.n * e.b * 1.3;
            }
            EV_LASER => {
                let i = oldest(&self.beams, |b| b.t);
                let c = if e.a > 0.0 { 0x3dffb8 } else { 0xff4060 };
                self.beams[i] = Beam { a: e.p, b: e.n, t: 0.0, max: if e.a > 0.0 { 0.13 } else { 0.26 }, col: c };
                self.spray(if e.a > 0.0 { 3 } else { 8 }, e.n, 0.55, e.p - e.n, 0.9, 7.0, 0.25, 0.08, c, 0);
                self.light(e.n, 0.2, 2.8, 0.9, c);
                self.light(e.p, 0.15, 2.4, 0.7, c);
            }
            EV_HEAT => { self.spray(2, e.p, 0.9, V2::ZERO, 0.0, 0.7, 0.6, 0.16, 0x9aa0a8, 2); if e.a > 0.6 { self.spray(3, e.p, 0.8, V2::ZERO, 0.0, 4.0, 0.2, 0.06, 0xffa040, 0) } }
            EV_LOCK => { self.ring(e.p, 0.5, 0.35, 0.3, 0.08, 0xff4a3a); }
            EV_SEEK => match e.a as u8 {
                0 => { self.ring(e.p, 0.5, 1.3, 0.3, 0.12, 0x6fd8ff); self.light(e.p, 0.25, 3.6, 0.8, 0x6fd8ff) }
                1 => { self.spray(14, e.p, 0.6, e.n, 0.8, 11.0, 0.35, 0.1, 0x9fe8ff, 0); self.ring(e.p, 0.5, 1.1, 0.22, 0.12, 0xffffff); self.light(e.p, 0.25, 3.2, 0.9, 0x6fd8ff); self.kick(0.1) }
                2 => self.ring(e.p, 0.5, 0.9, 0.25, 0.1, 0x6fd8ff),
                _ => self.ring(e.p, 0.5, 1.0, 0.4, 0.06, 0x6fd8ff),
            },
            EV_GRAZE => { self.hurt = self.hurt.max(0.16); self.spray(5, e.p, 0.6, e.n, 0.8, 5.0, 0.3, 0.08, 0xff8a7a, 0) }
            EV_KNIFE => self.spray(if e.a > 0.0 { 9 } else { 2 }, e.p, e.z, e.n, 0.7, 6.0, 0.2, 0.06, 0xe8f6ff, 0),
            EV_TURN => {
                self.ring(e.p, 0.1, 1.8, 0.6, 0.2, 0xd890ff);
                self.ring(e.p, 1.0, 0.9, 0.5, 0.1, MINT);
                self.spray(14, e.p, 0.8, V2::ZERO, 0.0, 3.5, 0.7, 0.1, 0xd890ff, 2);
                self.light(e.p, 0.6, 4.0, 0.8, 0xc070ff);
            }
            EV_PICK => { self.ring(e.p, 0.3, 1.0, 0.3, 0.1, 0xffdf79); self.spray(6, e.p, 0.5, V2::ZERO, 0.0, 3.0, 0.4, 0.08, 0xffdf79, 0) }
            EV_MATE => self.ring(e.p, 0.08, if e.a == 1.0 { 1.1 } else { 1.5 }, 0.4, 0.12, if e.a == 2.0 { 0xff5a6a } else { MINT }),
            EV_SPOT => self.ring(e.p, 0.1, 0.9, 0.25, 0.1, 0xff5a4a),
            EV_SHOUT => { self.ring(e.p, 0.1, e.b, 0.65, 0.12, 0xffb44d); self.ring(e.p, 0.1, e.b * 0.6, 0.65, 0.08, 0xffb44d) }
            EV_RADIO => for k in 1..=3 { self.ring(e.p, 1.2, if e.a > 0.0 { 0.7 } else { 0.45 } * k as f32, 0.35 + 0.1 * k as f32, 0.05, 0x7fd4ff) },
            EV_WELD => { self.spray(4, e.p, e.z, V2::ZERO, 0.0, 4.0, 0.3, 0.06, 0x9fe0ff, 0); self.light(e.p, 0.08, 1.6, 0.5, 0x9fe0ff) }
            EV_PORTAL => {
                let c = if e.a == 1.0 { 0xff4050 } else { MINT };
                self.ring(e.p, 0.1, 6.0, 0.7, 0.3, c);
                self.ring(e.p, 0.1, 3.0, 0.5, 0.4, 0xffffff);
                self.light(e.p, 0.9, 7.0, 1.0, c);
                self.wave(e.p, 1.0);
                self.kick(if e.a == 1.0 { 0.4 } else { 0.15 });
            }
            EV_BREACH if e.a > 0.0 => {
                let (a, b) = if e.a > 1.5 { (0xc99a5c, 0x8a6a44) } else { (0xb8604a, 0x7a5a52) };
                self.spray(30, e.p, 0.7, V2::ZERO, 0.0, 7.0, 0.9, 0.2, a, 1);
                self.spray(9, e.p, 0.5, V2::ZERO, 0.0, 2.0, 1.1, 0.55, b, 2);
                self.kick(if e.a > 1.5 { 0.12 } else { 0.4 });
            }
            EV_BREACH => { self.spray(26, e.p, 0.7, V2::ZERO, 0.0, 7.0, 0.8, 0.22, 0x8aa0cc, 1); self.spray(8, e.p, 0.5, V2::ZERO, 0.0, 2.0, 0.9, 0.5, 0x5a6678, 2); self.kick(0.15) }
            EV_BLOOD => {
                let k = (e.a as usize).min(KINDS - 1);
                let n = (3.0 + e.b * 0.35).min(12.0) as usize;
                self.spray(n, e.p, e.z, e.n, 0.6, 5.5, 0.55, 0.12, BLOOD[k], 1);
                if e.b >= 4.0 { let d = self.rng.range(0.3, 1.1); let j = self.rng.dir() * 0.25; self.stain(e.p + e.n * d + j, (0.1 + e.b * 0.012).min(0.42), BLOOD[k]) }
            }
            EV_DRIP => { let j = self.rng.dir() * 0.12; self.stain(e.p + j, 0.09, BLOOD[(e.a as usize).min(KINDS - 1)]) }
            EV_DOOR if e.a >= crate::watch::WT_ALERT => if e.a == crate::watch::WT_ALERT { self.ring(e.p, 0.6, 5.0, 0.9, 0.16, 0xff3b4a) } else if e.a == crate::watch::WT_CUT { self.spray(8, e.p, 1.0, V2::ZERO, 0.0, 3.0, 0.4, 0.07, 0xffe08a, 1) },
            // The computer.
            EV_DOOR if e.a >= crate::hack::HK_ON => {
                let c = if e.a == crate::hack::HK_MISS || e.a == crate::hack::HK_ALARM { 0xff3b4a } else if e.a >= crate::hack::HK_DONE { 0x6fd8ff } else { 0x5dffa0 };
                self.light(e.p, 0.3, 3.0, 0.8, c);
                if e.a == crate::hack::HK_ALARM || e.a >= crate::hack::HK_DONE { self.ring(e.p, 0.4, 2.4, 0.6, 0.12, c) }
            }
            EV_DOOR => if e.a >= 2.0 {
                self.spray(22, e.p, 0.8, V2::ZERO, 0.0, 7.5, 0.8, 0.22, if e.b > 0.0 { 0x9aa6b8 } else { 0xc98a3c }, 1);
                self.spray(6, e.p, 0.5, V2::ZERO, 0.0, 2.0, 0.8, 0.45, 0x5a6678, 2);
                self.kick(0.2);
            } else if e.a >= 1.0 { self.spray(3, e.p, 0.8, V2::ZERO, 0.0, 4.0, 0.3, 0.09, if e.b > 0.0 { 0xffe0a0 } else { 0xc98a3c }, 1) },
            EV_DUCK => self.spray(4, e.p, e.z, e.n, 0.8, 4.5, 0.25, 0.08, 0xcfe8dc, 0),
            EV_GROWL => { self.ring(e.p, 0.1, 2.2, 0.5, 0.2, 0xff2433); self.ring(e.p, 0.1, 1.3, 0.5, 0.12, 0xff2433) }
            crate::chief::EV_TAUNT if e.a == 2.0 => for k in 1..=4 { self.ring(e.p, 0.5, 2.3 * k as f32, 0.25 + 0.13 * k as f32, 0.14, 0xd890ff) },
            crate::chief::EV_TAUNT => for k in 1..=2 { self.ring(e.p, 0.8, 0.8 * k as f32, 0.35 + 0.1 * k as f32, 0.1, 0xff6a4a) },
            EV_ORDER => for k in 1..=2 { self.ring(e.p, 1.2, 0.5 * k as f32, 0.3 + 0.1 * k as f32, 0.06, 0xffd84d) },
            EV_GEAR => { self.ring(e.p, 0.1, 1.6, 0.4, 0.16, 0xffd24a); self.spray(10, e.p, 0.4, V2::ZERO, 0.0, 4.0, 0.5, 0.1, 0xffd24a, 0); self.light(e.p, 0.4, 3.0, 0.7, 0xffd24a) }
            EV_MEND => self.spray(2, e.p, e.z, V2::ZERO, 0.0, 1.2, 0.7, 0.1, 0x8effc0, 2),
            EV_CHANT => { self.ring(e.p, 0.1, 5.5, 0.9, 0.18, 0xd6a8ff); self.light(e.p, 0.6, 4.0, 0.4, 0xd6a8ff) }
            EV_BEAST => if e.b == 0.0 { self.light(e.p, 0.3, 4.0, 0.7, 0xc060ff); self.ring(e.p, 0.1, 2.0, 0.35, 0.2, 0xc060ff) },
            EV_SPIT => { self.spray(2, e.p, e.z, e.n, 0.35, 7.0, 0.1, 0.09, 0xffb0cc, 0); self.light(e.p, 0.08, 2.2, 0.45, 0xff5fa2) }
            EV_RICO => { self.spray(3, e.p, e.z, e.n, 1.0, 6.0, 0.2, 0.06, 0xffe0a0, 0); self.spray(1, e.p, e.z, e.n, 0.7, 1.6, 0.4, 0.2, 0x6a7788, 2) }
            EV_JUMP => self.spray(5, e.p, 0.1, V2::ZERO, 0.0, 3.0, 0.3, 0.12, 0x6a7788, 2),
            EV_LAND => { self.spray(6, e.p, e.z + 0.05, V2::ZERO, 0.0, 3.5, 0.3, 0.12, 0x6a7788, 2); self.ring(e.p, e.z + 0.05, 0.8, 0.2, 0.08, MINT) }
            _ => {}
        }
    }
    pub fn shock(&mut self, p: V2, r: f32, reach: [f32; RAYS]) {
        let i = oldest(&self.shocks, |s| s.t);
        self.shocks[i] = Shock { p, t: 0.0, r, reach };
    }
    fn wave(&mut self, p: V2, a: f32) {
        let i = oldest(&self.waves, |w| w.t);
        self.waves[i] = Wave { p, t: 0.0, a };
    }

    pub fn step(&mut self, dt: f32) {
        for p in self.part.iter_mut().filter(|p| p.life > 0.0) {
            p.life -= dt;
            let g = match p.kind { 1 => 18.0, 2 => -1.0, _ => 7.0 };
            p.v[1] -= g * dt;
            for i in 0..3 { p.p[i] += p.v[i] * dt }
            if p.p[1] < 0.05 { p.p[1] = 0.05; p.v[1] = -p.v[1] * 0.45; p.v[0] *= 0.7; p.v[2] *= 0.7 }
            let k = decay(if p.kind == 1 { 0.8 } else { 3.2 }, dt);
            p.v[0] *= k;
            p.v[2] *= k;
        }
        for r in self.rings.iter_mut() { r.t += dt }
        for b in self.beams.iter_mut() { b.t += dt }
        for s in self.shocks.iter_mut() { s.t += dt }
        for n in self.nums.iter_mut() { n.t += dt }
        for b in self.bolts.iter_mut() { b.t += dt }
        for l in self.lights.iter_mut() { l.t += dt }
        for w in self.waves.iter_mut() { w.t += dt }
        for s in self.stains.iter_mut() { s.t += dt }
        self.push = self.push * decay(13.0, dt);
        self.shake *= decay(7.0, dt);
        self.shake_t += dt;
        self.hurt = (self.hurt - dt).max(0.0);
        self.flash = (self.flash - dt).max(0.0);
    }
    /// Smooth pseudo-random offset in CSS pixels.
    pub fn shake_px(&self, k: f32) -> V2 {
        let a = self.shake * k * 17.0;
        let push = self.push * k;
        if a < 0.08 { return if push.len() > 0.1 { v2(push.x, -push.y) } else { V2::ZERO } }
        let t = self.shake_t * 38.0;
        v2((t.sin() + (t * 1.71 + 2.0).sin()) * 0.5 * a, ((t * 1.13 + 1.0).sin() + (t * 2.03).sin()) * 0.5 * a) + v2(push.x, -push.y)
    }
}
fn oldest<T>(a: &[T], age: impl Fn(&T) -> f32) -> usize {
    let mut b = 0;
    for i in 1..a.len() { if age(&a[i]) > age(&a[b]) { b = i } }
    b
}
