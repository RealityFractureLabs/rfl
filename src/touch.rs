// The touch controls. The left thumb moves, the right thumb pushes toward a
// target and fires. Everything else is a button by the right thumb: one that
// does whatever can be done here, a dodge, a throw to pull and aim, and the
// disc. While something is being placed they turn into place, turn and stop.
use super::*;
use crate::stand::{H_AIM, H_CHARGE, H_CLUE, H_MEND, H_RADIO, H_BENCH};

pub const B_LOB: u16 = 41;
pub const B_PUT: u16 = 42;
pub const B_SPIN: u16 = 43;
pub const B_STOP: u16 = 44;
/// Metres in front of the player where a thing to build first shows.
const AHEAD: f32 = 2.2;
/// A finger drags what it places from below, so that it stays in view.
const LIFT: f32 = 46.0;

/// What the action button does right now.
#[derive(Clone, Copy)]
pub struct Act { pub name: &'static str, pub note: &'static str, pub col: u32 }
const fn act(name: &'static str, note: &'static str, col: u32) -> Option<Act> { Some(Act { name, note, col }) }

/// Buttons that answer when the finger lands, not when it lifts.
pub fn at_once(id: u16) -> bool { matches!(id, B_JUMP | B_KNIFE | B_SEEK | B_LOB) }

impl World {
    /// The same order as in `step_knife`, so that the name is the truth.
    pub fn deed(&self) -> Option<Act> {
        if !self.pl.alive { return None }
        let (stab, turn) = (self.stabbable(), self.turnable() != usize::MAX);
        if !stab { match self.handy() {
            0 => {}
            H_RADIO => return act("Radio", "hold", 0x2a6a9a),
            H_BENCH => return act("Workshop", "hold", 0x8a6a1f),
            H_CHARGE => return act("Charge", "keep holding", 0xa8482a),
            H_AIM => return act("Turn", "to where you look", 0x2a7a6a),
            H_MEND => return act("Mend", "hold, 1 part", 0x8a6a1f),
            9 => return act("Cut fence", "hold", 0x8a6a1f),
            h if h >= H_CLUE => return act("Look", "hold", 0x2a6a9a),
            _ => return act("Cut line", "hold", 0x8a6a1f),
        } }
        if self.giver() != usize::MAX { return if self.mates[..MAX_MATES].iter().any(|m| !m.live) { act("Take along", "", 0x5a6a7a) } else { act("Ask, let go", "", 0x5a6a7a) } }
        if self.in_reach() == usize::MAX {
            if self.at_term() { return if self.term.on { act("Now!", "in the green", 0x1f7a4c) } else { act("Hack", "", 0x1f7a4c) } }
            if self.at_phone().is_some() { return act("Cut phone", "", 0x8a6a1f) }
            if self.own_gun().is_some() { return act("Turn", "to where you look", 0x2a7a6a) }
        }
        if stab { return if turn { act("Knife", "hold: join us", 0x8a3a50) } else { act("Knife", "", 0x8a3a50) } }
        if turn { return act("Persuade", "hold", 0x6a3f9a) }
        if self.en.iter().any(|e| e.live && e.foe && e.vis > 0.3 && (e.p - self.pl.p).len() < 2.2) || self.swarm.n > 0 && self.nearest_bug(self.pl.p, 2.2, None).is_some() { return act("Knife", "", 0x8a3a50) }
        if self.portal.live && (self.portal.p - self.pl.p).len() < 1.9 { return act("Knife", "the portal", 0x8a3a50) }
        None
    }
}

impl Game {
    /// A dodge while moving, a jump over whatever low stands in the way, or
    /// when standing still.
    pub fn leap(&self, mv: V2) -> bool {
        let w = &self.world;
        let (p, d) = (w.pl.p, mv.norm());
        let low = |c: &Cover| c.live && c.h <= LOW + 0.05 && !c.round && (p.x + d.x * 1.1 - c.p.x).abs() < c.hx + 0.25 && (p.y + d.y * 1.1 - c.p.y).abs() < c.hy + 0.25;
        mv.len2() < 0.05 || w.cover[..w.top].iter().any(low)
    }

    // ---- placing -----------------------------------------------------------

    /// Barricades and guns have a direction and are looked at before they stand.
    pub fn planned(j: u8) -> bool { matches!(j, J_WALL | J_GUN) || gate_ui::own(j) }
    /// Asks for a place, starting right in front of the player.
    pub fn ask_place(&mut self, j: u8) {
        self.place = Some(j);
        (self.spot, self.way_to, self.menu, self.raise) = (None, None, None, false);
        self.plan_p = self.world.pl.p + self.world.pl.face.norm() * AHEAD;
    }
    pub fn plan_at(&self, touch: bool) -> V2 {
        let j = self.place.unwrap_or(0);
        self.world.snap(j, if touch || self.pad { self.plan_p } else { self.view.ground(self.mouse, 0.0) })
    }
    /// The way it will face: as turned by hand, or what makes sense there.
    pub fn plan_way(&self, touch: bool) -> u8 { self.way_to.unwrap_or_else(|| self.world.plan_dir(self.place.unwrap_or(0), self.plan_at(touch))) }
    pub fn spin(&mut self, touch: bool) {
        let step = if matches!(self.place, Some(J_WALL | J_OWN_WALL)) { 2 } else { 1 };
        self.way_to = Some((self.plan_way(touch) + step) % 8);
        let p = self.world.pl.p;
        self.world.emit(EV_EMPTY, p, 0.3, V2::ZERO, 0.0, 0.0);
    }
    /// Why it can not stand there, 0 when it can.
    pub fn plan_bad(&self, touch: bool) -> u8 {
        let (j, p, d) = (self.place.unwrap_or(0), self.plan_at(touch), crate::works::heading(self.plan_way(touch)));
        if gate_ui::own(j) { self.world.may_build(j, p, d) } else if self.world.has_room(if j == J_WALL { J_OWN_WALL } else { J_OWN_GUN }, p, crate::works::across(d)) { 0 } else { 2 }
    }
    /// A finger on the ground takes the thing along. What was left behind when
    /// the player walks on follows at arm's length.
    pub fn drag_plan(&mut self, raw: &mut Raw) {
        if !self.place.is_some_and(Self::planned) || self.screen != Screen::Play || self.panel { return }
        if raw.flags & F_TOUCH != 0 {
            let mut n = 0;
            for i in 0..raw.nt {
                let t = raw.touches[i];
                let mine = self.plan_f == t.id.wrapping_add(1).max(1);
                if mine || t.flags & 1 != 0 && (t.x < raw.w * 0.5) == self.gest.swap {
                    self.plan_f = if t.flags & 2 != 0 { 0 } else { t.id.wrapping_add(1).max(1) };
                    self.plan_p = self.view.ground(v2(t.x, t.y - LIFT), 0.0);
                    continue;
                }
                raw.touches[n] = t;
                n += 1;
            }
            if raw.nt == 0 { self.plan_f = 0 }
            raw.nt = n;
        }
        if gate_ui::own(self.place.unwrap_or(0)) { let me = self.world.pl.p; self.plan_p = me + (self.plan_p - me).clamp_len(crate::stand::BUILD_FAR - 0.6) }
    }
    pub fn put(&mut self, touch: bool) { self.spot = Some(self.plan_at(touch)) }

    // ---- on screen ---------------------------------------------------------

    /// Where the buttons are: middle and half the width of each.
    fn pads(&self) -> [(f32, f32, f32); 4] {
        let (w, h) = (self.view.w, self.view.h);
        let tall = self.view.portrait();
        let foot = if tall { 74.0 } else { 16.0 };
        let (big, small) = (40.0, 31.0);
        // The action in the corner, dodge beside it, throw and disc above.
        let (x, y) = (w - 14.0 - big, h - foot - big);
        let mut p = [(x, y, big), (x - big - 12.0 - small, y + big - small, small), (x + big - small, y - big - 12.0 - small, small), (x - big - 12.0 - small, y - big - 12.0 - small, small)];
        if self.gest.swap { for q in p.iter_mut() { q.0 = w - q.0 } }
        p
    }
    pub fn touch_ui(&mut self, u: f32) {
        let pads = self.pads();
        let deed = self.world.deed();
        let plan = self.place.filter(|&j| Self::planned(j));
        let bad = if plan.is_some() { self.plan_bad(true) } else { 0 };
        let leap = self.leap(self.stick_dir());
        let (w, h) = (self.view.w, self.view.h);
        let tall = self.view.portrait();
        let world = &self.world;
        let ui = &mut self.ui;
        // The host draws rects and text only, so a disc is a stack of strips.
        let pad = |ui: &mut Ui, (x, y, r): (f32, f32, f32), col: u32, a: f32| {
            let (n, x, y) = ((r / 2.0).round() as i32, x.round(), y.round());
            for k in 0..n {
                let l = ((n * n) as f32 - (k as f32 - n as f32 * 0.5 + 0.5).powi(2) * 4.0).max(0.0).sqrt() / n as f32 * r;
                ui.rect(x - l.round(), y - n as f32 * 2.0 + k as f32 * 4.0, l.round() * 2.0, 4.0, c(col, a));
            }
        };
        let label = |ui: &mut Ui, (x, y, r): (f32, f32, f32), name: &str, note: &str, a: f32| {
            let fs = 16.0f32.min((r * 2.0 - 6.0) / (name.len() as f32 * 0.54));
            ui.text(1, true, x, y - fs * if note.is_empty() { 0.55 } else { 0.95 }, fs, c(0xffffff, a), name);
            if !note.is_empty() { let fs = 11.0f32.min((r * 2.0 - 4.0) / (note.len() as f32 * 0.46)); ui.text(1, false, x, y + 4.0, fs, c(0xffffff, a * 0.85), note) }
        };
        let hit = |ui: &mut Ui, id: u16, (x, y, r): (f32, f32, f32)| ui.hit(id, x - r - 5.0, y - r - 5.0, r * 2.0 + 10.0, r * 2.0 + 10.0, false);
        // Under each button how far it is from being ready.
        let bar = |ui: &mut Ui, (x, y, r): (f32, f32, f32), k: f32, col: u32| if k < 1.0 { ui.rect(x - r * 0.6, y + r - 8.0, r * 1.2, 3.0, c(0x0b1018, 0.8)); ui.rect(x - r * 0.6, y + r - 8.0, r * 1.2 * (k * 12.0).floor() / 12.0, 3.0, c(col, 1.0)) };
        if let Some(j) = plan {
            pad(ui, pads[0], if bad == 0 { 0x2f8a5c } else { 0x5a3a3a }, 0.92);
            label(ui, pads[0], if bad == 0 { if gate_ui::own(j) { "Build" } else { "Here" } } else { ["", "Too far", "No room", "No parts"][bad as usize & 3] }, "", 1.0);
            hit(ui, B_PUT, pads[0]);
            if j != crate::mate::J_OWN_MINE { pad(ui, pads[2], 0x2a5a7a, 0.9); label(ui, pads[2], "Turn", "", 1.0); hit(ui, B_SPIN, pads[2]) }
            pad(ui, pads[3], 0x3a4456, 0.9);
            label(ui, pads[3], "Done", "", 1.0);
            hit(ui, B_STOP, pads[3]);
        } else {
            // Always there, so that the thumb knows the place.
            let on = deed.unwrap_or(Act { name: "", note: "", col: crate::style::CONTROL });
            pad(ui, pads[0], on.col, if deed.is_some() { 0.94 } else { 0.3 });
            if deed.is_some() { label(ui, pads[0], on.name, on.note, 1.0) }
            hit(ui, B_KNIFE, pads[0]);
            if !world.lab {
                let d = &world.seeker;
                let ready = matches!(d.state, D_READY | D_LOCK);
                pad(ui, pads[3], if d.state == D_LOCK { 0x8a3040 } else { 0x1f4a66 }, if ready { 0.8 } else { 0.35 });
                label(ui, pads[3], "Disc", if d.state == D_LOCK { "let go" } else if ready { "hold" } else { "" }, if ready { 1.0 } else { 0.5 });
                bar(ui, pads[3], match d.state { D_READY => 1.0, D_LOCK => d.n as f32 / world.max_locks() as f32, D_CHARGE => 1.0 - d.cd / world.charge_time(), _ => 0.0 }, 0x6fd8ff);
                hit(ui, B_SEEK, pads[3]);
            }
            let k = if self.big && world.has_big() { 1.0 - world.pl.big_cd / BIG_COOLDOWN } else { 1.0 - world.pl.lob_cd / world.lob_cooldown() };
            let none = !world.lab && !self.big && [world.pl.nades, world.pl.flashes, world.pl.smokes, world.pl.mines, world.pl.wires][self.toss as usize % 5] == 0;
            pad(ui, pads[2], 0x7a5a1f, if none { 0.3 } else { 0.8 });
            label(ui, pads[2], "Throw", if none { "" } else { "drag" }, if none { 0.5 } else { 1.0 });
            bar(ui, pads[2], k, 0xffc14d);
            hit(ui, B_LOB, pads[2]);
        }
        pad(ui, pads[1], 0x2a5a4c, 0.78);
        label(ui, pads[1], if leap { "Jump" } else { "Dodge" }, "", 1.0);
        bar(ui, pads[1], 1.0 - world.pl.dash_cd / DASH_COOLDOWN, crate::style::ACCENT);
        hit(ui, B_JUMP, pads[1]);

        // What is in hand, and what a throw throws. A tap changes it.
        let reload = world.pl.mag_t > 0.0;
        let full = world.pl.mag as f32 / world.mag_cap() as f32;
        let (cw, ch) = (if tall { (w - 44.0) * 0.5 } else { ((w - 206.0) * 0.32).clamp(110.0, 150.0) }, 42.0);
        let x0 = if tall { 14.0 } else {
            let start = (w * 0.5 - cw - 8.0).min(w - 186.0 - 2.0 * cw - 16.0).max(6.0);
            if self.gest.swap { w - start - 2.0 * cw - 16.0 } else { start }
        };
        let y = h - if tall { 58.0 } else { 50.0 };
        let left = [world.pl.nades, world.pl.flashes, world.pl.smokes, world.pl.mines, world.pl.wires][self.toss as usize % 5];
        let big = self.big && world.has_big();
        for (k, id) in [B_WEAPON, B_THROW].into_iter().enumerate() {
            let x = x0 + k as f32 * (cw + 16.0);
            let (name, t) = if k == 0 {
                let t = if world.pl.weapon == SWORD { Txt::new() } else { let t = Txt::new().i(world.pl.mag as i64); if world.lab { t } else { t.s(" / ").i(world.pl.spare[world.pl.weapon] as i64) } };
                (if reload { "Reloading" } else { ARMS[world.pl.weapon].name }, t)
            } else { (if big { "Big bomb" } else { ["Grenade", "Flash", "Smoke", "Mine", "Tripwire"][self.toss as usize % 5] }, if world.lab || big { Txt::new() } else { Txt::new().i(left as i64) }) };
            ui.rect(x, y, cw, ch, c(0x182338, 0.85));
            let col = if k == 1 { 0xffc14d } else if full > 0.27 && !reload { 0xffe9b0 } else { 0xff8a6a };
            ui.text(0, true, x + 9.0, y + 11.0, 14.5f32.min((cw - 74.0) / (name.len() as f32 * 0.53)), INK, name);
            ui.text(2, true, x + cw - 9.0, y + 11.0, 14.5, c(col, 1.0), t.str());
            let q = if k == 1 { 1.0 } else if reload { 0.999 - world.pl.mag_t / world.reload_time() } else { full.clamp(0.0, 1.0) };
            ui.rect(x, y + ch - 3.0, cw * (q * 12.0).ceil() / 12.0, 3.0, c(col, 1.0));
            ui.hit(id, x, y - 3.0, cw, ch + 9.0, false);
        }
        let _ = u;
        // The thumb's own pad, and where to put it before it is there.
        if let Some((a, b)) = self.gest.stick() {
            let r = world.tune[STICK_RADIUS];
            pad(ui, (a.x, a.y, r), crate::style::ACCENT, 0.12);
            pad(ui, (b.x, b.y, 20.0), crate::style::ACCENT, 0.4);
        } else if self.rec.hints & (1 << H_MOVE | 1 << H_SHOOT) != 1 << H_MOVE | 1 << H_SHOOT {
            let y = h - if tall { 290.0 } else { 104.0 };
            for (k, name, left) in [(H_MOVE, "move", true), (H_SHOOT, "aim and fire", false)] {
                if self.rec.hints & 1 << k != 0 { continue }
                let x = if left != self.gest.swap { w * 0.18 } else { w * 0.64 };
                pad(ui, (x, y, 44.0), crate::style::ACCENT, 0.12);
                ui.text(1, true, x, y - 8.0, 13.0, c(0xffffff, 0.75), name);
            }
        }
    }
    fn stick_dir(&self) -> V2 { self.gest.stick().map_or(V2::ZERO, |(a, b)| { let d = b - a; if d.len() > 9.0 { d.norm() } else { V2::ZERO } }) }
}
