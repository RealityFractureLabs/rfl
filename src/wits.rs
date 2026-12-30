// What makes soldiers look as if they thought about it: they come up from
// cover to cover, walk behind a shield, go round through smoke, pull their
// wounded out of the fire, and lose heart when it goes badly.
use crate::knobs::*;
use crate::hunt::*;
use crate::math::*;
use crate::sim::*;
use crate::squad::*;
use crate::tactics::*;

/// Pulling somebody who can't walk out of the fire.
pub const T_DRAG: u8 = 21;
/// Moving up behind somebody's shield.
pub const T_STACK: u8 = 22;

/// What is called out, after everybody else's lines.
pub const SAY_WITS: u8 = 90;
pub const SAY_PINNED: u8 = 90;
pub const SAY_DRAG: u8 = 91;
pub const SAY_BACK: u8 = 92;
pub const SAY_LEADER: u8 = 93;
pub const SAY_SCREEN: u8 = 94;
pub const SAY_STACK: u8 = 95;
pub const SAY_REAR: u8 = 96;
pub const SAY_CHOKE: u8 = 97;
pub const SAY_PANIC: u8 = 98;
pub const LINES: [&str; 9] = ["I'm pinned down!", "I've got you!", "Fall back!", "He's dead! What now?", "Smoke, then go round!", "Stay behind the shield!", "Behind you!", "Can't breathe!", "Get me out of here!"];

const TICK: f32 = 0.4;
/// Losses, shrinking over time, at which they pull out.
const ENOUGH: f32 = 3.0;
const SHIELD_DIST: f32 = 9.0;

#[derive(Clone, Copy)]
pub struct Wits {
    /// Losses that still weigh on them, seconds until the next screen of
    /// smoke, until they may fall back again, and who gave the last orders.
    pub lost: f32, pub screen_t: f32, pub back_t: f32, pub lead: u16,
}
pub const WITS0: Wits = Wits { lost: 0.0, screen_t: 6.0, back_t: 0.0, lead: 0 };

impl World {
    /// How far a soldier fights: further out in the open.
    pub fn eyes(&self, e: &Enemy) -> f32 { k(EYES) * if self.site.on { SIGHT * e.far.clamp(1.0, 1.6) } else { SIGHT } }

    pub fn think_squad(&mut self) {
        let w = &mut self.wits;
        w.lost = (w.lost - TICK * 0.11).max(0.0);
        w.screen_t -= TICK;
        w.back_t -= TICK;
        self.fall_back();
        self.send_drag();
    }

    // ---- moving up ---------------------------------------------------------

    /// The next place on the way to where they were told somebody is: from one
    /// bit of cover to the next, each on their own side of the way.
    pub fn hop(&mut self, i: usize) -> Option<V2> {
        let e = self.en[i];
        let d = e.last - e.p;
        if !self.site.on || d.len() < 8.5 { return None }
        let (dir, side) = (d.norm(), (e.id % 3) as f32 - 1.0);
        let mut best = (0.0f32, None);
        for _ in 0..22 {
            let q = Self::centre(Self::cell(e.p + dir.rot(side * 0.45 + self.rng.range(-0.8, 0.8)) * self.rng.range(3.5, 8.5)));
            let on = d.len() - (e.last - q).len();
            if on < 1.5 || (e.last - q).len() < 6.0 || !self.open_cell(Self::cell(q)) { continue }
            let hidden = self.half_cover(q, e.last).is_some() || !self.los(q, e.last, CHEST, 0.0);
            let score = on * 0.35 + if hidden { 4.0 } else { 0.0 } - if self.en.iter().any(|o| o.live && o.id != e.id && (o.goal - q).len2() < 3.0) { 3.0 } else { 0.0 };
            if score > best.0 && self.walkable(e.p, q, 0.3) { best = (score, Some(q)) }
        }
        best.1
    }

    /// Somebody with a shield between them and the player.
    pub fn shield_for(&self, i: usize) -> Option<usize> {
        let e = self.en[i];
        let foe = self.prey(&e);
        (0..MAX_ENEMIES).find(|&j| {
            let o = &self.en[j];
            j != i && o.live && o.kind == WARDEN && o.side == e.side && o.spawn <= 0.0 && o.stun <= 0.0 && o.info < FIGHT
                && (o.p - e.p).len() < SHIELD_DIST && (o.p - foe).len() > 6.5 && (o.p - foe).len() < (e.p - foe).len() + 2.0
                && self.en.iter().filter(|q| q.live && q.state == T_STACK && q.n as usize == j).count() < 2
        })
    }
    pub fn take_shield(&mut self, i: usize) -> bool {
        let Some(j) = self.shield_for(i) else { return false };
        let e = &mut self.en[i];
        (e.state, e.n, e.t, e.cd, e.burst) = (T_STACK, j as u8, 9.0, e.cd.max(0.9), 0);
        let p = e.p;
        self.say(p, SAY_STACK);
        true
    }
    /// One step behind the shield, and a few wild rounds past it now and then.
    pub fn think_stack(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let o = self.en[e.n as usize % MAX_ENEMIES];
        let foe = self.prey(&e);
        let d = foe - o.p;
        if !o.live || o.kind != WARDEN || o.stun > 0.0 || e.t <= 0.0 || d.len() < 5.5 || e.fear > e.nerve {
            let e = &mut self.en[i];
            (e.state, e.n, e.role, e.cd) = (T_PICK, 2, R_PUSH, 0.3);
            return V2::ZERO;
        }
        let side = if e.id % 2 == 0 { 1.0 } else { -1.0 };
        let post = o.p - d.norm() * (o.r + e.r + 0.18) + d.norm().perp() * (0.28 * side);
        let dir = (foe - e.p).norm();
        self.en[i].face = e.face + wrap_angle(dir.angle() - e.face).clamp(-8.0 * dt, 8.0 * dt);
        if self.en[i].cd <= 0.0 && (post - e.p).len() < 1.0 && self.sight(e.p, foe, CHEST, 0.0) && !self.own_in_line(e.side, e.p, dir, (foe - e.p).len()) {
            let q = &mut self.en[i];
            if q.burst == 0 { q.burst = 4 }
            q.burst -= 1;
            q.cd = if q.burst == 0 { 2.4 } else { 0.13 };
            self.spray_past(i, dir, 0.2);
        }
        ((post - e.p) * 4.0).clamp_len(STATS[e.kind as usize].speed * 1.2)
    }
    /// A round that is meant to keep heads down more than to hit.
    fn spray_past(&mut self, i: usize, dir: V2, wide: f32) {
        let e = self.en[i];
        let shot = dir.rot(self.rng.range(0.04, wide) * if self.rng.f() < 0.5 { 1.0 } else { -1.0 });
        self.orb(e.p + shot * (e.r + 0.1), shot * ENEMY_SHOT, e.id, CHEST, 0, e.side);
        self.emit(EV_SPIT, e.p + shot * e.r, 0.6, shot, 0.0, 0.0);
    }
    /// The one with the shield shoots badly, but what they lob is meant.
    pub fn shield_arm(&mut self, i: usize, dt: f32) {
        let e = self.en[i];
        self.en[i].nade -= dt;
        if !e.foe || e.info > 1.5 || e.stun > 0.0 || e.fear > e.nerve { return }
        let foe = self.prey(&e);
        let d = foe - e.p;
        let l = d.len();
        if self.en[i].nade <= 0.0 && l > 4.5 && l < 12.0 && self.los(e.p, foe, HIGH - 0.1, 0.0) {
            self.en[i].nade = self.rng.range(5.5, 8.0);
            let lead = if e.prey { V2::ZERO } else { self.pl.v * 0.45 };
            let miss = self.rng.dir() * self.rng.range(0.0, 0.7);
            let to = self.lob_clamp(foe + lead + miss);
            self.throw(e.p, 1.2, to, 1.3 * self.patience().min(1.3), 2.5, 24.0, OWN_ENEMY, 0, false);
            self.emit(EV_LOB, e.p, 1.2, to, 1.0, 0.0);
            self.say(e.p, 2);
            self.en[i].cd = 1.6;
        } else if self.en[i].cd <= 0.0 && l < self.eyes(&e) && l > 2.5 && self.sight(e.p, foe, CHEST, 0.0) && wrap_angle(d.angle() - e.face).abs() < 0.4 && !self.own_in_line(e.side, e.p, d.norm(), l) {
            self.en[i].cd = self.rng.range(1.1, 2.0);
            self.spray_past(i, d.norm(), 0.3);
        }
    }
    /// A round struck a shield. Some come back, and from close by they come back
    /// at whoever fired.
    pub fn off_shield(&mut self, j: usize, b: &Shot) {
        let e = self.en[j];
        if k(RICO) == 0.0 { return }
        if self.rng.f() > if b.dmg > 40.0 { 0.9 } else { 0.4 } { return }
        let back = b.from - b.p;
        let near = back.len() < 3.6;
        let wide = if near { 0.16 } else { 0.7 };
        let dir = (back.norm() + from_angle(e.face) * if near { 0.1 } else { 0.5 }).norm().rot(self.rng.range(-wide, wide));
        self.orb(b.p + dir * 0.25, dir * (ENEMY_SHOT * 0.7), e.id, 0.6, 0, e.side);
        let p = b.p;
        if let Some(o) = self.orbs.iter_mut().find(|o| o.live && o.life == 4.0 && o.from == e.id && (o.p - p).len() < 0.3) { (o.banked, o.life) = (!near, 0.5) }
        self.emit(EV_RICO, p, 0.7, dir, 1.0, 0.0);
    }

    // ---- smoke -------------------------------------------------------------

    /// A wall of smoke before the player, and the flanks go when it stands.
    /// Those who cover fire into it, so that heads stay down.
    pub fn screen(&mut self, who: &[usize], at: V2, base: f32) -> bool {
        if self.wits.screen_t > 0.0 || !(self.wave >= 3 || self.site.on) || self.rng.f() > 0.65 { return false }
        let to = [0.0, 1.0, -1.0].map(|k: f32| self.lob_clamp(at + from_angle(base + k * 1.05) * 4.4));
        let fit = |w: &World, i: usize| { let e = &w.en[i]; !matches!(e.kind, CHARGER | WARDEN) && !matches!(e.state, T_AIM | T_FIRE) && (e.p - to[0]).len() < 15.0 && w.los(e.p, to[0], HIGH - 0.1, 0.0) };
        let Some(&i) = who.iter().find(|&&i| fit(self, i)) else { return false };
        self.wits.screen_t = 26.0;
        let from = self.en[i].p;
        for (k, q) in to.into_iter().enumerate() {
            self.toss(from, 0.9, q, 1.0 + 0.12 * k as f32, SMOKE, OWN_ENEMY);
            self.emit(EV_LOB, from, 0.9, q, 1.0, 0.0);
        }
        self.storm_in(2.2);
        self.say(from, SAY_SCREEN);
        self.emit(EV_ORDER, from, 1.2, V2::ZERO, self.en[i].kind as f32, 1.0);
        true
    }

    // ---- losing heart ------------------------------------------------------

    /// Somebody of theirs has fallen.
    pub fn mourn(&mut self, i: usize) {
        let e = self.en[i];
        if !human(e.kind) || !e.foe { return }
        let lead = e.id == self.wits.lead || e.elite || e.rank != 0;
        self.wits.lost += if lead { 2.0 } else { 1.0 };
        if !lead { return }
        let mut said = false;
        for j in 0..MAX_ENEMIES {
            let o = self.en[j];
            if j == i || !o.live || o.side != e.side || !human(o.kind) || o.rank != 0 || (o.p - e.p).len() > 10.0 { continue }
            self.en[j].fear += 0.7;
            if !said { said = true; self.say(o.p, SAY_LEADER) }
        }
    }
    /// Too many down and few left: smoke at their feet, and they are gone.
    /// They come back from somewhere else.
    fn fall_back(&mut self) {
        if self.wits.lost < ENOUGH || self.wits.back_t > 0.0 || !self.pl.alive { return }
        let at = self.pl.p;
        let mut who = [0usize; 6];
        let mut n = 0;
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || e.spawn > 0.0 || e.wound || e.rank != 0 || !matches!(e.kind, DRIFTER | SPLITTER | SPITTER | MORTAR) || e.info > FIGHT || matches!(e.state, T_GIVE | T_STAB) || (e.p - at).len() > 16.0 { continue }
            if n == who.len() { return }
            who[n] = i;
            n += 1;
        }
        // Many are still brave, and one alone gives up or fights.
        if n < 2 || n as f32 > self.wits.lost + 1.0 { return }
        (self.wits.lost, self.wits.back_t) = (0.0, 25.0);
        let mid = { let mut s = V2::ZERO; for &i in &who[..n] { s += self.en[i].p } s * (1.0 / n as f32) };
        let from = self.en[who[0]].p;
        for k in [-1.0f32, 1.0] {
            let to = self.lob_clamp(mid + (at - mid).norm().rot(0.8 * k) * 2.6);
            self.toss(from, 0.9, to, 0.6, SMOKE, OWN_ENEMY);
            self.emit(EV_LOB, from, 0.9, to, 1.0, 0.0);
        }
        self.say(from, SAY_BACK);
        self.squad.plan = self.squad.plan.max(9.0);
        self.squad.hold = 0.0;
        for (k, &i) in who[..n].iter().enumerate() {
            self.pick_cover(i, true);
            let e = &mut self.en[i];
            (e.state, e.t, e.cd, e.role, e.task, e.n) = (T_RUN, 4.0, 3.5, R_NONE, 0, 2);
            e.fear = e.fear.max(e.nerve + 0.4);
            // One of them does not run far, but goes round.
            if k == 0 { self.squad.sneak = self.squad.sneak.min(3.0) }
        }
    }

    // ---- the wounded -------------------------------------------------------

    fn send_drag(&mut self) {
        if self.en.iter().filter(|e| e.live && e.state == T_DRAG).count() >= 2 { return }
        for j in 0..MAX_ENEMIES {
            let w = self.en[j];
            if !w.live || !w.foe || !w.wound || !w.down || (w.goal - w.p).len() < 1.2 || self.en.iter().any(|e| e.live && e.state == T_DRAG && e.n as usize == j) { continue }
            let fit = |e: &Enemy| e.live && e.side == w.side && e.spawn <= 0.0 && !e.wound && e.rank == 0 && matches!(e.kind, DRIFTER | SPLITTER | GUARD) && e.fear < e.nerve * 0.9 && e.stun <= 0.0
                && !matches!(e.state, T_AIM | T_FIRE | T_SNEAK | T_STAB | T_GIVE | T_FETCH | T_STACK | T_DRAG | T_SHOVE | crate::watch::T_CALL | crate::site::T_UP) && (e.p - w.p).len() < 9.0;
            let Some(i) = (0..MAX_ENEMIES).filter(|&i| i != j && fit(&self.en[i])).min_by(|&a, &b| (self.en[a].p - w.p).len2().total_cmp(&(self.en[b].p - w.p).len2())) else { continue };
            let e = &mut self.en[i];
            (e.state, e.n, e.t, e.way_t) = (T_DRAG, j as u8, 12.0, 0.0);
            let p = e.p;
            self.say(p, SAY_DRAG);
            return;
        }
    }
    pub fn think_drag(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let j = e.n as usize % MAX_ENEMIES;
        let w = self.en[j];
        let speed = STATS[e.kind as usize].speed;
        let d = w.p - e.p;
        let there = (w.goal - w.p).len() < 1.5;
        if !w.live || !w.wound || there || e.t <= 0.0 || e.fear > e.nerve * 1.5 {
            if there && w.live { let o = &mut self.en[j]; (o.goal, o.down) = (w.p, false) }
            let o = &mut self.en[i];
            (o.state, o.n, o.cd) = (T_PICK, 2, 0.4);
            return V2::ZERO;
        }
        let face = |s: &mut World, d: V2| s.en[i].face = e.face + wrap_angle(d.angle() - e.face).clamp(-8.0 * dt, 8.0 * dt);
        let grip = e.r + w.r + 0.25;
        if d.len() > grip + 0.25 && self.en[j].held <= 0.0 {
            let g = if d.len() < 1.6 { d.norm() } else { self.walk(i, w.p) };
            if g != V2::ZERO { face(self, g) }
            return g * (speed * 1.3);
        }
        // Backwards, with both hands full.
        self.en[j].held = 0.25;
        let pull = if d.len() > grip { d.norm() * -1.0 } else { V2::ZERO };
        self.en[j].v = self.en[j].v.lerp(pull * speed * 0.8, 1.0 - decay(12.0, dt));
        face(self, d);
        let g = if (w.goal - e.p).len() < 0.5 { V2::ZERO } else { self.walk(i, w.goal) };
        g * (speed * if d.len() > grip + 0.5 { 0.15 } else { 0.55 })
    }

    // ---- shock -------------------------------------------------------------

    /// The wave that goes out beyond the fire: it throws people off their feet.
    /// Next to a rocket it does more than that.
    pub fn shock(&mut self, b: &Blast) {
        let rocket = b.shock != 0;
        let (reach, k) = if rocket { (b.r * 2.5, 1.0) } else { (b.r * 1.6, 0.45) };
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || e.spawn > 0.0 || matches!(e.kind, BOSS | TURRET) || !e.foe && b.owner == OWN_PLAYER { continue }
            let d = e.p - b.p;
            let l = d.len() - e.r;
            if l > reach || l < b.r && !rocket || !self.los(b.p, e.p, b.z.max(e.z) + 0.5, 0.0) { continue }
            let f = 1.0 - (l / reach).clamp(0.0, 1.0);
            let e = &mut self.en[i];
            e.v += d.norm() * (17.0 * k * f / e.mass.sqrt());
            e.vz = e.vz.max(6.0 * k * f / e.mass.sqrt());
            (e.kb, e.stun, e.fear) = (e.kb.max(0.5 * k), e.stun.max(1.2 * k * f), e.fear + 0.6);
        }
        if !self.pl.alive || self.cleared { return }
        let d = self.pl.p - b.p;
        let l = d.len() - self.pl.r;
        if l > reach || !self.los(b.p, self.pl.p, b.z.max(self.pl.z) + 0.5, 0.0) { return }
        let n = if d.len() > 0.05 { d.norm() } else { self.pl.face * -1.0 };
        let f = 1.0 - (l / reach).clamp(0.0, 1.0);
        // Those who throw a grenade know how to stand.
        let k = if b.owner == OWN_PLAYER && !rocket { 0.35 } else { k };
        self.pl.v += n * (24.0 * k * f);
        if f * k > 0.2 {
            self.pl.vz = self.pl.vz.max(6.5 * k * f);
            self.pl.slide = self.pl.slide.max(0.7 * k);
            self.pl.focus = 0.0;
        }
        // Your own rocket at your own feet.
        if b.shock == 1 && l < b.r * 0.5 {
            self.by = BY_BLAST;
            self.pl.inv = 0.0;
            self.hurt_player(9, n);
            if !self.pl.alive || self.site.on { self.emit(EV_GIB, b.p + d, 0.6, n, 99.0, 0.0) }
        }
    }
}
