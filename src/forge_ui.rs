// The workshop on screen. It opens over whatever is there: from the title, the
// choice of the team and the end of a mission it spends what has been brought
// home, in a mission what has been found on the way.
use super::*;
use crate::forge::*;
use crate::team::{FIXER, MAINS};

pub const B_SHOP: u16 = 300;
const B_ARM: u16 = 301;
const B_PART: u16 = 312;
const B_CORE: u16 = 318;
const B_DOG: u16 = 325;
const B_TRY: u16 = 326;
pub const B_SHOP_LAST: u16 = 326;

impl Game {
    fn in_mission(&self) -> bool { self.world.site.on && matches!(self.screen, Screen::Play | Screen::Pause) }
    pub fn parts(&mut self) -> &mut i32 { if self.in_mission() && self.world.stand.on { &mut self.world.stand.parts } else { &mut self.bank } }
    /// Is there a workbench here, or somebody who does not need one?
    pub fn can_forge(&self) -> bool {
        if !self.in_mission() { return true }
        let w = &self.world;
        if w.stand.on && (w.pl.p - crate::stand::BENCH_AT).len() < 2.6 { return true }
        w.craft() == FIXER && w.swarm.n == 0 && !w.en.iter().any(|e| e.live && e.foe && e.info < crate::hunt::FIGHT && (e.p - w.pl.p).len() < 30.0)
    }
    pub fn open_shop(&mut self, on: bool) {
        // The workshop would stop the world for both: not in a shared game.
        if on && self.co.role != 0 { self.note = (0.0, 221); return }
        if on && !self.can_forge() { self.note = (0.0, 221); return }
        self.shop = on;
        self.raise = false;
        self.place = None;
        if on && self.in_mission() { self.shop_arm = self.world.pl.weapon }
    }
    fn on_offer(&self, arm: usize) -> bool { arm == PISTOL || MAINS.iter().any(|m| m.0 == arm) }
    pub fn shop_press(&mut self, id: u16) {
        if id == B_SHOP { return self.open_shop(!self.shop) }
        let k = self.shop_arm;
        match id {
            _ if (B_ARM..B_ARM + ARMS.len() as u16).contains(&id) => self.shop_arm = (id - B_ARM) as usize,
            _ if (B_PART..B_PART + TRACKS as u16).contains(&id) => {
                let t = (id - B_PART) as usize;
                let lv = self.world.mods[k].lv[t];
                if lv < MOST && fits(k, t) && self.pay(part_cost(lv)) { self.world.mods[k].lv[t] += 1 }
            }
            _ if (B_CORE..B_CORE + CORES as u16).contains(&id) => {
                let core = (id - B_CORE) as u8;
                if core != self.world.mods[k].core && core_fits(k, core) && (core == PLAIN || self.pay(CORE_COST)) { self.world.mods[k].core = core }
            }
            B_TRY => if !self.in_mission() { self.try_out(k) },
            B_DOG => {
                let lv = self.world.dog_lv;
                if lv < 3 && self.pay(DOG_COST[lv as usize]) {
                    self.world.dog_lv += 1;
                    if self.in_mission() { if let Some(i) = self.world.by_id(self.world.dog) { self.world.en[i].live = false } self.world.send_dog() }
                }
            }
            _ => {}
        }
        self.save_due = true;
    }
    fn pay(&mut self, n: i32) -> bool {
        let p = self.parts();
        if *p < n { return false }
        *p -= n;
        let me = self.world.pl.p;
        self.world.emit(EV_WELD, me, 0.8, V2::ZERO, 0.0, 0.0);
        true
    }
    /// What is left over at the end of a mission or a run goes home.
    pub fn bring_home(&mut self, won: bool) {
        let w = &mut self.world;
        let found = if w.stand.on { std::mem::take(&mut w.stand.parts) } else if w.site.on { w.site.kills as i32 + if won { 15 } else { 0 } } else { w.kills as i32 / 2 + std::mem::take(&mut w.scrap) };
        // A second try at the swarm brings its parts home only when it works.
        self.brought = if won || !w.site.on { found } else if w.stand.again { 0 } else { found / 2 };
        self.bank = (self.bank + self.brought).min(9999);
        self.save_due = true;
    }

    pub fn shop_ui(&mut self, w: f32, h: f32, u: f32, touch: bool) {
        let parts = *self.parts();
        let k = self.shop_arm;
        let m = self.world.mods[k];
        let free = !self.in_mission();
        let dog = self.world.dog_lv;
        let offer: [bool; ARMS.len()] = std::array::from_fn(|a| self.on_offer(a));
        let names: [Txt; ARMS.len()] = std::array::from_fn(|a| { let mut t = Txt::new(); for s in self.world.mods[a].name(a) { if !s.is_empty() { t = if t.str().is_empty() { t.s(s) } else { t.s(" ").s(s) } } } t });
        let ui = &mut self.ui;
        ui.rect(0.0, 0.0, w, h, c(crate::style::SCRIM, 0.94));
        let low = h < 520.0;
        let wide = w > h * 1.05;
        let all = (w - 24.0).min(940.0 * u);
        let x0 = ((w - all) * 0.5).round();
        // The host's own button keeps its corner: left with a mouse, right on touch.
        let mut y = if low { 6.0 } else if touch { 14.0 } else { (h * 0.045).max(if x0 < 116.0 { 62.0 } else { 14.0 }) };
        let far = x0 + all - if touch && x0 < 56.0 { 56.0 - x0 } else { 0.0 };
        let hx = if low && !touch { x0 + 110.0 } else { x0 };
        let th = if low { 22.0 } else { 30.0 * u };
        ui.text(0, true, hx, y, th, c(0xffc14d, 1.0), "Workshop");
        // One of the things to read hangs here, where there is room for it.
        if all > 760.0 && !low {
            let f = &finds::FINDS[2];
            let page = finds::notes::pick(f.place, k as u32);
            let (kind, head, body) = page.unwrap_or((f.kind, f.head, f.text));
            let x = x0 + all * 0.27 + 22.0;
            let t = Txt::new().s(f.id).s("  ").s(kind).s(": ").s(head);
            ui.text(0, false, x, y + 3.0, 12.5, c(style::CARD.label.0, 0.8), t.str());
            ui.text(0, false, x, y + 20.0, 12.5, c(style::CARD.body.0, 0.7), body);
        }
        let t = Txt::new().i(parts as i64).s(" parts");
        ui.text(2, true, far - 96.0, y + 3.0, th * 0.72, c(crate::style::GOLD, 1.0), t.str());
        ui.button(B_SHOP, far - 84.0, y - 2.0, 84.0, if low { 34.0 } else { 40.0 }, "Done", 16.0, true);
        y += if low { 40.0 } else { 54.0 * u };
        // The weapons: a column on a wide screen, two rows of five on a tall one.
        let n = offer.iter().filter(|o| **o).count();
        let (lw, lh) = if wide { (all * 0.27, ((h - y - 12.0) / n as f32 - 4.0).min(44.0)) } else { ((all - 16.0) / 5.0, 44.0) };
        for (i, a) in (0..ARMS.len()).filter(|&a| offer[a]).enumerate() {
            let (x, y) = if wide { (x0, y + i as f32 * (lh + 4.0)) } else { (x0 + (i % 5) as f32 * (lw + 4.0), y + (i / 5) as f32 * (lh + 4.0)) };
            let id = B_ARM + a as u16;
            ui.rect(x, y, lw, lh, c(if a == k { 0x2a5a4c } else if ui.lit(id) { crate::style::CONTROL_LIT } else { 0x182338 }, 1.0));
            let t = if wide { names[a].str() } else { ARMS[a].name };
            let fs = 15.0f32.min((lw - 12.0) / (t.len() as f32 * 0.54));
            ui.text(0, true, x + 7.0, y + lh * 0.5 - fs * 0.62, fs, c(if self.world.mods[a].plain() { 0xc4d2de } else { crate::style::GOLD }, 1.0), t);
            ui.hit(id, x, y, lw, lh + 3.0, true);
        }
        let (x, bw) = if wide { (x0 + lw + 22.0, all - lw - 22.0) } else { y += 2.0 * (lh + 4.0) + 8.0; (x0, all) };
        let t = names[k].str();
        ui.text(0, true, x, y, (24.0 * u).min(bw / (t.len() as f32 * 0.56)).max(15.0), INK, t);
        y += if low { 26.0 } else { 38.0 * u };
        // Four parts, each three steps.
        let foot = if low { 44.0 } else { 62.0 };
        let rh = ((h - y - foot - if wide { 96.0 } else { 150.0 }) / 4.0).clamp(34.0, 56.0);
        for (j, p) in TRACK.iter().enumerate() {
            let ry = y + j as f32 * rh;
            let ok = fits(k, j);
            let lv = m.lv[j];
            ui.text(0, true, x, ry + 2.0, 15.0, c(if ok { 0xffffff } else { 0x5a6676 }, 1.0), if k == SWORD && j == BARREL { "Edge" } else if k == SWORD && j == ACTION { "Balance" } else { p.name });
            ui.text(0, false, x, ry + 19.0, 12.0, c(if ok { crate::style::FAINT } else { 0x4a5666 }, 1.0), if ok { p.text } else { "not on this one" });
            let px = x + (bw * 0.42).max(150.0);
            for i in 0..MOST { ui.rect(px + i as f32 * 24.0, ry + 9.0, 20.0, 12.0, c(if i < lv { 0xffc14d } else { 0x2a3646 }, if ok { 1.0 } else { 0.4 })) }
            let id = B_PART + j as u16;
            let bx = px + 84.0;
            let sw = (x + bw - bx).min(132.0);
            if ok && lv < MOST {
                let cost = part_cost(lv);
                let can = parts >= cost;
                ui.rect(bx, ry, sw, rh - 5.0, c(if !can { 0x141c2a } else if ui.lit(id) { crate::style::CONTROL_LIT } else { crate::style::CONTROL }, 1.0));
                let t = Txt::new().s(if sw > 110.0 { "Fit for " } else { "+ " }).i(cost as i64);
                ui.text(1, true, bx + sw * 0.5, ry + (rh - 5.0) * 0.5 - 9.0, 15.0, c(if can { 0xffffff } else { 0x6a7686 }, 1.0), t.str());
                if can { ui.hit(id, bx, ry, sw, rh - 2.0, true) }
            } else if ok { ui.text(1, false, bx + sw * 0.5, ry + 8.0, 13.0, c(0x8dffd0, 1.0), "best") }
        }
        y += rh * 4.0 + 6.0;
        // One core.
        // What each of them does, one after the other.
        let tells = 1 + (self.t / 2.6) as usize % (CORES - 1);
        let t = Txt::new().s("Cores for ").i(CORE_COST as i64).s(". ").s(CORE[tells].name).s(": ").s(CORE[tells].text);
        ui.text(0, true, x, y, 14.0f32.min(bw / (t.str().len() as f32 * 0.52)), c(0x8dffd0, 1.0), t.str());
        y += 21.0;
        let per = if wide { 7 } else { 4 };
        let cw = (bw - 5.0 * (per - 1) as f32) / per as f32;
        for (j, p) in CORE.iter().enumerate() {
            let (cx, cy) = (x + (j % per) as f32 * (cw + 5.0), y + (j / per) as f32 * 45.0);
            let id = B_CORE + j as u16;
            let on = m.core == j as u8;
            let can = core_fits(k, j as u8) && (j == 0 || on || parts >= CORE_COST);
            ui.rect(cx, cy, cw, 40.0, c(if on { 0x2a5a4c } else if !can { 0x141c2a } else if ui.lit(id) { crate::style::CONTROL_LIT } else { crate::style::CONTROL }, 1.0));
            ui.text(1, true, cx + cw * 0.5, cy + 11.0, 14.0f32.min(cw * 0.2), c(if can { 0xffffff } else { 0x5a6676 }, 1.0), p.name);
            if can && !on { ui.hit(id, cx, cy, cw, 43.0, true) }
        }
        y += 45.0 * CORES.div_ceil(per) as f32 + 6.0;
        // And the dog.
        let y = y.min(h - foot + 6.0);
        // Out of a mission a weapon can be tried on the field.
        let bw = if free { ui.button(B_TRY, x + bw - 104.0, y, 104.0, 40.0, "Try it out", 15.0, false); bw - 112.0 } else { bw };
        let cost = DOG_COST.get(dog as usize).copied().unwrap_or(0);
        let can = dog < 3 && parts >= cost;
        ui.rect(x, y, bw, 40.0, c(if dog >= 3 { 0x1a2a2a } else if !can { 0x141c2a } else if ui.lit(B_DOG) { crate::style::CONTROL_LIT } else { 0x35507a }, 1.0));
        let t = Txt::new().s(if dog == 0 { "" } else { "Robot dog: " }).s(DOG[dog as usize % 4]);
        let t = if dog < 3 { t.s(" for ").i(cost as i64) } else { t };
        ui.text(1, true, x + bw * 0.5, y + 11.0, 15.0, c(if can || dog >= 3 { 0xffffff } else { 0x6a7686 }, 1.0), t.str());
        if can { ui.hit(B_DOG, x, y, bw, 40.0, true) }
        if parts == 0 && y + 72.0 < h { ui.text(1, true, x + bw * 0.5, y + 52.0, 13.0, c(0xffd06a, 1.0), "You bring parts home from every mission") }
    }
}
