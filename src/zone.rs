// A sector of fire for one soldier: "from that tree to that tree". It opens
// where they stand and lies between two edges, each as long as it was marked.
// They stand there, turn from one edge to the other and shoot whoever comes into
// it. How much more they do depends on their mood: a few steps aside for another
// angle, or after whoever they see in there, and back again.
use crate::math::*;
use crate::mate::*;
use crate::sim::*;

pub const J_SECTOR: u8 = 16;
/// The next mood: stands still, moves a little, goes after them.
pub const J_MOOD: u8 = 17;
pub const CALM: u8 = 0;
pub const ACTIVE: u8 = 1;
pub const OFFENSIVE: u8 = 2;
/// Rays the shown wedge is made of.
pub const RAYS: usize = 25;
/// Closer than this to the soldier a click is no edge, and edges closer
/// together than this are one.
pub const LEAST: f32 = 1.0;
const SLIM: f32 = 0.1;
/// Half of what a single edge opens.
const LONE: f32 = 0.26;
const LONGEST: f32 = 26.0;
const ASIDE: f32 = 1.7;
/// From outside only whoever is this close is shot at, or anybody for some
/// seconds after a hit.
const CLOSE: f32 = 5.0;
const ANGRY: f32 = 4.0;

#[derive(Clone, Copy)]
pub struct Zone {
    pub on: bool,
    pub p: V2,
    /// The first edge, how far round it opens from there, and both lengths.
    pub from: f32, pub wide: f32, pub long: [f32; 2],
    /// Places beside `p`, which one it is, and seconds there.
    side: [V2; 2], n: u8, at: u8, t: f32,
    /// Where they are looking between the edges, and seconds they still mind
    /// what is outside.
    ph: f32, angry: f32,
}
pub const ZONE0: Zone = Zone { on: false, p: V2::ZERO, from: 0.0, wide: 0.0, long: [0.0; 2], side: [V2::ZERO; 2], n: 0, at: 0, t: 0.0, ph: 0.0, angry: 0.0 };
impl Zone {
    /// Between the edges through `a` and `b`, always the narrower way round.
    pub fn new(p: V2, a: V2, b: V2) -> Zone {
        let (mut a, mut b) = (a - p, b - p);
        let mut wide = wrap_angle(b.angle() - a.angle());
        if wide < 0.0 { (a, b, wide) = (b, a, -wide) }
        let long = [a.len().clamp(2.0, LONGEST), b.len().clamp(2.0, LONGEST)];
        if wide < SLIM || a.len() < LEAST || b.len() < LEAST {
            let (d, l) = if a.len() < b.len() { (b, long[1]) } else { (a, long[0]) };
            return Zone { on: true, p, from: d.angle() - LONE, wide: 2.0 * LONE, long: [l, l], ..ZONE0 };
        }
        Zone { on: true, p, from: a.angle(), wide, long, ..ZONE0 }
    }
    fn far(&self, f: f32) -> f32 { lerp(self.long[0], self.long[1], f.clamp(0.0, 1.0)) }
    pub fn mid(&self) -> V2 { from_angle(self.from + self.wide * 0.5) }
    pub fn has(&self, q: V2) -> bool {
        let d = q - self.p;
        let off = wrap_angle(d.angle() - self.from - self.wide * 0.5);
        off.abs() < self.wide * 0.5 + 0.05 && d.len() < self.far(off / self.wide + 0.5) + 0.6
    }
    /// Whether they mind somebody at `q` at all.
    pub fn minds(&self, q: V2, from: V2) -> bool { !self.on || self.angry > 0.0 || self.has(q) || (q - from).len() < CLOSE }
    fn stand(&self) -> V2 { if self.at == 0 { self.p } else { self.side[self.at as usize - 1] } }
}

impl World {
    /// The outer ends of the wedge, cut short by walls.
    pub fn fan(&self, z: &Zone) -> [V2; RAYS] {
        std::array::from_fn(|i| {
            let f = i as f32 / (RAYS - 1) as f32;
            let d = from_angle(z.from + z.wide * f);
            // The outer wall is no piece of cover.
            let rim = |p: f32, d: f32, h: f32| if d.abs() < 1e-4 { LONGEST } else { ((h * d.signum() - p) / d).max(0.0) };
            let far = z.far(f).min(rim(z.p.x, d.x, self.hw)).min(rim(z.p.y, d.y, self.hh));
            z.p + d * self.reach(z.p, d, far, CHEST)
        })
    }
    /// Where the wedge starts for this one: at their post, else where they are.
    pub fn stand_of(&self, k: usize) -> V2 { let m = &self.mates[k]; if !m.hold { self.open_near(m.p) } else if m.zone.on { m.zone.p } else { m.post } }
    pub fn give_sector(&mut self, k: usize, a: V2, b: V2) {
        let mut z = Zone::new(self.stand_of(k), a, b);
        for s in [1.0, -1.0] {
            let q = z.p + z.mid().perp() * (ASIDE * s);
            if self.open_cell(Self::cell(q)) && self.walkable(z.p, q, 0.34) { z.side[z.n as usize] = q; z.n += 1 }
        }
        let m = &mut self.mates[k];
        (m.with, m.hold, m.job, m.foe, m.way_t, m.build, m.bare, m.stuck, m.care_t) = (false, true, J_GO, 0, 0.0, 0.0, false, 0.0, 0.0);
        (m.post, m.watch, m.zone) = (z.p, z.p + z.mid() * 5.0, z);
        m.sweep.on = false;
    }

    /// From side to side, with the feet and with the eyes.
    pub fn step_zone(&mut self, m: &mut Mate, sense: f32, dt: f32) {
        if !m.zone.on || !m.hold { return }
        let z = &mut m.zone;
        z.angry = if m.inv > 0.0 { ANGRY } else { z.angry - dt };
        // Who notices more needs less time for it.
        z.ph += dt * (0.55 + 0.6 * sense) / z.wide.max(0.5);
        let s = (z.ph * 1.5708).sin();
        m.watch = m.p + from_angle(z.from + z.wide * (0.5 + 0.46 * s)) * 5.0;
        if m.job != J_GO { return }
        if m.mood == OFFENSIVE && !m.hush {
            // Whoever they see in there, but no further than its end.
            let z = *z;
            if self.by_id(m.foe).is_some_and(|i| !z.has(self.en[i].p) || self.en[i].state == T_GIVE) { (m.foe, m.way_t) = (0, 0.0) }
            if m.foe == 0 {
                let one = self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && e.state != T_GIVE && z.has(e.p) && self.sight(m.p, e.p, CHEST, 0.06)).min_by(|a, b| (a.p - m.p).len2().total_cmp(&(b.p - m.p).len2())).map(|e| e.id);
                if let Some(id) = one { (m.foe, m.way_t) = (id, 0.0) }
            }
            return;
        }
        if m.mood != ACTIVE { if z.at != 0 { z.at = 0; m.post = z.p; m.way_t = 0.0 } return }
        if m.mark != 0 || z.n == 0 { return }
        z.t += dt;
        if z.t > 5.0 { z.t = 0.0; z.at = (z.at + 1) % (z.n + 1); m.post = z.stand(); m.way_t = 0.0 }
    }
}
