// The five in the compound at work: how those who are not being played move,
// wait and shoot, and what a sword, a fence or a heavy gun does to whoever is.
use crate::knobs::*;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;
use crate::team::{BLADE, CUTTER, FIXER, MARKSMAN, SCOUT};

/// How one of the squad handles a weapon: how far off they use it, seconds of
/// aiming, rounds in a burst and seconds between them, the pause after it, how
/// wide it goes, what a hit does and how far it is heard.
struct Drill { range: f32, aim: f32, n: u8, gap: f32, rest: (f32, f32), wide: f32, dmg: f32, noise: f32 }
fn drill(arm: usize) -> Drill {
    let d = |range, aim, n, gap, rest, wide, dmg, noise| Drill { range, aim, n, gap, rest, wide, dmg, noise };
    match arm {
        SHOTGUN => d(8.0, 0.45, 1, 0.0, (1.0, 1.3), 0.03, 11.0, 9.0),
        SNIPER => d(38.0, 1.1, 1, 0.0, (1.5, 1.9), 0.0, 130.0, 2.5),
        SWORD => d(5.0, 0.0, 1, 0.0, (0.5, 0.6), 0.0, 90.0, 1.5),
        MINIGUN => d(16.0, 0.75, 22, 0.05, (1.1, 1.5), 0.075, 9.0, 10.0),
        HEAVY_GUN => d(15.0, 0.55, 10, 0.12, (0.9, 1.3), 0.065, 10.0, 9.0),
        BAZOOKA => d(20.0, 0.9, 1, 0.0, (3.2, 3.8), 0.02, 0.0, 10.0),
        LAUNCHER => d(16.0, 0.8, 1, 0.0, (2.0, 2.6), 0.02, 0.0, 9.0),
        MAGNUM => d(16.0, 0.65, 2, 0.4, (1.0, 1.4), 0.03, 40.0, 9.0),
        LASER_GUN => d(17.0, 0.6, 3, 0.13, (1.0, 1.4), 0.03, 17.0, 5.0),
        _ => d(14.0, 0.5, 3, 0.13, (0.8, 1.3), 0.05, 10.0, 7.0),
    }
}
/// What somebody carrying this is left with of their pace.
fn load(arm: usize) -> f32 { match arm { MINIGUN => 0.82, HEAVY_GUN | BAZOOKA => 0.88, LAUNCHER => 0.94, SWORD => 1.08, _ => 1.0 } }

impl World {
    // ---- whoever is being played -------------------------------------------

    pub fn burden(&self, arm: usize, spin: f32) -> f32 {
        let hold = if arm == HEAVY_GUN { 0.82 } else if arm == MINIGUN { 0.82 - 0.35 * spin } else if arm == SWORD { 1.08 } else { 1.0 };
        hold * self.me().speed
    }
    /// The sword goes through whoever stands in front.
    pub fn slash(&mut self, dir: V2) {
        let fit = self.mods[SWORD];
        self.pl.gun_cd = gun(SWORD).gap * fit.gap();
        self.pl.knife_t = 0.0;
        self.pl.up_t = 0.0;
        self.pl.face = dir;
        self.pl.v += dir * 3.0;
        let (me, blade) = (self.pl.p, self.me().blade);
        self.noise(me, gun(SWORD).noise);
        let mut hit = false;
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            let d = e.p - me;
            if !e.live || !e.foe || e.spawn > 0.0 || d.len() > 1.6 + e.r || d.norm().dot(dir) < 0.35 && d.len() > 0.8 || !self.los(me, e.p, CHEST, 0.0) { continue }
            hit = true;
            if Self::blocked(&e, dir) { self.emit(EV_CLANG, e.p, 0.7, -dir, 0.0, 0.0); self.en[i].stun = self.en[i].stun.max(0.5); continue }
            let flesh = !matches!(e.kind, BOSS | TURRET | DEMON);
            let dmg = if flesh && (blade || self.unaware(&e)) { e.hp + 1.0 } else { gun(SWORD).dmg * fit.dmg() };
            self.emit(EV_KNIFE, e.p, 0.9, dir, 1.0, 0.0);
            self.hurt(i, dmg, S_KNIFE, dir, 0);
            if fit.core != crate::forge::PLAIN { self.core_hit(fit.core, e.p, Some(i), dmg) }
        }
        if self.swarm.n > 0 && self.bug_swing(dir, 2.0, gun(SWORD).dmg * fit.dmg()) { hit = true }
        if !hit {
            self.emit(EV_KNIFE, me + dir * 0.8, 0.8, dir, 0.0, 0.0);
            let end = me + dir * 1.4;
            if let Some(c) = (0..self.top).find(|&c| { let k = &self.cover[c]; k.live && k.frail() && seg_box(me, end, k, 0.1) }) { self.hit_solid(c, 20.0) }
        }
    }
    /// With a sword in hand, whoever knows how sends most rounds back.
    pub fn parry(&mut self, i: usize) -> bool {
        if self.pl.weapon != SWORD || !self.me().blade { return false }
        let o = self.orbs[i];
        let dir = o.v.norm();
        if (-dir).dot(self.pl.face) < 0.35 || self.rng.f() > 0.72 { return false }
        let back = (-dir).rot(self.rng.range(-0.35, 0.35));
        let b = &mut self.orbs[i];
        (b.friendly, b.v, b.p) = (true, back * o.v.len(), self.pl.p + back * 0.5);
        self.emit(EV_CLANG, self.pl.p + back * 0.4, 0.9, back, 0.0, 0.0);
        true
    }
    /// Jumping gets over a fence only for those who can climb.
    pub fn fenced(&mut self, p: V2) -> V2 {
        let r = self.pl.r;
        let mut q = p;
        self.each(p.y - r, p.y + r, |_, c| {
            if c.live && c.surf == Surf::Fence {
                let near = v2(q.x.clamp(c.p.x - c.hx, c.p.x + c.hx), q.y.clamp(c.p.y - c.hy, c.p.y + c.hy));
                let d = q - near;
                if d.len() < r && d.len() > 0.001 { q = near + d.norm() * r }
            }
            false
        });
        if q != p && self.site.note.1 <= 0.0 { self.note(10, 0) }
        q
    }

    // ---- what is seen ------------------------------------------------------

    /// Whether anybody of the team can see this one.
    pub fn made_out(&self, e: &Enemy) -> bool {
        let me = self.pl.p;
        let l = (e.p - me).len();
        let far = self.me().far;
        let lit = l < 3.4 + far * 0.6 || e.state == T_FIRE || e.flash > 0.0 || self.light_at(e.p) > crate::light::DARK;
        if l < 1.8 || lit && l < 18.0 + far && self.sight(me, e.p, CHEST, 0.0) { return true }
        self.mates[..MAX_MATES].iter().any(|m| m.live && m.down <= 0.0 && (m.p - e.p).len() < 13.0 + self.mate_build(m).far * 0.8 && self.los(m.p, e.p, CHEST, 0.0))
    }
    /// Scouts keep everybody they have seen on the map.
    pub fn tag_seen(&mut self) {
        let mut eyes = [(V2::ZERO, 0.0f32); TEAM_EYES];
        let mut n = 0;
        if self.site.team[self.site.me as usize].talent == SCOUT { eyes[n] = (self.pl.p, 18.0 + self.me().far); n += 1 }
        for m in &self.mates[..MAX_MATES] { if m.live && m.down <= 0.0 && self.site.team[m.f as usize].talent == SCOUT { eyes[n] = (m.p, 13.0 + self.mate_build(m).far); n += 1 } }
        for i in 0..MAX_ENEMIES {
            if !self.en[i].live || !self.en[i].foe || self.en[i].tag { continue }
            let p = self.en[i].p;
            if eyes[..n].iter().any(|&(q, r)| (q - p).len() < r && self.los(q, p, CHEST, 0.0)) { self.en[i].tag = true }
        }
    }
    /// Where a hit came from, for whoever was hit: whoever of the team was
    /// heard shooting. A silent rifle leaves them looking the wrong way.
    pub fn shooter(&self, p: V2) -> V2 {
        let mut best = (99.0f32, p + from_angle(self.t * 7.0 + p.x) * 7.0);
        if self.pl.alive && self.pl.quiet < 0.6 { best = ((self.pl.p - p).len(), self.pl.p) }
        for m in &self.mates { let l = (m.p - p).len(); if m.live && m.loud < 0.6 && l < best.0 { best = (l, m.p) } }
        best.1
    }
    /// A round into a box does what a pair of pliers does, only louder.
    pub fn hit_box(&mut self, p: V2) -> bool {
        let Some(k) = (0..self.boxes().len()).find(|&k| !self.site.cut[k] && (self.boxes()[k] - p).len() < 0.5) else { return false };
        self.noise(self.boxes()[k], 6.0);
        self.snip(k);
        true
    }

    // ---- the others --------------------------------------------------------

    /// Sent somewhere: one stands where the player pointed, the others next to
    /// it. At a box or the gate's computer it is whoever knows about those.
    pub fn site_posts(&mut self, to: V2, who: u8) {
        let mut spot = to;
        let mut want = u8::MAX;
        if let Some(k) = (0..self.boxes().len()).find(|&k| !self.site.cut[k] && (self.boxes()[k] - to).len() < 3.0) { (spot, want) = (self.open_near(self.boxes()[k]), CUTTER) }
        else if self.term.live && self.term.open < 0.0 && (self.term.at - to).len() < 2.5 { (spot, want) = (self.term.at, crate::team::HACKER) }
        let mut line = [usize::MAX; MAX_MATES];
        let mut n = 0;
        for k in 0..MAX_MATES { if self.mates[k].live && who & 1 << k != 0 { line[n] = k; n += 1 } }
        line[..n].sort_by_key(|&k| { let m = &self.mates[k]; ((self.site.team[m.f as usize].craft != want) as i32, ((m.p - spot).len() * 10.0) as i32) });
        let ahead = v2(0.0, -1.0);
        let mut taken = [V2::ZERO; MAX_MATES];
        for (i, &k) in line[..n].iter().enumerate() {
            let side = [v2(0.0, 0.0), v2(1.7, 0.7), v2(-1.7, 0.7), v2(0.0, 1.9)][i];
            let mut p = if i == 0 { spot } else { self.open_near(spot + side) };
            if taken[..i].iter().any(|q| (*q - p).len() < 0.8) { p = self.open_near(spot + side * 1.6 + v2(0.9, 0.0)) }
            taken[i] = p;
            let m = &mut self.mates[k];
            (m.hold, m.post, m.watch, m.way_t, m.build, m.stuck, m.care_t) = (true, p, p + ahead * 8.0, 0.0, 0.0, 0.0, 0.0);
            m.sweep.on = false;
        }
    }

    pub fn step_fighter(&mut self, k: usize, dt: f32) {
        let me = self.pl.p;
        let mut m = self.mates[k];
        m.inv -= dt;
        m.loud += dt;
        m.cd -= dt;
        m.care -= dt;
        m.way_t -= dt;
        let to_me = me - m.p;
        if m.down > 0.0 {
            m.v = V2::ZERO;
            // A medic gets them up fast, anybody else in their own time.
            let by = |o: &Mate| o.live && o.down <= 0.0 && o.kind != TURRET && (o.p - m.p).len() < 1.3;
            let help = if self.mates.iter().any(|o| by(o) && o.kind == MEDIC) || self.pl.alive && to_me.len() < 1.3 && self.craft() == crate::team::DOCTOR { 2.0 } else if to_me.len() < 1.3 && self.pl.alive || self.mates.iter().any(by) { 1.0 } else { 0.0 };
            if help > 0.0 { m.help += dt * help } else { m.down -= dt; m.help = (m.help - dt).max(0.0) }
            if m.help > 2.4 { m.down = 0.0; m.hp = (self.site.pack[m.f as usize].max_hp + 1) / 2; m.inv = 1.5; self.emit(EV_MATE, m.p, 1.0, V2::ZERO, 3.0, 0.0) }
            else if m.down <= 0.0 { m.live = false; self.bury(m.f); self.emit(EV_KILL, m.p, 0.6, V2::ZERO, m.kind as f32, 0.0) }
            self.mates[k] = m;
            return;
        }
        let who = self.site.team[m.f as usize];
        let (b, arm) = (who.build(), who.arm as usize);
        let d = drill(arm);
        if m.foe != 0 && self.by_id(m.foe).is_none() { m.foe = 0 }
        // They hold their fire until somebody else has started, or they were
        // told whom to go for.
        // In a base whoever holds a post fires at what comes into sight.
        if arm != SWORD { self.stab_back(&mut m) }
        self.step_zone(&mut m, b.sense, dt);
        let flight = self.panic(&mut m, dt);
        let hot = flight.is_none() && (m.foe != 0 || (!self.site.on || m.zone.on) && m.hold && !m.hush || !m.hush && (m.loud < 4.0 || self.pl.quiet < 3.0 && to_me.len() < 30.0 || self.en.iter().any(|e| e.live && e.foe && human(e.kind) && e.info < 3.0 && (e.p - m.p).len() < 22.0)));
        let old = m.mark;
        // Ahead they see nearly everything. What comes from the side or from
        // behind they have to hear first, and that depends on their senses.
        let luck = self.rng.f() / dt.max(0.001);
        let mut best = (d.range + if m.foe != 0 && arm == SWORD { 30.0 } else { 0.0 }, usize::MAX);
        if hot {
            for (i, e) in self.en.iter().enumerate().filter(|(_, e)| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE) {
                if !m.zone.minds(e.p, m.p) { continue }
                let inside = m.zone.on && m.zone.has(e.p);
                if e.id != m.foe && m.foe != 0 && e.info > crate::hunt::FIGHT { continue }
                let to = e.p - m.p;
                let l = to.len() - if e.id == old { 2.0 } else { 0.0 } - if e.id == m.foe { 12.0 } else { 0.0 };
                if l >= best.0 || to.len() > d.range && !(arm == SWORD && e.id == m.foe) || matches!(arm, BAZOOKA | LAUNCHER) && to.len() < 5.0 { continue }
                let off = wrap_angle(to.angle() - m.face).abs();
                if off > 1.15 && !inside && e.id != old && e.id != m.foe {
                    let ear = 3.0 + 9.0 * b.sense;
                    let loud = if e.state == T_FIRE { 4.0 } else if e.v.len() > 3.0 { 1.6 } else if e.v.len() > 0.5 { 1.0 } else { 0.4 };
                    if luck > 5.0 * b.sense * b.sense * loud * (1.3 - to.len() / ear).max(if e.state == T_FIRE { 0.3 } else { 0.0 }) { continue }
                }
                // In the dark, and far off, only those whom somebody has seen.
                if to.len() > 14.0 && !e.shown && !e.tag { continue }
                if self.sight(m.p, e.p, CHEST, 0.06) && (arm == SWORD || !Self::blocked(e, to.norm())) && !self.low(e, m.p) { best = (l, i) }
            }
        }
        let calm = best.1 == usize::MAX;
        let mut go = V2::ZERO;
        // A blade has to get there. From behind, if they have not noticed.
        let mut strike = None;
        if !calm {
            let e = self.en[best.1];
            if e.id != old { m.mark = e.id; m.burst = 0; m.aim_t = d.aim / b.aim; if old == 0 && self.mates.iter().all(|o| o.mark == 0) { self.say(m.p, SAY_CONTACT) } }
            let to = e.p + e.v * ((e.p - m.p).len() / SHOT_SPEED) - m.p;
            let (l, dir) = (to.len(), to.norm());
            m.face += wrap_angle(dir.angle() - m.face).clamp(-9.0 * dt, 9.0 * dt);
            m.aim_t -= dt;
            if arm == SWORD {
                strike = Some(e.p - if e.info > crate::hunt::FIGHT && l > 2.2 { from_angle(e.face) * 1.0 } else { V2::ZERO });
                if (e.p - m.p).len() < 1.15 + e.r && m.cd <= 0.0 {
                    m.cd = self.rng.range(d.rest.0, d.rest.1);
                    if Self::blocked(&e, dir) { self.emit(EV_CLANG, e.p, 0.7, -dir, 0.0, 0.0); self.en[best.1].stun = 0.6 } else {
                        self.emit(EV_KNIFE, e.p, 0.9, dir, 1.0, 0.0);
                        self.noise(m.p, d.noise);
                        let sure = !matches!(e.kind, BOSS | TURRET | DEMON) && (who.talent == BLADE || self.behind(&e, m.p));
                        self.hurt(best.1, if sure { e.hp + 1.0 } else { d.dmg * 0.6 }, S_KNIFE, dir, 0);
                    }
                }
            } else if m.aim_t <= 0.0 && m.cd <= 0.0 && wrap_angle(dir.angle() - m.face).abs() < 0.2 {
                // Nobody of the team stands in the line of fire.
                let berth = self.berth();
                let open = |q: V2| { let v = q - m.p; let a = v.dot(dir); !(a > 0.0 && a < l && (v - dir * a).len() < if matches!(arm, BAZOOKA | LAUNCHER) { 1.0 } else { berth }) };
                if (!self.pl.alive || open(me)) && self.mates.iter().enumerate().all(|(j, o)| j == k || !o.live || o.down > 0.0 || open(o.p)) {
                    if m.burst == 0 { m.burst = d.n }
                    m.burst -= 1;
                    m.cd = if m.burst == 0 { self.rng.range(d.rest.0, d.rest.1) * b.reload } else { d.gap } * self.mods[arm].gap();
                    if arm == SNIPER { m.aim_t = 0.35 / b.aim } else { m.loud = 0.0 }
                    let wide = d.wide * b.spread * (0.55 + 0.45 * b.recoil) * if who.talent == MARKSMAN { 0.6 } else { 1.0 } + 0.15 * crate::heft::lack(arm, b.arms);
                    let dir = dir.rot(self.rng.range(-wide, wide));
                    m.v -= dir * (gun(arm).recoil * b.recoil * 0.35);
                    self.fire(m.p, dir, arm, &d, if self.los(m.p, e.p, 0.6, 0.0) { 0.55 } else { CHEST });
                }
            }
            if arm != SWORD && l < 3.0 { go = -dir * 0.8 }
        } else {
            if old != 0 && self.by_id(old).is_none() && self.mates.iter().enumerate().all(|(j, o)| j == k || o.mark == 0) { self.say(m.p, SAY_CLEAR) }
            (m.mark, m.burst) = (0, 0);
        }

        // Where to: their place, the player's heels, or somebody who needs them.
        let n = self.mates[..k].iter().filter(|o| o.live && !o.hold).count();
        let mut goal = if m.hold { m.post } else {
            let f = self.pl.face;
            me - f * (1.6 + 1.2 * (n / 2) as f32) + f.perp() * if n % 2 == 0 { -0.9 } else { 0.9 }
        };
        let foe = self.by_id(m.foe).map(|i| self.en[i].p);
        if let Some(p) = foe { goal = p }
        if m.job != J_GO { goal = if m.job == J_HEAL { me } else { m.job_p } }
        let mut aid = m.job != J_GO;
        let reach = if m.kind == MEDIC { 16.0 } else if m.hold { 3.0 } else { 9.0 };
        if calm && !aid && foe.is_none() {
            if let Some(o) = self.mates.iter().filter(|o| o.live && o.down > 0.0 && (o.p - m.p).len() < reach).min_by(|a, b| a.down.total_cmp(&b.down)) { goal = o.p; aid = true }
        }
        if let Some(p) = strike.filter(|p| !m.hold || foe.is_some() || (*p - m.post).len() < 5.0) { goal = p }
        let gap = (goal - m.p).len();
        let far = if strike.is_some() { gap > 0.5 } else if aid { gap > 0.95 } else if foe.is_some() { calm } else if m.hold { gap > 0.35 } else { to_me.len() > 2.8 || gap > 0.7 && m.v.len() > 0.6 && to_me.len() > 1.4 };
        let trade = matches!(who.craft, CUTTER | FIXER);
        if far && (calm || strike.is_some() || m.hold && gap > 1.5 || to_me.len() > 9.0 && !m.hold) {
            if m.way_t <= 0.0 || (m.way - m.p).len() < 0.2 {
                let goal = if m.hold || aid || foe.is_some() || strike.is_some() || self.walkable(me, goal, 0.3) { goal } else { me };
                let how = if b.climbs { WAY_OVER } else { WAY_ANY };
                m.way = self.route_by(m.p, goal, 0.36, how);
                // Shut in behind a fence: whoever has the pliers goes straight for it.
                if trade && !b.climbs && m.way == goal && !self.walkable(m.p, goal, 0.3) { m.way = self.route_by(m.p, goal, 0.36, WAY_OVER) }
                m.way_t = 0.25 + k as f32 * 0.02;
            }
            let to = m.way - m.p;
            if to.len() > 0.12 { go = to.norm(); if calm { m.face += wrap_angle(to.angle() - m.face).clamp(-9.0 * dt, 9.0 * dt) } }
        } else { m.stuck = 0.0 }
        if calm && !far {
            let look = if m.zone.on { (m.watch - m.p).angle() } else if m.hold { {
                // On guard: from side to side, wider the more they notice, and
                // those who know their trade look behind them now and then.
                let ph = (self.t + k as f32 * 2.7) % (15.0 - 8.0 * b.sense);
                (m.watch - m.p).angle() + if b.sense > 0.55 && ph < 1.3 { 3.0 } else { (self.t * (0.5 + 0.5 * b.sense) + k as f32 * 1.9).sin() * (0.3 + 0.6 * b.sense) }
            } } else { self.pl.face.angle() + [2.4, -2.4, 1.3, -1.3][n % 4] + (self.t * 0.5 + k as f32 * 2.0).sin() * 0.3 };
            m.face += wrap_angle(look - m.face).clamp(-4.0 * dt, 4.0 * dt);
        }
        // Inside a base they check the corners as they go.
        if calm && !self.site.on && !m.zone.on {
            let (at, pace) = self.sweep(&mut m, k, go, far, dt);
            if let Some(p) = at { m.face += wrap_angle((p - m.p).angle() - m.face).clamp(-13.0 * dt, 13.0 * dt); go = go * pace }
        }
        if calm && !self.site.on && !m.zone.on && m.hold && m.job == J_GO && gap < 0.6 && !aid && !m.hush { if let Some((job, p, f)) = self.device(&m) { (m.job, m.job_p, m.job_d, m.build, m.way_t) = (job, p, f, 0.0, 0.0) } }
        if m.job != J_GO && gap <= 1.0 { self.do_job(&mut m, k, dt) }
        else if calm && m.job == J_GO && foe.is_none() && !aid && (m.hold && gap < 0.6 || trade && m.stuck > 0.4) { let stuck = gap >= 0.6; if self.trade(&mut m, stuck, dt) { go = V2::ZERO; if stuck { m.stuck = 1.0 } } }
        if to_me.len() < 0.8 && to_me.len() > 0.01 && m.job != J_HEAL && self.pl.alive {
            let side = to_me.norm().perp();
            let sent = far && (aid || m.hold);
            if !(sent && go.dot(to_me) < -0.2 * to_me.len()) { go = -to_me.norm() * 0.8 + if sent { side * if side.dot(go) < 0.0 { -0.9 } else { 0.9 } } else { V2::ZERO } }
        }
        for (j, o) in self.mates.iter().enumerate() {
            let d = m.p - o.p;
            if j != k && o.live && o.down <= 0.0 && d.len() < 0.75 { go += if d.len() > 0.01 { d.norm() } else { from_angle(k as f32 * 1.6) } * 0.6 }
        }
        if let Some(d) = flight { go = d * 1.25 }
        // Told to be quiet they creep. Followers keep up with the player.
        let creep = m.hush && calm || !m.hold && self.pl.stance != 0 && to_me.len() < 6.0;
        let pace = if creep { 3.2 } else if to_me.len() > 5.0 && !m.hold { 7.6 } else { 5.4 } * b.speed * load(arm) * if m.burst > 0 && arm == MINIGUN { 0.35 } else { 1.0 };
        m.v += (go.clamp_len(1.3) * pace - m.v) * (1.0 - decay(11.0, dt));
        let from = m.p;
        m.p += m.v * dt;
        let was = m.walk;
        m.walk += m.v.len() * dt / (0.75 + 0.12 * m.v.len());
        // Heavy boots at a run are heard.
        if b.steps > 0.0 && m.v.len() > 4.6 && was.floor() != m.walk.floor() { self.noise(m.p, 2.6 * b.steps) }
        self.push_out(&mut m.p, 0.32, if b.climbs { 0.41 } else { 0.0 });
        if far { m.stuck = if (m.p - from).len() < 0.7 * dt { m.stuck + dt } else { (m.stuck - dt * 2.0).max(0.0) } }
        if m.kind == MEDIC && m.care <= 0.0 && calm {
            if self.pl.alive && to_me.len() < 2.6 && self.pl.hp < self.pl.max_hp { m.care = 25.0; self.heal(1); self.emit(EV_MEND, me, 0.8, V2::ZERO, 0.0, 0.0) }
            else if let Some(j) = (0..MAX_MATES).find(|&j| { let o = &self.mates[j]; j != k && o.live && o.down <= 0.0 && (o.p - m.p).len() < 2.6 && o.hp < self.site.pack[o.f as usize].max_hp }) { m.care = 25.0; self.mates[j].hp += 1; let p = self.mates[j].p; self.emit(EV_MEND, p, 0.8, V2::ZERO, 0.0, 0.0) }
        }
        self.mates[k] = m;
    }
    /// The second human in co-op, as the host moves and shoots them: what they
    /// asked for in `remote`, through the same walls, pushes and rounds as the
    /// others. Enemies hurt them through `hit_mate`, as they do any follower.
    pub fn step_remote(&mut self, k: usize, dt: f32) {
        // In the missions and runs the guest is one of the five, with their gear,
        // and lies hurt like the others: the others can get them up, or not in time.
        self.remote_throws(k, dt);
        let fit = self.fighter(&self.mates[k]);
        if fit && self.mates[k].down > 0.0 { self.step_fighter(k, dt); return }
        let mut m = self.mates[k];
        m.inv -= dt;
        m.loud += dt;
        m.cd -= dt;
        if m.down > 0.0 {
            // Nobody stays down for good on the test ground.
            m.v = V2::ZERO;
            m.down -= dt * 3.75;
            if m.down <= 0.0 { m.down = 0.0; m.hp = MATE_HP; m.inv = 1.5 }
            self.mates[k] = m;
            return;
        }
        let r = self.remote;
        let mut go = if r.mv.len2() < 4.0 { r.mv.clamp_len(1.0) } else { V2::ZERO };
        let aim = if r.aim.len2() > 0.01 && r.aim.len2() < 4.0 { Some(r.aim.norm()) } else { None };
        let mut arm = if fit { match self.site.team[(m.f as usize).min(crate::team::TEAM - 1)].arm as usize { SWORD => PISTOL, a => a } } else { RIFLE };
        // Their own guns: a magazine, spare rounds and a reload for each weapon
        // they hold; the test ground never runs dry.
        let (mut g, mut rel) = (self.remote.gear, self.remote.rel);
        if fit {
            if !g.init {
                g = crate::coop::GEAR0;
                (g.init, g.own, g.arm) = (true, 1 << arm, arm);
                g.mag[arm] = self.cap_of(arm);
                g.spare[arm] = crate::kit::FILL[arm];
            }
            if std::mem::take(&mut self.remote.swap) {
                for s in 1..ARMS.len() { let a = (g.arm + s) % ARMS.len(); if g.own & 1 << a != 0 { g.arm = a; rel = 0.0; break } }
            }
            arm = g.arm.min(ARMS.len() - 1);
            let cap = self.cap_of(arm);
            if std::mem::take(&mut self.remote.rld) && rel <= 0.0 && cap > 0 && g.mag[arm] < cap && g.spare[arm] > 0 { rel = gun(arm).reload }
            if rel > 0.0 {
                rel -= dt;
                if rel <= 0.0 { rel = 0.0; let t = (cap - g.mag[arm]).min(g.spare[arm]).max(0); g.mag[arm] += t; g.spare[arm] -= t }
            }
        }
        // Use: the same handlers the squad has for a line box, the gate's computer
        // and, in the gate, the clues and the radio. Standing still while at it.
        let mut busy = false;
        if r.usev && self.site.on {
            if self.stand.on {
                let keep = self.pl.p;
                self.pl.p = m.p;
                let what = self.handy_gate();
                self.pl.p = keep;
                if (crate::stand::H_CLUE..crate::stand::H_CLUE + crate::stand::CLUE_N as u8).contains(&what) || what == crate::stand::H_RADIO {
                    busy = true;
                    m.care_t += dt;
                    if m.care_t > 0.8 { m.care_t = 0.0; self.handled(what) }
                }
            }
            if !busy && self.trade(&mut m, false, dt) { busy = true }
        } else { m.care_t = 0.0 }
        if busy { go = V2::ZERO }
        m.v += (go * 5.4 - m.v) * (1.0 - decay(11.0, dt));
        let from = m.p;
        m.p += m.v * dt;
        self.push_out(&mut m.p, 0.32, 0.0);
        m.walk += (m.p - from).len() / (0.75 + 0.12 * m.v.len());
        if let Some(a) = aim { m.face = a.angle() } else if go.len2() > 0.04 { m.face = go.angle() }
        let cap = if fit { self.cap_of(arm) } else { 0 };
        let dry = fit && cap > 0 && g.mag[arm] <= 0;
        if dry && r.fire && rel <= 0.0 && g.spare[arm] > 0 { rel = gun(arm).reload }
        // Blinded by a flash, nobody shoots straight: no firing until they see again.
        if r.fire && aim.is_some() && m.cd <= 0.0 && !busy && rel <= 0.0 && !dry && self.remote.blind <= 0.4 {
            if fit && cap > 0 { g.mag[arm] -= 1 }
            let d = drill(arm);
            m.cd = if fit { (d.rest.0 * 0.5).max(d.gap).max(0.12) } else { 0.16 };
            m.loud = 0.0;
            let wide = d.wide * 0.8;
            let dir = from_angle(m.face).rot(self.rng.range(-wide, wide));
            m.v -= dir * (gun(arm).recoil * 0.2);
            self.fire(m.p, dir, arm, &d, 0.55);
        }
        self.remote.gear = g;
        self.remote.rel = rel;
        self.mates[k] = m;
    }
    fn behind(&self, e: &Enemy, p: V2) -> bool { e.info > crate::hunt::FIGHT && wrap_angle((p - e.p).angle() - e.face).abs() > 1.2 }

    fn fire(&mut self, from: V2, dir: V2, arm: usize, d: &Drill, z: f32) {
        let fit = self.mods[arm];
        let dmg = d.dmg * k(MATES_HARM) * if fit.core == crate::forge::HYDRA { 1.0 } else { fit.dmg() };
        self.noise(from, d.noise * fit.loud());
        if arm == LASER_GUN { self.ray(from, dir, dmg, z, 0.3); return }
        if arm == BAZOOKA { self.emit(EV_LOB, from, 0.8, dir, 0.0, 2.0); self.launch(from, dir, z, false); return }
        if arm == LAUNCHER { let far = self.shell_range(from, dir); self.shell(from, dir, far, crate::rocket::IMPACT, false); return }
        let p = from + dir * 0.4;
        let n = gun(arm).pellets;
        for i in 0..n {
            let one = if n > 1 { dir.rot((i as f32 - (n - 1) as f32 * 0.5) * 0.05) } else { dir };
            let (v, life) = if arm == SNIPER { (SHOT_SPEED * 1.5, 0.62) } else if n > 1 { (SHOT_SPEED, 0.16) } else { (SHOT_SPEED, 0.45) };
            if let Some(b) = self.shots.iter_mut().find(|b| !b.live) { *b = Shot { live: true, p, v: one * v, z, vz: 0.0, life, left: 0, banks: 0, dmg, from, sure: arm == SNIPER, head: false, core: fit.core, door: crate::heft::DOOR[arm] } }
        }
        self.emit(if n > 1 { EV_SHOTGUN } else { EV_GUN }, p, z, dir, arm as f32, 0.0);
    }
}
const TEAM_EYES: usize = MAX_MATES + 1;
