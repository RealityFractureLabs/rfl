// What a weapon weighs against who holds it, and what goes wrong with it. Too
// heavy for these arms, it wanders, tires its owner and may throw them on their
// back. Worn weapons jam. And, if switched on, rounds hit friends as well.
use crate::knobs::*;
use crate::body::*;
use crate::math::*;
use crate::sim::*;

/// What each weapon asks for, where 1 is what an ordinary rested soldier has.
const WEIGHT: [f32; ARMS.len()] = [0.15, 0.55, 0.5, 0.95, 0.7, 0.4, 1.0, 1.35, 0.2, 0.6, 0.65];
/// How often a new one jams, a round. The laser gun has its heat instead, a
/// revolver hardly has anything that can jam.
const JAM: [f32; ARMS.len()] = [0.0003, 0.0002, 0.0014, 0.002, 0.003, 0.0, 0.004, 0.0007, 0.0, 0.004, 0.005];
/// What a round does to a door, which takes a hundred.
pub const DOOR: [f32; ARMS.len()] = [1.0, 4.0, 1.5, 3.5, 6.4, 3.0, 100.0, 2.0, 12.0, 6.0, 60.0];
/// Seconds on the back, and to clear a jam by hand or by just pulling on.
const DOWN: f32 = 1.1;
const CLEAR: f32 = 0.55;
const FUMBLE: f32 = 1.5;

/// How much is missing, 0 for nothing.
pub fn lack(arm: usize, arms: f32) -> f32 { (WEIGHT[arm] - arms).max(0.0) }

impl World {
    /// What the arms can hold now: tired less, low on the ground more.
    pub fn strength(&self) -> f32 {
        self.me().arms * (0.68 + 0.32 * self.pl.breath) + match self.pl.stance { CROUCH => 0.25, PRONE => 0.6, _ => 0.0 }
    }
    pub fn strain(&self) -> f32 { lack(self.pl.weapon, self.strength()) }
    pub fn is_jammed(&self) -> bool { self.pl.jam & 1 << self.pl.weapon != 0 }

    /// After a round: breath, wear, and with too much of a kick the ground.
    pub fn strained(&mut self, short: f32, dir: V2) {
        let k = self.pl.weapon;
        let jams = crate::knobs::k(JAMS);
        let w = WEIGHT[k];
        if w > 0.5 {
            let p = &mut self.pl;
            p.breath = (p.breath - gun(k).gap * (0.07 * w * w + 0.3 * short)).max(0.0);
            p.rest_t = 0.0;
        }
        let wear = &mut self.pl.wear[k];
        let worn = *wear;
        *wear = (worn + 1.0 / (gun(k).mag as f32 * 14.0)).min(1.0);
        if !self.lab && self.rng.f() < jams * JAM[k] * (0.5 + 3.5 * worn) { self.pl.jam |= 1 << k; self.pl.jam_t = FUMBLE }
        // One big kick, or a long burst with nothing left to hold it.
        let odds = if gun(k).recoil > 5.0 { short * 1.2 } else if self.pl.breath < 0.2 { short * 0.12 } else { 0.0 };
        if short > 0.12 && self.pl.stance != PRONE && self.rng.f() < odds { self.topple(dir, short) }
    }
    pub fn topple(&mut self, dir: V2, short: f32) {
        self.pl.fall_t = DOWN;
        self.pl.stance = PRONE;
        self.pl.duck = true;
        self.pl.focus = 0.0;
        self.pl.v = -dir * 6.0;
        self.pl.slide = 0.3;
        self.emit(EV_LAND, self.pl.p, 1.0, V2::ZERO, 1.2, 0.0);
        if short > 0.45 { self.by = BY_BLAST; self.nick(dir, 0.34) }
    }
    /// On the back: nothing works until they are up again.
    pub fn step_fall(&mut self, dt: f32) {
        if self.pl.fall_t <= 0.0 { return }
        self.pl.fall_t -= dt;
        self.pl.stance = if self.pl.fall_t <= 0.0 { UP } else { PRONE };
        self.pl.duck = self.pl.fall_t > 0.0;
        self.pl.sprint = false;
    }
    /// A jam: true while the weapon in hand does not fire.
    pub fn step_jam(&mut self, cmd: &Cmd, dt: f32) -> bool {
        if !self.is_jammed() { return false }
        if cmd.reload && self.pl.jam_t > CLEAR { self.pl.jam_t = CLEAR; self.emit(EV_RELOAD, self.pl.p, 0.5, V2::ZERO, 0.3, self.pl.weapon as f32) }
        if cmd.gun && self.pl.gun_cd <= 0.0 { self.pl.gun_cd = 0.35; self.emit(EV_EMPTY, self.pl.p, 0.5, V2::ZERO, 2.0, 0.0) }
        if cmd.gun || self.pl.jam_t <= CLEAR { self.pl.jam_t -= dt }
        if self.pl.jam_t <= 0.0 {
            self.pl.jam &= !(1 << self.pl.weapon);
            self.emit(EV_RELOAD, self.pl.p, 0.5, V2::ZERO, 1.0, self.pl.weapon as f32);
        }
        true
    }

    // ---- friendly fire ----------------------------------------------------

    /// Whether a round at `p` that was fired at `from` meets a friend.
    pub fn hits_friend(&mut self, p: V2, from: V2, dir: V2) -> bool {
        if !self.ff { return false }
        for k in 0..crate::mate::SLOTS {
            let m = self.mates[k];
            if m.live && m.down <= 0.0 && m.kind != TURRET && (m.p - p).len2() < 0.17 && (m.p - from).len2() > 0.8 { self.hit_mate(m.p, 0.1, 10.0, dir); return true }
        }
        if self.pl.alive && self.pl.z < 1.0 && (self.pl.p - p).len2() < 0.15 && (self.pl.p - from).len2() > 0.8 { self.by = BY_SHOT; self.hurt_player(1, dir); return true }
        false
    }
    pub fn beam_friends(&mut self, from: V2, dir: V2, l: f32) {
        if !self.ff { return }
        let mut a = 0.9;
        while a < l { self.hits_friend(from + dir * a, from, dir); a += 0.3 }
    }
    /// How much room a friend needs beside the line of fire.
    pub fn berth(&self) -> f32 { if self.ff { 0.85 } else { 0.55 } }
    /// The squad gets out of the player's way.
    pub fn step_aside(&mut self, dt: f32) {
        if !self.ff || !self.pl.alive || self.pl.quiet > 0.6 { return }
        let (me, face) = (self.pl.p, self.pl.face);
        for k in 0..crate::mate::SLOTS {
            let m = self.mates[k];
            let d = m.p - me;
            let along = d.dot(face);
            let off = d - face * along;
            if !m.live || m.down > 0.0 || m.kind == TURRET || !(0.0..9.0).contains(&along) || off.len() > 0.8 { continue }
            let side = if off.dot(face.perp()) < 0.0 { -1.0 } else { 1.0 };
            let mut p = m.p + face.perp() * (side * 3.4 * dt);
            self.push_out(&mut p, 0.32, 0.0);
            self.mates[k].p = p;
        }
    }
}
