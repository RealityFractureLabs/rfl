// Orders and trades: who covers and who moves up, who goes looking when it is
// quiet, who fetches the crates, who heals, and what the beasts do.
use crate::knobs::*;
use crate::hunt::*;
use crate::math::*;
use crate::sim::*;

pub const R_NONE: u8 = 0;
/// Holds a place and shoots at where the player is or was.
pub const R_COVER: u8 = 1;
/// Moves up on its own side of the player.
pub const R_PUSH: u8 = 2;
/// The commando who leaves the portal to go hunting.
pub const R_HUNT: u8 = 3;
/// Goes round and comes from behind, with a knife.
pub const R_SNEAK: u8 = 4;

const TICK: f32 = 0.4;
/// Cover and move change places this often.
const BOUND: f32 = 3.2;

#[derive(Clone, Copy)]
pub struct Squad { pub t: f32, pub phase: usize, pub bound: f32, pub idle: f32, pub flush: f32, pub stalk: f32, pub sneak: f32,
    /// Seconds until the next plan, how long this one still holds, the side the
    /// covering fire comes from, and what is still to be said, by whom, when.
    pub plan: f32, pub hold: f32, pub base: f32, pub talk: [(f32, u16, u8); 5] }
pub const SQUAD0: Squad = Squad { t: 0.0, phase: 0, bound: 0.0, idle: 0.0, flush: 5.0, stalk: 0.0, sneak: 4.0, plan: 1.5, hold: 0.0, base: 0.0, talk: [(-1.0, 0, 0); 5] };

/// Parts in a plan.
pub const TASK_COVER: u8 = 1;
pub const TASK_LEFT: u8 = 2;
pub const TASK_RIGHT: u8 = 3;
/// Calls that name the room the player is in: this plus the room's kind.
pub const SAY_WHERE: u8 = 32;

/// The imp's own state while it winds up a throw.
pub const C_CAST: u8 = 14;

impl World {
    pub fn orders(&mut self, dt: f32) {
        self.squad.t -= dt;
        if self.squad.t > 0.0 || !self.portal.live || self.cleared || self.lab { return }
        self.squad.t = TICK;
        self.team();
        self.think_squad();
        self.send_sneak();
        if self.site.on { self.site_calls(); return }
        self.warn_guards();
        self.send_hunter();
        self.send_search();
        self.send_caller();
        self.send_carriers();
        self.fortify();
    }

    /// Everyone who knows about the player gets a side to come from. Half of
    /// them keep the player's head down while the other half moves, in turns.
    fn team(&mut self) {
        let mut who = [0usize; MAX_ENEMIES];
        let mut n = 0;
        let mut fresh = (99.0f32, V2::ZERO);
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || !human(e.kind) || (stays(e.kind) && e.role != R_HUNT) || matches!(e.state, T_SNEAK | T_STAB | T_GIVE | crate::tactics::T_SHOVE | crate::watch::T_CALL | crate::site::T_UP | crate::wits::T_DRAG) { continue }
            if e.spawn > 0.0 || e.wound || e.state == T_FETCH || e.info > 12.0 { if e.role != R_HUNT { self.en[i].role = R_NONE } continue }
            if e.info < fresh.0 { fresh = (e.info, e.last) }
            who[n] = i;
            n += 1;
        }
        self.squad.bound -= TICK;
        self.squad.flush -= TICK;
        self.squad.plan -= TICK;
        self.squad.hold -= TICK;
        if self.squad.hold <= 0.0 { for e in self.en.iter_mut() { e.task = 0 } }
        for k in 0..5 {
            let (t, id, what) = self.squad.talk[k];
            if t <= 0.0 { continue }
            self.squad.talk[k].0 = t - TICK;
            if t > TICK { continue }
            // Whoever is dead or hurt by now says nothing.
            if let Some(p) = self.en.iter().find(|e| e.live && e.id == id && !e.wound).map(|e| e.p) { self.say(p, what); self.emit(EV_ORDER, p, 1.2, V2::ZERO, 0.0, 2.0) }
        }
        if n == 0 { return }
        if !on(TACTICS) { for &i in &who[..n] { self.en[i].role = R_NONE } return }
        if n >= 3 && on(TACTICS) && self.wave >= 2 && fresh.0 < 2.5 && self.squad.plan <= 0.0 { self.plan_attack(&who[..n], fresh.1) }
        let at = fresh.1;
        let bearing = |w: &World, i: usize| (w.en[i].p - at).angle();
        for a in 1..n { let mut b = a; while b > 0 && bearing(self, who[b]) < bearing(self, who[b - 1]) { who.swap(b, b - 1); b -= 1 } }
        let turn = self.squad.bound <= 0.0;
        if turn { self.squad.bound = BOUND; self.squad.phase ^= 1 }
        // Two make a crossfire, five close the ring.
        let arc = (n as f32 * 1.35).min(6.28319);
        let mid = { let mut s = V2::ZERO; for &i in &who[..n] { s += (self.en[i].p - at).norm() } s.angle() };
        let from = if arc > 6.2 { bearing(self, who[0]) } else { mid - arc * 0.5 + arc / n as f32 * 0.5 };
        let (mut said, mut asked) = (false, false);
        for k in 0..n {
            let i = who[k];
            let e = self.en[i];
            let push = if n == 1 { e.info > 2.5 / self.fury(&e) } else { (k + self.squad.phase) % 2 == 1 || self.fury(&e) > 1.7 };
            let slot = from + arc * k as f32 / n as f32;
            let (push, slot) = match e.task { TASK_COVER => (false, self.squad.base), TASK_LEFT => (true, self.squad.base + 1.75), TASK_RIGHT => (true, self.squad.base - 1.75), _ => (push, slot) };
            let o = &mut self.en[i];
            o.slot = slot;
            if e.kind != GUARD { o.role = if push { R_PUSH } else if n > 1 { R_COVER } else { R_NONE } }
            if !turn || n < 2 { continue }
            if push {
                // Off, while the others shoot.
                if e.state == T_HIDE && (e.p - at).len() > 5.0 { o.state = T_PICK; o.fear *= 0.5; o.cd = o.cd.max(0.8) }
                if !asked && e.info < 8.0 { asked = true; self.say(e.p, 0) }
            } else if e.state == T_HIDE {
                o.cd = o.cd.min(0.2);
                o.t = o.t.min(0.1);
                if !said { said = true; self.say(e.p, 1); self.emit(EV_ORDER, e.p, 1.2, V2::ZERO, e.kind as f32, 0.0) }
            }
        }
        self.go_in(&who[..n], at, fresh.0);
        // Nobody can see the player, but everybody knows where they went to
        // ground: a grenade gets them out.
        if self.squad.flush <= 0.0 && self.wave >= 3 && fresh.0 > 1.8 && fresh.0 < 11.0 {
            let near = who[..n].iter().copied().find(|&i| { let e = &self.en[i]; let l = (e.p - at).len(); l > 4.0 && l < 10.0 && self.los(e.p, at, HIGH - 0.1, 0.0) && !matches!(e.kind, CHARGER | WARDEN) && !matches!(e.state, T_AIM | T_FIRE) });
            if let Some(i) = near {
                self.squad.flush = 9.0;
                let miss = self.rng.dir() * 0.7;
                let to = self.lob_clamp(at + miss);
                let from = self.en[i].p;
                self.throw(from, 0.9, to, 1.3 + 0.7 * (self.patience() - 1.0), 1.9, 16.0, OWN_ENEMY, 0, false);
                self.emit(EV_LOB, from, 0.9, to, 1.0, 0.0);
                self.say(from, 2);
                self.emit(EV_ORDER, from, 1.2, V2::ZERO, self.en[i].kind as f32, 1.0);
            }
        }
    }

    /// Whoever sees the player says where, and everybody gets a part: some keep
    /// firing, some go left and some right, and each says so.
    fn plan_attack(&mut self, who: &[usize], at: V2) {
        let far = |w: &World, i: usize| w.en[i].info + if matches!(w.en[i].kind, SPITTER | MORTAR) || w.en[i].arm == 1 { -1.0 } else { 0.0 };
        let Some(&boss) = who.iter().min_by(|&&a, &&b| far(self, a).total_cmp(&far(self, b))) else { return };
        let base = (self.en[boss].p - at).angle();
        let mut rest = [(0.0f32, 0usize); MAX_ENEMIES];
        let mut n = 0;
        for &i in who { if i != boss && self.en[i].kind != GUARD { rest[n] = (wrap_angle((self.en[i].p - at).angle() - base), i); n += 1 } }
        if n < 2 { return }
        rest[..n].sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        self.squad.plan = 19.0;
        self.squad.hold = 11.0;
        self.squad.base = base;
        self.wits.lead = self.en[boss].id;
        self.en[boss].task = TASK_COVER;
        for k in 0..n {
            let t = if n >= 4 && k == n / 2 { TASK_COVER } else if k * 2 < n { TASK_LEFT } else { TASK_RIGHT };
            let e = &mut self.en[rest[k].1];
            e.task = t;
            if t != TASK_COVER && e.state == T_HIDE { e.state = T_PICK; e.fear *= 0.5 }
        }
        let place = self.place[Self::cell(at)].min(11);
        let id = |w: &World, i: usize| w.en[i].id;
        let (a, l, r) = (id(self, boss), id(self, rest[0].1), id(self, rest[n - 1].1));
        self.squad.talk = [(0.1, a, SAY_WHERE + place.min(crate::level::OUTSIDE)), (1.3, a, 7), (2.1, l, 8), (2.9, r, 9), (3.7, a, 10)];
        self.screen(who, at, base);
    }

    /// A call that hangs in the air for a moment. The same one is not repeated
    /// while it does.
    pub fn say(&mut self, p: V2, what: u8) {
        if !self.portal.live || self.says.iter().any(|q| q.2 > -1.5 && q.1 == what) { return }
        if let Some(q) = self.says.iter_mut().min_by(|a, b| a.2.total_cmp(&b.2)) { *q = (p, what, if what >= crate::mate::SAY_CLUE && what < SAY_WHERE { 3.4 } else if what >= 7 { 1.9 } else { 1.3 }) }
    }

    /// While the others keep the player busy, one goes round unseen.
    fn send_sneak(&mut self) {
        self.squad.sneak -= TICK;
        if self.squad.sneak > 0.0 || self.en.iter().any(|e| e.live && matches!(e.state, T_SNEAK | T_STAB)) { return }
        let me = self.pl.p;
        let fit = |e: &Enemy| e.live && e.foe && e.spawn <= 0.0 && matches!(e.kind, DRIFTER | SPLITTER) && !e.wound && !e.shown && e.info < 14.0 && e.post.is_none() && e.fear < e.nerve * 0.6 && !matches!(e.state, T_FETCH | T_AIM | T_FIRE | crate::watch::T_CALL);
        let Some(i) = (0..MAX_ENEMIES).filter(|&i| { let e = &self.en[i]; let l = (e.p - me).len(); fit(e) && l > 3.5 && l < 17.0 }).min_by(|&a, &b| (self.en[a].p - me).len2().total_cmp(&(self.en[b].p - me).len2())) else { return };
        let Some(boss) = (0..MAX_ENEMIES).find(|&j| { let o = &self.en[j]; j != i && o.live && human(o.kind) && o.info < 14.0 && !o.wound }) else { return };
        self.squad.sneak = (16.0 - self.wave as f32 * 0.5).max(8.0);
        let e = &mut self.en[i];
        (e.state, e.role, e.t, e.way_t) = (T_SNEAK, R_SNEAK, 26.0, 0.0);
        let p = self.en[boss].p;
        self.say(p, 5);
    }
    /// Never where the player looks, slower and softer the nearer. Seen, it
    /// gives up and fights like the others.
    pub fn think_sneak(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let me = self.pl.p;
        let d = me - e.p;
        let (l, dir) = (d.len(), d.norm());
        let clear = self.sight(e.p, me, CHEST, 0.05);
        // Far off, a glimpse of somebody changes nothing: they go on round.
        let caught = clear && l < 6.5 && (-dir).dot(self.pl.face) > 0.55;
        let done = |o: &mut Enemy, cd: f32| { (o.state, o.role, o.cd) = (T_PICK, R_NONE, cd) };
        self.en[i].info = e.info.min(4.0);
        if e.fear > e.nerve || (caught && e.state == T_SNEAK) || e.t < -4.0 || (e.state == T_SNEAK && e.t <= 0.0) { done(&mut self.en[i], 0.35); return V2::ZERO }
        self.en[i].face = e.face + wrap_angle(dir.angle() - e.face).clamp(-8.0 * dt, 8.0 * dt);
        if e.state == T_STAB {
            if e.t > 0.0 { return dir * 1.2 }
            self.emit(EV_KNIFE, e.p + dir * 0.6, 0.9, dir, 0.0, 0.0);
            self.en[i].v = dir * 6.0;
            done(&mut self.en[i], 1.2);
            if l < 1.75 && clear && self.pl.z < 0.8 && self.pl.dash_t <= 0.0 { self.by = BY_KNIFE; self.hurt_player(1, dir) }
            return V2::ZERO;
        }
        if l < 1.7 && clear {
            // The blade comes out: the last moment to turn round or dash.
            (self.en[i].state, self.en[i].t) = (T_STAB, 0.5);
            self.emit(EV_SENSE, me, 0.0, V2::ZERO, 1.0, 1.0);
            return V2::ZERO;
        }
        // Until it is close, it knows only where they were.
        let to = if clear || l < 7.0 { me } else { e.last };
        if (to - e.p).len() < 0.8 && !clear { done(&mut self.en[i], 0.3); return V2::ZERO }
        let g = if l < 3.0 && clear { dir } else { self.walk(i, to) };
        g * (STATS[e.kind as usize].speed * if l < 6.0 { 0.72 } else { 1.05 })
    }

    /// Trouble anywhere in the base reaches the commandos at once: they all
    /// carry radios and turn to face it.
    fn warn_guards(&mut self) {
        let fresh = self.en.iter().filter(|e| e.live && e.foe && human(e.kind) && e.info < FORGET).min_by(|a, b| a.info.total_cmp(&b.info)).map(|e| (e.info, e.last));
        let Some((t, at)) = fresh else { return };
        for e in self.en.iter_mut().filter(|e| e.live && e.foe && e.kind == GUARD && e.role != R_HUNT && e.info > t.max(FIGHT + 0.1) + 1.0) { e.info = t.max(FIGHT + 0.1); e.last = at }
    }

    /// With the player close to the portal, a commando goes out to meet them
    /// while the others hold.
    fn send_hunter(&mut self) {
        self.squad.stalk -= TICK;
        let c = self.portal.p;
        let me = self.pl.p;
        let guards = |w: &World| w.en.iter().filter(|e| e.live && e.kind == GUARD && !e.wound).count();
        let out = self.en.iter().filter(|e| e.live && e.kind == GUARD && e.role == R_HUNT).count();
        let known = self.en.iter().any(|e| e.live && e.kind == GUARD && e.info < FORGET) || (self.alarm().0 > 0 && (me - c).len() < 18.0) || (me - c).len() < 9.0;
        let n = guards(self);
        let want = if n >= 4 { 2 } else if n >= 2 { 1 } else { 0 };
        if !known || out >= want || self.squad.stalk > 0.0 { return }
        let Some(i) = (0..MAX_ENEMIES).filter(|&i| { let e = &self.en[i]; e.live && e.kind == GUARD && e.role != R_HUNT && !e.wound }).min_by(|&a, &b| (self.en[a].p - me).len2().total_cmp(&(self.en[b].p - me).len2())) else { return };
        self.squad.stalk = 5.0;
        let miss = self.rng.dir() * self.rng.range(0.5, 2.5);
        let e = &mut self.en[i];
        e.role = R_HUNT;
        e.slot = (e.p - me).angle();
        if e.info > FIGHT { e.info = FIGHT + 0.1; e.last = me + miss; e.state = T_SEEK; e.goal = e.p; e.n = 0; e.t = 0.0 }
        let p = e.p;
        self.emit(EV_GROWL, p, 1.2, V2::ZERO, 0.0, 0.0);
    }

    /// Too quiet: somebody is sent to look roughly where the player would be.
    fn send_search(&mut self) {
        if self.alarm().0 > 0 { self.squad.idle = 0.0; return }
        self.squad.idle += TICK;
        if self.squad.idle < 9.0 { return }
        self.squad.idle = 0.0;
        let me = self.pl.p;
        for k in 0..2 + self.wave as usize / 5 {
            let Some(i) = (0..MAX_ENEMIES).filter(|&i| { let e = &self.en[i]; e.live && human(e.kind) && !stays(e.kind) && !e.wound && e.ear_t <= 0.0 && e.info > FORGET && e.state != T_FETCH }).min_by(|&a, &b| (self.en[a].p - me).len2().total_cmp(&(self.en[b].p - me).len2())) else { return };
            let miss = self.rng.dir() * self.rng.range(1.5, 5.0);
            let e = &mut self.en[i];
            e.ear_t = 0.3 + 0.3 * k as f32;
            e.ear_p = me + miss;
            e.ear_by = HEARD_RADIO;
        }
    }

    // ---- gear --------------------------------------------------------------

    /// A crate of better guns drops out of the portal.
    pub fn deliver(&mut self) {
        self.portal.gear += 1;
        self.portal.flash = 0.4;
        if self.cover.iter().filter(|c| c.live && c.surf == Surf::Gear).count() >= 3 { return }
        for _ in 0..16 {
            let p = self.portal.p + self.rng.dir() * self.rng.range(1.9, 2.7);
            if self.wall[Self::cell(p)] || (p - self.pl.p).len() < 1.2 || self.en.iter().any(|e| e.live && (e.p - p).len() < 0.95) { continue }
            let before = self.shut_in();
            let Some(k) = self.cover.iter().position(|c| !c.live) else { return };
            self.cover[k] = Cover { live: true, p, hx: 0.42, hy: 0.42, h: LOW, surf: Surf::Gear, hp: 10, ..C0 };
            if self.shut_in() > before { self.cover[k].live = false; continue }
            self.grid_t = 0.0;
            self.emit(EV_GEAR, p, 0.5, V2::ZERO, 0.0, 0.0);
            return;
        }
    }
    fn send_carriers(&mut self) {
        for k in 0..MAX_COVER {
            let c = self.cover[k];
            if !c.live || c.surf != Surf::Gear || self.en.iter().any(|e| e.live && e.state == T_FETCH && (e.goal - c.p).len() < 0.5) { continue }
            let free = |e: &Enemy| e.live && human(e.kind) && !matches!(e.kind, CHARGER | MEDIC | PRIEST | ENGINEER | SPITTER) && e.role != R_HUNT && e.arm == 0 && !e.wound && e.info > 3.0 && e.spawn <= 0.0;
            let Some(i) = (0..MAX_ENEMIES).filter(|&i| free(&self.en[i])).min_by(|&a, &b| (self.en[a].p - c.p).len2().total_cmp(&(self.en[b].p - c.p).len2())) else { return };
            let e = &mut self.en[i];
            e.state = T_FETCH;
            e.goal = c.p;
            e.n = 0;
        }
    }
    pub fn think_fetch(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        if e.n == 2 {
            // Carrying the heavy one to where it covers the doors.
            let d = e.goal - e.p;
            if d.len() > 0.9 && e.t > -9.0 {
                let g = if d.len() < 1.6 { d.norm() } else { self.walk(i, e.goal) };
                if g != V2::ZERO { self.en[i].face = e.face + wrap_angle(g.angle() - e.face).clamp(-6.0 * dt, 6.0 * dt) }
                return g * (STATS[e.kind as usize].speed * 0.6);
            }
            let p = if d.len() > 0.9 { e.p } else { e.goal };
            self.en[i].state = T_SEEK;
            self.en[i].n = 0;
            self.en[i].goal = e.p;
            self.emit(EV_GEAR, p, 0.6, V2::ZERO, 1.0, 0.0);
            self.spawn(TURRET, false, Some(p));
            return V2::ZERO;
        }
        let Some(k) = (0..MAX_COVER).find(|&k| { let c = &self.cover[k]; c.live && c.surf == Surf::Gear && (c.p - e.goal).len() < 0.1 }) else { self.en[i].state = T_SEEK; self.en[i].goal = e.p; return V2::ZERO };
        let d = e.goal - e.p;
        self.en[i].face = e.face + wrap_angle(d.angle() - e.face).clamp(-6.0 * dt, 6.0 * dt);
        if d.len() > 1.25 {
            let near = self.open_near(e.goal);
            let g = if d.len() < 2.2 { d.norm() } else { self.walk(i, near) };
            return g * (STATS[e.kind as usize].speed * 0.95);
        }
        if e.n == 0 { self.en[i].n = 1; self.en[i].t = 1.4; return V2::ZERO }
        if e.t > 0.0 { return V2::ZERO }
        self.cover[k].live = false;
        self.grid_t = 0.0;
        self.emit(EV_GEAR, e.goal, 0.6, V2::ZERO, 1.0, 0.0);
        self.en[i].state = T_SEEK;
        self.en[i].goal = e.p;
        self.squad.phase += 2;
        if self.wave >= 2 && self.squad.phase / 2 % 3 == 2 && self.en.iter().filter(|e| e.live && e.kind == TURRET).count() < 2 {
            let spot = self.turret_spot();
            let e = &mut self.en[i];
            (e.state, e.goal, e.n, e.t) = (T_FETCH, spot, 2, 0.0);
        } else {
            // One for the finder, one for whoever stands next to them.
            let mate = (0..MAX_ENEMIES).find(|&j| { let o = &self.en[j]; j != i && o.live && o.arm == 0 && matches!(o.kind, DRIFTER | SPLITTER | GUARD) && (o.p - e.p).len() < 5.0 });
            for j in [Some(i), mate].into_iter().flatten() { let o = &mut self.en[j]; o.arm = 1; o.max_hp *= 1.25; o.hp = o.max_hp }
        }
        V2::ZERO
    }

    // ---- the wounded -------------------------------------------------------

    pub fn wounded(&mut self, i: usize) {
        let e = self.en[i];
        self.en[i].wound = true;
        self.en[i].state = T_HURT;
        self.en[i].blind = false;
        self.en[i].t = 0.0;
        self.en[i].n = 0;
        self.en[i].drip = 0.0;
        // Some can't walk on their own: somebody has to come for them.
        self.en[i].down = e.foe && (self.wave >= 2 || self.site.on) && !matches!(e.kind, CHARGER | WARDEN) && self.rng.f() < 0.45;
        // Some leave something behind for whoever follows the blood.
        if self.wave >= 3 && self.rng.f() < 0.25 && !self.range.on { self.lay_mine(e.p) }
        self.say(e.p, 6);
        let mut best = (24.0f32, None);
        for &p in &self.plan.beds[..self.plan.bed_n] { let l = (p - e.p).len(); if l < best.0 && !self.en.iter().any(|o| o.live && o.wound && o.id != e.id && (o.goal - p).len() < 0.5) { best = (l, Some(p)) } }
        for o in self.en.iter().filter(|o| o.live && o.kind == MEDIC && o.id != e.id) { let l = (o.p - e.p).len(); if l < best.0 { best = (l, Some(o.p)) } }
        match best.1 {
            Some(p) if e.kind != MEDIC => self.en[i].goal = p,
            // Nobody to go to: out of sight, and a bandage.
            _ => { if !self.pick_cover(i, true) { self.en[i].goal = e.p } self.en[i].n = 1 }
        }
    }
    pub fn think_wounded(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        self.en[i].state = T_HURT;
        self.en[i].drip -= dt;
        if self.en[i].drip <= 0.0 && e.v.len() > 0.5 { self.en[i].drip = 0.3; self.emit(EV_DRIP, e.p, 0.1, V2::ZERO, e.kind as f32, 0.0) }
        let to = self.pl.p - e.p;
        // Cornered, or patched up well enough.
        let corner = to.len() < 3.0 && e.t < -1.5 && self.los(e.p, self.pl.p, 0.6, 0.0);
        if e.hp >= e.max_hp * if e.n == 1 { 0.7 } else { 0.9 } || corner {
            let o = &mut self.en[i];
            o.wound = false;
            o.down = false;
            o.mended = true;
            o.state = T_PICK;
            o.fear = 0.0;
            return V2::ZERO;
        }
        // Too far for a hurt leg: sit down where they are.
        if e.t < -14.0 && e.n == 0 { self.en[i].n = 1; self.en[i].goal = e.p }
        if (e.goal - e.p).len() > 0.6 {
            // In somebody's hands: they do the walking.
            if e.held > 0.0 { return e.v }
            let d = self.walk(i, e.goal);
            if d != V2::ZERO { self.en[i].face = e.face + wrap_angle(d.angle() - e.face).clamp(-8.0 * dt, 8.0 * dt) }
            if e.down { return d * (STATS[e.kind as usize].speed * 0.2) }
            let limp = 0.75 + 0.3 * (self.t * 11.0 + e.wob).sin();
            return d * (STATS[e.kind as usize].speed * limp);
        }
        self.mend(i, if e.n == 1 { 0.1 } else { 0.2 } * e.max_hp * dt, dt);
        V2::ZERO
    }
    fn mend(&mut self, i: usize, hp: f32, dt: f32) {
        let e = self.en[i];
        self.en[i].hp = (e.hp + hp).min(e.max_hp);
        if self.rng.f() < dt * 2.2 { self.emit(EV_MEND, e.p, 0.8, V2::ZERO, e.kind as f32, 0.0) }
    }
    /// Medics run to the wounded. Priests chant: it mends and steadies everyone
    /// near, and they curse whoever they see.
    pub fn think_healer(&mut self, i: usize, dt: f32) -> V2 {
        if let Some(v) = self.tend(i, dt) { return v }
        let e = self.en[i];
        let speed = STATS[e.kind as usize].speed;
        let to = self.pl.p - e.p;
        let sees = to.len() < 11.0 && self.sight(e.p, self.pl.p, self.eye(), 0.05);
        let near = |w: &World, r: f32| (0..MAX_ENEMIES).filter(|&j| { let o = &w.en[j]; j != i && o.live && human(o.kind) && o.wound && (o.p - e.p).len() < r }).min_by(|&a, &b| (w.en[a].p - e.p).len2().total_cmp(&(w.en[b].p - e.p).len2()));
        let mut post = if self.plan.bed_n > 0 { self.plan.beds[0] } else { self.portal.p };
        if e.kind == PRIEST {
            post = self.portal.p + (self.plan.way * -2.6).rot((e.wob - 3.1) * 0.35);
            if self.en[i].t <= 0.0 {
                self.en[i].t = 1.0;
                let mut any = false;
                for j in 0..MAX_ENEMIES {
                    let o = self.en[j];
                    if j == i || !o.live || !human(o.kind) || (o.p - e.p).len() > 5.5 { continue }
                    self.en[j].fear *= 0.4;
                    if o.hp < o.max_hp { any = true; self.en[j].hp = (o.hp + o.max_hp * 0.08).min(o.max_hp) }
                }
                if any || self.rng.f() < 0.25 { self.emit(EV_CHANT, e.p, 0.8, V2::ZERO, any as u8 as f32, 0.0) }
            }
            if sees && e.info < FIGHT {
                self.en[i].face = to.angle();
                if self.en[i].cd <= 0.0 {
                    self.en[i].cd = 3.2;
                    for k in -1..=1 { let d = to.norm().rot(k as f32 * 0.22); self.orb(e.p + d * 0.6, d * 7.0, 0, CHEST, 2, e.side) }
                    self.emit(EV_CHANT, e.p, 0.9, V2::ZERO, 2.0, 0.0);
                }
                return if to.len() < 5.0 { -to.norm() * speed } else { V2::ZERO };
            }
        } else if let Some(j) = near(self, 22.0) {
            let o = self.en[j];
            let d = o.p - e.p;
            if d.len() < 1.35 { self.en[i].face = d.angle(); self.mend(j, 0.3 * o.max_hp * dt, dt); return V2::ZERO }
            let g = self.walk(i, o.p);
            if g != V2::ZERO { self.en[i].face = g.angle() }
            return g * (speed * 1.15);
        } else if sees && to.len() < 6.0 {
            // No soldier: gets out of the way.
            if e.state != T_RUN || e.t <= 0.0 { if self.pick_cover(i, true) { self.en[i].state = T_RUN; self.en[i].t = 2.5 } }
            post = self.en[i].goal;
        }
        let post = if self.wall[Self::cell(post)] { self.open_near(post) } else { post };
        if (post - e.p).len() < 0.7 { self.en[i].face += (self.t + e.wob).sin() * dt; return V2::ZERO }
        let g = self.walk(i, post);
        if g != V2::ZERO { self.en[i].face = e.face + wrap_angle(g.angle() - e.face).clamp(-7.0 * dt, 7.0 * dt) }
        g * (speed * 0.8)
    }

    // ---- the mounted laser and the beasts ----------------------------------

    /// The doors that can be seen from here.
    pub fn watched(&self, p: V2) -> ([V2; 8], usize) {
        let (mut out, mut n) = ([V2::ZERO; 8], 0);
        for c in self.cover[..self.top].iter().filter(|c| c.live && c.door()) {
            let d = p - c.p;
            // The near face of the door, for the door itself is in the way.
            let q = c.p + if c.hx < c.hy { v2(0.45 * d.x.signum(), 0.0) } else { v2(0.0, 0.45 * d.y.signum()) };
            let square = if c.hx < c.hy { d.x.abs() } else { d.y.abs() };
            if n < 8 && square > 0.8 && d.len() < 15.0 && self.los(p, q, CHEST, 0.0) { out[n] = c.p; n += 1 }
        }
        (out, n)
    }
    /// Where a mounted laser covers the most doors, a good way off them.
    fn turret_spot(&mut self) -> V2 {
        let mut best = (-1.0f32, self.portal.p - self.plan.way * 2.0);
        for _ in 0..40 {
            let p = Self::centre(Self::cell(self.portal.p + self.rng.dir() * self.rng.range(1.8, 5.5)));
            if self.wall[Self::cell(p)] || !self.los(p, self.portal.p, HIGH - 0.1, 0.0) || self.cover.iter().any(|c| c.live && (c.p.x - p.x).abs() < c.hx + 0.7 && (c.p.y - p.y).abs() < c.hy + 0.7) { continue }
            let (door, n) = self.watched(p);
            let other = self.en.iter().filter(|e| e.live && e.kind == TURRET).map(|e| (e.p - p).len()).fold(9.0, f32::min);
            let gap = door[..n].iter().map(|d| (*d - p).len()).fold(9.0, f32::min);
            let score = n as f32 * 2.0 + gap.min(5.0) * 0.4 + other.min(5.0) * 0.4;
            if score > best.0 { best = (score, p) }
        }
        best.1
    }

    pub fn think_turret(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let foe = self.prey(&e);
        let to = foe - e.p;
        let sees = to.len() < 16.0 && self.sight(e.p, foe, if e.prey { CHEST } else { self.eye() }, 0.0);
        // Nobody in sight: it points at a door they may come through, the one
        // nearest to where they were last known to be, or each in its turn.
        if e.info >= FIGHT && matches!(e.state, T_SEEK | T_PICK) && e.way_t <= 0.0 {
            let (door, n) = self.watched(e.p);
            if n > 0 {
                let k = if e.info < 25.0 { (0..n).min_by(|&a, &b| (door[a] - e.last).len2().total_cmp(&(door[b] - e.last).len2())).unwrap_or(0) } else { e.n as usize % n };
                self.en[i].goal = door[k];
                self.en[i].n = (k + 1) as u8;
            } else { self.en[i].goal = e.p - self.plan.way * 6.0 }
            self.en[i].way_t = 4.0;
        }
        let want = if e.info < FIGHT { to.angle() } else if matches!(e.state, T_AIM | T_FIRE) { e.face } else { (self.en[i].goal - e.p).angle() };
        // Heavy to swing round: run past it.
        let rate = if matches!(e.state, T_AIM | T_FIRE) { 0.55 } else { 1.5 } * dt;
        self.en[i].face = e.face + wrap_angle(want - e.face).clamp(-rate, rate);
        self.en[i].aim = from_angle(self.en[i].face);
        match e.state {
            T_AIM => if self.en[i].t <= 0.0 { self.en[i].state = T_FIRE; self.en[i].burst = 6; self.en[i].t = 0.0 },
            T_FIRE => if self.en[i].t <= 0.0 {
                if e.burst == 0 { self.en[i].state = T_PICK; self.en[i].cd = 2.2; return V2::ZERO }
                self.en[i].burst -= 1;
                self.en[i].t = 0.13;
                self.laser(i);
            },
            _ => if sees && e.info < FIGHT && self.en[i].cd <= 0.0 && wrap_angle(to.angle() - e.face).abs() < 0.15 {
                self.en[i].state = T_AIM;
                self.en[i].t = 1.1;
                self.emit(EV_CHARGEUP, e.p, 0.6, e.aim, 0.0, 0.0);
            },
        }
        V2::ZERO
    }

    /// They smell the player from anywhere and are afraid of nothing.
    pub fn think_beast(&mut self, i: usize, dt: f32, dist: f32, dir: V2) -> V2 {
        let e = self.en[i];
        let speed = STATS[e.kind as usize].speed;
        let foe = self.prey(&e);
        let path = { let d = self.walk(i, foe); if d == V2::ZERO { dir } else { d } };
        let sees = dist < SIGHT && self.los(e.p, foe, 0.9, 0.1);
        let turn = |f: f32, d: V2, rate: f32| f + wrap_angle(d.angle() - f).clamp(-rate * dt, rate * dt);
        match (e.kind, e.state) {
            (HOUND, C_TELL) => {
                self.en[i].face = turn(e.face, dir, 9.0);
                if self.en[i].t <= 0.0 {
                    // A leap, over a half wall if need be.
                    self.en[i].state = T_PICK;
                    self.en[i].cd = self.rng.range(1.1, 1.9);
                    self.en[i].v = dir * 11.5;
                    self.en[i].vz = 5.6;
                    self.emit(EV_BEAST, e.p, 0.4, dir, HOUND as f32, 1.0);
                }
                -dir * 0.5
            }
            (DEMON, C_TELL) => {
                if self.en[i].t > 0.3 { self.en[i].aim = dir; self.en[i].face = dir.angle() }
                if self.en[i].t <= 0.0 { self.en[i].state = C_RAM; self.en[i].t = 0.75; self.en[i].v = e.aim * 13.0 }
                -e.aim * 0.6
            }
            (DEMON, C_RAM) => { if self.en[i].t <= 0.0 { self.en[i].state = T_PICK; self.en[i].cd = 2.4 } e.aim * 14.0 }
            (DEMON, C_DAZE) => { if self.en[i].t <= 0.0 { self.en[i].state = T_PICK; self.en[i].cd = 1.6 } V2::ZERO }
            (IMP, C_CAST) => {
                self.en[i].face = turn(e.face, dir, 9.0);
                if self.en[i].t <= 0.0 {
                    self.en[i].state = T_PICK;
                    self.en[i].cd = self.rng.range(1.5, 2.6);
                    self.orb(e.p + dir * 0.6, dir * 9.5, 0, CHEST, 1, e.side);
                    self.emit(EV_BEAST, e.p, 0.9, dir, IMP as f32, 1.0);
                }
                V2::ZERO
            }
            (IMP, _) => {
                self.en[i].face = turn(e.face, if sees { dir } else { path }, 7.0);
                if sees && self.en[i].cd <= 0.0 { self.en[i].state = C_CAST; self.en[i].t = 0.45; return V2::ZERO }
                let sway = dir.perp() * ((self.t * 1.7 + e.wob).sin() * speed);
                if !sees || dist > 8.0 { path * speed + sway * 0.4 } else if dist < 5.0 { sway - dir * speed } else { sway }
            }
            _ => {
                self.en[i].face = turn(e.face, path, 9.0);
                let (r, t) = if e.kind == HOUND { (4.0, 0.34) } else { (7.0, 0.7) };
                if sees && dist < r && self.en[i].cd <= 0.0 {
                    self.en[i].state = C_TELL;
                    self.en[i].t = t;
                    self.en[i].aim = dir;
                    if e.kind == DEMON { self.emit(EV_CHARGE, e.p, 0.6, dir, 0.0, 0.0) }
                    return V2::ZERO;
                }
                // A pack fans out instead of queueing.
                let sway = path.perp() * ((self.t * 1.9 + e.wob).sin() * if e.kind == HOUND { 0.5 } else { 0.15 });
                (path + sway).norm() * speed
            }
        }
    }
}
