// The player's own mines: one that lies on the floor, and a wire across a
// doorway or between two walls. Soldiers sometimes see them in time.

use crate::math::*;
use crate::recon::*;
use crate::sim::*;
use crate::watch::*;

/// What `Cmd::lob` lays instead of throwing.
pub const FLOOR: u8 = 4;
pub const WIRE: u8 = 5;
/// What E goes through, in order.
pub const THROWS: [u8; 5] = [0, crate::tactics::FLASH, crate::tactics::SMOKE, FLOOR, WIRE];
pub const MOST_MINES: i32 = 4;
pub const MOST_WIRES: i32 = 3;
/// The longest wire, and how high above the floor it hangs.
const SPAN: f32 = 7.0;
pub const WIRE_Z: f32 = 0.32;
/// From how far a soldier may notice one, and how often that happens.
const NOTICE: f32 = 4.0;
const SEES_MINE: f32 = 0.4;
const SEES_WIRE: f32 = 0.2;

impl World {
    /// Where a mine would lie: a step ahead. For a wire both ends, if there is
    /// something on either side to fasten it to.
    pub fn trap_spot(&self, kind: u8, want: V2) -> Option<(V2, V2)> {
        let me = self.pl.p;
        let d = want - me;
        if kind == FLOOR {
            let p = me + d.norm() * self.reach(me, d.norm(), d.len().clamp(0.7, 1.8), 0.3).max(0.2);
            return if self.wall[Self::cell(p)] { None } else { Some((p, p)) };
        }
        let f = if d.x.abs() > d.y.abs() { v2(d.x.signum(), 0.0) } else { v2(0.0, d.y.signum()) };
        // The doorway a step ahead, or else right here.
        for step in [1.2f32, 0.8, 0.4] {
            let q = me + f * step;
            if !self.los(me, q, WIRE_Z, 0.0) { continue }
            let (l, r) = (self.reach(q, f.perp(), SPAN, WIRE_Z), self.reach(q, f.perp() * -1.0, SPAN, WIRE_Z));
            if l + r < SPAN && l + r > 0.8 { return Some((q + f.perp() * l, q - f.perp() * r)) }
        }
        None
    }
    pub fn lay_trap(&mut self, kind: u8, want: V2) {
        let me = self.pl.p;
        let left = if kind == FLOOR { self.pl.mines } else { self.pl.wires };
        let spot = self.trap_spot(kind, want);
        if left <= 0 || self.pl.lob_cd > 0.0 || spot.is_none() {
            self.emit(EV_EMPTY, me, 0.4, V2::ZERO, 1.0, 0.0);
            if left > 0 && spot.is_none() { self.emit(EV_DOOR, me, 0.4, V2::ZERO, WT_WALLS, 0.0) }
            return;
        }
        let Some((p, end)) = spot else { return };
        if self.recon.mines.iter().any(|m| m.live && m.own && (m.p - p).len() < 0.7 && (m.end - end).len() < 0.7) { self.emit(EV_EMPTY, me, 0.4, V2::ZERO, 1.0, 0.0); return }
        let Some(m) = self.recon.mines.iter_mut().find(|m| !m.live) else { return };
        *m = Mine { live: true, own: true, known: true, p, end, hit: p, ..MINE0 };
        if kind == FLOOR { self.pl.mines -= 1 } else { self.pl.wires -= 1 }
        self.pl.lob_cd = self.lob_cooldown() * 0.5;
        self.emit(EV_LOCK, p, 0.3, V2::ZERO, 1.0, 0.0);
    }
    /// One of the player's own: who walks into it, and who sees it.
    pub fn step_own(&mut self, m: &mut Mine, dt: f32) {
        let wire = (m.end - m.p).len() > 0.1;
        let on = |p: V2| if wire { let d = m.end - m.p; m.p + d * ((p - m.p).dot(d) / d.len2()).clamp(0.0, 1.0) } else { m.p };
        if m.seen > 0.0 {
            // Seen in time: from a distance, a round sets it off.
            m.seen -= dt;
            let Some(i) = self.by_id(m.by).filter(|&i| self.en[i].state != T_GIVE) else { m.seen = 0.0; return };
            let e = self.en[i];
            let at = on(e.p);
            self.en[i].face = (at - e.p).angle();
            self.en[i].stun = self.en[i].stun.max(0.1);
            if m.seen <= 0.0 { m.fuse = 0.01; m.hit = at; self.emit(EV_GUN, e.p, CHEST, (at - e.p).norm(), 0.0, 0.0) }
            return;
        }
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || e.spawn > 0.0 || e.state == T_GIVE || matches!(e.kind, DUMMY | TURRET) { continue }
            let at = on(e.p);
            let d = at - e.p;
            if d.len() < if wire { e.r * 0.7 } else { 0.62 } && e.z < 0.3 { m.fuse = 0.05; m.hit = at; self.emit(EV_FUSE, at, 0.4, V2::ZERO, 0.0, 0.0); return }
            if !human(e.kind) || d.len() > NOTICE || m.tried & 1 << i != 0 || wrap_angle(d.angle() - e.face).abs() > 1.0 || !self.los(e.p, at, 0.5, 0.0) { continue }
            m.tried |= 1 << i;
            // In a hurry nobody looks at the floor.
            let k = if wire { SEES_WIRE } else { SEES_MINE } * if e.v.len() > 4.0 { 0.5 } else { 1.0 };
            if d.len() < 2.3 || self.rng.f() > k { continue }
            (m.seen, m.by) = (0.9, e.id);
            self.say(e.p, SAY_FOUND);
            self.emit(EV_SHOUT, e.p, 1.2, V2::ZERO, e.kind as f32, 0.0);
            return;
        }
    }
}
