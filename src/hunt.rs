// What enemies know, and how word gets around. Nobody is told where the player
// is: they patrol, see, hear, shout to those near them, and some carry radios.
// The portal lives here too, because guarding it is a matter of orders.
use crate::knobs::*;
use crate::math::*;
use crate::sim::*;
use crate::squad::*;

/// Up to this many seconds after last seeing the player an enemy fights; past
/// it, it only has a place to go and look.
pub const FIGHT: f32 = 6.0;
/// After this it gives up and goes back to patrol.
pub const FORGET: f32 = 26.0;
const VOICE: f32 = 7.0;
/// How far an explosion carries.
pub const BLAST_NOISE: f32 = 13.0;
/// Sending a radio message takes this long. A dead man finishes nothing.
pub const RADIO_TIME: f32 = 1.8;
/// A captured portal needs this long to turn round, and everyone hears it.
pub const TURN_TIME: f32 = 6.0;

pub const HEARD_VOICE: u8 = 1;
pub const HEARD_RADIO: u8 = 2;
pub const HEARD_NOISE: u8 = 3;

pub const P_BUILD: u8 = 0;
pub const P_OPEN: u8 = 1;
pub const P_READY: u8 = 2;
#[derive(Clone, Copy)]
pub struct Portal {
    pub live: bool, pub p: V2, pub state: u8, pub k: f32, pub hp: f32, pub max: f32, pub surge: i32, pub t: f32, pub flash: f32, pub opened: bool,
    /// Crates of gear that came through, and seconds to the next.
    pub gear: u32, pub gear_t: f32,
}
pub const PORTAL0: Portal = Portal { live: false, p: V2::ZERO, state: 0, k: 0.0, hp: 1.0, max: 1.0, surge: 0, t: 0.0, flash: 0.0, opened: false, gear: 0, gear_t: 0.0 };

/// Those with a post of their own, who do not go on patrol.
pub fn stays(kind: u8) -> bool { matches!(kind, ENGINEER | GUARD | MEDIC | PRIEST | TURRET) }

impl World {
    /// How much they know, for the HUD: 0 nothing, 1 searching, 2 fighting.
    pub fn alarm(&self) -> (u8, usize) {
        let on = |e: &&Enemy| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE && human(e.kind) && !matches!(e.kind, ENGINEER | MEDIC | PRIEST) || e.live && e.kind == BOSS;
        let fight = self.en.iter().filter(on).filter(|e| e.info < FIGHT).count();
        if fight > 0 { return (2, fight) }
        let hunt = self.en.iter().filter(on).filter(|e| e.info < FORGET && (!stays(e.kind) || e.role == R_HUNT)).count();
        if hunt > 0 { (1, hunt) } else { (0, 0) }
    }

    /// A sound that gives a place away, roughly.
    pub fn noise(&mut self, p: V2, r: f32) {
        // Out in the open, at night, a gun is heard down the whole valley.
        let r = if self.site.on && r >= 7.0 { r * 2.2 } else { r };
        let r = r * 0.7f32.powi(self.load.n[crate::perks::SOFT] as i32);
        self.made_noise(p, r);
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || !human(e.kind) || e.info < FIGHT + 0.5 || e.ear_t > 0.0 || !self.carries(p, e.p, r * k(EARS)) { continue }
            let miss = self.rng.dir() * self.rng.range(0.0, 1.8);
            let e = &mut self.en[i];
            e.ear_t = 0.35;
            e.ear_p = p + miss;
            e.ear_by = HEARD_NOISE;
        }
    }
    /// Being shot is a strong hint.
    pub fn alerted(&mut self, i: usize) {
        let e = self.en[i];
        if e.info < FIGHT { return }
        let miss = self.rng.dir() * self.rng.range(0.0, 1.0);
        self.en[i].info = FIGHT - 2.0;
        self.en[i].last = if self.site.on { self.shooter(e.p) } else { self.pl.p } + miss;
        if e.state != T_HURT { self.en[i].state = T_PICK; self.en[i].goal = e.p }
        self.tell(i);
    }

    /// Shouts to whoever is near, and starts a radio call if there is a radio.
    fn tell(&mut self, i: usize) {
        let e = self.en[i];
        if !human(e.kind) { return }
        if e.told <= 0.0 {
            self.en[i].told = 6.0;
            self.emit(EV_SHOUT, e.p, 1.2, V2::ZERO, e.kind as f32, VOICE);
            self.say(e.p, 3);
            for j in 0..MAX_ENEMIES {
                let o = self.en[j];
                if j == i || !o.live || o.side != e.side || !human(o.kind) || o.info < FIGHT || (o.p - e.p).len() > VOICE { continue }
                let miss = self.rng.dir() * self.rng.range(0.0, 1.0);
                let late = self.rng.range(0.4, 0.8);
                let o = &mut self.en[j];
                o.ear_t = late;
                o.ear_p = e.last + miss;
                o.ear_by = HEARD_VOICE;
            }
        }
        if e.radio && e.told_r <= 0.0 {
            self.en[i].told_r = 9.0;
            self.en[i].msg_t = RADIO_TIME * (1.0 + self.load.c(crate::perks::JAMMER));
            self.emit(EV_RADIO, e.p, 1.2, V2::ZERO, 0.0, 0.0);
        }
    }

    pub fn sense(&mut self, i: usize, dt: f32) {
        if self.sense_side(i, dt) { return }
        if !self.site.on { self.sense_mate(i) }
        let e = self.en[i];
        if e.kind == DUMMY || e.kind == BOSS { return }
        // In the open boss arena there is nothing to hide behind, and the
        // little ones smell their way.
        if !self.portal.live || beast(e.kind) {
            self.en[i].info = 0.0;
            self.en[i].last = self.pl.p;
            return;
        }
        let me = if self.site.on { self.look_out(i) } else { None };
        let at = me.map_or(self.pl.p, |s| s.0);
        let to = at - e.p;
        let dist = to.len();
        let ahead = wrap_angle(to.angle() - e.face).abs() < if e.info < FIGHT { 2.0 } else { 1.05 } || dist < 2.0;
        let mut lost = false;
        let sees = if self.site.on { me.is_some() } else { self.pl.alive && ahead && dist < k(EYES) * if e.info < FIGHT { 13.0 } else { 13.0 * self.exposed() } && self.sight(e.p, self.pl.p, self.eye(), 0.05) };
        if let Some((_, _, mate)) = me { self.en[i].prey = mate }
        {
            let e = &mut self.en[i];
            if e.info < FIGHT && e.info + dt >= FIGHT { lost = true }
            e.info += dt;
            e.told -= dt;
            e.told_r -= dt;
            // Far away and unexpected takes longer to notice.
            if sees { e.spot += dt / (0.22 + dist * 0.045 / e.far) } else { e.spot -= dt * 0.6 }
            e.spot = e.spot.clamp(0.0, 1.0);
        }
        if lost && human(e.kind) { self.say(e.p, 4) }
        if matches!(e.kind, ENGINEER | MEDIC) { if sees { self.en[i].info = 0.0; self.en[i].last = at } return }
        if sees && (e.spot >= 1.0 || e.info < FIGHT) {
            let fresh = e.info > FIGHT;
            self.en[i].info = 0.0;
            self.en[i].last = at;
            if fresh {
                if !e.wound { self.en[i].state = T_PICK }
                self.en[i].cd = self.en[i].cd.max(0.35);
                self.emit(EV_SPOT, e.p, 1.2, V2::ZERO, 0.0, 0.0);
            }
            self.tell(i);
        }
        if self.en[i].ear_t > 0.0 {
            self.en[i].ear_t -= dt;
            if self.en[i].ear_t <= 0.0 && self.en[i].info > FIGHT {
                let e = &mut self.en[i];
                e.last = e.ear_p;
                e.info = FIGHT + 0.1;
                // Whoever is pushing a box finishes that first.
                // The hurt keep to where they were going.
                if !e.wound && !matches!(e.state, crate::tactics::T_SHOVE | crate::watch::T_CALL | crate::site::T_UP | crate::wits::T_DRAG) {
                    if e.state != T_FETCH { e.state = T_SEEK }
                    (e.goal, e.t, e.n) = (e.p, 0.0, 0);
                }
                match e.ear_by {
                    // Word is passed on, a noise is only looked into.
                    HEARD_VOICE | HEARD_RADIO => self.tell(i),
                    _ => {}
                }
            }
        }
        if self.en[i].msg_t > 0.0 {
            self.en[i].msg_t -= dt;
            if self.en[i].msg_t <= 0.0 {
                self.emit(EV_RADIO, e.p, 1.2, V2::ZERO, 1.0, 0.0);
                // From the radio room to every loudspeaker.
                self.raise(e.last, true);
            }
        }
    }

    pub fn walk_spot(&mut self, near: V2, r: f32) -> V2 {
        for _ in 0..40 {
            let c = if self.site.on { Self::cell(near + v2(self.rng.range(-r, r), self.rng.range(-r, r))) } else {
                let (x0, x1, y0, y1) = self.span();
                (y0 + self.rng.below(y1 - y0 + 1)) * GW + x0 + self.rng.below(x1 - x0 + 1)
            };
            if self.open_cell(c) && (Self::centre(c) - near).len() < r { return Self::centre(c) }
        }
        near
    }

    /// Patrol and search for those who do not see the player.
    pub fn seek(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let speed = STATS[e.kind as usize].speed;
        let look = |f: f32, d: V2, rate: f32| f + wrap_angle(d.angle() - f).clamp(-rate * dt, rate * dt);
        let hunting = e.info < FORGET;
        if e.state != T_SEEK { self.en[i].state = T_SEEK; self.en[i].n = 0; self.en[i].goal = e.p; self.en[i].t = 0.3; return V2::ZERO }
        if (e.goal - e.p).len() > 0.45 {
            if e.t < if hunting { -7.0 } else { -16.0 } { self.en[i].goal = e.p; self.en[i].t = 0.0 }
            let d = self.walk(i, e.goal);
            if d != V2::ZERO { self.en[i].face = look(e.face, d, 7.0) }
            return d * (speed * if hunting && self.site.on && e.n == 0 { 1.15 } else if hunting { 0.85 } else { 0.5 });
        }
        // Standing: look left and right, then choose the next place.
        self.en[i].face += (self.t * 2.3 + e.wob).cos() * 1.7 * dt;
        if e.t > 0.0 { return V2::ZERO }
        if let Some(q) = if hunting && e.n == 0 { self.hop(i) } else { None } {
            // Up to the next cover, a look, and on.
            (self.en[i].goal, self.en[i].t) = (q, self.rng.range(0.25, 0.9));
            return V2::ZERO;
        }
        let goal = if hunting {
            // First to the place they were told, then around it.
            self.en[i].n = e.n.saturating_add(1);
            if e.n == 0 { let c = e.last; self.open_near(c) } else { self.walk_spot(e.last, 4.5) }
        } else if let Some(q) = self.wanted_at(&e) { self.open_near(q) }
        else if let Some(q) = e.post { self.walk_spot(q, 3.2) }
        else if let Some(q) = self.tag_along(&e) { q }
        else if let Some(q) = self.next_stop(i) { q }
        else if self.rng.f() < 0.15 { let me = self.pl.p; self.walk_spot(me, 7.0) } else { self.walk_spot(e.p, 9.0) };
        self.en[i].goal = goal;
        self.en[i].t = if hunting { self.rng.range(0.2, 0.6) } else { self.rng.range(0.6, 1.8) };
        V2::ZERO
    }
    /// The walkable cell nearest to a point.
    pub fn open_near(&self, p: V2) -> V2 {
        // Close by first: beyond the nearest one found nobody has to look.
        for r in [2.0f32, 6.0, 20.0, 999.0] {
            let best = self.cells_near(p, r).filter(|&c| self.open_cell(c)).map(Self::centre).min_by(|a, b| (*a - p).len2().total_cmp(&(*b - p).len2()));
            if let Some(q) = best.filter(|q| r > 100.0 || (*q - p).len() < r) { return q }
        }
        p
    }

    // ---- the portal --------------------------------------------------------

    pub fn staff_portal(&mut self, wave: u32) {
        let c = self.portal.p;
        let crew = if wave >= 8 { 2 } else { 1 };
        for k in 0..crew { self.spawn(ENGINEER, false, Some(c + v2(if k == 0 { -1.95 } else { 1.95 }, 0.0))); }
        let guards = (1 + (wave * 2 + 2) / 5).min(5);
        for k in 0..guards {
            let a = from_angle(k as f32 / guards as f32 * 6.28319 + 0.8);
            self.spawn(GUARD, false, Some(self.lob_clamp(c + v2(a.x * 2.4, a.y * 2.4))));
        }
    }
    /// Seconds one engineer needs.
    pub fn build_time(&self) -> f32 { 56.0 - (self.wave as f32).min(12.0) + if self.locked { 24.0 } else { 0.0 } }

    /// Shots and blasts against the machine. True when it stops the round.
    pub fn hit_portal(&mut self, dmg: f32) -> bool {
        let q = &mut self.portal;
        if !q.live || q.state == P_READY || self.stand.on { return false }
        q.flash = 0.08;
        if q.state == P_BUILD { q.k = (q.k - dmg * 0.0025).max(0.0); return false }
        q.hp -= dmg;
        if q.hp <= 0.0 { self.take_portal() }
        true
    }
    fn take_portal(&mut self) {
        self.portal.state = P_READY;
        self.portal.t = 0.0;
        self.emit(EV_PORTAL, self.portal.p, 0.5, V2::ZERO, 2.0, 0.0);
        self.noise(self.portal.p, 30.0);
    }
    pub fn step_portal(&mut self, dt: f32) {
        if !self.portal.live || self.cleared || self.site.on { return }
        self.portal.t += dt;
        self.portal.flash = (self.portal.flash - dt).max(0.0);
        let c = self.portal.p;
        match self.portal.state {
            P_BUILD => {
                if !self.en.iter().any(|e| e.live && e.kind == ENGINEER) { self.take_portal(); return }
                // It flickers open twice on the way, long enough for a crate.
                if self.portal.k > [0.35, 0.7, 9.0][self.portal.gear.min(2) as usize] { self.deliver() }
                if self.portal.k >= 1.0 {
                    self.portal.state = P_OPEN;
                    self.portal.opened = true;
                    self.portal.t = 0.0;
                    self.portal.gear_t = 7.0;
                    self.portal.surge = (6 + self.wave as i32 * 5 / 4).min(20);
                    self.portal.max = 80.0 + 16.0 * self.wave as f32;
                    self.portal.hp = self.portal.max;
                    self.emit(EV_PORTAL, c, 0.5, V2::ZERO, 1.0, 0.0);
                }
            }
            P_OPEN => {
                self.portal.gear_t -= dt;
                if self.portal.gear_t <= 0.0 { self.portal.gear_t = 13.0; self.deliver() }
                // The horde first, then one after another for as long as it stands open.
                let wait = if self.portal.surge > 0 { 1.3 } else { 7.0 };
                let beasts = self.en.iter().filter(|e| e.live && beast(e.kind)).count() as u32;
                if self.portal.t > wait && self.alive() < 34 && beasts < 8 + self.wave {
                    self.portal.t = 0.0;
                    self.portal.surge -= 1;
                    let k = [HOUND, MITE, HOUND, IMP, HOUND, IMP, DEMON, MITE][self.rng.below(if self.wave >= 3 { 8 } else { 6 })];
                    for _ in 0..if k == MITE { 3 } else { 1 } {
                        let o = self.rng.dir() * 0.5;
                        if self.spawn(k, false, Some(c + o)) {
                            let id = self.next_id.wrapping_sub(1);
                            if let Some(e) = self.en.iter_mut().find(|e| e.live && e.id == id) { e.spawn = 0.35; e.v = o * 8.0; e.face = o.angle() }
                        }
                    }
                    self.emit(EV_BEAST, c, 0.8, V2::ZERO, k as f32, 0.0);
                }
            }
            _ => {
                if self.portal.t > TURN_TIME && self.pl.alive && (self.pl.p - c).len() < 0.95 {
                    self.cleared = true;
                    self.score += 40 + 10 * self.wave + if self.portal.opened { 0 } else { 30 };
                    self.emit(EV_PORTAL, c, 0.5, V2::ZERO, 3.0, 0.0);
                    self.emit(EV_CLEAR, c, 0.0, V2::ZERO, self.wave as f32, 0.0);
                    for o in self.orbs.iter_mut() { o.live = false }
                    for b in self.bombs.iter_mut() { if b.owner == OWN_ENEMY { b.live = false } }
                }
            }
        }
    }
    pub fn think_engineer(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let c = self.portal.p;
        let side = if e.p.x < c.x { -1.0 } else { 1.0 };
        let post = c + v2(1.95 * side, 0.0);
        self.en[i].face = (c - e.p).angle();
        if e.fear > e.nerve { self.en[i].state = T_HIDE; return V2::ZERO } // ducks and stops working
        self.en[i].state = T_PICK;
        let d = post - e.p;
        if d.len() > 0.35 { let g = self.walk(i, post); return g * STATS[ENGINEER as usize].speed }
        if self.portal.state == P_BUILD {
            self.portal.k += dt / self.build_time();
            self.en[i].state = T_MOVE;
            if self.en[i].t <= 0.0 {
                self.en[i].t = self.rng.range(0.25, 0.9);
                self.emit(EV_WELD, e.p + (c - e.p) * 0.55, 0.6, V2::ZERO, 0.0, 0.0);
            }
        }
        V2::ZERO
    }
    /// Special forces: they hold the portal and fight, but never give chase.
    pub fn think_guard(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let c = self.camp(&e);
        let alert = e.info < FORGET;
        let want = if alert { (e.last - e.p).angle() + (self.t * 0.9 + e.wob).sin() * 0.35 } else { (e.p - c).angle() + (self.t * 0.6 + e.wob).sin() * 1.3 };
        self.en[i].face = e.face + wrap_angle(want - e.face).clamp(-3.0 * dt, 3.0 * dt);
        self.en[i].state = T_SEEK;
        // Warned, they close up on the side the trouble comes from and get
        // behind the sandbags. Otherwise each keeps to a post of their own.
        let mine = if alert { c + (e.last - c).norm().rot(((e.id % 5) as f32 - 2.0) * 0.42) * 3.7 } else { c + from_angle(e.wob) * 2.4 };
        if (mine - e.p).len() > if alert { 0.7 } else { 1.6 } {
            let post = self.open_near(mine);
            if (post - e.p).len() < 0.5 { return V2::ZERO }
            let g = self.walk(i, post);
            return g * (STATS[GUARD as usize].speed * if alert { 1.25 } else { 0.8 });
        }
        V2::ZERO
    }
}
