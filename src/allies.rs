// What the soldiers do once they are friends, besides fighting: put up
// barricades while there is time, look after the wounded, and talk.
use crate::math::*;
use crate::mate::*;
use crate::side::*;
use crate::sim::*;
use crate::stand::*;

/// Where they block the ways to the machine, and whether across or along.
const WORKS: [(V2, bool); 6] = [
    (v2(-2.0, -14.5), false), (v2(2.0, -14.5), false), (v2(-9.5, -12.5), false), (v2(9.5, -12.5), false),
    (v2(-6.0, -10.0), true), (v2(6.0, -10.0), true),
];
/// How many of them build, how long one barricade takes, and how long they try to get there.
const HANDS: usize = 3;
const WORK: f32 = 2.6;
const PATIENCE: f32 = 20.0;
/// What they say when met, and on other occasions. The texts are in `story`.
pub const SAY_ALLY: u8 = 70;
const HELLOS: u8 = 8;
const SAY_DONE: u8 = SAY_ALLY + 8;
const SAY_HOLD: u8 = SAY_ALLY + 9;
const SAY_LOW: u8 = SAY_ALLY + 10;
const SAY_PATCH: u8 = SAY_ALLY + 11;
#[cfg(test)]
pub const ALLY_SAYS: u8 = 12;

#[derive(Clone, Copy)]
struct Hand { id: u16, work: u8, t: f32, home: V2 }
#[derive(Clone, Copy)]
pub struct Allies {
    /// Who has said hello, by place in `en`, and until the next word.
    met: u64, hush: f32, hello: u8,
    hands: [Hand; HANDS], /// The next place to try, and those that are done, a bit each.
    next: u8, done: u8,
    low: bool, patch: f32,
}
pub const ALLIES0: Allies = Allies { met: 0, hush: 2.0, hello: 0, hands: [Hand { id: 0, work: 0, t: 0.0, home: V2::ZERO }; HANDS], next: 0, done: 0, low: false, patch: 0.0 };

fn friend(e: &Enemy) -> bool { e.live && e.side == TEAM_SIDE && human(e.kind) && e.kind != TURRET && e.spawn <= 0.0 }

impl World {
    pub fn step_allies(&mut self, dt: f32) {
        if !self.stand.peace { return }
        let me = self.pl.p;
        self.allies.hush -= dt;
        if self.allies.hush <= 0.0 && self.stand.act == PREPARE {
            // The first time they are close to somebody.
            if let Some(i) = (0..MAX_ENEMIES).find(|&i| friend(&self.en[i]) && self.allies.met & 1 << (i & 63) == 0 && (self.en[i].p - me).len() < 4.5) {
                let e = self.en[i];
                self.allies.met |= 1 << (i & 63);
                self.allies.hush = 3.2;
                self.en[i].face = (me - e.p).angle();
                self.say(e.p, SAY_ALLY + self.allies.hello % HELLOS);
                self.allies.hello += 1;
            }
        }
        if self.stand.act == SWARM && self.stand.engine < RULES.engine * 0.5 && !self.allies.low {
            self.allies.low = true;
            if let Some(e) = self.en.iter().filter(|e| friend(e)).min_by(|a, b| (a.p - me).len2().total_cmp(&(b.p - me).len2())) { let p = e.p; self.say(p, SAY_LOW) }
        }
        if self.stand.act == PREPARE { for k in 0..HANDS { self.lend_hand(k, dt) } }
        else if self.stand.act == SWARM { for k in 0..HANDS { let h = self.allies.hands[k]; if h.id != 0 { if let Some(i) = self.by_id(h.id) { self.en[i].post = Some(h.home) } self.allies.hands[k].id = 0 } } }
    }
    /// One of those who build: takes the next place, goes there, puts up a barricade.
    fn lend_hand(&mut self, k: usize, dt: f32) {
        let h = self.allies.hands[k];
        let Some(i) = self.by_id(h.id).filter(|&i| h.id != 0 && friend(&self.en[i])) else {
            self.allies.hands[k].id = 0;
            let taken = |n: u8| self.allies.done & 1 << n != 0 || self.allies.hands.iter().any(|h| h.id != 0 && h.work == n);
            let Some(work) = (0..WORKS.len() as u8).map(|n| (self.allies.next + n) % WORKS.len() as u8).find(|&n| !taken(n)) else { return };
            if self.stand.t < 6.0 { return }
            let at = WORKS[work as usize].0;
            let busy = |id: u16| self.allies.hands.iter().any(|h| h.id == id);
            let Some(i) = (0..MAX_ENEMIES).filter(|&i| { let e = &self.en[i]; friend(e) && e.rival == 0 && matches!(e.kind, DRIFTER | SPLITTER) && !busy(e.id) })
                .min_by(|&a, &b| (self.en[a].p - at).len2().total_cmp(&(self.en[b].p - at).len2())) else { return };
            let e = &mut self.en[i];
            self.allies.hands[k] = Hand { id: e.id, work, t: 0.0, home: e.post.unwrap_or(e.p) };
            self.allies.next = work + 1;
            let to = self.wanted_at(&self.en[i]).map(|p| self.open_near(p));
            if let Some(p) = to { (self.en[i].goal, self.en[i].way_t) = (p, 0.0) }
            return;
        };
        let (at, turned) = WORKS[h.work as usize];
        let e = self.en[i];
        let there = (e.p - at).len() < 1.9;
        self.allies.hands[k].t += if there { dt } else { dt * WORK / PATIENCE };
        if there {
            self.en[i].face = (at - e.p).angle();
            if (h.t * 4.0) as i32 != ((h.t + dt) * 4.0) as i32 { self.emit(EV_WELD, at, 0.5, V2::ZERO, 0.0, 0.0) }
        }
        if self.allies.hands[k].t < WORK { return }
        if there && self.allies.hands[k].t < WORK * 3.0 && !self.has_room(J_OWN_WALL, at, turned) { return }
        if there && self.has_room(J_OWN_WALL, at, turned) {
            self.raise_wall(at, turned);
            self.allies.done |= 1 << h.work;
            self.emit(EV_LAND, at, 0.4, V2::ZERO, 0.0, 0.0);
            if h.work % 3 == 0 { self.say(e.p, SAY_DONE) }
        }
        self.en[i].post = Some(h.home);
        self.en[i].goal = h.home;
        self.allies.hands[k].id = 0;
    }
    /// Where the one at `i` is wanted for building, if anywhere.
    pub fn wanted_at(&self, e: &Enemy) -> Option<V2> {
        if !self.stand.peace || self.stand.act != PREPARE { return None }
        self.allies.hands.iter().find(|h| h.id == e.id && h.id != 0).map(|h| { let (at, turned) = WORKS[h.work as usize]; let d = ENGINE - at; at + if turned { v2(1.3 * d.x.signum(), 0.0) } else { v2(0.0, 1.3 * d.y.signum()) } })
    }
    /// A medic who is a friend goes to whoever of the team is hurt. Where to
    /// walk, or nothing when nobody needs them.
    pub fn tend(&mut self, i: usize, dt: f32) -> Option<V2> {
        let e = self.en[i];
        if e.side != TEAM_SIDE || !self.stand.on { return None }
        self.allies.patch -= dt;
        let hurt = |hp: i32, max: i32| hp < max;
        let mut best: (f32, V2, usize) = (18.0, V2::ZERO, usize::MAX);
        if self.pl.alive && hurt(self.pl.hp, self.pl.max_hp) { best = ((self.pl.p - e.p).len().min(17.0) * 0.7, self.pl.p, MAX_MATES) }
        for (k, m) in self.mates[..MAX_MATES].iter().enumerate() {
            let l = (m.p - e.p).len();
            if m.live && m.down <= 0.0 && m.kind != TURRET && hurt(m.hp, self.site.pack[m.f as usize].max_hp) && l < best.0 { best = (l, m.p, k) }
        }
        if best.2 == usize::MAX { return None }
        let d = best.1 - e.p;
        if d.len() > 1.7 { return Some(self.walk(i, best.1) * (STATS[e.kind as usize].speed * 1.2)) }
        self.en[i].face = d.angle();
        if self.allies.patch <= 0.0 {
            self.allies.patch = 5.0;
            if best.2 == MAX_MATES { self.pl.hp += 1; self.say(e.p, SAY_PATCH) } else { self.mates[best.2].hp += 1 }
            self.emit(EV_HEAL, best.1, 0.6, V2::ZERO, 0.0, 0.0);
        }
        Some(V2::ZERO)
    }
    /// They call out once when the swarm comes.
    pub fn allies_brace(&mut self) {
        if !self.stand.peace { return }
        let me = self.pl.p;
        if let Some(p) = self.en.iter().filter(|e| friend(e)).min_by(|a, b| (a.p - me).len2().total_cmp(&(b.p - me).len2())).map(|e| e.p) { self.say(p, SAY_HOLD) }
    }
}
