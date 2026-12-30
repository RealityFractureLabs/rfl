// The gate on screen: what is said, the act and the machine, and building.
use super::*;
use crate::mate::{J_OWN_GUN, J_OWN_MINE, J_OWN_WALL};
use crate::mission::B_GATE_ID;
use crate::stand::*;
use crate::story;
use crate::view::View;

const B_RAISE: u16 = B_GATE_ID;
/// Barricade, sentry gun, mine.
const B_THING: u16 = B_GATE_ID + 1;
const B_EARLY: u16 = B_GATE_ID + 4;
const B_SAY: u16 = B_GATE_ID + 5;
const B_FORGE: u16 = B_GATE_ID + 8;
pub const B_GATE_LAST: u16 = B_GATE_ID + 8;
const THINGS: [(u8, &str, i32); 3] = [(J_OWN_WALL, "Barricade", WALL_COST), (J_OWN_GUN, "Sentry gun", GUN_COST), (J_OWN_MINE, "Mine", MINE_COST)];

pub fn own(j: u8) -> bool { matches!(j, J_OWN_WALL | J_OWN_GUN | J_OWN_MINE) }

impl Game {
    pub fn gate_press(&mut self, id: u16) {
        match id {
            B_RAISE => { self.raise = !self.raise; self.place = None }
            B_EARLY => if self.world.stand.act == PREPARE { self.world.stand.t = self.world.stand.t.min(3.0) },
            B_FORGE => self.open_shop(true),
            _ if (B_THING..B_THING + 3).contains(&id) => self.ask_place(THINGS[(id - B_THING) as usize].0),
            _ if (B_SAY..B_SAY + 3).contains(&id) => self.world.answer((id - B_SAY) as usize),
            _ => {}
        }
    }
    /// True when the key was for this.
    pub fn gate_keys(&mut self, raw: &Raw) -> bool {
        if !self.world.stand.on { return false }
        let k = [K_1, K_2, K_3].iter().position(|&k| raw.hit(k));
        if self.world.stand.talk > 0 { if let Some(k) = k { self.world.answer(k) } return true }
        if raw.hit(K_N) { self.gate_press(B_RAISE); return true }
        if raw.hit(K_ENTER) && self.world.stand.act == PREPARE { self.gate_press(B_EARLY); return true }
        if self.raise { if let Some(k) = k { self.gate_press(B_THING + k as u16) } if raw.hit(K_4) { self.open_shop(true) } if raw.hit(K_5) { self.raise = false } return true }
        false
    }
    /// The place for something to build was pointed at. More of the same can
    /// follow while there are parts.
    pub fn raise_at(&mut self, j: u8, to: V2, way: u8) {
        if self.world.build(j, to, crate::works::heading(way)) && self.co.role == 1 { self.co.placements += 1 }
        if self.world.stand.parts < THINGS.iter().find(|t| t.0 == j).map_or(1, |t| t.2) { self.place = None }
    }
    /// Where to go next, and what it is called.
    pub fn aim_of_gate(&self) -> (V2, &'static str) {
        let w = &self.world;
        let y = w.pl.p.y;
        match w.stand.act {
            ATTACK if y > 62.0 && !w.site.knows && !w.site.cut[0] => (crate::woods::WOOD_BOXES[0], "Line box 1"),
            ATTACK if y > 50.0 && !w.site.knows && !w.site.cut[1] => (crate::woods::WOOD_BOXES[1], "Line box 2"),
            ATTACK if y > 33.0 => (crate::woods::WAY_IN, "Way in"),
            ATTACK if w.known_clues() >= ENOUGH && w.stand.talk == 0 => (RADIO_AT, "Radio"),
            ATTACK => (PORTAL_AT, "Portal"),
            _ => (ENGINE, "Machine"),
        }
    }
    /// The two lines at the top: what is going on, and what to do.
    pub fn gate_status(&self) -> (u32, Txt, Txt) {
        let w = &self.world;
        let s = &w.stand;
        let left = |t: f32| t.ceil().max(0.0) as i64;
        let t = Txt::new();
        match s.act {
            ATTACK if w.pl.p.y > 31.0 => {
                let caller = w.by_id(w.watch.caller).map(|i| w.en[i].state);
                let (col, now) = if w.site.knows { (0xff7a6a, "The base knows you are coming") } else if caller == Some(crate::site::T_UP) { (0xffa14d, "One of them runs for the base. Stop them") }
                    else if caller.is_some() || s.ring > 0.0 && w.line(1) { (0xffa14d, "Somebody is on the telephone") } else { match w.alarm().0 { 2 => (0xffd84d, "They see you"), 1 => (0xffd84d, "They are looking for you"), _ => (crate::style::ACCENT, "Nobody knows you are here") } };
                (col, t.s(now), Txt::new().s(if w.site.knows { "Get past the bunkers: smoke, or in from behind" } else { "Get inside unheard, and half of them sleep on" }))
            }
            ATTACK => (0xffa14d, t.s(story::ACTS[0]).s(".  Found out: ").i(w.known_clues() as i64).s(" of ").i(CLUE_N as i64).s(".  Squads in the hall: ").i(s.squads as i64), Txt::new().s(if w.known_clues() >= ENOUGH { "Call them over their radio, or fight on" } else { "Fight through to the portal, or find out what goes on here" })),
            PREPARE => (0xffd84d, t.s("They come in ").i(left(s.t)).s(" s"), Txt::new().s(if s.peace { "Build with the soldiers around the machine" } else { "Build around the machine" })),
            SWARM => (0xff7a6a, t.s("The gate shuts in ").i(left(RULES.seal - s.t)).s(" s"), Txt::new().s("Keep them off the machine")),
            _ => (crate::style::ACCENT, t.s(story::ACTS[3]), Txt::new()),
        }
    }
    pub fn gate_hand(&self, hand: u8) -> &'static str { match hand { H_RADIO => "call them", H_BENCH => "workshop", H_CHARGE => "set the charge", H_AIM => "turn it to where you look", H_MEND => "mend it (1 part)", h => story::CLUES[(h.max(H_CLUE) - H_CLUE) as usize % CLUE_N].0.trim_start_matches("V: ") } }
    pub fn gate_hud(&mut self, w: f32, h: f32, u: f32, touch: bool) {
        let s = self.world.stand;
        let low = h < 480.0;
        let tall = self.view.portrait();
        let forge = self.co.role == 0 && self.raise && self.can_forge();
        let bad = if self.place.is_some_and(own) { self.plan_bad(touch) } else { 0 };
        // Everything that hangs over a place in the world.
        let world = &self.world;
        let ui = &mut self.ui;
        let sign = |view: &View, p: V2, z: f32| { let a = view.screen(p, z); (a.x > 40.0 && a.x < w - 40.0 && a.y > 70.0 && a.y < h - 60.0).then_some(v2(a.x.round(), a.y.round())) };
        if s.act == ATTACK {
            for k in 0..CLUE_N {
                if s.clues & 1 << k != 0 { continue }
                // Not in sight but near: an arrow at the edge of the player's ring.
                let d = CLUE_AT[k] - world.pl.p;
                if d.len() < 26.0 && (d.len() > 7.0 || !world.view[World::cell(CLUE_AT[k])]) && world.pl.alive && s.talk == 0 {
                    let q = world.pl.p + d.norm() * 2.3;
                    let a = self.view.screen(q, 0.4);
                    ui.text(1, true, a.x.round(), (a.y - 10.0).round(), 17.0, c(0x6fd8ff, 0.45 + 0.35 * (self.t * 3.0).sin().abs()), "?");
                }
                if !world.view[World::cell(CLUE_AT[k])] { continue }
                if let Some(a) = sign(&self.view, CLUE_AT[k], 0.9) { ui.text(1, true, a.x, a.y - 14.0, 18.0, c(0x6fd8ff, 0.7 + 0.3 * (self.t * 4.0).sin()), "?") }
            }
        }
        if s.act == ATTACK && world.view[World::cell(RADIO_AT)] { if let Some(a) = sign(&self.view, RADIO_AT, 1.4) { ui.text(1, true, a.x, a.y - 12.0, 13.0, c(0x6fd8ff, 0.9), "Radio") } }
        if world.view[World::cell(BENCH_AT)] { if let Some(a) = sign(&self.view, BENCH_AT, 1.4) { ui.text(1, true, a.x, a.y - 12.0, 13.0, c(0xffc14d, 0.9), "Workbench") } }
        // The machine and the gate.
        if matches!(s.act, PREPARE | SWARM) {
            let bw = (w * 0.36).min(300.0);
            let x = if tall { w * 0.5 - bw * 0.5 } else { ((w - bw) * 0.5).max(if low { 338.0 } else { 0.0 }) };
            let y = if tall { 240.0 } else if low { 46.0 } else { 101.0 };
            let k = (s.engine / RULES.engine).clamp(0.0, 1.0);
            let hot = s.engine_hit > 0.0 && (self.t * 6.0).fract() < 0.5;
            ui.rect(x - 4.0, y - 3.0, bw + 8.0, if s.act == SWARM { 27.0 } else { 16.0 }, c(crate::style::PANEL, 0.7));
            ui.rect(x, y, bw, 10.0, c(0x2a323a, 1.0));
            ui.rect(x, y, bw * k, 10.0, c(if hot { 0xffffff } else if k < 0.35 { 0xff5a4a } else { 0x6fd8ff }, 1.0));
            ui.text(0, true, x + 5.0, y - 1.5, 10.5, c(0xffffff, 1.0), "Machine");
            if s.act == SWARM { ui.rect(x, y + 13.0, bw, 8.0, c(0x2a323a, 1.0)); ui.rect(x, y + 13.0, bw * world.shut(), 8.0, c(0xb070ff, 1.0)); }
        }
        // Parts, and what they can become.
        let open = self.raise && self.place.is_none();
        let (bw, bh) = if touch { (84.0, 44.0) } else { (128.0, 32.0) };
        // On a phone in the row under the team, and what it offers below in two
        // columns, so that no thumb is in the way.
        let (x, y) = if touch { (170.0, self.row_y) } else { (14.0, h * 0.38) };
        let (lx, ly) = if touch { (14.0, y + if tall { 82.0 } else { 50.0 }) } else { (x, y + bh + 5.0) };
        let spot = |k: usize| if touch { (lx + (k % 2) as f32 * 126.0, ly + (k / 2) as f32 * 49.0) } else { (lx, ly + k as f32 * (bh + 5.0)) };
        let lw = if touch { 120.0 } else { bw + 26.0 };
        if self.co.role != 2 && !self.map && s.talk == 0 && s.act != OVER {
            let t = Txt::new().s(if touch { "Build (" } else { "N: build (" }).i(s.parts as i64).s(")");
            ui.button(B_RAISE, x, y, bw, bh, t.str(), 14.0, open || s.act == PREPARE);
            if open {
                for (k, (_, name, cost)) in THINGS.iter().enumerate() {
                    let (x, y) = spot(k);
                    let can = s.parts >= *cost;
                    let id = B_THING + k as u16;
                    ui.rect(x, y, lw, bh, c(if ui.lit(id) { crate::style::CONTROL_LIT } else { 0x182338 }, 0.95));
                    let t = if touch { Txt::new() } else { Txt::new().i(k as i64 + 1).s("  ") }.s(name).s("  ").i(*cost as i64);
                    ui.text(0, true, x + 9.0, y + bh * 0.5 - 8.0, 14.0, c(if can { 0xffffff } else { 0x6a7686 }, 1.0), t.str());
                    ui.hit(id, x, y, lw, bh + 4.0, false);
                }
                if forge { let (x, y) = spot(3); ui.button(B_FORGE, x, y, lw, bh, if touch { "Workshop" } else { "4  Workshop" }, 14.0, false) }
            } else if s.act == PREPARE && s.t > 4.0 { ui.button(B_EARLY, lx, ly, if touch { 72.0 } else { bw }, bh, if touch { "Ready" } else { "Enter: ready" }, 14.0, false) }
        }
        if let Some(j) = self.place.filter(|&j| own(j)) {
            let why = if touch { if world.stand.parts < THINGS.iter().find(|t| t.0 == j).map_or(1, |t| t.2) { 3 } else { 0 } } else { bad };
            let t = match (touch, why) { (false, 1) => "Too far away", (false, 2) => "Something is in the way", (_, 3) => "Not enough parts", (true, _) => "Drag it into place, then Build", _ if j != J_OWN_MINE => "Click to build. R or the wheel turns it, right click stops", _ => "Click to build, right click stops" };
            ui.text(1, true, w * 0.5, h * 0.24, 18.0 * u, c(if !touch && why != 0 { 0xff8a6a } else { 0xffc14d }, 1.0), t);
        }
        // A line, then what was found, then the talk.
        if s.line_t > 0.0 && s.line != 0 && world.wave_t > 1.8 && s.talk == 0 && !self.map {
            let t = story::LINES[s.line as usize % story::LINES.len()];
            let fs = (25.0 * u).min((w - 30.0) / (t.len() as f32 * 0.52));
            // On a phone clear of the team's buttons and of the arrow under them.
            let (x, y) = if tall && touch { (w * 0.5, (h * 0.31).max(290.0)) } else if touch && low { (w * 0.5, h * 0.44) } else { (w * 0.5, h * 0.31) };
            ui.text(1, true, x, y, fs, c(if matches!(s.line, 7 | 8 | 9 | 10 | 11 | 13 | 15) { 0xff7a6a } else if s.line == 4 || s.line == 12 { 0x8dffd0 } else { crate::style::GOLD }, (s.line_t * 1.5).min(1.0)), t);
        }
        if s.read_t > 0.0 && s.read > 0 && s.talk == 0 {
            let (_, name, text) = story::CLUES[(s.read - 1) as usize % CLUE_N];
            let bw = (w - 40.0).min(560.0);
            let (x, y) = ((w - bw) * 0.5, h - if low { 118.0 } else { 190.0 });
            ui.rect(x, y, bw, 82.0, c(crate::style::PANEL, 0.92));
            ui.rect(x, y, 3.0, 82.0, c(0x6fd8ff, 1.0));
            ui.text(0, true, x + 16.0, y + 9.0, 15.0, c(0x6fd8ff, 1.0), name);
            ui.wrap(0, x + 16.0, y + 30.0, bw - 30.0, 14.5, c(crate::style::TEXT, 1.0), text);
        }
        if s.talk > 0 {
            let step = &story::TALK[(s.talk - 1) as usize % story::TALK.len()];
            let bw = (w - 28.0).min(620.0);
            let rh = if touch { 46.0 } else { 38.0 };
            let bh = 100.0 + 3.0 * (rh + 6.0);
            let (x, y) = ((w - bw) * 0.5, ((h - bh) * 0.6).max(6.0));
            ui.rect(x, y, bw, bh, c(crate::style::PANEL, 0.96));
            ui.rect(x, y, bw, 3.0, c(0xffc14d, 1.0));
            ui.text(0, true, x + 18.0, y + 13.0, 14.0, c(0xffc14d, 1.0), "Their commander, on the radio");
            ui.wrap(0, x + 18.0, y + 35.0, bw - 36.0, 16.0, c(0xffffff, 1.0), step.says);
            for (k, (t, needs, _)) in step.answers.iter().enumerate() {
                let y = y + 92.0 + k as f32 * (rh + 6.0);
                let id = B_SAY + k as u16;
                let can = *needs == 0 || self.world.known_clues() >= ENOUGH;
                ui.rect(x + 12.0, y, bw - 24.0, rh, c(if !can { 0x141c2a } else if ui.lit(id) { crate::style::CONTROL_LIT } else { crate::style::CONTROL }, 1.0));
                let t = if can { Txt::new().i(k as i64 + 1).s("  ").s(t) } else { Txt::new().i(k as i64 + 1).s("  (You would have to know more)") };
                let fs = 15.0f32.min((bw - 50.0) / (t.str().len() as f32 * 0.5));
                ui.text(0, true, x + 24.0, y + rh * 0.5 - 9.0, fs, c(if can { 0xffffff } else { 0x6a7686 }, 1.0), t.str());
                if can { ui.hit(id, x + 12.0, y, bw - 24.0, rh + 4.0, true) }
            }
        }
        // The helmet lets go: the picture tears for a moment.
        if s.clear > 0.0 && s.clear < 1.0 {
            for k in 0..9 {
                let r = ((k as f32 * 12.9 + (self.t * 14.0).floor() * 7.7).sin() * 43758.5).fract().abs();
                let q = ((k as f32 * 4.1 + (self.t * 14.0).floor() * 3.3).sin() * 9631.7).fract().abs();
                ui.rect(w * q * 0.7, h * r, w * (0.15 + 0.4 * q), 3.0 + 14.0 * q, c([0x8dffd0, 0xff5fa2, 0xffffff][k % 3], (1.0 - s.clear) * 0.4));
            }
        }
    }
    /// The heading and the two lines below it at the end.
    pub fn gate_end(&self) -> (&'static str, &'static str, Txt) {
        let s = &self.world.stand;
        let (won, sec) = (self.world.site.won, self.world.wave_t as i64);
        (if won { "The gate is shut" } else if s.engine <= 0.0 { "The machine is lost" } else { "Nobody is left" }, if won { story::WON[s.peace as usize] } else { story::LOST[(s.engine > 0.0) as usize] },
            Txt::new().i(sec / 60).s(" min ").i(sec % 60).s(" s   ").i(s.killed as i64).s(" creatures   ").i(self.world.site.kills as i64).s(" others down"))
    }
}
