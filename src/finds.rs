// Small things to come across and read: a table, where each of them is, and a
// card that shows by itself while you stand there. It takes no key, no click
// and no time, and it is gone in a fight. Texts are provisional.
use super::*;
use crate::style::CARD;

pub(crate) mod notes { include!("rfl_notes.rs"); }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Nowhere, Terminal, Range, RangeHut, Compound, Workshop }
/// Where a find could lead one day. Nothing opens one: a link would need the
/// player's own click, and `live` set by the owner.
#[allow(dead_code)] // nothing reads it until the owner has decided
pub struct Dest { pub url: &'static str, pub live: bool }
#[allow(dead_code)]
pub struct Find { pub id: &'static str, pub kind: &'static str, pub head: &'static str, pub text: &'static str, pub place: Place, pub clock: bool, pub to: Option<Dest> }
const fn find(id: &'static str, kind: &'static str, head: &'static str, text: &'static str, place: Place) -> Find { Find { id, kind, head, text, place, clock: false, to: None } }

/// In the order of the shared catalogue. The headings are what somebody in the
/// story wrote down, never what the name of the game stands for.
pub const FINDS: [Find; 9] = [
    find("RFL-001", "Lab record", "Reactive Flux Lab", "Observation: the instrument behaves differently when observed. Recalibration pending.", Place::Terminal),
    find("RFL-002", "Field note", "Ricochet Feedback Loop", "Return signal detected. Origin uncertain.", Place::Range),
    find("RFL-003", "Technical memo", "Recursive Fireloop", "Cycle interrupted. Resume from the last verified state.", Place::Workshop),
    find("RFL-004", "Instruction", "Rogue Field Logic", "Local conditions supersede the expected sequence.", Place::Compound),
    find("RFL-005", "Redacted record", "Reality Fracture Lab", "Two records disagree. Retain both.", Place::Nowhere),
    find("RFL-006", "Flyer", "Resonanceified Lab", "The name is still under investigation.", Place::Nowhere),
    find("RFL-007", "Card", "RUN. FLICK. LIVE.", "RFL / Field access pending", Place::Nowhere),
    find("RFL-008", "Invitation", "RFL", "Opening sequence incomplete. Return when convenient.", Place::Nowhere),
    Find { clock: true, ..find("RFL-009", "Status", "OPENING SEQUENCE", "CLOCK UNSYNCHRONISED. NO VERIFIED DATE.", Place::RangeHut) },
];

/// How near, seconds of peace first, shares a second in and out, and how long
/// until it counts as read. After that it only shows to somebody standing still.
const NEAR: f32 = 1.9;
const PEACE: f32 = 1.5;
const IN: f32 = 7.0;
const OUT: f32 = 14.0;
const READ: f32 = 1.2;

#[derive(Clone, Copy)]
pub struct Reading { pub k: usize, pub a: f32, pub t: f32, pub seen: u32 }
pub const READING0: Reading = Reading { k: 0, a: 0.0, t: 0.0, seen: 0 };

/// A clock that counts down to nothing: it drifts, slips back and loses itself.
/// It comes from no date and says so.
pub fn clock(t: f32) -> Txt {
    if (t * 0.11).fract() > 0.93 { return Txt::new().s("T- --:--:--") }
    let left = (11_563.0 - t * 0.8 + (t / 43.0).floor() * 41.0 + 3.0 * (t * 0.31).sin()).rem_euclid(35_999.0) as i64;
    let two = |x: Txt, v: i64| x.s(if v < 10 { "0" } else { "" }).i(v);
    two(two(two(Txt::new().s("T- "), left / 3600).s(":"), left / 60 % 60).s(":"), left % 60)
}

impl World {
    /// What lies about here. Worked out, not kept, so it changes nothing.
    pub fn finds(&self) -> [Option<(usize, V2)>; 2] {
        let at = |place: Place, p: V2| FINDS.iter().position(|f| f.place == place).map(|k| (k, p));
        if self.range.bare() { return [None, None] }
        if self.range.on { return [at(Place::Range, v2(-9.0, 21.6)), at(Place::RangeHut, v2(-15.5, 22.4))] }
        if self.site.on { return [at(Place::Compound, self.site_start() + v2(2.6, -0.8)).filter(|_| !self.stand.on), None] }
        let t = &self.term;
        [at(Place::Terminal, t.p + v2(-t.d.y, t.d.x) * 0.85 + t.d * 0.12).filter(|_| t.live && !t.gate), None]
    }
}

impl Game {
    pub fn step_finds(&mut self, dt: f32) {
        let (w, r) = (&self.world, &mut self.reading);
        let quiet = self.hover.calm > PEACE && w.pl.alive && !w.term.on && !w.cleared && !self.map && !self.panel && self.menu.is_none() && self.place.is_none();
        let foes = w.en.iter().any(|e| e.live && e.foe && e.shown && e.kind != DUMMY && e.spawn <= 0.0);
        let near = w.finds().into_iter().flatten().find(|f| (f.1 - w.pl.p).len() < NEAR && (r.seen & 1 << f.0 == 0 || w.pl.v.len() < 0.4 || r.a > 0.5 && r.k == f.0));
        let want = match near { Some((k, _)) if quiet && !foes => { if r.a <= 0.02 { (r.k, r.t) = (k, 0.0) } r.k == k } _ => false };
        r.a = if want { (r.a + IN * dt).min(1.0) } else { (r.a - OUT * dt).max(0.0) };
        r.t += if want { dt } else { 0.0 };
        if r.t > READ && r.seen & 1 << r.k == 0 { r.seen |= 1 << r.k; self.save_due = true }
    }
    /// The card, beside the thing itself. No buttons, so it can take no click.
    pub fn finds_ui(&mut self, w: f32, h: f32) {
        let r = self.reading;
        let Some((k, p)) = self.world.finds().into_iter().flatten().find(|f| f.0 == r.k).filter(|_| r.a > 0.03) else { return };
        let (f, s) = (&FINDS[k], self.view.screen(p, 0.4));
        // The base checkpoint survives a retry. The other locations already
        // get a new setup seed at entry. These are local flavour only.
        // Shared stage identity, never local UI state or a combat RNG draw.
        let key = match self.co.role {
            1 => self.co.seedm,
            2 => self.co.gvals[22] as u32,
            _ if f.place == Place::Terminal => self.snap.seed as u32,
            _ => self.seed,
        };
        let page = notes::pick(f.place, key);
        let (kind, head, body) = page.unwrap_or((f.kind, f.head, f.text));
        let (ui, art, a, l) = (&mut self.ui, &self.art, r.a, &CARD);
        let bw = l.wide.min(w - 28.0);
        let pic = if page.is_none() && art.has(art::FINDS + k) { 72.0 + 12.0 } else { 0.0 };
        let available = bw - 2.0 * l.pad - pic;
        let width = if page.is_some() { available * 0.86 } else { available };
        let lines = (body.len() as f32 * l.body.1 * 0.5 / width).ceil().max(1.0)
            + if page.is_some() { 1.0 } else { 0.0 };
        let bh = (58.0 + lines * l.body.1 * 1.3 + if f.clock { 34.0 } else { 0.0 }).max(if pic > 0.0 { 100.0 } else { 0.0 });
        let x = if s.x + 34.0 + bw < w - 12.0 { s.x + 34.0 } else { (s.x - 34.0 - bw).max(12.0) };
        let y = (s.y - bh - 16.0).clamp(96.0, (h - bh - 40.0).max(96.0));
        if !art.draw(ui, art::PAPER, x, y, bw, bh, a) {
            ui.rect(x, y, bw, bh, c(l.back.0, l.back.1 * a));
            ui.rect(x, y, 3.0, bh, c(l.edge, a));
        }
        if pic > 0.0 { art.draw(ui, art::FINDS + k, x + bw - pic, y + 12.0, 72.0, 72.0, a); }
        let tx = x + l.pad;
        let t = Txt::new().s(f.id).s("  ").s(kind);
        ui.text(0, false, tx, y + 9.0, l.label.1, c(l.label.0, a), t.str());
        let size = if page.is_some() { l.head.1.min(available / (head.len() as f32 * 0.69)) } else { l.head.1 };
        ui.text(0, true, tx, y + 25.0, size, c(l.head.0, a), head);
        let mut y = y + 48.0;
        if f.clock { let t = clock(self.t); ui.text(0, true, tx, y, l.clock.1, c(l.clock.0, a), t.str()); y += 34.0 }
        ui.wrap(0, tx, y, width, l.body.1, c(l.body.0, a), body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_lead_nowhere_lie_where_they_can_be_read_and_change_nothing() {
        assert!(FINDS.iter().enumerate().all(|(k, f)| f.to.is_none() && f.id == Txt::new().s("RFL-00").i(k as i64 + 1).str() && f.text.len() < 100));
        assert_eq!(FINDS.iter().filter(|f| f.place != Place::Nowhere).count(), 5);
        let mut w = Box::new(World::new());
        w.start_range();
        w.rebuild_grid();
        assert!(w.finds().into_iter().flatten().count() == 2 && w.finds().into_iter().flatten().all(|f| !w.wall[World::cell(f.1)]));
        w.range.on = false;
        w.start_site(crate::team::FIRST_TEAM);
        assert!(!w.wall[World::cell(w.finds()[0].unwrap().1)]);
        assert_eq!(w.finds()[0].map(|f| FINDS[f.0].id), Some("RFL-004"));
        w.stand.on = true;
        assert!(w.finds()[0].is_none(), "something at the gate, where the story must not be given away");
    }
    #[test]
    fn the_clock_never_claims_a_date() {
        for i in 0..20_000 {
            let t = clock(i as f32 * 1.7);
            assert!(t.str().len() == 11 && t.str().starts_with("T- 0") || t.str() == "T- --:--:--", "{}", t.str());
        }
        assert!(FINDS[8].clock && FINDS[8].text.contains("NO VERIFIED DATE"));
    }
}
