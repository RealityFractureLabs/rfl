// The gate: one mission in four acts. The team breaks into a base and gets
// stuck before the hall with the portal. Whoever looks around finds out what
// the soldiers are really doing there, and can make peace over their radio;
// whoever does not has to shoot their way through. Then the portal bursts,
// there is a while to prepare, and a swarm comes for the machine that closes
// it. The place, the acts and who is there; `swarm` has the creatures, `story`
// the words.
use crate::hunt::*;
use crate::kit::*;
use crate::level::*;
use crate::light::LAMP0;
use crate::math::*;
use crate::mate::*;
use crate::side::*;
use crate::sim::*;
use crate::site::*;
use crate::story;
use crate::swarm::*;
use crate::team::*;

pub const ATTACK: u8 = 0;
pub const PREPARE: u8 = 1;
pub const SWARM: u8 = 2;
pub const OVER: u8 = 3;

/// The machine that shuts the portal, the portal, the radio and the workbench.
pub const ENGINE: V2 = v2(0.0, -4.0);
pub const PORTAL_AT: V2 = v2(0.0, -40.0);
pub const RADIO_AT: V2 = v2(13.0, 15.0);
pub const BENCH_AT: V2 = v2(-13.0, 15.0);
pub const CLUE_N: usize = 4;
pub const CLUE_AT: [V2; CLUE_N] = [v2(-17.5, 36.5), v2(-18.5, 21.5), v2(18.5, 21.5), v2(16.0, -5.0)];
/// The wall between the hall and the machine.
pub const HALL_Y: f32 = -17.0;
/// This many make the commander listen.
pub const ENOUGH: u32 = 2;
/// Where the swarm climbs out behind everybody's back.
pub const HOLES: [V2; 3] = [v2(-17.0, 50.0), v2(18.0, 48.0), v2(1.0, 53.0)];
const FROM: V2 = v2(0.0, 146.0);

/// What V does at a clue, the radio and the bench, for `World::handy`.
pub const H_CLUE: u8 = 11;
pub const H_RADIO: u8 = 15;
pub const H_BENCH: u8 = 16;
pub const H_CHARGE: u8 = 17;
/// And at things they built: turn a gun, mend a barricade.
pub const H_AIM: u8 = 18;
pub const H_MEND: u8 = 19;
/// Seconds to set the charge at the portal.
pub const CHARGE_TIME: f32 = 6.0;

/// The numbers that make this easier or harder. Seconds, unless said otherwise.
pub struct Rules {
    /// To prepare, with peace and without. To shut the gate.
    pub calm: f32, pub rush: f32, pub seal: f32,
    /// What the machine stands.
    pub engine: f32,
    /// Squads that come to hold the line, men in each, and the time between.
    pub squads: u8, pub men: usize, pub every: f32,
    /// What those of the line stand compared to others.
    pub tough: f32,
    /// Creatures in all, how many more when there are soldiers to help, and at
    /// once at most.
    pub bugs: f32, pub more: f32, pub most: usize,
    /// From this part of the time on they also come from the south.
    pub south: f32,
}
pub const RULES: Rules = Rules { calm: 90.0, rush: 50.0, seal: 150.0, engine: 100.0, squads: 8, men: 5, every: 14.0, tough: 2.6, bugs: 1950.0, more: 1.5, most: 460, south: 0.45 };
/// Parts that a thing takes to build.
pub const WALL_COST: i32 = 2;
pub const GUN_COST: i32 = 8;
pub const MINE_COST: i32 = 1;
pub const WALL_HP: i32 = 70;
/// How far from themselves somebody can build.
pub const BUILD_FAR: f32 = 9.0;

#[derive(Clone, Copy)]
pub struct Stand {
    pub on: bool, pub act: u8,
    /// Left of the preparation, or into the swarm.
    pub t: f32,
    pub clues: u8, pub peace: bool,
    /// The step of the talk plus one, nothing while nobody talks.
    pub talk: u8,
    /// A clue being read, plus one, and for how long still.
    pub read: u8, pub read_t: f32,
    /// A line on screen.
    pub line: u8, pub line_t: f32,
    pub engine: f32, pub engine_hit: f32,
    pub parts: i32,
    /// Squads still in the hall, until the next, and how long its doors stay open.
    pub squads: u8, pub next: f32, pub open: f32,
    /// How far the player's helmet has let go of its lie, 0 to 1.
    pub clear: f32,
    pub south: bool, pub big: u8,
    /// The workbench is wanted.
    pub bench: bool,
    /// Parts there were when the portal gave way, -1 before; and whether this is
    /// another try from there.
    pub kept: i32, pub again: bool,
    pub killed: u32,
    /// Somebody got inside the wall, and how long a bunker has been telephoning.
    pub entered: bool, pub ring: f32,
    /// The searchlights that have been shot out.
    pub glass: [bool; 2],
    /// The beams of the two bunkers.
    pub heavy: [crate::reflex::Heavy; 2],
}
pub const STAND0: Stand = Stand {
    on: false, act: ATTACK, t: 0.0, clues: 0, peace: false, talk: 0, read: 0, read_t: 0.0, line: 0, line_t: 0.0, engine: RULES.engine, engine_hit: 0.0,
    parts: 6, squads: RULES.squads, next: 5.0, open: 0.0, clear: 0.0, south: false, big: 0, bench: false, kept: -1, again: false, killed: 0, entered: false, ring: 0.0, glass: [false; 2], heavy: [crate::reflex::HEAVY0; 2],
};

const ROOMS: [Room; 8] = [
    Room { x0: -20, x1: -9, y0: 14, y1: 23, kind: DEPOT }, Room { x0: 9, x1: 20, y0: 14, y1: 23, kind: OFFICE },
    Room { x0: -20, x1: -12, y0: -12, y1: 1, kind: BARRACKS }, Room { x0: 12, x1: 20, y0: -12, y1: 1, kind: INFIRMARY },
    Room { x0: -25, x1: 25, y0: -57, y1: -18, kind: HALL }, crate::woods::HUT,
    Room { x0: -25, x1: 25, y0: -16, y1: 31, kind: OUTSIDE }, Room { x0: -25, x1: 25, y0: 33, y1: 149, kind: OUTSIDE },
];
/// Where the soldiers stand once they are friends.
const POSTS: [V2; 14] = [
    v2(-3.0, -13.0), v2(3.0, -13.0), v2(-19.5, -14.6), v2(19.5, -14.6), v2(-7.0, -9.0), v2(7.0, -9.0), v2(0.0, -10.5),
    v2(-3.0, 4.5), v2(3.0, 4.5), v2(-12.0, 4.5), v2(12.0, 4.5), v2(-6.0, 0.0), v2(6.0, 0.0), v2(0.0, 2.0),
];

impl World {
    pub fn start_stand(&mut self, team: [Fighter; TEAM]) {
        self.stand = Stand { on: true, ..STAND0 };
        self.begin_site(team);
        self.banner(1);
    }
    /// Another try from the moment the portal gave way, with the whole team and
    /// the parts there were.
    pub fn hold_again(&mut self, team: [Fighter; TEAM], peace: bool, parts: i32) {
        self.start_stand(team);
        self.pl.p = self.open_near(v2(0.0, 5.0));
        for k in 0..SLOTS {
            if !self.mates[k].live { continue }
            let p = self.open_near(v2((k % 5) as f32 * 1.4 - 2.8, 6.0));
            (self.mates[k].p, self.mates[k].way, self.mates[k].post) = (p, p, p);
        }
        if peace { self.make_peace(); self.stand.clear = 1.0 } else {
            for e in self.en.iter_mut() { e.live = false }
            for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.live = false } }
            self.burst(RULES.rush);
            self.banner(15);
        }
        (self.stand.parts, self.stand.kept, self.stand.again) = (parts, parts, true);
        self.rebuild_grid();
        self.map_steps();
    }
    pub fn banner(&mut self, what: u8) { (self.stand.line, self.stand.line_t) = (what, 4.5) }
    /// Where a mission begins.
    pub fn site_start(&self) -> V2 { if self.stand.on { FROM } else { crate::site::START } }

    // ---- the place ---------------------------------------------------------

    pub fn gate_base(&mut self) {
        (self.hw, self.hh) = (25.5, 150.5);
        (self.pl.p, self.pl.v) = (FROM, V2::ZERO);
        self.portal = Portal { live: true, p: PORTAL_AT, ..PORTAL0 };
        for c in 0..CELLS {
            let p = Self::centre(c);
            self.place[c] = if p.x.abs() < 2.6 && p.y > 8.0 { ROAD } else if p.y > 60.0 && (p.x * 0.35 + p.y * 0.23).sin() + (p.y * 0.31 - p.x * 0.17).sin() > 0.55 { GRASS } else if p.y > 60.0 || p.y > 41.0 && p.y < 50.0 { WOODS } else if p.y > 33.0 && (p.y > 50.0 || p.y < 41.0) && (p.x * 0.4 + p.y * 0.3).sin() > 0.2 { GRASS } else { OUTSIDE };
        }
        self.plan.n = ROOMS.len();
        self.plan.rooms[..ROOMS.len()].copy_from_slice(&ROOMS);
        for r in ROOMS.iter().filter(|r| r.kind != OUTSIDE) { for y in r.y0 - 1..=r.y1 + 1 { for x in r.x0 - 1..=r.x1 + 1 { self.place[Self::cell(v2(x as f32, y as f32))] = r.kind } } }
        let (door, pane) = (Some(Surf::Door), Some(Surf::Window));
        // The outer wall with the gate shot open, and a hole on either side.
        self.wall_line(true, 32, -26, 26, &[(-18, None), (-1, None), (1, None), (17, None)], Surf::Brick);
        // The workshop and the radio house.
        for (x0, x1, inner) in [(-21, -8, -8), (8, 21, 8)] {
            let mid = (x0 + x1) / 2;
            self.wall_line(true, 13, x0, x1, &[(mid - 3, pane), (mid + 3, pane)], Surf::Brick);
            self.wall_line(true, 24, x0, x1, &[(mid - 3, pane), (mid + 1, door)], Surf::Brick);
            self.wall_line(false, x0 + x1 - inner, 13, 24, &[], Surf::Brick);
            self.wall_line(false, inner, 13, 24, &[(18, door)], Surf::Brick);
        }
        // The line they hold.
        self.wall_line(true, 7, -26, 26, &[(-15, None), (-1, None), (1, None), (14, None)], Surf::Wall);
        // Barracks and infirmary, on either side of the machine.
        for (x0, x1, inner) in [(-21, -11, -11), (11, 21, 11)] {
            let mid = (x0 + x1) / 2;
            self.wall_line(true, -13, x0, x1, &[(mid, pane)], Surf::Brick);
            self.wall_line(true, 2, x0, x1, &[(mid, pane)], Surf::Brick);
            self.wall_line(false, x0 + x1 - inner, -13, 2, &[], Surf::Brick);
            self.wall_line(false, inner, -13, 2, &[(-8, pane), (-3, door)], Surf::Brick);
        }
        // The hall, behind steel.
        let steel = Some(Surf::Steel);
        self.wall_line(true, -17, -26, 26, &[(-22, steel), (-1, steel), (1, steel), (21, steel)], Surf::Wall);
        self.wall_line(true, -29, -26, -11, &[(-16, None)], Surf::Wall);
        self.wall_line(true, -29, 11, 26, &[(16, None)], Surf::Wall);
        for (x, y) in [(-7.0, -24.0), (7.0, -24.0), (-9.0, -36.0), (9.0, -36.0), (-9.0, -46.0), (9.0, -46.0), (-19.0, -40.0), (19.0, -40.0)] { self.rock(x, y, 0.55, 0.55, Surf::Tall) }
        // The machine, sandbags, trucks, crates.
        self.add_cover(Cover { live: true, p: ENGINE, hx: 1.3, hy: 1.3, h: 1.9, round: true, surf: Surf::Tall, ..C0 });
        for (x, y, hx, hy) in [(-5.0, 28.6, 1.6, 0.2), (5.0, 28.6, 1.6, 0.2), (-4.2, 11.0, 1.6, 0.2), (4.2, 11.0, 1.6, 0.2), (-14.0, 4.6, 1.6, 0.2), (15.0, 4.6, 1.6, 0.2), (-3.4, 3.4, 1.4, 0.2), (3.4, 3.4, 1.4, 0.2), (-5.0, -13.4, 1.6, 0.2), (5.0, -13.4, 1.6, 0.2),
            (-12.0, 38.0, 1.5, 0.2), (9.0, 37.0, 1.5, 0.2), (-4.0, -21.0, 1.5, 0.2), (4.0, -21.0, 1.5, 0.2)] { self.rock(x, y, hx, hy, Surf::Block) }
        for (x, y, hx, hy) in [(-5.5, 20.5, 1.1, 2.4), (15.5, 28.2, 2.4, 1.1), (-15.0, 28.4, 2.4, 1.1), (6.5, 43.0, 1.1, 2.4)] { self.rock(x, y, hx, hy, Surf::Truck) }
        for (x, y) in [(5.4, 16.0), (5.4, 17.2), (4.6, 24.0), (-3.6, 25.0), (-6.0, 15.6), (-23.6, 12.0), (23.4, 20.0), (-8.0, 5.2), (8.0, 5.4), (-24.0, -8.0), (24.0, -4.0), (12.0, -21.0), (-12.0, -22.0)] { self.rock(x, y, 0.5, 0.5, Surf::Crate) }
        self.build_woods();
        for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.locked = true } }
        self.map_walls();
        self.map_steps();
        let mut keep = [V2::ZERO; 40];
        let mut n = 0;
        for c in self.cover.iter().filter(|c| c.live && (c.door() || c.surf == Surf::Window)) { if n < 32 { keep[n] = c.p; n += 1 } }
        for q in [RADIO_AT, BENCH_AT, CLUE_AT[1], CLUE_AT[2], CLUE_AT[3]] { keep[n] = q; n += 1 }
        for r in ROOMS[..4].iter().chain([&crate::woods::HUT]) { self.furnish(r, &keep[..n]) }
        // The woods in the south, with room for what climbs out of the ground.
        for t in 0..8000 {
            let p = v2(self.rng.range(-24.6, 24.6), self.rng.range(34.5, 149.0));
            let stone = t % 6 == 0;
            let r = if stone { self.rng.range(0.5, 0.9) } else { self.rng.range(0.3, 0.45) };
            if p.x.abs() < 3.4 || (p - FROM).len() < 6.0 || HOLES.iter().any(|h| (*h - p).len() < 3.0) || (CLUE_AT[0] - p).len() < 2.0 || !stone && p.y < 40.0 || self.keep_clear(p, stone) { continue }
            if self.cover.iter().any(|q| q.live && (q.p.x - p.x).abs() < q.hx + r + 1.9 && (q.p.y - p.y).abs() < q.hy + r + 1.9) { continue }
            if self.cover.iter().filter(|q| q.live).count() > MAX_COVER - 70 { break }
            if stone { self.rock(p.x, p.y, r, r, Surf::Rock) } else { self.rock(p.x, p.y, r, r, Surf::Tree) }
        }
        for (b, p) in self.barrels.iter_mut().zip([v2(3.4, 26.8), v2(-9.0, 10.0), v2(10.0, 9.4), v2(-15.0, -21.0), v2(15.0, -21.0)]) { *b = Barrel { live: true, p, v: V2::ZERO, fuse: -1.0 } }
    }
    pub fn light_gate(&mut self) {
        for (x, y) in Self::WOOD_LAMPS.into_iter().chain([(3.6, 34.0), (-3.6, 30.0), (-18.0, 34.0), (18.5, 34.0), (-6.6, 22.0), (6.4, 12.0), (-14.0, 21.0), (15.0, 20.0), (-13.0, 9.4), (13.0, 9.4), (-4.4, 5.8), (4.4, 5.8), (-16.0, -5.0), (16.0, -6.0), (-6.0, -8.0), (6.0, -8.0), (-20.5, -15.0), (20.5, -15.0), (-5.0, -19.0), (5.0, -19.0), (-20.0, -24.0), (20.0, -24.0), (-7.0, -40.0), (7.0, -40.0)]) {
            let Some(k) = self.lamps.iter().position(|l| !l.live) else { return };
            self.lamps[k] = LAMP0;
            (self.lamps[k].live, self.lamps[k].p) = (true, v2(x, y));
            self.trace_lamp(k);
        }
    }
    pub fn equip_gate(&mut self) {
        self.term = crate::hack::TERM0;
        for (x, y, k) in [(-10.5, 22.0, PK_AMMO), (-19.0, 16.0, PK_PARTS), (10.5, 22.0, PK_AMMO), (19.0, 16.0, PK_KIT), (-23.0, 29.0, PK_PARTS), (23.0, 14.0, PK_PARTS), (-23.5, 9.5, PK_AMMO), (-18.0, -10.0, PK_PARTS), (18.0, -10.0, PK_KIT), (13.5, -10.0, PK_VEST), (-14.0, -1.0, PK_AMMO), (23.0, -24.0, PK_PARTS), (-23.0, -24.0, PK_AMMO), (9.0, 27.0, PK_PARTS)] {
            let p = self.open_near(v2(x, y));
            self.lay(p, k)
        }
    }
    pub fn staff_gate(&mut self) {
        // The road and the outer wall.
        for (k, x, y, b) in [(DRIFTER, -4.0, 30.0, 255), (DRIFTER, 4.0, 30.0, 255), (SPLITTER, 0.0, 27.0, 255), (DRIFTER, -16.0, 30.0, 255), (DRIFTER, 0.0, 38.0, 0), (DRIFTER, 1.0, 39.0, 0), (DRIFTER, 17.0, 30.0, 255)] { self.man(k, x, y, b, false); }
        // The yard and its two houses.
        for (k, x, y, b) in [(DRIFTER, 0.0, 19.0, 1), (SPLITTER, 1.0, 20.0, 1), (DRIFTER, -14.0, 18.0, 255), (DRIFTER, 15.0, 17.0, 255), (DRIFTER, 6.0, 14.0, 255)] { self.man(k, x, y, b, false); }
        self.man(SPITTER, 12.0, 19.0, 255, true);
        // The line that holds.
        for (k, x, y) in [(GUARD, -3.4, 5.0), (GUARD, 3.4, 5.0), (DRIFTER, -14.0, 3.4), (DRIFTER, 15.0, 3.4), (MORTAR, 0.0, 0.0), (SPLITTER, -7.0, 4.0), (SPLITTER, 7.0, 4.0), (WARDEN, 0.0, 5.0)] { let i = self.man(k, x, y, LOOKOUT, false); self.steel(i) }
        for (k, x, y) in [(MEDIC, 14.0, -6.0), (ENGINEER, -6.0, -6.0), (GUARD, -3.0, -22.0), (GUARD, 3.0, -22.0), (GUARD, -5.0, -37.0), (GUARD, 5.0, -37.0), (SPITTER, 0.0, -45.0)] { self.man(k, x, y, 255, false); }
        for (x, y) in [(-5.6, 5.6), (6.6, 5.6)] { let i = self.man(TURRET, x, y, 255, false); self.steel(i) }
        self.staff_woods();
        self.plan.beds[0] = self.open_near(v2(15.0, -8.0));
        self.plan.bed_n = 1;
        for e in self.en.iter_mut().filter(|e| e.live && e.beat == 255) { e.post = Some(e.p) }
        // Lights everywhere and nothing in the way: they see far.
        for e in self.en.iter_mut().filter(|e| e.live && human(e.kind)) { e.far = e.far.max(1.45) }
    }
    pub fn beats_gate(&mut self) {
        self.watch.beats[0] = [v2(-10.0, 40.0), v2(0.0, 37.0), v2(12.0, 41.0), v2(1.0, 44.0)];
        self.watch.beats[1] = [v2(0.0, 26.0), v2(-7.0, 10.0), v2(0.0, 12.0), v2(7.0, 27.0)];
        for b in 0..2 { for s in 0..4 { let q = self.watch.beats[b][s]; self.watch.beats[b][s] = self.open_near(q) } }
        self.wire_woods();
    }

    // ---- finding out -------------------------------------------------------

    pub fn known_clues(&self) -> u32 { self.stand.clues.count_ones() }
    /// What V does here, as `handy`.
    pub fn handy_gate(&self) -> u8 {
        let near = |q: V2, r: f32| (q - self.pl.p).len() < r;
        if let Some(k) = (0..CLUE_N).find(|&k| self.stand.clues & 1 << k == 0 && near(CLUE_AT[k], 1.7)) { return H_CLUE + k as u8 }
        if self.stand.act == ATTACK && near(RADIO_AT, 1.7) { return H_RADIO }
        if near(BENCH_AT, 1.9) { return H_BENCH }
        if self.stand.act == ATTACK && near(PORTAL_AT, 3.0) { return H_CHARGE }
        self.at_works()
    }
    pub fn handled(&mut self, what: u8) {
        match what {
            H_RADIO => { self.stand.talk = 1; self.emit(EV_RADIO, RADIO_AT, 1.0, V2::ZERO, 0.0, 0.0) }
            H_BENCH => self.stand.bench = true,
            H_AIM | H_MEND => self.see_to(what),
            H_CHARGE => { self.blast(0.3, PORTAL_AT, 0.5, 4.0, 60.0, OWN_BARREL); self.burst(RULES.rush); self.banner(15) }
            _ => {
                let k = (what - H_CLUE) as usize % CLUE_N;
                self.stand.clues |= 1 << k;
                (self.stand.read, self.stand.read_t) = (k as u8 + 1, 9.0);
                self.emit(EV_RADIO, CLUE_AT[k], 0.6, V2::ZERO, 0.0, 0.0);
                if self.known_clues() == ENOUGH && self.stand.act == ATTACK { self.banner(3) }
            }
        }
    }
    pub fn may_say(&self, k: usize) -> bool { self.stand.talk > 0 && story::TALK[self.stand.talk as usize - 1].answers.get(k).is_some_and(|a| a.1 == 0 || self.known_clues() >= ENOUGH) }
    /// The answer that was picked.
    pub fn answer(&mut self, k: usize) {
        if !self.may_say(k) { return }
        let to = story::TALK[self.stand.talk as usize - 1].answers[k].2;
        self.stand.talk = 0;
        match to {
            story::PEACE => self.make_peace(),
            story::WAR => { self.banner(6); self.stand.next = 0.0; self.noise(self.pl.p, 30.0) }
            story::WAR_LATER => self.banner(5),
            t => self.stand.talk = t + 1,
        }
    }
    /// All soldiers come over. They bring whoever is left, and take their posts.
    pub fn make_peace(&mut self) {
        self.stand.peace = true;
        self.allies = crate::allies::ALLIES0;
        self.set_feud(BASE_SIDE, BEYOND, true);
        let up = self.en.iter().filter(|e| e.live && human(e.kind)).count();
        for k in up..14 { let q = v2((k % 5) as f32 * 1.6 - 3.0, -21.0 - (k / 5) as f32 * 1.6); self.man([DRIFTER, SPLITTER, DRIFTER, GUARD][k % 4], q.x, q.y, 255, false); }
        let mut n = 0;
        for i in 0..MAX_ENEMIES {
            if !self.en[i].live || self.en[i].side != BASE_SIDE { continue }
            self.join(i, TEAM_SIDE);
            // Nothing left to weld at the portal.
            if self.en[i].kind == ENGINEER { self.en[i].kind = DRIFTER }
            let post = self.open_near(POSTS[n % POSTS.len()]);
            let e = &mut self.en[i];
            (e.wound, e.fear, e.beat, e.hp) = (false, 0.0, 255, e.hp.max(e.max_hp * 0.7));
            if e.kind != TURRET { e.post = Some(post); e.role = 0; e.state = T_SEEK; n += 1 }
        }
        for o in self.orbs.iter_mut() { o.live = false }
        self.stand.parts += 22;
        self.banner(4);
        self.emit(EV_MATE, self.pl.p, 1.0, V2::ZERO, 3.0, 0.0);
        self.burst(RULES.calm);
    }
    /// The portal gives way. From now on it is a matter of time.
    fn burst(&mut self, t: f32) {
        (self.stand.act, self.stand.t, self.stand.kept) = (PREPARE, t, self.stand.parts);
        self.stand.next = 3.0;
        self.set_feud(BASE_SIDE, BEYOND, true);
        self.portal.state = P_OPEN;
        for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.live = false } }
        self.grid_t = 0.0;
        for (x, y, b) in [(-8.0, -19.0, 0), (9.0, 10.0, 0), (-9.0, 9.0, 0)] { let _ = b; let p = self.open_near(v2(x, y)); self.lay(p, PK_AMMO) }
        self.emit(EV_CLEAR, self.pl.p, 0.0, V2::ZERO, 2.0, 0.0);
        self.map_flow();
    }

    // ---- the acts ----------------------------------------------------------

    pub fn direct_stand(&mut self, dt: f32) {
        self.site.note.1 -= dt;
        let s = &mut self.stand;
        s.line_t -= dt;
        s.read_t -= dt;
        s.engine_hit = (s.engine_hit - dt).max(0.0);
        if s.peace { s.clear = (s.clear + dt * 0.45).min(1.0) }
        if self.cleared { self.clear_t += dt; self.step_bugs(dt); return }
        match self.stand.act {
            ATTACK => {
                self.step_woods();
                // Once they fight for the yard, more come out of the hall, to a point.
                if self.stand.squads > 0 && (self.pl.p.y < 10.0 || self.en.iter().any(|e| e.live && e.foe && human(e.kind) && e.info < FIGHT && e.p.y < 26.0)) {
                    self.stand.next -= dt;
                    if self.stand.next <= 0.0 { self.reinforce() }
                }
                // The doors of the hall are open while a squad comes out, and for
                // good once there is nobody left to send.
                let was = self.stand.open > 0.0;
                self.stand.open -= dt;
                if self.stand.squads == 0 && self.stand.next <= 0.0 && !was { self.stand.open = 9999.0; self.banner(14) }
                if self.stand.squads == 0 { self.stand.next -= dt }
                if was != (self.stand.open > 0.0) { let on = self.stand.open > 0.0; for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.locked = !on } } }
            }
            PREPARE => {
                self.stand.t -= dt;
                if self.stand.peace && self.stand.next > 0.0 { self.stand.next -= dt; if self.stand.next <= 0.0 { self.banner(7) } }
                if self.stand.t <= 0.0 { (self.stand.act, self.stand.t, self.stand.next) = (SWARM, 0.0, 0.0); self.banner(8); self.allies_brace(); self.emit(EV_BEAST, PORTAL_AT, 1.0, V2::ZERO, DEMON as f32, 0.0) }
            }
            SWARM => self.pour(dt),
            _ => {}
        }
        self.step_allies(dt);
        self.step_bugs(dt);
        self.fire_at_bugs(dt);
        if self.stand.engine <= 0.0 && self.stand.act == SWARM {
            self.stand.act = OVER;
            self.banner(13);
            self.site.lost = true;
            self.blast(0.0, ENGINE, 0.8, 5.0, 60.0, OWN_BARREL);
        }
    }
    /// The best they have, for where it matters.
    fn steel(&mut self, i: usize) { if let Some(e) = self.en.get_mut(i) { e.hp *= RULES.tough; e.max_hp *= RULES.tough; e.nerve *= 1.6; if e.kind == DRIFTER { e.arm = 1 } } }
    fn reinforce(&mut self) {
        self.stand.next = RULES.every;
        if self.en.iter().filter(|e| e.live && e.foe).count() > 26 { return }
        self.stand.squads -= 1;
        self.stand.open = 3.5;
        for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.locked = false } }
        if self.stand.squads == RULES.squads - 1 { self.banner(2) }
        let me = self.pl.p;
        for k in 0..RULES.men {
            let kind = [DRIFTER, SPLITTER, GUARD, DRIFTER, SPITTER, CHARGER, WARDEN][(self.stand.squads as usize * 2 + k) % 7];
            let i = self.man(kind, k as f32 * 1.5 - 3.0, -20.0 - (k % 2) as f32 * 1.4, PARTY, false);
            if i >= MAX_ENEMIES { continue }
            self.steel(i);
            let e = &mut self.en[i];
            e.far = 1.45;
            (e.info, e.last, e.state, e.goal, e.n, e.t) = (FIGHT + 0.1, me, T_SEEK, e.p, 0, 0.0);
        }
    }
    /// The gate closes, slowly, and until it has they keep coming.
    fn pour(&mut self, dt: f32) {
        self.stand.t += dt;
        let k = self.stand.t / RULES.seal;
        if k >= 1.0 {
            self.stand.act = OVER;
            self.banner(12);
            self.site.won = true;
            self.cleared = true;
            self.swarm.end();
            for e in self.en.iter_mut().filter(|e| e.live && e.side == BEYOND) { e.hp = 0.0; e.live = false }
            self.portal.state = P_BUILD;
            self.emit(EV_CLEAR, self.pl.p, 0.0, V2::ZERO, 1.0, 0.0);
            return;
        }
        if !self.stand.south && k > RULES.south { self.stand.south = true; self.banner(9); for h in HOLES { self.emit(EV_BREACH, h, 0.4, V2::ZERO, 2.0, 0.0) } }
        // Six waves, each a little worse than the one before, with a breath between.
        let beat = (k * 6.0).fract();
        let push = if beat < 0.72 { 1.4 } else { 0.0 } * (0.55 + 0.9 * k);
        self.stand.next += RULES.bugs * if self.stand.peace { RULES.more } else { 1.0 } / RULES.seal * push * dt;
        while self.stand.next >= 1.0 {
            self.stand.next -= 1.0;
            if self.swarm.n >= RULES.most { break }
            let south = self.stand.south && self.rng.f() < 0.38;
            let at = if south { HOLES[self.rng.below(HOLES.len())] } else { PORTAL_AT };
            let p = at + self.rng.dir() * self.rng.range(0.3, 2.2);
            let fat = self.rng.f() < (0.02 + 0.05 * k) * if self.stand.peace { 3.1 } else { 1.3 };
            self.swarm.add(p, if fat { FAT } else { SMALL }, self.rng.f());
        }
        // Something bigger with the third wave and every one after it.
        let wave = (k * 6.0) as u8;
        if wave >= 2 && self.stand.big < wave - 1 {
            self.stand.big = wave - 1;
            self.banner(10);
            for j in 0..(wave as usize - 1) * if self.stand.peace { 2 } else { 1 } { self.man(if j % 3 == 0 { DEMON } else { HOUND }, j as f32 * 1.4 - 2.0, PORTAL_AT.y + 3.0, 255, false); }
        }
    }
    /// How far the gate has shut, 0 to 1.
    pub fn shut(&self) -> f32 { if self.stand.act == OVER { 1.0 } else if self.stand.act == SWARM { self.stand.t / RULES.seal } else { 0.0 } }
}
