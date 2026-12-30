// The base on its guard: rounds the soldiers walk, how far a sound carries,
// telephones for those without a radio, and the alarm that tells everybody.

use crate::hunt::*;
use crate::math::*;
use crate::sim::*;

/// On the way to a telephone, or speaking into it.
pub const T_CALL: u8 = 19;
/// Notes to the player, sent as `EV_DOOR` beyond the computer's own.
pub const WT_ALERT: f32 = 30.0;
pub const WT_CLEAR: f32 = 31.0;
pub const WT_CUT: f32 = 32.0;
pub const WT_WALLS: f32 = 33.0;

/// What is called out, after those in `tactics`.
pub const SAY_CALL: u8 = 51;
pub const SAY_ALERT: u8 = 52;
pub const SAY_OVER: u8 = 53;
pub const SAY_FOUND: u8 = 54;
pub const SAY_NO: u8 = 55;

pub const MAX_PHONES: usize = 4;
pub const BEATS: usize = 8;
/// That many are laid out in a base; the compound has more.
const ROUNDS: usize = 4;
pub const STOPS: usize = 4;
/// Seconds a call takes, and how long the whole base looks for the player.
pub const CALL_TIME: f32 = 2.2;
pub const ALERT_TIME: f32 = 40.0;
/// What is left of a sound behind a wall.
const MUFFLED: f32 = 0.6;
const TICK: f32 = 0.4;
/// Those who go their own way instead of walking a round.
const ROAMS: u8 = 254;

#[derive(Clone, Copy)]
pub struct Phone { pub live: bool, pub p: V2, pub d: V2, pub at: V2 }
#[derive(Clone, Copy)]
pub struct Watch {
    pub phones: [Phone; MAX_PHONES],
    pub beats: [[V2; STOPS]; BEATS], pub beat_n: usize,
    /// Seconds the alarm still lasts, who is calling, how far the call has
    /// come, and seconds until somebody thinks of calling again.
    pub on: f32, pub caller: u16, pub call: f32, wait: f32,
    /// The last sound the player made: where, how far it carried, since when.
    pub heard: (V2, f32, f32),
    /// Seconds until somebody who said no can be asked again.
    pub no_t: f32,
}
const PHONE0: Phone = Phone { live: false, p: V2::ZERO, d: V2::ZERO, at: V2::ZERO };
pub const WATCH0: Watch = Watch { phones: [PHONE0; MAX_PHONES], beats: [[V2::ZERO; STOPS]; BEATS], beat_n: 0, on: 0.0, caller: 0, call: 0.0, wait: 0.0, heard: (V2::ZERO, 0.0, 9.0), no_t: 0.0 };

impl World {
    pub fn start_watch(&mut self) {
        self.watch = WATCH0;
        if !self.portal.live { return }
        if self.site.on { self.wire_site(); return }
        self.hang_phones();
        self.plan_beats();
    }

    // ---- rounds ------------------------------------------------------------

    /// Rounds of a few rooms each, none of them where the player comes in.
    fn plan_beats(&mut self) {
        let me = self.pl.p;
        let mut used = [false; crate::level::MAX_ROOMS];
        for (i, u) in used.iter_mut().enumerate() { *u = i >= self.plan.n || (self.plan.rooms[i].mid() - me).len() < 9.0 }
        while self.watch.beat_n < ROUNDS {
            let left = used.iter().filter(|u| !**u).count();
            if left < 2 { break }
            let first = { let k = self.rng.below(left); (0..used.len()).filter(|&i| !used[i]).nth(k).unwrap_or(0) };
            let mut stops = [V2::ZERO; STOPS];
            let mut at = self.plan.rooms[first].mid();
            let mut n = 0;
            while n < STOPS {
                let Some(r) = (0..used.len()).filter(|&i| !used[i]).min_by(|&a, &b| (self.plan.rooms[a].mid() - at).len2().total_cmp(&(self.plan.rooms[b].mid() - at).len2())) else { break };
                used[r] = true;
                at = self.plan.rooms[r].mid();
                stops[n] = self.open_near(at);
                n += 1;
            }
            // A short round goes back the way it came.
            for k in n..STOPS { stops[k] = stops[(k - n) % n.max(1)] }
            self.watch.beats[self.watch.beat_n] = stops;
            self.watch.beat_n += 1;
        }
    }
    /// The next stop of whoever walks a round. Two in three do, in pairs where
    /// there are enough of them.
    pub fn next_stop(&mut self, i: usize) -> Option<V2> {
        if self.watch.beat_n == 0 { return None }
        if self.en[i].beat == 255 {
            let p = self.en[i].p;
            let walkers = |w: &World, b: usize| w.en.iter().filter(|e| e.live && e.beat == b as u8).count();
            self.en[i].beat = ROAMS;
            if self.rng.f() < 0.67 {
                let b = (0..self.watch.beat_n).min_by_key(|&b| walkers(self, b) / 2 * 100 + self.watch.beats[b].iter().map(|q| (*q - p).len() as usize).min().unwrap_or(99)).unwrap_or(0);
                let stops = self.watch.beats[b];
                let leg = (0..STOPS).min_by(|&a, &c| (stops[a] - p).len2().total_cmp(&(stops[c] - p).len2())).unwrap_or(0);
                (self.en[i].beat, self.en[i].leg) = (b as u8, leg as u8);
            }
        }
        let e = &mut self.en[i];
        if e.beat as usize >= BEATS { return None }
        let stop = self.watch.beats[e.beat as usize][e.leg as usize % STOPS];
        e.leg = (e.leg + 1) % STOPS as u8;
        Some(stop)
    }

    // ---- sound -------------------------------------------------------------

    /// How far a sound of reach `r` carries from `p` toward `to`.
    pub fn carries(&self, p: V2, to: V2, r: f32) -> bool {
        let l = (to - p).len();
        l < r * MUFFLED || l < r && self.los(p, to, HIGH - 0.1, 0.0)
    }
    /// Keeps the player's own sounds, to show how far they went.
    pub fn made_noise(&mut self, p: V2, r: f32) {
        if (p - self.pl.p).len() > 0.5 || r < 3.0 { return }
        let h = &mut self.watch.heard;
        if h.2 > 0.5 || r > h.1 + 0.5 { *h = (p, r, 0.0) }
    }

    // ---- calling it in -----------------------------------------------------

    fn hang_phones(&mut self) {
        let on = [true; CELLS];
        let me = self.pl.p;
        let want = if self.range.on { 2 } else { (1 + self.plan.n / 4).min(MAX_PHONES) };
        let (mut n, mut tries) = (0, 0);
        while n < want && tries < 40 && self.plan.n > 2 {
            tries += 1;
            let k = 1 + self.rng.below(self.plan.n - 1);
            let r = self.plan.rooms[k];
            if (r.mid() - me).len() < 8.0 { continue }
            let Some((_, at, p, d)) = self.wall_spot(&r, &on) else { continue };
            if (at - self.term.at).len() < 2.0 && self.term.live || self.watch.phones[..n].iter().any(|q| (q.at - at).len() < 9.0) { continue }
            self.watch.phones[n] = Phone { live: true, p, d, at };
            n += 1;
        }
    }
    fn phone_for(&self, p: V2) -> Option<(usize, f32)> {
        (0..MAX_PHONES).filter(|&k| { let q = &self.watch.phones[k]; q.live && (q.at - self.pl.p).len() > 3.0 }).map(|k| (k, (self.watch.phones[k].at - p).len())).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// Somebody has seen the player and there is no radio among them: one runs
    /// for the telephone while the others fight.
    pub fn send_caller(&mut self) {
        self.watch.wait -= TICK;
        if self.watch.on > 0.0 || self.watch.wait > 0.0 { return }
        if self.by_id(self.watch.caller).is_some_and(|i| self.en[i].state == T_CALL) { return }
        self.watch.caller = 0;
        let knows = |e: &Enemy| e.live && e.foe && e.spawn <= 0.0 && human(e.kind) && e.info < 3.0 && !e.wound && e.state != T_GIVE;
        if !self.en.iter().any(|e| knows(e)) || self.en.iter().any(|e| knows(e) && e.radio) { return }
        let mut best = (18.0f32, usize::MAX, 0usize);
        for i in 0..MAX_ENEMIES {
            let e = &self.en[i];
            if !knows(e) || !matches!(e.kind, DRIFTER | SPLITTER | SPITTER | MORTAR) || e.fear > e.nerve * 0.7 || e.task != 0 || matches!(e.state, T_AIM | T_FIRE | T_SNEAK | T_STAB | crate::tactics::T_SHOVE) { continue }
            if let Some((k, l)) = self.phone_for(e.p) { if l < best.0 { best = (l, i, k) } }
        }
        if best.1 == usize::MAX { return }
        // Not everybody thinks of it at once.
        if self.rng.f() > 0.35 { self.watch.wait = 1.6; return }
        let e = &mut self.en[best.1];
        (e.state, e.n, e.t, e.way_t, e.role, e.task) = (T_CALL, best.2 as u8, 15.0, 0.0, 0, 0);
        let (p, id) = (e.p, e.id);
        (self.watch.caller, self.watch.call) = (id, 0.0);
        self.say(p, SAY_CALL);
        self.emit(EV_SHOUT, p, 1.2, V2::ZERO, 0.0, 0.0);
    }
    pub fn think_call(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let q = self.watch.phones[e.n as usize % MAX_PHONES];
        let near = (self.pl.p - e.p).len() < 2.6 && e.info < 1.0;
        if !q.live || e.t <= 0.0 || self.watch.caller != e.id || self.watch.on > 0.0 || (near || e.fear > e.nerve) && self.watch.call <= 0.0 {
            if self.watch.caller == e.id { self.watch.caller = 0; self.watch.wait = 5.0 }
            self.en[i].state = T_PICK;
            return V2::ZERO;
        }
        let d = q.at - e.p;
        if d.len() > 0.45 {
            let g = if d.len() < 1.0 { d.norm() } else { self.walk(i, q.at) };
            if g != V2::ZERO { self.en[i].face = e.face + wrap_angle(g.angle() - e.face).clamp(-9.0 * dt, 9.0 * dt) }
            return g * (STATS[e.kind as usize].speed * 1.3);
        }
        self.en[i].face = e.face + wrap_angle((-q.d).angle() - e.face).clamp(-9.0 * dt, 9.0 * dt);
        if self.watch.call <= 0.0 { self.emit(EV_RADIO, q.p, 1.2, V2::ZERO, 0.0, 0.0) }
        self.watch.call += dt / (1.0 + self.load.c(crate::perks::JAMMER));
        if self.watch.call >= CALL_TIME {
            self.watch.caller = 0;
            self.en[i].state = T_PICK;
            self.raise(e.last, true);
        }
        V2::ZERO
    }
    /// Now the whole base knows, and roughly where.
    pub fn raise(&mut self, at: V2, tell: bool) {
        // A radio reaches the big house, a computer only as far as its wire.
        if self.site.on { if tell || !self.site.cut[2] { self.word(at) } else { self.noise(at, 10.0) } return }
        let fresh = self.watch.on <= 0.0;
        self.watch.on = ALERT_TIME;
        if fresh && tell { self.emit(EV_DOOR, at, 1.0, V2::ZERO, WT_ALERT, 0.0) }
        let mut said = !fresh;
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || !human(e.kind) || stays(e.kind) && e.kind != GUARD || e.state == T_GIVE || e.info < FIGHT { continue }
            let miss = self.rng.dir() * self.rng.range(0.5, 3.5);
            let late = self.rng.range(0.4, 1.8);
            let o = &mut self.en[i];
            (o.ear_t, o.ear_p, o.ear_by) = (late, at + miss, HEARD_NOISE);
            if !said && !e.shown { said = true; self.say(e.p, SAY_ALERT) }
        }
    }

    pub fn step_watch(&mut self, dt: f32) {
        self.watch.heard.2 += dt;
        self.watch.no_t = (self.watch.no_t - dt).max(0.0);
        if self.watch.on > 0.0 {
            self.watch.on -= dt;
            // It does not end while they are fighting.
            if self.watch.on <= 0.0 {
                if self.alarm().0 == 2 { self.watch.on = 6.0; return }
                (self.watch.on, self.watch.wait) = (0.0, 8.0);
                self.emit(EV_DOOR, self.pl.p, 1.0, V2::ZERO, WT_CLEAR, 0.0);
                if let Some(e) = self.en.iter().find(|e| e.live && human(e.kind) && !stays(e.kind)) { let p = e.p; self.say(p, SAY_OVER) }
            }
        }
    }

    // ---- what the player can do about it -----------------------------------

    pub fn at_phone(&self) -> Option<usize> {
        if !self.pl.alive { return None }
        (0..MAX_PHONES).find(|&k| { let q = &self.watch.phones[k]; q.live && (q.at - self.pl.p).len() < 1.15 })
    }
    /// Cut, or shot to pieces.
    pub fn cut_phone(&mut self, k: usize, loud: bool) {
        self.watch.phones[k].live = false;
        let p = self.watch.phones[k].p;
        if loud { self.emit(EV_SHATTER, p, 1.1, V2::ZERO, 0.0, 0.0) } else { self.emit(EV_DOOR, p, 1.0, V2::ZERO, WT_CUT, 0.0) }
    }
    pub fn hit_phone(&mut self, p: V2) {
        if let Some(k) = (0..MAX_PHONES).find(|&k| { let q = &self.watch.phones[k]; q.live && (q.p - p).len() < 0.42 }) { self.cut_phone(k, true) }
    }

    /// The chance that somebody comes along: for certain while they know
    /// nothing or cannot care, otherwise it takes persuasion.
    pub fn odds(&self, e: &Enemy) -> f32 {
        if e.info > FIGHT || e.wound || e.stun > 0.0 || e.fear > e.nerve { return 1.0 }
        let alone = !self.en.iter().any(|o| o.live && o.id != e.id && human(o.kind) && o.state != T_GIVE && (o.p - e.p).len() < 7.0);
        let k = 0.3 + 0.2 * self.load.c(crate::perks::TONGUE) + if alone { 0.15 } else { 0.0 } + if e.hp < e.max_hp * 0.6 { 0.15 } else { 0.0 } - if matches!(e.kind, WARDEN | GUARD) || e.elite { 0.25 } else { 0.0 };
        k.clamp(0.05, 0.95)
    }
}
