// Whose side somebody is on. Everybody in `en` has one, and
// `World::feud` says which sides fight each other. A soldier on the team's side
// thinks and fights like any other soldier, only for the team; `mates` are
// those of them who take orders.
use crate::hunt::*;
use crate::math::*;
use crate::mate::MAX_MATES;
use crate::sim::*;
use crate::squad::R_HUNT;

/// The player and whoever is with them.
pub const TEAM_SIDE: u8 = 0;
/// The soldiers of the base.
pub const BASE_SIDE: u8 = 1;
/// What comes through the portal.
pub const BEYOND: u8 = 2;
pub const SIDES: usize = 3;
/// For each side a bit for every side it fights. As it has always been: both
/// are after the team, and leave each other alone.
pub const FEUD: [u8; SIDES] = [1 << BASE_SIDE | 1 << BEYOND, 1 << TEAM_SIDE, 1 << TEAM_SIDE];
/// How far somebody of another side is noticed.
const EYES: f32 = 13.0;
/// Seconds between two bites or blows, and what one does.
const BITE: f32 = 0.7;
const BITE_DMG: f32 = 13.0;

pub fn side_of(kind: u8) -> u8 { if beast(kind) { BEYOND } else { BASE_SIDE } }

impl World {
    pub fn hates(&self, a: u8, b: u8) -> bool { self.feud[a as usize] & 1 << b != 0 }
    /// From now on two sides fight each other, or no longer do.
    pub fn set_feud(&mut self, a: u8, b: u8, on: bool) {
        if a == b { return }
        for (x, y) in [(a, b), (b, a)] { if on { self.feud[x as usize] |= 1 << y } else { self.feud[x as usize] &= !(1 << y) } }
        self.sort_sides();
        // What they were about to do was about the others.
        for i in 0..MAX_ENEMIES { if self.en[i].side == a || self.en[i].side == b { self.forget(i) } }
    }
    /// The soldier or beast at `i` goes over to another side.
    pub fn join(&mut self, i: usize, side: u8) {
        self.en[i].side = side;
        self.sort_sides();
        self.forget(i);
        // A guard who goes over has nothing to guard any more, and comes along.
        if side == TEAM_SIDE && self.en[i].kind == GUARD { self.en[i].role = R_HUNT }
    }
    /// Keeps `foe` and `mixed` true. Called by whatever changes a side.
    pub fn sort_sides(&mut self) {
        let mut there = [false; SIDES];
        for i in 0..MAX_ENEMIES {
            let s = self.en[i].side;
            self.en[i].foe = self.hates(TEAM_SIDE, s);
            if self.en[i].live { there[s as usize] = true }
        }
        self.mixed = there[TEAM_SIDE as usize] || (0..SIDES).any(|a| there[a] && (!self.hates(TEAM_SIDE, a as u8) || (0..SIDES).any(|b| there[b] && self.hates(a as u8, b as u8))));
    }
    fn forget(&mut self, i: usize) {
        let e = &mut self.en[i];
        (e.rival, e.prey, e.info, e.spot, e.ear_t, e.msg_t) = (0, false, 99.0, 0.0, 0.0, 0.0);
        (e.role, e.task, e.blind, e.mist) = (0, 0, false, 0.0);
        if e.state != T_GIVE { (e.state, e.goal, e.t, e.n) = (T_SEEK, e.p, 0.0, 0) }
        if e.id == self.pl.mark { self.pl.mark = 0 }
    }

    /// Looks for somebody of another side to fight. True when this one has
    /// nothing to do with the player just now, so `sense` can stop there.
    pub fn sense_side(&mut self, i: usize, dt: f32) -> bool {
        if !self.mixed { return false }
        let e = self.en[i];
        if e.kind == DUMMY || e.kind == BOSS { return false }
        let after_us = self.hates(e.side, TEAM_SIDE);
        // Not each time for everybody: who is found stays the one for a while.
        let held = self.by_id(e.rival).filter(|&j| { let o = &self.en[j]; self.hates(e.side, o.side) && o.state != T_GIVE && (o.p - e.p).len() < EYES * 1.3 });
        self.en[i].look_t -= dt;
        let mut found = held;
        if self.en[i].look_t <= 0.0 {
            self.en[i].look_t = 0.25 + 0.1 * (i % 3) as f32;
            let smells = beast(e.kind);
            found = None;
            let mut best = EYES;
            for j in 0..MAX_ENEMIES {
                let o = &self.en[j];
                if j == i || !o.live || o.spawn > 0.0 || o.state == T_GIVE || !self.hates(e.side, o.side) { continue }
                let d = o.p - e.p;
                // Whoever they are at already counts as a little nearer.
                let l = d.len() * if o.id == e.rival { 0.8 } else { 1.0 };
                if l >= best || !smells && e.rival != o.id && l > 2.0 && wrap_angle(d.angle() - e.face).abs() > 1.6 || !self.sight(e.p, o.p, CHEST, 0.05) { continue }
                (best, found) = (l, Some(j));
            }
            // The team is nearer still: then it is their turn.
            if after_us && found.is_some() && self.pl.alive && !self.site.on {
                let l = (self.pl.p - e.p).len();
                if l < best && (smells || e.info < FIGHT) && self.sight(e.p, self.pl.p, self.eye(), 0.05) { found = None }
            }
        }
        let Some(j) = found else {
            if e.rival != 0 { self.en[i].rival = 0; self.en[i].prey = false; if !after_us || !smells_us(&e) { self.en[i].info = FIGHT + 0.1 } }
            if after_us { return false }
            self.en[i].info += dt;
            return true;
        };
        let (id, p) = (self.en[j].id, self.en[j].p);
        let e = &mut self.en[i];
        let fresh = e.rival == 0 && e.info > FIGHT;
        (e.rival, e.prey, e.info, e.last, e.spot) = (id, true, 0.0, p, 1.0);
        e.told -= dt;
        e.told_r -= dt;
        if fresh {
            if !e.wound && !matches!(e.state, T_FETCH) { e.state = T_PICK }
            e.cd = e.cd.max(0.35);
        }
        true
    }
    /// Where the ones on the team's side go when there is nobody to fight:
    /// back to their post, or along with the team.
    pub fn tag_along(&mut self, e: &Enemy) -> Option<V2> {
        if e.side != TEAM_SIDE || e.post.is_some() { return None }
        let me = self.pl.p;
        Some(if (me - e.p).len() > 5.0 { self.walk_spot(me, 3.5) } else { self.walk_spot(e.p, 2.0) })
    }
    /// A round, a beam or a blow of somebody at `side` hits the one at `j`.
    pub fn side_dmg(&self, side: u8, j: usize, plain: f32) -> f32 { if self.hates(side, self.en[j].side) { plain * 2.0 } else { plain } }
    /// Beasts, brutes and shields hurt whom they are after by touch.
    pub fn maul(&mut self, i: usize, dt: f32) {
        let e = self.en[i];
        if e.bite > 0.0 { self.en[i].bite -= dt; return }
        if e.rival == 0 || e.stun > 0.0 || e.state == crate::sim::C_DAZE || !matches!(e.kind, MITE | CHARGER | WARDEN | HOUND | DEMON) { return }
        let Some(j) = self.by_id(e.rival) else { return };
        let o = self.en[j];
        let d = o.p - e.p;
        if d.len() > e.r + o.r + 0.15 || (o.z - e.z).abs() > 0.9 { return }
        self.en[i].bite = BITE;
        let big = matches!(e.kind, CHARGER | DEMON);
        self.en[j].v += d.norm() * if big { 9.0 } else { 3.0 };
        self.hurt_by(j, BITE_DMG * if big { 2.0 } else { 1.0 }, d.norm(), e.side);
    }
    /// Somebody at `side` hurts the one at `j`. In a fight that is not the
    /// team's there are no points for it. A stray round among their own counts
    /// for the player, who made them fire it.
    pub fn hurt_by(&mut self, j: usize, dmg: f32, dir: V2, side: u8) {
        let own = side != TEAM_SIDE && self.hates(side, self.en[j].side);
        let (score, flow, kills, down) = (self.score, (self.pl.flow, self.pl.flow_hold), self.kills, self.site.kills);
        self.hurt(j, dmg, S_ORB, dir, 0);
        if own { (self.score, self.pl.flow, self.pl.flow_hold, self.kills, self.site.kills) = (score, flow.0, flow.1, kills, down) }
        if !self.mixed { return }
        // They look where it came from.
        let o = &mut self.en[j];
        if o.live && o.rival == 0 && o.info > FIGHT { o.face = (-dir).angle(); o.look_t = 0.0 }
    }
    /// Would a shot from `from` along `dir` hit one of the shooter's own first?
    pub fn own_in_line(&self, side: u8, from: V2, dir: V2, far: f32) -> bool {
        if side != TEAM_SIDE { return false }
        let hit = |p: V2| { let d = p - from; let l = d.dot(dir); l > 0.0 && l < far && (d - dir * l).len() < 0.55 };
        self.pl.alive && hit(self.pl.p) || self.mates[..MAX_MATES].iter().any(|m| m.live && hit(m.p))
    }
}
/// The ones who always know where the player is.
fn smells_us(e: &Enemy) -> bool { beast(e.kind) }
