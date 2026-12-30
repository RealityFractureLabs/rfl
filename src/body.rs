// The body: standing, crouched or flat on the ground, where a round hits it,
// and pushing crates along.

use crate::math::*;
use crate::sim::*;

pub const UP: u8 = 0;
pub const CROUCH: u8 = 1;
pub const PRONE: u8 = 2;

/// Seconds after a shot in which a crouched head is still above the half wall.
const PEEK: f32 = 0.45;
/// How fast a crate slides, in m/s.
const PUSH: f32 = 1.9;

impl World {
    /// One key goes down in two steps and up again. Running, a dash or a jump
    /// gets the player up as well.
    pub fn step_stance(&mut self, cmd: &Cmd) {
        let pl = &mut self.pl;
        if cmd.manual { pl.manual = true }
        // One press lasts for all the small steps of a frame.
        if cmd.stance && !pl.low_key { pl.stance = (pl.stance + 1) % 3; pl.duck = pl.stance != UP }
        pl.low_key = cmd.stance;
        if pl.sprint || pl.dash_t > 0.0 || cmd.jump || pl.z > 0.0 { pl.stance = UP }
    }
    /// How fast the player moves in this posture.
    pub fn stance_pace(&self) -> f32 { match self.pl.stance { CROUCH => 0.62, PRONE => 0.3, _ if self.pl.duck => 0.72, _ => 1.0 } }
    /// The height enemies must see to see the player. Whoever shoots over a
    /// half wall shows their head.
    pub fn eye(&self) -> f32 {
        if self.pl.stance == PRONE { 0.3 } else if self.pl.duck && (self.pl.stance == UP || self.pl.up_t > PEEK) { 0.6 } else { CHEST + self.pl.z * 0.6 }
    }
    /// Harder to notice when low.
    pub fn stealth(&self) -> f32 { match self.pl.stance { CROUCH => 0.7, PRONE => 0.35, _ => 1.0 } }

    /// Down behind a half wall. With the keyboard the player decides; otherwise
    /// it happens by itself while anyone might shoot over it, and firing means
    /// standing up.
    pub fn take_cover(&mut self) {
        if self.pl.stance != UP || self.pl.manual { self.pl.duck = self.pl.stance != UP; return }
        let me = self.pl.p;
        self.pl.duck = self.pl.z == 0.0 && self.pl.ground == 0.0 && self.pl.up_t > 0.35 && !self.pl.sprint && self.pl.dash_t <= 0.0
            && self.en.iter().any(|e| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && !beast(e.kind) && (e.p - me).len() < SIGHT && self.half_cover(me, e.p).is_some());
    }

    /// A round that would hit the player meets the half wall instead: always
    /// when flat behind it, every other time when crouched.
    pub fn saved(&mut self, from: V2) -> bool {
        if self.pl.z > 0.1 || self.half_cover(self.pl.p, from).is_none() { return false }
        let odds = match (self.pl.stance, self.pl.manual) { (PRONE, _) => 1.0, (CROUCH, _) => 0.5, (_, true) => 0.2, _ if self.pl.duck => 1.0, _ => 0.55 };
        let ok = self.rng.f() < odds;
        if ok { self.missed(from) }
        ok
    }
    fn missed(&mut self, from: V2) {
        let n = (from - self.pl.p).norm();
        self.emit(EV_DUCK, self.pl.p + n * 0.6, 0.85, n, 0.0, 0.0);
    }

    /// An enemy round reaches the player. True when it ends there.
    pub fn struck(&mut self, i: usize) -> bool {
        let o = self.orbs[i];
        let dir = o.v.norm();
        if o.banked { self.by = BY_WALL; self.nick(dir, 0.34); return true }
        let from = o.p - dir * 3.0;
        if self.parry(i) { return false }
        if o.z > LOW && self.saved(from) { return true }
        // In the open a low target is a small one, unless the gun is right there.
        let close = self.by_id(o.from).is_some_and(|k| (self.en[k].p - self.pl.p).len() < 3.0);
        let over = if close { 0.0 } else { match self.pl.stance { PRONE => 0.5, CROUCH => 0.2, _ => 0.0 } };
        if self.rng.f() < over { self.orbs[i].over = true; self.missed(from); return false }
        self.by = BY_SHOT;
        let side = (self.pl.p - o.p).dot(dir.perp()).abs() / (o.r + self.pl.r * 0.8);
        if side > 0.66 {
            // An arm: it hurts, and spoils the aim. The second time it counts.
            self.pl.focus = 0.0;
            self.nick(dir, 0.5);
        } else if o.z > LOW && side < 0.35 && self.rng.f() < 0.15 {
            // The head, which no vest covers.
            self.emit(EV_GRAZE, self.pl.p, 1.0, dir, 2.0, 0.0);
            self.hurt_player(if self.deadly { self.pl.max_hp.max(2) } else { 2 }, dir);
        } else { self.hurt_player(1, dir) }
        true
    }

    /// Walking against a crate slides it along, as long as there is room.
    pub fn shove(&mut self, k: usize, n: V2, mv: V2, dt: f32) {
        let c = self.cover[k];
        if c.surf != Surf::Crate || (c.hx - c.hy).abs() > 0.1 || self.pl.z > 0.1 || self.pl.stance != UP || self.pl.sprint || mv.dot(n) > -0.55 { return }
        let d = if n.x.abs() > n.y.abs() { v2(-n.x.signum(), 0.0) } else { v2(0.0, -n.y.signum()) };
        let p = c.p + d * (PUSH * dt);
        if p.x.abs() + c.hx > self.hw || p.y.abs() + c.hy > self.hh { return }
        let hits = |q: V2, x: f32, y: f32| (p.x - q.x).abs() < c.hx + x && (p.y - q.y).abs() < c.hy + y && (p - q).dot(d) < 0.0;
        if self.cover[..self.top].iter().enumerate().any(|(j, o)| j != k && o.live && !(o.door() && o.h < 0.5) && hits(o.p, o.hx - 0.02, o.hy - 0.02)) { return }
        if self.portal.live && hits(self.portal.p, 0.9, 0.9) { return }
        if self.en.iter().any(|e| e.live && e.spawn <= 0.0 && hits(e.p, e.r * 0.7, e.r * 0.7)) { return }
        for b in self.barrels.iter_mut().filter(|b| b.live && hits(b.p, 0.45, 0.45)) { b.v += d * (12.0 * dt) }
        self.cover[k].p = p;
        self.pl.v = self.pl.v.clamp_len(PUSH);
        self.pl.push_t -= dt;
        if self.pl.push_t <= 0.0 {
            self.pl.push_t = 0.32;
            self.grid_t = 0.0;
            self.emit(EV_TREAD, p, 0.0, V2::ZERO, 1.5, 0.0);
            self.noise(p, 4.0);
        }
    }
    /// Something stands in a doorway: the door stays open.
    pub fn jammed(&self, c: &Cover) -> bool {
        self.cover[..self.top].iter().any(|o| o.live && o.surf == Surf::Crate && (o.p.x - c.p.x).abs() < c.hx + o.hx && (o.p.y - c.p.y).abs() < c.hy + o.hy)
    }
}

impl World {
    /// What the player could learn from how they died.
    pub fn lesson(&self) -> &'static str {
        match self.by {
            BY_BLAST => "Blown up. Move when somebody calls out a grenade",
            BY_TOUCH => "Caught up close. Shoot it early, or dash out of its way",
            BY_LASER => "A laser. When a red line finds you, get behind a wall",
            BY_KNIFE => "Somebody got behind you. The scanner shows who moves",
            BY_FIRE => "Burned. Jump over flames, or go round",
            BY_GAS => "Gas. Leave the cloud at once",
            BY_SMOKE => "Choked. Black smoke kills: stay upwind of a fire, or lie low",
            BY_WALL => "Rounds bounce off walls. Keep some distance to them",
            _ if self.behind => "Shot from behind. Look round before you go on",
            _ if self.pl.stance == 0 => "Shot standing up. Duck behind the green half walls",
            _ => "Shot. Lean out, fire, and duck again before they aim",
        }
    }
}
