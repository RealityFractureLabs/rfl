// The squad: up to four who worked here until a moment ago. They walk behind the
// player, hold a room when told to, and shoot once there is something to shoot at.
use crate::knobs::*;
use crate::drive::*;
use crate::hunt::*;
use crate::math::*;
use crate::sim::*;
use crate::site::FALLEN;
use crate::zone::{J_MOOD, J_SECTOR};

/// The whole squad.
pub const MAX_MATES: usize = 4;
/// Behind them, the sentry guns they have put up.
pub const SLOTS: usize = MAX_MATES + 8;
const GUN_HP: i32 = 6;
/// What can be asked of them. `J_GO` holds a place, or follows if the place is
/// where the player stands.
pub const J_GO: u8 = 0;
pub const J_STAY: u8 = 1;
pub const J_QUIET: u8 = 2;
pub const J_WALL: u8 = 3;
pub const J_GUN: u8 = 4;
pub const J_HEAL: u8 = 5;
pub const J_ATTACK: u8 = 6;
pub const J_FOLLOW: u8 = 7;
pub const J_SCOUT: u8 = 8;
pub const J_DRONE: u8 = 9;
pub const J_WITH: u8 = 15;
/// What the player builds themselves, in the gate mission.
pub const J_OWN_WALL: u8 = 40;
pub const J_OWN_GUN: u8 = 41;
pub const J_OWN_MINE: u8 = 42;
/// Barricades one engineer has material for in a base, and seconds for each.
const PLANKS: u8 = 3;
pub const BUILD: f32 = 3.0;
/// What they call, continuing `SAID` where the enemies' lines end.
pub const SAY_CONTACT: u8 = 11;
pub const SAY_GO: u8 = 12;
pub const SAY_COME: u8 = 13;
pub const SAY_CLEAR: u8 = 14;
pub const SAY_DOWN: u8 = 15;
pub const SAY_BUILD: u8 = 16;
pub const SAY_HELP: u8 = 17;
pub const SAY_HUSH: u8 = 18;
pub const SAY_FREE: u8 = 19;
pub const SAY_NONE: u8 = 20;
pub const SAY_WAY: u8 = 21;
pub const SAY_NOTHING: u8 = 22;
pub const SAY_MINE: u8 = 23;
pub const SAY_SCOUT: u8 = 24;
/// From here on it is the others again: giving up, and what they let slip.
pub const SAY_GIVE: u8 = 25;
pub const SAY_CLUE: u8 = 26;
pub const CLUES: u8 = 4;
pub const MATE_HP: i32 = 3;
/// Seconds somebody lies hurt before it is too late.
pub const BLEED: f32 = 30.0;

#[derive(Clone, Copy)]
pub struct Mate {
    pub live: bool, pub kind: u8, pub p: V2, pub v: V2, pub face: f32, pub hp: i32, pub inv: f32,
    /// Seconds left while down, and how far along the help is.
    pub down: f32, pub help: f32,
    /// Told to stay at `post`.
    pub hold: bool, pub post: V2,
    pub way: V2, pub way_t: f32, pub cd: f32, pub aim_t: f32, pub burst: u8, pub mark: u16,
    /// Seconds since the others saw this one shoot at them. Until then they
    /// take it for one of their own.
    pub loud: f32, pub care: f32, pub walk: f32,
    /// Holding: the door or the way in this one looks at.
    pub watch: V2,
    /// An engineer's material, and how far along a barricade is.
    pub planks: u8, pub guns: u8, pub build: f32,
    /// Nothing can be built at this one's post.
    pub bare: bool,
    /// Asked for by name: what, where and which way; who to attack; not to fire.
    pub job: u8, pub job_p: V2, pub job_d: V2, pub foe: u16, pub hush: bool,
    /// The job was this one's own idea: `drive`.
    pub own: bool, pub own_t: f32,
    /// A scout on the way back.
    pub news: bool,
    /// Corners and doors: `clear`.
    pub sweep: crate::clear::Sweep,
    /// In the compound: which fighter this is, seconds at a piece of work, and
    /// how long nothing has moved.
    pub f: u8, pub care_t: f32, pub stuck: f32,
    /// Always with the player: placing the others one by one skips this one.
    pub with: bool,
    /// Seconds a panic still lasts, below zero until the next can come.
    pub panic: f32,
    /// A second human in co-op, moved by the host from what they ask for.
    pub remote: bool,
    /// The sector of fire this one keeps.
    pub zone: crate::zone::Zone,
    /// How offensive they are about it: `zone::CALM` and up.
    pub mood: u8,
}
pub const MATE0: Mate = Mate { remote: false, with: false, panic: 0.0, zone: crate::zone::ZONE0, mood: 0, live: false, kind: 0, p: V2::ZERO, v: V2::ZERO, face: 0.0, hp: MATE_HP, inv: 0.0, down: 0.0, help: 0.0, hold: false, post: V2::ZERO, way: V2::ZERO, way_t: 0.0, cd: 0.0, aim_t: 0.0, burst: 0, mark: 0, loud: 99.0, care: 0.0, walk: 0.0, watch: V2::ZERO, planks: PLANKS, guns: 1, build: 0.0, bare: false, job: J_GO, job_p: V2::ZERO, job_d: V2::ZERO, foe: 0, hush: false, news: false, own: false, own_t: 0.0, sweep: crate::clear::SWEEP0, f: 0, care_t: 0.0, stuck: 0.0 };

impl World {
    /// The enemy at `i` changes sides.
    pub fn turn(&mut self, i: usize) {
        let e = self.en[i];
        let Some(m) = self.mates[..MAX_MATES].iter_mut().find(|m| !m.live) else { return };
        *m = Mate { live: true, kind: e.kind, p: e.p, face: e.face, post: e.p, way: e.p, ..MATE0 };
        self.en[i].live = false;
        if !self.lab { self.pl.turners -= 1 }
        self.score += STATS[e.kind as usize].score * 2;
        self.emit(EV_TURN, e.p, 1.0, V2::ZERO, e.kind as f32, 0.0);
    }
    /// Whoever follows comes along to the next level, patched up.
    pub fn gather_mates(&mut self) {
        let me = self.pl.p;
        for m in self.mates[MAX_MATES..].iter_mut() { m.live = false }
        for k in 0..MAX_MATES {
            // Those who were chosen are all back for the next base.
            if k < self.crew as usize && !self.site.on {
                let p = self.open_near(me + from_angle(2.0 + k as f32 * 1.6) * 1.4);
                self.mates[k] = Mate { with: self.mates[k].with, ..self.as_mate(k + 1, p) };
                continue;
            }
            if !self.mates[k].live { continue }
            let p = self.open_near(me + from_angle(2.0 + k as f32 * 1.6) * 1.4);
            let m = &mut self.mates[k];
            *m = Mate { live: true, kind: m.kind, p, way: p, post: p, ..MATE0 };
        }
    }
    /// Who an enemy is after: the player, or a follower that shot at them.
    pub fn prey(&self, e: &Enemy) -> V2 {
        if e.rival != 0 { return self.by_id(e.rival).map_or(e.last, |j| self.en[j].p) }
        if e.prey { if let Some(m) = self.mates.iter().filter(|m| m.live && m.down <= 0.0).min_by(|a, b| (a.p - e.last).len2().total_cmp(&(b.p - e.last).len2())) { if !self.site.on || (m.p - e.last).len() < 9.0 { return m.p } } if self.site.on { return e.last } }
        self.pl.p
    }
    pub fn sense_mate(&mut self, i: usize) {
        let e = self.en[i];
        self.en[i].prey = false;
        if !self.portal.live || !human(e.kind) || matches!(e.kind, ENGINEER | MEDIC) { return }
        for m in self.mates {
            if !m.live || m.down > 0.0 || m.loud > 7.0 { continue }
            let l = (m.p - e.p).len();
            let mine = (self.pl.p - e.p).len();
            if l > 12.0 || !self.sight(e.p, m.p, CHEST, 0.05) || (mine < l + 1.0 && self.sight(e.p, self.pl.p, self.eye(), 0.05)) { continue }
            let e = &mut self.en[i];
            if e.info > FIGHT { if !e.wound { e.state = T_PICK } e.cd = e.cd.max(0.4) }
            e.prey = true;
            e.info = 0.0;
            e.last = m.p;
            return;
        }
    }

    pub fn hit_mate(&mut self, p: V2, r: f32, _dmg: f32, dir: V2) -> bool {
        for k in 0..SLOTS {
            let m = self.mates[k];
            if !m.live || m.down > 0.0 || (m.p - p).len() > r + 0.34 { continue }
            if m.inv > 0.0 || self.mate_sidesteps(k, dir) { return true }
            if on(MATES_UNHURT) { return true }
            let site = self.fighter(&m);
            let o = &mut self.mates[k];
            o.inv = 0.5;
            o.hp -= 1;
            o.v += dir * 2.0;
            o.loud = 0.0;
            let down = o.hp <= 0;
            if m.kind == TURRET {
                // A gun does not bleed, it breaks.
                if down { o.live = false; self.emit(EV_BREACH, m.p, 0.6, V2::ZERO, 0.0, 0.0) } else { self.emit(EV_CLANG, m.p, 0.6, -dir, 0.0, 0.0) }
                return true;
            }
            if down { o.down = if site { FALLEN } else { BLEED }; o.help = 0.0 }
            self.emit(EV_BLOOD, m.p, 0.9, dir, m.kind as f32, 8.0);
            if down { self.emit(EV_MATE, m.p, 1.0, V2::ZERO, 2.0, 0.0); self.say(m.p, SAY_DOWN) }
            return true;
        }
        false
    }

    pub fn step_mates(&mut self, cmd: &Cmd, dt: f32) {
        if let Some(to) = cmd.order { self.order(to, if cmd.who == 0 { u8::MAX } else { cmd.who }, cmd.job, cmd.foe, cmd.dir) }
        for k in 0..MAX_MATES { if self.mates[k].live { if self.mates[k].remote { self.step_remote(k, dt) } else if self.fighter(&self.mates[k]) { self.step_fighter(k, dt) } else { self.step_mate(k, dt) } } }
        for k in MAX_MATES..SLOTS { if self.mates[k].live { self.step_sentry(k, dt) } }
        self.mind_back(dt);
    }

    /// An order for those in `who`, a bit each.
    fn order(&mut self, to: V2, who: u8, job: u8, foe: u16, dir: V2) {
        let mine = |k: usize| who & 1 << k != 0;
        let Some(first) = (0..MAX_MATES).find(|&k| mine(k) && self.mates[k].live) else { return };
        let me = self.pl.p;
        let job = if job == J_GO && (to - me).len() < 0.9 { J_FOLLOW } else { job };
        let voice = self.mates[first].p;
        if job == J_OWN { self.drive.off = !self.drive.off; self.emit(EV_MATE, voice, 0.1, V2::ZERO, 0.0, 0.0); return }
        // An order comes before whatever they had thought of themselves.
        for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) && m.own { (m.own, m.job, m.build) = (false, J_GO, 0.0) } }
        // Any other order ends a sector, but for holding fire.
        if !matches!(job, J_QUIET | J_MOOD) { for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { m.zone.on = false } } }
        let mut line = SAY_GO;
        let mut spot = to;
        match job {
            J_GO => {
                spot = self.open_near(to);
                // Behind the locked hall: say so, and stay.
                if !self.site.on && self.cut_off(voice, spot) { self.emit(EV_EMPTY, voice, 0.5, V2::ZERO, 0.0, 0.0); self.say(voice, crate::tactics::SAY_SHUT); return }
                for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { (m.job, m.foe) = (J_GO, 0) } }
                if who.count_ones() == 1 { self.post_one(first, to, spot) } else if self.site.on { self.site_posts(spot, who) } else { self.take_posts(spot, who) }
            }
            J_MOOD => {
                let mood = (self.mates[first].mood + 1) % 3;
                for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { (m.mood, m.foe) = (mood, 0) } }
                spot = voice;
            }
            J_SECTOR => { self.give_sector(first, to, dir); spot = self.mates[first].post }
            J_ATTACK => for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { (m.job, m.foe, m.hush, m.way_t) = (J_GO, foe, false, 0.0) } },
            J_QUIET => {
                // Together they all do the same.
                let hush = !self.mates[first].hush;
                for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { m.hush = hush; m.foe = 0 } }
                line = if hush { SAY_HUSH } else { SAY_FREE };
            }
            J_STAY => for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { (m.with, m.hold, m.post, m.watch, m.job, m.foe, m.bare) = (false, true, m.p, m.p + from_angle(m.face) * 5.0, J_GO, 0, false) } },
            J_WITH => {
                let on = !self.mates[first].with;
                for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { m.with = on; if on { (m.hold, m.post, m.way_t, m.build, m.job, m.foe) = (false, to, 0.0, 0.0, J_GO, 0) } } }
                line = if on { SAY_COME } else { SAY_GO };
            }
            J_WALL | J_GUN | J_HEAL => {
                let want = if job == J_HEAL { MEDIC } else { ENGINEER };
                let Some(k) = (0..MAX_MATES).find(|&k| mine(k) && self.mates[k].live && self.mates[k].kind == want) else { return };
                let dir = if dir.len2() > 0.1 { dir.norm() } else { crate::works::heading(self.plan_dir(job, to)) };
                let m = &mut self.mates[k];
                if job == J_WALL && m.planks == 0 || job == J_GUN && m.guns == 0 { self.emit(EV_EMPTY, voice, 0.5, V2::ZERO, 0.0, 0.0); self.say(voice, SAY_NONE); return }
                (m.job, m.job_p, m.job_d, m.build, m.way_t, m.foe) = (job, to, dir, 0.0, 0.0, 0);
                if job != J_HEAL { line = SAY_BUILD }
            }
            J_SCOUT => {
                let Some(k) = (0..MAX_MATES).find(|&k| { let m = &self.mates[k]; mine(k) && m.live && m.down <= 0.0 && !matches!(m.kind, ENGINEER | MEDIC) }) else { return };
                let m = &mut self.mates[k];
                (m.job, m.job_p, m.job_d, m.help, m.build, m.news, m.hold, m.foe, m.way_t) = (J_SCOUT, V2::ZERO, V2::ZERO, 0.0, 0.0, false, false, 0, 0.0);
                line = SAY_SCOUT;
            }
            J_DRONE => {
                let Some(k) = (0..MAX_MATES).find(|&k| mine(k) && self.mates[k].live && self.mates[k].kind == ENGINEER) else { return };
                if !self.launch_drone(self.mates[k].p, to) { self.emit(EV_EMPTY, voice, 0.5, V2::ZERO, 0.0, 0.0); self.say(voice, SAY_NONE); return }
            }
            _ => {
                for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if mine(k) { (m.hold, m.post, m.way_t, m.build, m.job, m.foe) = (false, to, 0.0, 0.0, J_GO, 0) } }
                line = SAY_COME;
            }
        }
        self.emit(EV_MATE, if matches!(job, J_FOLLOW | J_WITH | J_QUIET | J_STAY | J_SCOUT) { voice } else { spot }, 0.1, V2::ZERO, if job == J_FOLLOW { 0.0 } else { 1.0 }, 0.0);
        self.say(voice, line);
        if who.count_ones() == 1 { self.emit(EV_DING, me, 0.5, V2::ZERO, first as f32, 0.0) }
    }

    /// One of them alone: right there, or behind something a step away, looking
    /// where nobody looks yet, first of all behind the player's back.
    fn post_one(&mut self, k: usize, to: V2, spot: V2) {
        let site = self.site.on;
        if site && ((0..self.boxes().len()).any(|j| !self.site.cut[j] && (self.boxes()[j] - to).len() < 3.0) || self.term.live && self.term.open < 0.0 && (self.term.at - to).len() < 2.5) { return self.site_posts(to, 1 << k) }
        let (me, face) = (self.pl.p, self.pl.face);
        let (ways, n) = if site { ([V2::ZERO; 8], 0) } else { self.ways_in(spot) };
        let mut best = (-99.0f32, spot - face * 6.0);
        let mut look = |w: &World, q: V2, plus: f32| {
            let d = q - spot;
            if d.len() < 1.0 { return }
            // Seen by somebody already, or by the player.
            let seen = w.mates[..MAX_MATES].iter().enumerate().any(|(j, m)| j != k && m.live && m.hold && (m.watch - q).len() < 2.5);
            let ahead = (q - me).norm().dot(face);
            let far = w.reach(spot, d.norm(), 14.0, CHEST).min(d.len());
            // Into a corner there is nothing to look at.
            let score = plus + far.min(9.0) * 0.35 - if far < 3.0 { 5.0 } else { 0.0 } - ahead * 1.6 - if seen { 3.5 } else { 0.0 };
            if score > best.0 { best = (score, q) }
        };
        for q in &ways[..n] { look(self, *q, 2.0) }
        for j in 0..8 { look(self, spot + (-face).rot(j as f32 * 0.7854) * 7.0, if site && j == 0 { 1.0 } else { 0.0 }) }
        let watch = best.1;
        let mut at = (if self.half_cover(spot, watch).is_some() { 3.0 } else { 0.0 }, spot);
        for c in self.cells_near(spot, 2.0) {
            let p = Self::centre(c);
            let l = (p - spot).len();
            if l > 1.9 || !self.open_cell(c) || !self.walkable(spot, p, 0.3) || self.mates[..MAX_MATES].iter().enumerate().any(|(j, m)| j != k && m.live && m.hold && (m.post - p).len() < 0.9) { continue }
            let score = if self.half_cover(p, watch).is_some() { 3.0 } else { 0.0 } - l * 1.1;
            if score > at.0 + 0.2 { at = (score, p) }
        }
        let m = &mut self.mates[k];
        (m.with, m.hold, m.post, m.watch, m.way_t, m.build, m.bare, m.stuck, m.care_t) = (false, true, at.1, watch, 0.0, 0.0, false, 0.0, 0.0);
        (m.sweep.on, m.sweep.room) = (!site, 255);
    }
    /// Somebody of the squad calls when an enemy comes up behind the player.
    /// Who sees better calls earlier.
    fn mind_back(&mut self, dt: f32) {
        self.back_t -= dt;
        if self.back_t > 0.0 || !self.pl.alive { return }
        self.back_t = 0.25;
        let (me, face) = (self.pl.p, self.pl.face);
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            let d = e.p - me;
            if !e.live || !e.foe || e.spawn > 0.0 || matches!(e.kind, DUMMY | TURRET) || e.state == T_GIVE || e.wound || d.len() > 13.0 || d.norm().dot(face) > -0.1 { continue }
            // Only who means the player, not somebody asleep at a post.
            if e.info > FIGHT && !(e.v.dot(-d) > 0.5 && d.len() < 8.0) { continue }
            let Some(m) = self.mates[..MAX_MATES].iter().find(|m| m.live && m.down <= 0.0 && (m.p - e.p).len() < 4.0 + 10.0 * self.mate_build(m).sense && self.sight(m.p, e.p, CHEST, 0.05)).copied() else { continue };
            self.say(m.p, crate::wits::SAY_REAR);
            (self.sense_dir, self.sense) = (d.norm(), 1.0);
            self.back_t = 5.0;
            return;
        }
    }

    /// They hold the room around `to`: one goes where the player pointed, the
    /// others spread out, behind something if there is something, and between
    /// them they watch every way in.
    fn take_posts(&mut self, to: V2, who: u8) {
        let room = self.plan.rooms[..self.plan.n].iter().copied().find(|r| to.x >= r.x0 as f32 - 0.5 && to.x <= r.x1 as f32 + 0.5 && to.y >= r.y0 as f32 - 0.5 && to.y <= r.y1 as f32 + 0.5);
        let (ways, n) = self.ways_in(to);
        let mut taken = [V2::ZERO; MAX_MATES];
        let mut free = [false; MAX_MATES];
        for k in 0..MAX_MATES { free[k] = self.mates[k].live && who & 1 << k != 0 }
        let crowd = free.iter().filter(|f| **f).count();
        for i in 0..crowd {
            let watch = if n > 0 { ways[i % n] } else { to + (to - self.pl.p).norm().rot(i as f32 * 1.5708) * 6.0 };
            let mut best = (-99.0f32, to);
            if i > 0 {
                for c in self.cells_near(to, 6.0) {
                    let p = Self::centre(c);
                    if (p - to).len2() > 36.0 || !self.open_cell(c) { continue }
                    if let Some(r) = room { if p.x < r.x0 as f32 - 0.1 || p.x > r.x1 as f32 + 0.1 || p.y < r.y0 as f32 - 0.1 || p.y > r.y1 as f32 + 0.1 { continue } }
                    if taken[..i].iter().any(|q| (*q - p).len() < 1.7) || self.mates.iter().enumerate().any(|(k, m)| m.live && m.hold && who & 1 << k == 0 && (m.post - p).len() < 1.2) || ways[..n].iter().any(|q| (*q - p).len() < 1.8) { continue }
                    let l = (watch - p).len();
                    let sees = self.los(p, watch + (p - watch).norm() * 0.6, CHEST, 0.0);
                    // In front of a friend is a bad place to stand.
                    let cross = taken[..i].iter().any(|q| { let d = watch - *q; let t = (p - *q).dot(d.norm()); t > 0.0 && t < d.len() && (p - *q - d.norm() * t).len() < 0.7 });
                    let score = if sees { 4.0 } else { 0.0 } + if self.half_cover(p, watch).is_some() { 3.0 } else { 0.0 } - (l - 5.0).abs() * 0.35 - (p - to).len() * 0.3 - if cross { 2.0 } else { 0.0 };
                    if score > best.0 { best = (score, p) }
                }
            }
            taken[i] = best.1;
            // Whoever is nearest goes, so that they do not cross each other.
            let Some(k) = (0..MAX_MATES).filter(|&k| free[k]).min_by(|&a, &b| (self.mates[a].p - best.1).len2().total_cmp(&(self.mates[b].p - best.1).len2())) else { return };
            free[k] = false;
            let m = &mut self.mates[k];
            (m.hold, m.post, m.watch, m.way_t, m.build, m.bare) = (true, best.1, watch, 0.0, 0.0, false);
            // Looked at afresh, also the room they are in.
            (m.sweep.on, m.sweep.room) = (true, 255);
        }
    }
    /// Doors and openings that can be seen from the middle of a room.
    pub fn ways_in(&self, p: V2) -> ([V2; 8], usize) {
        let (mut out, mut n) = self.watched(p);
        // An opening without a door: floor where the room's walls should be.
        if let Some(r) = self.plan.rooms[..self.plan.n].iter().find(|r| p.x >= r.x0 as f32 - 0.5 && p.x <= r.x1 as f32 + 0.5 && p.y >= r.y0 as f32 - 0.5 && p.y <= r.y1 as f32 + 0.5) {
            let mut add = |x: i32, y: i32| {
                let q = v2(x as f32, y as f32);
                if n < 8 && q.x.abs() < self.hw && q.y.abs() < self.hh && !self.wall[Self::cell(q)] && !out[..n].iter().any(|o| (*o - q).len() < 2.6) { out[n] = q; n += 1 }
            };
            for x in r.x0..=r.x1 { add(x, r.y0 - 1); add(x, r.y1 + 1) }
            for y in r.y0..=r.y1 { add(r.x0 - 1, y); add(r.x1 + 1, y) }
        }
        (out, n)
    }
    /// Something low between this one's post and what it watches.
    fn barricade(&mut self, m: &Mate) -> bool {
        let d = (m.watch - m.post).norm();
        let Some(r) = self.plan.rooms[..self.plan.n].iter().copied().find(|r| m.post.x >= r.x0 as f32 - 0.5 && m.post.x <= r.x1 as f32 + 0.5 && m.post.y >= r.y0 as f32 - 0.5 && m.post.y <= r.y1 as f32 + 0.5) else { return false };
        let (ways, n) = self.ways_in(m.post);
        let flat = d.x.abs() > d.y.abs();
        let (f, hx, hy) = if flat { (v2(1.0, 0.0), 0.22, 0.7) } else { (v2(0.0, 1.0), 0.7, 0.22) };
        let (mut p, mut done) = (m.post, false);
        for (ahead, side) in [(0.95, 0.0), (0.95, 0.35), (0.95, -0.35), (1.15, 0.0), (1.15, 0.4), (1.15, -0.4)] {
            p = m.post + d * ahead + f.perp() * side;
            // Never on top of somebody.
            let on = |q: V2| (q.x - p.x).abs() < hx + 0.4 && (q.y - p.y).abs() < hy + 0.4;
            if on(self.pl.p) || self.en.iter().any(|e| e.live && on(e.p)) || self.mates.iter().any(|o| o.live && on(o.p)) { continue }
            if self.put(&r, &ways[..n], p, hx, hy, Surf::Crate) { done = true; break }
        }
        if !done { return false }
        self.top = MAX_COVER;
        self.grid_t = 0.0;
        self.emit(EV_LAND, p, 0.4, V2::ZERO, 0.0, 0.0);
        true
    }

    fn step_mate(&mut self, k: usize, dt: f32) {
        let me = self.pl.p;
        let mut m = self.mates[k];
        m.inv -= dt;
        m.loud += dt;
        m.cd -= dt;
        m.care -= dt;
        m.way_t -= dt;
        let to_me = me - m.p;
        if m.down > 0.0 {
            // The player gets them up again by staying close.
            m.v = V2::ZERO;
            // So does a medic of ours.
            let medic = self.mates.iter().any(|o| o.live && o.down <= 0.0 && o.kind == MEDIC && (o.p - m.p).len() < 1.2);
            if to_me.len() < 1.3 && self.pl.alive || medic { m.help += dt } else { m.down -= dt; m.help = (m.help - dt).max(0.0) }
            if m.help > 1.4 { m.down = 0.0; m.hp = 2; m.inv = 1.5; self.emit(EV_MATE, m.p, 1.0, V2::ZERO, 3.0, 0.0) }
            else if m.down <= 0.0 { m.live = false; self.emit(EV_KILL, m.p, 0.6, V2::ZERO, m.kind as f32, 0.0) }
            self.mates[k] = m;
            return;
        }
        // Quiet for as long as the player is.
        if m.foe != 0 && self.by_id(m.foe).is_none() { m.foe = 0 }
        self.stab_back(&mut m);
        self.step_zone(&mut m, 0.5, dt);
        let flight = self.panic(&mut m, dt);
        let hot = flight.is_none() && !m.hush && (m.job != J_SCOUT || m.loud < 4.0) && (self.alarm().0 == 2 || self.pl.quiet < 3.0 || m.loud < 4.0 || !self.portal.live || m.foe != 0 || m.sweep.on || m.zone.on);
        let old = m.mark;
        let mut best = (13.0f32, usize::MAX);
        if hot {
            for (i, e) in self.en.iter().enumerate().filter(|(_, e)| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE) {
                if !m.zone.minds(e.p, m.p) { continue }
                if e.id != m.foe && (e.kind == DUMMY && (self.range.on || m.sweep.on) || m.foe != 0 && e.info > FIGHT) { continue }
                let d = e.p - m.p;
                let l = d.len() - if e.id == old { 2.0 } else { 0.0 } - if e.id == m.foe { 9.0 } else { 0.0 };
                if l < best.0 && self.sight(m.p, e.p, CHEST, 0.06) && !Self::blocked(e, d.norm()) && !self.low(e, m.p) && self.notices(&m, e.p) { best = (l, i) }
            }
        }
        let mut go = V2::ZERO;
        if best.1 != usize::MAX {
            let e = self.en[best.1];
            if e.id != old { m.mark = e.id; m.aim_t = 0.55; if old == 0 && self.mates.iter().all(|o| o.mark == 0) { self.say(m.p, SAY_CONTACT) } }
            let d = e.p + e.v * ((e.p - m.p).len() / SHOT_SPEED) - m.p;
            m.face += wrap_angle(d.angle() - m.face).clamp(-9.0 * dt, 9.0 * dt);
            m.aim_t -= dt;
            // Neither the player nor another follower stands in the line of fire.
            let open = |q: V2| { let v = q - m.p; let l = v.dot(d.norm()); !(l > 0.0 && l < d.len() && (v - d.norm() * l).len() < 0.6) };
            let clear = open(me) && self.mates.iter().enumerate().all(|(j, o)| j == k || !o.live || o.down > 0.0 || open(o.p));
            if m.aim_t <= 0.0 && m.cd <= 0.0 && clear && wrap_angle(d.angle() - m.face).abs() < 0.2 {
                if m.burst == 0 { m.burst = 3 }
                m.burst -= 1;
                m.cd = if m.burst == 0 { self.rng.range(0.9, 1.5) } else { 0.14 };
                m.loud = 0.0;
                let dir = d.norm().rot(self.rng.range(-0.05, 0.05));
                let (from, z) = (m.p, if self.los(m.p, e.p, 0.6, 0.0) { 0.55 } else { CHEST });
                self.friend_shot(from, dir, z, 9.0);
                self.noise(from, 7.0);
            }
            // Keeps some distance to whatever is right in front.
            if d.len() < 3.0 { go = -d.norm() * 0.8 }
        } else {
            // The last one in sight fell.
            if old != 0 && self.by_id(old).is_none() && self.mates.iter().enumerate().all(|(j, o)| j == k || o.mark == 0) { self.say(m.p, SAY_CLEAR) }
            m.mark = 0;
            m.burst = 0;
        }

        // Place in the file: two behind the player, then two more.
        let n = self.mates[..k].iter().filter(|o| o.live).count();
        let mut goal = if m.hold { m.post } else {
            let f = self.pl.face;
            me - f * (1.5 + 1.1 * (n / 2) as f32) + f.perp() * if n % 2 == 0 { -0.8 } else { 0.8 }
        };
        // Sent after somebody, they close in until they can shoot.
        let foe = self.by_id(m.foe).map(|i| self.en[i].p);
        if let Some(p) = foe { goal = p }
        if m.job != J_GO { goal = match m.job { J_HEAL => me, J_SCOUT => self.scout(&mut m, dt), J_PATCH => self.hurt_mate(k).map_or(m.p, |j| self.mates[j].p), _ => m.job_p } }
        // A medic goes to whoever is down, unless it is under fire.
        let calm = best.1 == usize::MAX;
        let mut aid = m.job != J_GO;
        if m.kind == MEDIC && calm && !aid { if let Some(o) = self.mates.iter().filter(|o| o.live && o.down > 0.0 && (o.p - m.p).len() < 12.0).min_by(|a, b| a.down.total_cmp(&b.down)) { goal = o.p; aid = true; if m.v.len() > 1.0 { self.say(m.p, SAY_HELP) } } }
        // An engineer sees to a mine that somebody has found.
        let mine = if m.kind == ENGINEER && calm && !aid && !m.hold { self.near_mine(8.0) } else { None };
        if let Some(j) = mine {
            goal = self.recon.mines[j].p;
            aid = true;
            if (goal - m.p).len() < 1.0 { m.build += dt; if (m.build / 0.4).fract() < dt / 0.4 { self.emit(EV_WELD, goal, 0.3, V2::ZERO, 0.0, 0.0) } if m.build > 1.6 { m.build = 0.0; self.defuse(j) } }
        }
        let gap = (goal - m.p).len();
        let peek = m.job == J_PEEK || m.job == J_SCOUT && m.job_d != V2::ZERO;
        let far = if aid { gap > if peek { 0.3 } else { 0.95 } } else if foe.is_some() { calm || gap > 9.0 } else if m.hold { gap > 0.35 } else { to_me.len() > 2.6 || (gap > 0.7 && m.v.len() > 0.6 && to_me.len() > 1.4) };
        if far && !(best.1 != usize::MAX && to_me.len() < 6.0 && !m.hold && !aid && foe.is_none()) {
            if m.way_t <= 0.0 || (m.way - m.p).len() < 0.2 {
                let goal = if m.hold || aid || foe.is_some() { goal } else if self.walkable(me, goal, 0.3) { goal } else { me };
                m.way = self.route(m.p, goal, 0.36);
                m.way_t = 0.22;
            }
            let d = m.way - m.p;
            if d.len() > 0.12 { go = d.norm(); if best.1 == usize::MAX { m.face += wrap_angle(d.angle() - m.face).clamp(-9.0 * dt, 9.0 * dt) } }
        }
        if calm && !far {
            // Somebody looks every way: at their door, or behind the player.
            let look = if m.zone.on { (m.watch - m.p).angle() } else if m.hold { (m.watch - m.p).angle() + (self.t * 0.6 + k as f32).sin() * 0.25 } else if self.drive.still > 2.0 && m.watch != V2::ZERO { (m.watch - m.p).angle() + (self.t * 0.6 + k as f32).sin() * 0.2 } else { self.pl.face.angle() + [2.4, -2.4, 1.3, -1.3][n % 4] + (self.t * 0.5 + k as f32 * 2.0).sin() * 0.3 };
            if m.hold || self.mates.iter().filter(|o| o.live).count() > 1 { m.face += wrap_angle(look - m.face).clamp(-4.0 * dt, 4.0 * dt) }
        }
        // Corners first, then the rest of the way.
        if calm && !m.zone.on && !(peek && gap < 0.6) {
            let (at, pace) = self.sweep(&mut m, k, go, far, dt);
            if let Some(p) = at { m.face += wrap_angle((p - m.p).angle() - m.face).clamp(-13.0 * dt, 13.0 * dt); go = go * pace }
        }
        // Whoever knows how puts something up in front of the posts that lack it.
        if !matches!(m.job, J_GO | J_SCOUT) && gap <= 1.0 { self.do_job(&mut m, k, dt) }
        if m.kind == ENGINEER && m.job == J_GO && m.hold && calm && gap < 0.5 && m.planks > 0 && m.watch != V2::ZERO {
            if let Some(j) = (0..MAX_MATES).find(|&j| { let o = &self.mates[j]; o.live && o.hold && !o.bare && (o.p - o.post).len() < 0.6 && self.half_cover(o.post, o.watch).is_none() }) {
                if m.build <= 0.0 { self.say(m.p, SAY_BUILD) }
                m.build += dt;
                if (m.build / 0.45).fract() < dt / 0.45 { self.emit(EV_WELD, m.p + from_angle(m.face) * 0.6, 0.5, V2::ZERO, 0.0, 0.0) }
                if m.build >= BUILD {
                    m.build = 0.0;
                    let o = if j == k { m } else { self.mates[j] };
                    // There it cannot be done: do not try again.
                    if self.barricade(&o) { m.planks -= 1 } else if j == k { m.bare = true } else { self.mates[j].bare = true }
                }
            }
        }
        if to_me.len() < 0.85 && to_me.len() > 0.01 && m.job != J_HEAL {
            // On an errand they step round the player, or are away already.
            let side = to_me.norm().perp();
            let sent = far && (aid || m.hold);
            if !(sent && go.dot(to_me) < -0.2 * to_me.len()) { go = -to_me.norm() * 0.8 + if sent { side * if side.dot(go) < 0.0 { -0.9 } else { 0.9 } } else { V2::ZERO } }
        }
        // Nor do they stand on each other's toes.
        for (j, o) in self.mates.iter().enumerate() {
            let d = m.p - o.p;
            if j != k && o.live && o.down <= 0.0 && d.len() < 0.75 { go += if d.len() > 0.01 { d.norm() } else { from_angle(k as f32 * 1.6) } * 0.6 }
        }
        if let Some(d) = flight { go = d * 1.25 }
        let pace = if to_me.len() > 5.0 && !m.hold { 7.6 } else { 5.4 };
        m.v += (go * pace - m.v) * (1.0 - decay(11.0, dt));
        m.p += m.v * dt;
        m.walk += m.v.len() * dt / (0.75 + 0.12 * m.v.len());
        self.push_out(&mut m.p, 0.32, 0.0);
        // Someone who knows how looks after the player when it is quiet.
        if m.kind == MEDIC && m.care <= 0.0 && to_me.len() < 2.6 && self.pl.hp < self.pl.max_hp && self.alarm().0 < 2 { m.care = 25.0; self.heal(1); self.emit(EV_MEND, me, 0.8, V2::ZERO, 0.0, 0.0) }
        self.mates[k] = m;
    }
    /// What was asked for by name, once they are there.
    pub fn do_job(&mut self, m: &mut Mate, k: usize, dt: f32) {
        if self.own_job(m, k, dt) { return }
        if m.job == J_HEAL {
            if m.care <= 0.0 && self.pl.hp < self.pl.max_hp { m.care = 25.0; self.heal(1); self.emit(EV_MEND, self.pl.p, 0.8, V2::ZERO, 0.0, 0.0) } else { self.say(m.p, SAY_NONE) }
            m.job = J_GO;
            return;
        }
        let d = m.job_p - m.p;
        if d.len() > 0.1 { m.face += wrap_angle(d.angle() - m.face).clamp(-9.0 * dt, 9.0 * dt) }
        m.build += dt;
        if (m.build / 0.45).fract() < dt / 0.45 { self.emit(EV_WELD, m.p + d * 0.6, 0.5, V2::ZERO, 0.0, 0.0) }
        if m.build < BUILD { return }
        let (p, f, gun) = (m.job_p, m.job_d, m.job == J_GUN);
        (m.build, m.job) = (0.0, J_GO);
        let flat = f.x.abs() > f.y.abs();
        let (hx, hy) = if gun { (0.4, 0.4) } else if flat { (0.22, 0.95) } else { (0.95, 0.22) };
        let on = |q: V2, r: f32| (q.x - p.x).abs() < hx + r && (q.y - p.y).abs() < hy + r;
        // The builder steps back, anybody else is in the way.
        if on(m.p, 0.34) { let back = if (m.p - p).dot(f) > 0.0 { f } else { -f }; m.p = p + back * (hx.min(hy) + 0.4); self.push_out(&mut m.p, 0.32, 0.0); }
        let full = p.x.abs() > self.hw - 0.3 || p.y.abs() > self.hh - 0.3 || on(self.pl.p, 0.3) || self.en.iter().any(|e| e.live && on(e.p, 0.3)) || self.mates.iter().enumerate().any(|(j, o)| j != k && o.live && on(o.p, 0.25))
            || self.cover[..self.top].iter().any(|c| c.live && (c.p.x - p.x).abs() < c.hx + hx - 0.06 && (c.p.y - p.y).abs() < c.hy + hy - 0.06);
        if full { if !m.own { self.say(m.p, SAY_NONE) } return }
        if gun {
            // Two at most: a third takes the place of the weaker one.
            let j = (MAX_MATES..if self.stand.on { SLOTS } else { MAX_MATES + 2 }).min_by_key(|&j| if self.mates[j].live { self.mates[j].hp } else { -1 }).unwrap_or(MAX_MATES);
            self.mates[j] = Mate { live: true, kind: TURRET, p, post: p, way: p, face: f.angle(), watch: p + f * 6.0, hp: GUN_HP, hold: true, ..MATE0 };
            m.guns -= 1;
        } else {
            let before = self.shut_in();
            let Some(c) = self.cover.iter().position(|c| !c.live) else { return };
            self.cover[c] = Cover { live: true, p, hx, hy, h: LOW, surf: Surf::Crate, hp: CRATE_HP * 2, made: true, ..C0 };
            self.top = MAX_COVER;
            // Never so that part of the base cannot be reached any more.
            if self.shut_in() > before { self.cover[c].live = false; self.shut_in(); if !m.own { self.say(m.p, SAY_NONE) } return }
            m.planks -= 1;
            self.grid_t = 0.0;
        }
        self.emit(EV_LAND, p, 0.4, V2::ZERO, 0.0, 0.0);
        self.emit(EV_MATE, p, 0.1, V2::ZERO, 1.0, 0.0);
    }

    /// A sentry gun: it covers a wide angle the way it was set up, and fires
    /// at whoever comes into it.
    fn step_sentry(&mut self, k: usize, dt: f32) {
        let mut m = self.mates[k];
        m.inv -= dt;
        m.cd -= dt;
        m.loud += dt;
        let base = (m.watch - m.p).angle();
        let mut best = (14.0f32, usize::MAX);
        for (i, e) in self.en.iter().enumerate().filter(|(_, e)| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && e.state != T_GIVE) {
            let d = e.p - m.p;
            let l = d.len() - if e.id == m.mark { 2.0 } else { 0.0 };
            if l < best.0 && wrap_angle(d.angle() - base).abs() < crate::works::ARC && self.sight(m.p, e.p, CHEST, 0.05) && !self.low(e, m.p) { best = (l, i) }
        }
        if best.1 == usize::MAX && !self.swarm.aimed(k) {
            let far = |e: &Enemy| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && e.state != T_GIVE && (e.p - m.p).len() < 11.0 && self.sight(m.p, e.p, CHEST, 0.05);
            if let Some(p) = self.en.iter().find(|e| far(e)).map(|e| e.p) { Self::swing_round(&mut m, p, dt) }
        }
        let mut want = base + (self.t * 0.8 + k as f32).sin() * 0.8;
        let old = m.mark;
        m.mark = 0;
        if best.1 != usize::MAX {
            let e = self.en[best.1];
            let d = e.p + e.v * ((e.p - m.p).len() / SHOT_SPEED) - m.p;
            want = d.angle();
            m.mark = e.id;
            if old == 0 { m.cd = m.cd.max(0.35); self.emit(EV_LOCK, m.p, 0.6, V2::ZERO, 0.0, 0.0) }
            let clear = |q: V2| { let v = q - m.p; let l = v.dot(d.norm()); !(l > 0.0 && l < d.len() && (v - d.norm() * l).len() < 0.5) };
            if m.cd <= 0.0 && wrap_angle(want - m.face).abs() < 0.12 && clear(self.pl.p) && self.mates[..MAX_MATES].iter().all(|o| !o.live || o.down > 0.0 || clear(o.p)) {
                m.burst += 1;
                m.cd = if m.burst % 8 == 0 { 0.7 } else { 0.11 };
                m.loud = 0.0;
                let dir = d.norm().rot(self.rng.range(-0.06, 0.06));
                self.friend_shot(m.p, dir, CHEST, 8.0);
                self.noise(m.p, 9.0);
            }
        }
        // The swarm has its own rule for whom to aim at.
        if best.1 != usize::MAX || !self.swarm.aimed(k) { m.face += wrap_angle(want - m.face).clamp(-5.0 * dt, 5.0 * dt) }
        self.mates[k] = m;
    }

    pub fn friend_shot(&mut self, from: V2, dir: V2, z: f32, dmg: f32) {
        let (p, dmg) = (from + dir * 0.4, dmg * k(MATES_HARM));
        if let Some(b) = self.shots.iter_mut().find(|b| !b.live) { *b = Shot { live: true, p, v: dir * SHOT_SPEED, z, vz: 0.0, life: 0.4, left: 0, banks: 0, dmg, from, sure: false, head: false, ..S0 } }
        self.emit(EV_GUN, p, z, dir, 2.0, 0.0);
    }
}

impl World {
    /// Steps from everywhere to `to`, round the walls.
    pub fn steps_to(&self, to: V2) -> [u16; CELLS] {
        let mut dist = [FAR; CELLS];
        let mut q = [0u16; CELLS];
        let (mut a, mut b) = (0, 1);
        let s = Self::cell(to);
        q[0] = s as u16;
        dist[s] = 0;
        for j in self.ways_out(s, to).into_iter().flatten() { if dist[j] == FAR { dist[j] = 1; q[b] = j as u16; b += 1 } }
        while a < b {
            let c = q[a] as usize;
            a += 1;
            for j in [c.wrapping_sub(1), c + 1, c.wrapping_sub(GW), c + GW] {
                if j < CELLS && dist[j] == FAR && !self.wall[j] { dist[j] = dist[c] + 1; q[b] = j as u16; b += 1 }
            }
        }
        dist
    }
    /// Who has the shortest way to `to`, round the walls. Those who always stay
    /// with the player only if nobody else is there.
    pub fn closest_mate(&self, to: V2) -> Option<usize> {
        let dist = self.steps_to(to);
        let far = |m: &Mate| {
            let l = (m.p - to).len();
            if self.walkable(m.p, to, 0.3) { return l }
            let c = Self::cell(m.p);
            let n = self.ways_out(c, m.p).into_iter().flatten().map(|j| dist[j]).fold(dist[c], u16::min);
            // Steps go along the squares only, people cut the corners. Shut in
            // is the last resort.
            if n == FAR { 1000.0 + l } else { l.max(n as f32 * 0.85) + 0.5 }
        };
        let of = |with: bool| (0..MAX_MATES).filter(|&k| { let m = &self.mates[k]; m.live && m.down <= 0.0 && m.with == with }).map(|k| (k, far(&self.mates[k]))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        of(false).or_else(|| of(true))
    }
}
