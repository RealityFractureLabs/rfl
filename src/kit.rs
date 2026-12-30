// What the player carries and how it is used: ammunition that runs out, things
// to pick up, the aim that sharpens while it is held still, the knife, and the
// laser gun. Also what the player knows: the map as seen so far and the motion
// scanner.
use crate::knobs::*;
use crate::hunt::*;
use crate::level::*;
use crate::math::*;
use crate::perks::*;
use crate::sim::*;

pub const PK_HEART: u8 = 0;
pub const PK_KIT: u8 = 1;
pub const PK_AMMO: u8 = 2;
pub const PK_VEST: u8 = 3;
/// Turns one enemy, from behind.
pub const PK_TURNER: u8 = 4;
/// Opens the hall with the portal.
pub const PK_CARD: u8 = 5;
/// What the compound is about.
pub const PK_PLANS: u8 = 6;
/// Things to build with.
pub const PK_PARTS: u8 = 7;
/// An energy shield, from a chief.
pub const PK_SHIELD: u8 = 40;
/// Weapons lie about as `PK_ARM` plus their place in `ARMS`.
pub const PK_ARM: u8 = 8;

/// Rounds carried from the start, and what comes with a weapon when it is found.
pub const SPARE: [i32; ARMS.len()] = [42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const FILL: [i32; ARMS.len()] = [42, 18, 90, 140, 18, 108, 4, 400, 0, 15, 12];
/// The level each weapon first lies in.
const FOUND: [(usize, u32, [u8; 2]); 7] = [
    (LAUNCHER, 4, [DEPOT, BARRACKS]),
    (BAZOOKA, 6, [DEPOT, BARRACKS]),
    (RIFLE, 1, [BARRACKS, DEPOT]), (SHOTGUN, 1, [BARRACKS, CANTEEN]), (LASER_GUN, 2, [LABORATORY, HALL]),
    (MAGNUM, 3, [OFFICE, BARRACKS]), (HEAVY_GUN, 4, [DEPOT, BARRACKS]),
];

/// Seconds of steady aim until a shot goes exactly where it points.
pub const FOCUS_TIME: f32 = 2.0;
/// Seconds of running at full speed on one breath.
pub const RUN_TIME: f32 = 5.0;
/// Seconds the knife key is held to turn somebody.
pub const TURN_HOLD: f32 = 0.5;
const KNIFE_REACH: f32 = 1.25;
/// How far off somebody can be turned.
pub const TURN_REACH: f32 = 3.6;
/// Seconds until a room is forgotten: only where its walls were stays.
const FADE: f32 = 45.0;
/// And until the last sight of somebody is worth nothing.
const MIST: f32 = 14.0;
const SENSE_RANGE: f32 = 7.5;
pub const SCAN_RANGE: f32 = 13.0;
pub const MAX_BLIPS: usize = 12;

impl World {
    // ---- supplies --------------------------------------------------------

    /// Magazines are filled from what is carried. For testing, and in the lab,
    /// there is always enough.
    pub fn resupply(&mut self) {
        let free = self.armory || self.lab;
        self.pl.stash[self.pl.weapon] = self.pl.mag;
        for k in 0..ARMS.len() {
            if free { self.pl.spare[k] = self.pl.spare[k].max(FILL[k]) }
            if !kept(k) && !self.has_arm(k) { continue }
            let want = self.cap_of(k) - self.pl.stash[k];
            let take = if free { want } else { want.min(self.pl.spare[k]).max(0) };
            self.pl.stash[k] += take;
            if !free { self.pl.spare[k] -= take }
        }
        self.pl.mag = self.pl.stash[self.pl.weapon];
        if !free { self.pl.spare[PISTOL] = self.pl.spare[PISTOL].max(28) }
        self.pl.nades = self.pl.nades.max(if free { 3 } else { 1 });
        (self.pl.flashes, self.pl.smokes) = (self.pl.flashes.max(2), self.pl.smokes.max(1));
        (self.pl.mines, self.pl.wires) = (self.pl.mines.max(2), self.pl.wires.max(1));
        if free { self.pl.bigs = self.pl.bigs.max(1) }
    }
    pub fn load_mag(&mut self) {
        let k = self.pl.weapon;
        let want = self.mag_cap() - self.pl.mag;
        let take = if self.lab { want } else { want.min(self.pl.spare[k]) };
        self.pl.mag += take;
        if !self.lab { self.pl.spare[k] -= take }
    }
    /// Another weapon that still has rounds.
    pub fn loaded(&self) -> Option<usize> { (0..ARMS.len()).rev().find(|&k| k != self.pl.weapon && self.has_arm(k) && self.pl.stash[k] + self.pl.spare[k] > 0) }

    pub fn lay(&mut self, p: V2, kind: u8) {
        if let Some(h) = self.picks.iter_mut().find(|h| !h.live) { *h = Pickup { live: true, p, t: if kind == PK_HEART { 14.0 } else { 999.0 }, kind } }
    }
    pub fn wants(&self, kind: u8) -> bool {
        match kind {
            PK_HEART | PK_KIT | PK_VEST => self.pl.hp < self.pl.max_hp || self.pl.graze > 0.0,
            PK_AMMO => self.pl.nades < 4 || (0..ARMS.len()).any(|k| self.has_arm(k) && self.pl.spare[k] < FILL[k] * 2),
            _ => true,
        }
    }
    pub fn take_pick(&mut self, i: usize) {
        let kind = self.picks[i].kind;
        if !self.wants(kind) { return }
        self.picks[i].live = false;
        match kind {
            PK_HEART | PK_KIT | PK_VEST => {
                self.pl.graze = 0.0;
                self.heal(match kind { PK_HEART => 1, PK_KIT => 2, _ => 3 });
            }
            PK_AMMO => {
                let k = 0.5 * (1.0 + 0.5 * self.load.c(POCKETS));
                for w in 0..ARMS.len() { if self.has_arm(w) { self.pl.spare[w] = (self.pl.spare[w] + (FILL[w] as f32 * k).ceil() as i32).min(FILL[w] * 2) } }
                self.pl.nades = (self.pl.nades + 1).min(4);
                self.pl.flashes = (self.pl.flashes + 1).min(4);
                self.pl.smokes = (self.pl.smokes + 1).min(3);
                self.pl.mines = (self.pl.mines + 1).min(crate::traps::MOST_MINES);
                self.pl.wires = (self.pl.wires + 1).min(crate::traps::MOST_WIRES);
                self.pl.bigs = self.pl.bigs.max((self.wave % 2 == 0) as i32);
            }
            PK_TURNER => self.pl.turners += 1,
            PK_PARTS => if self.stand.on { self.stand.parts += 5 } else { self.scrap += 4 },
            PK_SHIELD => { let n = &mut self.load.n[SHIELD]; *n = (*n + 1).min(2); self.shield_t = 0.0 }
            PK_PLANS => { self.site.got = true; self.note(6, 0) }
            PK_CARD => { self.card = true; self.denied = 0.0 }
            _ => {
                let w = (kind - PK_ARM) as usize;
                let new = self.pl.own & 1 << w == 0;
                self.pl.own |= 1 << w;
                if !new { self.pl.spare[w] = (self.pl.spare[w] + FILL[w]).min(FILL[w] * 2) } else {
                    self.pl.stash[self.pl.weapon] = self.pl.mag;
                    self.pl.spare[w] = FILL[w];
                    self.pl.stash[w] = self.cap_of(w);
                    self.pl.weapon = w;
                    self.pl.mag = self.pl.stash[w];
                    self.pl.mag_t = 0.0;
                }
            }
        }
        self.emit(EV_PICK, self.pl.p, 0.6, V2::ZERO, kind as f32, 0.0);
    }

    /// Fills the rooms: weapons in the barracks, ammunition in the stores.
    pub fn stock(&mut self) {
        if self.plan.n == 0 {
            // The boss arena has the bare minimum.
            self.supply_t = 8.0;
            for kind in [PK_VEST, PK_VEST, PK_AMMO, PK_AMMO] { if let Some(p) = self.free_spot(0.5, 5.0) { self.lay(p, kind) } }
            return;
        }
        if self.locked { let p = self.card_p; self.lay(p, PK_CARD) }
        let mut n = 0;
        for (k, from, rooms) in FOUND {
            if n < 2 && self.wave >= from && self.pl.own & 1 << k == 0 && !self.armory { self.place_in(&rooms, PK_ARM + k as u8); n += 1 }
        }
        for _ in 0..2 + (self.wave as usize / 3).min(3) { self.place_in(&[DEPOT, BARRACKS, CANTEEN], PK_AMMO) }
        self.place_in(&[BARRACKS, OFFICE], PK_VEST);
        self.place_in(&[INFIRMARY], PK_KIT);
        if self.pl.turners < 2 { self.place_in(&[LABORATORY, OFFICE, CORRIDOR], PK_TURNER) }
    }
    /// Against a boss nobody can go back for armor, so it comes to them.
    pub fn supply(&mut self, dt: f32) {
        if self.portal.live { return }
        self.supply_t -= dt;
        if self.supply_t > 0.0 { return }
        self.supply_t = 8.0;
        for kind in [PK_VEST, PK_AMMO] {
            if self.picks.iter().any(|p| p.live && p.kind == kind) { continue }
            if let Some(p) = self.free_spot(0.5, 4.0) { self.lay(p, kind); self.emit(EV_GEAR, p, 0.4, V2::ZERO, 0.0, 0.0) }
        }
    }
    /// Puts a thing in a room of the kinds given, or else in any room indoors.
    fn place_in(&mut self, kinds: &[u8], what: u8) {
        for any in [false, true] {
            let mut pick = usize::MAX;
            let mut seen = 0;
            for i in 0..self.plan.n {
                let k = self.plan.rooms[i].kind;
                if k == YARD || (any && k == HALL) || (!any && !kinds.contains(&k)) { continue }
                seen += 1;
                if self.rng.below(seen) == 0 { pick = i }
            }
            if pick == usize::MAX { continue }
            let r = self.plan.rooms[pick];
            for _ in 0..12 {
                let p = self.cell_in(&r);
                if (p - self.portal.p).len() < 2.5 || self.picks.iter().any(|q| q.live && (q.p - p).len() < 1.2) { continue }
                self.lay(p, what);
                return;
            }
        }
    }
    /// What the dead leave behind.
    pub fn leave_behind(&mut self, e: &Enemy) {
        if self.lab || !human(e.kind) { return }
        let roll = self.rng.f();
        if e.kind == SPITTER && self.pl.own & 1 << LASER_GUN == 0 && !self.armory && roll < 0.4 { self.lay(e.p, PK_ARM + LASER_GUN as u8) }
        else if roll < if e.kind == GUARD || e.elite { 0.4 } else { 0.16 } { self.lay(e.p, PK_AMMO) }
        else if e.kind == WARDEN && roll > 0.7 { self.lay(e.p, PK_VEST) }
    }

    // ---- aim -------------------------------------------------------------

    /// The enemy under the crosshair.
    fn marked(&self, aim: V2) -> usize {
        let mut best = (9.0f32, usize::MAX);
        for (i, e) in self.en.iter().enumerate().filter(|(_, e)| e.live && e.foe && e.spawn <= 0.0 && (e.vis > 0.3 || !self.portal.live)) {
            let d = e.p - self.pl.p;
            let off = wrap_angle(d.angle() - aim.angle()).abs();
            let wide = 0.045 + (e.r * 1.2 / d.len().max(0.8)).atan();
            if off < wide && off < best.0 && self.sight(self.pl.p, e.p, CHEST, 0.0) { best = (off, i) }
        }
        best.1
    }
    pub fn step_focus(&mut self, cmd: &Cmd, dt: f32) {
        let aim = if cmd.aim.len2() > 0.01 { cmd.aim.norm() } else { self.pl.face };
        let i = self.marked(aim);
        let id = if i < MAX_ENEMIES { self.en[i].id } else { 0 };
        let same = id != 0 && id == self.pl.mark;
        // Swinging the gun round loses the aim; following a target keeps it.
        if !same { self.pl.focus -= (wrap_angle(aim.angle() - self.pl.held.angle()).abs() - 0.01).max(0.0) * 1.6 }
        if id != 0 && !same && self.pl.mark != 0 { self.pl.focus = self.pl.focus.min(0.35) }
        self.pl.mark = id;
        self.pl.held = aim;
        let before = self.pl.focus;
        let still = 1.0 - (self.pl.v.len() / 6.5).min(0.65);
        if self.pl.sprint || self.pl.dash_t > 0.0 || self.pl.z > 0.0 && self.pl.ground == 0.0 || self.pl.mag_t > 0.0 { self.pl.focus -= dt * 3.0 }
        else { self.pl.focus += dt * still * (1.0 + 0.4 * self.load.c(STEADY)) * self.me().aim / FOCUS_TIME }
        self.pl.focus = self.pl.focus.clamp(0.0, if cmd.rough { 0.7 } else { 1.0 });
        // Whoever sees that they are being aimed at does not like it.
        if id != 0 && self.en[i].info < 1.0 && human(self.en[i].kind) && self.pl.focus > 0.35 { self.en[i].fear += 0.75 * dt }
        if before < 1.0 && self.pl.focus >= 1.0 && id != 0 { self.emit(EV_FOCUS, self.pl.p, 0.6, V2::ZERO, 0.0, 0.0) }
    }
    /// With the aim held long enough, straight at whoever it is on.
    pub fn on_mark(&self, _cmd: &Cmd) -> Option<V2> {
        if self.pl.focus < 0.6 || self.pl.mark == 0 { return None }
        let e = self.en.iter().find(|e| e.live && e.foe && e.id == self.pl.mark)?;
        let d = e.p - self.pl.p;
        Some((d + e.v * (d.len() / self.shot_speed())).norm())
    }

    /// Somebody who has seen the player and is about to hurt them, near and in
    /// plain sight. Those who do not know yet are left alone.
    pub fn threat(&self) -> Option<V2> {
        let me = self.pl.p;
        if self.pl.mag_t > 0.0 || self.pl.mag <= 0 { return None }
        let bad = |e: &&Enemy| {
            let d = e.p - me;
            let l = d.len();
            e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE && e.info < 1.0 && !e.prey && e.vis > 0.5 && !matches!(e.kind, ENGINEER | MEDIC | DUMMY) && !Self::blocked(e, d.norm())
                && (l < 6.0 || l < 9.5 && matches!(e.state, T_AIM | T_FIRE)) && self.sight(me, e.p, 0.6, 0.05)
        };
        let e = self.en.iter().filter(bad).min_by(|a, b| (a.p - me).len2().total_cmp(&(b.p - me).len2()));
        let Some(e) = e else {
            // One of the swarm that is about to bite.
            return if self.swarm.n > 0 { self.nearest_bug(me, 5.0, None).map(|k| (self.swarm.bugs[k].p - me).norm()) } else { None };
        };
        Some((e.p + e.v * ((e.p - me).len() / SHOT_SPEED) - me).norm())
    }

    /// The laser gun: there at once, and through everybody in line.
    pub fn beam(&mut self, dir: V2, dmg: f32, z: f32, sharp: f32) { self.ray(self.pl.p, dir, dmg, z, sharp) }
    pub fn ray(&mut self, from: V2, dir: V2, dmg: f32, z: f32, sharp: f32) {
        let l = self.reach(from, dir, 26.0, z);
        self.emit(EV_LASER, from + dir * 0.4, 0.6, from + dir * l, 1.0, 0.0);
        self.smash(from + dir * l, 0.45);
        self.scorch(from + dir * l, dir, z, 1.0);
        self.crack(from, from + dir * l);
        self.beam_friends(from, dir, l);
        let wide = 0.12 + 0.1 * sharp;
        if self.swarm.n > 0 { self.bug_line(from, from + dir * l, wide, dmg) }
        let along = |p: V2, r: f32| { let d = p - from; let a = d.dot(dir); a > 0.0 && a < l + 0.2 && (d - dir * a).len() < r + wide };
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || !along(e.p, e.r) { continue }
            if z > LOW && self.low(&e, from) && self.rng.f() > 0.28 + 0.4 * sharp { self.emit(EV_DUCK, e.p, LOW + 0.1, -dir, 0.0, 0.0); continue }
            if self.in_slit(&e, from) { continue }
            // Only a warden's shield turns it.
            if Self::blocked(&e, dir) { self.en[i].stun = self.en[i].stun.max(0.3); self.emit(EV_SHATTER, e.p, 0.6, -dir, 0.0, 0.0); continue }
            self.hurt(i, dmg, S_GUN, dir, 0);
        }
        for i in 0..MAX_BARRELS { if self.barrels[i].live && self.barrels[i].fuse < 0.0 && along(self.barrels[i].p, 0.4) { let p = self.barrels[i].p; self.barrels[i].fuse = 0.3; self.emit(EV_FUSE, p, 0.8, V2::ZERO, 0.0, 0.0) } }
        if self.portal.live && along(self.portal.p, 0.5) { self.hit_portal(dmg); }
        let end = from + dir * (l + 0.3);
        if let Some(c) = (0..self.top).find(|&c| { let c = &self.cover[c]; c.live && c.h > z && seg_box(from, end, c, 0.02) && (c.frail() || c.door()) }) { let door = self.cover[c].door(); self.hit_solid(c, if door { crate::heft::DOOR[LASER_GUN] } else { dmg * 0.4 }) }
    }

    /// A round off a wall only nicks, but nicks add up.
    pub fn nick(&mut self, dir: V2, by: f32) {
        if self.pl.inv > 0.0 || !self.pl.alive || self.cleared { return }
        self.pl.graze += by;
        self.pl.inv = by * 0.6;
        self.emit(EV_GRAZE, self.pl.p, 0.6, dir, 0.0, 0.0);
        if self.pl.graze >= 1.0 { self.pl.graze = 0.0; self.pl.inv = 0.0; self.hurt_player(1, dir) }
    }

    // ---- breath and legs --------------------------------------------------

    /// Running takes breath: past the first seconds it gets slower, and once it
    /// is all gone there is none until a good part is back.
    pub fn step_breath(&mut self, dt: f32) {
        let lungs = self.me().breath;
        let p = &mut self.pl;
        if p.sprint {
            p.rest_t = 0.0;
            if !on(TIRELESS) { p.breath -= dt / (RUN_TIME * lungs * (1.0 + 0.4 * self.load.n[crate::perks::SOFT] as f32)) }
            if p.breath <= 0.0 { p.breath = 0.0; p.winded = true }
        } else {
            p.rest_t += dt;
            // Standing still brings it back sooner.
            if p.rest_t > 0.5 { p.breath = (p.breath + dt / if p.v.len() < 1.0 { 3.0 } else { 6.0 }).min(1.0) }
            if p.winded {
                let was = (p.rest_t - dt) / 0.62;
                if was.floor() != (p.rest_t / 0.62).floor() { let q = p.p; self.emit(EV_TREAD, q, 0.0, V2::ZERO, 0.0, 1.0) }
                if self.pl.breath > 0.4 { self.pl.winded = false }
            }
        }
    }
    /// A step is heard each time a foot comes down. Faster legs step wider.
    pub fn step_legs(&mut self, dt: f32) {
        if self.pl.z > self.pl.ground || self.pl.dash_t > 0.0 || !self.pl.alive { return }
        let v = self.pl.v.len();
        if v < 0.4 { self.pl.walk = self.pl.walk.floor(); return }
        let was = self.pl.walk;
        self.pl.walk += v * dt / (0.75 + 0.12 * v);
        if self.pl.walk.floor() == was.floor() { return }
        let k = v / self.tune[crate::tune::MOVE_SPEED].max(1.0);
        self.emit(EV_TREAD, self.pl.p, self.pl.ground, V2::ZERO, k, 0.0);
        if self.pl.sprint { let p = self.pl.p; let r = 4.0 * self.me().steps; if r > 0.0 { self.noise(p, r) } }
    }

    // ---- knife -----------------------------------------------------------

    /// Nobody knows, and they are looking the other way.
    pub fn unaware(&self, e: &Enemy) -> bool {
        human(e.kind) && e.spawn <= 0.0 && e.info > FIGHT && e.state != T_GIVE && e.spot < 0.9 && wrap_angle((self.pl.p - e.p).angle() - e.face).abs() > 1.2
    }
    pub fn in_reach(&self) -> usize {
        let me = self.pl.p;
        (0..MAX_ENEMIES).filter(|&i| { let e = &self.en[i]; let d = e.p - me; e.live && e.foe && e.spawn <= 0.0 && d.len() < KNIFE_REACH + e.r && (d.norm().dot(self.pl.face) > -0.2 || d.len() < 1.1) && self.los(me, e.p, LOW + 0.05, 0.0) })
            .min_by(|&a, &b| (self.en[a].p - me).len2().total_cmp(&(self.en[b].p - me).len2())).unwrap_or(usize::MAX)
    }
    /// Who a held knife key would try to turn, the one most in front. Whoever
    /// has noticed the player may say no: `odds`.
    pub fn turnable(&self) -> usize {
        if self.site.on || self.pl.turners <= 0 && !self.lab || self.mates[..crate::mate::MAX_MATES].iter().filter(|m| m.live).count() >= crate::mate::MAX_MATES { return usize::MAX }
        let me = self.pl.p;
        let rate = |e: &Enemy| { let d = e.p - me; d.len() - d.norm().dot(self.pl.face) * 1.5 };
        (0..MAX_ENEMIES).filter(|&i| {
            let e = &self.en[i];
            let l = (e.p - me).len();
            // Further off it is a beam, and has to be aimed.
            let reach = TURN_REACH + if (e.p - me).norm().dot(self.pl.face) > 0.9 { 3.5 * self.load.c(BEAM) } else { 0.0 };
            if !e.live || !e.foe || !human(e.kind) || e.rank != 0 || e.state == T_GIVE || e.spawn > 0.0 || l > reach || !self.los(me, e.p, CHEST, 0.0) { return false }
            self.watch.no_t <= 0.0 || self.odds(e) >= 1.0
        }).min_by(|&a, &b| rate(&self.en[a]).total_cmp(&rate(&self.en[b]))).unwrap_or(usize::MAX)
    }
    /// Who a tap would kill without a sound.
    pub fn stabbable(&self) -> bool { let i = self.in_reach(); i != usize::MAX && self.unaware(&self.en[i]) }

    pub fn step_knife(&mut self, cmd: &Cmd, dt: f32) {
        self.pl.knife_cd -= dt;
        self.pl.knife_t += dt;
        self.pl.knife_auto -= dt;
        if self.site.on && self.pl.hold_t <= 0.0 && !self.stabbable() && self.work(cmd.knife, dt) { self.pl.knife_on = cmd.knife; return }
        self.step_voice(cmd.knife, dt);
        let pressed = cmd.knife && !self.pl.knife_on;
        let let_go = !cmd.knife && self.pl.knife_on;
        self.pl.knife_on = cmd.knife;
        if pressed {
            let g = self.giver();
            if g != usize::MAX { self.accept(g) }
            else if self.at_term() && self.in_reach() == usize::MAX { self.press_term() }
            else if let (Some(k), true) = (self.at_phone(), self.in_reach() == usize::MAX) { self.cut_phone(k, false) }
            else if let (Some(k), true) = (self.own_gun(), self.in_reach() == usize::MAX) { self.turn_gun(k) }
            else if self.turnable() != usize::MAX { self.pl.hold_t = 0.001 } else { self.stab() }
        } else if self.pl.hold_t > 0.0 {
            let i = self.turnable();
            if let_go { self.pl.hold_t = 0.0; self.stab() }
            else if i == usize::MAX { self.pl.hold_t = 0.0 }
            else {
                // Held by the collar meanwhile.
                self.pl.hold_t += dt;
                let e = self.en[i];
                let odds = self.odds(&e);
                if odds >= 1.0 { self.en[i].stun = e.stun.max(0.15) }
                if self.pl.hold_t >= self.turn_time(i) {
                    self.pl.hold_t = 0.0;
                    if odds >= 1.0 || self.rng.f() < odds { self.turn(i); return }
                    self.watch.no_t = 5.0;
                    self.en[i].cd = 0.15;
                    self.say(e.p, crate::watch::SAY_NO);
                    self.emit(EV_CLANG, e.p, 0.8, V2::ZERO, 0.0, 0.0);
                }
            }
        }
    }
    /// Longer for those who know better, and from far off.
    pub fn turn_time(&self, i: usize) -> f32 {
        let e = &self.en[i];
        if self.odds(e) >= 1.0 && (e.p - self.pl.p).len() <= TURN_REACH { TURN_HOLD } else { TURN_HOLD * 1.8 }
    }
    fn stab(&mut self) {
        if self.pl.knife_cd > 0.0 { return }
        self.pl.knife_cd = 0.42;
        self.pl.knife_t = 0.0;
        let i = self.in_reach();
        let p = self.pl.p + self.pl.face * 0.5;
        if i == usize::MAX {
            self.emit(EV_KNIFE, p, 0.7, self.pl.face, 0.0, 0.0);
            // Nobody there: it also gets a door open, or a machine to stop.
            let end = self.pl.p + self.pl.face * 1.2;
            if let Some(c) = (0..self.top).find(|&c| { let k = &self.cover[c]; k.live && (k.frail() || k.door()) && seg_box(self.pl.p, end, k, 0.1) }) { self.hit_solid(c, 16.0) }
            if self.portal.live && (self.portal.p - self.pl.p).len() < 1.9 { self.hit_portal(14.0); }
            return;
        }
        let e = self.en[i];
        let dir = (e.p - self.pl.p).norm();
        self.pl.face = dir;
        let quiet = self.unaware(&e);
        self.emit(EV_KNIFE, e.p, 0.9, dir, quiet as u8 as f32, 0.0);
        if quiet || self.me().blade && !Self::blocked(&e, dir) { self.hurt(i, e.hp + 1.0, S_KNIFE, dir, 0); return }
        if Self::blocked(&e, dir) { self.emit(EV_CLANG, e.p, 0.6, -dir, 0.0, 0.0); return }
        self.en[i].stun = self.en[i].stun.max(0.35);
        self.en[i].v += dir * (4.0 / e.mass);
        self.hurt(i, 30.0, S_KNIFE, dir, 0);
    }
    /// A leaping animal meets the knife: always when the swing was timed, and
    /// once in a while by itself.
    pub fn fend_off(&mut self, i: usize) -> bool {
        let timed = self.pl.knife_t < 0.4;
        if !timed && (self.pl.knife_auto > 0.0 || self.pl.inv > 0.0) { return false }
        if !timed { self.pl.knife_auto = 6.0 }
        self.pl.knife_t = 0.0;
        self.pl.inv = self.pl.inv.max(0.35);
        let e = self.en[i];
        let dir = (e.p - self.pl.p).norm();
        self.emit(EV_KNIFE, e.p, 0.7, dir, 2.0, 0.0);
        self.en[i].v = dir * 7.0;
        self.en[i].kb = 0.4;
        self.hurt(i, 30.0, S_KNIFE, dir, 0);
        true
    }

    // ---- roof, fog, scanner ----------------------------------------------

    /// Where a throw towards `to` can land. There is a roof on, so a tall wall
    /// ends it.
    pub fn under_roof(&self, from: V2, to: V2) -> V2 {
        if !self.portal.live { return to }
        let d = to - from;
        let l = self.reach(from, d.norm(), d.len(), HIGH - 0.1);
        if l >= d.len() - 0.01 { to } else { from + d.norm() * (l - 0.25).max(0.3) }
    }

    pub fn step_fog(&mut self, dt: f32) {
        // In co-op allies still share contacts, but cannot see through smoke.
        // On the guest the other human is a remote mate, not World::remote.
        let paired = self.remote.on || self.mates[crate::coop::SLOT].remote;
        let open = !self.portal.live;
        let me = self.pl.p;
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live { continue }
            let show = open || {
                let l = (e.p - me).len();
                // In the dark nobody is made out from afar, unless they shoot.
                let lit = l < self.night_eyes() || e.state == T_FIRE || e.flash > 0.0 || self.light_at(e.p) > crate::light::DARK;
                if self.site.on { self.made_out(&e) } else { l < 1.8 || (lit && l < if self.range.on { 34.0 } else { 17.0 } && self.seen[Self::cell(e.p)] && self.sight(me, e.p, CHEST, 0.0)) || self.mates.iter().any(|m| m.live && (m.p - e.p).len() < 10.0 && (if paired { self.sight(m.p, e.p, CHEST, 0.0) } else { self.los(m.p, e.p, CHEST, 0.0) })) }
            };
            if show { self.en[i].mist = 0.0 } else if e.shown {
                let o = &mut self.en[i];
                (o.mist, o.mist_p, o.mist_v, o.mist_r) = (1.0, e.p, e.v * 0.6, 0.7);
            } else if e.mist > 0.0 {
                // The guess spreads and drifts on, until a look proves it wrong.
                let to = e.mist_p + e.mist_v * dt;
                let stop = self.wall[Self::cell(to)];
                let gone = self.view[Self::cell(e.mist_p)];
                let o = &mut self.en[i];
                if stop { o.mist_v = V2::ZERO } else { o.mist_p = to; o.mist_v = e.mist_v * decay(0.7, dt) }
                o.mist_r = (e.mist_r + 0.22 * dt).min(2.6);
                o.mist = (e.mist - dt * if gone { 0.7 } else { 1.0 / MIST }).max(0.0);
            }
            let cell = Self::cell(e.p);
            if paired && ((!self.view[cell] && !self.known[cell]) || !self.clear_air(me, e.p)) {
                let enemy = &mut self.en[i];
                enemy.shown = false;
                enemy.vis = 0.0;
                enemy.mist = 0.0;
                continue;
            }
            self.en[i].shown = show;
            let rate = if show { 9.0 } else { 3.0 };
            self.en[i].vis = (e.vis + if show { dt } else { -dt } * rate).clamp(0.0, 1.0);
        }
        for c in self.cover[..self.top].iter_mut() { c.look = (c.look + if c.sight { dt * 5.0 } else { -dt * 2.6 }).clamp(0.0, 1.0) }
        if !open { self.feel(dt) }
        for b in self.blips.iter_mut() { b.1 = (b.1 - dt * 0.65).max(0.0) }
        if !open && self.scan && !self.cleared && self.pl.alive {
            self.scan_t -= dt;
            if self.scan_t <= 0.0 { self.ping() }
        }
    }
    /// The scanner feels whatever moves, through walls, but not what it is.
    fn ping(&mut self) {
        let me = self.pl.p;
        let mut near = SCAN_RANGE;
        let mut n = 0;
        // The screen settles for a moment; the beeps do not wait for it.
        let fresh = self.t >= self.blip_t;
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            let l = (e.p - me).len();
            if !e.live || !e.foe || e.spawn > 0.0 || l > SCAN_RANGE || e.v.len() < 0.4 || e.shown { continue }
            near = near.min(l);
            if n == MAX_BLIPS { continue }
            // Roughly there: the device is no map.
            if fresh { let off = self.rng.dir() * self.rng.range(0.0, 0.9); self.blips[n] = (e.p + off, 1.0) }
            n += 1;
        }
        if fresh {
            self.blip_t = self.t + 0.4;
            for b in self.blips[n..].iter_mut() { b.1 = b.1.min(0.35) }
        }
        let k = 1.0 - near / SCAN_RANGE;
        // From one beep in a second and a half to ten in one second.
        self.scan_t = if n > 0 { 1.5 * (0.1f32 / 1.5).powf((k * 1.15).min(1.0)) } else { 0.5 };
        if n > 0 { self.emit(EV_PING, me, 0.0, V2::ZERO, k, n as f32) }
    }
    /// The floor behind something low is no secret: only tall walls hide it.
    /// Grows outward from what is in view already.
    fn spread(&mut self, from: V2, range: f32) {
        let mut q = [0u16; CELLS];
        let (mut a, mut b) = (0, 0);
        let mut tried = [false; CELLS];
        for c in self.cells_near(from, range) { if self.view[c] && (Self::centre(c) - from).len2() < range * range { q[b] = c as u16; b += 1 } }
        while a < b {
            let c = q[a] as usize;
            a += 1;
            for j in [c.wrapping_sub(1), c + 1, c.wrapping_sub(GW), c + GW] {
                if j >= CELLS || self.view[j] || tried[j] { continue }
                tried[j] = true;
                let p = Self::centre(j);
                if (p - from).len2() > range * range || !self.los(from, p, HIGH - 0.1, 0.0) { continue }
                self.view[j] = true;
                q[b] = j as u16;
                b += 1;
            }
        }
    }
    /// How well the player remembers a place: 1 in view, 0 never seen.
    pub fn memory(&self, c: usize) -> f32 {
        if self.view[c] { 1.0 } else if self.known[c] { (1.0 - (self.t - self.last[c]) / (FADE * (1.0 + 1.5 * self.load.c(MEMORY)))).max(0.0) } else { 0.0 }
    }
    /// The feeling that somebody is there: whoever is after the player and
    /// comes from where the player is not looking. Their steps can be heard.
    fn feel(&mut self, dt: f32) {
        let me = self.pl.p;
        let mut best = (0.0f32, V2::ZERO);
        let mut step = (0.0f32, V2::ZERO, false);
        for e in self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && !matches!(e.kind, ENGINEER | MEDIC | TURRET | DUMMY | BOSS)) {
            let d = e.p - me;
            let l = d.len();
            if l > 11.0 { continue }
            let behind = d.norm().dot(self.pl.face) < -0.1;
            let near = 1.0 - l / 11.0;
            // Whoever creeps is heard only half as well.
            let near = if e.state == T_SNEAK { near * 0.6 } else { near };
            if (!e.shown || behind) && e.v.len() > 0.6 && near > step.0 { step = (near, e.p, matches!(e.kind, CHARGER | WARDEN | DEMON | GUARD)) }
            let hunts = e.info < FORGET || beast(e.kind);
            if l < SENSE_RANGE && hunts && (behind || !e.shown && l < 4.0) && !e.wound && 1.0 - l / SENSE_RANGE > best.0 { best = (1.0 - l / SENSE_RANGE, d.norm()) }
        }
        let was = self.sense;
        if best.0 > 0.0 && self.pl.alive {
            self.sense_dir = best.1;
            self.sense = (self.sense + dt * 4.0).min(0.25 + 0.75 * best.0);
            if was <= 0.0 { self.emit(EV_SENSE, me, 0.0, V2::ZERO, best.0, 0.0) }
        } else { self.sense = (self.sense - dt * 1.6).max(0.0) }
        self.step_t -= dt;
        // Heard but not seen is a vague red patch too.
        if step.0 > 0.0 && self.step_t <= 0.0 { for k in 0..MAX_ENEMIES { let e = self.en[k]; if e.live && !e.shown && e.p == step.1 && e.mist < 0.5 { let off = self.rng.dir() * 0.7; let o = &mut self.en[k]; (o.mist, o.mist_p, o.mist_v, o.mist_r) = (0.5, e.p + off, V2::ZERO, 1.3) } } }
        if step.0 > 0.0 && self.step_t <= 0.0 { self.step_t = if step.2 { 0.44 } else { 0.31 }; self.emit(EV_STEP, step.1, 0.0, V2::ZERO, step.0, step.2 as u8 as f32) }
    }
    /// Remembers what has been in sight. Runs with the sight map.
    pub fn explore(&mut self) {
        if !self.portal.live { self.known = [true; CELLS]; self.view = [true; CELLS]; for c in self.cover.iter_mut() { (c.known, c.sight, c.look) = (true, true, 1.0) } return }
        self.view = self.seen;
        self.spread(self.pl.p, if self.range.on { 34.0 } else if self.site.on { 18.0 + self.me().far } else { 17.0 });
        for m in self.mates { if m.live && m.down <= 0.0 { self.view[Self::cell(m.p)] = true; self.spread(m.p, if matches!(m.job, crate::mate::J_SCOUT | crate::drive::J_PEEK) { 13.0 } else { 8.0 }) } }
        if self.recon.drone.live { let p = self.recon.drone.p; self.view[Self::cell(p)] = true; self.spread(p, 11.0) }
        for c in self.cells() { if self.view[c] { self.known[c] = true; self.last[c] = self.t } }
        for i in 0..self.top {
            let c = self.cover[i];
            if !c.live { continue }
            // Outdoors the lie of the land is known; furniture is not.
            if self.site.on && (c.wall() || c.door() || matches!(c.surf, Surf::Window | Surf::Fence) || self.place[Self::cell(c.p)] >= crate::level::OUTSIDE) { (self.cover[i].known, self.cover[i].sight) = (true, true); continue }
            self.cover[i].sight = false;
            // Any open cell along its sides will do.
            let (nx, ny) = ((c.hx * 2.0).ceil() as i32, (c.hy * 2.0).ceil() as i32);
            'look: for a in 0..=nx { for b in 0..=ny {
                if a != 0 && a != nx && b != 0 && b != ny { continue }
                let q = c.p + v2((a as f32 / nx as f32 * 2.0 - 1.0) * (c.hx + 0.6), (b as f32 / ny as f32 * 2.0 - 1.0) * (c.hy + 0.6));
                if q.x.abs() < self.hw && q.y.abs() < self.hh && self.view[Self::cell(q)] { (self.cover[i].known, self.cover[i].sight) = (true, true); break 'look }
            } }
        }
    }
}
