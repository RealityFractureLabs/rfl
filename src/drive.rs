// What the squad does without being asked. The engineer cuts telephone lines
// and digs in where the player stops while the base is looking for them. The
// medic goes round patching people up. The others look through windows into
// rooms nobody knows. An order always comes first, and so does a fight.
use crate::math::*;
use crate::mate::*;
use crate::sim::*;

pub const J_PEEK: u8 = 10;
pub const J_CUT: u8 = 11;
pub const J_PATCH: u8 = 12;
/// In the menu: whether they may.
pub const J_OWN: u8 = 13;
pub const J_HACK: u8 = 14;
/// Seconds a hacker takes for each lock.
const LOCK_TIME: f32 = 4.0;
/// How far off somebody at a post goes for a telephone or a computer.
const NEAR: f32 = 7.0;
/// After the calls of `watch`: what they saw, and what they are about to do.
pub const SAY_NOBODY: u8 = 56;
pub const SAY_LINE: u8 = 60;
pub const SAY_SCREEN: u8 = 61;
pub const SAY_LOOK: u8 = 62;
/// As far as they go from the player, in steps and in metres.
const STEPS: u16 = 14;
const LEASH: f32 = 12.0;
/// Seconds the player has to stay for a look round, and for digging in.
const PAUSE: f32 = 2.0;
const SETTLE: f32 = 4.0;
const CUT_TIME: f32 = 1.4;
const PEEK_TIME: f32 = 1.2;
/// Something is in the way if it takes longer than this.
const PATIENCE: f32 = 12.0;
const PEEKS: usize = 24;

#[derive(Clone, Copy)]
pub struct Drive {
    /// Told to wait for orders.
    pub off: bool,
    /// Where the player stopped, and for how long now.
    at: V2, pub still: f32,
    /// Windows somebody has gone to already.
    peeked: [u16; PEEKS], n: usize,
    screen: bool, next: f32,
    /// Where something was built already, or could not be. Forgotten when the
    /// player goes somewhere else.
    tried: [V2; 8], tried_n: usize,
}
pub const DRIVE0: Drive = Drive { off: false, at: V2::ZERO, still: 0.0, peeked: [0; PEEKS], n: 0, screen: false, next: 0.0, tried: [V2::ZERO; 8], tried_n: 0 };

impl World {
    pub fn start_drive(&mut self) { self.drive = Drive { off: self.drive.off, ..DRIVE0 } }

    /// The window worth going to from `p`: its place and the way to look.
    /// Whoever asks goes there, so it is not offered twice.
    pub fn pick_window(&self, p: V2, most: f32, steps: u16) -> Option<(usize, V2, V2)> {
        let d = &self.drive;
        (0..self.top).filter(|&i| self.cover[i].surf == Surf::Window && !d.peeked[..d.n].contains(&(i as u16)))
            .filter_map(|i| self.at_window(i).map(|(at, to)| (i, at, to)))
            .filter(|w| (w.1 - p).len() < most && self.grid[Self::cell(w.1)] < steps)
            .min_by(|a, b| (a.1 - p).len2().total_cmp(&(b.1 - p).len2()))
    }
    pub fn took_window(&mut self, i: usize) {
        let d = &mut self.drive;
        if d.n == PEEKS { d.peeked.rotate_left(1); d.n -= 1 }
        d.peeked[d.n] = i as u16;
        d.n += 1;
    }
    /// Says how many can be seen from `p` that way.
    pub fn count_in(&mut self, p: V2, to: V2) {
        self.mark(p, 13.0);
        let n = self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && (e.p - p).len() < 13.0 && (e.p - p).dot(to) > 0.3 && self.sight(p, e.p, CHEST, 0.0)).count();
        self.say(p, SAY_NOBODY + n.min(3) as u8);
    }

    /// Finds something to do for whoever has nothing to do.
    pub fn step_drive(&mut self, dt: f32) {
        if self.crew > 0 { return }
        let me = self.pl.p;
        if (me - self.drive.at).len() > 1.6 { (self.drive.at, self.drive.still, self.drive.tried_n) = (me, 0.0, 0) } else { self.drive.still += dt }
        let alarm = self.alarm().0;
        for m in self.mates[..MAX_MATES].iter_mut().filter(|m| m.live && m.own) {
            m.own_t += dt;
            if m.job == J_GO { m.own = false } else if alarm == 2 || m.own_t > PATIENCE || m.down > 0.0 || (m.p - me).len() > LEASH + 2.0 { (m.own, m.job, m.build, m.way_t) = (false, J_GO, 0.0, 0.0) }
        }
        self.drive.next -= dt;
        if self.drive.next > 0.0 || self.drive.off || self.site.on || alarm == 2 || !self.portal.live || self.cleared || !self.pl.alive { return }
        self.drive.next = 0.4;
        let still = self.drive.still;
        // Standing about, each keeps an eye on a way in of their own.
        if still > PAUSE {
            let (ways, n) = self.ways_in(me);
            for (k, m) in self.mates[..MAX_MATES].iter_mut().enumerate() { if n > 0 && m.live && !m.hold { m.watch = ways[k % n] } }
        }
        for k in 0..MAX_MATES {
            let m = self.mates[k];
            if !m.live || m.down > 0.0 || m.job != J_GO || m.foe != 0 || m.mark != 0 || (m.p - me).len() > LEASH { continue }
            let found = match m.kind {
                ENGINEER => self.engineer_sees(&m, alarm, still),
                MEDIC => self.medic_sees(k),
                _ if still > PAUSE && alarm == 0 && !m.hold && !self.mates[..MAX_MATES].iter().any(|o| o.live && o.job == J_PEEK) => self.pick_window(me, LEASH - 2.0, STEPS).map(|(i, at, to)| { self.took_window(i); self.say(m.p, SAY_LOOK); (J_PEEK, at, to) }),
                _ => None,
            };
            if let Some((job, p, d)) = found {
                if matches!(job, J_GUN | J_WALL) { let q = &mut self.drive; q.tried[q.tried_n % 8] = p; q.tried_n += 1 }
                let m = &mut self.mates[k]; (m.own, m.own_t, m.job, m.job_p, m.job_d, m.build, m.way_t) = (true, 0.0, job, p, d, 0.0, 0.0);
            }
        }
    }
    /// What somebody at a post sees to by themselves: a hacker the computer,
    /// anybody a telephone.
    pub fn device(&self, m: &Mate) -> Option<(u8, V2, V2)> {
        let busy = |job: u8| self.mates[..MAX_MATES].iter().any(|o| o.live && o.job == job);
        let near = |q: V2| (q - m.p).len() < NEAR && (q - m.post).len() < NEAR && self.sight(m.p, q, CHEST, 0.0);
        let t = &self.term;
        if self.site.team[m.f as usize].craft == crate::team::HACKER && t.live && !t.on && t.shut <= 0.0 && !(t.open >= 0.0 && t.link) && near(t.at) && !busy(J_HACK) { return Some((J_HACK, t.at, -t.d)) }
        if busy(J_CUT) { return None }
        self.watch.phones.iter().find(|q| q.live && near(q.at)).map(|q| (J_CUT, q.at, -q.d))
    }
    fn engineer_sees(&mut self, m: &Mate, alarm: u8, still: f32) -> Option<(u8, V2, V2)> {
        let busy = |job: u8| self.mates[..MAX_MATES].iter().any(|o| o.live && o.job == job);
        let (cutting, building) = (busy(J_CUT), busy(J_WALL) || busy(J_GUN));
        let near = |w: &World, p: V2| w.known[Self::cell(p)] && (p - m.p).len() < 9.0 && w.grid[Self::cell(p)] < STEPS;
        if !m.hold && !cutting {
            if let Some(q) = self.watch.phones.iter().copied().find(|q| q.live && near(self, q.at)) { self.say(m.p, SAY_LINE); return Some((J_CUT, q.at, -q.d)) }
        }
        if !self.drive.screen && self.term.live && near(self, self.term.at) { self.drive.screen = true; self.say(m.p, SAY_SCREEN) }
        // Whoever holds a post has their own way of building.
        if m.hold || alarm == 0 && self.watch.on <= 0.0 || still < SETTLE || building { return None }
        // The way in that somebody was last heard or seen at comes first.
        let me = self.pl.p;
        let (mut ways, n) = self.ways_in(me);
        let threat = |w: V2| self.en.iter().filter(|e| e.live && e.foe && e.mist > 0.0).map(|e| (e.mist_p - w).len()).fold(30.0, f32::min) + (w - me).len() * 0.3;
        ways[..n].sort_unstable_by(|a, b| threat(*a).total_cmp(&threat(*b)));
        for w in &ways[..n] {
            let d = me - *w;
            if d.len() < 2.4 || d.len() > 11.0 { continue }
            // Straight into the room, not along the wall.
            let f = if d.x.abs() > d.y.abs() { v2(d.x.signum(), 0.0) } else { v2(0.0, d.y.signum()) };
            let clear = |p: V2| self.open_near(p) == p && !self.cover[..self.top].iter().any(|c| c.live && (c.p.x - p.x).abs() < c.hx + 0.5 && (c.p.y - p.y).abs() < c.hy + 0.5) && (p - me).len() > 0.9 && !self.drive.tried[..self.drive.tried_n.min(8)].iter().any(|q| (*q - p).len() < 0.6);
            if m.guns > 0 && !self.mates[MAX_MATES..].iter().any(|g| g.live && (g.p - me).len() < 7.0) {
                let p = Self::centre(Self::cell(me + (*w - me).norm() * 1.5));
                if clear(p) && self.los(p, *w - (*w - p).norm() * 0.6, CHEST, 0.0) { return Some((J_GUN, p, (*w - p).norm())) }
            }
            // The last boards are for the player to give out.
            let p = Self::centre(Self::cell(*w + f * 1.9));
            if m.planks > 1 && clear(p) { return Some((J_WALL, p, -f)) }
        }
        None
    }
    fn medic_sees(&mut self, k: usize) -> Option<(u8, V2, V2)> {
        let m = self.mates[k];
        if m.care > 0.0 || m.hold { return None }
        if self.pl.hp < self.pl.max_hp { return Some((J_HEAL, self.pl.p, V2::ZERO)) }
        let p = self.hurt_mate(k)?;
        self.say(m.p, SAY_HELP);
        Some((J_PATCH, self.mates[p].p, V2::ZERO))
    }
    /// The nearest of the squad with a wound.
    pub fn hurt_mate(&self, k: usize) -> Option<usize> {
        let near = |j: usize| (self.mates[j].p - self.mates[k].p).len2();
        (0..MAX_MATES).filter(|&j| { let o = &self.mates[j]; j != k && o.live && o.down <= 0.0 && o.hp < MATE_HP && near(j) < 120.0 }).min_by(|&a, &b| near(a).total_cmp(&near(b)))
    }
    /// The jobs only they give themselves, once they are there. False for any
    /// other job.
    pub fn own_job(&mut self, m: &mut Mate, k: usize, dt: f32) -> bool {
        let turn = |m: &mut Mate, d: V2| if d.len2() > 0.01 { m.face += wrap_angle(d.angle() - m.face).clamp(-9.0 * dt, 9.0 * dt) };
        match m.job {
            J_PEEK => {
                turn(m, m.job_d);
                if (m.p - m.job_p).len() > 0.5 { return true }
                m.build += dt;
                if m.build > PEEK_TIME { self.count_in(m.p, m.job_d); (m.job, m.build) = (J_GO, 0.0) }
            }
            J_HACK => {
                turn(m, m.job_d);
                if self.term.shut > 0.0 { m.job = J_GO }
                m.build += dt;
                if (m.build / 0.7).fract() < dt / 0.7 { self.emit(EV_EMPTY, m.p + m.job_d * 0.6, 0.9, V2::ZERO, 0.0, 0.0) }
                if m.build > LOCK_TIME {
                    m.build = 0.0;
                    if let Some(l) = self.term.lock() { self.unlock(l) }
                    if self.term.lock().is_none() { m.job = J_GO }
                }
            }
            J_CUT => {
                turn(m, m.job_d);
                m.build += dt;
                if (m.build / 0.45).fract() < dt / 0.45 { self.emit(EV_WELD, m.p + m.job_d * 0.6, 0.9, V2::ZERO, 0.0, 0.0) }
                if m.build > CUT_TIME {
                    if let Some(q) = (0..self.watch.phones.len()).find(|&q| { let f = &self.watch.phones[q]; f.live && (f.at - m.job_p).len() < 0.1 }) { self.cut_phone(q, false) }
                    (m.job, m.build) = (J_GO, 0.0);
                }
            }
            J_PATCH => {
                m.build += dt;
                if m.build > 1.0 {
                    if let Some(j) = self.hurt_mate(k) { self.mates[j].hp += 1; let p = self.mates[j].p; self.emit(EV_MEND, p, 0.8, V2::ZERO, 0.0, 0.0) }
                    (m.job, m.build, m.care) = (J_GO, 0.0, 12.0);
                }
            }
            _ => return false,
        }
        true
    }
}
