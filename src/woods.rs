// The way up to the gate: deep woods with patrols, more woods with a guard post and its telephone line, two
// fences, and a strip of open ground under two bunkers. Whoever gets past all
// that unheard finds half of the hall's squads asleep.
use crate::hunt::*;
use crate::level::*;
use crate::math::*;
use crate::sim::*;
use crate::site::*;
use crate::stand::*;
use crate::watch::{Phone, SAY_CALL, WT_ALERT};

/// The beat of whoever mans a bunker, and never leaves it.
pub const BUNKER: u8 = 251;
pub const BUNKERS: [V2; 2] = [v2(-11.0, 46.0), v2(11.0, 46.0)];
/// The boxes here: the post's line, and the one of the bunkers.
pub const WOOD_BOXES: [V2; 2] = [v2(-20.0, 71.0), v2(21.0, 54.5)];
pub const HUT: Room = Room { x0: 7, x1: 11, y0: 74, y1: 78, kind: BARRACKS };
/// The hole in the outer wall, where runners go and quiet people come in.
pub const WAY_IN: V2 = v2(0.0, 29.5);
/// From here on north they are inside.
const INSIDE: f32 = 30.5;
const FENCES: [f32; 2] = [82.0, 58.0];
/// Rocky hills in the deep woods: where, and how wide the largest rock is.
const HILLS: [(f32, f32, f32); 9] = [(-11.0, 111.0, 2.3), (9.0, 116.0, 2.6), (-7.0, 124.0, 2.1), (14.0, 129.0, 2.5), (-17.5, 133.0, 2.7), (20.0, 107.0, 2.0), (-20.0, 119.0, 1.9), (7.0, 138.0, 2.0), (-8.0, 97.0, 1.9)];
/// The light the moon gives at the gate, out of 255, and under the trees.
pub const NIGHT: (u8, u8) = (17, 9);
/// The floodlights go on when the base knows, as far south as this.
pub const FLOOD: (u8, f32) = (62, 62.0);
/// How far a searchlight and a lantern reach, and half their width in radians.
const SEARCH: (f32, f32) = (27.0, 0.13);
const LANTERN: (f32, f32) = (9.0, 0.4);
/// From this perception on somebody can tell which way the guards look.
pub const KEEN: f32 = 0.6;
/// Seconds of telephoning, and how many rounds of a hundred find the slit.
const RING: f32 = 4.0;
const SLIT: f32 = 0.15;

impl World {
    pub fn boxes(&self) -> &'static [V2] { if self.stand.on { &WOOD_BOXES } else { &BOX_AT } }

    pub fn build_woods(&mut self) {
        let (door, pane) = (Some(Surf::Door), Some(Surf::Window));
        self.wall_line(true, 73, 6, 12, &[(9, pane)], Surf::Brick);
        self.wall_line(true, 79, 6, 12, &[(9, pane)], Surf::Brick);
        self.wall_line(false, 6, 73, 79, &[(76, door)], Surf::Brick);
        self.wall_line(false, 12, 73, 79, &[], Surf::Brick);
        for y in FENCES { self.fence(true, y, -25.5, 25.5, &[(-2.5, 2.5)]) }
        for b in BUNKERS {
            // Concrete all round, a slit to the south, a way in at the back.
            // The slit goes on round the corner to the road.
            let road = -b.x.signum();
            for (x, y, hx, hy) in [(-2.2 * road, 0.0, 0.25, 2.2), (2.2 * road, -1.6, 0.25, 0.65), (-1.65 * road, 2.0, 0.4, 0.25), (2.2 * road, 2.0, 0.25, 0.25), (-1.25, -2.0, 0.8, 0.25)] {
                self.add_cover(Cover { live: true, p: b + v2(x, y), hx, hy, h: HIGH, surf: Surf::Wall, ..C0 });
            }
            self.add_cover(Cover { live: true, p: b + v2(0.2 * road, 2.0), hx: 1.45, hy: 0.25, h: LOW, surf: Surf::Block, ..C0 });
            self.add_cover(Cover { live: true, p: b + v2(2.2 * road, 0.4), hx: 0.25, hy: 1.35, h: LOW, surf: Surf::Block, ..C0 });
        }
        for (x, y, hx, hy) in [(-3.8, 80.6, 1.2, 0.2), (3.8, 80.6, 1.2, 0.2), (-4.0, 56.6, 1.2, 0.2), (4.0, 56.6, 1.2, 0.2), (-15.0, 53.6, 1.2, 0.2), (4.6, 51.8, 1.4, 0.2), (16.0, 62.0, 1.2, 0.2)] { self.rock(x, y, hx, hy, Surf::Block) }
        self.rock(-6.5, 88.0, 2.4, 1.1, Surf::Truck);
        for (x, y, r) in HILLS {
            self.add_cover(Cover { live: true, p: v2(x, y), hx: r, hy: r, h: 2.2, round: true, surf: Surf::Rock, ..C0 });
            for k in 0..4 {
                let a = x + k as f32 * 1.7;
                let s = r * (0.35 + 0.1 * (a * 3.0).sin().abs());
                self.rock(x + a.cos() * (r + s * 0.6), y + a.sin() * (r + s * 0.6), s, s, Surf::Rock);
            }
        }
        for (x, y) in [(5.0, 72.0), (5.0, 73.2), (13.4, 77.6), (-9.0, 63.0)] { self.rock(x, y, 0.5, 0.5, Surf::Crate) }
    }
    /// Trees have no business here: before the slits, by the boxes and the hut,
    /// along the fences, on the road.
    pub fn keep_clear(&self, p: V2, stone: bool) -> bool {
        FENCES.iter().any(|y| (p.y - y).abs() < 1.6) || WOOD_BOXES.iter().any(|b| (*b - p).len() < 2.4)
            || BUNKERS.iter().any(|b| (p.x - b.x).abs() < 4.2 && (p.y - b.y).abs() < 4.0) || !stone && p.y > 48.0 && p.y < 57.0
            || p.x > 4.5 && p.x < 14.5 && p.y > 71.0 && p.y < 81.0
    }
    pub fn wire_woods(&mut self) {
        let on = [true; CELLS];
        if let Some((_, at, p, d)) = self.wall_spot(&HUT, &on) { self.watch.phones[0] = Phone { live: true, p, d, at } }
        let b = BUNKERS[0];
        self.watch.phones[1] = Phone { live: true, p: b + v2(-1.93, -0.4), d: v2(1.0, 0.0), at: b + v2(-1.1, -0.4) };
        for (k, stops) in [(2, [v2(-13.0, 86.0), v2(-13.0, 78.0), v2(-15.0, 65.0), v2(0.0, 66.0)]), (3, [v2(19.0, 86.0), v2(19.0, 68.0), v2(4.0, 62.0), v2(19.0, 60.5)]), (4, [v2(-21.0, 62.0), v2(-20.0, 47.0), v2(-3.0, 42.0), v2(-19.0, 54.0)])] {
            self.watch.beats[k] = stops.map(|q| self.open_near(q));
        }
        // Three pairs in the deep woods.
        for (k, stops) in [(5, [v2(-14.0, 128.0), v2(-15.0, 115.0), v2(-4.0, 105.0), v2(-21.0, 103.0)]), (6, [v2(13.0, 122.0), v2(20.0, 113.0), v2(6.0, 103.0), v2(20.0, 128.0)]), (7, [v2(1.0, 126.0), v2(-1.0, 113.0), v2(1.0, 100.0), v2(-3.0, 119.0)])] {
            self.watch.beats[k] = stops.map(|q| self.open_near(q));
        }
        for p in [v2(-3.0, 130.0), v2(5.0, 122.0), v2(-12.0, 120.0), v2(15.0, 109.0), v2(-18.0, 108.0), v2(3.4, 104.0), v2(-13.0, 90.0), v2(12.0, 92.0)] { let p = self.open_near(p); self.lay_mine(p) }
        self.watch.beat_n = 8;
    }
    pub fn staff_woods(&mut self) {
        for (x, y, b) in [(-3.4, 79.4, 255), (3.4, 79.4, 255), (9.0, 76.0, 255), (-17.5, 73.0, 255), (0.0, 68.0, 2), (-1.0, 67.0, 2), (18.0, 80.0, 3), (-20.0, 58.0, 4), (3.2, 55.0, 255), (-14.0, 116.0, 5), (-13.0, 115.0, 5), (19.0, 114.0, 6), (20.0, 115.0, 6), (0.0, 112.0, 7), (-1.0, 111.0, 7)] { self.man(if b == 2 && x == 0.0 { SPLITTER } else { DRIFTER }, x, y, b, false); }
        for b in BUNKERS {
            let i = self.man(DRIFTER, b.x, b.y + 1.0, 255, false);
            let Some(e) = self.en.get_mut(i) else { continue };
            (e.p, e.beat, e.arm, e.face) = (b + v2(0.0, 1.0), BUNKER, 1, 1.5708);
            e.post = Some(e.p);
            (e.hp, e.max_hp) = (e.hp * 2.2, e.max_hp * 2.2);
        }
    }
    /// Lamps at the gaps, at the hut and before the bunkers. The rest is dark.
    pub const WOOD_LAMPS: [(f32, f32); 6] = [(3.4, 83.0), (-3.4, 59.0), (4.6, 76.0), (-18.4, 71.0), (11.0, 50.6), (-11.0, 50.6)];

    // ---- lights in the dark -----------------------------------------------

    /// Every other one of a patrol carries a lantern, and each bunker has a
    /// searchlight: from where, which way, how far and how wide.
    pub fn beam_of(&self, e: &Enemy) -> Option<(V2, f32, f32, f32)> {
        if !self.site.on || !e.live || !e.foe || e.state == T_GIVE || self.stand.peace { return None }
        if e.beat == BUNKER {
            let k = (e.p.x > 0.0) as usize;
            return if self.stand.glass[k] { None } else { Some((Self::glass_at(k), e.face, SEARCH.0, SEARCH.1)) };
        }
        if (e.beat as usize) < crate::watch::BEATS && e.id % 2 == 0 && !e.wound { Some((e.p, e.face, LANTERN.0, LANTERN.1)) } else { None }
    }
    /// The lamp hangs on the pillar beside the slit.
    pub fn glass_at(k: usize) -> V2 { let b = BUNKERS[k]; b + v2(1.65 * b.x.signum(), 2.35) }
    /// What those lights add on the ground, as long as nothing is in the way.
    pub fn shine(&mut self) {
        for i in 0..MAX_ENEMIES {
            let Some((p, face, far, wide)) = self.beam_of(&self.en[i]) else { continue };
            if (p - self.pl.p).len() > 60.0 { continue }
            const RAYS: usize = 7;
            let ray: [f32; RAYS] = std::array::from_fn(|k| self.reach(p, from_angle(face + wide * (k as f32 / 3.0 - 1.0)), far, CHEST));
            let c = Self::cell(p);
            let (cx, cy, n) = ((c % GW) as i32, (c / GW) as i32, far as i32 + 1);
            for y in (cy - n).max(0)..=(cy + n).min(GH as i32 - 1) { for x in (cx - n).max(0)..=(cx + n).min(GW as i32 - 1) {
                let j = y as usize * GW + x as usize;
                let d = Self::centre(j) - p;
                let l = d.len();
                if l > far + 0.5 { continue }
                // A cell counts as lit when the beam touches it.
                let off = wrap_angle(d.angle() - face);
                if off.abs() > wide + 0.45 / l.max(0.6) { continue }
                let k = ((off / wide + 1.0) * 3.0).round().clamp(0.0, RAYS as f32 - 1.0) as usize;
                if l > ray[k] + 0.6 { continue }
                self.lum[j] = self.lum[j].saturating_add((225.0 * (1.0 - 0.55 * l / far)) as u8);
            } }
        }
    }
    /// A searchlight can be shot out. That is heard.
    pub fn hit_glass(&mut self, p: V2) {
        if !self.stand.on { return }
        for k in 0..2 {
            let q = Self::glass_at(k);
            if self.stand.glass[k] || (q - p).len() > 0.6 { continue }
            self.stand.glass[k] = true;
            self.emit(EV_SHATTER, q, 1.4, V2::ZERO, 0.0, 0.0);
            self.noise(q, 9.0);
            self.note(18, 0);
        }
    }
    /// Up against a tree, or under its crown.
    pub fn leafy(&self, p: V2) -> bool {
        self.place[Self::cell(p)] == WOODS && self.each(p.y - 1.5, p.y + 1.5, |_, c| c.live && c.surf == Surf::Tree && (c.p - p).len2() < 1.7).is_some()
    }
    /// How near a guard has to be to be made out where it is dark.
    pub fn night_eyes(&self) -> f32 { 3.4 + 6.0 * (self.me().sense - 0.4) }

    /// The base has been told. The bunkers wake up for good and a party sets out.
    pub fn word_gate(&mut self, at: V2) {
        if self.stand.act != ATTACK || self.stand.peace { return }
        (self.site.knows, self.site.knows_t, self.site.runner) = (true, 0.0, 0);
        self.emit(EV_DOOR, at, 1.0, V2::ZERO, WT_ALERT, 0.0);
        if self.pl.p.y < INSIDE { return }
        self.note(3, 0);
        for (k, x) in [(DRIFTER, -1.5), (SPLITTER, 0.0), (DRIFTER, 1.5), (GUARD, 3.0)] {
            let i = self.arrive(k, x, WAY_IN.y - 2.0, PARTY);
            let Some(e) = self.en.get_mut(i) else { continue };
            (e.far, e.info, e.last, e.state, e.goal, e.n, e.t) = (1.45, FIGHT + 0.1, at, T_SEEK, e.p, 0, 0.0);
        }
        for e in self.en.iter_mut().filter(|e| e.live && e.foe && e.beat == BUNKER) { (e.info, e.last) = (e.info.min(FIGHT + 0.1), at) }
    }
    /// The first step inside the wall.
    pub fn step_woods(&mut self) {
        if self.stand.entered || self.pl.p.y > INSIDE { return }
        self.stand.entered = true;
        if !self.site.knows && !self.stand.again { self.stand.squads = self.stand.squads.div_ceil(2); self.note(16, 0) }
    }

    /// Somebody behind a slit: hardly anything gets in to them.
    pub fn in_slit(&mut self, e: &Enemy, from: V2) -> bool {
        e.beat == BUNKER && from.y > e.p.y - 1.6 && self.rng.f() > SLIT
    }
    /// Sweeps the ground in the south. Long bursts, longer and quicker once the
    /// base knows, and then also at places where they only think somebody is.
    pub fn think_bunker(&mut self, i: usize, dt: f32) -> V2 {
        self.step_heavy(i, dt);
        let e = self.en[i];
        let knows = self.site.knows;
        let home = e.post.unwrap_or(e.p);
        // South, and a good part of the road between the two.
        let south = 1.5708 + 0.55 * home.x.signum();
        let now = e.info < 0.4;
        let to = if now { let q = self.prey(&e); if e.prey { q } else { q + self.pl.v * ((q - e.p).len() / ENEMY_SHOT) } } else { e.last };
        let busy = now || knows && e.info < 14.0 || e.info < 1.2;
        let want = if busy { (to - e.p).angle() } else { south + 0.85 * (self.t * if knows { 0.9 } else { 0.4 } + e.p.x).sin() };
        let off = wrap_angle(want - south);
        let face = south + off.clamp(-1.4, 1.4);
        {
            let o = &mut self.en[i];
            (o.fear, o.wound, o.role, o.task) = (0.0, false, 0, 0);
            o.face = e.face + wrap_angle(face - e.face).clamp(-3.4 * dt, 3.4 * dt);
            o.far = if knows { 2.2 } else { 1.7 };
        }
        // They have a telephone in there.
        if now && !knows && self.line(1) {
            if self.stand.ring == 0.0 { self.say(e.p, SAY_CALL); self.emit(EV_RADIO, e.p, 1.2, V2::ZERO, 0.0, 0.0) }
            self.stand.ring += dt;
            if self.stand.ring > RING { let at = e.last; self.word(at) }
        }
        let back = (home - e.p) * 4.0;
        if !busy || off.abs() > 1.45 { self.en[i].state = T_PICK; return back }
        match e.state {
            T_AIM => {
                self.en[i].aim = from_angle(self.en[i].face);
                if e.t <= 0.0 && wrap_angle(face - e.face).abs() < 0.1 { (self.en[i].state, self.en[i].n, self.en[i].t) = (T_FIRE, if knows { 12 } else { 7 }, 0.0) }
            }
            T_FIRE if self.en.iter().any(|o| { let d = o.p - e.p; let d = d.rot(-e.face); o.live && o.foe && o.id != e.id && d.x > 0.0 && d.x < (to - e.p).len() + 3.0 && d.y.abs() < 0.8 + d.x * 0.06 }) => {}
            T_FIRE => if e.t <= 0.0 {
                let wide = if !now { 0.12 } else if knows { 0.06 } else { 0.1 };
                let shot = from_angle(self.en[i].face + self.rng.range(-wide, wide));
                // The muzzle sticks out of the slit.
                self.orb(e.p + shot * 2.6, shot * ENEMY_SHOT, e.id, CHEST, e.arm, e.side);
                self.emit(EV_SPIT, e.p + shot * 2.6, CHEST, shot, 0.0, 0.0);
                let o = &mut self.en[i];
                (o.n, o.t) = (e.n.saturating_sub(1), 0.085);
                if o.n == 0 { (o.state, o.t) = (T_PICK, if knows { 1.2 } else { 2.0 }) }
            },
            _ => if e.t <= 0.0 { (self.en[i].state, self.en[i].t) = (T_AIM, if knows { 0.3 } else { 0.55 }) }
        }
        back
    }
}
