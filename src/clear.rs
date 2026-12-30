// Going into a room properly: a stop inside the door, a look into the corners,
// and an eye on every way in afterwards.

use crate::math::*;
use crate::mate::*;
use crate::sim::*;

const LOOK: f32 = 0.42;
/// How far to the side they see somebody who keeps still.
const FIELD: f32 = 1.25;

/// What one of the squad has looked at so far.
#[derive(Clone, Copy)]
pub struct Sweep {
    /// The room they are in, and whether it is still to be made safe.
    pub room: u8, pub on: bool,
    /// Places still to be looked at, and the time left for the first.
    spots: [V2; 3], n: u8, t: f32,
    /// Somebody behind a half wall whom this one walks round to.
    round: u16,
    /// Holding: seconds to the next glance at a way in that nobody watches.
    next: f32, turn: u8,
}
pub const SWEEP0: Sweep = Sweep { room: 255, on: false, spots: [V2::ZERO; 3], n: 0, t: 0.0, round: 0, next: 2.5, turn: 0 };

impl World {
    pub fn room_at(&self, p: V2) -> Option<usize> {
        self.plan.rooms[..self.plan.n].iter().position(|r| p.x >= r.x0 as f32 - 0.5 && p.x <= r.x1 as f32 + 0.5 && p.y >= r.y0 as f32 - 0.5 && p.y <= r.y1 as f32 + 0.5)
    }
    /// Whether this one would notice somebody at `p`: in front, or very near.
    /// Once it is loud everybody looks everywhere.
    pub fn notices(&self, m: &Mate, p: V2) -> bool {
        let d = p - m.p;
        !m.sweep.on || self.pl.quiet < 3.0 || m.loud < 4.0 || d.len() < 2.2 || wrap_angle(d.angle() - m.face).abs() < FIELD
    }
    /// No way there while the hall is locked.
    pub fn cut_off(&self, p: V2, goal: V2) -> bool {
        self.locked && !self.card && self.route(p, goal, 0.36) == goal && !self.walkable(p, goal, 0.3)
    }
    /// Whoever lies behind a half wall cannot be hit from the front, so one
    /// of them walks round it, but not out of the room.
    fn flush(&self, m: &mut Mate, k: usize) {
        if m.foe != 0 && m.foe == m.sweep.round {
            if self.by_id(m.foe).map_or(true, |i| self.room_at(self.en[i].p) != self.room_at(m.post)) { (m.foe, m.sweep.round) = (0, 0) }
        } else if m.foe == 0 && m.hold && m.job == J_GO && !m.hush && m.sweep.on {
            let taken = |id: u16| self.mates[..MAX_MATES].iter().enumerate().any(|(j, o)| j != k && o.live && o.foe == id);
            let e = self.en.iter().find(|e| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && e.state != T_GIVE && (e.p - m.p).len() < 9.0 && self.low(e, m.p) && self.room_at(e.p) == self.room_at(m.post) && self.sight(m.p, e.p, CHEST, 0.06) && self.notices(m, e.p) && !taken(e.id));
            if let Some(e) = e { (m.foe, m.sweep.round) = (e.id, e.id) }
        }
    }
    /// Where to look now, and how much slower to walk. `far` while on the way.
    pub fn sweep(&mut self, m: &mut Mate, k: usize, go: V2, far: bool, dt: f32) -> (Option<V2>, f32) {
        let sent = m.hold || m.job != J_GO;
        self.flush(m, k);
        // Steps close behind: round at once.
        let near = self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && e.state != T_GIVE && e.v.len() > 1.2 && (e.p - m.p).len() < 3.6 && self.los(m.p, e.p, CHEST, 0.0)).map(|e| e.p).next();
        if near.is_some() { return (near, 1.0) }
        if let Some(r) = self.room_at(m.p).filter(|&r| r as u8 != m.sweep.room) {
            let first = m.sweep.room == 255 && !sent;
            m.sweep.room = r as u8;
            let q = self.plan.rooms[r];
            let (x0, x1, y0, y1) = (q.x0 as f32, q.x1 as f32, q.y0 as f32, q.y1 as f32);
            let ahead = if go.len2() > 0.01 { go.norm() } else { from_angle(m.face) };
            // The corners beside the door come first: nobody sees into those
            // from outside. The second one in begins on the other side.
            let mut c = [v2(x0, y0), v2(x1, y0), v2(x0, y1), v2(x1, y1)];
            let flip = if self.mates[..MAX_MATES].iter().enumerate().any(|(j, o)| j != k && o.live && o.sweep.room == r as u8 && o.sweep.n > 0) { -1.0 } else { 1.0 };
            let rank = |p: V2| { let d = (p - m.p).norm(); d.dot(ahead) + if d.dot(ahead.perp()) * flip > 0.0 { 0.0 } else { 0.25 } };
            c.sort_unstable_by(|a, b| rank(*a).total_cmp(&rank(*b)));
            if !first { (m.sweep.spots, m.sweep.n, m.sweep.t) = ([c[0], c[1], c[2]], 3, LOOK) }
        }
        if m.sweep.n > 0 {
            let at = m.sweep.spots[0];
            m.sweep.t -= dt;
            if m.sweep.t <= 0.0 { m.sweep.spots.rotate_left(1); m.sweep.n -= 1; m.sweep.t = LOOK }
            return (Some(at), if sent { 0.3 } else { 1.0 });
        }
        if far {
            // The last of those sent looks back now and then.
            let left = (m.post - m.p).len();
            let last = sent && self.mates[..MAX_MATES].iter().enumerate().any(|(j, o)| j != k && o.live && o.hold && o.v.len() > 1.0) && self.mates[..MAX_MATES].iter().enumerate().all(|(j, o)| j == k || !o.live || !o.hold || (o.post - o.p).len() <= left);
            if last && (self.t * 1.5 + k as f32).sin() > 0.35 { return (Some(m.p - go.norm() * 4.0), 1.0) }
            return (None, 1.0);
        }
        if !m.hold { return (None, 1.0) }
        if m.sweep.on { m.sweep.on = false; self.say(m.p, SAY_CLEAR) }
        // One post, several doors: the ones nobody has are looked at in turn.
        m.sweep.next -= dt;
        if m.sweep.next <= 0.0 {
            m.sweep.next = 3.4;
            let (ways, n) = self.ways_in(m.post);
            let open = |w: V2| (w - m.watch).len() > 1.0 && !self.mates[..MAX_MATES].iter().enumerate().any(|(j, o)| j != k && o.live && o.hold && (o.watch - w).len() < 1.0);
            let left = ways[..n].iter().filter(|w| open(**w)).count();
            if left > 0 {
                if let Some(w) = ways[..n].iter().filter(|w| open(**w)).nth(m.sweep.turn as usize % left) { (m.sweep.spots[0], m.sweep.n, m.sweep.t) = (*w, 1, 1.1) }
                m.sweep.turn = m.sweep.turn.wrapping_add(1);
            }
        }
        (None, 1.0)
    }
}
