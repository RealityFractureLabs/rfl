// What people do without being told: a ninja who runs is hard to hit, some put
// a knife into whoever gets too close, and those who never wanted to be here
// lose their heads. And the heavy beams of the bunkers, which take the trees
// away that somebody hides behind.
use crate::hunt::FIGHT;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;
use crate::stand::ATTACK;
use crate::team::*;
use crate::woods::BUNKER;

/// Out of a hundred rounds, how many somebody running with a sword steps around.
const DODGE: f32 = 0.65;
const FAST: f32 = 4.5;
/// How near somebody has to come for the knife, and what it does to them.
const REACH: f32 = 1.3;
const STAB: f32 = 34.0;
/// Seconds of panic, and until it can come over them again.
const PANIC: f32 = 3.2;
const COMPOSED: f32 = 9.0;
/// The bunkers' beams: how far, seconds of warning, seconds between two, and
/// how many trees one of them goes through.
const BEAM: f32 = 34.0;
const WARN: f32 = 1.4;
const REST: (f32, f32) = (4.5, 7.0);
const THROUGH: usize = 3;

/// Seconds until the next beam, how long this one has been warming up, and
/// where it is going.
#[derive(Clone, Copy)]
pub struct Heavy { pub wait: f32, pub warm: f32, pub aim: V2 }
pub const HEAVY0: Heavy = Heavy { wait: 3.0, warm: 0.0, aim: V2::ZERO };
impl Heavy {
    /// Just outside of the slit, whichever way it points.
    pub fn muzzle(&self, p: V2) -> V2 { p + self.aim * (2.4 / self.aim.y.max(0.3)) }
    pub fn k(&self) -> f32 { (self.warm / WARN).min(1.0) }
}

impl World {
    // ---- a ninja at a run --------------------------------------------------

    /// Rounds that were as good as in. True when it goes past after all.
    pub fn sidestep(&mut self, dir: V2) -> bool {
        if self.pl.weapon != SWORD || !self.me().blade || self.pl.v.len() < FAST || self.pl.stance != 0 || self.rng.f() > DODGE { return false }
        self.pl.v += dir.perp() * if self.rng.f() < 0.5 { 2.6 } else { -2.6 };
        let p = self.pl.p;
        self.emit(EV_GRAZE, p, 0.9, dir, 0.0, 0.0);
        true
    }
    pub fn mate_sidesteps(&mut self, k: usize, dir: V2) -> bool {
        let m = self.mates[k];
        if !self.fighter(&m) || m.v.len() < FAST { return false }
        let who = self.site.team[m.f as usize];
        if who.arm as usize != SWORD || who.talent != BLADE || self.rng.f() > DODGE { return false }
        self.mates[k].v += dir.perp() * if self.rng.f() < 0.5 { 2.6 } else { -2.6 };
        self.emit(EV_GRAZE, m.p, 0.9, dir, 0.0, 0.0);
        true
    }

    // ---- too close ---------------------------------------------------------

    /// Those who are quick or strong, or have done it before.
    fn handy_with_a_knife(&self, m: &Mate) -> bool {
        if !self.fighter(m) { return m.kind == SPLITTER || m.kind == GUARD }
        let who = self.site.team[m.f as usize];
        matches!(who.talent, BLADE | SCOUT | MUSCLE | SHADE) && who.craft != HACKER || who.craft == CUTTER
    }
    /// Somebody stands right in front of them: the knife is quicker than a gun.
    pub fn stab_back(&mut self, m: &mut Mate) {
        if m.cd > 0.35 || m.panic > 0.0 || m.hush && m.loud > 4.0 || !self.handy_with_a_knife(m) { return }
        let p = m.p;
        let Some(i) = (0..MAX_ENEMIES).find(|&i| { let e = &self.en[i]; e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE && !matches!(e.kind, BOSS | TURRET | DUMMY) && (e.p - p).len() < REACH + e.r && self.los(p, e.p, CHEST, 0.0) }) else { return };
        let e = self.en[i];
        let dir = (e.p - p).norm();
        m.face = dir.angle();
        m.cd = 0.9;
        if Self::blocked(&e, dir) { self.emit(EV_CLANG, e.p, 0.7, -dir, 0.0, 0.0); return }
        self.emit(EV_KNIFE, e.p, 0.9, dir, 1.0, 0.0);
        let sure = human(e.kind) && e.info > FIGHT;
        self.en[i].stun = self.en[i].stun.max(0.5);
        self.hurt(i, if sure { e.hp + 1.0 } else { STAB }, S_KNIFE, dir, 0);
    }

    // ---- nerves ------------------------------------------------------------

    /// Not a soldier: a hacker of the team, or a medic or an engineer who came
    /// over in the middle of somebody else's war.
    pub fn civil(&self, m: &Mate) -> bool {
        if self.fighter(m) { self.site.team[m.f as usize].craft == HACKER } else { matches!(m.kind, MEDIC | ENGINEER) }
    }
    /// Where somebody in a panic runs, nothing while they keep their heads.
    pub fn panic(&mut self, m: &mut Mate, dt: f32) -> Option<V2> {
        if !self.civil(m) || self.range.on { return None }
        let p = m.p;
        let near = self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE && e.info < 1.0).map(|e| (e.p, (e.p - p).len2())).min_by(|a, b| a.1.total_cmp(&b.1));
        if m.panic > 0.0 {
            m.panic -= dt;
            if m.panic <= 0.0 { m.panic = -COMPOSED; return None }
            // Away from them, behind whoever leads, never quite straight.
            let away = near.map_or(V2::ZERO, |n| (p - n.0).norm());
            let to_me = self.pl.p - p;
            let sway = away.perp() * (self.t * 7.0 + p.x).sin() * 0.5;
            m.face = (away + sway).angle();
            return Some((away + to_me.norm() * if to_me.len() > 4.0 { 0.8 } else { 0.0 } + sway).norm());
        }
        m.panic = (m.panic + dt).min(0.0);
        if m.panic < 0.0 { return None }
        // Hit just now, or somebody who means it comes close.
        let shock = m.inv > 0.4 && m.hp > 0;
        let close = near.is_some_and(|n| n.1 < 25.0);
        if !(shock && self.rng.f() < 4.0 * dt || close && self.rng.f() < 0.35 * dt) { return None }
        m.panic = PANIC;
        self.say(p, crate::wits::SAY_PANIC);
        self.emit(EV_SHOUT, p, 1.2, V2::ZERO, 0.0, 0.0);
        self.noise(p, 7.0);
        None
    }

    // ---- the bunkers' beams ------------------------------------------------

    /// Once the base knows, a tree is no cover any more.
    pub fn step_heavy(&mut self, i: usize, dt: f32) {
        let e = self.en[i];
        if e.beat != BUNKER || !self.site.knows || self.stand.act != ATTACK || self.stand.peace { return }
        let k = (e.p.x > 0.0) as usize;
        let mut h = self.stand.heavy[k];
        if h.warm > 0.0 {
            h.warm += dt;
            // It follows for a while, and in the last moments it is set.
            if h.warm < WARN * 0.65 && e.info < 0.4 { let want = (e.last - e.p).angle(); h.aim = from_angle(h.aim.angle() + wrap_angle(want - h.aim.angle()).clamp(-0.5 * dt, 0.5 * dt)) }
            if h.warm >= WARN { h.warm = 0.0; h.wait = self.rng.range(REST.0, REST.1); self.stand.heavy[k] = h; return self.heavy_beam(h.muzzle(e.p), h.aim) }
        } else {
            h.wait -= dt;
            let l = (e.last - e.p).len();
            // Not at their own men, and not at what is too far to the side.
            let own = self.en.iter().any(|o| { let d = (o.p - e.p).rot(-(e.last - e.p).angle()); o.live && o.foe && o.id != e.id && d.x > 0.0 && d.x < l + 3.0 && d.y.abs() < 1.2 });
            if h.wait <= 0.0 && e.info < 9.0 && l > 5.0 && l < BEAM && !own && (e.last - e.p).y > 0.4 * l {
                // Whoever is out of sight is behind some tree: that goes first.
                let tree = if e.info < 0.4 { None } else { self.tree_near(e.last, 5.0) };
                h.aim = (tree.unwrap_or(e.last) - e.p).norm();
                let from = h.muzzle(e.p);
                h.warm = dt;
                self.emit(EV_CHARGEUP, from, 1.0, h.aim, 0.0, 0.0);
            }
        }
        self.stand.heavy[k] = h;
    }
    fn tree_near(&mut self, at: V2, r: f32) -> Option<V2> {
        // Any of them, not always the nearest.
        let (mut n, mut one) = (0.0, None);
        for c in self.cover[..self.top].iter().filter(|c| c.live && c.surf == Surf::Tree && (c.p - at).len() < r) {
            n += 1.0;
            if self.rng.f() * n < 1.0 { one = Some(c.p) }
        }
        one
    }
    fn heavy_beam(&mut self, from: V2, dir: V2) {
        let mut l = 0.0;
        let mut burnt = 0;
        while l < BEAM {
            let at = from + dir * l;
            l += self.reach(at, dir, BEAM - l, CHEST);
            let q = from + dir * (l + 0.15);
            let tree = self.each(q.y - 1.2, q.y + 1.2, |_, c| c.live && c.surf == Surf::Tree && (c.p - q).len() < c.hx + 0.3);
            let Some(j) = tree else { break };
            if burnt == THROUGH || l >= BEAM { break }
            burnt += 1;
            self.fell(j, true);
        }
        let end = from + dir * l;
        self.emit(EV_LASER, from, CHEST, end, 0.0, 0.0);
        self.scorch(end, dir, CHEST, 2.0);
        self.noise(from, 16.0);
        let along = |p: V2, r: f32| { let d = p - from; let a = d.dot(dir); a > 0.0 && a < l && (d - dir * a).len() < r };
        for k in 0..SLOTS { let m = self.mates[k]; if m.live && m.down <= 0.0 && along(m.p, 0.42) { self.hit_mate(m.p, 0.0, 12.0, dir); } }
        // It goes over whoever lies flat.
        if self.pl.alive && self.pl.stance != 2 && along(self.pl.p, 0.4) && !self.saved(from) { self.by = BY_LASER; self.hurt_player(1, dir) }
    }
    /// A tree is gone: shot to splinters, or burnt down.
    pub fn fell(&mut self, j: usize, blown: bool) {
        let c = self.cover[j];
        self.cover[j].live = false;
        self.grid_t = 0.0;
        self.relight(c.p);
        self.emit(EV_BREAK, c.p, 0.8, V2::ZERO, 0.0, 0.0);
        self.haze(c.p, 1.6, 6.0, 0.25);
        if !blown { return }
        self.emit(EV_BREACH, c.p, 0.8, V2::ZERO, 2.0, 0.0);
        let t = self.rng.range(7.0, 11.0);
        // The map still has the trunk there.
        self.wall[Self::cell(c.p)] = false;
        self.ignite(c.p, t);
        // Splinters.
        if self.pl.alive && (self.pl.p - c.p).len() < 1.1 { let d = (self.pl.p - c.p).norm(); self.by = BY_BLAST; self.nick(d, 0.5) }
    }
}
