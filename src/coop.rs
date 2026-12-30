// Two humans in one private game: the test ground, the compound, the gate and
// the runs. The host runs the one real world: its own fighter is the player, the
// guest is one of the five (`Mate::remote`) that the host moves and shoots from
// what the guest asks for. The guest builds the same place from the host's seed
// and shows what the host says (`SNAP`, `STAT`, `DOOR`), seen from their own
// fighter. Nothing but small checked packets cross: no memory, no saves. The
// session keeps its own checkpoint and ledger and never touches the solo record.
// A solo game (role 0) never reaches any of this.
use crate::input::*;
use crate::kit::*;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;
use crate::team::{FIRST_TEAM, TEAM};
use crate::tune::Tune;
use crate::touch;
use crate::{Game, Screen, B_JUMP, B_KNIFE, B_ORDER, B_PICK, B_RAID, B_SEEK, B_THROW, B_WEAPON};

/// Where the guest's fighter is kept among the followers.
pub const SLOT: usize = MAX_MATES - 1;
/// What the other human looks like on the screen of each.
const OTHER: u8 = GUARD;
const T_HELO: u32 = u32::from_le_bytes(*b"HELO");
const T_ASGN: u32 = u32::from_le_bytes(*b"ASGN");
const T_FULL: u32 = u32::from_le_bytes(*b"FULL");
const T_CMD1: u32 = u32::from_le_bytes(*b"CMD1");
const T_SNAP: u32 = u32::from_le_bytes(*b"SNAP");
const T_STAT: u32 = u32::from_le_bytes(*b"STAT");
const T_DOOR: u32 = u32::from_le_bytes(*b"DOOR");
const T_DNGR: u32 = u32::from_le_bytes(*b"DNGR");
const T_IMPACT: u32 = u32::from_le_bytes(*b"IMPT");
const T_HAZD: u32 = u32::from_le_bytes(*b"HAZD");
/// The guest asks for a throw (to the host), the host tells what the guest
/// carries (to the guest), and forwards the bangs, throws and breakage (to the guest).
const T_THRW: u32 = u32::from_le_bytes(*b"THRW");
const T_KITS: u32 = u32::from_le_bytes(*b"KITS");
const T_FXEV: u32 = u32::from_le_bytes(*b"FXEV");
/// `THRW`: tag, serial of asks, what (0 grenade, 1 flash, 2 smoke, 3 mine) and 3 spare, where x y in centimetres.
const THR_LEN: usize = 16;
/// `KITS`: tag, build serial, four counts, cooldown in tenths, flags, 2 spare.
const KITS_LEN: usize = 16;
/// `FXEV`: 12 bytes of head, then at most 16 rows of 14: kind, mark, height, spare, where, a normal or target, a size.
const FX_ROW: usize = 14;
const FX_MAX: usize = 16;
/// A bomb in `DNGR`: where, kind, flags (big, enemy), the spot it lands on, how long the flight takes, how far
/// along it is (both in fiftieths of a second) and how wide it is (fiftieths of a metre).
const BOMB_ROW: usize = 13;
const _: () = assert!(12 + MAX_SENT_BUGS * 5 + MAX_BOMBS * BOMB_ROW + MAX_BARRELS * 5 < SNAP_MAX);
const _: () = assert!(12 + FX_MAX * FX_ROW < SNAP_MAX);
/// What a guest carries at the start, and the most they can carry: grenades, flashes, smoke, mines.
pub const KIT0: [i32; 4] = [2, 2, 1, 2];
pub const KIT_CAP: [i32; 4] = [4, 4, 3, 4];
const KIT_NAMES: [&str; 4] = ["Grenade", "Flash", "Smoke", "Mine"];
/// Most of each hazard sent in one `HAZD`, nearest to either human first.
const HZ_ORBS: usize = 32;
const HZ_DISCS: usize = 12;
const HZ_ROCKETS: usize = crate::rocket::MAX_ROCKETS;
const HZ_MINES: usize = crate::recon::MAX_MINES;
const HZ_GUNS: usize = SLOTS - MAX_MATES;
/// Head: tag, serial, tick, five counts, fires, clouds, 1 spare, then the portal and the
/// objective (state, flags, built, hp, max in tenths, turning, gear): 10 bytes.
const HAZ_HEAD: usize = 30;
const HZ_FIRES: usize = crate::light::MAX_FIRES;
/// Bytes of a fire: where, and tenths of five seconds it has left.
const HZ_FIRE_ROW: usize = 5;
const HZ_CLOUD_ROW: usize = 12;
const _: () = assert!(HAZ_HEAD + HZ_ORBS*9 + HZ_DISCS*10 + HZ_ROCKETS*10 + HZ_MINES*9 + HZ_GUNS*7 + HZ_FIRES*HZ_FIRE_ROW + crate::tactics::MAX_CLOUDS*HZ_CLOUD_ROW < SNAP_MAX);
/// Bytes of a row: orb, disc, rocket, mine, sentry gun.
const HZ_ROW: [usize; 5] = [9, 10, 10, 9, 7];
const MAX_SENT_BUGS: usize = 120;
pub const NET_CAP: usize = 8192;
/// Largest packet taken in, and the largest the host builds.
const BUF: usize = 2304;
const SNAP_MAX: usize = 2048;
const HEAD: usize = 98;
const COV: usize = (MAX_COVER + 7) / 8;
const SEND_ENEMIES: usize = 64;
const CMD_LEN: usize = 20;
const STAT_LEN: usize = 144;
const MAX_DOORS: usize = 160;
const MAX_MADE: usize = 24;
/// Buttons and edges of a command. Edges are sent once, the rest is state.
const CB_FIRE: u32 = 1;
const CB_LIVE: u32 = 2;
const CB_USE: u32 = 32;
const CE_WALL: u32 = 64;
const CE_GUN: u32 = 128;
const CE_MINE: u32 = 256;
const CE_BUILD: u32 = CE_WALL | CE_GUN | CE_MINE;
const CE_RELOAD: u32 = 512;
const CE_SWAP: u32 = 1024;

pub const M_RANGE: u8 = 0;
pub const M_COMPOUND: u8 = 1;
pub const M_GATE: u8 = 2;
pub const M_RUN: u8 = 3;
/// What is going on, as the harness counts it.
const PH_ACTIVE: i32 = 0;
const PH_PREP: i32 = 1;
const PH_LOSS: u8 = 2;
const PH_WIN: u8 = 3;
const PH_UP: u8 = 4;
const PH_TALK: i32 = 5;
const MODE_NAMES: [&str; 4] = ["Range", "The compound", "The gate", "A run"];

/// Buttons of the session. The host's choose and answer, the guest's use and build.
pub const B_BASE: u16 = 700;
const B_MODE: u16 = 700;
const B_MENU: u16 = 704;
const B_RETRY: u16 = 705;
const B_RESTART: u16 = 706;
const B_CONTINUE: u16 = 707;
const B_RESUME: u16 = 708;
const B_UP: u16 = 710;
const B_USE_BTN: u16 = 720;
const B_BUILD_BTN: u16 = 721;
const B_RELOAD_BTN: u16 = 724;
const B_SWAP_BTN: u16 = 725;
/// The guest's throws: pick the next, and throw.
const B_TOSS_NEXT: u16 = 726;
const B_TOSS_GO: u16 = 727;
pub const B_LAST_COOP: u16 = 730;

#[repr(C, align(8))]
pub struct Net { pub inb: [u8; NET_CAP], pub out: [u8; NET_CAP] }

/// What the second human asks for, and what the test ground has counted.
#[derive(Clone, Copy)]
pub struct Remote {
    pub on: bool,
    pub mv: V2, pub aim: V2, pub fire: bool,
    /// Held: use what is at hand (a line box, a computer, a clue).
    pub usev: bool,
    /// The pickup that both may go for at the start, who got it (-1 nobody),
    /// how many have been given out and how many fighters have fallen.
    pub contest: usize, pub owner: i32, pub awards: u32, pub casualties: u32,
    said: f32, down: bool,
    /// The guest's own guns, magazines and spare rounds (missions and runs), the
    /// reload under way, and the one-shot asks to swap or reload.
    pub gear: Gear, pub rel: f32, pub swap: bool, pub rld: bool,
    /// What they carry to throw (grenades, flashes, smoke, mines), the wait before
    /// the next, how long they are blinded, and the asks not yet resolved by the
    /// step (at most two). `dirty`: the host tells the guest what they carry now.
    /// `denied`: the last ask came to nothing.
    pub kit: [i32; 4], pub lob_cd: f32, pub blind: f32, pub q: [(u8, V2); 2], pub qn: usize, pub dirty: bool, pub denied: bool,
}
pub const REMOTE0: Remote = Remote { on: false, mv: V2::ZERO, aim: V2::ZERO, fire: false, usev: false, contest: usize::MAX, owner: -1, awards: 0, casualties: 0, said: 0.0, down: false, gear: GEAR0, rel: 0.0, swap: false, rld: false,
    kit: KIT0, lob_cd: 0.0, blind: 0.0, q: [(0, V2::ZERO); 2], qn: 0, dirty: false, denied: false };

/// What the guest carries. Kept with the session (and its checkpoints), so a new
/// base, a retry from the checkpoint and a resume bring it back as it was.
#[derive(Clone, Copy)]
pub struct Gear { pub init: bool, pub own: u16, pub arm: usize, pub mag: [i32; ARMS.len()], pub spare: [i32; ARMS.len()] }
pub const GEAR0: Gear = Gear { init: false, own: 0, arm: 0, mag: [0; ARMS.len()], spare: [0; ARMS.len()] };

/// The session's own checkpoint: where an attempt began, and what the team had.
#[derive(Clone, Copy)]
pub struct Ckpt {
    pub valid: bool, pub mode: u8, pub base: u32, pub seed: u32,
    /// The gate from the moment the portal gave way: peace, and the parts.
    pub held: Option<(bool, i32)>,
    pub tries: u32, pub balance: i32, pub receipts: u32, pub completions: u32, pub upgrades: u32,
    pub hp: i32, pub max_hp: i32, pub own: u16, pub weapon: usize,
    pub spare: [i32; ARMS.len()], pub stash: [i32; ARMS.len()],
    pub nades: i32, pub bigs: i32, pub turners: i32,
    pub load: crate::perks::Loadout, pub score: u32, pub kills: u32,
    pub gear: Gear,
    /// Kills already paid for when the checkpoint was taken (restored with the ledger).
    pub paid_k: u32,
}
pub const CK0: Ckpt = Ckpt {
    gear: GEAR0, paid_k: 0,
    valid: false, mode: 0, base: 0, seed: 1, held: None, tries: 0, balance: 0, receipts: 0, completions: 0, upgrades: 0,
    hp: 2, max_hp: 2, own: 1, weapon: 0, spare: [0; ARMS.len()], stash: [0; ARMS.len()], nades: 0, bigs: 0, turners: 0,
    load: crate::perks::Loadout::new(), score: 0, kills: 0,
};

impl World {
    /// The test ground for two, from nothing but defaults: nothing of a solo
    /// player's settings or workshop comes along.
    pub fn start_coop(&mut self, seed: u64) {
        self.tune = Tune::new();
        self.mods = [crate::forge::MOD0; ARMS.len()];
        self.dog_lv = 0;
        self.ff = false;
        self.drive.off = false;
        self.deadly = true;
        self.scan = true;
        self.armory = true;
        self.reset(seed);
        self.start_range();
        let p = v2(-10.5, 21.0);
        self.mates[SLOT] = Mate { live: true, kind: OTHER, remote: true, p, way: p, post: p, face: -1.5708, ..MATE0 };
        self.remote = Remote { on: true, contest: self.picks.iter().position(|k| k.live).unwrap_or(usize::MAX), kit: KIT_CAP, ..REMOTE0 };
    }

    /// The guest's throws, asked for in `CMD`-like packets and resolved here once,
    /// in the host's own step, by the same `lob_cmd` as the host's own throw: from
    /// where the guest stands, out of what the guest carries. The host's own
    /// stock, cooldown and facing are not touched.
    pub fn remote_throws(&mut self, k: usize, dt: f32) {
        let r = &mut self.remote;
        r.lob_cd = (r.lob_cd - dt).max(0.0);
        r.blind = (r.blind - dt).max(0.0);
        if r.qn == 0 { return }
        let (n, q) = (r.qn.min(2), r.q);
        r.qn = 0;
        let m = self.mates[k];
        // Nobody throws while down, in talk, or when the guest is not there.
        if !r.on || !m.live || m.down > 0.0 || (self.stand.on && self.stand.talk > 0) { return }
        for i in 0..n { self.guest_throw(k, q[i].0, q[i].1) }
    }
    fn guest_throw(&mut self, k: usize, what: u8, want: V2) {
        const KINDS: [u8; 4] = [0, crate::tactics::FLASH, crate::tactics::SMOKE, crate::traps::FLOOR];
        if what as usize >= KINDS.len() || !(want.x.is_finite() && want.y.is_finite()) { return }
        let m = self.mates[k];
        let r = self.remote;
        let keep = (self.pl.p, self.pl.z, self.pl.face, self.pl.lob_cd, self.pl.nades, self.pl.flashes, self.pl.smokes, self.pl.mines);
        self.pl.p = m.p;
        self.pl.z = 0.0;
        self.pl.lob_cd = r.lob_cd;
        (self.pl.nades, self.pl.flashes, self.pl.smokes, self.pl.mines) = (r.kit[0], r.kit[1], r.kit[2], r.kit[3]);
        self.lob_cmd(KINDS[what as usize], Some(want), m.p);
        let kit = [self.pl.nades, self.pl.flashes, self.pl.smokes, self.pl.mines];
        let (face, cd) = (self.pl.face, self.pl.lob_cd);
        (self.pl.p, self.pl.z, self.pl.face, self.pl.lob_cd, self.pl.nades, self.pl.flashes, self.pl.smokes, self.pl.mines) = keep;
        let r = &mut self.remote;
        r.denied = kit == r.kit;
        r.kit = kit;
        r.lob_cd = cd;
        r.dirty = true;
        if !r.denied && face.len2() > 0.01 { self.mates[k].face = face.angle() }
    }

    fn guest_wants(&self, kind: u8) -> bool {
        if !self.guest_geared() { return if matches!(kind, PK_HEART | PK_KIT | PK_VEST) { self.mates[SLOT].hp < MATE_HP } else { true } }
        let g = self.remote.gear;
        match kind {
            PK_HEART | PK_KIT | PK_VEST => self.mates[SLOT].hp < MATE_HP,
            PK_AMMO => (0..ARMS.len()).any(|a| g.own & 1 << a != 0 && FILL[a] > 0 && g.spare[a] < FILL[a] * 2) || self.remote.kit.iter().zip(KIT_CAP).any(|(k, c)| *k < c),
            k if (PK_ARM..PK_ARM + ARMS.len() as u8).contains(&k) => { let a = (k - PK_ARM) as usize; g.own & 1 << a == 0 || g.spare[a] < FILL[a] * 2 }
            _ => true,
        }
    }
    /// The guest carries their own guns in the missions and runs; on the test
    /// ground the rounds never run out.
    fn guest_geared(&self) -> bool { let m = self.mates[SLOT]; !self.range.on && self.fighter(&m) }
    /// Whoever of the two is at a pickup gets it; the closer if both are, and
    /// the host if they are as close.
    pub fn contest_pick(&mut self, i: usize) {
        let p = self.picks[i];
        let hd = (self.pl.p - p.p).len();
        let g = self.mates[SLOT];
        let gd = (g.p - p.p).len();
        let host = self.pl.alive && hd < 1.0 && self.wants(p.kind);
        let guest = g.live && g.down <= 0.0 && gd < 1.0 && self.guest_wants(p.kind);
        if host && (!guest || hd <= gd) { self.award(i, 0) } else if guest { self.award(i, 1) }
    }
    /// One pickup goes to one seat, once.
    pub fn award(&mut self, i: usize, seat: i32) {
        if i >= MAX_PICKUPS || !self.picks[i].live { return }
        if seat == 0 {
            self.take_pick(i);
            self.picks[i].live = false;
        } else {
            let (kind, p) = (self.picks[i].kind, self.picks[i].p);
            let geared = self.guest_geared();
            if geared && !matches!(kind, PK_HEART | PK_KIT | PK_VEST | PK_AMMO) && !(PK_ARM..PK_ARM + ARMS.len() as u8).contains(&kind) {
                // Team things (parts, cards, plans, turners, shields) are the team's:
                // taken once, through the same rules, and not lost.
                self.take_pick(i);
                self.picks[i].live = false;
            } else {
                self.picks[i].live = false;
                // An ammo box puts one of each throw in their pockets, up to the most.
                if kind == PK_AMMO {
                    for (n, c) in self.remote.kit.iter_mut().zip(KIT_CAP) { *n = (*n + 1).min(c) }
                    self.remote.dirty = true;
                }
                if matches!(kind, PK_HEART | PK_KIT | PK_VEST) {
                    let m = &mut self.mates[SLOT];
                    m.hp = (m.hp + match kind { PK_HEART => 1, PK_KIT => 2, _ => 3 }).min(MATE_HP);
                } else if geared {
                    let mut g = self.remote.gear;
                    if kind == PK_AMMO {
                        for a in 0..ARMS.len() { if g.own & 1 << a != 0 && FILL[a] > 0 { g.spare[a] = (g.spare[a] + (FILL[a] + 1) / 2).min(FILL[a] * 2) } }
                    } else {
                        let a = (kind - PK_ARM) as usize;
                        if g.own & 1 << a == 0 { g.own |= 1 << a; g.spare[a] = FILL[a]; g.mag[a] = self.cap_of(a) } else { g.spare[a] = (g.spare[a] + FILL[a]).min(FILL[a] * 2) }
                    }
                    self.remote.gear = g;
                }
                self.emit(EV_PICK, p, 0.6, V2::ZERO, kind as f32, 0.0);
            }
        }
        self.remote.owner = seat;
        self.remote.awards += 1;
    }
    /// The first target, which both of them shoot at.
    pub fn target_hp(&self) -> i32 { self.by_id(self.range.id[0]).map_or(0, |i| self.en[i].hp.max(0.0).round() as i32) }
    /// Counts the fighters who have fallen: the host's would-have-died, and the guest lying down.
    pub fn track(&mut self) {
        let s = if self.range.said.0 == 2 { self.range.said.1 } else { 0.0 };
        if s > self.remote.said + 0.5 { self.remote.casualties += 1 }
        self.remote.said = s;
        let down = self.mates[SLOT].live && self.mates[SLOT].down > 0.0;
        if down && !self.remote.down { self.remote.casualties += 1 }
        self.remote.down = down;
    }
    /// A hash of where everything fixed stands, to tell whether two worlds built
    /// from one seed are the same place.
    pub fn layout_hash(&self) -> u32 {
        let mut h: u32 = 0x811c_9dc5;
        let mut put = |v: i32| { h = (h ^ v as u32).wrapping_mul(16_777_619) };
        for c in self.cover[..self.top.min(MAX_COVER)].iter() {
            put(c.surf as u8 as i32 | (c.live as i32) << 8 | (c.round as i32) << 9);
            put((c.p.x * 100.0).round() as i32);
            put((c.p.y * 100.0).round() as i32);
            put((c.hx * 100.0).round() as i32);
            put((c.hy * 100.0).round() as i32);
        }
        h
    }
    #[cfg(coop_qa)]
    pub fn claim(&mut self, seat: i32) {
        let i = self.remote.contest;
        if i < MAX_PICKUPS && self.picks[i].live { self.award(i, seat) }
    }
    #[cfg(coop_qa)]
    pub fn hit_target(&mut self) {
        if let Some(i) = self.by_id(self.range.id[0]) { self.hurt(i, 10.0, S_GUN, v2(1.0, 0.0), 0) }
    }
    #[cfg(coop_qa)]
    pub fn casualty(&mut self, seat: i32) {
        if seat == 0 {
            self.pl.inv = 0.0;
            let n = self.pl.hp.max(1);
            self.hurt_player(n, V2::ZERO);
        } else if self.fighter(&self.mates[SLOT]) {
            // One of the five: down like any of them, and in need of help.
            let down = if self.site.on { crate::site::FALLEN } else { BLEED };
            let m = &mut self.mates[SLOT];
            if !m.live || m.down > 0.0 { return }
            m.inv = 0.0;
            m.hp = 0;
            m.down = down;
            m.help = 0.0;
            let p = m.p;
            self.emit(EV_MATE, p, 1.0, V2::ZERO, 2.0, 0.0);
        } else {
            let m = &mut self.mates[SLOT];
            if !m.live || m.down > 0.0 { return }
            m.inv = 0.0;
            m.hp = 1;
            let p = m.p;
            self.hit_mate(p, 0.0, 0.0, V2::ZERO);
            let m = &mut self.mates[SLOT];
            if m.down <= 0.0 { m.hp = 0; m.down = BLEED }
        }
    }
}

pub struct Coop {
    pub solo_reading: crate::finds::Reading,
    /// 0 solo, 1 host, 2 guest.
    pub role: u32,
    pub assigned: bool, pub full: bool, pub lost: bool, pub was_conn: bool,
    pub guest_in: bool, pub ever: bool, pub peer: u16,
    pub seed: u32, pub built: bool,
    pub tick: u32, pub ntick: u32, pub snd: u32, pub idle_t: u32, pub hello_t: u32,
    pub seq: u32, pub last_seq: u32,
    pub rej: u32, pub acc: u32, pub bad: u32,
    pub server_velocity: V2, pub snap_tick: u32, pub grid_t: f32,
    pub last: [i16; 4], pub last_fire: bool, pub last_use: bool, pub zeroed: bool, pub edges: u32,
    /// What the guest was last told: both fighters, the target, who got the pickup, the counts.
    pub gp: [V2; 2], pub ghp: [i32; 2], pub gtarget: i32, pub gowner: i32, pub gcas: u32, pub gawd: u32,
    /// The solo game's settings, given back when the session ends.
    pub solo_tune: Tune, pub solo_mods: [crate::forge::Mod; ARMS.len()], pub solo_dog: u8, pub solo_on: bool,
    /// Also given back: friendly fire, drive.off and the scan beam.
    pub solo_flags: (bool, bool, bool),
    // ---- the session: what is played, in which attempt, and the team's ledger.
    pub mode: u8, pub chosen: bool,
    /// Counts every build (the guest rebuilds when it changes) and every attempt
    /// (what is paid once per attempt).
    pub serial: u32, pub attempt: u32, pub paid: u32, pub built_serial: u32,
    pub stop: u8, pub base: u32, pub seedm: u32, pub hash: u32, pub map_ok: bool,
    pub tries: u32, pub fell: bool, pub kills_paid: u32,
    pub balance: i32, pub receipts: u32, pub completions: u32, pub upgrades: u32,
    pub retries: u32, pub placements: u32, pub claims: u32,
    pub ck: Ckpt, pub ck_serial: u32, pub offer: [u8; 3],
    pub use_on: bool,
    /// The guest's gear as the session last saw it, and as the guest was told
    /// (magazine, spare, reload in tenths of a second, weapon).
    pub carry: Gear, pub ggear: [u8; 4],
    /// What the guest was told by the host: the numbers, the phase, the fighter.
    pub gvals: [i32; 24], pub gstop: u8, pub gmode: u8, pub gbase: u8, pub gf: u8,
    /// The host has chosen what to play (the guest stops saying it is choosing).
    pub gchosen: bool,
    /// Seconds since the last `SNAP` (a guest sees how fast the others move).
    pub snap_age: f32,
    /// Hazards (`HAZD`): the tick of the last one taken, and seconds since.
    pub impact_tick: Option<u32>, pub haz_tick: u32, pub haz_age: f32, pub haz_sent: bool,
    /// Throws. Host: the last ask taken (an old or repeated one is turned away).
    /// Guest: the asks sent, seconds since the last `DNGR`, the last `KITS` and `FXEV` taken,
    /// where the guest last aimed, where a held throw will land, and a touch ask to throw.
    pub last_tseq: u32, pub tseq: u32, pub dng_age: f32, pub kits_tick: Option<u32>, pub fx_tick: Option<u32>,
    pub aim_last: V2, pub lob_spot: V2, pub toss_req: bool,
}
impl Coop {
    pub fn new() -> Coop {
        Coop {
            solo_reading: crate::finds::READING0,
            role: 0, assigned: false, full: false, lost: false, was_conn: false, guest_in: false, ever: false, peer: 0,
            seed: 0, built: false, tick: 0, ntick: 0, snd: 0, idle_t: 0, hello_t: 0, seq: 0, last_seq: 0, rej: 0, acc: 0, bad: 0,
            server_velocity: V2::ZERO, snap_tick: 0, grid_t: 0.0, last: [0; 4], last_fire: false, last_use: false, zeroed: false, edges: 0,
            gp: [V2::ZERO; 2], ghp: [0; 2], gtarget: 0, gowner: -1, gcas: 0, gawd: 0,
            solo_tune: Tune::new(), solo_mods: [crate::forge::MOD0; ARMS.len()], solo_dog: 0, solo_on: false, solo_flags: (false, false, true),
            mode: M_RANGE, chosen: false, serial: 0, attempt: 0, paid: 0, built_serial: 0,
            stop: 0, base: 0, seedm: 1, hash: 0, map_ok: true, tries: 3, fell: false, kills_paid: 0,
            balance: 0, receipts: 0, completions: 0, upgrades: 0, retries: 0, placements: 0, claims: 0,
            ck: CK0, ck_serial: 0, offer: [255; 3], use_on: false,
            carry: GEAR0, ggear: [0; 4],
            gvals: [0; 24], gstop: 0, gmode: 0, gbase: 0, gf: 4, gchosen: false, snap_age: 0.0,
            impact_tick: None, haz_tick: 0, haz_age: 9.0, haz_sent: false,
            last_tseq: 0, tseq: 0, dng_age: 9.0, kits_tick: None, fx_tick: None, aim_last: V2::ZERO, lob_spot: V2::ZERO, toss_req: false,
        }
    }
}

fn rd32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn rd16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn rdi(b: &[u8], o: usize) -> i16 { rd16(b, o) as i16 }
fn q(v: f32, k: f32) -> i16 { (v * k).clamp(-32000.0, 32000.0) as i16 }
/// A coordinate in centimetres.
fn qp(v: f32) -> i16 { q(v, 100.0) }
/// A coordinate off the wire: finite and near the field (the hill is 300 m long).
fn pos(b: &[u8], o: usize) -> f32 { (rdi(b, o) as f32 / 100.0).clamp(-200.0, 200.0) }

struct Out { b: [u8; SNAP_MAX], n: usize }
impl Out {
    fn new() -> Out { Out { b: [0; SNAP_MAX], n: 0 } }
    fn u8(&mut self, v: u8) { if self.n < SNAP_MAX { self.b[self.n] = v; self.n += 1 } }
    fn u16(&mut self, v: u16) { for x in v.to_le_bytes() { self.u8(x) } }
    fn i16(&mut self, v: i16) { self.u16(v as u16) }
    fn u32(&mut self, v: u32) { for x in v.to_le_bytes() { self.u8(x) } }
    fn i32(&mut self, v: i32) { self.u32(v as u32) }
    /// Position, heading, velocity, hits left, state: 14 bytes.
    fn fighter(&mut self, p: V2, face: f32, v: V2, hp: i32, flags: u16) {
        self.i16(qp(p.x)); self.i16(qp(p.y)); self.i16(q(face, 1000.0));
        self.i16(q(v.x, 100.0)); self.i16(q(v.y, 100.0)); self.i16(hp.clamp(0, 99) as i16); self.u16(flags);
    }
}

impl Game {
    // ---- the session: what is played ------------------------------------------

    /// A new seed for the next build, from the session's own and its count.
    fn co_seed(&mut self) -> u32 {
        let mut s = self.co.seed ^ self.co.attempt.wrapping_add(1).wrapping_mul(0x9e37_79b1) ^ 0x5bd1_e995;
        s ^= s >> 15;
        s = s.wrapping_mul(0x2c1b_3c6d);
        s ^= s >> 12;
        s | 1
    }

    /// The same build for the host and the guest. Defaults only: nothing of a
    /// solo player's settings, workshop or team comes along.
    fn build_mode(&mut self, mode: u8, seed: u32, base: u32, held: Option<(bool, i32)>, from: Option<Ckpt>) {
        let w = &mut self.world;
        w.tune = Tune::new();
        w.mods = [crate::forge::MOD0; ARMS.len()];
        w.dog_lv = 0;
        w.ff = false;
        w.drive.off = false;
        w.deadly = true;
        w.scan = true;
        w.armory = mode == M_RANGE;
        w.reset(seed as u64);
        match mode {
            M_COMPOUND => w.start_site(FIRST_TEAM),
            M_GATE => match held { Some((peace, parts)) => w.hold_again(FIRST_TEAM, peace, parts), None => w.start_stand(FIRST_TEAM) },
            M_RUN => {
                w.take_crew(FIRST_TEAM, 3);
                if let Some(c) = from {
                    w.load = c.load;
                    w.score = c.score;
                    w.kills = c.kills;
                    w.pl.hp = c.hp;
                    w.pl.max_hp = c.max_hp;
                    (w.pl.own, w.pl.weapon, w.pl.spare, w.pl.stash) = (c.own, c.weapon, c.spare, c.stash);
                    w.pl.mag = c.stash[c.weapon];
                    (w.pl.nades, w.pl.bigs, w.pl.turners) = (c.nades, c.bigs, c.turners);
                }
                w.start_wave(base.max(1));
            }
            _ => w.start_range(),
        }
    }

    /// The guest among the five, or on the test ground.
    fn install_guest(&mut self) {
        let mode = self.co.mode;
        let w = &mut self.world;
        if mode == M_RANGE {
            let p = v2(-10.5, 21.0);
            w.mates[SLOT] = Mate { live: true, kind: OTHER, remote: true, p, way: p, post: p, face: -1.5708, ..MATE0 };
            w.remote = Remote { on: true, contest: w.picks.iter().position(|k| k.live).unwrap_or(usize::MAX), kit: KIT_CAP, ..REMOTE0 };
        } else {
            let at = w.pl.p + v2(1.4, 1.2);
            let p = w.open_near(at);
            let mut m = w.as_mate(4, p);
            m.remote = true;
            m.face = -1.5708;
            w.mates[SLOT] = m;
            w.remote = Remote { on: true, gear: self.co.carry, ..REMOTE0 };
        }
        // Whoever was not there at the start of a base is back for the next one.
        if mode == M_RUN && !w.pl.alive { w.pl.alive = true; w.pl.hp = w.pl.max_hp.max(1); w.pl.inv = 1.5 }
    }

    /// Whatever was built is now a new game for both: a new count, nothing paid.
    fn co_built(&mut self, seed: u32) {
        self.co.serial = self.co.serial.wrapping_add(1);
        self.co.attempt = self.co.attempt.wrapping_add(1);
        self.co.stop = 0;
        self.co.placements = 0;
        self.co.seedm = seed;
        self.co.use_on = false;
        self.install_guest();
        self.co.hash = self.world.layout_hash();
        self.who = u8::MAX;
        self.map_y = self.world.pl.p.y;
        self.synth.playing = true;
        self.go(Screen::Play);
    }

    /// The session's own checkpoint, from the world as it stands before a base begins.
    fn record_ck(&mut self, mode: u8, base: u32, seed: u32, held: Option<(bool, i32)>) {
        let w = &mut self.world;
        w.pl.stash[w.pl.weapon] = w.pl.mag;
        let p = &w.pl;
        self.co.ck = Ckpt {
            valid: true, mode, base, seed, held,
            tries: self.co.tries, balance: self.co.balance, receipts: self.co.receipts, completions: self.co.completions, upgrades: self.co.upgrades,
            hp: p.hp, max_hp: p.max_hp, own: p.own, weapon: p.weapon, spare: p.spare, stash: p.stash,
            nades: p.nades, bigs: p.bigs, turners: p.turners, load: w.load, score: w.score, kills: w.kills,
            gear: if w.remote.gear.init { w.remote.gear } else { self.co.carry },
            paid_k: self.co.kills_paid,
        };
        self.co.ck_serial += 1;
    }

    /// A whole new game of `mode`: tries, ledger of the attempt and checkpoint start over.
    pub fn co_begin(&mut self, mode: u8) {
        let mode = mode.min(M_RUN);
        let seed = self.co_seed();
        self.co.mode = mode;
        self.co.base = if mode == M_RUN { 1 } else { 0 };
        self.co.tries = crate::TRIES;
        self.co.fell = false;
        self.co.kills_paid = 0;
        self.co.carry = GEAR0;
        self.world.remote.gear = GEAR0;
        self.build_mode(mode, seed, self.co.base, None, None);
        self.co_built(seed);
        let (base, held) = (self.co.base, None);
        self.record_ck(mode, base, seed, held);
    }

    /// The host picked a mode, at the start or from the selector.
    fn co_select(&mut self, i: usize) {
        self.co.chosen = true;
        self.co_begin([M_COMPOUND, M_GATE, M_RUN, M_RANGE][i.min(3)]);
    }

    /// Another go at what is being played. A run goes back to the base as it began
    /// (a wipe has cost its try already); the gate is held from where the portal
    /// gave way, if it did; the compound is a new night.
    pub fn co_retry(&mut self) {
        if !self.co.guest_in { return }
        let mode = self.co.mode;
        match mode {
            M_RUN => {
                let ck = self.co.ck;
                if !ck.valid || ck.mode != M_RUN || self.co.tries == 0 { return }
                self.co.carry = ck.gear;
                self.build_mode(M_RUN, ck.seed, ck.base, None, Some(ck));
                self.co.base = ck.base;
                self.co_built(ck.seed);
            }
            M_COMPOUND | M_GATE => {
                let held = if mode == M_GATE { self.co.ck.held } else { None };
                self.co.carry = if held.is_some() { self.co.ck.gear } else { GEAR0 };
                let seed = self.co_seed();
                self.build_mode(mode, seed, 0, held, None);
                self.co_built(seed);
                if held.is_none() { self.record_ck(mode, 0, seed, None) }
            }
            _ => { self.co_begin(M_RANGE) }
        }
        self.co.retries += 1;
    }

    /// From the last checkpoint of this session: its base, its team, its ledger.
    pub fn co_resume(&mut self) {
        let ck = self.co.ck;
        if !self.co.guest_in || !ck.valid { return }
        self.co.mode = ck.mode;
        self.co.base = ck.base;
        self.co.tries = ck.tries;
        self.co.balance = ck.balance;
        self.co.receipts = ck.receipts;
        self.co.completions = ck.completions;
        self.co.upgrades = ck.upgrades;
        self.co.fell = false;
        // The ledger goes back to the checkpoint, and so does what was paid by then.
        self.co.kills_paid = ck.paid_k;
        self.co.carry = ck.gear;
        self.build_mode(ck.mode, ck.seed, ck.base, ck.held, Some(ck));
        self.co_built(ck.seed);
    }

    /// After the base of a run was won for good: the base after fifteen, and on.
    pub fn co_continue(&mut self) {
        if !self.co.guest_in || self.co.mode != M_RUN || self.co.stop != PH_WIN { return }
        self.co.stop = 0;
        self.co_offer();
    }

    /// Pays what was found, once for each attempt. The team's ledger is not the
    /// solo bank: the one is put aside while the other is used, with the same rules.
    fn settle(&mut self, won: bool) {
        if self.co.paid == self.co.attempt { return }
        self.co.paid = self.co.attempt;
        let (solo, sd, brought) = (self.bank, self.save_due, self.brought);
        self.bank = self.co.balance;
        let k0 = self.world.kills;
        self.world.kills = k0.saturating_sub(self.co.kills_paid);
        if self.world.wave > 0 || self.world.site.on { self.bring_home(won) }
        self.world.kills = k0;
        // Paid on a loss too: a wipe and retry must not credit these kills again.
        if self.co.mode == M_RUN { self.co.kills_paid = self.co.kills_paid.max(k0) }
        self.co.balance = self.bank;
        self.bank = solo;
        self.save_due = sd;
        self.brought = brought;
        self.co.receipts += 1;
    }

    fn finish_attempt(&mut self, won: bool) {
        self.settle(won);
        self.co.stop = if won { PH_WIN } else { PH_LOSS };
        self.world.hitstop = 0.0;
    }

    /// When the guest's fighter has fallen for good, they go on as a free fighter
    /// who stands, if there is one. A fighter is only ever one human's.
    fn guest_body(&mut self) {
        let w = &mut self.world;
        if self.co.mode == M_RANGE || !(w.site.on || w.crew > 0) { return }
        let g = w.mates[SLOT];
        if g.live && g.down <= 0.0 { return }
        let from = g.p;
        let free = (0..SLOT).filter(|&k| { let m = &w.mates[k]; m.live && m.down <= 0.0 && !m.remote && m.kind != TURRET && w.fighter(m) })
            .min_by(|&a, &b| (w.mates[a].p - from).len2().total_cmp(&(w.mates[b].p - from).len2()));
        if let Some(k) = free {
            let mut body = w.mates[k];
            body.remote = true;
            body.hold = false;
            let mut old = g;
            old.remote = false;
            w.mates[SLOT] = body;
            w.mates[k] = old;
            self.co.claims += 1;
            let p = body.p;
            w.emit(EV_MATE, p, 1.0, V2::ZERO, 3.0, 0.0);
        }
    }

    /// After the host's step: whether the mission or the base is over, and how.
    pub fn coop_outcome(&mut self) {
        if self.co.stop != 0 { return }
        self.guest_body();
        let g = self.world.mates[SLOT];
        let guest_up = g.live && g.down <= 0.0;
        match self.co.mode {
            M_COMPOUND | M_GATE => {
                if !self.world.pl.alive && !guest_up { self.world.site.lost = true }
                if self.world.site.lost { self.finish_attempt(false) }
                else if self.world.site.won && self.world.clear_t > 1.0 { self.finish_attempt(true) }
                else if self.co.mode == M_GATE && self.world.stand.kept >= 0 && self.co.ck.held.is_none() {
                    // The portal gave way: this is where a second try begins.
                    let (peace, kept) = (self.world.stand.peace, self.world.stand.kept);
                    let c = self.co.ck;
                    // The guest's gear as it is at this moment comes back with it.
                    let gear = if self.world.remote.gear.init { self.world.remote.gear } else { self.co.carry };
                    self.co.ck = Ckpt { held: Some((peace, kept)), gear, paid_k: self.co.kills_paid, ..c };
                    self.co.ck_serial += 1;
                }
            }
            M_RUN => {
                if !self.world.pl.alive && !guest_up {
                    // Everybody is down: one try is gone, the base is the same again.
                    self.co.tries = self.co.tries.saturating_sub(1);
                    self.co.fell = true;
                    self.finish_attempt(false);
                } else if self.world.cleared && self.world.clear_t > 1.15 { self.base_done() }
            }
            _ => {}
        }
    }

    fn base_done(&mut self) {
        let wave = self.world.wave;
        if wave % 5 == 0 { self.world.heal(3); self.co.tries = (self.co.tries + 1).min(5) } else {
            self.world.heal(1);
            // A base taken at the first go brings a lost try back.
            if !self.co.fell && self.co.tries < crate::TRIES { self.co.tries += 1 }
        }
        self.co.fell = false;
        if wave == FINAL_WAVE {
            self.co.completions += 1;
            self.finish_attempt(true);
        } else { self.co_offer() }
    }

    /// The upgrades on offer: one choice, for both.
    fn co_offer(&mut self) {
        let w = &mut self.world;
        let o = w.load.offer(&mut w.rng);
        self.co.offer = o;
        if o[0] == 255 { self.co_next_base() } else { self.co.stop = PH_UP }
    }

    fn co_pick(&mut self, i: usize) {
        if !self.co.guest_in || self.co.stop != PH_UP || i >= 3 { return }
        let k = self.co.offer[i];
        if k == 255 { return }
        self.world.take_perk(k as usize);
        self.co.upgrades += 1;
        self.co.offer = [255; 3];
        self.co.stop = 0;
        self.co_next_base();
    }

    /// The next base of the run, from where the team stands.
    fn co_next_base(&mut self) {
        let base = self.world.wave + 1;
        let seed = self.co_seed();
        self.record_ck(M_RUN, base, seed, None);
        self.world.rng = Rng::new(seed as u64);
        self.world.start_wave(base);
        self.co.base = base;
        self.co_built(seed);
    }

    // ---- session ---------------------------------------------------------------

    /// The role of the session changed (or began): 0 solo, 1 host, 2 guest.
    pub fn coop_enter(&mut self, role: u32, seed: u32) {
        let role = if role == 1 || role == 2 { role } else { 0 };
        if role == self.co.role { return }
        let was = self.co.role;
        let keep = (self.co.solo_tune, self.co.solo_mods, self.co.solo_dog, self.co.solo_on);
        let keep_flags = self.co.solo_flags;
        let solo_reading = if was == 0 { self.reading } else { self.co.solo_reading };
        self.co = Coop::new();
        self.co.solo_reading = solo_reading;
        self.reading = if role == 0 { solo_reading } else { crate::finds::READING0 };
        (self.co.solo_tune, self.co.solo_mods, self.co.solo_dog, self.co.solo_on) = keep;
        self.co.solo_flags = keep_flags;
        self.co.role = role;
        self.net.out = [0; NET_CAP];
        self.header[19] = 0;
        if role == 0 {
            // Back to a solo game as it was.
            if self.co.solo_on {
                self.world.tune = self.co.solo_tune;
                self.world.mods = self.co.solo_mods;
                self.world.dog_lv = self.co.solo_dog;
                (self.world.ff, self.world.drive.off, self.world.scan) = self.co.solo_flags;
            }
            self.co.solo_on = false;
            if was != 0 { self.demo() }
            return;
        }
        if was == 0 {
            self.co.solo_tune = self.world.tune;
            self.co.solo_mods = self.world.mods;
            self.co.solo_dog = self.world.dog_lv;
            self.co.solo_flags = (self.world.ff, self.world.drive.off, self.world.scan);
            self.co.solo_on = true;
        }
        self.co.seed = (seed ^ 0x9e37_79b9) | 1;
        self.panel = false;
        self.shop = false;
        if role == 1 {
            self.co.built = true;
            self.co_begin(M_RANGE);
        } else {
            // Waits for the host's word and its seed.
            self.synth.playing = true;
            self.go(Screen::Play);
        }
    }

    /// Whether a button may act in a shared game.
    pub fn coop_allows(&self, id: u16) -> bool {
        match self.co.role {
            0 => true,
            1 if self.co.mode == M_COMPOUND && matches!(id, crate::mission::B_MAP | crate::mission::B_SWITCH) => self.co.stop == 0,
            1 if self.co.mode == M_GATE && (crate::mission::B_GATE_ID..crate::gate_ui::B_GATE_LAST).contains(&id) => self.co.stop == 0,
            1 => matches!(id, B_JUMP | B_KNIFE | B_SEEK | B_WEAPON | B_THROW | B_RAID | touch::B_LOB | touch::B_PUT | touch::B_SPIN | touch::B_STOP) || (B_ORDER..B_ORDER + 8).contains(&id) || (B_PICK..B_PICK + MAX_MATES as u16).contains(&id),
            _ => false,
        }
    }

    /// The session's own buttons. True when the button was one of them.
    pub fn coop_press(&mut self, id: u16) -> bool {
        if self.co.role == 0 || !(B_BASE..=B_LAST_COOP).contains(&id) { return false }
        if self.co.role == 1 {
            match id {
                B_MENU => { if self.co.mode != M_RANGE { self.co_begin(M_RANGE) } self.co.chosen = false }
                B_RETRY => self.co_retry(),
                B_RESTART => if self.co.guest_in { let m = self.co.mode; self.co_begin(m) },
                B_CONTINUE => self.co_continue(),
                B_RESUME => self.co_resume(),
                _ if (B_MODE..B_MODE + 4).contains(&id) => self.co_select((id - B_MODE) as usize),
                _ if (B_UP..B_UP + 3).contains(&id) => self.co_pick((id - B_UP) as usize),
                _ => {}
            }
        } else if id == B_TOSS_NEXT { self.next_toss() }
        else if id == B_TOSS_GO { self.co.toss_req = true }
        else if id == B_USE_BTN { self.co.use_on = !self.co.use_on }
        else if id == B_RELOAD_BTN { self.co.edges |= CE_RELOAD }
        else if id == B_SWAP_BTN { self.co.edges |= CE_SWAP }
        else if (B_BUILD_BTN..B_BUILD_BTN + 3).contains(&id) { self.co.edges |= CE_WALL << (id - B_BUILD_BTN) }
        true
    }

    /// Builds for a seat: the barricade, the sentry gun or the mine, from where
    /// they stand, through the gate's own rules and parts. Two asking at once for
    /// the last parts get them one after the other.
    fn co_build(&mut self, seat: i32, job: u8) -> bool {
        if self.co.mode != M_GATE || self.co.stop != 0 || !self.world.stand.on { return false }
        let (p, dir) = if seat == 0 {
            if !self.world.pl.alive { return false }
            (self.world.pl.p, self.world.pl.face)
        } else {
            let g = self.world.mates[SLOT];
            if !g.live || g.down > 0.0 { return false }
            (g.p, from_angle(g.face))
        };
        let keep = self.world.pl.p;
        self.world.pl.p = p;
        let ok = self.world.build(job, p + dir * 2.2, dir);
        self.world.pl.p = keep;
        if ok { self.co.placements += 1 }
        ok
    }

    // ---- packets -----------------------------------------------------------

    fn net_send(&mut self, dst: u16, payload: &[u8]) {
        let n = payload.len();
        let cur = self.header[19] as usize;
        let padded = (n + 3) & !3;
        if n > BUF || cur + 8 + padded > NET_CAP { return }
        let o = &mut self.net.out;
        o[cur..cur + 2].copy_from_slice(&dst.to_le_bytes());
        o[cur + 2] = 1;
        o[cur + 3] = 0;
        o[cur + 4..cur + 6].copy_from_slice(&(n as u16).to_le_bytes());
        o[cur + 6] = 0;
        o[cur + 7] = 0;
        o[cur + 8..cur + 8 + n].copy_from_slice(payload);
        for i in n..padded { o[cur + 8 + i] = 0 }
        self.header[19] = (cur + 8 + padded) as u32;
    }

    fn net_recv(&mut self) {
        let len = (self.header[16] as usize).min(NET_CAP);
        let mut buf = [0u8; BUF];
        let mut p = 0usize;
        while p + 8 <= len {
            let pid = u16::from_le_bytes([self.net.inb[p], self.net.inb[p + 1]]);
            let kind = self.net.inb[p + 2];
            let pl = u16::from_le_bytes([self.net.inb[p + 4], self.net.inb[p + 5]]) as usize;
            if p + 8 + pl > len { self.co.bad += 1; break }
            let next = p + 8 + ((pl + 3) & !3);
            if pl > BUF { self.co.bad += 1; p = next; continue }
            buf[..pl].copy_from_slice(&self.net.inb[p + 8..p + 8 + pl]);
            if self.co.role == 1 { self.host_rx(pid, kind, &buf[..pl]) } else if self.co.role == 2 { self.guest_rx(kind, &buf[..pl]) }
            p = next;
        }
    }

    fn send_asgn(&mut self, pid: u16) {
        let mut o = Out::new();
        o.u32(T_ASGN); o.u32(1); o.u32(self.co.seed); o.u32(self.co.tick);
        self.net_send(pid, &o.b[..o.n]);
    }

    fn host_assign(&mut self, pid: u16) {
        if pid == 0 || pid == 65535 { self.co.bad += 1; return }
        if self.co.guest_in && self.co.peer == pid { self.send_asgn(pid); return }
        if self.co.guest_in {
            let mut o = Out::new();
            o.u32(T_FULL);
            self.net_send(pid, &o.b[..o.n]);
            return;
        }
        self.co.guest_in = true;
        self.co.peer = pid;
        self.co.last_seq = 0;
        self.co.last_tseq = 0;
        self.world.remote.qn = 0;
        // The first to join starts the game: a fresh test ground for both, unless
        // the host has chosen something else while waiting.
        if !self.co.ever { self.co.ever = true; if !self.co.chosen { self.co_begin(M_RANGE) } }
        self.world.remote.mv = V2::ZERO;
        self.world.remote.aim = V2::ZERO;
        self.world.remote.fire = false;
        self.world.remote.usev = false;
        self.send_asgn(pid);
    }

    fn host_release(&mut self, pid: u16) {
        if self.co.guest_in && self.co.peer == pid {
            self.co.guest_in = false;
            self.world.remote.qn = 0;
            self.world.remote.mv = V2::ZERO;
            self.world.remote.aim = V2::ZERO;
            self.world.remote.fire = false;
            self.world.remote.usev = false;
        }
    }

    fn host_rx(&mut self, pid: u16, kind: u8, pl: &[u8]) {
        match kind {
            1 => self.host_assign(pid),
            2 => self.host_release(pid),
            0 => {
                if pl.len() < 4 { self.co.bad += 1; return }
                match rd32(pl, 0) {
                    T_HELO => self.host_assign(pid),
                    T_CMD1 if pl.len() == CMD_LEN => {
                        if self.co.guest_in && self.co.peer == pid { self.host_cmd(pl) } else { self.co.bad += 1 }
                    }
                    T_THRW if pl.len() == THR_LEN => {
                        if self.co.guest_in && self.co.peer == pid { self.host_throw(pl) } else { self.co.bad += 1 }
                    }
                    _ => self.co.bad += 1,
                }
            }
            _ => self.co.bad += 1,
        }
    }

    /// A throw the guest asks for: an old or repeated one is turned away, and so is
    /// one that names nothing we have. It only joins the queue; the host's step
    /// resolves it, once, out of the guest's own stock (`remote_throws`).
    fn host_throw(&mut self, pl: &[u8]) {
        let seq = rd32(pl, 4);
        if (seq.wrapping_sub(self.co.last_tseq) as i32) <= 0 { self.co.rej += 1; return }
        self.co.last_tseq = seq;
        if pl[8] > 3 { self.co.bad += 1; return }
        if self.co.stop != 0 { return }
        let want = v2(pos(pl, 12), pos(pl, 14));
        let r = &mut self.world.remote;
        if r.on && r.qn < r.q.len() { r.q[r.qn] = (pl[8], want); r.qn += 1 }
    }

    /// What the guest asks for, once: an old or repeated sequence is turned away.
    fn host_cmd(&mut self, pl: &[u8]) {
        let seq = rd32(pl, 4);
        if (seq.wrapping_sub(self.co.last_seq) as i32) <= 0 { self.co.rej += 1; return }
        self.co.last_seq = seq;
        let bits = rd32(pl, 8);
        let f = |o: usize| rdi(pl, o).clamp(-1000, 1000) as f32 / 1000.0;
        let live = bits & CB_LIVE != 0;
        {
            let r = &mut self.world.remote;
            if live {
                r.mv = v2(f(12), f(14)).clamp_len(1.0);
                r.aim = v2(f(16), f(18)).clamp_len(1.0);
                r.fire = bits & CB_FIRE != 0;
                r.usev = bits & CB_USE != 0;
            } else {
                // Out of focus: nothing is held any more.
                (r.mv, r.aim, r.fire, r.usev) = (V2::ZERO, V2::ZERO, false, false);
            }
        }
        // An inactive guest stops at once, not after the slide.
        if !live && self.world.mates[SLOT].remote { self.world.mates[SLOT].v = V2::ZERO }
        if live {
            if bits & CE_RELOAD != 0 { self.world.remote.rld = true }
            if bits & CE_SWAP != 0 { self.world.remote.swap = true }
        }
        if live && bits & CE_BUILD != 0 && self.co.stop == 0 {
            let job = if bits & CE_WALL != 0 { crate::mate::J_OWN_WALL } else if bits & CE_GUN != 0 { crate::mate::J_OWN_GUN } else { crate::mate::J_OWN_MINE };
            self.co_build(1, job);
        }
        #[cfg(coop_qa)]
        if live { self.qa_apply(1, bits) }
    }

    fn guest_rx(&mut self, kind: u8, pl: &[u8]) {
        if kind != 0 { return }
        if pl.len() < 4 { self.co.bad += 1; return }
        match rd32(pl, 0) {
            T_ASGN if pl.len() >= 16 => {
                if rd32(pl, 4) != 1 { self.co.bad += 1; return }
                let seed = rd32(pl, 8);
                self.co.seed = seed;
                self.co.assigned = true;
                self.co.full = false;
                self.co.lost = false;
                self.co.seq = 0;
                self.co.snap_tick = 0;
                self.co.acc = 0;
                self.co.last = [0; 4];
                self.co.edges = 0;
                self.co.tseq = 0;
                self.co.kits_tick = None;
                self.co.fx_tick = None;
                // The place is built when the host tells what it is.
                self.co.built = false;
                self.co.built_serial = 0;
            }
            T_FULL => self.co.full = true,
            T_STAT if self.co.assigned => self.guest_stat(pl),
            T_DOOR if self.co.assigned && self.co.built => self.guest_door(pl),
            T_SNAP if self.co.assigned && self.co.built => self.guest_snap(pl),
            T_DNGR if self.co.assigned && self.co.built => self.guest_danger(pl),
            T_IMPACT if self.co.assigned && self.co.built => self.guest_impacts(pl),
            T_HAZD if self.co.assigned && self.co.built => self.guest_hazards(pl),
            T_KITS if self.co.assigned && self.co.built => self.guest_kits(pl),
            T_FXEV if self.co.assigned && self.co.built => self.guest_fx(pl),
            _ => self.co.bad += 1,
        }
    }

    // ---- host: telling the guest --------------------------------------------

    /// The numbers of the session, as the harness reads them and as the guest is told.
    fn mode_vals(&self) -> [i32; 24] {
        let (c, w) = (&self.co, &self.world);
        let site = w.site.on || w.crew > 0;
        let g = &w.mates[SLOT];
        let up = |m: &Mate| m.live && m.down <= 0.0;
        let mut alive = w.pl.alive as i32;
        for k in 0..MAX_MATES { if up(&w.mates[k]) { alive |= 1 << (k + 1) } }
        let phase = if c.stop != 0 { c.stop as i32 } else if w.stand.on && w.stand.talk > 0 { PH_TALK } else if w.stand.on && w.stand.act == crate::stand::PREPARE { PH_PREP } else { PH_ACTIVE };
        let hf = if w.site.on { w.site.me as i32 } else { 0 };
        let gf = if c.mode == M_RANGE { 4 } else { g.f as i32 };
        let team = (w.pl.alive as i32) + (0..MAX_MATES).filter(|&k| up(&w.mates[k]) && w.fighter(&w.mates[k])).count() as i32;
        let garm = if site { FIRST_TEAM[(g.f as usize).min(TEAM - 1)].arm as i32 } else { RIFLE as i32 };
        [
            c.mode as i32, c.tick as i32, phase, if c.mode == M_RUN { w.wave as i32 } else { c.base as i32 }, hf, gf, alive,
            w.alarm().0 as i32, w.site.cut.iter().filter(|&&x| x).count() as i32,
            if w.stand.on { w.stand.parts } else { w.scrap }, c.placements as i32, c.tries as i32, w.pl.weapon as i32, garm,
            c.balance, c.receipts as i32, c.ck_serial as i32, c.retries as i32, c.completions as i32, c.upgrades as i32,
            c.guest_in as i32, (c.role == 1 && !c.guest_in) as i32, c.seedm as i32, team,
        ]
    }

    fn send_stat(&mut self) {
        let vals = self.mode_vals();
        let mut o = Out::new();
        {
            let (c, w) = (&self.co, &self.world);
            let (s, st) = (&w.site, &w.stand);
            o.u32(T_STAT); o.u32(c.serial); o.u32(c.seedm); o.u32(c.hash);
            let held = c.ck.held.filter(|_| c.mode == M_GATE && st.again);
            o.u8(c.mode); o.u8(c.base.min(255) as u8);
            o.u8(held.is_some() as u8 | (held.map_or(false, |h| h.0) as u8) << 1 | (c.chosen as u8) << 2); o.u8(c.stop);
            for v in vals { o.i32(v) }
            o.u8(s.cut[0] as u8 | (s.cut[1] as u8) << 1 | (s.cut[2] as u8) << 2 | (s.knows as u8) << 3 | (s.got as u8) << 4 | (s.won as u8) << 5 | (s.lost as u8) << 6);
            o.u8(st.act); o.u8(st.clues); o.u8(st.talk); o.u8(st.line); o.u8(st.read); o.u8(st.squads);
            o.u8(st.glass[0] as u8 | (st.glass[1] as u8) << 1 | (st.peace as u8) << 2 | (st.again as u8) << 3 | (st.south as u8) << 4 | (st.entered as u8) << 5 | (w.cleared as u8) << 6);
            o.i16(q(st.engine, 10.0)); o.i16(st.parts.clamp(-3000, 3000) as i16); o.i16(q(st.t, 10.0)); o.i16(st.kept.clamp(-1, 3000) as i16);
            o.i16(q(st.line_t, 10.0)); o.i16(q(st.read_t, 10.0));
            o.u16(w.wave.min(60000) as u16); o.i16(q(w.clear_t, 100.0));
            // The guest's own gun: magazine, spare rounds, reload (tenths), weapon.
            let g = &w.remote.gear;
            let a = g.arm.min(ARMS.len() - 1);
            if w.remote.on && g.init { o.u8(g.mag[a].clamp(0, 255) as u8); o.u8(g.spare[a].clamp(0, 255) as u8); o.u8((w.remote.rel * 10.0).clamp(0.0, 255.0).ceil() as u8); o.u8(a as u8 + 1) } else { o.u32(0) }
        }
        if o.n == STAT_LEN { let peer = self.co.peer; self.net_send(peer, &o.b[..o.n]) }
    }

    /// Doors as they stand and what the team built, for the guest's picture.
    fn send_door(&mut self) {
        let mut o = Out::new();
        {
            let (c, w) = (&self.co, &self.world);
            let top = w.top.min(MAX_COVER);
            let doors: Vec<u8> = w.cover[..top].iter().filter(|c| c.door()).take(MAX_DOORS).map(|c| (c.open.clamp(0.0, 1.0) * 127.0) as u8 | (c.locked as u8) << 7).collect();
            let made: Vec<usize> = (0..top).filter(|&i| w.cover[i].live && w.cover[i].made && w.cover[i].surf == Surf::Crate).take(MAX_MADE).collect();
            o.u32(T_DOOR); o.u32(c.serial); o.u16(doors.len() as u16); o.u16(made.len() as u16);
            for d in &doors { o.u8(*d) }
            for &i in &made {
                let c = &w.cover[i];
                o.u16(i as u16); o.i16(qp(c.p.x)); o.i16(qp(c.p.y)); o.i16(q(c.hx, 1000.0)); o.i16(q(c.hy, 1000.0)); o.u8(0); o.u8(c.hp.clamp(0, 255) as u8);
            }
        }
        if o.n < SNAP_MAX { let peer = self.co.peer; self.net_send(peer, &o.b[..o.n]) }
    }

    /// The danger the guest cannot compute: the Gate's swarm near either of
    /// us, bombs and barrels. Bounded counts, small fixed rows, nothing raw.
    fn send_danger(&mut self) {
        let mut o = Out::new();
        {
            let (c, w) = (&self.co, &self.world);
            let near = |p: V2| (p - w.pl.p).len2() < 2025.0 || (p - w.mates[SLOT].p).len2() < 2025.0;
            let bugs: Vec<&crate::swarm::Bug> = if w.swarm.n > 0 { w.swarm.bugs.iter().filter(|b| b.live && near(b.p)).take(MAX_SENT_BUGS).collect() } else { Vec::new() };
            let bombs: Vec<&Bomb> = w.bombs.iter().filter(|b| b.live).take(MAX_BOMBS).collect();
            let bars: Vec<&Barrel> = w.barrels.iter().filter(|b| b.live).take(MAX_BARRELS).collect();
            o.u32(T_DNGR); o.u32(c.serial);
            o.u8(bugs.len() as u8); o.u8(bombs.len() as u8); o.u8(bars.len() as u8); o.u8(0);
            for b in &bugs { o.u8(b.kind); o.i16(qp(b.p.x)); o.i16(qp(b.p.y)) }
            // A bomb in the air: where it is, where it lands, how long it flies and how far along.
            for b in &bombs {
                o.i16(qp(b.p.x)); o.i16(qp(b.p.y)); o.u8(b.kind); o.u8(b.big as u8 | ((b.owner == OWN_ENEMY) as u8) << 1);
                o.i16(qp(b.target.x)); o.i16(qp(b.target.y));
                o.u8((b.time * 50.0).clamp(1.0, 255.0) as u8); o.u8((b.t * 50.0).clamp(0.0, 255.0) as u8); o.u8((b.r * 50.0).clamp(5.0, 255.0) as u8);
            }
            for b in &bars { o.i16(qp(b.p.x)); o.i16(qp(b.p.y)); o.u8((b.fuse * 10.0).clamp(0.0, 255.0) as u8) }
        }
        if o.n < SNAP_MAX { let peer = self.co.peer; self.net_send(peer, &o.b[..o.n]) }
    }

    /// What flies, lies or stands and hurts, for the guest's picture only: orbs,
    /// discs, rockets and shells, the mines that are known, the sentry guns.
    /// Nearest to either human first, bounded, small fixed rows, no raw state.
    /// Rows: orb p v flags | disc p v r banks | rocket p v z kind | mine p end
    /// flags | gun p face hp.
    fn send_hazards(&mut self) {
        let mut o = Out::new();
        let sent;
        {
            let (c, w) = (&self.co, &self.world);
            let (a, g) = (w.pl.p, w.mates[SLOT].p);
            let d2 = |p: V2| (p - a).len2().min((p - g).len2());
            let mut orbs: Vec<&Orb> = w.orbs.iter().filter(|x| x.live).collect();
            orbs.sort_by(|x, y| d2(x.p).total_cmp(&d2(y.p)));
            orbs.truncate(HZ_ORBS);
            let mut discs: Vec<&Disc> = w.discs.iter().filter(|x| x.live).collect();
            discs.sort_by(|x, y| d2(x.p).total_cmp(&d2(y.p)));
            discs.truncate(HZ_DISCS);
            let rockets: Vec<&crate::rocket::Rocket> = w.rockets.iter().filter(|x| x.live).take(HZ_ROCKETS).collect();
            let mines: Vec<&crate::recon::Mine> = w.recon.mines.iter().filter(|m| m.live && (m.own || m.known)).take(HZ_MINES).collect();
            let guns: Vec<&Mate> = w.mates[MAX_MATES..SLOTS].iter().filter(|m| m.live && m.kind == TURRET).take(HZ_GUNS).collect();
            let mut fires: Vec<&crate::light::Fire> = w.fires.iter().filter(|f| f.t > 0.0).collect();
            fires.sort_by(|x, y| d2(x.p).total_cmp(&d2(y.p)));
            fires.truncate(HZ_FIRES);
            // The portal and the objective are the team's: sent while there is one.
            // Nothing else to show: say so once, then keep quiet.
            let clouds = w.tactics.clouds.iter().filter(|c| c.live);
            let nc = clouds.clone().count();
            let any = nc > 0 || !(orbs.is_empty() && discs.is_empty() && rockets.is_empty() && mines.is_empty() && guns.is_empty() && fires.is_empty());
            if !any && !c.haz_sent && !w.portal.live { return }
            sent = any;
            o.u32(T_HAZD); o.u32(c.serial); o.u32(c.tick);
            o.u8(orbs.len() as u8); o.u8(discs.len() as u8); o.u8(rockets.len() as u8); o.u8(mines.len() as u8);
            o.u8(guns.len() as u8); o.u8(fires.len() as u8); o.u8(nc as u8); o.u8(0);
            let pt = &w.portal;
            o.u8(pt.state.min(2)); o.u8(pt.opened as u8 | (w.locked as u8) << 1 | (w.card as u8) << 2 | (pt.live as u8) << 3);
            o.u16((pt.k * 1000.0).clamp(0.0, 60000.0) as u16); o.u16((pt.hp * 10.0).clamp(0.0, 60000.0) as u16); o.u16((pt.max * 10.0).clamp(10.0, 60000.0) as u16);
            o.u8((pt.t * 10.0).clamp(0.0, 255.0) as u8); o.u8(pt.gear.min(2) as u8);
            for x in &orbs { o.i16(qp(x.p.x)); o.i16(qp(x.p.y)); o.i16(q(x.v.x, 50.0)); o.i16(q(x.v.y, 50.0)); o.u8(x.friendly as u8 | ((x.from != 0) as u8) << 1 | (x.arm.min(3)) << 2) }
            for x in &discs { o.i16(qp(x.p.x)); o.i16(qp(x.p.y)); o.i16(q(x.v.x, 50.0)); o.i16(q(x.v.y, 50.0)); o.u8((x.r * 100.0).clamp(5.0, 255.0) as u8); o.u8(x.banks.clamp(0, 255) as u8) }
            for x in &rockets { o.i16(qp(x.p.x)); o.i16(qp(x.p.y)); o.i16(q(x.v.x, 50.0)); o.i16(q(x.v.y, 50.0)); o.u8((x.z * 100.0).clamp(0.0, 255.0) as u8); o.u8(x.kind) }
            for x in &mines { o.i16(qp(x.p.x)); o.i16(qp(x.p.y)); o.i16(qp(x.end.x)); o.i16(qp(x.end.y)); o.u8(x.own as u8 | (x.fuse >= 0.0) as u8 * 2) }
            for x in &guns { o.i16(qp(x.p.x)); o.i16(qp(x.p.y)); o.i16(q(x.face, 1000.0)); o.u8(x.hp.clamp(1, 99) as u8) }
            for x in &fires { o.i16(qp(x.p.x)); o.i16(qp(x.p.y)); o.u8((x.t * 5.0).clamp(1.0, 255.0) as u8) }
            // Smoke occludes the guest's sight too. Only the host applies gas damage.
            for x in clouds {
                o.i16(qp(x.p.x)); o.i16(qp(x.p.y));
                o.i16(q(x.t, 100.0)); o.i16(q(x.size, 100.0)); o.i16(q(x.long, 100.0));
                o.u8((x.soot * 255.0).clamp(0.0, 255.0) as u8);
                o.u8(x.gas as u8 | (x.haze as u8) << 1);
            }
        }
        self.co.haz_sent = sent;
        if o.n < SNAP_MAX { let peer = self.co.peer; self.net_send(peer, &o.b[..o.n]) }
    }

    /// What the guest carries to throw, and the wait before the next: sent now and
    /// then, and at once when it changes. Only a copy, the stock is the host's to keep.
    fn send_kits(&mut self) {
        let r = self.world.remote;
        let mut o = Out::new();
        o.u32(T_KITS); o.u32(self.co.serial);
        for n in r.kit { o.u8(n.clamp(0, 255) as u8) }
        o.u8((r.lob_cd * 10.0).clamp(0.0, 255.0).ceil() as u8);
        o.u8(r.denied as u8);
        o.u16(self.co.tick as u16);
        self.world.remote.dirty = false;
        self.world.remote.denied = false;
        if o.n == KITS_LEN { let peer = self.co.peer; self.net_send(peer, &o.b[..o.n]) }
    }

    fn guest_kits(&mut self, b: &[u8]) {
        if b.len() != KITS_LEN { self.co.bad += 1; return }
        if rd32(b, 4) != self.co.built_serial { return }
        let tick = rd16(b, 14) as u32;
        if self.co.kits_tick.is_some_and(|t| ((tick as u16).wrapping_sub(t as u16) as i16) <= 0) { return }
        self.co.kits_tick = Some(tick);
        let w = &mut self.world;
        let n = |i: usize| (b[8 + i] as i32).min(9);
        (w.pl.nades, w.pl.flashes, w.pl.smokes, w.pl.mines) = (n(0), n(1), n(2), n(3));
        w.pl.lob_cd = b[12] as f32 / 10.0;
        // A throw that came to nothing: the same small click as the host's.
        if b[13] & 1 != 0 { let p = w.pl.p; w.emit(EV_EMPTY, p, 0.4, V2::ZERO, 1.0, 0.0) }
    }

    /// Presentation only, never damage or stock: the throws, the bangs and the
    /// breakage the guest cannot work out. At most sixteen a tick. Each is
    /// marked with what it is and where; the guest draws it from where they stand.
    fn send_fx(&mut self) {
        let w = &self.world;
        if w.ev_n == 0 { return }
        let want = |e: &Ev| match e.k {
            EV_BLAST | EV_BREACH | EV_BREAK | EV_GIB => true,
            EV_LOB => matches!(e.b as i32, 0 | 1 | 2 | 4),
            _ => false,
        };
        let mut o = Out::new();
        o.u32(T_FXEV); o.u32(self.co.serial); o.u32(self.co.tick);
        for e in w.ev[..w.ev_n].iter().filter(|e| want(e)).take(FX_MAX) {
            o.u8(e.k); o.u8(e.b.clamp(0.0, 40.0).round() as u8); o.u8((e.z * 50.0).clamp(0.0, 255.0) as u8); o.u8(0);
            o.i16(qp(e.p.x)); o.i16(qp(e.p.y)); o.i16(qp(e.n.x)); o.i16(qp(e.n.y)); o.i16(q(e.a, 100.0));
        }
        if o.n > 12 { let peer = self.co.peer; self.net_send(peer, &o.b[..o.n]) }
    }

    fn guest_fx(&mut self, b: &[u8]) {
        if b.len() < 12 + FX_ROW || b.len() > 12 + FX_MAX * FX_ROW || (b.len() - 12) % FX_ROW != 0 { self.co.bad += 1; return }
        if rd32(b, 4) != self.co.built_serial { return }
        let tick = rd32(b, 8);
        if self.co.fx_tick.is_some_and(|t| (tick.wrapping_sub(t) as i32) <= 0) { return }
        self.co.fx_tick = Some(tick);
        let w = &mut self.world;
        for row in b[12..].chunks_exact(FX_ROW) {
            let k = row[0];
            if !matches!(k, EV_BLAST | EV_LOB | EV_BREACH | EV_BREAK | EV_GIB) { continue }
            let (p, n) = (v2(pos(row, 4), pos(row, 6)), v2(pos(row, 8), pos(row, 10)));
            let (z, a, m) = (row[2] as f32 / 50.0, rdi(row, 12) as f32 / 100.0, row[1] as f32);
            w.emit(k, p, z, n, a, m);
            // A flash blinds by where the guest stands, faces and can see, as it does the host.
            if k == EV_BLAST && m == crate::tactics::BLAST_FLASH {
                let t = w.flash_blind(p, w.pl.p, w.pl.face, w.eye());
                w.pl.blind = w.pl.blind.max(t);
            }
        }
    }

    fn guest_hazards(&mut self, b: &[u8]) {
        if b.len() < HAZ_HEAD { self.co.bad += 1; return }
        if rd32(b, 4) != self.co.built_serial { return }
        let tick = rd32(b, 8);
        if self.co.haz_age < 8.0 && (tick.wrapping_sub(self.co.haz_tick) as i32) <= 0 { return }
        let n = [b[12] as usize, b[13] as usize, b[14] as usize, b[15] as usize, b[16] as usize];
        let cap = [HZ_ORBS, HZ_DISCS, HZ_ROCKETS, HZ_MINES, HZ_GUNS];
        let mut len = HAZ_HEAD;
        for i in 0..5 { if n[i] > cap[i] { self.co.bad += 1; return } len += n[i] * HZ_ROW[i] }
        let nf = b[17] as usize;
        if nf > HZ_FIRES { self.co.bad += 1; return }
        let nc = b[18] as usize;
        if nc > crate::tactics::MAX_CLOUDS { self.co.bad += 1; return }
        len += nf * HZ_FIRE_ROW + nc * HZ_CLOUD_ROW;
        if b.len() != len { self.co.bad += 1; return }
        self.co.haz_tick = tick;
        self.co.haz_age = 0.0;
        let v = |o: usize| v2(rdi(b, o) as f32 / 50.0, rdi(b, o + 2) as f32 / 50.0).clamp_len(60.0);
        let w = &mut self.world;
        // The portal and what stands between the team and it: the same for both.
        if b[21] & 8 != 0 && w.portal.live {
            let q = &mut w.portal;
            q.state = b[20].min(2);
            q.opened = b[21] & 1 != 0;
            q.k = rd16(b, 22) as f32 / 1000.0;
            q.hp = rd16(b, 24) as f32 / 10.0;
            q.max = (rd16(b, 26) as f32 / 10.0).max(1.0);
            q.t = b[28] as f32 / 10.0;
            q.gear = b[29].min(2) as u32;
            w.locked = b[21] & 2 != 0;
            w.card = b[21] & 4 != 0;
        }
        let mut o = HAZ_HEAD;
        for x in w.orbs.iter_mut() { x.live = false }
        for i in 0..n[0] {
            let f = b[o + 8];
            let x = &mut w.orbs[i];
            x.live = true; x.p = v2(pos(b, o), pos(b, o + 2)); x.v = v(o + 4); x.friendly = f & 1 != 0; x.from = (f >> 1 & 1) as u16; x.arm = f >> 2 & 3;
            x.z = 0.55; x.life = 1.0; x.r = 0.15;
            o += HZ_ROW[0];
        }
        for x in w.discs.iter_mut() { x.live = false }
        for i in 0..n[1] {
            let x = &mut w.discs[i];
            x.live = true; x.p = v2(pos(b, o), pos(b, o + 2)); x.v = v(o + 4); x.r = (b[o + 8] as f32 / 100.0).clamp(0.05, 1.5); x.banks = b[o + 9] as i32; x.life = 1.0;
            o += HZ_ROW[1];
        }
        for x in w.rockets.iter_mut() { x.live = false }
        for i in 0..n[2] {
            let x = &mut w.rockets[i];
            x.live = true; x.p = v2(pos(b, o), pos(b, o + 2)); x.v = v(o + 4); x.z = b[o + 8] as f32 / 100.0; x.vz = 0.0;
            x.kind = if b[o + 9] == crate::rocket::ROCKET || b[o + 9] < 4 { b[o + 9] } else { crate::rocket::ROCKET };
            o += HZ_ROW[2];
        }
        for x in w.recon.mines.iter_mut() { x.live = false }
        for i in 0..n[3] {
            let f = b[o + 8];
            let m = &mut w.recon.mines[i];
            m.live = true; m.known = true; m.p = v2(pos(b, o), pos(b, o + 2)); m.end = v2(pos(b, o + 4), pos(b, o + 6)); m.own = f & 1 != 0; m.fuse = if f & 2 != 0 { 0.5 } else { -1.0 };
            o += HZ_ROW[3];
        }
        for k in MAX_MATES..SLOTS { w.mates[k].live = false }
        for i in 0..n[4] {
            let p = v2(pos(b, o), pos(b, o + 2));
            w.mates[MAX_MATES + i] = Mate { live: true, kind: TURRET, p, way: p, post: p, face: rdi(b, o + 4) as f32 / 1000.0, hp: (b[o + 6] as i32).min(MATE_HP).max(1), ..MATE0 };
            o += HZ_ROW[4];
        }
        let mut fires = [(V2::ZERO, 0.0f32); HZ_FIRES];
        for i in 0..nf {
            fires[i] = (v2(pos(b, o), pos(b, o + 2)), b[o + 4] as f32 / 5.0);
            o += HZ_FIRE_ROW;
        }
        w.mirror_fires(&fires[..nf]);
        w.tactics.clouds.fill(crate::tactics::CLOUD0);
        for c in &mut w.tactics.clouds[..nc] {
            *c = crate::tactics::Cloud {
                live: true, p: v2(pos(b, o), pos(b, o + 2)),
                t: pos(b, o + 4).max(0.0), size: pos(b, o + 6).clamp(0.0, 20.0),
                long: pos(b, o + 8).max(0.1), soot: b[o + 10] as f32 / 255.0,
                gas: b[o + 11] & 1 != 0, haze: b[o + 11] & 2 != 0,
            };
            o += HZ_CLOUD_ROW;
        }
    }

    /// Between two `HAZD` the guest lets what flies go on a little, never long.
    fn guest_drift(&mut self, dt: f32) {
        self.co.haz_age = (self.co.haz_age + dt).min(9.0);
        self.co.dng_age = (self.co.dng_age + dt).min(9.0);
        let (age, dng, w) = (self.co.haz_age, self.co.dng_age, &mut self.world);
        // What was thrown goes on along its arc between two words: up and down from the
        // height it left a hand, over the time it takes. Long silence drops it.
        let g = w.tune[crate::tune::GRAVITY];
        for b in w.bombs.iter_mut().filter(|b| b.live) {
            if dng > 1.2 { b.live = false; continue }
            b.t = (b.t + dt).min(b.time);
            if b.t < b.time { b.p = b.p + b.v * dt }
            let z0 = if b.owner == OWN_ENEMY { 0.9 } else { 0.6 };
            b.z = (z0 + (0.5 * g * b.time - z0 / b.time) * b.t - 0.5 * g * b.t * b.t).max(0.0);
        }
        // Advance the same expanding, wind-driven volumes between hazard samples.
        // Never run step_tactics here (it also applies damage and spawns enemies).
        if age <= 0.25 && self.co.gstop == 0 {
            for i in 0..crate::tactics::MAX_CLOUDS {
                let mut cloud = w.tactics.clouds[i];
                if !cloud.live { continue }
                cloud.p += w.wind_at(cloud.p) * (dt * if cloud.haze { 1.0 } else { 0.15 });
                cloud.t += dt;
                cloud.live = cloud.t <= cloud.life();
                w.tactics.clouds[i] = cloud;
            }
        }
        // Dazzle wears off by itself on the guest's screen.
        w.pl.blind = (w.pl.blind - dt).max(0.0);
        w.pl.lob_cd = (w.pl.lob_cd - dt).max(0.0);
        // Silence for long (the host paused): what flies is not kept on the screen.
        if age > 1.5 {
            for x in w.orbs.iter_mut() { x.live = false }
            for x in w.discs.iter_mut() { x.live = false }
            for x in w.rockets.iter_mut() { x.live = false }
            return;
        }
        if age > 0.25 { return }
        for x in w.orbs.iter_mut().filter(|x| x.live) { x.p = x.p + x.v * dt }
        for x in w.discs.iter_mut().filter(|x| x.live) { x.p = x.p + x.v * dt }
        for x in w.rockets.iter_mut().filter(|x| x.live) { x.p = x.p + x.v * dt }
    }

    fn guest_danger(&mut self, b: &[u8]) {
        if b.len() < 12 { self.co.bad += 1; return }
        if rd32(b, 4) != self.co.built_serial { return }
        let (nb, nm, nr) = (b[8] as usize, b[9] as usize, b[10] as usize);
        if nb > MAX_SENT_BUGS || nm > MAX_BOMBS || nr > MAX_BARRELS || b.len() != 12 + nb * 5 + nm * BOMB_ROW + nr * 5 { self.co.bad += 1; return }
        self.co.dng_age = 0.0;
        let w = &mut self.world;
        let mut o = 12;
        w.swarm.end();
        for _ in 0..nb {
            let kind = if b[o] == crate::swarm::FAT { crate::swarm::FAT } else { crate::swarm::SMALL };
            w.swarm.add(v2(pos(b, o + 1), pos(b, o + 3)), kind, (o % 7) as f32 / 7.0);
            o += 5;
        }
        for x in w.bombs.iter_mut() { x.live = false }
        for i in 0..nm {
            let x = &mut w.bombs[i];
            // The flight goes on by itself between two words (`guest_drift`), to where it lands.
            let time = (b[o + 10] as f32 / 50.0).max(0.02);
            let t = (b[o + 11] as f32 / 50.0).min(time);
            x.live = true; x.p = v2(pos(b, o), pos(b, o + 2)); x.target = v2(pos(b, o + 6), pos(b, o + 8)); x.time = time; x.t = t;
            x.v = if t < time { (x.target - x.p) * (1.0 / (time - t).max(0.05)) } else { V2::ZERO };
            x.z = 0.3; x.vz = 0.0; x.kind = b[o + 4].min(8); x.big = b[o + 5] & 1 != 0;
            x.owner = if b[o + 5] & 2 != 0 { OWN_ENEMY } else { OWN_PLAYER };
            x.r = (b[o + 12] as f32 / 50.0).clamp(0.1, 6.0);
            o += BOMB_ROW;
        }
        for x in w.barrels.iter_mut() { x.live = false }
        for i in 0..nr {
            let x = &mut w.barrels[i];
            x.live = true; x.p = v2(pos(b, o), pos(b, o + 2)); x.v = V2::ZERO; x.fuse = b[o + 4] as f32 / 10.0;
            o += 5;
        }
    }

    fn host_snapshot(&mut self) {
        let mut o = Out::new();
        {
            let w = &self.world;
            let c = &self.co;
            o.u32(T_SNAP); o.u32(c.tick); o.u32(c.last_seq); o.u32(c.guest_in as u32);
            o.i32(w.target_hp()); o.i32(w.remote.owner); o.u32(w.remote.casualties); o.u32(w.remote.awards); o.u32(c.serial);
            o.fighter(w.pl.p, w.pl.face.angle(), w.pl.v, w.pl.hp, w.pl.alive as u16);
            let g = &w.mates[SLOT];
            o.fighter(g.p, g.face, g.v, g.hp, (g.live && g.down <= 0.0) as u16 | (g.down > 0.0) as u16 * 2);
            for k in 0..SLOT {
                let m = &w.mates[k];
                o.u8(m.live as u8); o.u8((m.kind & 31) | m.f.min(4) << 5); o.u8(m.hp.clamp(0, 99) as u8); o.u8((m.down > 0.0) as u8);
                o.i16(qp(m.p.x)); o.i16(qp(m.p.y)); o.i16(q(m.face, 1000.0));
            }
            let ne = w.en.iter().filter(|e| e.live).count().min(SEND_ENEMIES);
            let np = w.picks.iter().filter(|p| p.live).count();
            let ns = w.shots.iter().filter(|s| s.live).count();
            o.u8(ne as u8); o.u8(np as u8); o.u8(ns as u8); o.u8(0);
            for i in 0..COV { let mut by = 0u8; for j in 0..8 { let k = i * 8 + j; if k < MAX_COVER && w.cover[k].live { by |= 1 << j } } o.u8(by) }
            for e in w.en.iter().filter(|e| e.live).take(ne) {
                // How much they know, for the alarm the guest sees: 2 fighting, 1 hunting.
                let know = if e.info < crate::hunt::FIGHT { 2u8 } else if e.info < crate::hunt::FORGET { 1 } else { 0 };
                // Bits 5 and 6: the bunker's searchlight, a patrol's lantern (the guest draws the cone from them).
                let lit = match w.beam_of(e) { Some(_) if e.beat == crate::woods::BUNKER => 1u8, Some(_) => 2, None => 0 };
                o.u16(e.id); o.u8(e.kind); o.u8(e.foe as u8 | (e.elite as u8) << 1 | (e.down as u8) << 2 | know << 3 | lit << 5);
                o.i16(qp(e.p.x)); o.i16(qp(e.p.y)); o.u16(e.hp.clamp(0.0, 65000.0) as u16); o.i16(q(e.face, 1000.0));
            }
            for p in w.picks.iter().filter(|p| p.live).take(np) { o.u8(p.kind); o.u8(0); o.i16(qp(p.p.x)); o.i16(qp(p.p.y)) }
            for s in w.shots.iter().filter(|s| s.live).take(ns) { o.i16(qp(s.p.x)); o.i16(qp(s.p.y)); o.i16(q(s.v.x, 50.0)); o.i16(q(s.v.y, 50.0)) }
        }
        let peer = self.co.peer;
        if o.n < SNAP_MAX { self.net_send(peer, &o.b[..o.n]) }
    }

    // ---- guest: taking the host's word --------------------------------------

    /// The session as the host says it: builds the place again when the host did,
    /// and takes the mission's own state.
    fn guest_stat(&mut self, b: &[u8]) {
        if b.len() != STAT_LEN { self.co.bad += 1; return }
        let serial = rd32(b, 4);
        let (mode, base, flags, stop) = (b[16], b[17], b[18], b[19]);
        if mode > M_RUN || stop > PH_UP || serial == 0 { self.co.bad += 1; return }
        if !self.co.built || serial != self.co.built_serial {
            let seed = rd32(b, 8);
            // Only what makes the place: the same seed, the same mode, the same base.
            let held = if flags & 1 != 0 { Some((flags & 2 != 0, 0)) } else { None };
            self.build_mode(mode, seed, base as u32, held, None);
            self.world.remote.on = false;
            self.co.mode = mode;
            self.co.built = true;
            self.co.built_serial = serial;
            self.co.impact_tick = None;
            self.co.snap_tick = 0;
            self.co.acc = 0;
            self.co.map_ok = self.world.layout_hash() == rd32(b, 12);
            self.co.haz_age = 9.0;
            self.synth.playing = true;
            self.go(Screen::Play);
        }
        self.co.mode = mode;
        self.co.gmode = mode;
        self.co.gbase = base;
        self.co.gstop = stop;
        self.co.gchosen = flags & 4 != 0;
        self.co.stop = stop;
        for i in 0..24 { self.co.gvals[i] = rd32(b, 20 + i * 4) as i32 }
        self.co.ggear = [b[140], b[141], b[142], b[143]];
        self.co.gf = (self.co.gvals[5].clamp(0, TEAM as i32 - 1)) as u8;
        let w = &mut self.world;
        let s = b[116];
        for k in 0..3 { w.site.cut[k] = s >> k & 1 != 0 }
        (w.site.knows, w.site.got, w.site.won, w.site.lost) = (s >> 3 & 1 != 0, s >> 4 & 1 != 0, s >> 5 & 1 != 0, s >> 6 & 1 != 0);
        let st = &mut w.stand;
        if st.on {
            (st.act, st.clues, st.talk, st.line, st.read, st.squads) = (b[117].min(crate::stand::OVER), b[118] & 15, b[119], b[120], b[121], b[122]);
            let m = b[123];
            (st.glass, st.peace, st.again, st.south, st.entered) = ([m & 1 != 0, m & 2 != 0], m & 4 != 0, m & 8 != 0, m & 16 != 0, m & 32 != 0);
            st.engine = rdi(b, 124) as f32 / 10.0;
            st.parts = rdi(b, 126) as i32;
            st.t = rdi(b, 128) as f32 / 10.0;
            st.kept = rdi(b, 130) as i32;
            st.line_t = rdi(b, 132) as f32 / 10.0;
            st.read_t = rdi(b, 134) as f32 / 10.0;
        }
        w.cleared = b[123] >> 6 & 1 != 0;
        w.clear_t = rdi(b, 138) as f32 / 100.0;
        w.wave = rd16(b, 136) as u32;
    }

    fn guest_door(&mut self, b: &[u8]) {
        if b.len() < 12 { self.co.bad += 1; return }
        if rd32(b, 4) != self.co.built_serial { return }
        let (nd, nm) = (rd16(b, 8) as usize, rd16(b, 10) as usize);
        if nd > MAX_DOORS || nm > MAX_MADE || b.len() != 12 + nd + nm * 12 { self.co.bad += 1; return }
        let w = &mut self.world;
        let mut seen = 0;
        for i in 0..w.top.min(MAX_COVER) {
            if seen >= nd { break }
            if w.cover[i].door() {
                let v = b[12 + seen];
                seen += 1;
                let open = (v & 127) as f32 / 127.0;
                if (open - w.cover[i].open).abs() > 0.05 { let p = w.cover[i].p; w.relight(p) }
                w.cover[i].open = open;
                w.cover[i].locked = v & 128 != 0;
            }
        }
        let mut o = 12 + nd;
        for _ in 0..nm {
            let i = rd16(b, o) as usize;
            if i < MAX_COVER {
                w.cover[i] = Cover { live: true, p: v2(pos(b, o + 2), pos(b, o + 4)), hx: (rdi(b, o + 6) as f32 / 1000.0).clamp(0.05, 8.0), hy: (rdi(b, o + 8) as f32 / 1000.0).clamp(0.05, 8.0), h: LOW, surf: Surf::Crate, hp: b[o + 11] as i32, made: true, ..C0 };
                w.top = w.top.max(i + 1);
                self.co.grid_t = 0.0;
            }
            o += 12;
        }
    }

    fn guest_snap(&mut self, b: &[u8]) {
        if b.len() < HEAD + COV { self.co.bad += 1; return }
        if rd32(b, 32) != self.co.built_serial { return }
        let tick = rd32(b, 4);
        if self.co.acc > 0 && (tick.wrapping_sub(self.co.snap_tick) as i32) <= 0 { return }
        let (ne, np, ns) = (b[94] as usize, b[95] as usize, b[96] as usize);
        if ne > MAX_ENEMIES || np > MAX_PICKUPS || ns > MAX_SHOTS || b.len() != HEAD + COV + ne * 12 + np * 6 + ns * 8 { self.co.bad += 1; return }
        self.co.snap_tick = tick;
        self.co.acc += 1;
        let (hp0, hp1) = (rdi(b, 36 + 10).clamp(0, 99) as i32, rdi(b, 50 + 10).clamp(0, 99) as i32);
        let (f0, f1) = (rd16(b, 36 + 12), rd16(b, 50 + 12));
        let (p0, p1) = (v2(pos(b, 36), pos(b, 38)), v2(pos(b, 50), pos(b, 52)));
        self.co.gp = [p0, p1];
        // Hit feedback on the guest's own screen: their hit points went down.
        let hurt = self.co.acc > 1 && hp1 < self.co.ghp[1];
        self.co.ghp = [hp0, hp1];
        self.co.gtarget = rd32(b, 16) as i32;
        self.co.gowner = rd32(b, 20) as i32;
        self.co.gcas = rd32(b, 24);
        self.co.gawd = rd32(b, 28);
        let ranged = self.co.mode == M_RANGE;
        let (gf, hf) = (self.co.gf.min(TEAM as u8 - 1), (self.co.gvals[4].clamp(0, TEAM as i32 - 1)) as u8);
        let w = &mut self.world;
        // Me: the player of this screen, from the host's note of the guest.
        let gg = self.co.ggear;
        let arm = if ranged { RIFLE } else if gg[3] > 0 { (gg[3] as usize - 1).min(ARMS.len() - 1) } else { FIRST_TEAM[gf as usize].arm as usize };
        if hurt { w.emit(EV_HURT, p1, 0.6, V2::ZERO, 0.0, 0.0) }
        let pl = &mut w.pl;
        let reset = self.co.acc <= 1 || hp1 == 0 || (pl.p - p1).len2() > 1.44;
        if reset { pl.p = p1 }
        pl.face = from_angle(rdi(b, 54) as f32 / 1000.0);
        self.co.server_velocity = v2(rdi(b, 56) as f32 / 100.0, rdi(b, 58) as f32 / 100.0).clamp_len(20.0);
        if reset { pl.v = self.co.server_velocity }
        pl.max_hp = MATE_HP;
        pl.hp = hp1.min(MATE_HP);
        pl.alive = true;
        pl.inv = 0.0;
        pl.weapon = arm;
        pl.own |= 1 << arm;
        pl.mag = if !ranged && gg[3] > 0 { gg[0] as i32 } else { ARMS[arm].mag };
        pl.stash[arm] = pl.mag;
        if !ranged && gg[3] > 0 { pl.spare[arm] = gg[1] as i32 }
        if !ranged { w.site.me = gf }
        // The host, as a fighter beside me.
        let _ = f1;
        let prev = w.mates[SLOT].p;
        let display = if self.co.acc <= 1 || (prev - p0).len2() > 1.44 { p0 } else { prev };
        w.mates[SLOT] = Mate { live: true, kind: OTHER, remote: true, f: if ranged { 0 } else { hf }, p: display, way: p0, post: p0, face: rdi(b, 40) as f32 / 1000.0, v: v2(rdi(b, 42) as f32 / 100.0, rdi(b, 44) as f32 / 100.0).clamp_len(20.0), hp: hp0.min(MATE_HP).max(1), down: if f0 & 1 == 0 { 5.0 } else { 0.0 }, ..MATE0 };
        for k in 0..SLOT {
            let o = 64 + k * 10;
            let kind = b[o + 1] & 31;
            let f = (b[o + 1] >> 5).min(TEAM as u8 - 1);
            if b[o] == 0 || kind as usize >= KINDS { w.mates[k].live = false; continue }
            let p = v2(pos(b, o + 4), pos(b, o + 6));
            w.mates[k] = Mate { live: true, kind, f, p, way: p, post: p, face: rdi(b, o + 8) as f32 / 1000.0, hp: (b[o + 2] as i32).min(MATE_HP), down: if b[o + 3] != 0 { 5.0 } else { 0.0 }, ..MATE0 };
        }
        let mut dirty = false;
        for i in 0..MAX_COVER {
            if b[HEAD + i / 8] >> (i % 8) & 1 == 0 && w.cover[i].live { w.cover[i].live = false; dirty = true; let p = w.cover[i].p; w.relight(p) }
        }
        if dirty { self.co.grid_t = 0.0 }
        let mut o = HEAD + COV;
        // How fast each moves, from where it was at the last word: the scanner
        // only feels what moves.
        let age = self.co.snap_age.clamp(1.0 / 30.0, 0.6);
        self.co.snap_age = 0.0;
        let mut was = [None; MAX_ENEMIES];
        for (k, e) in w.en.iter().enumerate() { if e.live { was[k] = Some((e.id, e.p, e.vis, e.shown)) } }
        for e in w.en.iter_mut() { e.live = false }
        for i in 0..ne {
            let kind = b[o + 2];
            if (kind as usize) < KINDS {
                let s = &STATS[kind as usize];
                let fl = b[o + 3];
                let p = v2(pos(b, o + 4), pos(b, o + 6));
                let know = fl >> 3 & 3;
                let (info, role) = match know { 2 => (1.0, 0), 1 => (crate::hunt::FIGHT + 4.0, crate::squad::R_HUNT), _ => (crate::hunt::FORGET + 10.0, 0) };
                let beat = match fl >> 5 & 3 { 1 => crate::woods::BUNKER, 2 => 0, _ => E0.beat };
                let id = rd16(b, o);
                // Do not flash hidden enemies on each snapshot. Local sight fades
                // independently, even when the host reorders its list.
                let (v, vis, shown) = match was.iter().flatten().find(|x| x.0 == id).copied() {
                    Some((_, q, vis, shown)) if (p - q).len() < 6.0 =>
                        (((p - q) * (1.0 / age)).clamp_len(8.0), vis, shown),
                    _ => (V2::ZERO, 0.0, false),
                };
                w.en[i] = Enemy { v, live: true, beat, id: rd16(b, o), kind, foe: fl & 1 != 0, elite: fl & 2 != 0, down: fl & 4 != 0, p, face: rdi(b, o + 10) as f32 / 1000.0, hp: rd16(b, o + 8) as f32, max_hp: s.hp.max(rd16(b, o + 8) as f32), r: s.r, mass: s.mass, shown, vis, info, role, ..E0 };
            }
            o += 12;
        }
        for k in w.picks.iter_mut() { k.live = false }
        for i in 0..np {
            w.picks[i] = Pickup { live: true, p: v2(pos(b, o + 2), pos(b, o + 4)), t: 999.0, kind: b[o] };
            o += 6;
        }
        for s in w.shots.iter_mut() { s.live = false }
        for i in 0..ns {
            let p = v2(pos(b, o), pos(b, o + 2));
            w.shots[i] = Shot { live: true, p, v: v2(rdi(b, o + 4) as f32 / 50.0, rdi(b, o + 6) as f32 / 50.0).clamp_len(200.0), z: 0.55, life: 0.2, from: p, ..S0 };
            o += 8;
        }
    }

    // ---- every step ----------------------------------------------------------

    /// Packets and who is here. Runs whether or not the window has focus.
    pub fn coop_net(&mut self) {
        match self.co.role {
            1 => self.net_recv(),
            2 => {
                if self.input[19] == 0 {
                    if self.co.was_conn || self.co.assigned { self.co.lost = self.co.assigned; self.co.assigned = false; self.co.full = false; self.co.hello_t = 0; self.co.edges = 0; self.co.built = false; self.co.built_serial = 0 }
                    self.co.was_conn = false;
                    return;
                }
                self.co.was_conn = true;
                self.net_recv();
                if !self.co.assigned && !self.co.full {
                    if self.co.hello_t == 0 {
                        let mut o = Out::new();
                        o.u32(T_HELO);
                        self.net_send(0, &o.b[..o.n]);
                        self.co.hello_t = 30;
                    } else { self.co.hello_t -= 1 }
                }
            }
            _ => {}
        }
    }

    /// The window lost focus: the guest lets go of everything, once.
    pub fn coop_idle(&mut self) {
        if self.co.role == 1 {
            // The host's window is still: nobody keeps the speed they had, and the
            // guest's held keys are not carried across the pause.
            self.world.pl.v = V2::ZERO;
            let r = &mut self.world.remote;
            (r.mv, r.aim, r.fire, r.usev) = (V2::ZERO, V2::ZERO, false, false);
            if self.world.mates[SLOT].remote { self.world.mates[SLOT].v = V2::ZERO }
        }
        if self.co.role == 2 && self.co.assigned && !self.co.zeroed {
            self.co.zeroed = true;
            self.co.last = [0; 4];
            self.co.last_fire = false;
            self.co.last_use = false;
            self.co.edges = 0;
            self.send_cmd([0; 4], false, false, false, 0);
        }
    }

    fn send_cmd(&mut self, cur: [i16; 4], fire: bool, usev: bool, live: bool, edges: u32) {
        self.co.seq = self.co.seq.wrapping_add(1);
        let mut o = Out::new();
        o.u32(T_CMD1); o.u32(self.co.seq);
        o.u32(if fire { CB_FIRE } else { 0 } | if live { CB_LIVE } else { 0 } | if usev { CB_USE } else { 0 } | edges);
        for v in cur { o.i16(v) }
        self.net_send(0, &o.b[..o.n]);
    }

    /// The test keys, taken out of the way of the game: the edges of P, H and K
    /// for either seat, and L R T C Z for the host.
    #[cfg(coop_qa)]
    fn qa_keys(&mut self, raw: &mut Raw) -> (u32, u32) {
        let mut e = 0;
        if raw.hit(K_P) { e |= 4 }
        if raw.hit(K_H) { e |= 8 }
        if raw.hit(K_K) { e |= 16 }
        let mut h = 0;
        if self.co.role == 1 { for (i, k) in [K_L, K_R, K_T, K_C, K_Z, K_J].into_iter().enumerate() { if raw.hit(k) { h |= 1 << i } } }
        // The host's own test keys are the host's: the guest's Z, R, L, C and the rest
        // go through to the game like any other player's.
        let all = if self.co.role == 1 { K_P | K_H | K_K | K_L | K_R | K_T | K_C | K_Z | K_J } else { K_P | K_H | K_K };
        raw.keys &= !all;
        raw.pressed &= !all;
        (e, h)
    }
    #[cfg(not(coop_qa))]
    fn qa_keys(&mut self, _raw: &mut Raw) -> (u32, u32) { (0, 0) }
    #[cfg(coop_qa)]
    fn qa_apply(&mut self, seat: i32, e: u32) {
        let mode = self.co.mode;
        if e & 4 != 0 {
            match mode {
                M_RANGE => self.world.claim(seat),
                M_RUN => if self.co.stop == PH_UP { let i = self.co.offer.iter().position(|&k| k != 255).unwrap_or(0); self.co_pick(i) },
                _ => {
                    // Dialogue goes on with the first answer, the preparation is ready.
                    let (on, talk, act) = { let s = &self.world.stand; (s.on, s.talk, s.act) };
                    if on && talk > 0 { self.world.answer(0) } else if on && act == crate::stand::PREPARE { self.world.stand.t = self.world.stand.t.min(3.0) }
                }
            }
        }
        if e & 8 != 0 && self.co.stop == 0 {
            match mode {
                M_RANGE => self.world.hit_target(),
                // A phone line cut by whoever is at it: the real thing, for the next uncut box.
                M_COMPOUND => if let Some(k) = (0..self.world.boxes().len()).find(|&k| !self.world.site.cut[k]) { self.world.snip(k) },
                M_GATE => { self.co_build(seat, crate::mate::J_OWN_WALL); }
                _ => { let w = &mut self.world; if !w.cleared { w.cleared = true; w.clear_t = 1.2 } }
            }
        }
        if e & 16 != 0 { self.world.casualty(seat) }
    }
    /// The host's test keys: wipe, retry, restart, continue, resume.
    #[cfg(coop_qa)]
    fn qa_host(&mut self, h: u32) {
        if h & 32 != 0 && self.co.mode == M_GATE {
            let seed = self.co_seed();
            let held = Some((true, crate::stand::WALL_COST));
            self.build_mode(M_GATE, seed, 0, held, None);
            self.co_built(seed);
            self.record_ck(M_GATE, 0, seed, held);
        }
        if h & 1 != 0 && self.co.mode != M_RANGE {
            // Everybody down, through the ordinary way of falling.
            let down = if self.world.site.on { crate::site::FALLEN } else { BLEED };
            for k in 0..MAX_MATES { let m = &mut self.world.mates[k]; if m.live && m.kind != TURRET && m.down <= 0.0 { m.hp = 0; m.down = down; m.help = 0.0 } }
            self.world.pl.inv = 0.0;
            let n = self.world.pl.hp.max(1);
            self.world.hurt_player(n, V2::ZERO);
        }
        if h & 2 != 0 { self.co_retry() }
        if h & 4 != 0 { let m = self.co.mode; self.co_begin(m) }
        if h & 8 != 0 { self.co_continue() }
        if h & 16 != 0 { self.co_resume() }
    }

    /// The host's keys: the mode from the selector (1 compound, 2 gate, 3 run, 4 range)
    /// while the test ground is up, Tab for the selector from anywhere, 1 to 3 for an
    /// upgrade, Enter for another try.
    fn host_keys(&mut self, raw: &mut Raw) {
        let mut take = 0u64;
        if self.co.mode == M_RANGE {
            for (i, k) in [K_1, K_2, K_3, K_4].into_iter().enumerate() { if raw.hit(k) { take |= k; self.co_select(i); break } }
            take |= K_1 | K_2 | K_3 | K_4;
            // Tab from a chosen Range is the way back to the selector.
            if self.co.chosen && raw.hit(K_TAB) { self.co.chosen = false }
        } else if raw.hit(K_TAB) { self.co_begin(M_RANGE); self.co.chosen = false }
        if self.co.stop == PH_UP {
            for (i, k) in [K_1, K_2, K_3].into_iter().enumerate() { if raw.hit(k) { self.co_pick(i); break } }
            take |= K_1 | K_2 | K_3;
        }
        if self.co.stop == PH_LOSS && raw.hit(K_ENTER) { self.co_retry(); take |= K_ENTER }
        raw.keys &= !take;
        raw.pressed &= !take;
    }

    /// Before the ordinary play step: whether it is to run. The host's runs once
    /// the guest is here and the game is not between two things; the guest never
    /// runs it, it only asks and watches.
    pub fn coop_gate(&mut self, raw: &mut Raw, dt: f32) -> bool {
        match self.co.role {
            0 => true,
            1 => {
                self.co.zeroed = false;
                let (e, h) = self.qa_keys(raw);
                self.host_keys(raw);
                self.co.ntick = self.co.ntick.wrapping_add(1);
                if !self.co.guest_in { let _ = (e, h); return false }
                if self.co.ntick % 6 == 0 { self.send_stat() }
                if self.co.ntick % 12 == 3 { self.send_door() }
                if self.co.ntick % 6 == 4 { self.send_danger() }
                if self.co.ntick % 6 == 2 { self.send_hazards() }
                if self.co.ntick % 12 == 7 { self.send_kits() }
                #[cfg(coop_qa)]
                { self.qa_apply(0, e); self.qa_host(h); }
                let _ = (e, h);
                self.co.stop == 0
            }
            _ => {
                self.co.zeroed = false;
                let (e, _) = self.qa_keys(raw);
                self.co.edges |= e;
                self.guest_frame(raw, dt);
                false
            }
        }
    }

    // A hit can begin and end between two snapshots. Forward only presentation
    // events, never damage or inventory commands. Limit bursts to twelve per tick.
    fn send_impacts(&mut self) {
        let w = &self.world;
        if w.ev_n == 0 { return }
        let mut o = Out::new();
        o.u32(T_IMPACT); o.u32(self.co.serial); o.u32(self.co.tick);
        for e in w.ev[..w.ev_n].iter().filter(|e| matches!(e.k, EV_HIT | EV_KILL | EV_GUN | EV_SHOTGUN)).take(12) {
            o.u8(e.k); o.u8((e.z * 50.0).clamp(0.0, 255.0) as u8);
            o.i16(qp(e.p.x)); o.i16(qp(e.p.y));
            o.i16(q(e.n.x, 1000.0)); o.i16(q(e.n.y, 1000.0));
            o.i16(q(e.a, 10.0));
        }
        if o.n > 12 { self.net_send(self.co.peer, &o.b[..o.n]) }
    }

    fn guest_impacts(&mut self, b: &[u8]) {
        if b.len() < 24 || b.len() > 156 || b.len() % 12 != 0 { self.co.bad += 1; return }
        if rd32(b, 4) != self.co.built_serial { return }
        let tick = rd32(b, 8);
        if self.co.impact_tick.is_some_and(|t| (tick.wrapping_sub(t) as i32) <= 0) { return }
        self.co.impact_tick = Some(tick);
        let w = &mut self.world;
        for row in b[12..].chunks_exact(12) {
            if !matches!(row[0], EV_HIT | EV_KILL | EV_GUN | EV_SHOTGUN) { continue }
            let p = v2(pos(row, 2), pos(row, 4));
            if (p - w.pl.p).len2() > 4.0 && (!w.view[World::cell(p)] || !w.clear_air(w.pl.p, p)) { continue }
            let dir = v2(rdi(row, 6) as f32, rdi(row, 8) as f32).clamp_len(1000.0) * 0.001;
            let value = (rdi(row, 10) as f32 * 0.1).max(0.0);
            w.emit(row[0], p, row[1] as f32 / 50.0, dir, value, 0.0);
        }
    }

    /// After the host's step: count, and tell the guest.
    pub fn coop_post(&mut self) {
        self.world.track();
        if self.world.remote.on && self.world.remote.gear.init { self.co.carry = self.world.remote.gear }
        self.co.tick = self.co.tick.wrapping_add(1);
        if self.co.guest_in && self.co.tick % 2 == 0 { self.host_snapshot() }
        if self.co.guest_in { self.send_impacts(); self.send_fx() }
        // A throw was resolved, a box was taken or the range was filled: say so now.
        if self.co.guest_in && self.world.remote.dirty { self.send_kits() }
    }

    /// The guest's own screen: what they press becomes a request to the host.
    fn guest_frame(&mut self, raw: &Raw, dt: f32) {
        if !(self.co.assigned && self.co.built) { return }
        self.world.t += dt;
        self.co.snap_age += dt;
        // What the host's step moves on by itself, and a guest's screen needs:
        // the banner's clock, the rise of the walls, the light.
        self.world.wave_t += dt;
        self.world.rise = (self.world.rise + dt * 1.7).min(1.0);
        for c in self.world.cover[..self.world.top].iter_mut() { c.flash = (c.flash - dt).max(0.0) }
        self.world.glow(dt);
        self.guest_drift(dt);
        let me = self.world.pl.p;
        let g = self.gest.step(raw, dt, &self.world.tune);
        let k = |b: u64| raw.held(b) as i32 as f32;
        let mut mv = v2(raw.tmx, -raw.tmy);
        if mv.len2() < 0.002 { mv = v2(k(K_D) - k(K_A), k(K_S) - k(K_W)) }
        if g.mv.len2() > 0.0 { mv = g.mv }
        let go = if mv.len2() > 0.0 { self.view.dir(me, mv) * mv.len().min(1.0) } else { V2::ZERO };
        let (l, r, u, d) = self.shoot_keys();
        let ar = v2(k(r | K_RIGHT) - k(l | K_LEFT), k(d | K_DOWN) - k(u | K_UP));
        let touch = raw.flags & F_TOUCH != 0;
        let (mut aim, mut fire) = (V2::ZERO, false);
        if ar.len2() > 0.0 { aim = self.view.dir(me, ar); fire = true; self.pad = true }
        else if let (true, Some(d)) = (touch, g.gun) { aim = self.view.dir(me, d); fire = true }
        else if !touch {
            let d = self.view.ground(v2(raw.mx, raw.my), 0.45) - me;
            if d.len() > 0.2 { aim = d.norm() }
            fire = raw.btn & 1 != 0;
        }
        // V held, or the button, uses what is at hand; B, N and M build in the gate.
        let usev = raw.held(K_V) || self.co.use_on;
        if raw.hit(K_B) { self.co.edges |= CE_WALL }
        if raw.hit(K_N) { self.co.edges |= CE_GUN }
        if raw.hit(K_M) { self.co.edges |= CE_MINE }
        if raw.hit(K_R) { self.co.edges |= CE_RELOAD }
        if raw.hit(K_Q) { self.co.edges |= CE_SWAP }
        // Z picks what to throw, E throws it (hold to see where, let go to throw).
        if aim.len2() > 0.0 { self.co.aim_last = aim }
        self.guest_throws(raw, me, touch);
        let c = |v: f32| (v * 1000.0).clamp(-1000.0, 1000.0) as i16;
        let cur = [c(go.x), c(go.y), c(aim.x), c(aim.y)];
        self.co.snd = self.co.snd.wrapping_add(1);
        let edges = self.co.edges;
        let changed = cur != self.co.last || fire != self.co.last_fire || usev != self.co.last_use || edges != 0;
        let urgent = cur[..2] != self.co.last[..2] || fire != self.co.last_fire || usev != self.co.last_use || edges != 0;
        if (changed && (self.co.snd & 1 == 0 || urgent)) || self.co.idle_t > 20 {
            self.co.last = cur;
            self.co.last_fire = fire;
            self.co.last_use = usev;
            self.co.edges = 0;
            self.co.idle_t = 0;
            self.send_cmd(cur, fire, usev, true, edges);
        } else { self.co.idle_t += 1 }
        // Interpolate the host and predict only the guest rendering pose.
        // Never feed that pose back into combat, inventory or host simulation.
        if self.co.acc > 0 && self.co.stop == 0 && self.co.snap_age <= 0.12 {
            let w = &mut self.world;
            let age = self.co.snap_age.min(0.067);
            let host = &mut w.mates[SLOT];
            let h_target = self.co.gp[0] + host.v * age;
            host.p = host.p.lerp(h_target, 1.0 - decay(28.0, dt));
            if self.co.ghp[1] > 0 {
                let old = w.pl.p;
                let v = w.pl.v.lerp(go.clamp_len(1.0) * 5.4, 1.0 - decay(11.0, dt));
                let target = self.co.gp[1] + self.co.server_velocity * age;
                let mut next = (old + v * dt).lerp(target, 1.0 - decay(10.0, dt));
                next = target + (next - target).clamp_len(0.32);
                w.push_out(&mut next, 0.32, 0.0);
                w.pl.p = next;
                w.pl.v = v;
                if aim.len2() > 0.01 { w.pl.face = aim.norm() }
            }
        }
        // Keep the seen map and what stands in view up to date from here.
        self.co.grid_t -= dt;
        if self.co.grid_t <= 0.0 {
            self.co.grid_t = 0.067;
            self.world.rebuild_grid();
        }
        // Own sight on every ground: what stands in view, what is felt and heard.
        self.world.step_fog(dt);
        self.hover.calm = if fire { 0.0 } else { self.hover.calm + dt };
        self.step_finds(dt);
    }

    /// Z: the next throw (grenade, flash, smoke, mine). E: throw it at the point
    /// under the mouse (hold to see where it lands, let go to throw; a tap throws).
    /// On keys that aim, E throws six and a half metres along the aim; on touch the
    /// Throw button does, along where the right thumb last aimed. Not while a panel,
    /// the map or a menu has the keys, nor while the host has stopped the game.
    fn guest_throws(&mut self, raw: &Raw, me: V2, touch: bool) {
        let free = self.screen == Screen::Play && !self.panel && !self.map && self.menu.is_none() && self.co.gstop == 0;
        let ask = std::mem::take(&mut self.co.toss_req);
        // The guest has no big bomb: what a solo game left selected is not theirs.
        (self.big, self.lob_big) = (false, false);
        if !free { self.lob_at = None; return }
        let mut go = None;
        if raw.hit(K_Z) { self.next_toss() }
        if !touch {
            let spot = if self.pad { me + self.co.aim_last * 6.5 } else { self.view.ground(v2(raw.mx, raw.my), 0.0) };
            if raw.held(K_E) || raw.hit(K_E) { self.lob_at = Some(self.world.lob_target(spot)); self.co.lob_spot = spot }
            else if self.lob_at.take().is_some() { go = Some(self.co.lob_spot) }
        } else if self.lob_at.take().is_some() { go = None }
        if ask {
            let dir = if self.co.aim_last.len2() > 0.0 { self.co.aim_last } else { self.world.pl.face };
            go = Some(me + dir.norm() * 6.0);
        }
        if let Some(spot) = go { self.guest_toss(me, spot) }
    }

    fn next_toss(&mut self) {
        self.toss = (self.toss.min(3) + 1) % 4;
        let p = self.world.pl.p;
        self.world.emit(EV_EMPTY, p, 0.4, V2::ZERO, 0.0, 0.0);
    }

    /// Asks the host for one throw. Nothing is spent here: the host resolves it
    /// out of the guest's own stock, and tells what is left (`KITS`).
    fn guest_toss(&mut self, me: V2, spot: V2) {
        let i = (self.toss as usize).min(3);
        let w = &mut self.world;
        let left = [w.pl.nades, w.pl.flashes, w.pl.smokes, w.pl.mines][i];
        if left <= 0 || w.pl.lob_cd > 0.0 { w.emit(EV_EMPTY, me, 0.4, V2::ZERO, 1.0, 0.0); return }
        // The wait starts here too, so a double tap is one ask; the host's word corrects it.
        w.pl.lob_cd = w.lob_cooldown();
        self.co.tseq = self.co.tseq.wrapping_add(1);
        let mut o = Out::new();
        o.u32(T_THRW); o.u32(self.co.tseq); o.u8(i as u8); o.u8(0); o.u16(0);
        o.i16(qp(spot.x)); o.i16(qp(spot.y));
        self.net_send(0, &o.b[..o.n]);
    }

    // ---- what is shown ---------------------------------------------------------

    /// Words and buttons over the picture: who is missing, what is being played,
    /// how to choose, and what the keys are.
    pub fn coop_hud(&mut self, raw: &Raw) {
        if self.co.role == 0 { return }
        let (w, h) = (raw.w, raw.h);
        let u = (w.min(h * 1.7) / 900.0).clamp(0.85, 1.4);
        let host = self.co.role == 1;
        let (here, mode, stop) = if host { (self.co.guest_in, self.co.mode, self.co.stop) } else { (self.co.assigned, self.co.gmode, self.co.gstop) };
        let vals = if host { self.mode_vals() } else { self.co.gvals };
        let msg = match self.co.role {
            1 => if self.co.guest_in { "" } else if self.co.ever { "The other player left. Paused until they rejoin. Leave from the multiplayer panel to end the game." } else { "Waiting for a second player to join..." },
            _ => if self.co.full { "This game is full." } else if self.co.lost { "The host left the game." } else if !self.co.assigned || !self.co.built { "Joining the host..." } else { "" },
        };
        let white = crate::ui::c(0xffffff, 1.0);
        let tag = if host { "Co-op: host" } else { "Co-op: guest" };
        // A small team strip below the squad. Leave alarms, the Iris overlay,
        // the radar and the existing weapon strip unobstructed.
        let touch = raw.flags & F_TOUCH != 0;
        let mission_touch = touch && matches!(mode, M_COMPOUND | M_GATE);
        let top = if mission_touch && self.view.portrait() { 90.0 }
            else if mission_touch { 54.0 }
            else if h < 480.0 { 80.0 } else if w < 700.0 { 118.0 } else { 142.0 };
        let mut line = crate::Txt::new().s(tag);
        if mode == M_RUN { line = line.s("   Tries ").i(vals[11] as i64) }
        if mode == M_GATE { line = line.s("   Parts ").i(vals[9] as i64) }
        if mode == M_COMPOUND { line = line.s("   Lines cut ").i(vals[8] as i64) }
        let compact = mission_touch && !self.view.portrait() && w < 700.0;
        let strip = if mode == M_RANGE { 114.0 } else if compact { 118.0 } else { 186.0 };
        let px = if mode == M_RANGE { w * 0.5 - strip * 0.5 }
            else if mission_touch && !self.view.portrait() { if w >= 700.0 { 334.0 } else { 330.0 } }
            else { 10.0 };
        let mid = px + strip * 0.5;
        let fg = crate::ui::c(0x9fe8c8, 1.0);
        self.ui.rect(px, top - 4.0, strip, if mode == M_RANGE { 24.0 } else { 43.0 }, crate::ui::c(0x050e18, 0.88));
        self.ui.text(1, true, mid, top, if compact { 10.0 } else { 13.0 }, fg, line.str());
        if mode != M_RANGE {
            let team = crate::Txt::new().s("Standing ").i(vals[23] as i64).s("    Banked ").i(vals[14] as i64);
            self.ui.text(1, false, mid, top + 18.0, if compact { 10.0 } else { 12.0 }, white, team.str());
        }
        if self.co.role == 2 && self.co.built && !self.co.map_ok { self.ui.text(1, true, w * 0.5, h * 0.46, 13.0, crate::ui::c(0xff7a6a, 1.0), "Map differs from host") }
        let winner = if host { self.world.remote.owner } else { self.co.gowner };
        if mode == M_RANGE && winner >= 0 {
            let count = self.world.picks.iter().filter(|p| p.live).count();
            let text = crate::Txt::new().s(if winner == 0 { "Host" } else { "Guest" })
                .s(" took the pickup    ").i(count as i64).s(" left");
            self.ui.text(1, true, w * 0.5, h * 0.5 + 60.0, 14.0, crate::ui::c(0xffffff, 1.0), text.str());
        }
        let selecting = mode == M_RANGE && !(if host { self.co.chosen } else { self.co.gchosen });
        if selecting || (!here && !self.co.ever && !self.co.full && !self.co.lost) {
            let y = if !msg.is_empty() { h * 0.42 + 34.0 }
                else if host { top + 54.0 + 44.0 * u } else { h * 0.38 + 26.0 * u };
            self.ui.network_notice(w * 0.5, y, (w - 16.0).min(390.0));
        }
        if !msg.is_empty() { self.ui.text(1, true, (w * 0.5).round(), (h * 0.42).round(), 22.0, white, msg); return }
        if !here { return }
        let (bw, bh) = ((150.0 * u).min((w - 24.0) / 4.0), 44.0 * u);
        let cx = w * 0.5;
        if host {
            // The selector: on the test ground, and a way back from the rest.
            if mode == M_RANGE && !self.co.chosen {
                let x0 = (cx - bw * 2.0 - 12.0).max(6.0);
                for (i, name) in ["1 Compound", "2 Gate", "3 Normal run", "4 Range"].into_iter().enumerate() {
                    self.ui.button(B_MODE + i as u16, x0 + i as f32 * (bw + 8.0), top + 26.0, bw, bh, name, 15.0 * u, i == 3);
                }
                self.ui.text(1, false, cx, top + 26.0 + bh + 6.0, 12.0, crate::ui::c(0xc4d2de, 0.9), "Choose what to play, or keep to the test ground");
            } else if mission_touch {
                let x = if mode == M_GATE { 260.0 } else { 170.0 };
                self.ui.button(B_MENU, x, self.row_y, 54.0, 44.0, "Menu", 13.0, false);
            } else {
                self.ui.button(B_MENU, 10.0, top + 44.0, bw.max(98.0), bh.max(40.0), if raw.flags & F_TOUCH == 0 { "Menu (Tab)" } else { "Menu" }, 13.0 * u, false);
            }
            if stop == PH_LOSS {
                self.ui.rect(0.0, h * 0.30, w, h * 0.34, crate::ui::c(0x05080c, 0.72));
                let t = if mode == M_RUN && self.co.tries == 0 { "No tries left: the run is over" } else { "Everybody is down" };
                self.ui.text(1, true, cx, h * 0.33, 26.0 * u, white, t);
                let (y, n) = (h * 0.33 + 44.0 * u, 3.0);
                let x0 = cx - (bw * n + 16.0) * 0.5;
                if !(mode == M_RUN && self.co.tries == 0) { self.ui.button(B_RETRY, x0, y, bw, bh, "Try again", 15.0 * u, true) }
                self.ui.button(B_RESTART, x0 + bw + 8.0, y, bw, bh, "Start over", 15.0 * u, false);
                if self.co.ck.valid { self.ui.button(B_RESUME, x0 + (bw + 8.0) * 2.0, y, bw, bh, "Checkpoint", 15.0 * u, false) }
            } else if stop == PH_WIN {
                self.ui.rect(0.0, h * 0.30, w, h * 0.34, crate::ui::c(0x05080c, 0.72));
                self.ui.text(1, true, cx, h * 0.33, 26.0 * u, white, if mode == M_RUN { "All fifteen bases are won" } else { "Mission complete" });
                let y = h * 0.33 + 44.0 * u;
                let x0 = cx - (bw * 2.0 + 8.0) * 0.5;
                if mode == M_RUN { self.ui.button(B_CONTINUE, x0, y, bw, bh, "Go on", 15.0 * u, true) }
                self.ui.button(B_RESTART, x0 + if mode == M_RUN { bw + 8.0 } else { 0.0 }, y, bw, bh, "Start over", 15.0 * u, mode != M_RUN);
            } else if stop == PH_UP {
                self.ui.rect(0.0, h * 0.26, w, h * 0.44, crate::ui::c(0x05080c, 0.78));
                self.ui.text(1, true, cx, h * 0.28, 24.0 * u, white, "Base won: one upgrade for both");
                let cw = ((w - 40.0) / 3.0).min(260.0 * u);
                let x0 = cx - (cw * 3.0 + 16.0) * 0.5;
                for i in 0..3 {
                    let k = self.co.offer[i];
                    if k == 255 { continue }
                    let name = crate::perks::PERKS[(k as usize).min(crate::perks::N - 1)].name;
                    let label = crate::Txt::new().i(i as i64 + 1).s("  ").s(name);
                    self.ui.button(B_UP + i as u16, x0 + i as f32 * (cw + 8.0), h * 0.28 + 44.0 * u, cw, bh * 1.3, label.str(), 15.0 * u, i == 0);
                }
            }
            if vals[2] == PH_TALK && raw.flags & F_TOUCH == 0 { self.ui.text(1, false, cx, h * 0.5 + 80.0, 13.0, crate::ui::c(0xffd84d, 1.0), "Talk: you answer for both (1 to 3)") }
        } else {
            // The guest's own controls, always in view, for a finger as well as a key.
            if selecting {
                self.ui.text(1, true, cx, h * 0.38, (20.0 * u).min(w / 22.0), white, "The host is choosing what to play");
                return;
            }
            let b = (40.0 * u).max(44.0);
            let x = w - b - 10.0;
            let on = self.co.use_on;
            let by = if h < 480.0 { 130.0_f32.min(h - 203.0) } else if mission_touch && self.view.portrait() { 216.0 } else if w < 700.0 { 172.0 } else { 274.0_f32.min(h * 0.39) };
            self.ui.button(B_USE_BTN, x, by, b, b, if on { "Use*" } else { "Use" }, 14.0 * u, on);
            if mode != M_RANGE {
                self.ui.button(B_RELOAD_BTN, x - b - 6.0, by, b, b, "Rld", 13.0 * u, false);
                self.ui.button(B_SWAP_BTN, x - (b + 6.0) * 2.0, by, b, b, "Swap", 12.0 * u, false);
                let gg = self.co.ggear;
                if gg[3] > 0 {
                    let mut t = crate::Txt::new().s(ARMS[(gg[3] as usize - 1).min(ARMS.len() - 1)].name).s("  ").i(gg[0] as i64).s(" / ").i(gg[1] as i64);
                    if gg[2] > 0 { t = t.s("  reloading") } else if gg[0] == 0 { t = t.s("  empty") }
                    self.ui.rect(w - 202.0, by - 25.0, 192.0, 22.0, crate::ui::c(0x050e18, 0.88));
                    self.ui.text(1, false, w - 106.0, by - 22.0, 12.0, crate::ui::c(if gg[0] == 0 { 0xffa14d } else { 0xffffff }, 1.0), t.str());
                }
            }
            if mode == M_GATE {
                for (i, name) in ["Wall", "Gun", "Mine"].into_iter().enumerate() { self.ui.button(B_BUILD_BTN + i as u16, x - (b + 6.0) * (2 - i) as f32, by + b + 6.0, b, b, name, 12.0 * u, false) }
            }
            // Throws: a third row, so that nothing above is covered. Next and Throw for a
            // finger, and what is carried and picked for everyone.
            let ty = by + (b + 6.0) * if mode == M_GATE { 2.0 } else { 1.0 };
            let kit = { let p = &self.world.pl; [p.nades, p.flashes, p.smokes, p.mines] };
            let sel = (self.toss as usize).min(3);
            self.ui.button(B_TOSS_NEXT, x - b - 6.0, ty, b, b, "Next", 12.0 * u, false);
            self.ui.button(B_TOSS_GO, x, ty, b, b, "Throw", 12.0 * u, kit[sel] > 0 && self.world.pl.lob_cd <= 0.0);
            let sy = ty + b + 4.0;
            self.ui.rect(w - 232.0, sy, 222.0, 38.0, crate::ui::c(0x050e18, 0.88));
            let t1 = crate::Txt::new().s("Throw: ").s(KIT_NAMES[sel]).s(" x").i(kit[sel] as i64).s(if raw.flags & F_TOUCH != 0 { "" } else { "   Z next, E throw" });
            let t2 = crate::Txt::new().s("G ").i(kit[0] as i64).s("   F ").i(kit[1] as i64).s("   S ").i(kit[2] as i64).s("   M ").i(kit[3] as i64);
            self.ui.text(1, false, w - 121.0, sy + 3.0, 12.0, crate::ui::c(if kit[sel] == 0 { 0xffa14d } else { 0xffffff }, 1.0), t1.str());
            self.ui.text(1, false, w - 121.0, sy + 20.0, 12.0, crate::ui::c(0xc4d2de, 0.95), t2.str());
            let t = match stop { PH_LOSS => "Everybody is down: the host decides", PH_WIN => "Won: the host decides what comes next", PH_UP => "The host is choosing an upgrade", _ => if mode == M_RANGE && !self.co.gchosen { "The host is choosing what to play" } else if vals[2] == PH_TALK { "Talk: the host answers" } else { "" } };
            if !t.is_empty() { self.ui.text(1, true, cx, h * 0.38, (20.0 * u).min(w / 22.0), white, t) }
            if mode != M_RANGE && self.co.acc > 0 && self.co.ghp[1] == 0 && stop == 0 { self.ui.text(1, true, cx, h * 0.22, 16.0 * u, crate::ui::c(0xffa14d, 1.0), "You are down: wait to be helped") }
        }
    }

    /// The numbers the test harness reads, see `coop_state` and `mode_state`.
    #[cfg(coop_qa)]
    pub fn qa_update(&mut self) {
        let vals = match self.co.role { 1 => self.mode_vals(), 2 => {
            let mut v = self.co.gvals;
            v[20] = (self.co.assigned && self.co.built && self.input[19] != 0) as i32;
            v[21] = (self.co.lost || !self.co.assigned) as i32;
            v
        } _ => [0; 24] };
        unsafe { *(&raw mut QM) = vals }
        let c = &self.co;
        let w = &self.world;
        let f = |v: f32| (v * 100.0).round() as i32;
        let here = match c.role { 1 => c.guest_in, 2 => c.assigned && self.input[19] != 0, _ => false };
        let mut s = [0i32; 20];
        s[0] = c.role as i32;
        s[1] = match c.role { 1 => 0, 2 => 1, _ => -1 };
        s[2] = here as i32;
        s[3] = (c.role != 0 && !here) as i32;
        s[4] = if c.role == 2 { c.snap_tick as i32 } else { c.tick as i32 };
        if c.role == 2 {
            s[5..9].copy_from_slice(&[f(c.gp[0].x), f(c.gp[0].y), f(c.gp[1].x), f(c.gp[1].y)]);
            s[9] = c.ghp[0];
            s[10] = c.ghp[1];
            s[11] = c.gtarget;
            s[12] = c.gowner;
            s[18] = c.gcas as i32;
            s[19] = c.gawd as i32;
            s[15] = c.seq as i32;
            s[17] = c.acc as i32;
        } else {
            s[5..9].copy_from_slice(&[f(w.pl.p.x), f(w.pl.p.y), f(w.mates[SLOT].p.x), f(w.mates[SLOT].p.y)]);
            s[9] = w.pl.hp;
            s[10] = w.mates[SLOT].hp;
            s[11] = w.target_hp();
            s[12] = if c.role == 1 { w.remote.owner } else { -1 };
            s[15] = c.last_seq as i32;
            s[16] = c.rej as i32;
            s[18] = w.remote.casualties as i32;
            s[19] = w.remote.awards as i32;
        }
        s[13] = f(self.cam.x);
        s[14] = f(self.cam.y);
        unsafe { *(&raw mut QA) = s }
    }
}

#[cfg(coop_qa)]
static mut QA: [i32; 20] = [0; 20];
#[cfg(coop_qa)]
static mut QM: [i32; 24] = [0; 24];
/// Test builds only: 20 little-endian i32, updated on every step.
#[cfg(coop_qa)]
#[no_mangle]
pub extern "C" fn coop_state() -> u32 { (&raw mut QA) as usize as u32 }
/// Test builds only: 24 little-endian i32 about the mode being played, updated on
/// every step (host: as it is; guest: as the host last said, with its own
/// connection and pause words). Order: mode (0 range 1 compound 2 gate 3 run),
/// host tick, phase (0 active 1 preparation 2 loss 3 win 4 upgrade 5 dialogue),
/// base, host fighter, guest fighter, alive mask (bit 0 host, bits 1 to 4 the
/// four places of the squad, the guest's is bit 4), alarm, phone cuts, parts,
/// placements, tries, host gear, guest gear, balance, receipts, checkpoint serial,
/// retries, run completions, upgrades, guest connected, paused, seed, team up.
#[cfg(coop_qa)]
#[no_mangle]
pub extern "C" fn mode_state() -> u32 { (&raw mut QM) as usize as u32 }
