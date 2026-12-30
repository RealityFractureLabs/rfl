// The test ground: an open field to try everything on. Targets at measured
// distances, a piece of every wall, houses to enter with people in them, all
// weapons, and a full squad. Nobody dies here for good.
use crate::knobs::*;
use crate::hunt::*;
use crate::level::*;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;
use crate::squad::R_HUNT;

/// Fixed targets, and whether they walk from side to side.
pub const TARGETS: [(f32, f32, bool); 13] = [
    (-21.0, 5.0, false), (-15.0, 5.0, false), (-9.0, 5.0, false),
    (-18.0, 0.0, true),
    (-21.0, -5.0, false), (-15.0, -5.0, false), (-9.0, -5.0, false),
    (-12.0, -10.0, true),
    (-21.0, -15.0, false), (-9.0, -15.0, false),
    // Behind the pieces of wall.
    (-2.0, 9.0, false), (3.0, 9.0, false), (8.0, 9.0, false),
];
/// What stands written on the ground.
pub const SIGNS: [(f32, f32, &str); 12] = [
    (-24.0, 5.0, "10 m"), (-24.0, -5.0, "20 m"), (-24.0, -15.0, "30 m"),
    (-2.0, 12.9, "Wood: any gun"), (3.0, 12.9, "Brick: bazooka"), (8.0, 12.9, "Concrete: nothing"),
    (-15.0, 17.6, "Shooting range"), (-15.0, 16.7, "0 twice: laser that locks on"), (-3.0, 20.6, "Wooden hut: stay out of the black smoke"), (19.0, 13.2, "Tower"), (5.0, -0.6, "House"), (16.0, 20.0, "Crates and barrels"),
];
const SQUAD_KINDS: [u8; MAX_MATES] = [ENGINEER, MEDIC, DRIFTER, SPLITTER];

#[derive(Clone, Copy)]
pub struct Range {
    pub on: bool,
    /// Seconds until a target stands up again, and its number while it stands.
    pub wait: [f32; TARGETS.len()], pub id: [u16; TARGETS.len()],
    pub calm: f32, fill: f32, pub away: f32,
    /// Shown for a moment: the player would have died, or an attack comes.
    pub said: (u8, f32),
    /// The holodeck: nothing is here but what is asked for.
    pub bare: bool,
}
impl Range {
    pub fn bare(&self) -> bool { cfg!(lab) && self.bare }
    pub fn title(&self) -> &'static str {
        #[cfg(lab)]
        if !crate::program::hall().title.is_empty() { return &crate::program::hall().title }
        if self.bare() { "Holodeck" } else { "Test ground" }
    }
}
pub const RANGE0: Range = Range { on: false, wait: [0.0; TARGETS.len()], id: [0; TARGETS.len()], calm: 0.0, fill: 0.0, away: 0.0, said: (0, 0.0), bare: false };

impl World {
    pub fn start_range(&mut self) {
        self.range = Range { on: true, ..RANGE0 };
        self.armory = true;
        for (k, kind) in SQUAD_KINDS.into_iter().enumerate() { self.mates[k] = Mate { live: true, kind, ..MATE0 } }
        self.start_wave(6);
        self.pl.turners = 3;
    }

    #[cfg(lab)]
    pub fn start_room(&mut self) {
        self.range = Range { on: true, bare: true, ..RANGE0 };
        self.armory = true;
        self.start_wave(6);
        for p in self.picks.iter_mut() { p.live = false }
    }

    /// A wall line along x or y with holes in it: (first cell, what fills it).
    pub fn wall_line(&mut self, flat: bool, s: i32, from: i32, to: i32, holes: &[(i32, Option<Surf>)], surf: Surf) {
        let mut put = |a: f32, b: f32, h: f32, t: f32, surf: Surf, hp: i32| {
            let (m, half) = ((a + b) * 0.5, (b - a) * 0.5);
            let (p, hx, hy) = if flat { (v2(m, s as f32), half, t) } else { (v2(s as f32, m), t, half) };
            self.add_cover(Cover { live: true, p, hx, hy, h, surf, hp, ..C0 });
        };
        let mut a = from as f32;
        for (g, kind) in holes.iter().map(|&(g, k)| (g as f32, k)).chain([(to as f32 + 0.5, None)]) {
            let end = if g > to as f32 { to as f32 } else { g - 0.5 };
            let n = if surf == Surf::Wall { 1 } else { ((end - a) / 2.2).ceil().max(1.0) as i32 };
            let l = (end - a) / n as f32;
            if l > 0.05 { for k in 0..n { put(a + l * k as f32, a + l * (k + 1) as f32, HIGH, 0.2, surf, WOOD_HP) } }
            match kind {
                Some(Surf::Door) => put(g - 0.5, g + 1.5, HIGH, 0.1, Surf::Door, 100),
                Some(s) => put(g - 0.5, g + 1.5, LOW, 0.18, s, (s == Surf::Window) as i32),
                None => {}
            }
            a = g + 1.5;
        }
    }

    /// Builds the field. Called in place of a base.
    pub fn field(&mut self) {
        #[cfg(lab)]
        if self.range.bare() { return self.bare_field() }
        (self.hw, self.hh) = (25.5, 25.5);
        for c in 0..CELLS { let p = Self::centre(c); if p.x.abs() < self.hw + 1.0 && p.y.abs() < self.hh + 1.0 { self.place[c] = OUTSIDE } }
        self.pl.p = v2(-12.0, 21.0);
        self.pl.v = V2::ZERO;
        self.pl.face = v2(0.0, -1.0);
        // Nowhere near: nothing is built here.
        self.portal = Portal { live: true, p: v2(300.0, 300.0), ..PORTAL0 };
        let rooms = [
            Room { x0: -25, x1: 25, y0: 18, y1: 25, kind: OUTSIDE }, Room { x0: -25, x1: -7, y0: -25, y1: 15, kind: OUTSIDE },
            // The house, four rooms.
            Room { x0: 1, x1: 10, y0: -13, y1: -9, kind: BARRACKS }, Room { x0: 12, x1: 21, y0: -13, y1: -9, kind: LABORATORY },
            Room { x0: 1, x1: 10, y0: -7, y1: -3, kind: CANTEEN }, Room { x0: 12, x1: 21, y0: -7, y1: -3, kind: OFFICE },
            // The tower.
            Room { x0: 16, x1: 22, y0: 5, y1: 11, kind: DEPOT },
        ];
        self.plan = Plan { n: rooms.len(), way: v2(0.0, -1.0), ..PLAN0 };
        for (i, r) in rooms.into_iter().enumerate() {
            self.plan.rooms[i] = r;
            if r.kind == OUTSIDE { continue }
            for y in r.y0 - 1..=r.y1 + 1 { for x in r.x0 - 1..=r.x1 + 1 { self.place[Self::cell(v2(x as f32, y as f32))] = r.kind } }
        }
        let (door, low, pane) = (Some(Surf::Door), Some(Surf::Block), Some(Surf::Window));
        self.wall_line(true, -2, 0, 22, &[(4, door), (8, pane), (15, low), (19, pane)], Surf::Wall);
        self.wall_line(true, -14, 0, 22, &[(5, pane), (15, door), (19, pane)], Surf::Wall);
        self.wall_line(false, 0, -14, -2, &[(-11, low), (-6, pane)], Surf::Brick);
        self.wall_line(false, 22, -14, -2, &[(-6, door)], Surf::Brick);
        self.wall_line(true, -8, 0, 22, &[(7, door), (18, None)], Surf::Wood);
        self.wall_line(false, 11, -14, -2, &[(-12, None), (-6, door)], Surf::Wood);
        self.wall_line(true, 4, 15, 23, &[(20, None)], Surf::Brick);
        self.wall_line(true, 12, 15, 23, &[(17, door)], Surf::Brick);
        self.wall_line(false, 15, 4, 12, &[(7, low)], Surf::Brick);
        self.wall_line(false, 23, 4, 12, &[], Surf::Wall);
        // Something that burns.
        self.wall_line(true, 15, -6, 0, &[(-3, None)], Surf::Wood);
        self.wall_line(true, 19, -6, 0, &[], Surf::Wood);
        for x in [-6, 0] { self.wall_line(false, x, 15, 19, &[], Surf::Wood) }
        // A piece of each.
        for (x, surf) in [(-2, Surf::Wood), (3, Surf::Brick), (8, Surf::Wall)] { self.wall_line(true, 11, x - 1, x + 1, &[], surf) }
        // The line to shoot from, and things to hide behind on the way in.
        let mut put = |x: f32, y: f32, hx: f32, hy: f32, surf: Surf, hp: i32| { self.add_cover(Cover { live: true, p: v2(x, y), hx, hy, h: LOW, surf, hp, ..C0 }); };
        for x in [-21.0, -15.0, -9.0] { put(x, 15.0, 1.6, 0.2, Surf::Block, 0) }
        for (x, y, hx, hy) in [(-3.0, 3.0, 0.2, 1.4), (3.0, 3.5, 1.4, 0.2), (10.0, 2.5, 1.4, 0.2), (-4.0, -6.0, 0.2, 1.4), (-4.0, -13.0, 0.2, 1.4), (6.0, -19.0, 1.4, 0.2), (15.0, -19.5, 1.4, 0.2), (12.0, 7.0, 0.2, 1.4)] { put(x, y, hx, hy, Surf::Block, 0) }
        for (x, y) in [(13.0, 21.0), (14.3, 21.0), (13.6, 22.3), (19.0, 21.5), (20.3, 22.5), (2.0, -19.0), (20.0, 1.0), (-1.2, 17.8)] { put(x, y, 0.5, 0.5, Surf::Crate, CRATE_HP) }
        self.map_walls();
        self.map_steps();
        let doors = [v2(4.5, -2.0), v2(15.5, -14.0), v2(22.0, -5.5), v2(7.5, -8.0), v2(18.5, -8.0), v2(11.0, -11.5), v2(11.0, -5.5), v2(15.5, -2.0), v2(0.0, -10.5), v2(20.5, 4.0), v2(17.5, 12.0), v2(15.0, 7.5), v2(8.5, -2.0), v2(19.5, -2.0), v2(5.5, -14.0), v2(19.5, -14.0), v2(0.0, -5.5)];
        for i in 2..self.plan.n { let r = self.plan.rooms[i]; self.furnish(&r, &doors) }
        for (b, p) in self.barrels.iter_mut().zip([v2(17.0, 19.0), v2(22.0, 19.0), v2(-18.0, -8.0), v2(7.0, 0.8), v2(-2.0, -17.0), v2(12.5, 3.5)]) { *b = Barrel { live: true, p, v: V2::ZERO, fuse: -1.0 } }
        for (p, k) in [(v2(-6.0, 23.0), PK_AMMO_), (v2(-4.0, 23.0), PK_AMMO_)] { self.lay(p, k) }
    }

    /// People in the house, on and off duty.
    fn garrison(&mut self) {
        for (r, kind) in [(2, DRIFTER), (3, SPLITTER), (4, DRIFTER), (5, MORTAR), (5, DRIFTER), (6, DRIFTER)] {
            let r = self.plan.rooms[r];
            let p = self.cell_in(&r);
            if !self.view[Self::cell(p)] { self.spawn(kind, false, Some(p)); }
        }
    }
    /// An attack on the player from the far side of the field, to hold against.
    pub fn raid(&mut self) {
        // One attack at a time, more or less.
        if self.en.iter().filter(|e| e.live && human(e.kind)).count() > 13 { return }
        let me = self.pl.p;
        let far = if me.y > 0.0 { -24.0 } else { 24.0 };
        for k in 0..9 {
            let kind = [DRIFTER, DRIFTER, SPLITTER, DRIFTER, SPITTER, CHARGER, DRIFTER, MORTAR, WARDEN][k];
            let p = self.open_near(v2(-8.0 + k as f32 * 3.0, far));
            if !self.spawn(kind, false, Some(p)) { break }
            let id = self.next_id.wrapping_sub(1);
            if let Some(e) = self.en.iter_mut().find(|e| e.live && e.id == id) { (e.info, e.last, e.role) = (1.0, me, R_HUNT) }
        }
        self.range.said = (1, 3.0);
        self.emit(EV_SHOUT, v2(me.x * 0.5, far * 0.5), 1.0, V2::ZERO, 1.0, 0.0);
    }

    fn refill(&mut self, dt: f32) {
        self.range.fill -= dt;
        if self.range.fill <= 0.0 {
            self.range.fill = 1.0;
            for k in 0..ARMS.len() { self.pl.spare[k] = self.pl.spare[k].max(crate::kit::FILL[k]) }
            (self.pl.flashes, self.pl.smokes) = (4, 3);
            (self.pl.mines, self.pl.wires) = (crate::traps::MOST_MINES, crate::traps::MOST_WIRES);
            (self.pl.nades, self.pl.bigs, self.pl.turners) = (4, 2, self.pl.turners.max(1));
            for m in self.mates.iter_mut() { m.planks = m.planks.max(2); m.guns = m.guns.max(1) }
            // The second human's throws are filled the same way, and told of it.
            if self.remote.on && self.remote.kit != crate::coop::KIT_CAP { self.remote.kit = crate::coop::KIT_CAP; self.remote.dirty = true }
        }
    }
    pub fn direct_range(&mut self, dt: f32) {
        self.range.said.1 -= dt;
        if self.range.bare() { return self.refill(dt) }
        // The hut catches fire soon, to see how that goes.
        if self.wave_t > 4.0 && self.wave_t - dt <= 4.0 { self.ignite(v2(-3.0, 19.8), 12.0) }
        for (k, &(x, y, walks)) in TARGETS.iter().enumerate() {
            let id = self.range.id[k];
            let p = v2(x + if walks { (self.t * 0.7 + x).sin() * 5.0 } else { 0.0 }, y);
            if let Some(i) = self.by_id(id) {
                // It rocks when hit, and comes back to its place.
                let e = &mut self.en[i];
                let home = p - e.p;
                e.v += (home * 5.0 - e.v) * (1.0 - decay(5.0, dt));
                e.face = 1.5708;
                continue;
            }
            self.range.wait[k] -= dt;
            if self.range.wait[k] > 0.0 { continue }
            self.range.wait[k] = 2.0;
            if self.spawn(DUMMY, false, Some(p)) { self.range.id[k] = self.next_id.wrapping_sub(1) }
        }
        self.refill(dt);
        // Whoever falls is back after a while, beside the player.
        if !on(REFILL) || self.mates[..MAX_MATES].iter().all(|m| m.live) { self.range.away = 0.0 } else {
            self.range.away += dt;
            if self.range.away > 8.0 {
                self.range.away = 0.0;
                if let Some(k) = (0..MAX_MATES).find(|&k| !self.mates[k].live) {
                    let p = self.open_near(self.pl.p + v2(1.0, 1.0));
                    let kind = SQUAD_KINDS.into_iter().find(|&q| !self.mates[..MAX_MATES].iter().any(|m| m.live && m.kind == q)).unwrap_or(DRIFTER);
                    self.mates[k] = Mate { live: true, kind, p, way: p, post: p, ..MATE0 };
                }
            }
        }
        if !self.barrels.iter().any(|b| b.live) { self.barrels[0] = Barrel { live: true, p: v2(17.0, 19.0), v: V2::ZERO, fuse: -1.0 } }
        // The house fills up again when it has been empty for a while.
        if self.en.iter().any(|e| e.live && human(e.kind)) { self.range.calm = 0.0 } else {
            self.range.calm += dt;
            if on(REFILL) && self.range.calm > if self.wave_t < 2.0 { 0.5 } else { 25.0 } { self.range.calm = 0.0; self.garrison() }
        }
    }
}
const PK_AMMO_: u8 = crate::kit::PK_AMMO;
