// The base the player breaks into: a yard, then offices, barracks, stores and
// laboratories, and at the far end the hall where the portal is built. Rooms
// come from splitting a rectangle, doors from a spanning tree with loops added,
// so there is always a way through and mostly a second one.
use crate::hunt::*;
use crate::math::*;
use crate::sim::*;

pub const YARD: u8 = 1;
pub const CORRIDOR: u8 = 2;
pub const OFFICE: u8 = 3;
pub const BARRACKS: u8 = 4;
pub const INFIRMARY: u8 = 5;
pub const DEPOT: u8 = 6;
pub const LABORATORY: u8 = 7;
pub const CHAPEL: u8 = 8;
pub const HALL: u8 = 9;
pub const CANTEEN: u8 = 10;
pub const PLACES: [&str; 15] = ["", "Yard", "Corridor", "Office", "Barracks", "Infirmary", "Depot", "Laboratory", "Chapel", "Portal hall", "Canteen", "Outside", "Woods", "Road", "Tall grass"];
pub const OUTSIDE: u8 = 11;
/// Outdoors in the compound.
pub const WOODS: u8 = 12;
pub const ROAD: u8 = 13;
pub const GRASS: u8 = 14;

/// A room as inclusive grid cells, centred on the level.
#[derive(Clone, Copy)]
pub struct Room { pub x0: i32, pub x1: i32, pub y0: i32, pub y1: i32, pub kind: u8 }
const ROOM0: Room = Room { x0: 0, x1: 0, y0: 0, y1: 0, kind: 0 };
impl Room {
    pub fn mid(&self) -> V2 { v2((self.x0 + self.x1) as f32 * 0.5, (self.y0 + self.y1) as f32 * 0.5) }
    fn area(&self) -> i32 { (self.x1 - self.x0 + 1) * (self.y1 - self.y0 + 1) }
}
pub const MAX_ROOMS: usize = 40;
#[derive(Clone, Copy)]
pub struct Plan {
    pub rooms: [Room; MAX_ROOMS], pub n: usize,
    /// Where the wounded go.
    pub beds: [V2; 6], pub bed_n: usize,
    /// The way through the level, from the yard to the hall.
    pub way: V2,
}
pub const PLAN0: Plan = Plan { rooms: [ROOM0; MAX_ROOMS], n: 0, beds: [V2::ZERO; 6], bed_n: 0, way: V2::ZERO };

/// A wall line. `across` runs across the level at `s` steps from the start.
#[derive(Clone, Copy)]
struct Line { across: bool, s: i32, from: i32, to: i32 }
#[derive(Clone, Copy)]
struct Rect { a0: i32, a1: i32, b0: i32, b1: i32 }
#[derive(Clone, Copy, PartialEq)]
enum Gap { Open, Low, Door, Steel, Window }
#[derive(Clone, Copy)]
struct Opening { across: bool, s: i32, g: i32, n: i32, kind: Gap }

const T: f32 = 0.2;
/// The narrowest gap left between two things.
const WALK: f32 = 0.86;

impl World {
    /// Builds the level for a wave. Lengths grow with the wave, and the way
    /// leads up the screen most often, sometimes to a side or down.
    pub fn base(&mut self, wave: u32) {
        let w = wave as i32;
        let (la, lb) = ((31 + 2 * w).min(51), (21 + 2 * (w / 4)).min(25));
        let way = if wave == 1 { v2(0.0, -1.0) } else { [v2(0.0, -1.0), v2(1.0, 0.0), v2(0.0, -1.0), v2(-1.0, 0.0), v2(0.0, 1.0)][self.rng.below(5)] };
        let (ca, cb) = ((la - 1) as f32 * 0.5, (lb - 1) as f32 * 0.5);
        let side = way.perp();
        let at = |a: f32, b: f32| way * (a - ca) + side * (b - cb);
        let upright = way.x == 0.0;
        (self.hw, self.hh) = if upright { (lb as f32 * 0.5, la as f32 * 0.5) } else { (la as f32 * 0.5, lb as f32 * 0.5) };

        // Rooms, and the lines between them.
        let mut rooms = [Rect { a0: 0, a1: 0, b0: 0, b1: 0 }; MAX_ROOMS];
        let mut lines = [Line { across: true, s: 0, from: 0, to: 0 }; MAX_ROOMS];
        let (mut rn, mut ln) = (0, 0);
        let mut room = |r: Rect| { if rn < MAX_ROOMS { rooms[rn] = r; rn += 1 } };
        let mut line = |l: Line| { if ln < MAX_ROOMS { lines[ln] = l; ln += 1 } };
        let far = la - 11;
        line(Line { across: true, s: 6, from: 0, to: lb - 1 });
        line(Line { across: true, s: far, from: 0, to: lb - 1 });
        room(Rect { a0: 0, a1: 5, b0: 0, b1: lb - 1 });
        // The hall is eleven wide, with rooms beside it.
        let left = if lb >= 23 { (lb - 13) / 2 } else if self.rng.below(2) == 0 { lb - 12 } else { -1 };
        room(Rect { a0: far + 1, a1: la - 1, b0: left + 1, b1: left + 11 });
        for (b0, b1, s) in [(0, left - 1, left), (left + 13, lb - 1, left + 12)] {
            if b1 - b0 < 3 { continue }
            line(Line { across: false, s, from: far + 1, to: la - 1 });
            let cut = far + 5 + self.rng.below(2) as i32;
            line(Line { across: true, s: cut, from: b0, to: b1 });
            room(Rect { a0: far + 1, a1: cut - 1, b0, b1 });
            room(Rect { a0: cut + 1, a1: la - 1, b0, b1 });
        }
        let mut todo = [Rect { a0: 7, a1: far - 1, b0: 0, b1: lb - 1 }; 24];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let r = todo[n];
            let (da, db) = (r.a1 - r.a0 + 1, r.b1 - r.b0 + 1);
            let across = if da >= 9 && db >= 9 { da * 10 > db * (7 + self.rng.below(7) as i32) } else { da >= 9 };
            if da.max(db) < 9 || (da * db < 72 && self.rng.f() < 0.45) || n + 2 > todo.len() { room(r); continue }
            let (lo, hi) = if across { (r.a0 + 4, r.a1 - 4) } else { (r.b0 + 4, r.b1 - 4) };
            let s = lo + self.rng.below((hi - lo + 1) as usize) as i32;
            if across {
                line(Line { across, s, from: r.b0, to: r.b1 });
                todo[n] = Rect { a1: s - 1, ..r };
                todo[n + 1] = Rect { a0: s + 1, ..r };
            } else {
                line(Line { across, s, from: r.a0, to: r.a1 });
                todo[n] = Rect { b1: s - 1, ..r };
                todo[n + 1] = Rect { b0: s + 1, ..r };
            }
            n += 2;
        }

        // Neighbours with enough wall between them for an opening.
        let mut pairs = [(0usize, 0usize, true, 0i32, 0i32, 0i32); 160];
        let mut pn = 0;
        for i in 0..rn { for j in 0..rn {
            if i == j || pn == pairs.len() { continue }
            let (p, q) = (rooms[i], rooms[j]);
            let (lo, hi) = (p.b0.max(q.b0), p.b1.min(q.b1));
            if p.a1 + 2 == q.a0 && hi - lo >= 2 { pairs[pn] = (i, j, true, p.a1 + 1, lo, hi); pn += 1; continue }
            let (lo, hi) = (p.a0.max(q.a0), p.a1.min(q.a1));
            if p.b1 + 2 == q.b0 && hi - lo >= 2 { pairs[pn] = (i, j, false, p.b1 + 1, lo, hi); pn += 1 }
        } }
        for i in (1..pn).rev() { let j = self.rng.below(i + 1); pairs.swap(i, j) }
        let mut set = [0usize; MAX_ROOMS];
        for i in 0..rn { set[i] = i }
        let mut gaps = [Opening { across: true, s: 0, g: 0, n: 2, kind: Gap::Open }; 80];
        let mut gn = 0;
        for &(i, j, across, s, lo, hi) in &pairs[..pn] {
            if gn == gaps.len() { break }
            let hall = i == 1 || j == 1;
            let joined = set[i] == set[j];
            if joined && self.rng.f() > if hall { 0.75 } else { 0.42 } { continue }
            let (from, to) = (set[i], set[j]);
            for k in set[..rn].iter_mut() { if *k == from { *k = to } }
            let roll = self.rng.f();
            let kind = if hall { Gap::Steel } else if joined && roll < 0.35 { Gap::Low } else if roll < 0.62 { Gap::Door } else { Gap::Open };
            let n = if kind == Gap::Low { (hi - lo - 1).clamp(2, 4) } else { 2 };
            // Clear of the corners where there is room for that.
            let (lo, hi) = if hi - lo >= n + 1 { (lo + 1, hi - 1) } else { (lo, hi) };
            gaps[gn] = Opening { across, s, g: lo + self.rng.below((hi - lo + 2 - n).max(1) as usize) as i32, n, kind };
            gn += 1;
        }
        // Windows, beside the doors, but none into the hall. They have dice of
        // their own, so that the bases stay as they were.
        let mut dice = Rng::new(self.rng.0 ^ 0x7061_6e65);
        let mut left = 4 + (self.wave / 3).min(4);
        for &(i, j, across, s, lo, hi) in &pairs[..pn] {
            if left == 0 || gn == gaps.len() { break }
            if i == 1 || j == 1 || hi - lo < 3 || dice.f() > 0.6 { continue }
            let g = lo + 1 + dice.below((hi - lo - 2) as usize) as i32;
            if gaps[..gn].iter().any(|q| q.across == across && q.s == s && g < q.g + q.n + 2 && q.g < g + 4) { continue }
            gaps[gn] = Opening { across, s, g, n: 2, kind: Gap::Window };
            gn += 1;
            left -= 1;
        }

        let wall = |a: f32, b: f32, across: bool, half: f32, t: f32| {
            let (ha, hb) = if across { (t, half) } else { (half, t) };
            let (hx, hy) = if upright { (hb, ha) } else { (ha, hb) };
            Cover { live: true, p: at(a, b), hx, hy, h: HIGH, surf: Surf::Wall, ..C0 }
        };
        for l in &lines[..ln] {
            let mut c = l.from;
            while c <= l.to {
                let hole = |c: i32| gaps[..gn].iter().find(|g| g.across == l.across && g.s == l.s && c >= g.g && c < g.g + g.n);
                if let Some(g) = hole(c) { c = g.g + g.n; continue }
                let from = c;
                while c <= l.to && hole(c).is_none() { c += 1 }
                // Ends reach the middle of the wall they meet, or the outer wall.
                let lo = if from > l.from { from as f32 - 0.5 } else if from == 0 { -0.5 } else { from as f32 - 1.0 };
                let end = c - 1;
                let last = if l.across { lb - 1 } else { la - 1 };
                let hi = if end < l.to { end as f32 + 0.5 } else if end == last { end as f32 + 0.5 } else { end as f32 + 1.0 };
                let (m, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
                // Some inner walls are weaker than concrete, in pieces that
                // fall one by one. Never those round the hall, and not in the
                // first two bases, where walls should be something to rely on.
                let inner = self.wave > 2 && if l.across { l.s < far } else { l.to < far };
                let surf = match (l.s * 7 + l.from * 13 + l.to * 31 + w * 5).rem_euclid(10) { 0..=2 if inner => Surf::Brick, 3 | 4 if inner => Surf::Wood, _ => Surf::Wall };
                let n = if surf == Surf::Wall { 1 } else { (half / 1.1).ceil().max(1.0) as i32 };
                let h = half / n as f32;
                for k in 0..n {
                    let m = m - half + h * (2 * k + 1) as f32;
                    self.add_cover(Cover { surf, hp: WOOD_HP, ..if l.across { wall(l.s as f32, m, true, h, T) } else { wall(m, l.s as f32, false, h, T) } });
                }
            }
        }
        for g in &gaps[..gn] {
            let m = g.g as f32 + g.n as f32 * 0.5 - 0.5;
            let half = g.n as f32 * 0.5;
            let (a, b) = if g.across { (g.s as f32, m) } else { (m, g.s as f32) };
            match g.kind {
                Gap::Open => {}
                Gap::Low => { self.add_cover(Cover { h: LOW, surf: Surf::Block, ..wall(a, b, g.across, half, 0.18) }); }
                Gap::Window => { self.add_cover(Cover { h: LOW, surf: Surf::Window, hp: 1, ..wall(a, b, g.across, half, 0.18) }); }
                Gap::Door => { self.add_cover(Cover { surf: Surf::Door, hp: 100, ..wall(a, b, g.across, half, 0.1) }); }
                Gap::Steel => { self.add_cover(Cover { surf: Surf::Steel, locked: true, hp: 80 + 6 * w.min(12), ..wall(a, b, g.across, half, 0.14) }); }
            }
        }

        // What each room is for.
        self.plan = Plan { way, n: rn, ..PLAN0 };
        let first = self.rng.below(6);
        for i in 0..rn {
            let r = rooms[i];
            let (p, q) = (at(r.a0 as f32, r.b0 as f32), at(r.a1 as f32, r.b1 as f32));
            let long = (r.a1 - r.a0).max(r.b1 - r.b0) + 1;
            let thin = (r.a1 - r.a0).min(r.b1 - r.b0) + 1;
            let kind = match i {
                0 => YARD,
                1 => HALL,
                2 => INFIRMARY,
                3 => CHAPEL,
                4 => DEPOT,
                _ if thin <= 4 && long >= 8 => CORRIDOR,
                _ => [OFFICE, BARRACKS, DEPOT, OFFICE, LABORATORY, CANTEEN][(i + first) % 6],
            };
            self.plan.rooms[i] = Room { x0: p.x.min(q.x) as i32, x1: p.x.max(q.x) as i32, y0: p.y.min(q.y) as i32, y1: p.y.max(q.y) as i32, kind };
            // Floors run on under the walls round a room.
            let r = self.plan.rooms[i];
            for y in r.y0 - 1..=r.y1 + 1 { for x in r.x0 - 1..=r.x1 + 1 { let c = Self::cell(v2(x as f32, y as f32)); if self.place[c] == 0 || (x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1) { self.place[c] = kind } } }
        }
        self.portal = Portal { live: true, p: self.plan.rooms[1].mid(), ..PORTAL0 };
        let y = self.plan.rooms[0];
        self.pl.p = at(1.0, cb + self.rng.range(-3.0, 3.0));
        self.pl.v = V2::ZERO;
        self.pl.face = way;
        self.map_walls();
        self.map_steps();
        let mut keep = [V2::ZERO; 80];
        for (k, g) in gaps[..gn].iter().enumerate() { let m = g.g as f32 + g.n as f32 * 0.5 - 0.5; keep[k] = if g.across { at(g.s as f32, m) } else { at(m, g.s as f32) } }
        // Something to get behind in the yard, before anything else.
        for k in 0..3 { let b = (k as f32 + 0.5) * lb as f32 / 3.0 - 0.5; let hx = if upright { v2(1.2, 0.18) } else { v2(0.18, 1.2) }; self.put(&y, &keep[..gn], at(3.6, b), hx.x, hx.y, Surf::Block); }
        for i in 0..rn { let r = self.plan.rooms[i]; self.furnish(&r, &keep[..gn]) }
        self.place_barrels(wave);
        self.hide_card();
    }

    /// Where the player gets to without opening the hall.
    pub fn without_card(&self) -> [bool; CELLS] {
        let mut q = [0u16; CELLS];
        let mut on = [false; CELLS];
        let shut = |c: usize| { let p = Self::centre(c); self.cover.iter().any(|d| d.live && d.locked && (p.x - d.p.x).abs() < d.hx + 0.5 && (p.y - d.p.y).abs() < d.hy + 0.5) };
        let (mut a, mut b) = (0, 1);
        q[0] = Self::cell(self.pl.p) as u16;
        on[q[0] as usize] = true;
        while a < b {
            let c = q[a] as usize;
            a += 1;
            for j in [c.wrapping_sub(1), c + 1, c.wrapping_sub(GW), c + GW] {
                if j >= CELLS || on[j] || self.wall[j] || shut(j) { continue }
                on[j] = true;
                q[b] = j as u16;
                b += 1;
            }
        }
        on
    }

    /// The card to the hall lies in a room that can be reached without it, not
    /// next to where the player starts. Without such a room nothing is locked.
    fn hide_card(&mut self) {
        let on = self.without_card();
        let hall = self.plan.rooms[1].mid();
        let mut n = 0;
        // A walk away if there is such a room, else as far as they get.
        for far in [14.0f32, 9.0] { if n > 0 { break } for i in 2..self.plan.n {
            let r = self.plan.rooms[i];
            // Short of the hall, so that no way there leads through it.
            if r.area() < 12 || (hall - r.mid()).dot(self.plan.way) < 7.5 || (r.mid() - self.pl.p).len() < far { continue }
            let p = self.cell_in(&r);
            if !on[Self::cell(p)] { continue }
            n += 1;
            if self.rng.below(n) == 0 { self.card_p = p }
        } }
        self.locked = n > 0;
        if n == 0 { for c in self.cover.iter_mut() { c.locked = false } }
    }

    /// Adds a piece of furniture unless it would stand in a doorway, touch
    /// something or shut anybody in.
    pub fn put(&mut self, r: &Room, keep: &[V2], p: V2, hx: f32, hy: f32, surf: Surf) -> bool {
        // Inside the room, whose floor ends at the face of its walls.
        let (x0, x1, y0, y1) = (r.x0 as f32 - 0.8 + hx, r.x1 as f32 + 0.8 - hx, r.y0 as f32 - 0.8 + hy, r.y1 as f32 + 0.8 - hy);
        if x0 > x1 || y0 > y1 { return false }
        let p = v2(p.x.clamp(x0, x1), p.y.clamp(y0, y1));
        let p = v2(p.x.clamp(-self.hw + hx, self.hw - hx), p.y.clamp(-self.hh + hy, self.hh - hy));
        let near = |q: V2, d: f32| (q.x - p.x).abs() < hx + d && (q.y - p.y).abs() < hy + d;
        if keep.iter().any(|&q| near(q, 1.7)) || near(self.pl.p, 1.2) || (self.portal.live && near(self.portal.p, 2.0)) { return false }
        // Flush against the wall or far enough from it to walk past: a gap in
        // between only traps people.
        let tight = |gap: f32| gap > 0.06 && gap < WALK;
        if tight(p.x - hx - (r.x0 as f32 - 0.8).max(-self.hw)) || tight((r.x1 as f32 + 0.8).min(self.hw) - p.x - hx) || tight(p.y - hy - (r.y0 as f32 - 0.8).max(-self.hh)) || tight((r.y1 as f32 + 0.8).min(self.hh) - p.y - hy) { return false }
        if self.cover.iter().any(|c| c.live && !c.wall() && (c.p.x - p.x).abs() < c.hx + hx + WALK && (c.p.y - p.y).abs() < c.hy + hy + WALK) { return false }
        let (h, hp, round) = match surf {
            Surf::Crate => (LOW, CRATE_HP, false),
            Surf::Desk => (LOW, 8, false),
            Surf::Bed => (0.5, 0, false),
            Surf::Shelf => (HIGH, 0, false),
            Surf::Tall => (1.7, 0, true),
            Surf::Bumper => (LOW, 0, true),
            _ => (LOW, 0, false),
        };
        let before = self.shut_in();
        let Some(k) = self.cover.iter().position(|c| !c.live) else { return false };
        self.cover[k] = Cover { live: true, p, hx, hy, round, h, surf, hp, ..C0 };
        if self.shut_in() > before { self.cover[k].live = false; self.shut_in(); return false }
        true
    }
    /// Open cells that cannot be walked to from the player.
    pub fn shut_in(&mut self) -> usize {
        self.map_walls();
        self.map_steps();
        self.cells().filter(|&i| !self.wall[i] && self.grid[i] == FAR).count()
    }

    pub fn furnish(&mut self, r: &Room, keep: &[V2]) {
        let (w, h) = (r.x1 - r.x0 + 1, r.y1 - r.y0 + 1);
        let at = |x: f32, y: f32| v2(r.x0 as f32 + x, r.y0 as f32 + y);
        let wide = w >= h;
        let turn = |a: f32, b: f32| if wide { (a, b) } else { (b, a) };
        match r.kind {
            OFFICE | CANTEEN => {
                let (sx, sy) = if r.kind == OFFICE { (3, 3) } else { (4, 3) };
                for y in 0..=(h - 2) / sy { for x in 0..=(w - 2) / sx {
                    if self.rng.f() < 0.2 { continue }
                    let (hx, hy) = if r.kind == CANTEEN { (1.15, 0.45) } else if self.rng.f() < 0.6 { (0.8, 0.42) } else { (0.42, 0.8) };
                    self.put(r, keep, at((x * sx) as f32 + 1.0, (y * sy) as f32 + 1.0), hx, hy, Surf::Desk);
                } }
                if self.rng.f() < 0.7 { let (hx, hy) = turn(1.1, 0.24); self.put(r, keep, if wide { at((w / 2) as f32, -1.0) } else { at(-1.0, (h / 2) as f32) }, hx, hy, Surf::Shelf); }
            }
            BARRACKS | INFIRMARY => {
                let long = if wide { w } else { h };
                let (hx, hy) = turn(0.45, 0.95);
                for k in 0..(long + 1) / 2 {
                    for end in 0..if w.min(h) >= 6 { 2 } else { 1 } {
                        let a = k as f32 * 2.0 + 0.2;
                        let b = if end == 0 { -1.0 } else { 99.0 };
                        let p = if wide { at(a, b) } else { at(b, a) };
                        if self.put(r, keep, p, hx, hy, Surf::Bed) && r.kind == INFIRMARY && self.plan.bed_n < 6 {
                            let q = self.open_near(p.lerp(r.mid(), 0.35));
                            self.plan.beds[self.plan.bed_n] = q;
                            self.plan.bed_n += 1;
                        }
                    }
                }
                if r.kind == INFIRMARY {
                    if self.plan.bed_n == 0 { self.plan.beds[0] = self.open_near(r.mid()); self.plan.bed_n = 1 }
                    for _ in 0..2 { let p = self.cell_in(r); self.drop_kit(p) }
                }
            }
            DEPOT => {
                let (hx, hy) = turn(1.3, 0.26);
                for k in 0..(w.max(h) / 4).max(1) {
                    let a = k as f32 * 4.0 + 1.6;
                    self.put(r, keep, if wide { at(a, (h / 2) as f32) } else { at((w / 2) as f32, a) }, hx, hy, Surf::Shelf);
                }
                for _ in 0..(r.area() / 9).clamp(2, 7) {
                    let p = self.cell_in(r) + v2(self.rng.range(-0.4, 0.4), self.rng.range(-0.4, 0.4));
                    let k = self.rng.range(0.4, 0.55);
                    self.put(r, keep, p, k, k, Surf::Crate);
                }
            }
            LABORATORY => for k in 0..(r.area() / 10).clamp(2, 6) {
                let p = self.cell_in(r);
                if k % 3 == 2 { self.put(r, keep, p, 0.5, 0.5, Surf::Bumper); } else { self.put(r, keep, p, 0.55, 0.55, Surf::Tall); }
            },
            CHAPEL => {
                let (hx, hy) = turn(0.18, (w.min(h) as f32 * 0.5 - 1.0).clamp(0.6, 1.6));
                for k in 0..w.max(h) / 2 { let a = k as f32 * 2.0 + 1.0; self.put(r, keep, if wide { at(a, h as f32 * 0.5 - 0.5) } else { at(w as f32 * 0.5 - 0.5, a) }, hx, hy, Surf::Block); }
            }
            HALL => {
                // Sandbags round the portal, facing out.
                let c = r.mid();
                for k in 0..4 {
                    let d = from_angle(k as f32 * 1.5708);
                    let o = d.perp() * if self.rng.below(2) == 0 { 0.7 } else { -0.7 };
                    let (hx, hy) = if d.x.abs() > 0.5 { (0.2, 1.05) } else { (1.05, 0.2) };
                    self.put(r, keep, c + d * 3.1 + o, hx, hy, Surf::Block);
                }
                for (x, y) in [(0.0, 0.0), (99.0, 0.0), (0.0, 99.0), (99.0, 99.0)] { if self.rng.f() < 0.7 { self.put(r, keep, at(x - 1.0, y - 1.0), 0.5, 0.5, Surf::Crate); } }
            }
            _ => {}
        }
        // A half wall somewhere in anything large enough.
        for _ in 0..(r.area() / 34).min(3) {
            let p = self.cell_in(r);
            let (hx, hy) = if self.rng.below(2) == 0 { (self.rng.range(0.7, 1.4), 0.18) } else { (0.18, self.rng.range(0.7, 1.4)) };
            self.put(r, keep, p, hx, hy, Surf::Block);
        }
        if r.kind != YARD && r.kind != HALL && r.kind != INFIRMARY && self.rng.f() < 0.14 { let p = self.cell_in(r); self.drop_kit(p) }
    }
    /// An open cell of a room, or its middle when it is packed.
    pub fn cell_in(&mut self, r: &Room) -> V2 {
        for _ in 0..30 {
            let p = v2((r.x0 + self.rng.below((r.x1 - r.x0 + 1) as usize) as i32) as f32, (r.y0 + self.rng.below((r.y1 - r.y0 + 1) as usize) as i32) as f32);
            if !self.wall[Self::cell(p)] { return p }
        }
        self.open_near(r.mid())
    }

    /// People are at work all over the base before the player arrives.
    pub fn staff_rooms(&mut self, wave: u32) {
        let n = self.plan.n;
        let mut rooms = [0usize; MAX_ROOMS];
        let mut k = 0;
        for i in 1..n { if i != 1 && (self.plan.rooms[i].mid() - self.pl.p).len() > 7.0 { rooms[k] = i; k += 1 } }
        let mut most = 2.5 + self.budget * 0.6;
        self.budget *= 0.5;
        // Somebody always watches the key card, and the computer.
        let desk = if self.term.live && wave > 1 { 1 + (wave / 6).min(1) } else { 0 };
        for (q, need) in [(self.card_p, if self.locked { 2 + (wave / 4).min(2) } else { 0 }), (self.term.at, desk)] {
            let (mut left, mut tries) = (need, 0);
            while left > 0 && tries < 20 {
                tries += 1;
                let (kind, elite, cost) = self.recruit(1.5 + wave as f32 * 0.2);
                let p = self.walk_spot(q, 3.0);
                if self.seen[Self::cell(p)] || self.en.iter().any(|e| e.live && (e.p - p).len() < 1.2) || !self.spawn(kind, elite, Some(p)) { continue }
                let id = self.next_id.wrapping_sub(1);
                if let Some(e) = self.en.iter_mut().find(|e| e.live && e.id == id) { e.post = Some(q) }
                left -= 1;
                most -= cost * 0.6;
            }
        }
        let mut turn = self.rng.below(k.max(1));
        let mut tries = 0;
        while most > 0.5 && k > 0 && tries < 60 {
            tries += 1;
            let (kind, elite, cost) = self.recruit(most.min(5.0));
            let r = self.plan.rooms[rooms[turn % k]];
            turn += 1;
            let p = self.cell_in(&r);
            if (p - self.pl.p).len() < 9.0 || self.seen[Self::cell(p)] { continue }
            if self.spawn(kind, elite, Some(p)) { most -= cost }
        }
        for (i, r) in self.plan.rooms.into_iter().enumerate().take(n) {
            if r.kind == INFIRMARY { for _ in 0..if wave >= 6 { 2 } else { 1 } { let p = self.cell_in(&r); self.spawn(MEDIC, false, Some(p)); } }
            if r.kind == CHAPEL && i == 3 && wave >= 2 { let p = self.cell_in(&r); self.spawn(PRIEST, false, Some(p)); }
        }
        self.staff_named(wave);
        // Nobody materialises: they were here all along.
        for e in self.en.iter_mut().filter(|e| e.live) { e.spawn = 0.0 }
    }
}
