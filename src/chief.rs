// The ones with a name, and the ones without a pulse. A chief guards the key
// card of every fifth base from the third on and never stops talking; robots
// come from the fourth on and leave parts for the workshop. Also the voice that
// does without any device: Resonance.
use crate::hunt::*;
use crate::math::*;
use crate::perks::*;
use crate::sim::*;

/// What an enemy is beside its kind.
pub const PERSON: u8 = 0;
pub const ROBOT: u8 = 1;
/// From here on the chiefs, by name.
pub const CHIEF: u8 = 2;
pub const CHIEFS: [&str; 3] = ["Major Brannock", "Viktor Krall", "The Undertaker"];
/// How long a line stands, and the voice has to be held.
const LINE: f32 = 3.4;
pub const HUM: f32 = 0.9;
/// Seconds until the voice carries again.
const REST: f32 = 16.0;
pub const EV_TAUNT: u8 = 65; // a = 0 a line, 1 laughter, 2 the player's own voice

/// Said when they first see the player, in a fight, when it hurts, at the end.
const MEET: [&str; 4] = ["So you are the one making all that noise.", "They told me to expect an army.", "You brought a gun. I brought the building.", "Finally. I was about to go to lunch."];
const FIGHT_ON: [&str; 8] = ["Is that all they taught you?", "My coffee breaks last longer than you will.", "Come out. I only want to shake your hand.", "Run! I like it when they run.", "Go on, reload. I can wait.", "I have parking tickets older than you.", "You are bleeding on my floor. Soon.", "Hide behind that box. I love boxes."];
const SORE: [&str; 3] = ["That was my good jacket!", "Now it gets personal.", "Lucky. Do it again."];
const LAST: [&str; 4] = ["Worst... shift... ever.", "Tell them... I slipped.", "I did not... see that coming.", "Water... my... plants."];
/// What each of them says before doing what only they do.
const ACT: [[&str; 2]; 3] = [["Squad! On me!", "All of you! That one, there!"], ["Catch!", "One for you, one for each foot!"], ["Lights out.", "I work better in the dark."]];
const WON: [&str; 3] = ["Sweep that up.", "Next!", "And that was the easy part of my day."];

#[derive(Clone, Copy)]
pub struct Chief {
    /// Who it is, and whether they have met.
    pub id: u16, pub met: bool, sore: bool, pub t: f32,
    /// Until the next time they do what only they do.
    pub act_t: f32,
    /// The line, whose mouth it comes from, and how long it stands.
    pub line: &'static str, pub at: V2, pub line_t: f32,
    /// The voice: how long it is held, and until it carries again.
    pub hum: f32, pub rest: f32, spent: bool,
}
pub const CHIEF0: Chief = Chief { id: 0, met: false, sore: false, t: 0.0, act_t: 0.0, line: "", at: V2::ZERO, line_t: 0.0, hum: 0.0, rest: 0.0, spent: false };

impl World {
    /// Puts the chief beside the key card and robots into the rooms.
    pub fn staff_named(&mut self, wave: u32) {
        self.chief = CHIEF0;
        if wave % 5 == 3 {
            let q = if self.locked { self.card_p } else { self.portal.p };
            let p = self.walk_spot(q, 2.5);
            if self.spawn(GUARD, true, Some(p)) {
                let who = CHIEF + (wave / 5 % CHIEFS.len() as u32) as u8;
                let id = self.next_id.wrapping_sub(1);
                if let Some(e) = self.en.iter_mut().find(|e| e.live && e.id == id) {
                    (e.rank, e.post, e.nerve, e.r) = (who, Some(q), 99.0, 0.58);
                    e.hp = 120.0 + 14.0 * wave as f32;
                    (e.max_hp, e.arm) = (e.hp, (wave > 5) as u8);
                }
                self.chief.id = id;
            }
        }
        for _ in 0..match wave { 0..=3 => 0, 4..=6 => 1, 7..=11 => 2, _ => 3 } {
            let r = self.plan.rooms[1 + self.rng.below(self.plan.n.max(2) - 1)];
            let p = self.cell_in(&r);
            if (p - self.pl.p).len() < 10.0 || self.seen[Self::cell(p)] || !self.spawn(DRIFTER, false, Some(p)) { continue }
            let id = self.next_id.wrapping_sub(1);
            if let Some(e) = self.en.iter_mut().find(|e| e.live && e.id == id) {
                (e.rank, e.nerve, e.radio, e.arm, e.r) = (ROBOT, 99.0, false, (wave >= 7) as u8, 0.5);
                e.hp = 60.0 + 5.0 * wave as f32;
                e.max_hp = e.hp;
            }
        }
    }
    fn speak(&mut self, from: &[&'static str], laugh: bool) {
        self.chief.line = from[self.rng.below(from.len())];
        self.chief.line_t = LINE;
        let p = self.chief.at;
        self.emit(EV_TAUNT, p, 1.7, V2::ZERO, laugh as u8 as f32, 0.0);
    }
    /// The chief talks: when they meet, now and then in a fight, when it hurts.
    pub fn step_chief(&mut self, dt: f32) {
        self.chief.line_t -= dt;
        self.chief.rest -= dt;
        if self.chief.id == 0 { return }
        let Some(i) = self.by_id(self.chief.id) else { return };
        let e = self.en[i];
        self.chief.at = e.p;
        self.chief.t -= dt;
        // Quick to get up again, whatever hits them.
        self.en[i].stun = e.stun.min(0.7);
        if !self.pl.alive { if self.chief.met && !self.chief.spent { self.chief.spent = true; self.speak(&WON, true) } return }
        self.chief.act_t -= dt;
        if self.chief.met && self.chief.act_t <= 0.0 && e.info < FIGHT && !matches!(e.state, T_HURT | T_AIM | T_FIRE) && self.chief_acts(i) {
            self.chief.act_t = if self.chief.sore { 8.0 } else { 12.0 };
            self.chief.t = self.chief.t.max(5.0);
        }
        if !self.chief.met {
            if e.info < 0.5 && e.shown { self.chief.met = true; self.chief.t = 7.0; self.chief.act_t = 4.5; self.speak(&MEET, true) }
        } else if e.hp < e.max_hp * 0.5 && !self.chief.sore {
            self.chief.sore = true;
            self.chief.t = 6.0;
            self.speak(&SORE, false);
        } else if self.chief.t <= 0.0 && e.info < FIGHT && (e.p - self.pl.p).len() < 20.0 {
            self.chief.t = self.rng.range(7.0, 11.0);
            let laugh = self.rng.f() < 0.35;
            self.speak(&FIGHT_ON, laugh);
        }
    }
    /// Each chief fights in a way of their own, and says so first: the Major
    /// calls everybody, Krall throws three grenades side by side, and the
    /// Undertaker puts the lamps out and comes.
    fn chief_acts(&mut self, i: usize) -> bool {
        let e = self.en[i];
        let me = self.pl.p;
        let d = me - e.p;
        let who = ((e.rank - CHIEF) as usize).min(2);
        match who {
            0 => {
                let mut near = [(99.0f32, 0usize); 3];
                for j in 0..MAX_ENEMIES {
                    let o = &self.en[j];
                    if j == i || !o.live || !o.foe || !human(o.kind) || stays(o.kind) || o.spawn > 0.0 || o.state == T_GIVE || o.wound { continue }
                    let l = (o.p - e.p).len();
                    if l < near[2].0 && l < 26.0 { near[2] = (l, j); near.sort_by(|a, b| a.0.total_cmp(&b.0)) }
                }
                if near[0].0 > 90.0 { return false }
                for (_, j) in near.into_iter().filter(|q| q.0 < 90.0) {
                    let miss = self.rng.dir() * self.rng.range(0.0, 1.5);
                    let o = &mut self.en[j];
                    (o.fear, o.ear_t, o.ear_p, o.ear_by) = (0.0, 0.5, me + miss, HEARD_VOICE);
                }
                self.emit(EV_ORDER, e.p, 1.2, V2::ZERO, e.kind as f32, 1.0);
            }
            1 => {
                if !(4.0..12.0).contains(&d.len()) || !self.los(e.p, me, HIGH - 0.1, 0.0) { return false }
                let side = d.norm().perp();
                // There is time to walk out, but not to the side.
                for k in 0..3 {
                    let to = self.lob_clamp(me + side * (2.6 * (k as f32 - 1.0)));
                    self.throw(e.p, 0.9, to, 1.5 + 0.22 * k as f32, 1.8, 16.0, OWN_ENEMY, 0, false);
                    self.emit(EV_LOB, e.p, 0.9, to, 1.0, 0.0);
                }
            }
            _ => {
                let mut out = 0;
                for k in 0..self.lamps.len() {
                    let l = self.lamps[k];
                    if !l.live || l.broken || (l.p - e.p).len() > 14.0 && (l.p - me).len() > 9.0 { continue }
                    self.lamps[k].broken = true;
                    self.emit(EV_BREAK, l.p + l.n * 0.1, 1.2, l.n, 2.0, 0.0);
                    out += 1;
                }
                self.lum_t = 0.0;
                // Out of the dark, or out of smoke where it is dark already.
                if out == 0 {
                    if d.len() < 4.0 { return false }
                    let to = self.lob_clamp(e.p + d * 0.4);
                    self.toss(e.p, 0.9, to, 0.9, crate::tactics::SMOKE, OWN_ENEMY);
                }
                self.en[i].role = crate::squad::R_HUNT;
            }
        }
        self.speak(&ACT[who], false);
        true
    }
    /// Somebody with a rank has fallen.
    pub fn rank_falls(&mut self, e: &Enemy) {
        if e.rank == ROBOT {
            self.lay(e.p, crate::kit::PK_PARTS);
            self.emit(EV_SHATTER, e.p, 0.6, V2::ZERO, 0.0, 0.0);
        } else if e.rank >= CHIEF {
            self.chief.at = e.p;
            self.speak(&LAST, false);
            self.hitstop = self.hitstop.max(0.3 * self.tune[crate::tune::HITSTOP]);
            self.lay(e.p, crate::kit::PK_SHIELD);
        }
    }
    /// What one hit can do to them at most: nobody with a rank falls at once.
    pub fn stands(&self, e: &Enemy, dmg: f32) -> f32 { if e.rank == PERSON { dmg } else { dmg.min(e.max_hp * if e.rank == ROBOT { 0.5 } else { 0.24 }) } }

    // ---- the voice -----------------------------------------------------------

    pub fn step_voice(&mut self, held: bool, dt: f32) {
        if !held || !self.load.has(RESONANCE) || self.chief.rest > 0.0 || self.pl.hold_t > 0.0 || self.site.on || self.term.on || !self.pl.alive { self.chief.hum = 0.0; return }
        self.chief.hum += dt;
        if self.chief.hum < HUM { return }
        (self.chief.hum, self.chief.rest) = (0.0, REST);
        let me = self.pl.p;
        self.emit(EV_TAUNT, me, 1.0, V2::ZERO, 2.0, 0.0);
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || !e.foe || !human(e.kind) || e.rank == ROBOT || e.spawn > 0.0 || e.state == T_GIVE || (e.p - me).len() > 9.0 || !self.los(me, e.p, CHEST, 0.0) { continue }
            let o = &mut self.en[i];
            o.fear += if e.rank >= CHIEF { 0.0 } else { 0.55 };
            o.stun = o.stun.max(if e.rank >= CHIEF { 0.7 } else { 1.6 });
            o.cd = o.cd.max(2.2);
            if matches!(e.state, T_AIM | T_FIRE | T_OUT) { (o.state, o.burst) = (T_PICK, 0) }
            if e.rank == PERSON && !e.elite && e.kind != GUARD && (o.fear > e.nerve || e.hp < e.max_hp * 0.6) { self.give_up(i) }
        }
    }

    // ---- the shield ----------------------------------------------------------

    /// Takes a hit away while it is charged.
    pub fn shielded(&mut self, dir: V2) -> bool {
        if !self.load.has(SHIELD) || self.shield_t > 0.0 || self.site.on { return false }
        self.shield_t = self.shield_time();
        self.pl.inv = 0.9;
        self.pl.v += dir * 3.0;
        let p = self.pl.p;
        self.emit(EV_SHATTER, p, 0.6, V2::ZERO, 0.0, 0.0);
        self.emit(EV_ZAP, p, 0.6, p - dir, 0.0, 0.0);
        true
    }
    pub fn shield_time(&self) -> f32 { [25.0, 25.0, 15.0][self.load.n[SHIELD] as usize % 3] }
    pub fn step_shield(&mut self, dt: f32) {
        if self.shield_t <= 0.0 { return }
        self.shield_t -= dt;
        if self.shield_t <= 0.0 && self.load.has(SHIELD) { let p = self.pl.p; self.emit(EV_SEEK, p, 0.6, V2::ZERO, 3.0, 0.0) }
    }
}
