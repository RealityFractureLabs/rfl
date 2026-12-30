// The holodeck's programs: an empty room, things built in it, and what is to
// happen when. A program is a page of commands, one a line, the same ones as
// anybody can say; `when` and `every` keep some for later. There is no loop, no
// name for anything outside the room, and a bound on everything, so a program by
// a stranger can do no more than fill the room. Only with `--cfg lab`.
use crate::lab::{quoted, Said, Words};
use crate::hunt::*;
use crate::level::*;
use crate::math::*;
use crate::sim::*;
use crate::*;

const MOST_THINGS: usize = 120;
const MOST_RULES: usize = 60;
const MOST_LATER: usize = 60;
const MOST_WORDS: usize = 200;

#[derive(Clone, Copy)]
enum Part { Solid(Cover), Light(V2), Keg(V2) }
/// Something built, that has a name and can be moved, turned and removed.
#[derive(Clone)]
pub struct Thing {
    pub name: String, what: String, stuff: String, hole: String, size: (f32, f32), pub p: V2, turns: u8,
    /// Where its parts are kept: covers, lamps from 10000, barrels from 20000.
    at: Vec<(usize, V2)>,
}
#[derive(Clone, PartialEq)]
enum When { Clear, Left(usize), Time(f32), Hit, Down, Near(String, f32), Broken(String), Alarm, Kills(u32), Every(f32) }
#[derive(Clone)]
struct Rule { text: String, when: When, acts: Vec<String>, done: bool, armed: bool, next: f32 }
#[derive(Clone)]
pub struct Hall {
    pub title: String, pub about: String, things: Vec<Thing>, rules: Vec<Rule>, later: Vec<(f32, String)>, said: Vec<String>,
    /// Seconds since the program began, times hit and killed, enemies down at its start.
    pub t: f32, pub hits: u32, pub downs: u32, kills0: u32, was: (i32, f32), pub over: bool, count: u32,
    pub room: (f32, f32),
    /// Commands of rules that went wrong, for whoever wrote them.
    faults: Vec<String>,
    /// What stood here before each piece of building, to take it back.
    past: Vec<Vec<Thing>>,
}
const HALL0: Hall = Hall { title: String::new(), about: String::new(), things: Vec::new(), rules: Vec::new(), later: Vec::new(), said: Vec::new(), t: 0.0, hits: 0, downs: 0, kills0: 0, was: (0, 0.0), over: false, count: 0, room: (0.0, 0.0), faults: Vec::new(), past: Vec::new() };
static mut HALL: Hall = HALL0;
pub fn hall() -> &'static mut Hall { unsafe { &mut *(&raw mut HALL) } }

const STUFFS: [(&str, Surf); 4] = [("wood", Surf::Wood), ("brick", Surf::Brick), ("concrete", Surf::Wall), ("block", Surf::Block)];
/// Single pieces: half its size, height, how much it stands, round.
const PIECES: [(&str, Surf, f32, f32, f32, i32, bool); 13] = [
    ("crate", Surf::Crate, 0.5, 0.5, LOW, CRATE_HP, false), ("tree", Surf::Tree, 0.4, 0.4, 1.9, 0, true), ("rock", Surf::Rock, 1.0, 1.0, LOW, 0, true), ("boulder", Surf::Rock, 1.6, 1.6, 2.2, 0, true),
    ("pillar", Surf::Tall, 0.55, 0.55, 1.9, 0, true), ("truck", Surf::Truck, 2.4, 1.1, 1.6, 0, false), ("desk", Surf::Desk, 0.8, 0.42, LOW, 0, false), ("bed", Surf::Bed, 0.95, 0.45, LOW, 0, false),
    ("shelf", Surf::Shelf, 1.1, 0.24, HIGH, 0, false), ("door", Surf::Door, 1.0, 0.1, HIGH, 100, false), ("steeldoor", Surf::Steel, 1.0, 0.14, HIGH, 90, false), ("window", Surf::Window, 1.0, 0.18, LOW, 1, false), ("cover", Surf::Block, 1.4, 0.2, LOW, 0, false),
];
const DIRS: [(&str, V2); 4] = [("down", V2 { x: 0.0, y: 1.0 }), ("left", V2 { x: -1.0, y: 0.0 }), ("up", V2 { x: 0.0, y: -1.0 }), ("right", V2 { x: 1.0, y: 0.0 })];

impl Thing {
    fn low(&self) -> bool { self.stuff == "block" }
    /// Half of what it takes up.
    pub fn half(&self) -> V2 {
        let (w, h) = (self.size.0 * 0.5, self.size.1 * 0.5);
        if self.turns % 2 == 0 { v2(w, h) } else { v2(h, w) }
    }
    /// A wall along x round the middle, in pieces, with a hole in the middle of it.
    fn run(&self, out: &mut Vec<Part>, y: f32, from: f32, to: f32, hole: &str) {
        let surf = STUFFS.iter().find(|s| s.0 == self.stuff).map_or(Surf::Brick, |s| s.1);
        let (h, hp) = (if self.low() { LOW } else { HIGH }, if surf == Surf::Wood { WOOD_HP } else { 0 });
        let mut put = |a: f32, b: f32, h: f32, t: f32, surf: Surf, hp: i32| if b - a > 0.05 { out.push(Part::Solid(Cover { live: true, p: v2((a + b) * 0.5, y), hx: (b - a) * 0.5, hy: t, h, surf, hp, ..C0 })) };
        let mid = ((from + to) * 0.5).round();
        let (a, b) = if hole.is_empty() || to - from < 3.0 { (to, to) } else { (mid - 1.0, mid + 1.0) };
        for (s, e) in [(from, a), (b, to)] {
            let n = if matches!(surf, Surf::Wall | Surf::Block) { 1 } else { ((e - s) / 2.2).ceil().max(1.0) as i32 };
            for k in 0..n { let l = (e - s) / n as f32; put(s + l * k as f32, s + l * (k + 1) as f32, h, 0.2, surf, hp) }
        }
        if a < b { match hole { "door" => put(a, b, HIGH, 0.1, Surf::Door, 100), "steeldoor" => put(a, b, HIGH, 0.14, Surf::Steel, 90), "window" => put(a, b, LOW, 0.18, Surf::Window, 1), "low" => put(a, b, LOW, 0.18, Surf::Block, 0), _ => {} } }
    }
    fn parts(&self) -> Vec<Part> {
        let mut o = Vec::new();
        let (w, h) = (self.size.0 * 0.5, self.size.1 * 0.5);
        match self.what.as_str() {
            "house" => {
                // The door looks down until it is turned. Windows on two other sides.
                self.run(&mut o, h, -w, w, if self.hole.is_empty() { "door" } else { &self.hole });
                self.run(&mut o, -h, -w, w, "window");
                let n = o.len();
                for (x, hole) in [(-w, "window"), (w, "")] { self.run(&mut o, x, -h, h, hole) }
                for q in &mut o[n..] { if let Part::Solid(c) = q { (c.p, c.hx, c.hy) = (v2(c.p.y, c.p.x), c.hy, c.hx) } }
                o.push(Part::Light(v2(0.0, -h + 0.3)));
            }
            "wall" => self.run(&mut o, 0.0, -w, w, &self.hole),
            "lamp" => { o.push(Part::Solid(Cover { live: true, hx: 0.12, hy: 0.12, h: 1.9, round: true, surf: Surf::Tall, ..C0 })); o.push(Part::Light(v2(0.0, 0.2))) }
            "barrel" => o.push(Part::Keg(V2::ZERO)),
            s => if let Some(&(_, surf, hx, hy, h, hp, round)) = PIECES.iter().find(|p| p.0 == s) { o.push(Part::Solid(Cover { live: true, hx, hy, h, surf, hp, round, ..C0 })) },
        }
        for q in &mut o {
            for _ in 0..self.turns {
                let r = |p: V2| v2(-p.y, p.x);
                match q { Part::Solid(c) => (c.p, c.hx, c.hy) = (r(c.p), c.hy, c.hx), Part::Light(p) | Part::Keg(p) => *p = r(*p) }
            }
            match q { Part::Solid(c) => c.p += self.p, Part::Light(p) | Part::Keg(p) => *p += self.p }
        }
        o
    }
    fn line(&self) -> String {
        let mut o = format!("build {}", self.what);
        if matches!(self.what.as_str(), "house" | "wall") { o += &format!(" {}x{} {}", self.size.0, self.size.1, self.stuff); if !self.hole.is_empty() { o += &format!(" with {}", self.hole) } }
        if self.turns > 0 { o += &format!(" facing {}", DIRS[self.turns as usize % 4].0) }
        o + &format!(" as {} at {} {}", self.name, self.p.x, self.p.y)
    }
}

impl Hall {
    pub fn things_at(&self, i: usize) -> (V2, V2) { (self.things[i].p, self.things[i].half()) }
    pub fn things_gone(&mut self) { self.things.clear() }
}
impl World {
    /// The empty room, in place of the Range's field.
    pub fn bare_field(&mut self) {
        let (w, h) = hall().room;
        (self.hw, self.hh) = (w, h);
        for c in 0..CELLS { let p = Self::centre(c); if p.x.abs() < w + 1.0 && p.y.abs() < h + 1.0 { self.place[c] = OUTSIDE } }
        (self.pl.p, self.pl.v, self.pl.face) = (v2(0.0, (h * 0.5).round()), V2::ZERO, v2(0.0, -1.0));
        self.portal = Portal { live: true, p: v2(300.0, 300.0), ..PORTAL0 };
        self.plan = Plan { n: 1, way: v2(0.0, -1.0), ..PLAN0 };
        let (x, y) = (w as i32, h as i32);
        self.plan.rooms[0] = Room { x0: -x, x1: x, y0: -y, y1: y, kind: OUTSIDE };
        self.map_walls();
        self.map_steps();
    }
    fn lay_thing(&mut self, t: &mut Thing) -> bool {
        t.at.clear();
        for q in t.parts() {
            let slot = match q {
                Part::Solid(c) => self.cover.iter().position(|s| !s.live).map(|i| { self.cover[i] = c; (i, c.p) }),
                Part::Light(p) => self.set_lamp(p).map(|i| (10000 + i, p)),
                Part::Keg(p) => self.barrels.iter().position(|b| !b.live).map(|i| { self.barrels[i] = Barrel { live: true, p, v: V2::ZERO, fuse: -1.0 }; (20000 + i, p) }),
            };
            match slot { Some(s) => t.at.push(s), None => { self.lift_thing(t); return false } }
        }
        true
    }
    /// How much of it still stands, 0 to 1.
    fn whole(&self, t: &Thing) -> f32 {
        let n = t.at.iter().filter(|(i, p)| match *i { i if i < 10000 => self.cover[i].live && self.cover[i].p == *p, i if i < 20000 => self.lamps[i - 10000].live && !self.lamps[i - 10000].broken, i => self.barrels[i - 20000].live }).count();
        n as f32 / t.at.len().max(1) as f32
    }
    fn lift_thing(&mut self, t: &mut Thing) {
        for &(i, p) in &t.at {
            // A slot may hold something else by now.
            match i { 0..10000 => if self.cover[i].p == p { self.cover[i].live = false }, 10000..20000 => if self.lamps[i - 10000].p == p { self.lamps[i - 10000].live = false }, _ => self.barrels[i - 20000].live &= (self.barrels[i - 20000].p - p).len() > 0.5 }
        }
        t.at.clear();
    }
    /// After building: ways, sight, light, and what is indoors.
    fn settle(&mut self) {
        for c in self.cells() { if self.place[c] != 0 { self.place[c] = OUTSIDE } }
        for t in hall().things.iter().filter(|t| t.what == "house") {
            let h = t.half();
            for c in self.cells() { let d = Self::centre(c) - t.p; if d.x.abs() < h.x && d.y.abs() < h.y { self.place[c] = BARRACKS } }
        }
        self.top = MAX_COVER;
        self.rebuild_grid();
        (self.banded, self.grid_t) = (false, 0.0);
        for l in self.lamps.iter_mut().filter(|l| l.live) { l.soil() }
        // Nobody is walled in.
        if self.wall[Self::cell(self.pl.p)] { self.pl.p = self.open_near(self.pl.p); self.rebuild_grid() }
        for i in 0..MAX_ENEMIES { if self.en[i].live && self.wall[Self::cell(self.en[i].p)] { self.en[i].p = self.open_near(self.en[i].p) } }
        for i in 0..crate::mate::MAX_MATES { if self.mates[i].live && self.wall[Self::cell(self.mates[i].p)] { self.mates[i].p = self.open_near(self.mates[i].p) } }
    }
}

impl Game {
    pub fn thing(&self, name: &str) -> Option<usize> {
        let all = &hall().things;
        if matches!(name, "last" | "it" | "that") { return all.len().checked_sub(1) }
        let near = |k: &str| (0..all.len()).filter(|&i| all[i].what == k).min_by(|&a, &b| (all[a].p - self.world.pl.p).len2().total_cmp(&(all[b].p - self.world.pl.p).len2()));
        // Its name, or the nearest of a kind.
        all.iter().position(|t| t.name == name).or_else(|| near(name))
    }
    fn named(&self, w: &mut Words) -> Result<usize, String> {
        w.take("the");
        let n = w.next().ok_or("which one?")?;
        self.thing(n).ok_or_else(|| format!("nothing here is called `{n}`: {}", hall().things.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")))
    }
    pub fn things_told(&self) -> String {
        format!("[{}]", hall().things.iter().map(|t| { let whole = self.world.whole(t); format!("{{\"name\":{},\"x\":{},\"y\":{},\"wide\":{},\"deep\":{},\"whole\":{:.2}}}", quoted(&t.name), t.p.x, t.p.y, t.half().x * 2.0, t.half().y * 2.0, whole) }).collect::<Vec<_>>().join(","))
    }
    /// Time, kills and hits, for `clock`.
    pub fn hall_clock(&self) -> String { let h = hall(); format!("{} {} {} {}", h.t, self.world.kills.wrapping_sub(h.kills0), h.hits, h.downs) }
    pub fn hall_told(&self) -> String {
        let h = hall();
        format!("{{\"title\":{},\"about\":{},\"seconds\":{:.1},\"hits\":{},\"downs\":{},\"kills\":{},\"over\":{},\"rulesWaiting\":{},\"faults\":[{}]}}", quoted(&h.title), quoted(&h.about), h.t, h.hits, h.downs, self.world.kills.wrapping_sub(h.kills0), h.over, h.rules.iter().filter(|r| !r.done).count(), h.faults.iter().map(|f| quoted(f)).collect::<Vec<_>>().join(","))
    }
    pub fn take_said(&mut self) -> String { let o = hall().said.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(","); hall().said.clear(); format!("[{o}]") }

    /// The room, what stands in it and what waits, as the program that makes it.
    /// `all`: also the rules that have been used, for keeping it as a program.
    pub fn hall_lines(&self, all: bool) -> Vec<String> {
        let h = hall();
        let mut o = Vec::new();
        if !h.title.is_empty() { o.push(format!("program {}", h.title)); if !h.about.is_empty() { o.push(format!("about {}", h.about)) } }
        o.push(if self.world.range.bare { format!("room {} {}", h.room.0 * 2.0, h.room.1 * 2.0) } else { "range".into() });
        o.extend(h.things.iter().map(Thing::line));
        o.extend(h.rules.iter().filter(|r| all || !r.done && !h.over).map(|r| r.text.clone()));
        if !all { o.extend(h.later.iter().map(|(t, a)| format!("when time {t:.2}: {a}"))) }
        o
    }
    pub fn room(&mut self, w: f32, h: f32) {
        // Whole cells, with the middle of one in the middle.
        let fit = |v: f32| ((v.clamp(8.0, 51.0) - 1.0) * 0.5).round() + 0.5;
        hall().room = (fit(w), fit(h));
        let s = self.next_seed();
        self.world.reset(s);
        self.world.start_room();
        self.who = u8::MAX;
        self.synth.playing = true;
        self.empty_hall();
        self.go(Screen::Play);
    }
    /// Nothing built is left, nothing waits.
    pub fn empty_hall(&mut self) {
        let h = hall();
        (h.things, h.later, h.faults, h.past) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        // What waited belonged to the program before, unless one is just being read.
        if h.t > 0.0 { (h.title, h.about, h.rules) = (String::new(), String::new(), Vec::new()) }
        (h.t, h.hits, h.downs, h.over, h.count) = (0.0, 0, 0, false, 0);
        h.kills0 = self.world.kills;
        h.was = (self.world.pl.hp, 0.0);
    }

    /// The commands of this file. Nothing when it is none of them.
    pub fn order_hall(&mut self, what: &str, w: &mut Words) -> Option<Said> { Some(match what {
        "room" => { let a = w.num().unwrap_or(37.0); let b = w.num().unwrap_or(a.min(29.0)); self.room(a, b); Ok("an empty room".into()) }
        "program" => {
            let t = w.rest();
            if t.is_empty() || t.chars().count() > 60 { return Some(Err("program needs a title, 60 letters at most".into())) }
            let h = hall();
            (h.title, h.about, h.rules) = (t.clone(), String::new(), Vec::new());
            h.t = 0.0;
            self.all_default();
            self.room(37.0, 29.0);
            Ok(t)
        }
        "stop" => { let h = hall(); (h.title, h.about, h.rules) = (String::new(), String::new(), Vec::new()); self.all_default(); self.room(37.0, 29.0); Ok("the empty room".into()) }
        "about" => { hall().about = w.rest().chars().take(MOST_WORDS).collect(); Ok("noted".into()) }
        "say" => { let t: String = w.rest().chars().take(MOST_WORDS).collect(); if t.is_empty() { return Some(Err("say what?".into())) } if hall().said.len() < 8 { hall().said.push(t) } Ok("said".into()) }
        "win" | "lose" => {
            let t: String = w.rest().chars().take(MOST_WORDS).collect();
            let (k, h) = (self.world.kills.wrapping_sub(hall().kills0), hall());
            h.over = true;
            h.later.clear();
            let first = if !t.is_empty() { t } else if what == "win" { "Well done".into() } else { "That did not work".into() };
            h.said.push(format!("{}. {:.0} seconds, {k} down, hit {}", first.trim_end_matches('.'), h.t, match h.hits { 0 => "never".into(), 1 => "once".into(), n => format!("{n} times") }));
            Ok("over".into())
        }
        "clock" => { let v = w.num().unwrap_or(0.0).max(0.0); self.world.wave_t = v; let h = hall(); h.t = w.num().unwrap_or(h.t).max(0.0); if let Some(k) = w.num() { h.kills0 = self.world.kills.wrapping_sub(k as u32); h.hits = w.num().unwrap_or(0.0) as u32; h.downs = w.num().unwrap_or(0.0) as u32 } for r in &mut h.rules { if let When::Every(n) = r.when { r.next = h.t + n } } Ok("so late".into()) }
        "when" | "every" => self.rule_in(what, w),
        "build" | "move" | "turn" | "remove" => {
            let was = hall().things.clone();
            let said = self.change(what, w);
            if said.is_ok() { let h = hall(); if h.past.len() >= 20 { h.past.remove(0); } h.past.push(was) }
            said
        }
        "unbuild" => {
            let h = hall();
            let n = w.num().unwrap_or(1.0).max(1.0) as usize;
            if h.past.len() < n { return Some(Err("nothing built to take back".into())) }
            let mut want = h.past.drain(h.past.len() - n..).next().unwrap_or_default();
            let mut have = std::mem::take(&mut h.things);
            // What is the same stays as it is, with its marks and holes.
            for t in &mut want { let i = have.iter().position(|o| o.line() == t.line()); if let Some(i) = i { *t = have.remove(i) } else { t.at.clear() } }
            for t in &mut have { self.world.lift_thing(t) }
            for t in want.iter_mut().filter(|t| t.at.is_empty()) { self.world.lay_thing(t); }
            hall().things = want;
            self.world.settle();
            Ok("as it was before".into())
        }
        _ => return None,
    }) }
    fn change(&mut self, what: &str, w: &mut Words) -> Said { match what {
        "build" => self.build(w),
        "move" => { let i = self.named(w)?; let half = hall().things[i].half(); let (p, _, _) = self.where_to(w, 4.0, half)?; self.relay(i, |t| t.p = p) }
        "turn" => {
            let i = self.named(w)?;
            let n = DIRS.iter().position(|d| d.0 == w.peek());
            let by = if n.is_none() { w.num().unwrap_or(1.0) as i32 } else { 0 };
            self.relay(i, |t| t.turns = n.map_or((t.turns as i32 + by).rem_euclid(4) as u8, |k| k as u8))
        }
        _ => {
            if w.take("everything") { let mut all = std::mem::take(&mut hall().things); for t in &mut all { self.world.lift_thing(t) } self.world.settle(); return Ok(format!("{} gone", all.len())) }
            let i = self.named(w)?;
            let mut t = hall().things.remove(i);
            self.world.lift_thing(&mut t);
            self.world.settle();
            Ok(format!("{} gone", t.name))
        }
    } }
    /// Changes one thing and puts it back, on whole cells and inside the room.
    fn relay(&mut self, i: usize, f: impl FnOnce(&mut Thing)) -> Said {
        let mut t = hall().things[i].clone();
        self.world.lift_thing(&mut t);
        let old = Thing { at: Vec::new(), ..t.clone() };
        f(&mut t);
        self.snap(&mut t);
        let ok = self.world.lay_thing(&mut t);
        if !ok { t = old; self.world.lay_thing(&mut t); }
        let said = format!("{} at {} {}", t.name, t.p.x, t.p.y);
        hall().things[i] = t;
        self.world.settle();
        if ok { Ok(said) } else { Err("no room for more".into()) }
    }
    fn snap(&self, t: &mut Thing) {
        let h = t.half();
        let (w, whole) = (&self.world, matches!(t.what.as_str(), "house" | "wall" | "door" | "steeldoor" | "window"));
        // Walls stand on the middles of cells, so that nobody slips past them.
        let fit = |p: f32, h: f32, most: f32| { let m = (most - h).max(0.0); let p = p.clamp(-m, m); if whole { let r = (p - h).round() + h; if r + h > most { r - 1.0 } else if r - h < -most { r + 1.0 } else { r } } else { (p * 4.0).round() * 0.25 } };
        t.p = v2(fit(t.p.x, if h.x < 0.3 { 0.0 } else { h.x }, w.hw - 0.5), fit(t.p.y, if h.y < 0.3 { 0.0 } else { h.y }, w.hh - 0.5));
    }
    fn build(&mut self, w: &mut Words) -> Said {
        if hall().things.len() >= MOST_THINGS { return Err("120 things at most".into()) }
        let _ = w.take("a") || w.take("an");
        let mut what = w.next().ok_or("build what?")?.to_string();
        let mut t = Thing { name: String::new(), what: String::new(), stuff: String::new(), hole: String::new(), size: (0.0, 0.0), p: V2::ZERO, turns: 0, at: Vec::new() };
        let stuff = |s: &str| STUFFS.iter().find(|k| k.0 == s || matches!(s, "wooden" | "wood") && k.0 == "wood").map(|k| k.0.to_string());
        // `build brick wall`, and `build brick` alone for one of it.
        if let Some(s) = stuff(&what) { t.stuff = s; what = if matches!(w.peek(), "wall" | "house") { w.next().unwrap_or("wall").into() } else { "wall".into() } }
        if !matches!(what.as_str(), "house" | "wall" | "lamp" | "barrel") && !PIECES.iter().any(|p| p.0 == what) {
            return Err(format!("can't build `{what}`: house, wall, lamp, barrel, {}", PIECES.map(|p| p.0).join(", ")));
        }
        let mut turned = None;
        // What it is called, how it stands and what is in it may come before or
        // after the place.
        let mut i = w.at;
        while i < w.all.len() {
            let k = w.all[i];
            if !matches!(k, "as" | "facing" | "with" | "long") { i += 1; continue }
            w.all.remove(i);
            if matches!(w.all.get(i), Some(&"a" | &"an")) { w.all.remove(i); }
            if i >= w.all.len() { return Err(format!("{k} what?")) }
            let v = w.all.remove(i);
            match k {
                "long" => t.size.0 = v.parse().ok().filter(|v: &f32| v.is_finite()).ok_or("how long?")?,
                "facing" => turned = Some(DIRS.iter().position(|k| k.0 == v).ok_or("facing up, down, left or right")? as u8),
                "with" => { if !matches!(v, "door" | "steeldoor" | "window" | "gap" | "low") { return Err("with door, steeldoor, window, low or gap".into()) } t.hole = v.into() }
                _ => { if v.len() > 24 || !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') || !v.starts_with(|c: char| c.is_ascii_alphabetic()) || matches!(v, "last" | "it" | "that" | "the" | "everything" | "me" | "player") || hall().things.iter().any(|t| t.name == v) { return Err(format!("`{v}` can't be a name, or is taken")) } t.name = v.into() }
            }
        }
        loop {
            let k = w.peek().to_string();
            if let Some((a, b)) = k.split_once('x').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))).filter(|s| s.0.is_finite() && s.1.is_finite()) { t.size = (a, b); w.at += 1 }
            else if let Some(s) = stuff(&k) { t.stuff = s; w.at += 1 }
            else { break }
        }
        let house = what == "house";
        if house || what == "wall" {
            if t.stuff.is_empty() { t.stuff = "brick".into() }
            let d = if house { (8.0, 6.0) } else { (4.0, 0.0) };
            let fit = |v: f32, d: f32| if v == 0.0 { d } else { v.round().clamp(if house { 4.0 } else { 1.0 }, 40.0) };
            t.size = (fit(t.size.0, d.0), if house { fit(t.size.1, d.1) } else { 0.0 });
        } else { t.size = PIECES.iter().find(|p| p.0 == what).map_or((0.5, 0.5), |p| (p.2 * 2.0, p.3 * 2.0)) }
        t.what = what;
        // Across the way one looks, unless told; a house shows its door.
        // By a number or by another thing it stands upright on the screen, or across
        // the way from that thing.
        let rest = &w.all[w.at.min(w.all.len())..];
        let by = rest.iter().any(|k| matches!(*k, "at" | "inside")) || rest.iter().zip(rest.iter().skip(1)).any(|(a, b)| matches!(*a, "of" | "from" | "by") && !matches!(*b, "me" | "player"));
        let f = if !by { self.world.pl.face } else if !house && rest.iter().any(|k| matches!(*k, "left" | "right" | "west" | "east")) { v2(1.0, 0.0) } else { v2(0.0, -1.0) };
        t.turns = turned.unwrap_or(if f.y.abs() >= f.x.abs() { if house && f.y > 0.0 { 2 } else { 0 } } else if house && f.x < 0.0 { 3 } else { 1 });
        let (p, _, _) = self.where_to(w, 3.0, t.half())?;
        if w.at < w.all.len() { return Err(format!("not understood: {}", w.all[w.at..].join(" "))) }
        t.p = p;
        self.snap(&mut t);
        if t.name.is_empty() { loop { hall().count += 1; t.name = format!("{}{}", t.what, hall().count); if !hall().things.iter().any(|o| o.name == t.name) { break } } }
        if !self.world.lay_thing(&mut t) { return Err("no room for more".into()) }
        let said = format!("{} at {} {}", t.name, t.p.x, t.p.y);
        hall().things.push(t);
        self.world.settle();
        Ok(said)
    }

    // ---- what is to happen when -------------------------------------------------

    fn rule_in(&mut self, what: &str, w: &mut Words) -> Said {
        if hall().rules.len() >= MOST_RULES { return Err("60 rules at most".into()) }
        let text = format!("{what} {}", w.rest());
        let (head, acts) = text.split_once(':').ok_or("a rule is `when ...: command; command`")?;
        let h: Vec<&str> = head.split_whitespace().skip(1).collect();
        let num = |i: usize| h.get(i).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite() && *v >= 0.0);
        let when = if what == "every" { When::Every(num(0).ok_or("every how many seconds?")?.max(1.0)) } else { match h.first().copied().unwrap_or("") {
            "clear" => When::Clear, "time" => When::Time(num(1).ok_or("when time N")?), "hit" => When::Hit, "down" => When::Down, "alarm" => When::Alarm,
            "kills" => When::Kills(num(1).ok_or("when kills N")? as u32),
            "near" => When::Near(h.get(1).ok_or("near what?")?.to_string(), num(2).unwrap_or(2.0)),
            "broken" => When::Broken(h.get(1).ok_or("broken what?")?.to_string()),
            _ if h.get(1) == Some(&"left") => When::Left(num(0).ok_or("when N left")? as usize),
            k => return Err(format!("no `when {k}`: clear, N left, time N, kills N, hit, down, alarm, near NAME [METRES], broken NAME")),
        } };
        let acts: Vec<String> = acts.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if acts.is_empty() || acts.len() > 20 { return Err("1 to 20 commands for a rule".into()) }
        // A rule does things in the room; it makes no rules and starts nothing.
        const MAY: [&str; 25] = ["spawn", "clear", "heal", "health", "ammo", "weapon", "give", "go", "squad", "wind", "fire", "smoke", "blast", "barrel", "build", "move", "turn", "remove", "set", "say", "win", "lose", "wait", "person", "put"];
        for a in &acts { let k = a.split_whitespace().next().unwrap_or(""); if !MAY.contains(&k) { return Err(format!("`{k}` can't stand in a rule")) } }
        let next = if let When::Every(n) = when { hall().t + n } else { 0.0 };
        hall().rules.push(Rule { text: text.clone(), when, acts, done: false, armed: false, next });
        Ok("it waits".into())
    }
    /// Once a frame, while it is played.
    pub fn step_hall(&mut self, dt: f32) {
        if !self.world.range.on { return }
        let h = hall();
        if h.over { return }
        h.t += dt;
        // Hit: some health gone, or what would have been the end.
        let (hp, said) = (self.world.pl.hp, if self.world.range.said.0 == 2 { self.world.range.said.1 } else { 0.0 });
        let down = said > h.was.1;
        let hit = down || hp < h.was.0;
        h.was = (hp, said);
        h.hits += hit as u32;
        h.downs += down as u32;
        let left = self.world.en.iter().filter(|e| e.live && e.foe && !matches!(e.kind, DUMMY) && e.state != T_GIVE).count();
        let kills = self.world.kills.wrapping_sub(h.kills0);
        let mut due: Vec<String> = Vec::new();
        // Several `when clear` are one after the other: waves.
        let mut clear_seen = false;
        for r in h.rules.iter_mut().filter(|r| !r.done) {
            let yes = match &r.when {
                When::Clear => { if clear_seen { continue } clear_seen = true; r.armed |= left > 0; let coming = |a: &String| a.starts_with("spawn"); r.armed && left == 0 && !due.iter().any(coming) && !h.later.iter().any(|l| coming(&l.1)) }
                When::Left(n) => { r.armed |= left > *n; r.armed && left <= *n }
                When::Time(t) => h.t >= *t,
                When::Hit => hit, When::Down => down, When::Kills(n) => kills >= *n,
                When::Alarm => self.world.en.iter().any(|e| e.live && e.foe && e.kind != DUMMY && e.spawn <= 0.0 && e.info < FIGHT),
                When::Near(name, m) => h.things.iter().find(|t| t.name == *name).is_some_and(|t| { let (d, s) = (self.world.pl.p - t.p, t.half()); v2((d.x.abs() - s.x).max(0.0), (d.y.abs() - s.y).max(0.0)).len() < *m }),
                When::Broken(name) => h.things.iter().find(|t| t.name == *name).is_some_and(|t| self.world.whole(t) < 0.4),
                When::Every(n) => { let y = h.t >= r.next; if y { r.next = h.t + n } y }
            };
            if !yes { continue }
            r.done = !matches!(r.when, When::Every(_));
            let mut wait = 0.0;
            for a in &r.acts {
                if let Some(n) = a.strip_prefix("wait") { wait += n.trim().parse::<f32>().unwrap_or(1.0).clamp(0.0, 600.0); continue }
                if wait > 0.0 { if h.later.len() < MOST_LATER { h.later.push((h.t + wait, a.clone())) } } else { due.push(a.clone()) }
            }
        }
        let now = h.t;
        h.later.retain(|(t, a)| if *t <= now { due.push(a.clone()); false } else { true });
        for a in due { if hall().over { break } if let Err(e) = self.order_in(&mut Words::of(&a)) { if hall().faults.len() < 20 { hall().faults.push(format!("{a}: {e}")) } } }
    }
}
