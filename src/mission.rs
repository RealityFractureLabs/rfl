// The compound on screen: choosing the five, what is shown while they are at
// it, the map from above, and how it ended.
use super::*;
use crate::site::*;
use crate::team::*;

pub const B_SITE: u16 = 33;
const B_START: u16 = 34;
/// The other mission, and the buttons it has of its own from here on.
pub const B_GATE: u16 = 89;
pub const B_GATE_ID: u16 = 90;
const B_ROLL: u16 = 35;
pub(super) const B_MAP: u16 = 36;
pub(super) const B_SWITCH: u16 = 37;
const B_RETRY: u16 = 38;
const B_TEAM: u16 = 39;
const B_HOLD: u16 = 88;
const B_MEM: u16 = 64;
const B_TURN: u16 = 70;
const B_CLASS: u16 = 80;
/// A row of the menu that is no order: the player goes on as them.
pub const J_BE: u8 = 98;
/// Metres of the hill that the map shows at once.
const STRIP: f32 = 92.0;

/// What the start of a mission says, one after the other.
const TIPS: [(&str, &str); 4] = [
    ("Tap Switch to play somebody else. Tap a name, then the ground: they go there", "T plays somebody else. 1 to 5 picks one of them, right click places them in turn, held down it sends whoever is closest"),
    ("Map shows the hill: tap a name, then where they should stand", "M opens the map: pick somebody, then click where they should stand"),
    ("Cut a line box and no guard house below it can call the big house", "Cut a line box and no guard house below it can call the big house"),
    ("Nobody hears the sniper rifle. Tap a name, then a guard, and they see to them", "Nobody hears the sniper rifle. Pick somebody and right click a guard: they see to them"),
];

/// What stands on the map, and where.
const GATE_NAMES: [(&str, V2); 6] = [("Post", v2(9.0, 81.0)), ("Bunkers", v2(0.0, 47.0)), ("Workshop", v2(-14.5, 25.5)), ("Radio house", v2(14.5, 25.5)), ("Machine", v2(0.0, -8.0)), ("Portal", v2(0.0, -44.0))];
const HILL_NAMES: [(&str, V2); 4] = [(STATIONS[0], v2(8.0, 105.0)), (STATIONS[1], v2(-10.0, 39.0)), (STATIONS[2], v2(12.5, -55.5)), ("Big house", v2(0.0, -131.0))];
const GATE_TIPS: [(&str, &str); 6] = [
    ("Tap Switch to play somebody else. Tap a name, then the ground: they go there", "T plays somebody else. 1 to 5 picks one of them, right click places them in turn, held down it sends whoever is closest"),
    ("Two boxes cut their telephones. Whoever sees you will call or run for help", "Two boxes cut their telephones: hold V there. Whoever sees you will call or run for help"),
    ("Bunkers ahead. Stay out of the searchlights, or shoot them out", "Bunkers ahead. Stay out of the searchlights, or shoot them out"),
    ("Something is wrong here. Look for the blue question marks", "Something is wrong here. Look for the blue question marks"),
    ("Squads come out of the hall. Fight from cover, and let the team hold a wall with you", "Squads come out of the hall. Fight from cover, and let the team hold a wall with you"),
    ("Map shows the whole base: tap a name, then where they should stand", "M opens the map: pick somebody, then click where they should stand"),
];

fn title(f: &Fighter) -> Txt { let mut t = Txt::new(); for s in f.title().into_iter().filter(|s| !s.is_empty()) { t = if t.str().is_empty() { t.s(s) } else { t.s(" ").s(s) } } t }

impl Game {
    pub fn mission(&mut self) { self.set_out(None) }
    /// A mission from its start, or the gate from where the portal gave way.
    fn set_out(&mut self, held: Option<(bool, i32)>) {
        let s = self.next_seed();
        self.world.reset(s);
        if let Some((peace, parts)) = held { self.world.hold_again(self.team, peace, parts) } else if self.gate { self.world.start_stand(self.team) } else { self.world.start_site(self.team) }
        self.raise = false;
        self.place = None;
        self.who = u8::MAX;
        self.synth.playing = true;
        self.save_due = true;
        self.go(Screen::Play);
        self.map_y = self.world.pl.p.y;
    }
    pub fn mission_press(&mut self, id: u16) {
        match id {
            B_GATE | B_SITE | B_TEAM => {
                if id != B_TEAM { self.gate = id == B_GATE }
                self.crewing = false;
                self.world.site.on = false; self.demo(); self.go(Screen::Team)
            }
            B_START if self.crewing => { self.crew = self.take; self.start(false) }
            B_START | B_RETRY => self.mission(),
            B_HOLD => { let s = self.world.stand; if s.kept >= 0 { self.set_out(Some((s.peace, s.kept))) } }
            B_ROLL => { let s = self.next_seed(); self.team = roll_team(&mut Rng::new(s)); self.save_due = true }
            B_MAP => self.open_map(!self.map),
            B_SWITCH => self.switch(),
            _ if (B_MEM..B_MEM + TEAM as u16).contains(&id) => self.sel = (id - B_MEM) as usize,
            _ if (B_TURN..B_TURN + 8).contains(&id) => { let k = (id - B_TURN) as usize; self.team[self.sel].turn(k / 2, if k % 2 == 0 { -1 } else { 1 }); self.save_due = true }
            _ if (B_CLASS..B_CLASS + CLASSES.len() as u16).contains(&id) => { self.team[self.sel] = CLASSES[(id - B_CLASS) as usize].1; self.save_due = true }
            _ => {}
        }
    }
    pub fn open_map(&mut self, on: bool) {
        if !self.world.site.on || self.screen != Screen::Play { return }
        self.map = on;
        self.map_y = self.world.pl.p.y - 30.0;
        self.menu = None;
        self.place = None;
    }
    /// Goes on as whoever is picked, or as the next one who can stand.
    pub fn switch(&mut self) {
        let w = &mut self.world;
        if !w.site.on || !w.pl.alive { return }
        let me = w.site.me as usize;
        let up = |w: &World, k: usize| w.mates[k].live && w.mates[k].down <= 0.0 && !w.mates[k].remote;
        let one = (0..MAX_MATES).find(|&k| self.who == 1 << k && up(w, k));
        let next = (1..TEAM).map(|d| (me + d) % TEAM).find_map(|f| (0..MAX_MATES).find(|&k| w.mates[k].f as usize == f && up(w, k)));
        if let Some(k) = one.or(next) { if w.swap_to(k) { self.who = u8::MAX; self.who_t = 9.0; self.menu = None; self.place = None; self.map_y = w.pl.p.y - 30.0 } }
    }
    /// Which of the squad's places fighter number `f` has.
    fn slot(&self, f: usize) -> Option<usize> { (0..MAX_MATES).find(|&k| self.world.mates[k].live && self.world.mates[k].f as usize == f) }

    /// Keys that mean something else here. True when that was all.
    pub fn mission_keys(&mut self, raw: &Raw) -> bool {
        if self.gate_keys(raw) { return true }
        if raw.hit(K_N) && self.menu.is_none() { self.open_shop(true); return true }
        if raw.hit(K_T) { self.switch() }
        if self.menu.is_some() { return false }
        for (f, &key) in [K_1, K_2, K_3, K_4, K_5].iter().enumerate() {
            if raw.hit(key) { if let Some(k) = self.slot(f) { self.call(1 << k, None) } return true }
        }
        false
    }
    /// The map takes clicks, the wheel, and up and down while it is open.
    pub fn map_input(&mut self, raw: &mut Raw, dt: f32) {
        if !self.map { return }
        if self.screen != Screen::Play || !self.world.site.on || !self.world.pl.alive { self.map = false; return }
        let by = (raw.held(K_S | K_DOWN) as i32 - raw.held(K_W | K_UP) as i32) as f32;
        self.map_y = (self.map_y + by * dt * 110.0 + raw.wheel.clamp(-3.0, 3.0) * 12.0).clamp(-self.world.hh + STRIP * 0.5, self.world.hh - STRIP * 0.5);
        raw.wheel = 0.0;
        raw.keys &= !(K_W | K_A | K_S | K_D | K_UP | K_DOWN);
        raw.pressed &= !(K_W | K_A | K_S | K_D | K_UP | K_DOWN);
        let mut at = None;
        if raw.flags & F_TOUCH == 0 { if raw.btn_p & 3 != 0 { at = Some(self.mouse) } raw.btn = 0; raw.btn_p = 0 }
        else { if let Some(t) = raw.touches[..raw.nt].iter().find(|t| t.flags & 1 != 0) { at = Some(v2(t.x, t.y)) } raw.nt = 0 }
        let Some(p) = at else { return };
        let (x, y, z) = self.map_at();
        let to = v2((p.x - x) / z - self.world.hw, (p.y - y) / z + self.map_y - STRIP * 0.5);
        if to.x.abs() > self.world.hw + 1.0 {
            // The thin strip beside it is the whole hill.
            if p.x > x + self.world.hw * 2.0 * z + 4.0 && p.x < x + self.world.hw * 2.0 * z + 40.0 { self.map_y = ((p.y - y) / (STRIP * z) - 0.5) * 2.0 * self.world.hh } else { self.map = false }
            return;
        }
        // Somebody of the team is picked, anybody else is somebody to go for.
        if let Some(k) = (0..MAX_MATES).find(|&k| self.world.mates[k].live && (self.world.mates[k].p - to).len() < 9.0 / z) { self.call(1 << k, None); self.menu = None; return }
        let foe = self.world.en.iter().filter(|e| e.live && e.foe && (e.shown || e.tag) && (e.p - to).len() < 8.0 / z).min_by(|a, b| (a.p - to).len2().total_cmp(&(b.p - to).len2())).map(|e| e.id);
        self.sent = Some((to, foe));
    }
    /// Left, top, and pixels for a metre.
    fn map_at(&self) -> (f32, f32, f32) {
        let (w, h) = (self.view.w, self.view.h);
        let tall = self.view.portrait();
        // Upright, the names and buttons stay free above it.
        let top = if h < 480.0 { 56.0 } else if tall { 240.0 } else { 92.0 };
        let z = ((h - top - 46.0) / STRIP).min((w - 76.0) / (self.world.hw * 2.0)).max(1.8);
        let wide = self.world.hw * 2.0 * z;
        // On a wide screen it leaves the team's cards free.
        let mid = if w > 1000.0 && w > h * 1.4 { w * 0.655 } else if h < 480.0 { w * 0.5 + 34.0 } else { w * 0.5 - 18.0 };
        ((mid - wide * 0.5).round(), top, z)
    }

    // ---- choosing ----------------------------------------------------------

    pub fn team_ui(&mut self, w: f32, h: f32, u: f32) {
        let (team, gate) = (self.team, self.gate);
        let (run, take) = (self.crewing, self.take as usize);
        let ui = &mut self.ui;
        ui.rect(0.0, 0.0, w, h, c(crate::style::SCRIM, 0.86));
        let wide = w > h * 1.05;
        let all = (w - 28.0).min(980.0 * u);
        let x0 = ((w - all) * 0.5).round();
        let low = h < 520.0;
        let mut y = if low { 8.0 } else { (h * 0.05).max(if x0 < 176.0 { 58.0 } else { 16.0 }) };
        // Drawn last but found first by the enter key.
        let (bh, foot) = ((46.0 * u).max(40.0), h - (46.0 * u).max(40.0) - if low { 6.0 } else { 18.0 });
        let bw = ((all - 16.0) / 3.0).min(260.0);
        ui.button(B_START, x0 + all - bw, foot, bw, bh, if run { "Start the run" } else { "Start the mission" }, 17.0 * u, true);
        ui.button(crate::forge_ui::B_SHOP, (x0 + all).min(if y < 54.0 { w - 62.0 } else { w }) - 130.0, y, 130.0, if low { 34.0 } else { 40.0 }, "Workshop", 15.0, false);
        ui.button(B_ROLL, x0 + all - bw * 2.0 - 8.0, foot, bw, bh, "Random team", 16.0 * u, false);
        ui.button(B_QUIT, x0, foot, (bw * 0.7).min(all - bw * 2.0 - 16.0), bh, "Back", 16.0 * u, false);
        let hx = if low { x0 + 150.0 } else { x0 };
        ui.text(0, true, hx, y, if low { 18.0 } else { 30.0 * u }, c(crate::style::ACCENT, 1.0), if run { "A run with a team" } else if gate { crate::story::MISSION } else { "The compound" });
        y += if low { 22.0 } else { 40.0 * u };
        if !low || wide { y += ui.wrap(0, hx, y, all - (hx - x0) - 140.0, if low { 12.0 } else { 14.5 * u }, c(0xc4d2de, 1.0), if run { "Right click places one soldier after the other, each with a sound of their own. Hold it down and whoever is closest goes, or drag a soldier to a place; two left clicks while you hold him mark the edges of his sector of fire. Point at one for more orders. They stay and watch your back. Right click a soldier to pick just that one; pick one and right click yourself to keep them with you." } else if gate { crate::story::BRIEF } else { "Three guard houses stand on the way up to a big house. Fetch the plans from it and get out on the far side. If one guard house gets word up the hill, the big house digs in: cut the lines, stop the runners, or fight your way in." }) }
        y += if low { 5.0 } else { 14.0 };
        // In a run the first card says how many come along.
        let cw = (all - 8.0 * (TEAM - 1) as f32) / TEAM as f32;
        let ch = if low { 40.0 } else { 62.0 * u };
        for (k, f) in team.iter().enumerate() {
            let (x, id) = (x0 + k as f32 * (cw + 8.0), B_MEM + k as u16);
            if run && k == 0 {
                let b = (cw * 0.3).min(44.0);
                ui.button(B_FEWER, x, y, b, ch, "-", 20.0, false);
                ui.button(B_MORE, x + cw - b, y, b, ch, "+", 20.0, false);
                ui.text(1, true, x + cw * 0.5, y + ch * 0.12, (22.0 * u).min(cw * 0.2), c(crate::style::ACCENT, 1.0), Txt::new().i(take as i64).str());
                ui.text(1, false, x + cw * 0.5, y + ch * 0.62, (12.0 * u).min(cw * 0.12), c(crate::style::FAINT, 1.0), "along");
                continue;
            }
            if run && k > take { ui.rect(x, y, cw, ch, c(0x101a28, 0.7)); continue }
            let on = self.sel == k;
            ui.rect(x, y, cw, ch, c(if on { 0x2a5a4c } else if ui.lit(id) { crate::style::CONTROL_LIT } else { 0x182338 }, 1.0));
            if on { ui.rect(x, y, cw, 3.0, c(crate::style::ACCENT, 1.0)) }
            let t = Txt::new().i(k as i64 + if run { 0 } else { 1 }).s(" ").s(CALLED[k]);
            ui.text(0, true, x + 9.0, y + ch * 0.14, (15.0 * u).min(cw * 0.17), INK, t.str());
            let t = title(f);
            let fs = (13.0 * u).min((cw - 14.0) / (t.str().len() as f32 * 0.52));
            ui.text(0, false, x + 9.0, y + ch * 0.55, fs, c(0x8dffd0, 1.0), t.str());
            if !low { let fs = (12.0 * u).min((cw - 14.0) / 8.0); ui.text(0, false, x + 9.0, y + ch * 0.76, fs, c(crate::style::FAINT, 1.0), ARMS[f.arm as usize].name) }
            ui.hit(id, x, y, cw, ch, true);
        }
        y += ch + if low { 6.0 } else { 16.0 };
        // Mixes that are known to work, as a start.
        let n = CLASSES.len() as f32;
        let (pw, ph) = ((all - 6.0 * (n - 1.0)) / n, if low { 30.0 } else { 34.0 * u });
        for (k, (name, f)) in CLASSES.iter().enumerate() {
            let (x, id) = (x0 + k as f32 * (pw + 6.0), B_CLASS + k as u16);
            let on = team[self.sel] == *f;
            ui.rect(x, y, pw, ph, c(if on { 0x35507a } else if ui.lit(id) { crate::style::CONTROL_LIT } else { crate::style::CONTROL }, 1.0));
            ui.text(1, true, x + pw * 0.5, y + ph * 0.5 - 8.0, (14.0 * u).min(pw * 0.2), INK, name);
            ui.hit(id, x, y, pw, ph, true);
        }
        y += ph + if low { 6.0 } else { 14.0 };
        // The four traits of the one who is picked.
        let f = team[self.sel];
        let main = MAINS.iter().find(|m| m.0 == f.arm as usize).unwrap_or(&MAINS[0]);
        let rows = [("Body", BODIES[f.body as usize].name, BODIES[f.body as usize].text), ("Weapon", ARMS[main.0].name, main.1), ("Craft", CRAFTS[f.craft as usize].name, CRAFTS[f.craft as usize].text), ("Talent", TALENTS[f.talent as usize].name, TALENTS[f.talent as usize].text)];
        let sums = if low { 0.0 } else { 34.0 * u };
        let rh = ((foot - 10.0 - sums - y) / 4.0).min(if wide { 64.0 * u } else { 84.0f32.max(64.0 * u) });
        let mid = if wide { (all * 0.42).min(400.0 * u) } else { all };
        for (k, (what, name, text)) in rows.iter().enumerate() {
            let ry = y + k as f32 * rh;
            let bh = if wide { rh - 8.0 } else { (rh * 0.5).min(44.0) };
            let bw = 44.0;
            let label = if wide { 78.0 * u } else { 62.0 };
            ui.text(0, false, x0, ry + bh * 0.5 - 8.0, 14.0 * u.min(1.1), c(crate::style::FAINT, 1.0), what);
            ui.button(B_TURN + k as u16 * 2, x0 + label, ry, bw, bh, "<", 18.0, false);
            ui.rect(x0 + label + bw, ry, mid - label - bw * 2.0, bh, c(0x101a28, 1.0));
            ui.text(1, true, x0 + label + (mid - label) * 0.5, ry + bh * 0.5 - 9.0, 16.0 * u.min(1.1), INK, name);
            ui.button(B_TURN + k as u16 * 2 + 1, x0 + mid - bw, ry, bw, bh, ">", 18.0, false);
            let fs = if low { 12.5 } else { 14.0 * u };
            if wide { ui.wrap(0, x0 + mid + 16.0, ry + if text.len() as f32 * fs * 0.5 > all - mid - 16.0 { bh * 0.5 - fs * 1.3 } else { bh * 0.5 - fs * 0.6 }, all - mid - 16.0, fs, c(0xc4d2de, 1.0), text); }
            else if rh > 50.0 { ui.wrap(0, x0 + label, ry + bh + 3.0, all - label, 11.5, c(0xc4d2de, 1.0), text); }
        }
        if !low {
            let b = f.build();
            let word = |k: f32, a: [&'static str; 5]| a[if k < 0.7 { 0 } else if k < 0.95 { 1 } else if k < 1.1 { 2 } else if k < 1.4 { 3 } else { 4 }];
            let t = Txt::new().s("Takes ").i(b.hp as i64).s(if b.hp == 1 { " hit, " } else { " hits, " }).s(word(b.speed, ["very slow", "slow", "normal pace", "fast", "fast"])).s(", recoil ").s(word(b.recoil, ["hardly any", "little", "normal", "strong", "very strong"])).s(", ").s(word(b.show, ["very hard to notice", "hard to notice", "seen as usual", "easy to notice", "easy to notice"]));
            ui.text(0, true, x0, y + rh * 4.0 + 8.0, 14.0 * u, c(crate::style::GOLD, 1.0), t.str());
        }
    }

    // ---- while they are at it ----------------------------------------------

    /// Where to go next, and what it is called.
    fn aim_of_site(&self) -> (V2, &'static str) {
        let w = &self.world;
        if w.stand.on { return self.aim_of_gate() }
        let y = w.pl.p.y;
        if w.site.got { return (EXIT, "Way out") }
        if !w.site.knows {
            for (k, name) in ["Line box 1", "Line box 2", "Line box 3"].into_iter().enumerate() { if !w.site.cut[k] && y > [62.0, 33.0, -60.0][k] { return (BOX_AT[k], name) } }
        }
        if w.term.live && w.term.open < 0.0 && y > GATE.y && w.cover.iter().any(|c| c.live && c.surf == Surf::Steel && c.locked) { return (w.term.at, "Gate computer") }
        (PLANS_AT, "Plans")
    }
    pub fn mission_hud(&mut self, w: f32, h: f32, u: f32, touch: bool) {
        let (goal, name) = self.aim_of_site();
        let gate = self.world.stand.on.then(|| self.gate_status());
        let scan = self.scanner_at();
        let map = self.map;
        let hand_t = self.gate_hand(self.world.handy());
        let map_z = self.map_at();
        let world = &self.world;
        let s = &world.site;
        let ui = &mut self.ui;
        let lx = if touch { 14.0 } else { 168.0 };
        let tall = self.view.portrait();
        ui.text(0, true, lx, 11.0, 17.0 * u, INK, if s.on && world.stand.on { crate::story::MISSION } else { "The compound" });
        // The team: a card each, always in the same order.
        let (cw, ch) = if touch { (58.0, 42.0) } else { (74.0 * u.min(1.1), 40.0) };
        // Upright, all this stays left of the scanner.
        let free = if tall && world.scan { scan.1 - 10.0 } else { w };
        let cw = if tall { cw.min((free - 14.0) / TEAM as f32 - 5.0) } else { cw };
        let top = if tall { 136.0 } else { 52.0 };
        let x0 = if tall { 14.0 } else { lx };
        for f in 0..TEAM {
            let x = x0 + f as f32 * (cw + 5.0);
            let mine = s.me as usize == f;
            let k = (0..MAX_MATES).find(|&k| world.mates[k].live && world.mates[k].f as usize == f);
            let m = k.map(|k| &world.mates[k]);
            let picked = k.is_some_and(|k| self.who == 1 << k);
            let gone = !mine && m.is_none();
            let down = m.is_some_and(|m| m.down > 0.0);
            ui.rect(x, top, cw, ch, c(if mine { 0x2f7a5c } else if picked { 0x35507a } else { 0x101a28 }, if gone { 0.4 } else { 0.88 }));
            if picked { ui.rect(x, top + ch - 2.0, cw, 2.0, c(0xffffff, 1.0)) }
            let t = if touch { Txt::new() } else { Txt::new().i(f as i64 + 1).s(" ") }.s(CALLED[f]);
            let ink = if gone { 0x6a7686 } else if down && (self.t * 5.0).fract() < 0.5 { 0xff5a6a } else { 0xffffff };
            ui.text(0, true, x + 6.0, top + 4.0, 13.0, c(ink, 1.0), t.str());
            let (hp, most) = if mine { (world.pl.hp, world.pl.max_hp) } else { (m.map_or(0, |m| m.hp), s.pack[f].max_hp) };
            if gone || down { let t = if gone { Txt::new().s("lost") } else { Txt::new().s("down ").i(m.map_or(0.0, |m| m.down).ceil() as i64) }; ui.text(0, false, x + 6.0, top + 21.0, 12.0, c(if gone { 0x6a7686 } else { 0xff8a6a }, 1.0), t.str()) }
            else {
                for i in 0..most.min(8) { ui.rect(x + 6.0 + i as f32 * 7.0, top + 22.0, 5.0, 4.0, c(if i < hp { 0x8dffd0 } else { 0x3a4a56 }, 1.0)) }
                let t = s.team[f].title();
                let t = t.iter().find(|s| !s.is_empty()).unwrap_or(&"");
                ui.text(0, false, x + 6.0, top + 27.0, 10.5, c(crate::style::SOFT, 1.0), if m.is_some_and(|m| m.hush) { "quiet" } else { t });
            }
            if let (Some(k), false) = (k, self.panel) { ui.hit(B_PICK + k as u16, x, top - 4.0, cw + 4.0, ch + 8.0, false) }
        }
        // The lines, as far as they matter still.
        if !s.knows && !tall && !world.stand.on {
            let y = top + ch + 7.0;
            let mut x = x0;
            ui.rect(x0 - 5.0, y - 2.0, (cw + 5.0) * TEAM as f32, 19.0, c(crate::style::PANEL, 0.6));
            for (k, n) in STATIONS.iter().enumerate() {
                let live = world.line(k);
                ui.rect(x, y + 4.0, 7.0, 7.0, c(if live { 0xff6a4a } else { crate::style::ACCENT }, 1.0));
                let t = Txt::new().s(n).s(if live { "" } else { " cut off" });
                ui.text(0, false, x + 11.0, y, 12.0, c(if live { 0xd6b8ae } else { 0x9fd8c4 }, 1.0), t.str());
                x += 22.0 + t.str().len() as f32 * 6.0;
            }
        }
        // What they know up there, then what to do.
        let (a, n) = world.alarm();
        let caller = world.by_id(world.watch.caller).map(|i| &world.en[i]);
        let (col, t) = if s.knows { (0xff7a6a, if s.left > 0 { Txt::new().s("The big house knows. Squads to come: ").i(s.left as i64) } else { Txt::new().s("The big house knows") }) }
            else if caller.is_some_and(|e| e.state == T_UP) { (0xffa14d, Txt::new().s("A runner is on the way to the house")) }
            else if caller.is_some() { (0xffa14d, Txt::new().s("One of them goes for the telephone")) }
            else { match a { 2 => (0xffd84d, Txt::new().s("They see you")), 1 => (0xffd84d, Txt::new().i(n as i64).s(" searching")), _ => (crate::style::ACCENT, Txt::new().s("Nobody knows you are here")) } };
        let (col, t) = if let Some(g) = &gate { (g.0, Txt::new().s(g.1.str())) } else { (col, t) };
        let y = if tall { 62.0 } else { 7.0 };
        let fs = if h < 480.0 { 13.0 } else { 15.0 * u.min(1.1) };
        let cx = if !tall && w * 0.5 < lx + 5.0 * (cw + 5.0) - 80.0 { w * 0.62 } else { free * 0.5 };
        ui.rect(cx - 205.0f32.min(free * 0.5 - 6.0), y - 5.0, 410.0f32.min(free - 12.0), if tall { 72.0 } else { fs * 2.6 + 10.0 }, c(crate::style::PANEL, 0.6));
        let fit = |t: &str| fs.min((free - 24.0) / (t.len() as f32 * 0.5));
        // Upright there is room below rather than beside: two lines each, readable.
        let mut low = y;
        if tall { low += ui.wrap(1, cx, y, free - 30.0, 12.5, c(col, 1.0), t.str()) } else { ui.text(1, true, cx, y, fit(t.str()), c(col, 1.0), t.str()) }
        let t = Txt::new().s(if s.got { "Get out to the north" } else if name == "Gate computer" { "Open the gate at the gatehouse, or blow a way in" } else if name == "Plans" { "Take the plans from the far office of the house" } else if s.cut[2] { "Up to the house" } else { "Up the hill: cut the line at the box" });
        let t = if let Some(g) = &gate { Txt::new().s(g.2.str()) } else { t };
        if tall { ui.wrap(1, cx, low, free - 30.0, 12.5, c(crate::style::GOLD, 1.0), t.str()); } else { ui.text(1, true, cx, y + fs * 1.3, fit(t.str()), c(crate::style::GOLD, 1.0), t.str()) }
        if self.panel { return }
        // The way there.
        let at = self.view.screen(goal, 0.3);
        if !map && world.wave_t >= 1.8 && !(h < 480.0 && world.stand.line_t > 0.0) {
            if at.x > 30.0 && at.x < w - 30.0 && at.y > 60.0 && at.y < h - 60.0 {
                if name != "Plans" || world.view[World::cell(goal)] { ui.text(1, true, at.x.round(), (at.y - 46.0).round(), 13.0, c(crate::style::GOLD, 0.85), name) }
            } else {
                let d = goal - world.pl.p;
                let k = ((d.angle() / 0.785398).round() as i32).rem_euclid(8) as usize;
                let t = Txt::new().s(["\u{2192}", "\u{2198}", "\u{2193}", "\u{2199}", "\u{2190}", "\u{2196}", "\u{2191}", "\u{2197}"][k]).s(" ").s(name).s(" ").i(d.len() as i64).s(" m");
                let bw = 26.0 + t.str().len() as f32 * 7.4;
                let n = d.norm();
                let reach = ((w * 0.5 - bw * 0.5 - 14.0) / n.x.abs().max(0.01)).min((h * 0.5 - if tall { 170.0 } else { 134.0 }) / n.y.abs().max(0.01));
                let (x, mut y) = (w * 0.5 + n.x * reach, h * 0.5 + n.y * reach);
                let (sz, sx, sy) = scan;
                if tall { y = y.max(262.0) }
                if world.scan && x + bw * 0.5 > sx - 8.0 { y = y.max(sy + sz * 1.2 + 26.0) }
                let x = if touch && y > h - 190.0 { x.min(w - 190.0 - bw * 0.5) } else { x };
                // The top left corner is the team's.
                if touch && !tall && x - bw * 0.5 < 262.0 { y = y.max(top + ch + 72.0) }
                ui.rect(x - bw * 0.5, y - 13.0, bw, 26.0, c(crate::style::PANEL, 0.8));
                ui.text(1, true, x.round(), (y - 8.0).round(), 14.0, c(crate::style::GOLD, 1.0), t.str());
            }
        }
        let pl = &world.pl;
        // Hands: what V does here.
        let hand = world.handy();
        if pl.alive && !map && (hand != 0 || s.hand != 0) {
            let at = self.view.screen(pl.p, 1.9);
            let t = Txt::new().s(if touch { "Hold: " } else { "Hold V: " }).s(if hand >= crate::stand::H_CLUE { hand_t } else if hand == 9 { "cut the fence" } else { "cut the line" });
            ui.text(1, true, at.x.round(), (at.y - 22.0).round(), 15.0, c(crate::style::GOLD, 1.0), t.str());
            if s.hand != 0 { let k = (s.hand_t / world.hand_time(s.hand)).min(1.0); ui.rect(at.x - 40.0, at.y - 2.0, 80.0, 6.0, c(0x0b1018, 0.85)); ui.rect(at.x - 40.0, at.y - 2.0, 80.0 * k, 6.0, c(crate::style::GOLD, 1.0)) }
        }
        // Those who lie there and need somebody.
        for m in world.mates[..MAX_MATES].iter().filter(|m| m.live && m.down > 0.0 && !map) {
            let at = self.view.screen(m.p, 1.2);
            if at.x < 40.0 || at.x > w - 40.0 || at.y < 60.0 || at.y > h - 50.0 { continue }
            let t = Txt::new().s(CALLED[m.f as usize]).s(": ").i(m.down.ceil() as i64).s(" s, stay close to help");
            ui.text(1, true, at.x.round(), (at.y + 30.0).round(), 13.0, c(0xff8a6a, 1.0), t.str());
        }
        let (k, left, who) = s.note;
        if left > 0.0 && k != 0 {
            let t = if matches!(k, 7 | 8) { Txt::new().s(CALLED[who as usize % TEAM]).s(" ") } else { Txt::new() }.s(NOTES[k as usize]);
            let fs = (21.0 * u).min((w - 30.0) / (t.str().len() as f32 * 0.53));
            // On a phone below the team's buttons, or beside them.
            let (x, y) = if tall { (w * 0.5, (h * 0.27).max(296.0)) } else if touch && h < 480.0 { ((262.0 + scan.1) * 0.5, h * 0.27) } else { (w * 0.5, h * 0.27) };
            let fs = if touch && h < 480.0 { fs.min((scan.1 - 276.0) / (t.str().len() as f32 * 0.53)) } else { fs };
            ui.text(1, true, x, y, fs, c(if matches!(k, 3 | 7 | 8 | 11) { 0xff7a6a } else if matches!(k, 4 | 9 | 10 | 12) { 0xffc14d } else { 0x8dffd0 }, (left * 1.5).min(1.0)), t.str());
        }
        let tip = (world.wave_t / 9.0) as usize;
        let tips: &[(&str, &str)] = if world.stand.on { &GATE_TIPS } else { &TIPS };
        if world.stand.act == 0 && world.stand.line_t <= 0.0 && tip < tips.len() && world.wave_t > 3.0 && !map && world.stand.read_t <= 0.0 && self.place.is_none() && self.menu.is_none() && !self.raise && left <= 0.0 {
            let t = if touch { tips[tip].0 } else { tips[tip].1 };
            let fs = (16.0 * u).min((w - 50.0) / (t.len() as f32 * 0.5));
            let bw = t.len() as f32 * fs * 0.52 + 30.0;
            // On its side a phone has room between the thumbs, below the player.
            let y = if h < 480.0 { h - 112.0 } else if touch { (h * 0.36).max(if tall { 300.0 } else { 0.0 }) } else { h - 90.0 * u };
            // Upright a long one takes two lines rather than tiny letters.
            if tall && t.len() > 46 { ui.rect(14.0, y - 9.0, w - 28.0, 54.0, c(crate::style::PANEL, 0.86)); ui.wrap(1, w * 0.5, y, w - 50.0, 15.0, c(crate::style::GOLD, 1.0), t); }
            else if h < 480.0 && bw > w - 420.0 {
                // Leave room for two or three lines above the equipment row.
                let width = (w - 300.0).max(160.0);
                let y = h - 132.0;
                ui.rect((w - width) * 0.5, y - 6.0, width, 65.0, c(crate::style::PANEL, 0.86));
                ui.wrap(1, w * 0.5, y, width - 18.0, 13.0, c(crate::style::GOLD, 1.0), t);
            }
            else { ui.rect((w - bw) * 0.5, y - 8.0, bw, fs + 17.0, c(crate::style::PANEL, 0.86)); ui.text(1, true, w * 0.5, y, fs, c(crate::style::GOLD, 1.0), t) }
        }
        if touch && self.co.role != 2 {
            let (x, y) = (14.0, top + ch + 10.0);
            self.row_y = y;
            ui.button(B_MAP, x, y, 72.0, 44.0, if map { "Close" } else { "Map" }, 15.0, false);
            ui.button(B_SWITCH, x + 78.0, y, 72.0, 44.0, "Switch", 15.0, false);
        }
        if map { self.map_ui(map_z, goal, name, touch) }
        if self.world.stand.on { self.gate_hud(w, h, u, touch) }
    }

    fn map_ui(&mut self, (x, y, z): (f32, f32, f32), goal: V2, name: &str, touch: bool) {
        let world = &self.world;
        let ui = &mut self.ui;
        let (hw, hh) = (world.hw, world.hh);
        let (y0, y1) = (self.map_y - STRIP * 0.5, self.map_y + STRIP * 0.5);
        let (mw, mh) = (hw * 2.0 * z, STRIP * z);
        ui.rect(x - 10.0, y - 30.0, mw + 56.0, mh + 60.0, c(0x0a121e, 0.96));
        ui.rect(x, y, mw, mh, c(0x24342c, 1.0));
        // A box in metres, cut off at the edges of the map.
        let area = |ui: &mut Ui, p: V2, hx: f32, hy: f32, col: u32| {
            let (a, b) = ((p.y - hy).max(y0), (p.y + hy).min(y1));
            if b <= a { return }
            ui.rect(x + (p.x - hx + hw) * z, y + (a - y0) * z, hx * 2.0 * z, (b - a) * z, col)
        };
        let gate = world.stand.on;
        for (a, b) in if gate { [(41.0, hh); 2] } else { [(110.0, hh), (-30.0, 30.0)] } { area(ui, v2(0.0, (a + b) * 0.5), hw, (b - a) * 0.5, c(0x1b2b22, 1.0)) }
        let top = if gate { 8.0 } else { -92.0 };
        area(ui, v2(0.0, (hh + top) * 0.5), 2.6, (hh - top) * 0.5, c(0x4c4a44, 1.0));
        for r in world.plan.rooms[..world.plan.n].iter().filter(|r| r.kind != level::OUTSIDE) { area(ui, v2((r.x0 + r.x1) as f32 * 0.5, (r.y0 + r.y1) as f32 * 0.5), (r.x1 - r.x0 + 2) as f32 * 0.5, (r.y1 - r.y0 + 2) as f32 * 0.5, c(0x2b3a52, 1.0)) }
        for q in world.cover[..world.top].iter().filter(|q| q.live && q.p.y + q.hy > y0 && q.p.y - q.hy < y1) {
            let (hx, hy) = (q.hx.max(0.5 / z), q.hy.max(0.5 / z));
            let col = match q.surf { Surf::Tree => 0x3f7a55, Surf::Rock => 0x6a7076, Surf::Fence => 0x9aa6b4, Surf::Door => 0xd08a34, Surf::Steel => 0xff5a4a, Surf::Window => 0x9fe4ff, Surf::Truck => 0x7c8a68, _ if q.wall() => 0x9fb0cc, _ => 0x5a6f90 };
            area(ui, q.p, hx, hy, c(col, 1.0));
        }
        let to = |p: V2| v2(x + (p.x + hw) * z, y + (p.y - y0) * z);
        let on = |p: V2| p.y > y0 && p.y < y1;
        let dot = |ui: &mut Ui, p: V2, r: f32, col: u32| if on(p) { let a = to(p); ui.rect(a.x - r, a.y - r, r * 2.0, r * 2.0, col) };
        for (k, &b) in world.boxes().iter().enumerate().filter(|_| !gate || world.stand.act == 0) {
            let cut = world.site.cut[k];
            dot(ui, b, 5.0, c(if cut { crate::style::ACCENT } else { 0xffc14d }, 1.0));
            if on(b) { let a = to(b); let t = Txt::new().s("Line box ").i(k as i64 + 1).s(if cut { ", cut" } else { "" }); ui.text(1, true, a.x.clamp(x + 44.0, x + mw - 44.0), a.y + 7.0, 12.0, c(0xffe9c0, 1.0), t.str()) }
        }
        dot(ui, world.term.p, 4.0, c(0x5dffa0, 1.0));
        for f in world.watch.phones.iter().filter(|f| f.live) { dot(ui, f.p, 2.0, c(0xffd98a, 1.0)) }
        for &(n, p) in if gate { &GATE_NAMES[..] } else { &HILL_NAMES[..] } { if on(p) { let a = to(p); ui.text(1, false, a.x, a.y - 7.0, 12.0, c(crate::style::SOFT, 1.0), n) } }
        for e in world.en.iter().filter(|e| e.live && e.foe && (e.shown || e.tag)) { dot(ui, e.p, 3.0, c(if e.state == T_UP { 0xffd84d } else { 0xff4a4a }, 1.0)); if on(e.p) && e.kind != TURRET { let a = to(e.p + from_angle(e.face) * (5.0 / z)); ui.rect(a.x - 1.0, a.y - 1.0, 2.0, 2.0, c(0xff9a8a, 1.0)) } }
        if name != "Plans" || (self.t * 2.0).fract() < 0.7 { if on(goal) { let a = to(goal); for (dx, dy, l, t) in [(-9.0, -9.0, 18.0, 2.0), (-9.0, 7.0, 18.0, 2.0), (-9.0, -9.0, 2.0, 18.0), (7.0, -9.0, 2.0, 18.0)] { ui.rect(a.x + dx, a.y + dy, l, t, c(crate::style::GOLD, 1.0)) } } }
        for (k, m) in world.mates[..MAX_MATES].iter().enumerate().filter(|(_, m)| m.live) {
            let sel = self.who == 1 << k;
            if m.hold && (m.post - m.p).len() > 1.0 { for i in 1..12 { dot(ui, m.p.lerp(m.post, i as f32 / 12.0), 1.0, c(0x8dffd0, 0.8)) } }
            if sel { dot(ui, m.p, 7.0, c(0xffffff, 1.0)) }
            dot(ui, m.p, 5.0, c(if m.down > 0.0 { 0xff8a6a } else { 0x4fb0ff }, 1.0));
            if on(m.p) { let a = to(m.p); let t = Txt::new().i(m.f as i64 + 1).s(" ").s(CALLED[m.f as usize]); ui.text(0, true, a.x + 8.0, a.y - 8.0, 12.0, c(if sel { 0xffffff } else { 0xbfe0ff }, 1.0), t.str()) }
        }
        dot(ui, world.pl.p, 6.0, c(crate::style::ACCENT, 1.0));
        if on(world.pl.p) { let a = to(world.pl.p); ui.text(0, true, a.x + 9.0, a.y - 8.0, 12.0, c(crate::style::ACCENT, 1.0), CALLED[world.site.me as usize]) }
        // The whole hill, small.
        let sx = x + mw + 10.0;
        let all = |p: f32| y + (p + hh) / (2.0 * hh) * mh;
        ui.rect(sx, y, 26.0, mh, c(0x182338, 1.0));
        ui.rect(sx, all(y0), 26.0, STRIP / (2.0 * hh) * mh, c(0x35507a, 1.0));
        for r in world.plan.rooms[..world.plan.n].iter().filter(|r| r.kind != level::OUTSIDE) { ui.rect(sx + 13.0 + (r.x0 + r.x1) as f32 * 0.22 - 3.0, all(r.y0 as f32), 6.0, ((r.y1 - r.y0) as f32 / (2.0 * hh) * mh).max(3.0), c(0x7f93b4, 1.0)) }
        for (k, &b) in world.boxes().iter().enumerate() { if (!gate || world.stand.act == 0) && !world.site.cut[k] { ui.rect(sx + 12.0 + b.x * 0.4, all(b.y) - 2.0, 4.0, 4.0, c(0xffc14d, 1.0)) } }
        for m in world.mates[..MAX_MATES].iter().filter(|m| m.live) { ui.rect(sx + 11.0 + m.p.x * 0.4, all(m.p.y) - 2.0, 4.0, 4.0, c(0x4fb0ff, 1.0)) }
        ui.rect(sx + 10.0 + world.pl.p.x * 0.4, all(world.pl.p.y) - 2.0, 5.0, 5.0, c(crate::style::ACCENT, 1.0));
        let one = (0..MAX_MATES).find(|&k| self.who == 1 << k && world.mates[k].live).map(|k| CALLED[world.mates[k].f as usize]);
        let t = match (one, touch) { (Some(n), _) => Txt::new().s(n).s(if touch { ": tap where to go, or a guard" } else { ": click where to go, or a guard to go for" }), (None, true) => Txt::new().s("Everybody goes where you tap. Tap a name for one"), _ => Txt::new().s("1 to 5 picks one. A click sends them, or everybody") };
        let fs = 14.0f32.min(mw / (t.str().len() as f32 * 0.5));
        ui.text(1, true, x + mw * 0.5, y - 22.0, fs, c(0x8dffd0, 1.0), t.str());
        let t = if touch { "Time nearly stands still" } else { "W and S move the map, M closes it. Time nearly stands still" };
        ui.text(1, false, x + mw * 0.5, y + mh + 8.0, 13.0f32.min(mw / (t.len() as f32 * 0.5)), c(crate::style::FAINT, 1.0), t);
    }

    // ---- how it ended ------------------------------------------------------

    pub fn mission_over(&mut self, w: f32, h: f32, u: f32) {
        let s = self.world.site;
        let won = s.won;
        let brought = self.brought;
        let time = self.world.wave_t;
        let gate = self.world.stand.on.then(|| self.gate_end());
        let ui = &mut self.ui;
        let bw = (270.0 * u).min(w - 48.0);
        let bh = (48.0 * u).max(44.0);
        let mut y = (h * 0.5 - 190.0 * u).max(12.0);
        ui.text(1, true, w * 0.5, y, 38.0 * u, c(if won { crate::style::ACCENT } else { crate::style::ALARM }, 1.0), if let Some(g) = &gate { g.0 } else if won { "You have the plans" } else { "Nobody is left" });
        y += 54.0 * u;
        let t = if let Some(g) = &gate { g.1 } else if !won { "The compound keeps its secrets tonight." } else if !s.knows && s.kills == 0 { "A ghost team: nobody ever saw you." } else if !s.knows { "The house never knew you were coming." } else { "The house knew. You fought your way through." };
        ui.text(1, true, w * 0.5, y, (18.0 * u).min((w - 30.0) / (t.len() as f32 * 0.52)), c(crate::style::GOLD, 1.0), t);
        y += 32.0 * u;
        let sec = time as i64;
        let t = Txt::new().i(sec / 60).s(" min ").i(sec % 60).s(" s   ").i(s.kills as i64).s(if s.kills == 1 { " guard down" } else { " guards down" });
        let t = if let Some(g) = &gate { Txt::new().s(g.2.str()) } else { t };
        ui.text(1, false, w * 0.5, y, 15.0 * u, c(0xc4d2de, 1.0), t.str());
        y += 30.0 * u;
        let cw = ((w - 30.0) / TEAM as f32).min(120.0 * u);
        for f in 0..TEAM {
            let x = w * 0.5 + (f as f32 - (TEAM - 1) as f32 * 0.5) * cw;
            // Whoever still lies there when the others are out stays behind.
            let lost = s.gone[f] || !won || self.world.mates[..MAX_MATES].iter().any(|m| m.live && m.f as usize == f && m.down > 0.0);
            ui.text(1, true, x, y, 16.0 * u, c(if lost { 0x7a8696 } else { 0xffffff }, 1.0), CALLED[f]);
            ui.text(1, false, x, y + 20.0 * u, 12.5 * u, c(if lost { 0xff8a6a } else { 0x8dffd0 }, 1.0), if lost { "lost" } else { "got out" });
        }
        y += 56.0 * u;
        let x = (w - bw) * 0.5;
        let held = !won && self.world.stand.on && self.world.stand.kept >= 0;
        let half = bw * 0.5 - 4.0;
        if held { ui.button(B_HOLD, x, y, bw, bh, "Prepare again", 18.0 * u, true) } else { ui.button(B_RETRY, x, y, bw, bh, "Same team again", 18.0 * u, true) }
        y += bh + 9.0;
        if held {
            ui.button(B_RETRY, x, y, half, bh, "From the start", 15.0 * u, false);
            ui.button(B_TEAM, x + half + 8.0, y, half, bh, "The team", 15.0 * u, false);
        } else { ui.button(B_TEAM, x, y, bw, bh, "Change the team", 18.0 * u, false) }
        y += bh + 9.0;
        ui.button(B_QUIT, x, y, bw * 0.5 - 4.0, bh, "Title", 18.0 * u, false);
        ui.button(crate::forge_ui::B_SHOP, x + bw * 0.5 + 4.0, y, bw * 0.5 - 4.0, bh, "Workshop", 18.0 * u, false);
        let t = Txt::new().s("Brought home ").i(brought as i64).s(" parts");
        ui.text(1, true, w * 0.5, y + bh + 9.0, 14.0 * u, c(crate::style::GOLD, 1.0), t.str());
    }
}
