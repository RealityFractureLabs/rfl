// The menu that comes by itself: near one of the squad it fades in round them,
// a little see-through, and is gone again sooner than it came. Its rows draw
// the pointer to them, so that a rough direction is enough. The right button
// takes the one that is lit. The gun aims and fires as ever.
use super::*;
use crate::style::MENU;

/// How it behaves; how it looks is `style::MENU`. Lengths are CSS pixels on a
/// screen 720 high and grow or shrink with the screen.
pub struct Feel {
    /// From a soldier's middle: where it begins to show, and where all of it does.
    far: f32, close: f32,
    /// How far round a row the pointer may be and still light it.
    reach: f32,
    /// How far round the rows it stays, once it is there.
    stays: f32,
    /// Shares a second in and out: 120 and 70 ms.
    fade_in: f32, fade_out: f32,
}
/// From the first moment, or only with the pointer almost on somebody (the
/// brief's numbers: 40 pixels round the body, 15 round a row).
pub const FEELS: [Feel; 2] = [
    Feel { far: 88.0, close: 36.0, reach: 42.0, stays: 54.0, fade_in: 1.0 / 0.12, fade_out: 1.0 / 0.07 },
    Feel { far: 67.0, close: 36.0, reach: 15.0, stays: 40.0, fade_in: 1.0 / 0.12, fade_out: 1.0 / 0.07 },
];
/// The setting after those: it never comes by itself.
pub const OFF: u8 = FEELS.len() as u8;
pub const FEEL_NAMES: [&str; 3] = ["Squad menu: comes to meet you", "Squad menu: only up close", "Squad menu: number keys only"];
/// Closer than this the pointer is on the soldier and on no row.
const BODY: f32 = 27.0;
/// How much further a lit row reaches, so that it does not flicker.
const GRIP: f32 = 12.0;
/// In while shooting, how much shows then, and from where on a row can be taken.
const IN_FIGHT: f32 = 1.3;
const FAINT: f32 = 0.5;
const READY: f32 = 0.42;
/// A pointer faster than this, in pixels a second, is on its way elsewhere.
const PASSING: f32 = 900.0;
/// So long a row must have been lit before a click means it: a click that was
/// already on its way goes to the ground, as it was meant.
const SEEN: f32 = 0.09;

const ROWS: usize = 8;
type Rows = ([(u8, &'static str); ROWS], usize);
#[derive(Clone, Copy)]
pub struct Hover {
    /// Whose it is, how much of it shows, and where its middle is.
    pub k: usize,
    pub a: f32,
    pub at: V2,
    pub row: Option<usize>,
    /// The light slides from row to row, and rows lean towards the pointer.
    light: V2,
    lean: V2,
    /// How far the crosshair has jumped from the pointer to the lit row.
    snap: f32,
    /// Seconds since the last shot. Once a row was taken nothing more comes
    /// until the pointer has moved on from there.
    pub calm: f32,
    /// Where the pointer was, and how fast it goes.
    last: V2,
    speed: f32,
    /// Seconds a row has been lit.
    lit: f32,
    shut: bool,
    from: V2,
    /// What it holds, as it was when it could first be used: rows never move
    /// under the pointer.
    rows: Rows,
}
pub const HOVER0: Hover = Hover { k: 0, a: 0.0, at: V2::ZERO, row: None, light: V2::ZERO, lean: V2::ZERO, snap: 0.0, calm: 9.0, last: V2::ZERO, speed: 0.0, lit: 0.0, shut: false, from: V2::ZERO, rows: ([(0, ""); ROWS], 0) };

impl Hover { pub fn sure(&self) -> bool { self.row.is_some() && self.lit > SEEN } }

/// Distance from `p` to a row whose left upper corner is `q`.
fn off(p: V2, q: V2, size: V2) -> f32 { v2((q.x - p.x).max(p.x - q.x - size.x).max(0.0), (q.y - p.y).max(p.y - q.y - size.y).max(0.0)).len() }

/// Which picture goes with an order.
fn icon(job: u8) -> usize {
    art::ICONS + match job { J_FOLLOW => 0, J_STAY => 1, zone::J_MOOD => 2, J_WITH => 3, J_ATTACK => 4, J_QUIET => 5, J_BE => 6, J_WALL => 7, J_GUN => 8, J_DRONE => 9, J_HEAL => 10, _ => 11 }
}

impl Game {
    /// What makes sense for this one right now. Going somewhere is not in it:
    /// they are dragged there.
    fn hover_rows(&self, k: usize) -> Rows {
        let mut rows = [(0, ""); ROWS];
        let mut n = 0;
        let mut add = |job: u8, s: &'static str| if n < ROWS { rows[n] = (job, s); n += 1 };
        let (m, site) = (&self.world.mates[k], self.world.site.on);
        if m.hold { add(J_FOLLOW, "Follow me") } else { add(J_STAY, "Stay and guard") }
        if m.zone.on { add(zone::J_MOOD, ["Now: stands still", "Now: moves a little", "Now: goes after them"][m.mood as usize % 3]) }
        add(J_WITH, if m.with { "Not always with me" } else { "Always with me" });
        if self.hover_foe(k).is_some() { add(J_ATTACK, "Go after them") }
        add(J_QUIET, match (m.hush, site) { (true, true) => "Fire if need be", (true, _) => "Fire at will", (_, true) => "Creep, hold fire", _ => "Hold fire" });
        if site { add(J_BE, "Play as them") }
        if m.kind == ENGINEER {
            if m.planks > 0 { add(J_WALL, "Barricade") }
            if m.guns > 0 { add(J_GUN, "Sentry gun") }
            let d = &self.world.recon.drone;
            if !site && !d.live && d.cd <= 0.0 { add(J_DRONE, "Drone") }
        }
        if m.kind == MEDIC { add(J_HEAL, "Patch me up") }
        if !site && !self.world.fighter(m) && !matches!(m.kind, ENGINEER | MEDIC) { add(J_SCOUT, "Scout ahead") }
        (rows, n)
    }
    /// The enemy in sight who is closest to this one.
    fn hover_foe(&self, k: usize) -> Option<(u16, V2)> {
        let p = self.world.mates[k].p;
        self.world.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.shown && e.kind != DUMMY && e.state != T_GIVE).min_by(|a, b| (a.p - p).len2().total_cmp(&(b.p - p).len2())).map(|e| (e.id, e.p))
    }
    /// All lengths of the menu grow with the screen, within reason.
    fn hover_k(&self) -> f32 { (self.view.w.min(self.view.h * 1.5) / 1080.0).clamp(0.85, 1.3) }
    fn row_size(&self) -> V2 { v2(MENU.row.0, MENU.row.1) * self.hover_k() }
    /// Left upper corner of row `i` of `n`: half of them on each side, or all on
    /// one where the screen ends, the first ones level with the soldier.
    fn hover_at(&self, i: usize, n: usize) -> V2 {
        let (at, k, size) = (self.hover.at, self.hover_k(), self.row_size());
        let (gap, step) = (MENU.gap * k, MENU.step * k);
        let room = gap + size.x + 8.0;
        let side = if at.x + room > self.view.w { Some(-1.0) } else if at.x - room < 0.0 { Some(1.0) } else { None };
        let (s, j, of) = match side { Some(s) => (s, i, n), None => (if i % 2 == 0 { 1.0 } else { -1.0 }, i / 2, (n + 1 - i % 2) / 2) };
        let tall = of as f32 * step;
        let top = (at.y - tall * 0.5).min(self.view.h - tall - 40.0).max(60.0);
        v2(if s > 0.0 { at.x + gap } else { at.x - gap - size.x }, top + j as f32 * step + (step - size.y) * 0.5)
    }

    pub fn step_hover(&mut self, raw: &Raw, dt: f32) {
        let mut h = self.hover;
        h.calm = if raw.btn & 1 != 0 { 0.0 } else { h.calm + dt };
        let (p, z, size) = (self.mouse, self.hover_k(), self.row_size());
        h.speed += ((p - h.last).len() / dt.max(1e-3) - h.speed) * (1.0 - decay(20.0, dt));
        h.last = p;
        let feel = &FEELS[self.feel as usize % FEELS.len()];
        if (p - h.from).len() > 45.0 && h.a < 0.02 { h.shut = false }
        let on = self.feel < OFF && !self.pad && !self.panel && !self.map && !self.world.term.on && self.world.pl.alive && !self.world.cleared && self.menu.is_none() && self.place.is_none() && self.hold.is_none() && self.lob_at.is_none();
        let body = |k: usize| self.view.screen(self.world.mates[k].p, 0.5);
        let up = |k: usize| { let m = &self.world.mates[k]; m.live && m.down <= 0.0 };
        let near = (0..MAX_MATES).filter(|&k| up(k)).map(|k| (k, (body(k) - p).len())).min_by(|a, b| a.1.total_cmp(&b.1));
        // Another one only with the pointer right on them, and not on a row.
        if let Some((k, d)) = near {
            if h.a <= 0.02 { if k != h.k || h.row.is_some() { (h.k, h.row) = (k, None) } h.at = body(k) }
            else if k != h.k && d < BODY * z && h.row.is_none() { h = Hover { k, a: h.a * 0.4, at: body(k), row: None, ..h } }
        }
        let mut want = 0.0f32;
        if on && up(h.k) {
            if h.a < READY { h.rows = self.hover_rows(h.k) }
            let n = h.rows.1;
            self.hover = h;
            let q = body(h.k);
            let d = (q - p).len();
            want = ((feel.far * z - d) / ((feel.far - feel.close) * z)).clamp(0.0, 1.0);
            // Crossing the squad on the way elsewhere brings nothing up.
            if h.a < READY && h.speed > PASSING * z { want = 0.0 }
            // A lit row holds on harder while they walk.
            let grip = if (h.at - q).len() > 1.5 || self.world.mates[h.k].v.len() > 0.6 { 3.0 * GRIP } else { GRIP };
            let mut best = (f32::MAX, None);
            for i in 0..n { let l = off(p, self.hover_at(i, n), size) - if h.row == Some(i) { grip } else { 0.0 }; if l < best.0 { best = (l, Some(i)) } }
            // On the way to the rows it stays, though they lie away from the soldier.
            if h.a > READY && best.0 < feel.stays * z && (h.at - q).len() < 150.0 { want = 1.0 }
            let had = h.row;
            h.row = best.1.filter(|_| h.a >= READY && !h.shut && best.0 < feel.reach * z && (h.at - p).len() > BODY * z);
            // It walks along with them.
            h.at = h.at.lerp(q, 1.0 - decay(14.0, dt));
            if h.calm < 0.7 { want = want.min(FAINT) }
            if h.shut { want = 0.0 }
            if let Some(i) = h.row {
                let c = self.hover_at(i, n) + size * 0.5;
                if had.is_none() || self.still { h.light = c }
                h.light = h.light.lerp(c, 1.0 - decay(45.0, dt));
                h.lean = if self.still { V2::ZERO } else { h.lean.lerp(((p - c) * 0.14).clamp_len(MENU.lean), 1.0 - decay(18.0, dt)) };
            } else { h.lean = V2::ZERO }
        } else { h.row = None }
        h.lit = if h.row.is_some() { h.lit + dt } else { 0.0 };
        h.snap = if h.row.is_some() { (h.snap + 16.0 * dt).min(1.0) } else { (h.snap - 16.0 * dt).max(0.0) };
        if self.still { h.snap = h.row.is_some() as u8 as f32 }
        h.a = if want > h.a { (h.a + if h.calm < 0.7 { IN_FIGHT } else { feel.fade_in } * dt).min(want) } else { (h.a - feel.fade_out * dt).max(want) };
        self.hover = h;
    }
    /// Whether the right button now means the lit row.
    pub fn on_row(&self) -> bool { self.hover.sure() }
    /// The right button with a row lit: that order, for this one.
    pub fn take_hover(&mut self, c: &mut Cmd) -> Option<u8> {
        let k = self.hover.k;
        let job = self.hover.rows.0[self.hover.row?].0;
        (self.hover.row, self.hover.shut, self.hover.from) = (None, true, self.mouse);
        match job {
            J_BE => { self.who = 1 << k; self.switch(); return None }
            J_WALL | J_GUN | J_DRONE => { self.who = 1 << k; self.who_t = 0.0; self.ask_place(job); return None }
            J_ATTACK => { let (id, p) = self.hover_foe(k)?; (c.order, c.foe) = (Some(p), id) }
            _ => c.order = Some(self.world.pl.p),
        }
        c.job = job;
        (self.who, self.who_t) = (u8::MAX, 9.0);
        Some(1 << k)
    }

    /// How clearly the sector of each of them shows: with the menu of the one
    /// pointed at. While another is marked, faintly, so that gaps can be seen.
    pub fn zones_shown(&self, play: bool) -> [f32; MAX_MATES] {
        std::array::from_fn(|k| {
            let mark = self.hold.filter(|h| h.edge.is_some() || h.given);
            if !play { 0.0 } else if let Some(h) = mark { if h.on != Some(k) { 0.3 } else if h.given { 1.0 } else { 0.0 } } else if self.hover.k == k { self.hover.a } else { 0.0 }
        })
    }
    /// Where the four marks of the crosshair are drawn: their middle, and how
    /// far out they stand. Snapped they hold the lit row between them.
    pub fn marks(&self, gap: f32) -> (V2, V2) {
        let (h, open) = (&self.hover, v2(gap, gap));
        if self.pad || h.snap <= 0.0 { return (self.mouse, open) }
        (self.mouse.lerp(h.light + h.lean, h.snap), open.lerp(self.row_size() * 0.5 + v2(1.0, 1.0), h.snap))
    }
    pub fn hover_ui(&mut self) {
        let h = self.hover;
        if h.a < 0.03 || h.shut && h.a < 0.1 { return }
        let (rows, n) = h.rows;
        let (l, size, k) = (&MENU, self.row_size(), self.hover_k());
        for (i, &(job, s)) in rows[..n].iter().enumerate() {
            let lit = h.row == Some(i);
            // They come out from behind the soldier.
            let q = self.hover_at(i, n);
            let slide = if self.still { 0.0 } else { l.slide * (1.0 - h.a) };
            let q = q + v2((h.at.x - q.x - size.x * 0.5).signum() * slide, 0.0) + if lit { h.lean } else { V2::ZERO };
            let (ui, art) = (&mut self.ui, &self.art);
            if !art.draw(ui, art::ROW, q.x, q.y, size.x, size.y, h.a) { ui.rect(q.x, q.y, size.x, size.y, c(l.back.0, l.back.1 * h.a)) }
            if lit {
                let at = h.light - size * 0.5 + h.lean;
                if !art.draw(ui, art::ROW_LIT, at.x, at.y, size.x, size.y, h.a) { ui.rect(at.x, at.y, size.x, size.y, c(l.lit.0, l.lit.1 * h.a)) }
            }
            let (e, ink) = (l.icon * k, if lit { l.ink_lit } else { l.ink });
            let left = if art.draw(ui, icon(job), q.x + 6.0 * k, q.y + (size.y - e) * 0.5, e, e, ink.1 * h.a) { e } else { 0.0 };
            ui.text(1, true, q.x + (size.x + left) * 0.5, q.y + size.y * 0.5 - l.type_size * k * 0.6, l.type_size * k, c(ink.0, ink.1 * h.a), s);
        }
    }
}
