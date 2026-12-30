// Lamps on the walls, the light on the gun, fires, and the dark in between.
// Light is kept per floor cell: the scene draws with it, and people see by it.
use crate::knobs::*;
use crate::level::*;
use crate::math::*;
use crate::sim::*;

pub const MAX_LAMPS: usize = 48;
pub const MAX_FIRES: usize = 20;
/// How far a lamp reaches, in cells, and the side of the patch it lights.
const REACH: i32 = 7;
const SIDE: usize = REACH as usize * 2 + 1;
/// The light on the gun: how far, and the cosine of its half angle.
pub const TORCH: f32 = 10.0;
const TORCH_COS: f32 = 0.9;
/// Below this nobody is made out from further than a few steps.
pub const DARK: f32 = 0.16;

#[derive(Clone, Copy)]
pub struct Lamp {
    pub live: bool, pub broken: bool, pub p: V2, /// Away from its wall.
    pub n: V2, pub shaky: bool, pub on: f32, dirty: bool, map: [u8; SIDE * SIDE],
}
#[cfg(lab)]
impl Lamp { pub fn soil(&mut self) { self.dirty = true } }
pub const LAMP0: Lamp = Lamp { live: false, broken: false, p: V2::ZERO, n: V2::ZERO, shaky: false, on: 1.0, dirty: false, map: [0; SIDE * SIDE] };
#[derive(Clone, Copy)]
pub struct Fire { pub p: V2, pub t: f32, pub tick: f32, /// What it still has in it to spread, see `blaze`.
    pub fresh: f32, /// How long it has burned, and if there is wood to live on.
    pub age: f32, pub fed: bool, map: [u8; SIDE * SIDE] }
pub const FIRE0: Fire = Fire { p: V2::ZERO, t: 0.0, tick: 0.0, fresh: 0.0, age: 0.0, fed: false, map: [0; SIDE * SIDE] };

impl World {
    /// Most rooms get a lamp or two. Some are dark, never the first one or the hall.
    pub fn hang_lamps(&mut self, wave: u32) {
        for l in self.lamps.iter_mut() { l.live = false }
        for f in self.fires.iter_mut() { f.t = 0.0 }
        self.blaze = crate::blaze::BLAZE0;
        self.lum = [if self.portal.live { 0 } else { 255 }; CELLS];
        if !self.portal.live { return }
        let gloom = (0.2 + 0.015 * wave as f32).min(0.38);
        let mut k = 0;
        for i in 0..self.plan.n {
            let r = self.plan.rooms[i];
            if r.kind == OUTSIDE { continue }
            let dark = !matches!(r.kind, YARD | HALL) && self.rng.f() < gloom;
            let (w, h) = (r.x1 - r.x0 + 1, r.y1 - r.y0 + 1);
            let want = if w * h > 60 { 3 } else if w * h > 26 { 2 } else { 1 };
            // Spread out, and the first room is lit all over.
            let want = if r.kind == YARD { 3 } else if self.site.on { want.min(2) } else { want };
            let apart = (w.max(h) as f32 / want as f32 * 0.8).max(4.0);
            let mut got = [V2::ZERO; 3];
            let mut n = 0;
            for _ in 0..60 {
                if n == want || k == MAX_LAMPS { break }
                // A cell along one side, with a wall behind it.
                let side = self.rng.below(4);
                let (x, y, d) = match side {
                    0 => (r.x0 + self.rng.below(w as usize) as i32, r.y0, v2(0.0, -1.0)),
                    1 => (r.x0 + self.rng.below(w as usize) as i32, r.y1, v2(0.0, 1.0)),
                    2 => (r.x0, r.y0 + self.rng.below(h as usize) as i32, v2(-1.0, 0.0)),
                    _ => (r.x1, r.y0 + self.rng.below(h as usize) as i32, v2(1.0, 0.0)),
                };
                let c = v2(x as f32, y as f32);
                // What it hangs on: a wall inside, or the outer rim.
                let back = c + d;
                let rim = back.x.abs() > self.hw - 0.3 || back.y.abs() > self.hh - 0.3;
                let hold = self.cover.iter().find(|q| q.live && q.wall() && (back.x - q.p.x).abs() < q.hx + 0.35 && (back.y - q.p.y).abs() < q.hy + 0.35);
                let p = match hold {
                    Some(q) => if d.x == 0.0 { v2(c.x, q.p.y - d.y * (q.hy + 0.07)) } else { v2(q.p.x - d.x * (q.hx + 0.07), c.y) },
                    None if rim => if d.x == 0.0 { v2(c.x, d.y * (self.hh - 0.07)) } else { v2(d.x * (self.hw - 0.07), c.y) },
                    None => continue,
                };
                if got[..n].iter().any(|q| (*q - p).len() < apart) || self.cover.iter().any(|q| q.live && q.door() && (q.p - p).len() < 1.2) { continue }
                got[n] = p;
                n += 1;
                let shaky = self.rng.f() < 0.12;
                self.lamps[k] = Lamp { live: true, broken: dark, p, n: -d, shaky, dirty: true, ..LAMP0 };
                k += 1;
            }
        }
        for i in 0..k { self.trace_lamp(i) }
        self.sum_light();
    }
    /// Marks the lamps whose light may have changed: a door moved, a wall fell.
    pub fn relight(&mut self, p: V2) { for l in self.lamps.iter_mut() { if l.live && !l.broken && (l.p - p).len() < REACH as f32 + 1.0 { l.dirty = true } } }

    #[cfg(lab)]
    pub fn set_lamp(&mut self, p: V2) -> Option<usize> {
        let i = self.lamps.iter().position(|l| !l.live)?;
        self.lamps[i] = Lamp { live: true, p, n: v2(0.0, 1.0), dirty: true, ..LAMP0 };
        Some(i)
    }
    fn trace(&self, p: V2, far: f32) -> [u8; SIDE * SIDE] {
        let mut map = [0; SIDE * SIDE];
        let c = Self::cell(p);
        let (cx, cy) = ((c % GW) as i32, (c / GW) as i32);
        for y in 0..SIDE { for x in 0..SIDE {
            let (gx, gy) = (cx + x as i32 - REACH, cy + y as i32 - REACH);
            if gx < 0 || gy < 0 || gx >= GW as i32 || gy >= GH as i32 { continue }
            let j = gy as usize * GW + gx as usize;
            let q = Self::centre(j);
            let d = (q - p).len() / far;
            if d >= 1.0 || self.wall[j] || !self.los(p, q, HIGH - 0.1, 0.0) { continue }
            // Crates and beds only soften it; a person's height throws a shadow.
            let k = (1.0 - d * d) * if self.los(p, q, 0.8, 0.0) { 1.0 } else { 0.4 };
            map[y * SIDE + x] = (k * 255.0) as u8;
        } }
        map
    }
    pub fn trace_lamp(&mut self, i: usize) {
        let l = self.lamps[i];
        self.lamps[i].dirty = false;
        if !l.broken { self.lamps[i].map = self.trace(l.p + l.n * 0.35, 7.2) }
    }
    fn sum_light(&mut self) {
        self.lum = [0; CELLS];
        let mut add = |p: V2, map: &[u8; SIDE * SIDE], k: f32| {
            let c = Self::cell(p);
            let (cx, cy) = ((c % GW) as i32, (c / GW) as i32);
            for y in 0..SIDE { for x in 0..SIDE {
                let m = map[y * SIDE + x];
                if m == 0 { continue }
                let j = ((cy + y as i32 - REACH) as usize * GW) + (cx + x as i32 - REACH) as usize;
                self.lum[j] = self.lum[j].saturating_add((m as f32 * k) as u8);
            } }
        };
        for l in self.lamps.iter().filter(|l| l.live && !l.broken) { add(l.p + l.n * 0.35, &l.map, 0.85 * l.on) }
        for f in self.fires.iter().filter(|f| f.t > 0.0) { add(f.p, &f.map, 0.8 * f.t.min(1.0)) }
        // Out of doors it is day.
        if self.range.on { for c in 0..CELLS { if self.place[c] == OUTSIDE { self.lum[c] = if k(DAY) < 1.0 { self.lum[c].max((215.0 * k(DAY)) as u8).max(8) } else { 215 } } } return }
        // The moon, under the trees less of it.
        if self.site.on {
            // At the gate there is hardly any, south of the wall.
            let dark = self.stand.on;
            for c in self.cells() {
                let y = (c / GW) as f32 - EXY;
                let flood = dark && self.site.knows && y > 33.0 && y < crate::woods::FLOOD.1;
                let night = dark && !flood && c / GW > (EXY + 33.0) as usize;
                let m = match self.place[c] { OUTSIDE | ROAD | GRASS => if night { crate::woods::NIGHT.0 } else { 54 }, WOODS if flood => crate::woods::FLOOD.0, WOODS => if night { crate::woods::NIGHT.1 } else { 45 }, _ => 0 };
                self.lum[c] = self.lum[c].saturating_add(m)
            }
            return self.shine();
        }
        // The portal lights its hall by itself.
        if self.portal.live { let c = Self::cell(self.portal.p); self.lum[c] = self.lum[c].max(120) }
    }
    pub fn step_light(&mut self, dt: f32) {
        if !self.portal.live { return }
        for l in self.lamps.iter_mut().filter(|l| l.live && !l.broken && l.shaky) {
            // A bad contact: mostly on, now and then a stutter.
            let s = (self.t * 1.3 + l.p.x).sin() + (self.t * 0.71 + l.p.y).sin();
            l.on = if s > 1.1 && (self.t * 23.0 + l.p.x * 5.0).sin() > 0.0 { 0.15 } else { 1.0 };
        }
        if let Some(i) = (0..MAX_LAMPS).find(|&i| self.lamps[i].live && self.lamps[i].dirty) { self.trace_lamp(i) }
        self.lum_t -= dt;
        if self.lum_t <= 0.0 { self.lum_t = 0.05; self.sum_light() }
        for i in 0..MAX_FIRES {
            if self.fires[i].t <= 0.0 { continue }
            self.fires[i].t -= dt;
            self.fires[i].age += dt;
            self.fires[i].tick -= dt;
            if self.fires[i].tick > 0.0 { continue }
            self.fires[i].tick = 0.3;
            let p = self.fires[i].p;
            for j in 0..MAX_ENEMIES {
                let e = self.en[j];
                if e.live && e.spawn <= 0.0 && e.z < 0.6 && !matches!(e.kind, IMP | DEMON | TURRET | BOSS) && (e.p - p).len() < 0.8 + e.r { self.en[j].fear += 0.5; self.hurt(j, 7.0 * k(BURNS), S_BLAST, (e.p - p).norm(), 0) }
            }
            let d = self.pl.p - p;
            if self.pl.z < 0.6 && self.pl.dash_t <= 0.0 && d.len() < 0.85 { self.by = BY_FIRE; self.nick(d.norm(), 0.25) }
            if d.len() < 9.0 { self.emit(EV_TREAD, p, 0.2, V2::ZERO, 1.0 - d.len() / 9.0, 2.0) }
        }
    }
    /// A guest's screen only: the fires the host reports, lit and put out here
    /// without any of their harm (the host decides who is burnt).
    pub fn mirror_fires(&mut self, list: &[(V2, f32)]) {
        let mut used = [false; MAX_FIRES];
        let mut changed = false;
        for f in self.fires.iter_mut().filter(|f| f.t > 0.0) {
            match list.iter().enumerate().find(|(j, q)| !used[*j] && (q.0 - f.p).len2() < 0.09) {
                Some((j, q)) => { used[j] = true; f.t = q.1 }
                None => { f.t = 0.0; changed = true }
            }
        }
        for (j, q) in list.iter().enumerate().take(MAX_FIRES) {
            if used[j] || self.wall[Self::cell(q.0)] { continue }
            let map = self.trace(q.0, 5.5);
            if let Some(f) = self.fires.iter_mut().find(|f| f.t <= 0.0) { *f = Fire { p: q.0, t: q.1, tick: 1.0, fresh: 0.0, age: 1.0, fed: true, map }; changed = true }
        }
        if changed { self.lum_t = 0.0 }
    }
    /// A guest's screen only: lamps and fires lit as the host's are, nobody hurt.
    pub fn glow(&mut self, dt: f32) {
        if !self.portal.live { return }
        for l in self.lamps.iter_mut().filter(|l| l.live && !l.broken && l.shaky) {
            let s = (self.t * 1.3 + l.p.x).sin() + (self.t * 0.71 + l.p.y).sin();
            l.on = if s > 1.1 && (self.t * 23.0 + l.p.x * 5.0).sin() > 0.0 { 0.15 } else { 1.0 };
        }
        if let Some(i) = (0..MAX_LAMPS).find(|&i| self.lamps[i].live && self.lamps[i].dirty) { self.trace_lamp(i) }
        for f in self.fires.iter_mut().filter(|f| f.t > 0.0) { f.t -= dt; f.age += dt }
        self.lum_t -= dt;
        if self.lum_t <= 0.0 { self.lum_t = 0.05; self.sum_light() }
    }
    pub fn ignite(&mut self, p: V2, t: f32) {
        if !self.portal.live || self.wall[Self::cell(p)] || self.fires.iter().any(|f| f.t > 0.0 && (f.p - p).len() < 1.3) { return }
        let map = self.trace(p, 5.5);
        let t = t * k(LASTS);
        if let Some(f) = self.fires.iter_mut().find(|f| f.t <= 0.0) { *f = Fire { p, t, tick: 0.4, fresh: if t > 4.0 { 1.0 } else { 0.0 }, age: 0.0, fed: false, map } }
    }
    /// Breaks the lamps within `r`, and what is left of one may catch fire.
    pub fn smash(&mut self, p: V2, r: f32) {
        for i in 0..MAX_LAMPS {
            let l = self.lamps[i];
            if !l.live || l.broken || (l.p - p).len() > r || (r > 1.0 && !self.los(p, l.p + l.n * 0.3, HIGH - 0.1, 0.0)) { continue }
            self.lamps[i].broken = true;
            self.lum_t = 0.0;
            self.emit(EV_BREAK, l.p + l.n * 0.1, 1.2, l.n, 2.0, 0.0);
            self.noise(l.p, 6.0);
            if self.rng.f() < 0.22 { self.ignite(l.p + l.n * 0.55, 6.0) }
        }
    }

    /// What the light on the gun adds at a place, not counting walls.
    pub fn torch_at(&self, q: V2) -> f32 {
        if !self.torch || !self.pl.alive || !self.portal.live { return 0.0 }
        let d = q - self.pl.p;
        let l = d.len();
        if l > TORCH { return 0.0 }
        if l < 1.0 { return 0.35 }
        let k = ((d.dot(self.pl.face) / l - TORCH_COS) / (1.0 - TORCH_COS) * 2.5).clamp(0.0, 1.0);
        k * (1.0 - (l / TORCH) * (l / TORCH))
    }
    /// 0 pitch dark to 1.
    pub fn light_at(&self, q: V2) -> f32 { (self.lum[Self::cell(q)] as f32 / 255.0 + self.torch_at(q)).min(1.0) }
    /// How plainly the player stands out, for those who have not noticed them.
    pub fn exposed(&self) -> f32 {
        if self.site.on { return self.site_exposed() }
        let l = self.lum[Self::cell(self.pl.p)] as f32 / 255.0;
        let own = if self.pl.quiet < 0.4 { 1.0 } else if self.torch && l < 0.5 { 0.8 } else { 0.0 };
        (0.35 + l * 1.3).max(own).min(1.0) * self.stealth()
    }
    /// The way a shadow falls at a place, and how plain it is.
    pub fn shadow(&self, p: V2) -> (V2, f32) {
        let mut best = (V2::ZERO, 0.0f32);
        let c = Self::cell(p);
        let (x, y) = ((c % GW) as i32, (c / GW) as i32);
        let mut look = |at: V2, map: Option<&[u8; SIDE * SIDE]>, k: f32| {
            let j = Self::cell(at);
            let (dx, dy) = (x - (j % GW) as i32 + REACH, y - (j / GW) as i32 + REACH);
            if dx < 0 || dy < 0 || dx >= SIDE as i32 || dy >= SIDE as i32 { return }
            let k = k * map.map_or(1.0, |m| m[dy as usize * SIDE + dx as usize] as f32 / 255.0);
            if k > best.1 { best = ((p - at).norm() * (0.5 + 0.28 * (p - at).len()), k) }
        };
        for l in self.lamps.iter().filter(|l| l.live && !l.broken) { look(l.p + l.n * 0.35, Some(&l.map), l.on) }
        for f in self.fires.iter().filter(|f| f.t > 0.0) { look(f.p, Some(&f.map), 1.1) }
        let t = self.torch_at(p);
        if t > 0.3 && (p - self.pl.p).len() > 1.2 { look(self.pl.p, None, t * 1.2) }
        best
    }
}
