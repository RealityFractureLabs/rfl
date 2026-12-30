// What the player builds: barricades, sentry guns and mines. Which way a thing
// faces is worked out from where trouble will come from, until it is turned by
// hand; what stands already can be turned and mended.
use crate::mate::*;
use crate::math::*;
use crate::sim::*;
use crate::stand::*;

/// Half the angle a sentry gun covers without turning on its foot.
pub const ARC: f32 = 1.2;
/// How fast it turns on its foot when they come from elsewhere.
const FOOT: f32 = 2.2;
/// Hit points that one mending gives back, and what it costs.
const MEND: i32 = 45;
const MEND_COST: i32 = 1;

/// One of the eight directions of the compass.
pub fn octant(d: V2) -> u8 { (d.angle() / 0.785398).round().rem_euclid(8.0) as u8 % 8 }
pub fn heading(o: u8) -> V2 { from_angle(o as f32 * 0.785398) }
fn wall_like(job: u8) -> bool { matches!(job, J_WALL | J_OWN_WALL) }

impl World {
    /// The way a thing built at `p` should face: at somebody in sight, else
    /// away from what it protects.
    pub fn plan_dir(&self, job: u8, p: V2) -> u8 {
        let foe = self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.shown && e.kind != DUMMY && (e.p - p).len() < 15.0).min_by(|a, b| (a.p - p).len2().total_cmp(&(b.p - p).len2())).map(|e| e.p - p);
        let d = if let Some(d) = foe { d }
            else if self.stand.on && self.stand.act == ATTACK { PORTAL_AT - p }
            else if self.stand.on { if (p - ENGINE).len() > 1.8 { p - ENGINE } else { PORTAL_AT - p } }
            else if (p - self.pl.p).len() > 0.6 { p - self.pl.p } else { self.pl.face };
        // A barricade lies along the map, across the way they come.
        if wall_like(job) { if d.x.abs() > d.y.abs() { if d.x > 0.0 { 0 } else { 4 } } else if d.y > 0.0 { 2 } else { 6 } } else { octant(d) }
    }
    /// 0 fine, 1 too far, 2 in the way, 3 not enough parts.
    pub fn may_build(&self, job: u8, p: V2, dir: V2) -> u8 {
        let cost = match job { J_OWN_WALL => WALL_COST, J_OWN_GUN => GUN_COST, _ => MINE_COST };
        if self.stand.parts < cost { return 3 }
        if (p - self.pl.p).len() > BUILD_FAR { return 1 }
        if self.has_room(job, p, across(dir)) { 0 } else { 2 }
    }
    /// Nothing and nobody stands where this should go.
    pub fn has_room(&self, job: u8, p: V2, turned: bool) -> bool {
        let (hx, hy) = Self::size_of(job, turned);
        let on = |q: V2, r: f32| (q.x - p.x).abs() < hx + r && (q.y - p.y).abs() < hy + r;
        if p.x.abs() > self.hw - 0.3 || p.y.abs() > self.hh - 0.3 { return false }
        if job != J_OWN_MINE && (on(self.pl.p, 0.3) || self.en.iter().any(|e| e.live && on(e.p, 0.3)) || self.mates.iter().any(|m| m.live && on(m.p, 0.25))) { return false }
        !self.cover[..self.top].iter().any(|c| c.live && (c.p.x - p.x).abs() < c.hx + hx - 0.06 && (c.p.y - p.y).abs() < c.hy + hy - 0.06)
    }
    fn size_of(job: u8, turned: bool) -> (f32, f32) { match job { J_OWN_WALL if turned => (0.22, 0.98), J_OWN_WALL => (0.98, 0.22), J_OWN_GUN => (0.4, 0.4), _ => (0.2, 0.2) } }
    /// Where a thing really goes: the ends of barricades meet on a grid, so
    /// that two of them make a wall.
    pub fn snap(&self, job: u8, p: V2) -> V2 { if wall_like(job) { v2((p.x * 2.0).round() * 0.5, (p.y * 2.0).round() * 0.5) } else { p } }
    pub fn build(&mut self, job: u8, p: V2, dir: V2) -> bool {
        let p = self.snap(job, p);
        if self.may_build(job, p, dir) != 0 { self.emit(EV_EMPTY, self.pl.p, 0.5, V2::ZERO, 0.0, 0.0); return false }
        match job {
            J_OWN_WALL => { self.raise_wall(p, across(dir)); self.stand.parts -= WALL_COST }
            J_OWN_GUN => { self.raise_gun(p, dir); self.stand.parts -= GUN_COST }
            _ => {
                let Some(m) = self.recon.mines.iter_mut().find(|m| !m.live) else { return false };
                *m = crate::recon::Mine { live: true, p, own: true, known: true, end: p, ..crate::recon::MINE0 };
                self.stand.parts -= MINE_COST;
            }
        }
        self.emit(EV_LAND, p, 0.4, V2::ZERO, 0.0, 0.0);
        self.emit(EV_WELD, p, 0.6, V2::ZERO, 0.0, 0.0);
        true
    }
    pub fn raise_wall(&mut self, p: V2, turned: bool) {
        let (hx, hy) = Self::size_of(J_OWN_WALL, turned);
        let Some(c) = self.cover.iter().position(|c| !c.live) else { return };
        self.cover[c] = Cover { live: true, p, hx, hy, h: LOW, surf: Surf::Crate, hp: WALL_HP, made: true, ..C0 };
        self.top = self.top.max(c + 1);
        self.banded = false;
        self.grid_t = 0.0;
    }
    pub fn raise_gun(&mut self, p: V2, f: V2) {
        let j = (MAX_MATES..SLOTS).min_by_key(|&j| if self.mates[j].live { self.mates[j].hp } else { -1 }).unwrap_or(MAX_MATES);
        self.mates[j] = Mate { live: true, kind: TURRET, p, post: p, way: p, face: f.angle(), watch: p + f * 6.0, hp: 12, hold: true, ..MATE0 };
    }

    // ---- what stands already -----------------------------------------------

    /// A sentry gun of theirs within reach.
    pub fn own_gun(&self) -> Option<usize> { if !self.pl.alive { return None } (MAX_MATES..SLOTS).find(|&k| self.mates[k].live && self.mates[k].kind == TURRET && (self.mates[k].p - self.pl.p).len() < 1.35) }
    fn worn_wall(&self) -> Option<usize> { let p = self.pl.p; self.cover[..self.top].iter().position(|c| c.live && c.made && c.hp < WALL_HP - 8 && (p.x - c.p.x).abs() < c.hx + 0.8 && (p.y - c.p.y).abs() < c.hy + 0.8) }
    pub fn at_works(&self) -> u8 {
        if self.worn_wall().is_some() && self.stand.parts >= MEND_COST { H_MEND } else if self.own_gun().is_some() { H_AIM } else { 0 }
    }
    pub fn see_to(&mut self, what: u8) {
        if what == H_AIM { if let Some(k) = self.own_gun() { self.turn_gun(k) } }
        else if let Some(c) = self.worn_wall() {
            self.stand.parts -= MEND_COST;
            self.cover[c].hp = (self.cover[c].hp + MEND).min(WALL_HP);
            self.cover[c].flash = 0.1;
            let p = self.cover[c].p;
            self.emit(EV_WELD, p, 0.6, V2::ZERO, 0.0, 0.0);
        }
    }
    /// It faces where the player looks from now on.
    pub fn turn_gun(&mut self, k: usize) {
        let (p, f) = (self.mates[k].p, self.pl.face.norm());
        self.mates[k].watch = p + f * 6.0;
        self.emit(EV_LOCK, p, 0.6, V2::ZERO, 0.0, 0.0);
    }
    /// Nobody in the arc, but somebody elsewhere: the whole gun comes round, so
    /// that one set up the wrong way still helps, only later.
    pub fn swing_round(m: &mut Mate, to: V2, dt: f32) {
        let base = (m.watch - m.p).angle();
        let off = wrap_angle((to - m.p).angle() - base);
        if off.abs() > ARC * 0.8 { m.watch = m.p + from_angle(base + off.clamp(-FOOT * dt, FOOT * dt)) * 6.0 }
    }
}
/// A barricade against something from the side runs north and south.
pub fn across(dir: V2) -> bool { dir.x.abs() > dir.y.abs() }
