// The compound: one long mission outdoors, by night. Three guard houses lie on
// the way up to a big house. Each has a telephone line to it, and three boxes
// can cut the line. If word gets up there they dig in for good; if it does
// not, nobody in the house expects anything. Five fighters go, and the player
// is whichever of them they choose to be.
use crate::knobs::*;
use crate::hunt::*;
use crate::kit::*;
use crate::level::*;
use crate::light::LAMP0;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;
use crate::team::*;
use crate::watch::{BEATS, STOPS, CALL_TIME, T_CALL, WT_ALERT};

/// On foot to whoever still has a line, or to the house itself.
pub const T_UP: u8 = 20;
/// Beats that are none: a lookout who stays put, and those who come down the
/// hill to look for the intruders.
pub const LOOKOUT: u8 = 252;
pub const PARTY: u8 = 253;

pub const SAY_DEAD: u8 = 63;
pub const SAY_RUN: u8 = 64;
pub const SAY_SNIP: u8 = 65;
pub const SAY_OPEN: u8 = 66;
pub const SAY_WIRE: u8 = 67;
pub const SAY_BODY: u8 = 68;
pub const SAY_OUT: u8 = 69;

pub const BOXES: usize = 3;
/// Where the boxes stand, from the south: past each the line of all guard
/// houses below it goes up the hill.
pub const BOX_AT: [V2; BOXES] = [v2(-20.0, 70.0), v2(20.0, 39.0), v2(-19.0, -47.0)];
pub const STATIONS: [&str; 3] = ["South post", "Motor pool", "Gatehouse"];
/// The steel gate, the hall of the house, the plans, and the way out.
pub const GATE: V2 = v2(0.5, -66.0);
pub const HALL_AT: V2 = v2(0.0, -98.0);
pub const PLANS_AT: V2 = v2(0.0, -123.0);
pub const EXIT: V2 = v2(0.0, -146.0);
pub const START: V2 = v2(0.0, 146.0);
/// Seconds: a wire for those who know how and those who do not, a fence, the
/// gate for one of the team who is told to, and how long the fallen last.
const SNIP: f32 = 1.2;
const FUMBLE: f32 = 4.0;
const FENCE_CUT: f32 = 1.6;
const HACK: f32 = 9.0;
pub const FALLEN: f32 = 45.0;
const TICK: f32 = 0.4;
/// Beyond this from everybody in the team nobody has to think.
const ASLEEP: f32 = 62.0;

/// Notes in the middle of the screen, by number.
pub const NOTES: [&str; 19] = [
    "", "Line cut: nobody below here can call the house", "The gate is open", "The house knows. They are digging in",
    "Their line is dead: one of them runs up to the house", "The runner is down", "You have the plans. Get out to the north",
    "is down. Help them within 45 seconds", "is dead", "The gate reports to the house: cut the box in the fence first",
    "Only somebody light gets over a fence", "Gate alarm! The house heard it", "The gate is locked again",
    "The base knows. The bunkers are wide awake", "Line cut: nobody here can call the base", "Their line is dead: one of them runs for the base",
    "Nobody heard you come in: half their squads are asleep",
    "Seen! One of them runs for the telephone in the hut", "A searchlight is out",
];

/// What a house that has been warned has in store. `DIG` is the place to make
/// the loud way easier or harder; none of it counts while the house knows nothing.
#[derive(Clone, Copy)]
pub struct Dig {
    /// Squads that come out one after the other, men in each, and seconds between.
    pub squads: u8, pub men: u8, pub every: f32,
    /// How many of all who come are the best they have: armored, long bursts.
    pub best: f32,
    /// What everybody up there stands compared to before, and how long they aim.
    pub tough: f32, pub aim: f32,
}
pub const DIG: Dig = Dig { squads: 10, men: 6, every: 13.0, best: 0.8, tough: 2.2, aim: 0.5 };
/// Where squads come from: whichever is out of sight and not too far.
const DOORS: [V2; 9] = [v2(0.0, -73.0), v2(-18.0, -72.0), v2(19.0, -82.0), v2(0.0, -98.0), v2(-23.0, -110.0), v2(23.0, -99.0), v2(0.0, -132.0), v2(0.0, -56.0), v2(-20.0, -30.0)];
const SQUAD: [u8; 7] = [DRIFTER, SPLITTER, GUARD, SPITTER, DRIFTER, CHARGER, SPLITTER];
/// More than this many of them after the team at once is no use to anybody.
const CROWD: usize = 14;

#[derive(Clone, Copy)]
pub struct Site {
    pub on: bool,
    pub team: [Fighter; TEAM], pub pack: [Player; TEAM],
    /// Who is being played, and who will not come back.
    pub me: u8, pub gone: [bool; TEAM],
    pub cut: [bool; BOXES],
    /// The house has been told, and for how long it has known.
    pub knows: bool, pub knows_t: f32,
    /// Somebody on the way up on foot, and seconds until the next one thinks of it.
    pub runner: u16, pub wait: f32,
    /// The plans are in hand; out, or everybody lost.
    pub got: bool, pub won: bool, pub lost: bool, pub shut: f32,
    /// What V is working on, and for how long now.
    pub hand: u8, pub hand_t: f32,
    pub note: (u8, f32, u8),
    /// What is in store, squads still to come, and seconds until the next.
    pub dig: Dig, pub left: u8, pub next: f32,
    pub kills: u32, stage: u8,
    seen: V2,
}
const PACK0: Player = PL0;
pub const SITE0: Site = Site {
    on: false, team: FIRST_TEAM, pack: [PACK0; TEAM], me: 0, gone: [false; TEAM], cut: [false; BOXES], knows: false, knows_t: 0.0, runner: 0, wait: 0.0,
    got: false, won: false, lost: false, shut: 0.0, hand: 0, hand_t: 0.0, note: (0, 0.0, 0), dig: DIG, left: 0, next: 0.0, kills: 0, stage: 0, seen: V2::ZERO,
};

const RM: [Room; 15] = [
    // The guard houses.
    Room { x0: 5, x1: 11, y0: 96, y1: 101, kind: BARRACKS },
    Room { x0: -14, x1: -6, y0: 43, y1: 49, kind: CANTEEN },
    Room { x0: 6, x1: 11, y0: -52, y1: -46, kind: BARRACKS }, Room { x0: 13, x1: 19, y0: -52, y1: -46, kind: OFFICE },
    // The big house, three by three, with the hall in the front.
    Room { x0: -6, x1: 6, y0: -103, y1: -94, kind: HALL }, Room { x0: -20, x1: -8, y0: -103, y1: -94, kind: BARRACKS }, Room { x0: 8, x1: 20, y0: -103, y1: -94, kind: CANTEEN },
    Room { x0: -6, x1: 6, y0: -115, y1: -105, kind: CORRIDOR }, Room { x0: -20, x1: -8, y0: -115, y1: -105, kind: DEPOT }, Room { x0: 8, x1: 20, y0: -115, y1: -105, kind: LABORATORY },
    Room { x0: -6, x1: 6, y0: -127, y1: -117, kind: OFFICE }, Room { x0: -20, x1: -8, y0: -127, y1: -117, kind: CHAPEL }, Room { x0: 8, x1: 20, y0: -127, y1: -117, kind: INFIRMARY },
    // Outdoors last, so that a place inside is never taken for the yard.
    Room { x0: -25, x1: 25, y0: -92, y1: -67, kind: OUTSIDE }, Room { x0: -25, x1: 25, y0: -65, y1: 150, kind: OUTSIDE },
];
const CONTROL: usize = 3;

impl World {
    pub fn start_site(&mut self, team: [Fighter; TEAM]) {
        self.stand = crate::stand::STAND0;
        self.begin_site(team);
    }
    /// Everybody of the team at the start of whichever mission it is.
    pub fn begin_site(&mut self, team: [Fighter; TEAM]) {
        self.swarm.end();
        self.site = Site { on: true, team, ..SITE0 };
        self.armory = false;
        self.torch = false;
        self.start_wave(6);
        for k in 0..TEAM { self.site.pack[k] = self.outfit(&team[k]) }
        self.pl = Player { p: self.pl.p, face: v2(0.0, -1.0), inv: 1.0, ..self.site.pack[0] };
        for k in 0..MAX_MATES {
            let p = self.open_near(self.site_start() + v2(if k % 2 == 0 { -1.4 } else { 1.4 }, 1.4 + (k / 2) as f32 * 1.3));
            self.mates[k] = Mate { p, way: p, post: p, face: -1.5708, ..self.as_mate(k + 1, p) };
        }
        self.rebuild_grid();
        self.send_dog();
    }
    /// Whether this one is one of the chosen, with a weapon and a trade.
    pub fn fighter(&self, m: &Mate) -> bool { m.kind != TURRET && (self.site.on || m.f > 0 && self.crew > 0) }
    /// Takes the second to the fifth of the team along into a run.
    pub fn take_crew(&mut self, team: [Fighter; TEAM], n: u8) {
        self.crew = n.min(MAX_MATES as u8);
        self.site.team = team;
        for k in 0..TEAM { self.site.pack[k] = self.outfit(&team[k]) }
    }
    /// What somebody with this mix sets out with.
    fn outfit(&self, f: &Fighter) -> Player {
        let (b, arm) = (f.build(), f.arm as usize);
        let hp = b.hp + if self.deadly { 0 } else { 4 };
        let mut p = Player { hp, max_hp: hp, own: 1 | 1 << arm, weapon: arm, mag: self.cap_of(arm), turners: 1, bigs: 0, ..PL0 };
        p.spare = [0; ARMS.len()];
        let k = if f.craft == SOLDIER { 2 } else { 1 };
        p.spare[PISTOL] = 42;
        p.spare[arm] = FILL[arm] * k;
        p.nades = 2 * k;
        p.flashes = 1 + k;
        (p.mines, p.wires) = match f.craft { CUTTER => (3, 3), FIXER => (2, 2), _ => (1, 0) };
        p
    }
    /// Fighter number `f` as one of the squad, standing at `p`.
    pub fn as_mate(&self, f: usize, p: V2) -> Mate {
        let q = &self.site.pack[f];
        let c = self.site.team[f].craft;
        Mate { live: true, f: f as u8, kind: self.site.team[f].kind(), hp: q.hp, p, way: p, post: p, planks: if c == FIXER { 3 } else { 0 }, guns: (c == FIXER) as u8 * 2, ..MATE0 }
    }
    /// What the played fighter's traits come to. Elsewhere everybody is plain.
    pub fn me(&self) -> Build { if self.site.on { self.site.team[self.site.me as usize].build() } else { PLAIN } }
    pub fn craft(&self) -> u8 { if self.site.on { self.site.team[self.site.me as usize].craft } else { SOLDIER } }
    pub fn mate_build(&self, m: &Mate) -> Build { if self.fighter(m) { self.site.team[m.f as usize].build() } else { PLAIN } }
    pub fn note(&mut self, what: u8, who: u8) {
        // The same news, in the words for the gate.
        let what = match what { 3 if self.stand.on => 13, 1 if self.stand.on => 14, 4 if self.stand.on => 15, w => w };
        self.site.note = (what, 4.0, who)
    }

    // ---- changing places ---------------------------------------------------

    /// The player goes on as number `k` of the squad. Whoever they were stays
    /// where they stand, and so does everybody who was following.
    pub fn swap_to(&mut self, k: usize) -> bool {
        if !self.site.on || k >= MAX_MATES || !self.mates[k].live || self.mates[k].down > 0.0 || self.mates[k].remote || self.cleared { return false }
        let (m, old) = (self.mates[k], self.site.me as usize);
        self.pl.stash[self.pl.weapon] = self.pl.mag;
        self.site.pack[old] = self.pl;
        for o in self.mates[..MAX_MATES].iter_mut().filter(|o| o.live && !o.hold) { (o.hold, o.post, o.watch, o.job, o.foe) = (true, o.p, o.p + from_angle(o.face) * 5.0, J_GO, 0) }
        let was = self.pl;
        let mut left = Mate { hold: true, face: was.face.angle(), watch: was.p + was.face * 5.0, hp: was.hp, planks: self.site.pack[old].planks, guns: self.site.pack[old].guns, loud: if was.quiet < 4.0 { was.quiet } else { 99.0 }, ..self.as_mate(old, was.p) };
        if was.hp <= 0 { (left.down, left.hp) = (FALLEN, 0) }
        let new = m.f as usize;
        self.pl = Player { p: m.p, v: V2::ZERO, face: from_angle(m.face), hp: m.hp, z: 0.0, vz: 0.0, ground: 0.0, alive: true, inv: 0.8, stance: 0, duck: false, manual: was.manual, low_key: was.low_key, knife_on: was.knife_on, quiet: m.loud.min(9.0), mag_t: 0.0, focus: 0.0, mark: 0, sprint: false, dash_t: 0.0, hold_t: 0.0, planks: m.planks, guns: m.guns, blind: 0.0, ..self.site.pack[new] };
        self.site.me = new as u8;
        self.mates[k] = left;
        self.seeker = crate::seek::SEEKER0;
        self.term.on = false;
        (self.site.hand, self.site.hand_t) = (0, 0.0);
        self.rebuild_grid();
        self.emit(EV_MATE, self.pl.p, 1.0, V2::ZERO, 3.0, 0.0);
        true
    }
    /// The played fighter falls. The nearest of the others who can still stand
    /// goes on; without anybody it is over.
    pub fn fall(&mut self) {
        let (p, me) = (self.pl.p, self.site.me);
        self.emit(EV_DEATH, p, 0.5, V2::ZERO, 0.0, 0.0);
        self.pl.hp = 0;
        // The other human is not somebody to take over: only a free fighter is.
        let near = (0..MAX_MATES).filter(|&k| self.mates[k].live && self.mates[k].down <= 0.0 && !self.mates[k].remote).min_by(|&a, &b| (self.mates[a].p - p).len2().total_cmp(&(self.mates[b].p - p).len2()));
        let other = self.remote.on && self.mates[..MAX_MATES].iter().any(|m| m.remote && m.live && m.down <= 0.0);
        match near {
            Some(k) => { self.swap_to(k); self.note(7, me) }
            // The other human is still up: this one watches, and the base goes on.
            None if other => { self.pl.alive = false; self.note(7, me) }
            None => { self.pl.alive = false; self.site.lost = true }
        }
    }
    /// Too late for number `f`.
    pub fn bury(&mut self, f: u8) { self.site.gone[f as usize] = true; self.note(8, f) }

    // ---- the place ---------------------------------------------------------

    pub fn fence(&mut self, flat: bool, s: f32, from: f32, to: f32, gaps: &[(f32, f32)]) {
        let mut a = from;
        for &(g0, g1) in gaps.iter().chain([&(to, to)]) {
            let n = ((g0 - a) / 3.0).ceil().max(0.0);
            for k in 0..n as i32 {
                let half = (g0 - a) / n * 0.5;
                let m = a + half * (2 * k + 1) as f32;
                let (p, hx, hy) = if flat { (v2(m, s), half, 0.05) } else { (v2(s, m), 0.05, half) };
                self.add_cover(Cover { live: true, p, hx, hy, h: 0.4, surf: Surf::Fence, hp: 1, ..C0 });
            }
            a = g1;
        }
    }
    pub fn rock(&mut self, x: f32, y: f32, hx: f32, hy: f32, surf: Surf) {
        let (h, hp, round) = match surf { Surf::Tree => (1.9, 0, true), Surf::Truck => (1.6, 0, false), Surf::Crate => (LOW, CRATE_HP, false), _ => (LOW, 0, false) };
        self.add_cover(Cover { live: true, p: v2(x, y), hx, hy, h, surf, hp, round, ..C0 });
    }

    /// Builds it all. Called in place of a base.
    pub fn compound(&mut self) {
        if self.stand.on { return self.gate_base() }
        (self.hw, self.hh) = (25.5, 150.5);
        (self.pl.p, self.pl.v) = (START, V2::ZERO);
        self.portal = Portal { live: true, p: v2(300.0, 300.0), ..PORTAL0 };
        for c in 0..CELLS {
            let p = Self::centre(c);
            let wild = (p.x * 0.21 + (p.y * 0.11).sin() * 2.0).sin() + (p.y * 0.17 + p.x * 0.09).sin();
            self.place[c] = if p.x.abs() < 2.6 && p.y > -92.0 { ROAD } else if p.y > 110.0 || p.y < 30.0 && p.y > -30.0 { WOODS } else if p.y > -60.0 && wild > 0.35 && !(p.y < 55.0 && p.y > 30.0) { GRASS } else { OUTSIDE };
        }
        self.plan = Plan { n: RM.len(), way: v2(0.0, -1.0), ..PLAN0 };
        self.plan.rooms[..RM.len()].copy_from_slice(&RM);
        for r in RM.iter().filter(|r| r.kind != OUTSIDE) { for y in r.y0 - 1..=r.y1 + 1 { for x in r.x0 - 1..=r.x1 + 1 { self.place[Self::cell(v2(x as f32, y as f32))] = r.kind } } }
        let (door, pane) = (Some(Surf::Door), Some(Surf::Window));
        // South post.
        self.wall_line(true, 95, 4, 12, &[(8, pane)], Surf::Brick);
        self.wall_line(true, 102, 4, 12, &[(8, pane)], Surf::Brick);
        self.wall_line(false, 4, 95, 102, &[(98, door)], Surf::Brick);
        self.wall_line(false, 12, 95, 102, &[(98, pane)], Surf::Brick);
        self.fence(true, 90.0, -25.5, 25.5, &[(-2.5, 2.5)]);
        // Motor pool.
        self.wall_line(true, 42, -15, -5, &[(-11, pane)], Surf::Brick);
        self.wall_line(true, 50, -15, -5, &[(-10, door)], Surf::Brick);
        self.wall_line(false, -15, 42, 50, &[(46, pane)], Surf::Brick);
        self.wall_line(false, -5, 42, 50, &[(45, door)], Surf::Brick);
        self.fence(true, 32.0, -25.5, 25.5, &[(-2.5, 2.5)]);
        self.fence(true, 52.0, 6.0, 23.5, &[]);
        self.fence(true, 35.5, 6.0, 23.5, &[]);
        self.fence(false, 6.0, 35.5, 52.0, &[(42.8, 45.2)]);
        self.fence(false, 23.5, 35.5, 52.0, &[]);
        // Gatehouse, two rooms, and the box in its cage across the road.
        self.wall_line(true, -45, 5, 20, &[(8, pane), (15, pane)], Surf::Brick);
        self.wall_line(true, -53, 5, 20, &[(16, pane)], Surf::Brick);
        self.wall_line(false, 5, -53, -45, &[(-49, door)], Surf::Brick);
        self.wall_line(false, 12, -53, -45, &[(-50, door)], Surf::Wood);
        self.wall_line(false, 20, -53, -45, &[(-49, pane)], Surf::Brick);
        self.fence(true, -51.0, -24.0, -14.0, &[]);
        self.fence(true, -43.0, -24.0, -14.0, &[]);
        self.fence(false, -24.0, -51.0, -43.0, &[]);
        self.fence(false, -14.0, -51.0, -43.0, &[]);
        // The compound wall. One piece of it is only brick.
        self.wall_line(true, -66, -26, -20, &[], Surf::Wall);
        self.wall_line(true, -66, -20, -16, &[], Surf::Brick);
        self.wall_line(true, -66, -16, 26, &[(0, Some(Surf::Steel))], Surf::Wall);
        // The big house.
        for (y, holes) in [(-93, [(-15, pane), (-10, pane), (-4, pane), (0, door), (4, pane), (10, pane), (15, pane)]), (-128, [(-15, pane), (-10, pane), (-3, pane), (0, door), (4, pane), (10, pane), (15, pane)])] { self.wall_line(true, y, -21, 21, &holes, Surf::Wall) }
        self.wall_line(false, -21, -128, -93, &[(-122, pane), (-110, door), (-99, pane)], Surf::Wall);
        self.wall_line(false, 21, -128, -93, &[(-122, pane), (-110, pane), (-99, door)], Surf::Wall);
        self.wall_line(true, -104, -21, 21, &[(-14, door), (0, door), (14, None)], Surf::Brick);
        self.wall_line(true, -116, -21, 21, &[(-14, None), (0, door), (14, door)], Surf::Brick);
        self.wall_line(false, -7, -128, -93, &[(-122, door), (-110, None), (-99, door)], Surf::Brick);
        self.wall_line(false, 7, -128, -93, &[(-122, door), (-110, door), (-99, None)], Surf::Brick);
        // Sandbags, trucks and what else stands about.
        for (x, y, hx, hy) in [(-4.2, 88.4, 1.5, 0.2), (4.4, 91.8, 1.4, 0.2), (-3.0, 57.0, 1.5, 0.2), (3.4, 30.4, 1.5, 0.2), (-4.0, 30.4, 1.5, 0.2), (-10.0, -60.4, 1.6, 0.2), (-11.8, -61.4, 0.2, 0.9), (10.0, -60.4, 1.6, 0.2), (11.8, -61.4, 0.2, 0.9), (-4.0, -58.0, 1.4, 0.2), (4.0, -74.0, 1.5, 0.2), (-5.0, -80.0, 1.5, 0.2), (12.0, -84.0, 0.2, 1.5), (-14.0, -86.0, 0.2, 1.5), (-3.8, -88.0, 1.4, 0.2), (4.8, -88.0, 1.4, 0.2)] { self.rock(x, y, hx, hy, Surf::Block) }
        for (x, y, hx, hy) in [(10.0, 47.5, 1.1, 2.4), (14.5, 47.5, 1.1, 2.4), (11.0, 39.5, 2.4, 1.1), (-18.0, 56.0, 2.4, 1.1), (-17.5, -74.0, 1.1, 2.4), (17.0, -77.0, 2.4, 1.1)] { self.rock(x, y, hx, hy, Surf::Truck) }
        for (x, y) in [(-1.0, 100.0), (14.0, 97.0), (14.0, 98.2), (-3.0, 47.0), (-3.0, 45.8), (19.0, 48.0), (20.2, 48.0), (19.6, 46.8), (3.0, -47.0), (22.0, -50.0), (22.0, -48.8), (-9.0, -76.0), (-10.2, -76.0), (8.0, -90.0)] { self.rock(x, y, 0.5, 0.5, Surf::Crate) }
        // An old barn by the first box, and a fountain in the yard.
        self.wall_line(true, 66, -24, -17, &[(-22, None)], Surf::Wood);
        self.wall_line(false, -17, 60, 66, &[(62, None)], Surf::Wood);
        self.add_cover(Cover { live: true, p: v2(0.0, -80.0), hx: 1.9, hy: 1.9, h: LOW, round: true, surf: Surf::Rock, ..C0 });
        self.map_walls();
        self.map_steps();
        let mut doors = [V2::ZERO; 48];
        let mut n = 0;
        for c in self.cover.iter().filter(|c| c.live && (c.door() || c.surf == Surf::Window)) { doors[n] = c.p; n += 1 }
        for q in [v2(14.5, -104.0), v2(-13.5, -116.0), v2(-7.0, -109.5), v2(7.0, -98.5), PLANS_AT] { doors[n] = q; n += 1 }
        for (i, r) in RM.iter().enumerate().filter(|(_, r)| r.kind != OUTSIDE) { if i == 4 || i == 7 { self.pillars(r, &doors[..n]) } else { self.furnish(r, &doors[..n]) } }
        self.wild();
        for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.locked = true } }
        for (b, p) in self.barrels.iter_mut().zip([v2(-1.0, 98.6), v2(20.5, 50.0), v2(9.0, 44.0), v2(-3.6, 41.0), v2(3.6, -55.0), v2(-12.5, -63.5), v2(-8.0, -90.5), v2(9.6, -78.0)]) { *b = Barrel { live: true, p, v: V2::ZERO, fuse: -1.0 } }
    }
    /// The hall and the corridor keep a clear way down the middle.
    fn pillars(&mut self, r: &Room, keep: &[V2]) {
        for (x, y) in [(-4.0, 2.4), (4.0, 2.4), (-4.0, 7.0), (4.0, 7.0)] { self.put(r, keep, v2(x, r.y0 as f32 + y), 0.45, 0.45, Surf::Tall); }
        self.put(r, keep, v2(-2.4, r.mid().y), 0.2, 1.1, Surf::Block);
        self.put(r, keep, v2(2.4, r.mid().y), 0.2, 1.1, Surf::Block);
    }
    /// Trees in the woods, some along the way, and rocks to get behind.
    fn wild(&mut self) {
        let mut left = [230, 60];
        for t in 0..5000 {
            let p = v2(self.rng.range(-24.6, 24.6), self.rng.range(-64.0, 149.0));
            let c = self.place[Self::cell(p)];
            let stone = t % 5 == 0;
            let gap = if c == WOODS { 2.1 } else { 5.5 };
            let r = if stone { self.rng.range(0.5, 0.95) } else { self.rng.range(0.3, 0.5) };
            if !matches!(c, WOODS | GRASS | OUTSIDE) || left[stone as usize] == 0 || p.x.abs() < 3.6 || (p - START).len() < 5.0 || BOX_AT.iter().any(|b| (*b - p).len() < 2.5) { continue }
            // Nothing in the fenced yards, nor so close to anything that somebody gets stuck.
            if p.x > 5.0 && p.y > 35.0 && p.y < 52.5 || p.x < -13.0 && p.y < -42.0 && p.y > -52.0 { continue }
            if self.cover.iter().any(|q| q.live && (q.p.x - p.x).abs() < q.hx + r + gap * if q.round { 1.0 } else { 0.55 } && (q.p.y - p.y).abs() < q.hy + r + gap * if q.round { 1.0 } else { 0.55 }) { continue }
            left[stone as usize] -= 1;
            if stone { self.add_cover(Cover { live: true, p, hx: r, hy: r, h: LOW, round: true, surf: Surf::Rock, ..C0 }); } else { self.rock(p.x, p.y, r, r, Surf::Tree) }
        }
    }
    /// Lamps on poles where people are; between them there is only the moon.
    pub fn light_site(&mut self) {
        if self.stand.on { return self.light_gate() }
        let posts = [(3.2, 93.5), (-3.4, 87.0), (13.8, 104.0), (3.4, 53.5), (-3.6, 38.0), (7.2, 50.8), (22.4, 36.6), (3.4, -44.0), (-12.8, -52.2), (-12.8, -58.6), (12.8, -58.6), (-4.0, -68.0), (5.0, -68.0), (-7.0, -84.0), (8.0, -84.0), (-23.0, -90.0), (23.0, -90.0), (0.6, -138.0)];
        for (x, y) in posts {
            let p = v2(x, y);
            let Some(k) = self.lamps.iter().position(|l| !l.live) else { return };
            self.lamps[k] = LAMP0;
            (self.lamps[k].live, self.lamps[k].p) = (true, p);
            self.trace_lamp(k);
        }
    }
    /// Telephones, the gate's computer, mines, and things left lying about.
    pub fn equip_site(&mut self) {
        if self.stand.on { return self.equip_gate() }
        let on = [true; CELLS];
        self.term = crate::hack::TERM0;
        if let Some((_, at, p, d)) = self.wall_spot(&RM[CONTROL], &on) { self.term = crate::hack::Term { live: true, gate: true, p, d, at, ..crate::hack::TERM0 } }
        for (p, k) in [(v2(8.0, 98.0), PK_AMMO), (v2(-10.0, 46.0), PK_AMMO), (v2(-8.0, 44.0), PK_KIT), (v2(20.0, 49.8), PK_VEST), (v2(9.0, -49.0), PK_AMMO), (v2(17.0, -50.0), PK_KIT), (v2(-14.0, -110.0), PK_AMMO), (v2(14.0, -122.0), PK_VEST)] { let p = self.open_near(p); self.lay(p, k) }
        let p = self.open_near(PLANS_AT);
        self.lay(p, PK_PLANS);
    }
    pub fn wire_site(&mut self) {
        if self.stand.on { return self.beats_gate() }
        let on = [true; CELLS];
        for (k, r) in [0, 1, 2, 7].into_iter().enumerate() {
            for _ in 0..8 {
                let Some((_, at, p, d)) = self.wall_spot(&RM[r], &on) else { break };
                self.watch.phones[k] = crate::watch::Phone { live: true, p, d, at };
                if (at - self.term.at).len() > 1.5 { break }
            }
        }
        self.watch.beats = [
            [v2(0.0, 82.0), v2(-12.0, 70.0), v2(0.0, 58.0), v2(13.0, 70.0)], [v2(0.0, 26.0), v2(-13.0, 6.0), v2(0.0, -18.0), v2(17.0, 4.0)],
            [v2(-18.0, -70.0), v2(19.0, -70.0), v2(20.0, -90.0), v2(-19.0, -90.0)], [v2(-4.0, 34.0), v2(-20.0, 38.0), v2(-20.0, 52.0), v2(1.0, 54.0)],
            // The west side, where somebody might try to slip past.
            [v2(-22.0, 93.0), v2(-8.0, 94.0), v2(-9.0, 82.0), v2(-21.0, 80.0)], [v2(-22.0, 28.0), v2(-21.0, 44.0), v2(-19.0, 59.0), v2(-21.0, 36.0)],
            [v2(-22.0, 20.0), v2(-12.0, 4.0), v2(-21.0, -12.0), v2(-13.0, -26.0)], [v2(-22.0, -36.0), v2(-6.0, -38.0), v2(-9.0, -56.0), v2(-22.0, -58.0)],
        ];
        for b in 0..BEATS { for s in 0..STOPS { let q = self.watch.beats[b][s]; self.watch.beats[b][s] = self.open_near(q) } }
        self.watch.beat_n = BEATS;
        for p in [v2(-1.2, 14.0), v2(1.4, -6.0), v2(-7.0, 20.0), v2(8.0, -14.0), v2(-15.0, 0.0), v2(16.0, 12.0)] { let p = self.open_near(p); self.lay_mine(p) }
    }

    /// One of them, at a place. `beat`: a round, `LOOKOUT`, or 255 for a post.
    pub fn man(&mut self, kind: u8, x: f32, y: f32, beat: u8, radio: bool) -> usize {
        let p = self.open_near(v2(x, y));
        if !self.spawn(kind, false, Some(p)) { return usize::MAX }
        let id = self.next_id.wrapping_sub(1);
        let Some(i) = self.by_id(id) else { return usize::MAX };
        let e = &mut self.en[i];
        (e.spawn, e.radio, e.beat) = (0.0, radio, beat);
        if beat >= LOOKOUT { e.post = Some(p) }
        if beat == LOOKOUT { e.far = 1.8 }
        if radio { e.nerve *= 1.5 }
        i
    }
    pub fn staff_site(&mut self) {
        if self.stand.on { return self.staff_gate() }
        // South post: two at the gap, one at the road, one inside.
        for (k, x, y, b) in [(DRIFTER, -3.0, 91.0, 255), (DRIFTER, 3.0, 88.0, 255), (SPLITTER, 8.0, 99.0, 255), (DRIFTER, 0.0, 82.0, 0), (DRIFTER, 1.0, 81.0, 0)] { self.man(k, x, y, b, false); }
        // Motor pool, with an officer who has a radio, and a lookout.
        for (k, x, y, b) in [(DRIFTER, -10.0, 46.0, 255), (SPLITTER, -8.0, 48.0, 255), (DRIFTER, -2.0, 55.0, 3), (DRIFTER, -1.0, 54.0, 3), (DRIFTER, 13.0, 43.0, 255), (DRIFTER, 2.0, 34.0, 255)] { self.man(k, x, y, b, false); }
        self.man(SPITTER, -3.0, 49.0, 255, true);
        self.man(DRIFTER, -4.0, 31.4, LOOKOUT, false);
        // The woods.
        for (k, x, y) in [(DRIFTER, 0.0, 24.0), (SPLITTER, 1.0, 23.0), (DRIFTER, 12.0, 4.0)] { self.man(k, x, y, 1, false); }
        // One each for the west side, and one who minds the first box.
        for (x, y, b) in [(-20.0, 86.0, 4), (-21.0, 40.0, 5), (-18.0, 2.0, 6), (-21.0, -40.0, 7), (-17.0, 73.0, 255), (-9.0, -40.0, 7)] { self.man(DRIFTER, x, y, b, false); }
        // Gatehouse: the second officer, two in their nests, the rest about.
        for (k, x, y, b) in [(DRIFTER, 8.0, -48.0, 255), (MORTAR, 16.0, -49.0, 255), (DRIFTER, 2.0, -40.0, 255), (DRIFTER, -10.0, -47.0, 255), (WARDEN, 0.0, -62.0, 255), (DRIFTER, -10.0, -61.4, LOOKOUT), (DRIFTER, 10.0, -61.4, LOOKOUT)] { self.man(k, x, y, b, false); }
        self.man(SPITTER, 3.0, -50.0, 255, true);
        // The yard and the house.
        for (k, x, y, b) in [(DRIFTER, -18.0, -70.0, 2), (SPLITTER, -17.0, -71.0, 2), (DRIFTER, 19.0, -89.0, 2), (GUARD, -2.0, -90.0, 255), (GUARD, 3.0, -90.0, 255)] { self.man(k, x, y, b, false); }
        for (k, x, y) in [(GUARD, 0.0, -100.0), (DRIFTER, -14.0, -99.0), (SPLITTER, -11.0, -97.0), (DRIFTER, 14.0, -98.0), (WARDEN, 0.0, -110.0), (SPITTER, 14.0, -110.0), (DRIFTER, -14.0, -110.0), (GUARD, -2.0, -120.0), (GUARD, 3.0, -121.0), (CHARGER, -14.0, -122.0), (MEDIC, 14.0, -121.0)] { self.man(k, x, y, 255, false); }
        self.plan.beds[0] = self.open_near(v2(14.0, -122.0));
        self.plan.bed_n = 1;
        for e in self.en.iter_mut().filter(|e| e.live && e.beat == 255) { e.post = Some(e.p) }
    }

    // ---- word goes up the hill ---------------------------------------------

    /// Which guard house looks after this place; 3 is the house itself.
    pub fn station(&self, p: V2) -> usize { if self.stand.on { return if p.y > 58.0 { 0 } else if p.y > 33.0 { 1 } else { 3 } } if p.y > 62.0 { 0 } else if p.y > 5.0 { 1 } else if p.y > -66.5 { 2 } else { 3 } }
    /// A line works while no box above its guard house is cut.
    pub fn line(&self, k: usize) -> bool { !self.site.cut[k.min(BOXES)..].iter().any(|c| *c) }
    fn phone_up(&self, k: usize) -> bool { self.line(k) && self.watch.phones[k].live }

    /// Somebody knows. One of them goes to tell the house: by telephone where
    /// there is one, on foot where it is dead.
    pub fn site_calls(&mut self) {
        if self.stand.on && (self.stand.act != crate::stand::ATTACK || self.stand.peace) { return }
        self.site.wait -= TICK;
        self.tag_seen();
        if self.site.knows { return }
        let busy = self.by_id(self.watch.caller).is_some_and(|i| matches!(self.en[i].state, T_CALL | T_UP));
        if busy { return }
        if self.site.runner != 0 {
            if self.by_id(self.site.runner).is_none() { self.note(5, 0) }
            self.site.runner = 0;
            self.site.wait = 14.0;
        }
        self.watch.caller = 0;
        if self.site.wait > 0.0 { return }
        let mut best = (if self.stand.on { 90.0f32 } else { 30.0 }, usize::MAX);
        for i in 0..MAX_ENEMIES {
            let e = &self.en[i];
            if !e.live || !e.foe || e.spawn > 0.0 || e.info > 4.0 || e.wound || e.state == T_GIVE || !matches!(e.kind, DRIFTER | SPLITTER | SPITTER | MORTAR) || matches!(e.beat, LOOKOUT | crate::woods::BUNKER) || e.fear > e.nerve * 0.8 || matches!(e.state, T_AIM | T_FIRE | T_SNEAK | T_STAB) { continue }
            let k = self.station(e.p);
            let l = if k == 3 { 0.0 } else { (self.watch.phones[k].at - e.p).len() };
            if l < best.0 { best = (l, i) }
        }
        let Some(e) = self.en.get(best.1).copied() else { return };
        if self.rng.f() > 0.5 { self.site.wait = 1.2; return }
        let k = self.station(e.p);
        self.watch.caller = e.id;
        self.watch.call = 0.0;
        self.site.seen = e.last;
        if k < 3 && self.watch.phones[k].live {
            let o = &mut self.en[best.1];
            (o.state, o.n, o.t, o.way_t, o.role, o.task) = (T_CALL, k as u8, if best.0 > 14.0 { 45.0 } else { 20.0 }, 0.0, 0, 0);
            if self.stand.on && best.0 > 14.0 { self.note(17, 0) }
            self.say(e.p, crate::watch::SAY_CALL);
        } else { self.send_up(best.1) }
        self.emit(EV_SHOUT, e.p, 1.2, V2::ZERO, 0.0, 0.0);
    }
    fn send_up(&mut self, i: usize) {
        let e = self.en[i];
        let o = &mut self.en[i];
        (o.state, o.way_t, o.role, o.task) = (T_UP, 0.0, 0, 0);
        self.watch.caller = e.id;
        if self.station(e.p) < 3 { self.site.runner = e.id; self.note(4, 0) }
        self.say(e.p, SAY_RUN);
    }
    pub fn think_site_call(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let k = (e.n as usize).min(3);
        let q = self.watch.phones[k];
        if self.watch.caller != e.id || self.site.knows || e.t <= 0.0 || e.fear > e.nerve && self.watch.call <= 0.0 {
            if self.watch.caller == e.id { self.watch.caller = 0; self.site.wait = 5.0 }
            self.en[i].state = T_PICK;
            return V2::ZERO;
        }
        if !q.live { self.send_up(i); return V2::ZERO }
        let d = q.at - e.p;
        if d.len() > 0.45 {
            let g = if d.len() < 1.0 { d.norm() } else { self.walk(i, q.at) };
            if g != V2::ZERO { self.en[i].face = e.face + wrap_angle(g.angle() - e.face).clamp(-9.0 * dt, 9.0 * dt) }
            return g * (STATS[e.kind as usize].speed * 1.3);
        }
        self.en[i].face = e.face + wrap_angle((-q.d).angle() - e.face).clamp(-9.0 * dt, 9.0 * dt);
        if self.watch.call <= 0.0 { self.emit(EV_RADIO, q.p, 1.2, V2::ZERO, 0.0, 0.0) }
        self.watch.call += dt;
        if self.watch.call > 1.3 && !self.line(k) { self.say(e.p, SAY_DEAD); self.send_up(i) }
        else if self.watch.call >= CALL_TIME { self.watch.caller = 0; self.en[i].state = T_PICK; self.word(self.site.seen) }
        V2::ZERO
    }
    /// Where a runner is headed: the next guard house that still has a line, or
    /// all the way.
    pub fn errand(&self, p: V2) -> V2 {
        match (self.station(p) + 1..3).find(|&k| self.phone_up(k)) { Some(k) => self.watch.phones[k].at, None => self.home() }
    }
    /// Where the word has to get to.
    fn home(&self) -> V2 { if self.stand.on { crate::woods::WAY_IN } else { HALL_AT } }
    pub fn think_runner(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        if self.site.knows || self.watch.caller != e.id { self.en[i].state = T_PICK; return V2::ZERO }
        let to = self.errand(e.p);
        if (to - e.p).len() < 1.4 {
            // Everybody here is told on the way in.
            for o in self.en.iter_mut().filter(|o| o.live && human(o.kind) && o.info > FIGHT && (o.p - e.p).len() < 14.0) { (o.ear_t, o.ear_p, o.ear_by) = (0.6, self.site.seen, HEARD_VOICE) }
            if to == self.home() { self.watch.caller = 0; self.en[i].state = T_PICK; self.word(self.site.seen); return V2::ZERO }
            let there = self.station(to) as u8;
            let o = &mut self.en[i];
            (o.state, o.n, o.t, o.way_t) = (T_CALL, there, 20.0, 0.0);
            self.watch.call = 0.0;
            self.site.runner = 0;
            return V2::ZERO;
        }
        let g = self.walk(i, to);
        if g != V2::ZERO { self.en[i].face = e.face + wrap_angle(g.angle() - e.face).clamp(-9.0 * dt, 9.0 * dt) }
        g * (STATS[e.kind as usize].speed * 1.35)
    }

    /// The house has been told, and there is no taking it back: barricades, more
    /// and better men, mounted guns, the gate shut, and a party down the hill.
    pub fn word(&mut self, at: V2) {
        if self.site.knows || !self.site.on { return }
        if self.stand.on { return self.word_gate(at) }
        (self.site.knows, self.site.knows_t, self.site.runner) = (true, 0.0, 0);
        self.note(3, 0);
        self.emit(EV_DOOR, at, 1.0, V2::ZERO, WT_ALERT, 0.0);
        if self.term.open >= 0.0 { self.term.open = -1.0; self.term.shut = 15.0 }
        for c in self.cover.iter_mut() { if c.live && c.surf == Surf::Steel { c.locked = true } }
        for (x, y, hx, hy) in [(0.5, -89.6, 1.3, 0.22), (-3.0, -70.5, 1.4, 0.22), (4.4, -70.5, 1.4, 0.22), (-13.0, -91.0, 1.4, 0.22), (13.0, -91.0, 1.4, 0.22), (-2.0, -95.6, 1.2, 0.22), (2.4, -107.0, 1.2, 0.22)] {
            let p = v2(x, y);
            let on = |q: V2| (q.x - p.x).abs() < hx + 0.5 && (q.y - p.y).abs() < hy + 0.5;
            if on(self.pl.p) || self.mates.iter().any(|m| m.live && on(m.p)) || self.en.iter().any(|e| e.live && on(e.p)) { continue }
            self.rock(x, y, hx, hy, Surf::Block);
        }
        self.rebuild_grid();
        for (k, x, y) in [(TURRET, -6.0, -87.0), (TURRET, 7.0, -87.0), (TURRET, 0.0, -107.0), (GUARD, -5.0, -70.0), (GUARD, 6.0, -70.0), (GUARD, 12.0, -90.0), (GUARD, -12.0, -90.0), (WARDEN, 1.0, -97.0), (GUARD, 4.0, -108.0), (SPITTER, -4.0, -99.0), (SPITTER, 14.0, -100.0)] { self.arrive(k, x, y, 255); }
        for (k, x, y) in [(DRIFTER, -1.0, -73.0), (DRIFTER, 1.0, -73.0), (SPLITTER, 0.0, -75.0), (CHARGER, 2.0, -76.0), (DRIFTER, -2.0, -76.0), (SPITTER, -3.0, -74.0)] { self.arrive(k, x, y, PARTY); }
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || e.kind == TURRET || !human(e.kind) || e.info < FIGHT { continue }
            // At the house they wait for what is coming; the party goes to meet it.
            if e.beat == PARTY { let o = &mut self.en[i]; (o.info, o.last, o.state, o.goal, o.n, o.t) = (FIGHT + 0.1, at, T_SEEK, o.p, 0, 0.0) }
            else if e.p.y < -66.0 { self.en[i].face = 1.5708; self.en[i].nerve = e.nerve * 1.3 }
        }
        let tough = self.site.dig.tough;
        for e in self.en.iter_mut().filter(|e| e.live && human(e.kind) && e.p.y < -40.0) { e.hp *= tough; e.max_hp *= tough }
        (self.site.left, self.site.next) = (self.site.dig.squads, self.site.dig.every);
        // Found out only once inside the walls: half of them have no time to get ready.
        if self.pl.p.y < GATE.y { self.site.left = self.site.left.div_ceil(2) }
    }
    /// Nobody appears before the player's eyes.
    pub fn arrive(&mut self, kind: u8, x: f32, y: f32, beat: u8) -> usize {
        let p = v2(x, y);
        let seen = |w: &World, q: V2| (q - p).len() < 30.0 && w.los(q, p, CHEST, 0.0);
        if seen(self, self.pl.p) || self.mates[..MAX_MATES].iter().any(|m| m.live && seen(self, m.p)) { return usize::MAX }
        let i = self.man(kind, x, y, beat, false);
        if i < MAX_ENEMIES {
            let best = human(kind) && self.rng.f() < self.site.dig.best;
            let e = &mut self.en[i];
            if beat == 255 { e.post = Some(e.p) }
            if kind == DRIFTER { e.arm = 1 }
            if best { (e.elite, e.hp, e.max_hp, e.nerve) = (true, e.hp * 2.1, e.max_hp * 2.1, e.nerve * 1.6) }
        }
        i
    }
    /// The next squad of a warned house, from somewhere the team is not looking.
    /// They have been told where somebody was seen last.
    fn sally(&mut self) {
        let me = self.pl.p;
        if self.en.iter().filter(|e| e.live && e.beat == PARTY).count() >= CROWD { self.site.next = 2.0; return }
        let first = self.rng.below(DOORS.len());
        let door = (0..DOORS.len()).map(|k| DOORS[(k + first) % DOORS.len()]).filter(|d| (18.0..46.0).contains(&(*d - me).len())).next()
            .unwrap_or_else(|| DOORS.into_iter().filter(|d| (*d - me).len() > 18.0).min_by(|a, b| (*a - me).len2().total_cmp(&(*b - me).len2())).unwrap_or(DOORS[0]));
        let (turn, tough) = (self.site.left as usize, self.site.dig.tough);
        let mut came = false;
        for k in 0..self.site.dig.men as usize {
            let i = self.arrive(SQUAD[(turn * 2 + k) % SQUAD.len()], door.x + (k % 3) as f32 * 1.6 - 1.6, door.y - (k / 3) as f32 * 1.6, PARTY);
            if i >= MAX_ENEMIES { continue }
            came = true;
            let e = &mut self.en[i];
            (e.hp, e.max_hp) = (e.hp * tough, e.max_hp * tough);
            (e.info, e.last, e.state, e.goal, e.n, e.t) = (FIGHT + 0.1, me, T_SEEK, e.p, 0, 0.0);
        }
        if came { self.site.left -= 1; self.site.next = self.site.dig.every } else { self.site.next = 2.0 }
    }

    // ---- every step --------------------------------------------------------

    /// How plainly somebody at `p` stands out, 0 to 1, before what they are.
    fn plain(&self, p: V2, low: bool) -> f32 {
        let c = Self::cell(p);
        let l = self.lum[c] as f32 / 255.0;
        // Down in the tall grass there is next to nothing to see.
        let base = if self.stand.on && p.y > 33.0 { 0.24 } else { 0.35 };
        (base + l * 1.3).min(1.0) * if low && self.place[c] == GRASS { 0.45 } else if self.leafy(p) { 0.65 } else { 1.0 }
    }
    pub fn site_exposed(&self) -> f32 {
        let l = self.lum[Self::cell(self.pl.p)] as f32 / 255.0;
        let own = if self.pl.quiet < 0.4 { 1.0 } else if self.torch && l < 0.5 { 0.8 } else { 0.0 };
        // Whoever runs catches the eye.
        (self.plain(self.pl.p, self.pl.stance != 0) * self.stealth() * self.me().show * if self.pl.sprint { 1.5 } else { 1.0 }).min(1.0).max(own)
    }
    /// Everybody of the team is an intruder here. Whoever can be made out best
    /// is the one they go for. True when somebody is in sight.
    pub fn look_out(&mut self, i: usize) -> Option<(V2, f32, bool)> {
        let e = self.en[i];
        let knows = e.info < FIGHT;
        let most = 13.0 * e.far * k(EYES);
        let mut best: Option<(V2, f32, bool)> = None;
        let mut take = |w: &World, p: V2, show: f32, eye: f32, mate: bool| {
            let d = p - e.p;
            let l = d.len();
            if l > most * if knows { 1.0 } else { show } || best.is_some_and(|b| b.1 < l) { return }
            if l > 2.0 && wrap_angle(d.angle() - e.face).abs() > if knows { 2.0 } else { 1.05 } { return }
            if w.sight(e.p, p, eye, 0.05) { best = Some((p, l, mate)) }
        };
        if self.pl.alive && (self.pl.p - e.p).len() < most { take(self, self.pl.p, self.site_exposed(), self.eye(), false) }
        for k in 0..MAX_MATES {
            let m = self.mates[k];
            if !m.live || m.down > 0.0 || (m.p - e.p).len() > most { continue }
            // Whoever waits keeps low, and those who follow do as the player does.
            let low = m.v.len() < 0.6 || m.hush || self.pl.stance != 0;
            let show = if m.loud < 0.5 { 1.0 } else { self.plain(m.p, low) * if low { 0.7 } else { 1.0 } * self.mate_build(&m).show };
            take(self, m.p, show, CHEST, true);
        }
        best
    }
    /// Nobody of the team anywhere near, nothing on their mind: they need not think.
    pub fn asleep(&self, i: usize) -> bool {
        let e = &self.en[i];
        if !self.site.on || matches!(e.state, T_UP | T_CALL) || e.beat == PARTY || e.info < FORGET { return false }
        (self.pl.p - e.p).len() > ASLEEP && !self.mates[..MAX_MATES].iter().any(|m| m.live && (m.p - e.p).len() < ASLEEP)
    }
    /// Somebody falls where others can see it.
    pub fn body_seen(&mut self, i: usize) {
        if !self.site.on || !human(self.en[i].kind) { return }
        self.site.kills += 1;
        let p = self.en[i].p;
        for j in 0..MAX_ENEMIES {
            let o = self.en[j];
            let d = p - o.p;
            if j == i || !o.live || !human(o.kind) || o.info < FIGHT || d.len() > 10.0 * o.far.min(1.5) || wrap_angle(d.angle() - o.face).abs() > 1.2 || !self.los(o.p, p, CHEST, 0.0) { continue }
            let o = &mut self.en[j];
            (o.ear_t, o.ear_p, o.ear_by) = (0.5, p, HEARD_VOICE);
            let q = o.p;
            self.say(q, SAY_BODY);
        }
    }

    /// What V does here, if anything: 1 to 3 a box, 9 a fence.
    pub fn handy(&self) -> u8 {
        if !self.site.on || !self.pl.alive { return 0 }
        let p = self.pl.p;
        if self.stand.on { let g = self.handy_gate(); if g != 0 { return g } }
        if let Some(k) = (0..self.boxes().len()).find(|&k| !self.site.cut[k] && (self.boxes()[k] - p).len() < 1.5) { return k as u8 + 1 }
        if matches!(self.craft(), CUTTER | FIXER) && self.fence_at(p, p + self.pl.face * 0.9).is_some() { return 9 }
        if self.own_gun().is_some() { return crate::stand::H_AIM }
        0
    }
    fn fence_at(&self, a: V2, b: V2) -> Option<usize> { self.each(a.y.min(b.y) - 0.5, a.y.max(b.y) + 0.5, |_, c| c.live && c.surf == Surf::Fence && seg_box(a, b, c, 0.1)) }
    pub fn hand_time(&self, what: u8) -> f32 { match (what, self.craft()) { (9, _) => FENCE_CUT, (crate::stand::H_CHARGE, _) => crate::stand::CHARGE_TIME, (crate::stand::H_MEND, _) => 0.8, (10.., _) => 0.35, (_, CUTTER) => SNIP, _ => FUMBLE } }
    /// V held at a box or a fence. True while it is about that.
    pub fn work(&mut self, on: bool, dt: f32) -> bool {
        let what = if on { self.handy() } else { 0 };
        if what == 0 || what != self.site.hand && self.site.hand != 0 { (self.site.hand, self.site.hand_t) = (0, 0.0); return what != 0 }
        self.site.hand = what;
        let was = self.site.hand_t;
        self.site.hand_t += dt;
        let p = self.pl.p;
        if (was / 0.4).floor() != (self.site.hand_t / 0.4).floor() { self.emit(EV_WELD, p + self.pl.face * 0.5, 0.6, V2::ZERO, 0.0, 0.0) }
        if self.site.hand_t < self.hand_time(what) { return true }
        (self.site.hand, self.site.hand_t) = (0, 0.0);
        if what >= crate::stand::H_CLUE { self.handled(what) } else if what == 9 { if let Some(c) = self.fence_at(p, p + self.pl.face * 0.9) { self.open_fence(c) } } else {
            // Whoever does not know how makes sparks.
            if self.craft() != CUTTER { self.noise(p, 9.0) }
            self.snip(what as usize - 1);
        }
        true
    }
    fn open_fence(&mut self, c: usize) {
        self.cover[c].live = false;
        self.grid_t = 0.0;
        let p = self.cover[c].p;
        self.emit(EV_DOOR, p, 0.6, V2::ZERO, crate::watch::WT_CUT, 0.0);
    }
    pub fn snip(&mut self, k: usize) {
        self.site.cut[k] = true;
        self.note(1, 0);
        self.emit(EV_DOOR, self.boxes()[k], 0.9, V2::ZERO, crate::watch::WT_CUT, 0.0);
        // Whoever was speaking just then hears nothing any more.
        self.watch.call = self.watch.call.min(1.2);
    }
    /// The gate gives way. Unless its own wire is cut, the house hears of it.
    pub fn gate_opens(&mut self) {
        for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.locked = false } }
        self.term.open = 0.0;
        self.note(2, 0);
        if !self.site.cut[2] && !self.site.knows { self.word(GATE); self.term.open = 0.0; self.note(11, 0); for c in self.cover.iter_mut() { if c.surf == Surf::Steel { c.locked = false } } }
    }
    /// What somebody of the squad does by themselves where they were sent: a
    /// box, the gate's computer, a fence in their way. True while at it.
    pub fn trade(&mut self, m: &mut Mate, stuck: bool, dt: f32) -> bool {
        let craft = self.site.team[m.f as usize].craft;
        if !self.site.on { return false }
        let mut at = |w: &mut World, p: V2, t: f32| { m.face = (p - m.p).angle(); if (m.care_t / 0.45).floor() != ((m.care_t + dt) / 0.45).floor() { w.emit(EV_WELD, m.p.lerp(p, 0.5), 0.6, V2::ZERO, 0.0, 0.0) } m.care_t += dt; if m.care_t >= t { m.care_t = 0.0; true } else { false } };
        if stuck {
            let f = if matches!(craft, CUTTER | FIXER) { self.fence_at(m.p, m.p + (m.way - m.p).norm()) } else { None };
            if let Some(c) = f { let p = self.cover[c].p; if at(self, p, FENCE_CUT) { self.open_fence(c) } return true }
            return false;
        }
        if let Some(k) = (0..self.boxes().len()).find(|&k| !self.site.cut[k] && (self.boxes()[k] - m.p).len() < 2.3) {
            if at(self, self.boxes()[k], if craft == CUTTER { SNIP * 2.0 } else { FUMBLE * 2.0 }) { self.snip(k); let p = m.p; self.say(p, SAY_SNIP) }
            return true;
        }
        if craft == HACKER && self.term.live && self.term.open < 0.0 && self.term.shut <= 0.0 && (self.term.at - m.p).len() < 2.3 {
            let p = m.p;
            if !self.site.cut[2] && !self.site.knows { if m.care_t <= 0.0 { m.care_t = 0.01; self.say(p, SAY_WIRE); self.note(9, 0) } return false }
            let q = self.term.p;
            if at(self, q, HACK) { self.gate_opens(); self.say(p, SAY_OPEN) }
            return true;
        }
        m.care_t = 0.0;
        false
    }

    pub fn direct_site(&mut self, dt: f32) {
        if self.stand.on { return self.direct_stand(dt) }
        self.site.note.1 -= dt;
        self.site.shut = (self.site.shut - dt).max(0.0);
        if self.site.knows { self.site.knows_t += dt }
        if self.site.left > 0 && !self.site.won {
            // They come as far as the gatehouse and its woods, not down to the road.
            if self.pl.p.y < 5.0 { self.site.next -= dt }
            if self.site.next <= 0.0 { self.sally() }
        }
        // The party keeps coming until it is near where they were seen.
        for e in self.en.iter_mut().filter(|e| e.live && e.beat == PARTY && e.info > FIGHT) { if (e.last - e.p).len() > 6.0 { e.info = FIGHT + 0.1 } }
        // Whoever stands at the exit with the objective in hand ends it. When the
        // played fighter has fallen for good, the other human who still stands does.
        let at = if self.pl.alive { Some(self.pl.p) } else if self.remote.on {
            self.mates[..MAX_MATES].iter().find(|m| m.remote && m.live && m.down <= 0.0).map(|m| m.p)
        } else { None };
        if let Some(a) = at {
            if self.site.got && (a - EXIT).len() < 3.0 && !self.site.won {
                self.site.won = true;
                self.cleared = true;
                self.emit(EV_CLEAR, a, 0.0, V2::ZERO, 1.0, 0.0);
            }
        }
        if self.cleared { self.clear_t += dt }
    }
    /// The steps of keeping the maps up to date, one at a time: here they are
    /// too much for a single step.
    pub fn map_site(&mut self) {
        match self.site.stage { 0 => { self.map_walls(); self.sort_bands() } 1 => self.map_steps(), 2 => self.map_sight(), _ => self.explore() }
        self.site.stage = (self.site.stage + 1) % 4;
        self.grid_t = if self.site.stage == 0 { 0.16 } else { 0.0 };
    }
}
