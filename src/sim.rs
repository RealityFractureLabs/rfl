// The simulation. It knows nothing about pixels, touches or sound: it takes a
// `Cmd` in world space, advances by substeps, and records `Ev` events that the
// presentation layers read. Units are metres and seconds, z is height.
use crate::knobs::*;
use crate::hack::*;
use crate::range::*;
use crate::recon::*;
use crate::rocket::*;
use crate::seek::*;
use crate::hunt::*;
use crate::level::*;
use crate::squad::*;
use crate::kit::*;
use crate::mate::*;
use crate::light::*;
use crate::math::*;
use crate::perks::*;
use crate::site::*;
use crate::wits::*;

use crate::tune::*;

/// The boss arena and the lab, and the piece of ground the camera shows.
pub const HALF_W: f32 = 12.5;
pub const HALF_H: f32 = 7.5;
/// The walking grid covers the largest level there can be, one cell a metre:
/// the compound is 51 m wide and 300 m long. A base uses the middle of it.
pub const GW: usize = 53;
pub const GH: usize = 303;
pub const EXT: f32 = 26.5;
/// The same downwards.
pub const EXY: f32 = 151.5;
/// A cell nobody can walk from.
pub const FAR: u16 = u16::MAX;
/// The compound's cover is looked up by bands across it, this many metres each.
const BAND: f32 = 8.0;
const BANDS: usize = 38;
const BAND_MOST: usize = 110;
pub const CELLS: usize = GW * GH;
pub const MAX_DISCS: usize = 40;
pub const MAX_BOMBS: usize = 24;
pub const MAX_ORBS: usize = 96;
pub const MAX_ENEMIES: usize = 72;
pub const MAX_COVER: usize = 760;
pub const MAX_SHOTS: usize = 72;
/// Rounds a warden's shield takes before the guard drops.
pub const SHIELD_ROUNDS: u8 = 12;
pub const MAX_BARRELS: usize = 10;
pub const MAX_BLASTS: usize = 32;
pub const MAX_PICKUPS: usize = 28;
pub const MAX_EVENTS: usize = 160;
pub const TRAIL: usize = 12;
/// How far anybody can see.
pub const SIGHT: f32 = 14.0;
pub const SUBSTEP: f32 = 1.0 / 120.0;
pub const FINAL_WAVE: u32 = 15;
pub const BASE_DISCS: i32 = 4;
pub const LOB_COOLDOWN: f32 = 3.0;
pub const BIG_COOLDOWN: f32 = 12.0;
/// How fast enemy bullets fly: close to the player's own.
pub const ENEMY_SHOT: f32 = 40.0;
pub const DASH_COOLDOWN: f32 = 1.0;
pub const DASH_TIME: f32 = 0.13;
pub const SHOT_SPEED: f32 = 52.0;
pub const SPRINT: f32 = 1.55;
/// Rounds fired standing up travel at this height, over a half wall.
pub const CHEST: f32 = 1.0;
/// Heights: low cover can be jumped onto, walls only with Spring Boots.
pub const LOW: f32 = 0.85;
pub const HIGH: f32 = 1.5;

// Event kinds.
pub const EV_SHOT: u8 = 1; // a = power
pub const EV_BANK: u8 = 2; // a = banks so far, n = surface normal
pub const EV_HIT: u8 = 3; // a = damage, b = banks
pub const EV_KILL: u8 = 4; // a = kind, b = banks
pub const EV_CLANG: u8 = 5; // shield deflect
pub const EV_BLAST: u8 = 6; // a = radius, b = owner
pub const EV_LOB: u8 = 7;
pub const EV_DASH: u8 = 8;
pub const EV_HURT: u8 = 9; // the player was hit
pub const EV_CATCH: u8 = 10;
pub const EV_FIZZLE: u8 = 11;
pub const EV_SPIT: u8 = 12;
pub const EV_SLAM: u8 = 13; // a = damage
pub const EV_ZAP: u8 = 14; // p -> n (end point)
pub const EV_BREAK: u8 = 15; // crate
pub const EV_SPAWN: u8 = 16;
pub const EV_WAVE: u8 = 17;
pub const EV_CLEAR: u8 = 18;
pub const EV_HEAL: u8 = 19;
pub const EV_FUSE: u8 = 20;
pub const EV_CHARGE: u8 = 21;
pub const EV_DEATH: u8 = 22;
pub const EV_EMPTY: u8 = 23;
pub const EV_BOUNCE: u8 = 24; // bomb bounce
pub const EV_SHATTER: u8 = 25;
pub const EV_REFLECT: u8 = 26; // enemy round turned
pub const EV_GUN: u8 = 27;
pub const EV_RICO: u8 = 28; // round meets a wall, a = 1 when it bounces on
pub const EV_JUMP: u8 = 29;
pub const EV_LAND: u8 = 30; // a = height landed on
pub const EV_RELOAD: u8 = 31; // a = 0 start, 1 done
pub const EV_LASER: u8 = 32; // p -> n
pub const EV_CHARGEUP: u8 = 33; // a laser gun warming up
pub const EV_SPOT: u8 = 34; // an enemy sees the player
pub const EV_SHOUT: u8 = 35; // a = kind, b = how far it carries
pub const EV_RADIO: u8 = 36; // a = 0 calling, 1 message through
pub const EV_PORTAL: u8 = 37; // a = 1 opened, 2 taken, 3 entered
pub const EV_WELD: u8 = 38;
pub const EV_SHOTGUN: u8 = 39;
pub const EV_SWAP: u8 = 40;
pub const EV_BREACH: u8 = 41; // a wall falls
pub const EV_BLOOD: u8 = 42; // a = kind, b = damage
pub const EV_DRIP: u8 = 43; // a = kind
pub const EV_DOOR: u8 = 44; // a = 0 slides, 1 struck, 2 broken down, b = steel; from 10 on the computer, see hack.rs
pub const EV_ORDER: u8 = 45; // cover me, a = kind
pub const EV_GROWL: u8 = 46; // a commando sets out
pub const EV_GEAR: u8 = 47; // a = 0 a crate comes through, 1 it is opened
pub const EV_MEND: u8 = 48;
pub const EV_CHANT: u8 = 49;
pub const EV_BEAST: u8 = 50; // a = kind
pub const EV_DUCK: u8 = 51; // a round goes over a ducked head
pub const EV_GRAZE: u8 = 52; // a ricochet nicks the player
pub const EV_KNIFE: u8 = 53; // a = 0 swing, 1 a quiet kill, 2 a beast fended off
pub const EV_TURN: u8 = 54; // a = kind of the new follower
pub const EV_FOCUS: u8 = 55; // the crosshair is as sharp as it gets
pub const EV_PING: u8 = 56; // motion scanner, a = how close, 0 to 1
pub const EV_PICK: u8 = 57; // a = what was picked up
pub const EV_TREAD: u8 = 63; // the player's own foot, a = speed over a walk, b = 1 a breath for want of air
pub const EV_STEP: u8 = 59; // a footstep out of sight, a = how near, b = 1 for a heavy one
pub const EV_SENSE: u8 = 60; // the feeling that somebody is behind
pub const EV_LOCK: u8 = 61; // the disc has a target, a = how many before it
pub const EV_SEEK: u8 = 62; // the disc: a = 0 away, 1 hits, 2 back, 3 charged
pub const EV_SWARM: u8 = 64; // small creatures: a = how many near, 0 to 1, b = 0 on the move, 1 at the machine, 2 at wood
pub const EV_GIB: u8 = 90; // torn apart, a = kind, 99 for the player
pub const EV_COUGH: u8 = 93; // somebody in the smoke of a fire
pub const EV_DING: u8 = 92; // one of the squad was picked or placed, a = which
pub const EV_HEAT: u8 = 91; // the laser gun is getting too hot, a = how much, from 0
pub const EV_MATE: u8 = 58; // follower: a = 0 follow, 1 hold, 2 down, 3 up again

#[derive(Clone, Copy, Default)]
pub struct Ev { pub k: u8, pub p: V2, pub z: f32, pub n: V2, pub a: f32, pub b: f32 }

// Tactical states, shared by every enemy that fights from cover.
pub const T_PICK: u8 = 0;
pub const T_MOVE: u8 = 1;
pub const T_HIDE: u8 = 2;
pub const T_OUT: u8 = 3;
pub const T_AIM: u8 = 4;
pub const T_FIRE: u8 = 5;
pub const T_RUN: u8 = 6;
pub const T_SEEK: u8 = 7;
pub const T_HURT: u8 = 8;
pub const T_FETCH: u8 = 9;
// The charger's own states, kept clear of the tactical ones.
/// Creeping up on the player, and the knife coming out.
pub const T_SNEAK: u8 = 15;
pub const T_STAB: u8 = 16;
/// Hands up.
pub const T_GIVE: u8 = 17;
pub const C_TELL: u8 = 11;
pub const C_RAM: u8 = 12;
pub const C_DAZE: u8 = 13;

// Damage sources.
pub const S_DISC: u8 = 0;
pub const S_BLAST: u8 = 1;
pub const S_SLAM: u8 = 2;
pub const S_ZAP: u8 = 3;
pub const S_DASH: u8 = 4;
pub const S_ORB: u8 = 5;
pub const S_GUN: u8 = 6;
pub const S_KNIFE: u8 = 7;

pub const OWN_PLAYER: u8 = 0;
pub const OWN_ENEMY: u8 = 1;
pub const OWN_BARREL: u8 = 2;

/// What hit the player: a round, one off a wall, a blast, claws, a laser, a knife.
pub const BY_SHOT: u8 = 0;
pub const BY_WALL: u8 = 1;
pub const BY_BLAST: u8 = 2;
pub const BY_TOUCH: u8 = 3;
pub const BY_LASER: u8 = 4;
pub const BY_KNIFE: u8 = 5;
pub const BY_FIRE: u8 = 6;
pub const BY_GAS: u8 = 7;
pub const BY_SMOKE: u8 = 12;
pub const DRIFTER: u8 = 0;
pub const SPITTER: u8 = 1;
pub const CHARGER: u8 = 2;
pub const SPLITTER: u8 = 3;
pub const WARDEN: u8 = 4;
pub const MORTAR: u8 = 5;
pub const MITE: u8 = 6;
pub const BOSS: u8 = 7;
pub const DUMMY: u8 = 8;
pub const ENGINEER: u8 = 9;
pub const GUARD: u8 = 10;
pub const MEDIC: u8 = 11;
pub const PRIEST: u8 = 12;
// What comes through the portal, and what is bolted down beside it.
pub const HOUND: u8 = 13;
pub const IMP: u8 = 14;
pub const DEMON: u8 = 15;
pub const TURRET: u8 = 16;
pub const KINDS: usize = 17;
pub fn beast(kind: u8) -> bool { matches!(kind, MITE | HOUND | IMP | DEMON) }
/// People get hurt, bleed, talk and are afraid.
pub fn human(kind: u8) -> bool { !beast(kind) && !matches!(kind, BOSS | DUMMY | TURRET) }

pub struct Stats { pub hp: f32, pub r: f32, pub mass: f32, pub speed: f32, pub score: u32, pub cost: f32, pub from: u32 }
const fn st(hp: f32, r: f32, mass: f32, speed: f32, score: u32, cost: f32, from: u32) -> Stats {
    Stats { hp, r, mass, speed, score, cost, from }
}
pub const STATS: [Stats; KINDS] = [
    st(18.0, 0.43, 1.0, 3.6, 10, 1.0, 1),
    st(24.0, 0.46, 1.1, 3.4, 25, 2.2, 4),
    st(46.0, 0.56, 2.4, 3.0, 30, 2.8, 5),
    st(36.0, 0.55, 1.7, 3.0, 25, 2.6, 6),
    st(54.0, 0.60, 3.0, 1.9, 40, 3.6, 7),
    st(26.0, 0.50, 1.6, 2.8, 35, 2.2, 2),
    st(7.0, 0.32, 0.5, 4.3, 5, 0.5, 99),
    st(880.0, 1.45, 14.0, 2.1, 500, 0.0, 99),
    st(60.0, 0.60, 1.6, 0.0, 0, 0.0, 99),
    st(20.0, 0.42, 1.0, 3.0, 40, 0.0, 99),
    st(38.0, 0.47, 1.4, 3.4, 45, 0.0, 99),
    st(24.0, 0.42, 1.0, 3.7, 30, 0.0, 99),
    st(44.0, 0.45, 1.2, 2.4, 50, 0.0, 99),
    st(15.0, 0.42, 0.9, 5.4, 15, 0.0, 99),
    st(20.0, 0.42, 0.8, 3.2, 25, 0.0, 99),
    st(80.0, 0.62, 4.0, 2.9, 60, 0.0, 99),
    st(70.0, 0.50, 40.0, 0.0, 60, 0.0, 99),
];

/// What the player carries. Recoil is speed in metres a second, thrown at the
/// shooter for every shot.
pub struct Arm { pub name: &'static str, pub dmg: f32, pub gap: f32, pub mag: i32, pub reload: f32, pub recoil: f32, pub spread: f32, pub pellets: usize, pub noise: f32, pub from: u32 }
const fn arm(name: &'static str, dmg: f32, gap: f32, mag: i32, reload: f32, recoil: f32, spread: f32, pellets: usize, noise: f32, from: u32) -> Arm {
    Arm { name, dmg, gap, mag, reload, recoil, spread, pellets, noise, from }
}
pub const PISTOL: usize = 0;
/// How a way is looked for: `route_by`.
pub const WAY_ANY: u8 = 0;
const WAY_UNSEEN: u8 = 1;
const WAY_NO_HALL: u8 = 2;
/// Fences do not count: they will be climbed or cut.
pub const WAY_OVER: u8 = 3;
pub const MAGNUM: usize = 1;
pub const RIFLE: usize = 2;
pub const HEAVY_GUN: usize = 3;
pub const SHOTGUN: usize = 4;
/// A beam that goes through everybody in line. No bullet, no drop.
pub const LASER_GUN: usize = 5;
/// One rocket at a time. It opens brick and steel.
pub const BAZOOKA: usize = 6;
/// The three that only the compound and the test ground have.
pub const MINIGUN: usize = 7;
pub const SWORD: usize = 8;
/// All but silent, and it reaches as far as the eye.
pub const SNIPER: usize = 9;
/// Weapons that a normal run knows and the save keeps.
pub const KEPT: usize = 7;
/// Four kinds of shells: picking it again changes them. A run keeps it too.
pub const LAUNCHER: usize = 10;
pub fn kept(weapon: usize) -> bool { weapon < KEPT || weapon == LAUNCHER }
pub const OWNABLE: u16 = 127 | 1 << LAUNCHER;
/// `Cmd::pick` for the next weapon.
pub const NEXT: u8 = 99;
pub const ARMS: [Arm; 11] = [
    arm("Pistol", 18.0, 0.21, 14, 0.85, 1.7, 0.5, 1, 7.0, 1),
    arm("Magnum", 66.0, 0.52, 6, 1.45, 9.5, 0.3, 1, 10.0, 3),
    arm("Machine gun", 12.0, 0.1, 30, 1.15, 1.5, 1.0, 1, 8.0, 2),
    arm("Heavy gun", 17.0, 0.125, 70, 2.3, 3.4, 1.5, 1, 11.0, 4),
    arm("Shotgun", 13.0, 0.62, 6, 1.4, 13.0, 0.0, 8, 11.0, 1),
    arm("Laser gun", 20.0, 0.07, 36, 1.7, 0.35, 0.7, 1, 6.0, 2),
    arm("Bazooka", 95.0, 0.9, 1, 2.3, 15.0, 0.25, 1, 22.0, 6),
    arm("Minigun", 13.0, 0.045, 200, 3.4, 3.0, 1.7, 1, 14.0, 99),
    arm("Sword", 90.0, 0.4, 1, 0.3, 0.0, 0.0, 1, 0.0, 99),
    arm("Sniper rifle", 130.0, 1.3, 5, 2.2, 4.0, 0.9, 1, 2.5, 99),
    arm("Grenade launcher", 42.0, 0.62, 6, 2.6, 6.5, 0.3, 1, 9.0, 4),
];

/// One frame of intent, already in world space.
#[derive(Clone, Copy, Default)]
pub struct Cmd {
    pub mv: V2,
    pub aim: V2,
    pub fire: bool,
    /// The seeker disc, while the key is down: letting go throws it.
    pub seek: bool,
    pub power: f32,
    /// Extra aim assist in degrees (keyboard aiming has eight directions).
    pub assist: f32,
    pub lob: Option<V2>,
    /// The big bomb.
    pub big: Option<V2>,
    /// Weapon to change to: from 1 by place, or `NEXT`.
    pub pick: u8,
    pub dash: Option<V2>,
    /// Machine gun, held.
    pub gun: bool,
    pub reload: bool,
    /// Empty stays empty until `reload`: for whoever has a key for it.
    pub by_hand: bool,
    pub jump: bool,
    pub sprint: bool,
    /// What `lob` throws: a grenade, a flash or smoke.
    pub kind: u8,
    /// Down one step, or up again, and whether the player has a key for it.
    pub stance: bool,
    pub manual: bool,
    /// Knife, while the key is down: a tap stabs, holding turns.
    pub knife: bool,
    /// Aimed with keys: assisted, but never dead on.
    pub rough: bool,
    /// Where the follower should go and stay. On the player: come back.
    pub order: Option<V2>,
    /// A barricade is to stand the other way.
    /// The way something to build should face, nothing for a sensible one.
    pub dir: V2,
    /// Who the order is for, a bit each, and what it is: `J_GO` and the others.
    pub who: u8, pub job: u8, pub foe: u16,
}

#[derive(Clone, Copy)]
pub struct Player {
    pub p: V2, pub v: V2, pub r: f32, pub hp: i32, pub max_hp: i32, pub inv: f32,
    pub face: V2, pub dash_t: f32, pub dash_cd: f32, pub dash_dir: V2, pub dash_hit: bool,
    pub ammo: i32, pub pending: i32, pub reload: f32, pub fire_cd: f32, pub fire_buf: f32,
    pub buf_dir: V2, pub buf_power: f32, pub lob_cd: f32, pub flow: f32, pub flow_hold: f32,
    pub alive: bool, pub siphon: i32,
    pub z: f32, pub vz: f32, pub jump_buf: f32, pub ground: f32, pub sprint: bool,
    pub mag: i32, pub mag_t: f32, pub gun_cd: f32, pub spray: f32, pub quiet: f32,
    pub weapon: usize, pub stash: [i32; ARMS.len()], pub round: u8, pub big_cd: f32,
    /// Seconds the feet keep sliding after a heavy shot, whether the player is
    /// down behind a half wall, and how long since the last shot.
    pub slide: f32, pub duck: bool, pub up_t: f32,
    /// Standing, crouched or prone, whether a key decides that, and the time
    /// to the next scrape of a crate being pushed.
    /// Seconds until the eyes work again.
    pub blind: f32,
    pub stance: u8, pub manual: bool, pub low_key: bool, pub push_t: f32,
    /// How sharp the aim is, 0 to 1, on whom, and the direction it is held in.
    pub focus: f32, pub mark: u16, pub held: V2,
    /// Weapons found (bits), rounds beyond the magazine, and what else is carried.
    pub own: u16, pub spare: [i32; ARMS.len()], pub nades: i32, pub flashes: i32, pub smokes: i32, pub mines: i32, pub wires: i32, pub bigs: i32, pub turners: i32,
    /// Nicks from ricochets add up to a hit.
    pub graze: f32,
    pub knife_cd: f32, pub knife_t: f32, pub knife_auto: f32, pub knife_on: bool, pub hold_t: f32,
    /// Breath, 1 rested to 0 spent, whether it has to come back first, how long
    /// since the last sprint, and how far the legs have come: a step per half.
    pub breath: f32, pub winded: bool, pub rest_t: f32, pub walk: f32,
    /// How fast the barrels turn, 0 to 1, and an engineer's material: `site`.
    pub spin: f32, pub planks: u8, pub guns: u8,
    /// On the test ground the Hunter core can be tried without having it.
    /// The laser gun: how hot it is, and the time to its next beep, beams left
    /// of this burst, those marked and the beams on the way to them: `strain`.
    /// Seconds left on the back, which weapons are jammed (bits), how long
    /// until that is cleared, and how worn each is: `heft`.
    pub fall_t: f32, pub jam: u16, pub jam_t: f32, pub wear: [f32; ARMS.len()],
    pub trial: bool, pub heat: f32, pub beep: f32, pub salvo: u8, pub volley: u8, pub lock_n: u8, pub lock_t: f32, pub locks: [u16; crate::strain::MOST_LOCKS],
}
/// A bullet. It dies on walls, except that a glancing hit skips off once.
#[derive(Clone, Copy)]
pub struct Shot { pub live: bool, pub p: V2, pub v: V2, pub z: f32, pub vz: f32, pub life: f32, pub left: i32, pub banks: i32, pub dmg: f32, pub from: V2, pub sure: bool, pub head: bool,
    /// What the weapon it came from has built in, see `forge`.
    pub core: u8,
    /// What it does to a door.
    pub door: f32 }
#[derive(Clone, Copy)]
pub struct Disc {
    pub live: bool, pub p: V2, pub v: V2, pub r: f32, pub life: f32, pub age: f32, pub banks: i32, pub left: i32,
    pub dmg: f32, pub child: bool, pub last: u16, pub last_t: f32, pub trail: [V2; TRAIL], pub trail_t: f32, pub split: bool,
}
#[derive(Clone, Copy)]
pub struct Bomb {
    pub live: bool, pub p: V2, pub v: V2, pub z: f32, pub vz: f32, pub r: f32, pub dmg: f32, pub owner: u8,
    pub big: bool, pub skips: u8, pub cluster: bool, pub target: V2, pub t: f32, pub time: f32,
    /// Grenade, flash, smoke or gas: `tactics`.
    pub kind: u8,
}
#[derive(Clone, Copy)]
pub struct Orb { pub live: bool, pub p: V2, pub v: V2, pub life: f32, pub friendly: bool, pub r: f32, pub from: u16, pub z: f32, pub arm: u8, pub side: u8, pub banked: bool, pub over: bool }
#[derive(Clone, Copy)]
pub struct Enemy {
    pub live: bool, pub id: u16, pub kind: u8, pub elite: bool,
    /// A robot, or a chief with a name: `chief.rs`.
    pub rank: u8,
    /// Whose side it is on, and whether that side is against the team: `side`.
    pub side: u8, pub foe: bool,
    /// Whom it is after when that is neither the player nor a follower,
    /// seconds until it looks round again, and until its next bite.
    pub rival: u16, pub look_t: f32, pub bite: f32,
    pub p: V2, pub v: V2, pub z: f32, pub vz: f32,
    pub r: f32, pub mass: f32, pub hp: f32, pub max_hp: f32, pub face: f32, pub state: u8, pub t: f32, pub cd: f32,
    pub chill: f32, pub stun: f32, pub kb: f32, pub flash: f32, pub spawn: f32, pub aim: V2, pub wob: f32, pub n: u8,
    /// Fear rises with near misses and losses; past `nerve` the enemy breaks for cover.
    pub fear: f32, pub nerve: f32, pub goal: V2, pub peek: V2, pub way: V2, pub way_t: f32, pub burst: u8,
    /// What it knows: seconds since it last saw the player, where that was,
    /// how close it is to noticing, and word on its way in or out.
    pub info: f32, pub last: V2, pub spot: f32, pub ear_t: f32, pub ear_p: V2, pub ear_by: u8,
    pub radio: bool, pub msg_t: f32, pub told: f32, pub told_r: f32,
    /// Orders: a role and a bearing round the player. `blind` fire is aimed at
    /// where the player was, to keep them down.
    pub role: u8, pub slot: f32, pub blind: bool,
    /// Wounded and on the way to help, whether help was had, and the better gun.
    pub wound: bool, pub mended: bool, pub arm: u8, pub drip: f32,
    /// How plainly the player sees it, 0 to 1, and whether it is after the
    /// follower instead of the player.
    pub vis: f32, pub shown: bool, pub prey: bool,
    /// Where the player last knew it to be: how fresh, where, going where.
    pub mist: f32, pub mist_p: V2, pub mist_v: V2, pub mist_r: f32,
    /// Guards a room: patrols round this place.
    pub post: Option<V2>,
    /// How far its legs have come.
    pub walk: f32,
    /// Its part in a plan that was called out: `plan_attack`.
    pub task: u8,
    /// The round it walks, and the next stop on it: `watch`.
    pub beat: u8, pub leg: u8,
    /// How far it sees, as a factor: lookouts further.
    pub far: f32,
    /// A scout has seen this one: on the map for good.
    pub tag: bool,
    /// Too badly hurt to walk, held by somebody who drags it, and seconds until
    /// its next grenade.
    pub down: bool, pub held: f32, pub nade: f32,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Surf { Wood, Brick, Block, Tall, Crate, Bumper, Wall, Door, Steel, Desk, Bed, Shelf, Gear, Window, Fence, Rock, Tree, Truck }
#[derive(Clone, Copy)]
pub struct Cover {
    pub live: bool, pub p: V2, pub hx: f32, pub hy: f32, pub round: bool, pub h: f32, pub surf: Surf, pub hp: i32, pub flash: f32,
    /// Doors only: 0 shut, 1 slid aside. A locked one knows its people, and
    /// the player only with the key card.
    pub open: f32, pub locked: bool,
    /// The player has seen this side of it, sees it now, and how far it has
    /// turned from a memory into the real thing.
    pub known: bool, pub sight: bool, pub look: f32,
    /// Built by somebody of the team: stakes on it, and it can be mended.
    pub made: bool,
}
impl Cover {
    pub fn door(&self) -> bool { matches!(self.surf, Surf::Door | Surf::Steel) }
    /// Too high to look or climb over, and part of the building.
    pub fn wall(&self) -> bool { matches!(self.surf, Surf::Wall | Surf::Brick | Surf::Wood) }
    /// A window whose pane is still whole.
    pub fn glass(&self) -> bool { self.live && self.surf == Surf::Window && self.hp > 0 }
    /// Falls apart under fire.
    pub fn frail(&self) -> bool { matches!(self.surf, Surf::Crate | Surf::Desk | Surf::Gear | Surf::Wood) }
}
#[derive(Clone, Copy)]
pub struct Barrel { pub live: bool, pub p: V2, pub v: V2, pub fuse: f32 }
#[derive(Clone, Copy)]
pub struct Blast { pub live: bool, pub t: f32, pub p: V2, pub z: f32, pub r: f32, pub dmg: f32, pub owner: u8, pub big: bool,
    /// A rocket's shock wave: 1 from whoever is being played, 2 from somebody else.
    pub shock: u8 }
#[derive(Clone, Copy)]
pub struct Pickup { pub live: bool, pub p: V2, pub t: f32, pub kind: u8 }

const D0: Disc = Disc { live: false, p: V2::ZERO, v: V2::ZERO, r: 0.28, life: 0.0, age: 0.0, banks: 0, left: 0, dmg: 0.0, child: false, last: 0, last_t: 0.0, trail: [V2::ZERO; TRAIL], trail_t: 0.0, split: false };
const B0: Bomb = Bomb { live: false, p: V2::ZERO, v: V2::ZERO, z: 0.0, vz: 0.0, r: 0.0, dmg: 0.0, owner: 0, big: false, skips: 0, cluster: false, target: V2::ZERO, t: 0.0, time: 1.0, kind: 0 };
const O0: Orb = Orb { live: false, p: V2::ZERO, v: V2::ZERO, life: 0.0, friendly: false, r: 0.15, from: 0, z: 0.55, arm: 0, side: crate::side::BASE_SIDE, banked: false, over: false };
pub const E0: Enemy = Enemy { live: false, id: 0, kind: 0, elite: false, rank: 0, side: crate::side::BASE_SIDE, foe: true, rival: 0, look_t: 0.0, bite: 0.0, p: V2::ZERO, v: V2::ZERO, z: 0.0, vz: 0.0, r: 0.5, mass: 1.0, hp: 0.0, max_hp: 1.0, face: 0.0, state: 0, t: 0.0, cd: 0.0, chill: 0.0, stun: 0.0, kb: 0.0, flash: 0.0, spawn: 0.0, aim: V2::ZERO, wob: 0.0, n: 0, fear: 0.0, nerve: 0.8, goal: V2::ZERO, peek: V2::ZERO, way: V2::ZERO, way_t: 0.0, burst: 0, info: 99.0, last: V2::ZERO, spot: 0.0, ear_t: 0.0, ear_p: V2::ZERO, ear_by: 0, radio: false, msg_t: 0.0, told: 0.0, told_r: 0.0, role: 0, slot: 0.0, blind: false, wound: false, mended: false, arm: 0, drip: 0.0, vis: 0.0, shown: false, prey: false, mist: 0.0, mist_p: V2::ZERO, mist_v: V2::ZERO, mist_r: 0.0, task: 0, walk: 0.0, post: None, beat: 255, leg: 0, far: 1.0, tag: false, down: false, held: 0.0, nade: 2.5 };
pub const S0: Shot = Shot { live: false, p: V2::ZERO, v: V2::ZERO, z: 0.0, vz: 0.0, life: 0.0, left: 0, banks: 0, dmg: 0.0, from: V2::ZERO, sure: false, head: false, core: 0, door: 1.0 };
pub const C0: Cover = Cover { live: false, p: V2::ZERO, hx: 0.5, hy: 0.5, round: false, h: 1.0, surf: Surf::Block, hp: 0, flash: 0.0, open: 0.0, locked: false, known: false, sight: false, look: 0.0, made: false };
pub const R0: Barrel = Barrel { live: false, p: V2::ZERO, v: V2::ZERO, fuse: -1.0 };
pub const CRATE_HP: i32 = 12;
/// Planks: about a magazine from the machine gun.
pub const WOOD_HP: i32 = 30;
const X0: Blast = Blast { live: false, t: 0.0, p: V2::ZERO, z: 0.0, r: 0.0, dmg: 0.0, owner: 0, big: false, shock: 0 };
const P0: Pickup = Pickup { live: false, p: V2::ZERO, t: 0.0, kind: 0 };
pub const PL0: Player = Player {
    p: V2::ZERO, v: V2::ZERO, r: 0.36, hp: 6, max_hp: 6, inv: 0.0, face: v2(1.0, 0.0), dash_t: 0.0, dash_cd: 0.0,
    dash_dir: V2::ZERO, dash_hit: false, ammo: BASE_DISCS, pending: 0, reload: 0.0, fire_cd: 0.0, fire_buf: 0.0, buf_dir: V2::ZERO,
    buf_power: 1.0, lob_cd: 0.0, flow: 0.0, flow_hold: 0.0, alive: true, siphon: 0,
    z: 0.0, vz: 0.0, jump_buf: 0.0, ground: 0.0, sprint: false, mag: ARMS[0].mag, mag_t: 0.0, gun_cd: 0.0, spray: 0.0, quiet: 9.0, weapon: 0,
    stash: [ARMS[0].mag, ARMS[1].mag, ARMS[2].mag, ARMS[3].mag, ARMS[4].mag, ARMS[5].mag, ARMS[6].mag, ARMS[7].mag, ARMS[8].mag, ARMS[9].mag, ARMS[10].mag], round: 0, big_cd: 0.0, slide: 0.0, duck: false, up_t: 9.0, blind: 0.0, stance: 0, manual: false, low_key: false, push_t: 0.0,
    focus: 0.0, mark: 0, held: V2::ZERO, own: 1, spare: SPARE, nades: 2, flashes: 2, smokes: 1, mines: 2, wires: 1, bigs: 1, turners: 1, graze: 0.0,
    knife_cd: 0.0, knife_t: 9.0, knife_auto: 0.0, knife_on: false, hold_t: 0.0, breath: 1.0, winded: false, rest_t: 9.0, walk: 0.0, spin: 0.0, planks: 3, guns: 2,
    fall_t: 0.0, jam: 0, jam_t: 0.0, wear: [0.0; ARMS.len()], trial: false, heat: 0.0, beep: 0.0, salvo: 0, volley: 0, lock_n: 0, lock_t: 0.0, locks: [0; crate::strain::MOST_LOCKS],
};

pub struct World {
    pub tune: Tune,
    pub load: Loadout,
    pub rng: Rng,
    pub t: f32,
    pub pl: Player,
    pub discs: [Disc; MAX_DISCS],
    pub bombs: [Bomb; MAX_BOMBS],
    pub orbs: [Orb; MAX_ORBS],
    pub en: [Enemy; MAX_ENEMIES],
    pub cover: [Cover; MAX_COVER],
    /// Slots of `cover` in use, refreshed with the grid.
    pub top: usize,
    /// What stands in each band, good while `banded` and `top` is not `MAX_COVER`.
    band: [[u16; BAND_MOST]; BANDS], band_n: [u8; BANDS], pub banded: bool,
    pub barrels: [Barrel; MAX_BARRELS],
    pub blasts: [Blast; MAX_BLASTS],
    pub picks: [Pickup; MAX_PICKUPS],
    pub ev: [Ev; MAX_EVENTS],
    pub ev_n: usize,
    /// Half the size of this level, and what each cell of its floor is.
    pub hw: f32,
    pub hh: f32,
    pub place: [u8; CELLS],
    pub plan: Plan,
    pub squad: Squad,
    pub grid: [u16; CELLS],
    pub grid_t: f32,
    /// Cells too close to cover to walk through, and cells the player can see.
    pub wall: [bool; CELLS],
    pub seen: [bool; CELLS],
    pub shots: [Shot; MAX_SHOTS],
    pub next_id: u16,
    /// Who fights whom, and whether anybody is here who fights somebody else
    /// than the team: `side`.
    pub feud: [u8; crate::side::SIDES], pub mixed: bool,
    pub wave: u32,
    pub budget: f32,
    pub pulse_t: f32,
    pub cleared: bool,
    pub clear_t: f32,
    pub score: u32,
    pub kills: u32,
    pub best_bank: i32,
    pub time: f32,
    pub hitstop: f32,
    pub lab: bool,
    pub god: bool,
    /// What last hit the player, one of `BY_*`, and if it came from behind.
    pub by: u8,
    /// Until a fight counts as over, and the next one begins with a miss.
    pub quiet_t: f32,
    /// Until the energy shield is charged.
    pub shield_t: f32,
    /// Parts for the workshop found on a run.
    pub scrap: i32,
    pub chief: crate::chief::Chief,
    pub wits: crate::wits::Wits,
    pub behind: bool,
    pub rise: f32,
    /// Seconds into this level.
    pub wave_t: f32,
    pub portal: Portal,
    /// Every weapon from the first wave, for testing.
    pub armory: bool,
    /// One hit kills, with armor two. Off: six hits, as in version 4.
    pub deadly: bool,
    /// What the player has seen of the base, and the motion scanner.
    pub known: [bool; CELLS],
    /// Floor in view right now, and when each cell last was.
    pub view: [bool; CELLS],
    pub last: [f32; CELLS],
    /// Somebody sneaking up: which way, and how near from 0 to 1.
    pub sense_dir: V2,
    pub sense: f32,
    pub step_t: f32,
    pub scan: bool,
    pub scan_t: f32,
    pub blip_t: f32,
    /// The way to the portal: shut until the card is found.
    pub locked: bool,
    pub card: bool,
    pub card_p: V2,
    /// Shown while the player stands at a locked door.
    pub denied: f32,
    /// Calls in the air: where, which, seconds left.
    pub says: [(V2, u8, f32); 5],
    pub seeker: Seeker,
    /// The base's computer.
    pub term: Term,
    /// Rounds, telephones and the alarm.
    pub watch: crate::watch::Watch,
    pub drive: crate::drive::Drive,
    pub supply_t: f32,
    pub rockets: [Rocket; MAX_ROCKETS],
    /// The test ground, `range.rs`.
    pub range: Range,
    /// The compound, `site.rs`, and the cells that only a fence is in the way of.
    pub site: Site, pub rail: [bool; CELLS],
    pub tactics: crate::tactics::Tactics,
    pub recon: Recon, pub blaze: crate::blaze::Blaze, /// Friendly fire.
    /// Soldiers taken along into a run, and seconds until one may call again.
    pub crew: u8, pub back_t: f32,
    pub ff: bool,
    pub blips: [(V2, f32); MAX_BLIPS],
    pub mates: [Mate; SLOTS],
    /// What the weapons are built of, how good the dog is, and which one it is.
    pub mods: [crate::forge::Mod; ARMS.len()], pub dog_lv: u8, pub dog: u16,
    pub allies: crate::allies::Allies,
    pub stand: crate::stand::Stand,
    pub swarm: crate::swarm::Swarm,
    /// Light: `light.rs`.
    pub lamps: [Lamp; MAX_LAMPS], pub fires: [Fire; MAX_FIRES], pub lum: [u8; CELLS], pub lum_t: f32, pub torch: bool,
    /// The second human fighter in co-op, `coop.rs`. Off in a solo game.
    pub remote: crate::coop::Remote,
}

pub fn seg_box(a: V2, b: V2, c: &Cover, pad: f32) -> bool {
    // Slab test of a segment against an expanded box.
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (o, dd, lo, hi) in [(a.x, d.x, c.p.x - c.hx - pad, c.p.x + c.hx + pad), (a.y, d.y, c.p.y - c.hy - pad, c.p.y + c.hy + pad)] {
        if dd.abs() < 1e-6 {
            if o < lo || o > hi { return false }
        } else {
            let (mut u, mut w) = ((lo - o) / dd, (hi - o) / dd);
            if u > w { std::mem::swap(&mut u, &mut w) }
            t0 = t0.max(u);
            t1 = t1.min(w);
            if t0 > t1 { return false }
        }
    }
    true
}

/// Big round things count as round, as they do for whoever walks into them: in a
/// square, somebody close beside a rock would stand inside it and see nothing. Trees
/// and stones are too small for that and stay squares, which keeps the woods as they are.
fn bulky(c: &Cover) -> bool { c.round && c.hx > 0.7 }
/// `seg_box` against the thing itself.
fn seg_cover(a: V2, b: V2, c: &Cover, pad: f32) -> bool {
    if !bulky(c) { return seg_box(a, b, c, pad) }
    let (d, r) = (b - a, c.hx + pad);
    let t = if d.len2() > 1e-9 { ((c.p - a).dot(d) / d.len2()).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t - c.p).len2() < r * r
}

impl World {
    pub const fn new() -> World {
        World {
            tune: Tune::new(), load: Loadout::new(), rng: Rng::new(1), t: 0.0, pl: PL0, discs: [D0; MAX_DISCS], bombs: [B0; MAX_BOMBS],
            orbs: [O0; MAX_ORBS], en: [E0; MAX_ENEMIES], cover: [C0; MAX_COVER], top: MAX_COVER, band: [[0; BAND_MOST]; BANDS], band_n: [0; BANDS], banded: false, barrels: [R0; MAX_BARRELS], blasts: [X0; MAX_BLASTS],
            picks: [P0; MAX_PICKUPS], ev: [Ev { k: 0, p: V2::ZERO, z: 0.0, n: V2::ZERO, a: 0.0, b: 0.0 }; MAX_EVENTS], ev_n: 0,
            hw: HALF_W, hh: HALF_H, place: [0; CELLS], plan: PLAN0, squad: SQUAD0,
            grid: [FAR; CELLS], grid_t: 0.0, wall: [false; CELLS], seen: [false; CELLS], shots: [S0; MAX_SHOTS], next_id: 1, feud: crate::side::FEUD, mixed: false, wave: 0, budget: 0.0, pulse_t: 0.0, cleared: false, clear_t: 0.0,
            score: 0, kills: 0, best_bank: 0, time: 0.0, hitstop: 0.0, lab: false, god: false, by: 0, quiet_t: 0.0, shield_t: 0.0, scrap: 0, chief: crate::chief::CHIEF0, wits: crate::wits::WITS0, behind: false, rise: 0.0, wave_t: 0.0, portal: PORTAL0, armory: false,
            ff: false, crew: 0, back_t: 0.0, blaze: crate::blaze::BLAZE0, deadly: false, known: [false; CELLS], view: [false; CELLS], last: [0.0; CELLS], sense_dir: V2::ZERO, sense: 0.0, step_t: 0.0, scan: true, scan_t: 0.0, blip_t: 0.0, locked: false, card: false, card_p: V2::ZERO, denied: 0.0, says: [(V2::ZERO, 0, 0.0); 5], seeker: SEEKER0, term: TERM0, watch: crate::watch::WATCH0, drive: crate::drive::DRIVE0, supply_t: 0.0, rockets: [ROCKET0; MAX_ROCKETS], range: RANGE0, site: SITE0, rail: [false; CELLS], tactics: crate::tactics::TACTICS0, recon: RECON0, blips: [(V2::ZERO, 0.0); MAX_BLIPS], mates: [MATE0; SLOTS],
            mods: [crate::forge::MOD0; ARMS.len()], dog_lv: 0, dog: 0,
            allies: crate::allies::ALLIES0, stand: crate::stand::STAND0, swarm: crate::swarm::SWARM0,
            lamps: [LAMP0; MAX_LAMPS], fires: [FIRE0; MAX_FIRES], lum: [255; CELLS], lum_t: 0.0, torch: true,
            remote: crate::coop::REMOTE0,
        }
    }
    pub fn reset(&mut self, seed: u64) {
        let (tune, armory, deadly, scan) = (self.tune, self.armory, self.deadly, self.scan);
        let (mods, dog) = (self.mods, self.dog_lv);
        let (ff, off) = (self.ff, self.drive.off);
        *self = World::new();
        (self.ff, self.drive.off) = (ff, off);
        (self.armory, self.deadly, self.scan) = (armory, deadly, scan);
        (self.mods, self.dog_lv) = (mods, dog);
        if deadly { self.pl.hp = 2; self.pl.max_hp = 2 }
        self.tune = tune;
        self.rng = Rng::new(seed);
    }
    pub fn emit(&mut self, k: u8, p: V2, z: f32, n: V2, a: f32, b: f32) {
        if self.ev_n < MAX_EVENTS {
            self.ev[self.ev_n] = Ev { k, p, z, n, a, b };
            self.ev_n += 1;
        }
    }
    pub fn cap_of(&self, weapon: usize) -> i32 { let m = (gun(weapon).mag as f32 * self.mods[weapon].mag()).round() as i32; m + (m as f32 * 0.4 * self.load.c(DRUM)).ceil() as i32 }
    pub fn mag_cap(&self) -> i32 { self.cap_of(self.pl.weapon) }
    pub fn reload_time(&self) -> f32 { gun(self.pl.weapon).reload * self.me().reload }
    /// How fast the player's rounds fly.
    pub fn shot_speed(&self) -> f32 { SHOT_SPEED * k(SHOT_FAST) * if self.pl.weapon == SNIPER { 1.5 } else { 1.0 } }
    /// The pistol from the start; the rest lie in the bases, unless everything
    /// is unlocked for testing.
    pub fn has_arm(&self, weapon: usize) -> bool { (self.armory && (kept(weapon) || self.range.on)) || self.lab || self.pl.own & 1 << weapon != 0 }
    pub fn has_big(&self) -> bool { self.lab || self.pl.bigs > 0 }
    pub fn disc_cap(&self) -> i32 { BASE_DISCS + self.load.n[EXTRA_DISC] as i32 }
    pub fn lob_cooldown(&self) -> f32 { LOB_COOLDOWN * 0.7f32.powi(self.load.n[QUICK_LOB] as i32) }
    pub fn alive(&self) -> usize { self.en.iter().filter(|e| e.live && (self.dog == 0 || e.id != self.dog)).count() }
    pub fn boss(&self) -> Option<&Enemy> { self.en.iter().find(|e| e.live && e.kind == BOSS) }

    /// What a guard holds: the portal, or a post of their own.
    pub fn camp(&self, e: &Enemy) -> V2 { if self.site.on { e.post.unwrap_or(e.p) } else { self.portal.p } }

    // ---- setup -----------------------------------------------------------

    pub fn start_wave(&mut self, wave: u32) {
        self.wave = wave;
        // Between two bases there is time to clean them.
        self.pl.jam = 0;
        for w in self.pl.wear.iter_mut() { *w *= 0.35 }
        self.cleared = false;
        self.clear_t = 0.0;
        self.rise = 0.0;
        self.wave_t = 0.0;
        self.pulse_t = 9.0;
        self.budget = if wave % 5 == 0 { 4.0 + wave as f32 } else { 2.6 + wave as f32 * 2.6 + (wave * wave) as f32 * 0.08 };
        self.portal = PORTAL0;
        for o in self.orbs.iter_mut() { o.live = false }
        for b in self.bombs.iter_mut() { b.live = false }
        for b in self.blasts.iter_mut() { b.live = false }
        for d in self.discs.iter_mut() { d.live = false }
        for s in self.shots.iter_mut() { s.live = false }
        for r in self.rockets.iter_mut() { r.live = false }
        self.wits = crate::wits::WITS0;
        for e in self.en.iter_mut() { e.live = false }
        (self.feud, self.mixed) = (crate::side::FEUD, false);
        self.pl.ammo = self.disc_cap();
        self.pl.pending = 0;
        self.resupply();
        self.squad = SQUAD0;
        self.known = [false; CELLS];
        self.view = [false; CELLS];
        self.sense = 0.0;
        self.seeker = SEEKER0;
        (self.locked, self.card, self.denied) = (false, false, 0.0);
        for q in self.says.iter_mut() { q.2 = 0.0 }
        self.blips = [(V2::ZERO, 0.0); MAX_BLIPS];
        self.pl.focus = 0.0;
        self.pl.graze = 0.0;
        self.pl.big_cd = self.pl.big_cd.min(3.0);
        self.pl.mag_t = 0.0;
        self.pl.z = 0.0;
        self.pl.vz = 0.0;
        self.pl.ground = 0.0;
        self.pl.lob_cd = self.pl.lob_cd.min(0.5);
        self.pl.inv = self.pl.inv.max(1.0);
        self.layout(wave);
        self.rebuild_grid();
        self.hang_lamps(wave);
        if self.site.on { self.light_site(); self.equip_site() } else { self.stock(); self.place_term() }
        if self.site.on { self.staff_site() } else if self.range.on { /* `direct_range` brings everybody */ } else if wave % 5 == 0 { self.spawn(BOSS, false, None); } else { self.staff_portal(wave); self.staff_rooms(wave) }
        self.start_recon(wave);
        self.start_watch();
        self.start_drive();
        self.tactics = crate::tactics::TACTICS0;
        self.pl.blind = 0.0;
        self.gather_mates();
        // Whoever built a dog has it along; in the missions it comes with the team.
        self.dog = 0;
        if !self.site.on && !self.range.on { self.send_dog() }
        self.grid_t = 0.0;
        self.emit(EV_WAVE, self.pl.p, 0.0, V2::ZERO, wave as f32, 0.0);
    }

    pub fn start_lab(&mut self) {
        self.lab = true;
        self.wave = 0;
        self.layout(3);
        self.rise = 0.0;
        for i in 0..5 { self.spawn(DUMMY, false, Some(v2(4.0 + (i % 3) as f32 * 2.6, -4.0 + i as f32 * 2.0))); }
    }

    pub fn add_cover(&mut self, c: Cover) -> bool {
        self.top = MAX_COVER;
        if let Some(s) = self.cover.iter_mut().find(|s| !s.live) { *s = c; true } else { false }
    }

    /// Point-symmetric cover, kept clear of the centre and of other cover so
    /// every gap stays wide enough for the largest enemy to walk through.
    fn layout(&mut self, wave: u32) {
        for c in self.cover.iter_mut() { c.live = false }
        for b in self.barrels.iter_mut() { b.live = false }
        for p in self.picks.iter_mut() { p.live = false }
        for p in self.place.iter_mut() { *p = 0 }
        self.plan = PLAN0;
        let boss = wave > 0 && wave % 5 == 0;
        if self.range.on { self.field(); return }
        if self.site.on { self.compound(); return }
        if !boss && !self.lab { self.base(wave); return }
        (self.hw, self.hh) = (HALF_W, HALF_H);
        self.pl.p = if self.lab { self.pl.p } else { V2::ZERO };
        let pairs = if boss { 3 } else { 4 + self.rng.below(3) };
        let mut placed = 0;
        let mut tries = 0;
        while placed < pairs && tries < 400 {
            tries += 1;
            let roll = self.rng.below(100);
            let flip = self.rng.below(2) == 0;
            let long = self.rng.range(1.0, 1.9);
            let (surf, mut hx, mut hy, round, h, hp) = if placed == 0 || roll < 34 {
                (Surf::Block, long, 0.5, false, LOW, 0)
            } else if roll < 52 {
                (Surf::Tall, 0.75, 0.75, true, 1.9, 0)
            } else if roll < 78 {
                (Surf::Crate, 0.62, 0.62, false, LOW, CRATE_HP)
            } else {
                (Surf::Bumper, 0.6, 0.6, true, LOW, 0)
            };
            if flip { std::mem::swap(&mut hx, &mut hy) }
            let p = v2(self.rng.range(0.6, HALF_W - 1.9 - hx), self.rng.range(-HALF_H + 1.7 + hy, HALF_H - 1.7 - hy));
            let q = -p;
            if p.len() < 3.4 + hx.max(hy) { continue }
            let gap = 2.1;
            let clash = |c: &Cover, p: V2| c.live && (c.p.x - p.x).abs() < c.hx + hx + gap && (c.p.y - p.y).abs() < c.hy + hy + gap;
            if self.cover.iter().any(|c| clash(c, p) || clash(c, q)) || ((p.x - q.x).abs() < 2.0 * hx + gap && (p.y - q.y).abs() < 2.0 * hy + gap) { continue }
            let base = Cover { live: true, p, hx, hy, round, h, surf, hp, ..C0 };
            self.add_cover(base);
            self.add_cover(Cover { p: q, ..base });
            placed += 1;
        }
        self.place_barrels(wave);
    }

    pub fn place_barrels(&mut self, wave: u32) {
        let barrels = 2 + (wave as usize / 4).min(2) + if self.load.has(POWDER) { 2 } else { 0 };
        for _ in 0..barrels {
            if let Some(p) = self.free_spot(0.5, 3.0) {
                if let Some(b) = self.barrels.iter_mut().find(|b| !b.live) { *b = Barrel { live: true, p, ..R0 } }
            }
        }
        // The player may be standing where a block is about to rise.
        let mut p = self.pl.p;
        for _ in 0..6 { if self.push_out(&mut p, self.pl.r + 0.05, 0.0).is_none() { break } }
        self.pl.p = p;
    }

    /// Free distance from `p` along `d`, up to `max`.
    pub fn reach(&self, p: V2, d: V2, max: f32, z: f32) -> f32 {
        let mut l = 0.0;
        while l < max {
            l += 0.3;
            if !self.los(p, p + d * l, z, 0.0) { return (l - 0.15).min(max) }
        }
        max
    }
    pub fn free_spot(&mut self, r: f32, away: f32) -> Option<V2> {
        let base = away > 4.0 && self.portal.live;
        let ahead = (self.portal.p - self.pl.p).norm();
        for k in 0..if base { 240 } else { 90 } {
            let p = v2(self.rng.range(-self.hw + 0.9, self.hw - 0.9), self.rng.range(-self.hh + 0.9, self.hh - 0.9));
            // In a base they come from the portal's side, never from behind.
            if base && (self.seen[Self::cell(p)] || (p - self.pl.p).len() < 11.0 || (p - self.pl.p).dot(ahead) < 0.35 * (p - self.pl.p).len()) { continue }
            // Enemies arrive out of sight whenever the level allows it.
            if away > 4.0 && !base && k < 60 && (self.seen[Self::cell(p)] || (p - self.pl.p).len() < 11.0 || (p - self.pl.p).len() > 24.0) { continue }
            if (p - self.pl.p).len() < away { continue }
            if self.cover.iter().any(|c| c.live && (c.p.x - p.x).abs() < c.hx + r + 0.12 && (c.p.y - p.y).abs() < c.hy + r + 0.12) { continue }
            if self.barrels.iter().any(|b| b.live && (b.p - p).len() < 1.6) || (self.portal.live && (self.portal.p - p).len() < 3.4) { continue }
            return Some(p);
        }
        // Nowhere left ahead: they step out of the portal itself.
        if base { let d = self.rng.dir(); return Some(self.portal.p + d * 0.9) }
        None
    }

    pub fn spawn(&mut self, kind: u8, elite: bool, at: Option<V2>) -> bool {
        let s = &STATS[kind as usize];
        let p = match at { Some(p) => p, None => match self.free_spot(s.r, 5.0) { Some(p) => p, None => return false } };
        let wave = self.wave.max(1) as f32;
        let mut hp = s.hp * (1.0 + 0.07 * (wave - 1.0));
        if kind == BOSS { hp = s.hp * (0.75 + wave * 0.2) }
        if elite { hp *= 2.1 }
        let big = if elite { 1.18 } else { 1.0 };
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let cd = self.rng.range(0.8, 2.0);
        let wob = self.rng.range(0.0, 6.28);
        let n = self.rng.below(2) as u8;
        let nerve = self.rng.range(0.4, 0.8) * if elite { 1.6 } else { 1.0 };
        // The higher ranks carry a walkie-talkie. The others need a telephone.
        let radio = kind == GUARD || (human(kind) && !stays(kind) && (self.rng.f() < if kind == DRIFTER { 0.15 } else { 0.4 } || elite));
        let face = self.rng.range(-3.1, 3.1);
        let nerve = k(NERVE) * k(AGGRESSION) * if kind == GUARD { nerve * 1.5 } else { nerve };
        let side = crate::side::side_of(kind);
        let foe = self.hates(crate::side::TEAM_SIDE, side);
        let Some(e) = self.en.iter_mut().find(|e| !e.live) else { return false };
        *e = Enemy {
            live: true, id, kind, elite, side, foe, p, r: (s.r * big).min(if kind == BOSS { 9.0 } else { 0.62 }), mass: s.mass * big * big, hp, max_hp: hp,
            spawn: if at.is_some() && kind == MITE { 0.12 } else { 0.95 }, cd, wob, n, nerve, goal: p, peek: p, way: p, radio, face, ..E0
        };
        self.emit(EV_SPAWN, p, 0.0, V2::ZERO, kind as f32, 0.0);
        true
    }

    fn director(&mut self, dt: f32) {
        if self.lab {
            if self.alive() < 4 { self.pulse_t -= dt; if self.pulse_t <= 0.0 { self.pulse_t = 0.8; self.spawn(DUMMY, false, None); } }
            if !self.barrels.iter().any(|b| b.live) {
                if let Some(p) = self.free_spot(0.5, 3.0) { self.barrels[0] = Barrel { live: true, p, ..R0 } }
            }
            return;
        }
        if self.range.on { self.direct_range(dt); return }
        if self.site.on { self.direct_site(dt); return }
        if self.cleared { self.clear_t += dt; return }
        self.pulse_t -= dt;
        self.step_portal(dt);
        self.supply(dt);
        let alive = self.en.iter().filter(|e| e.live && !stays(e.kind) && !beast(e.kind)).count();
        let boss = self.wave % 5 == 0;
        if self.budget >= 0.5 && (self.pulse_t <= 0.0 || (alive <= 1 && self.pulse_t < 8.0 && self.t > 1.0)) {
            let max_alive = if boss { 4 + self.wave as usize * 2 / 3 } else { 5 + self.wave as usize }.min(16);
            let mut pulse = (3.0 + self.wave as f32 * 1.2).min(16.0).min(self.budget);
            if boss { pulse = pulse.min(5.0) }
            let mut guard = 0;
            while pulse >= 0.5 && self.en.iter().filter(|e| e.live && !stays(e.kind)).count() < max_alive && guard < 40 {
                guard += 1;
                let (k, elite, cost) = self.recruit(pulse);
                if cost > pulse + 0.6 || (boss && k == WARDEN) { continue }
                if !self.spawn(k, elite, None) { break }
                pulse -= cost;
                self.budget -= cost;
            }
            self.pulse_t = if boss { 11.0 } else { 16.0 };
        } else if !boss && self.portal.live && self.portal.state != P_READY && self.budget < 0.5 && alive < 2 && self.pulse_t <= 0.0 {
            // Nobody is ever left to wait for the portal alone: a patrol comes.
            for _ in 0..2 + self.wave / 5 { let (k, ..) = self.recruit(3.0); self.spawn(k, false, None); }
            self.pulse_t = 20.0;
        } else if !self.portal.live && self.budget < 0.5 && alive == 0 && !self.en.iter().any(|e| e.live && e.foe && beast(e.kind)) && !self.blasts.iter().any(|b| b.live) {
            self.cleared = true;
            self.emit(EV_CLEAR, self.pl.p, 0.0, V2::ZERO, self.wave as f32, 0.0);
            for o in self.orbs.iter_mut() { o.live = false }
            for b in self.bombs.iter_mut() { if b.owner == OWN_ENEMY { b.live = false } }
        }
    }
    /// A soldier this wave may send, for at most `most` points.
    pub fn recruit(&mut self, most: f32) -> (u8, bool, f32) {
        let k = self.rng.below(6) as u8;
        let st = &STATS[k as usize];
        if self.wave < st.from || st.cost > most + 0.6 { return (DRIFTER, false, 1.0) }
        let elite = self.wave >= 6 && self.rng.f() < 0.05 + self.wave as f32 * 0.007 && most > st.cost * 1.8;
        (k, elite, st.cost * if elite { 1.9 } else { 1.0 })
    }

    // ---- collision -------------------------------------------------------

    /// The first piece of cover between two heights of the level for which `f`
    /// is true. In the compound only the bands in question are looked at, and
    /// a piece that reaches over an edge may come up twice.
    #[inline]
    pub fn each(&self, y0: f32, y1: f32, mut f: impl FnMut(usize, &Cover) -> bool) -> Option<usize> {
        if !self.banded || self.top == MAX_COVER { return (0..self.top).find(|&i| f(i, &self.cover[i])) }
        for b in Self::band_at(y0)..=Self::band_at(y1) {
            for &i in &self.band[b][..self.band_n[b] as usize] { if f(i as usize, &self.cover[i as usize]) { return Some(i as usize) } }
        }
        None
    }
    fn band_at(y: f32) -> usize { (((y + EXY) / BAND).max(0.0) as usize).min(BANDS - 1) }
    pub fn sort_bands(&mut self) {
        self.banded = self.hh > EXT;
        if !self.banded { return }
        self.band_n = [0; BANDS];
        for i in 0..self.top {
            let c = self.cover[i];
            if !c.live { continue }
            // A crate may be pushed on a little before this is done again.
            for b in Self::band_at(c.p.y - c.hy - 0.5)..=Self::band_at(c.p.y + c.hy + 0.5) {
                let n = self.band_n[b] as usize;
                if n == BAND_MOST { self.banded = false; return }
                self.band[b][n] = i as u16;
                self.band_n[b] += 1;
            }
        }
    }

    /// Resolves a circle against walls and cover. Returns the contact normal
    /// and the cover index (usize::MAX for an outer wall).
    pub fn push_out(&self, p: &mut V2, r: f32, z: f32) -> Option<(V2, usize)> {
        let mut hit = None;
        self.each(p.y - r, p.y + r, |i, c| {
            // Without Spring Boots a tall wall is a wall, also from up on a crate.
            if !c.live || z >= c.h { return false }
            let d = *p - c.p;
            if d.x.abs() > c.hx + r || d.y.abs() > c.hy + r { return false }
            if c.round {
                let l = d.len();
                if l < c.hx + r {
                    let n = if l > 1e-4 { d * (1.0 / l) } else { v2(1.0, 0.0) };
                    *p = c.p + n * (c.hx + r);
                    hit = Some((n, i));
                }
            } else {
                let q = v2(d.x.clamp(-c.hx, c.hx), d.y.clamp(-c.hy, c.hy));
                let e = d - q;
                let l2 = e.len2();
                if l2 > 1e-9 {
                    if l2 < r * r {
                        let l = l2.sqrt();
                        let n = e * (1.0 / l);
                        *p = c.p + q + n * r;
                        hit = Some((n, i));
                    }
                } else {
                    // Centre inside the box: leave through the nearest face.
                    let (ox, oy) = (c.hx - d.x.abs(), c.hy - d.y.abs());
                    let n = if ox < oy { v2(if d.x < 0.0 { -1.0 } else { 1.0 }, 0.0) } else { v2(0.0, if d.y < 0.0 { -1.0 } else { 1.0 }) };
                    if ox < oy { p.x = c.p.x + n.x * (c.hx + r) } else { p.y = c.p.y + n.y * (c.hy + r) }
                    hit = Some((n, i));
                }
            }
            false
        });
        let (w, h) = (self.hw - r, self.hh - r);
        if p.x < -w { p.x = -w; hit = Some((v2(1.0, 0.0), usize::MAX)) }
        if p.x > w { p.x = w; hit = Some((v2(-1.0, 0.0), usize::MAX)) }
        if p.y < -h { p.y = -h; hit = Some((v2(0.0, 1.0), usize::MAX)) }
        if p.y > h { p.y = h; hit = Some((v2(0.0, -1.0), usize::MAX)) }
        hit
    }

    /// True when nothing at height `z` or taller stands between two points.
    pub fn los(&self, a: V2, b: V2, z: f32, pad: f32) -> bool {
        let (lo, hi) = (v2(a.x.min(b.x) - pad, a.y.min(b.y) - pad), v2(a.x.max(b.x) + pad, a.y.max(b.y) + pad));
        self.each(lo.y, hi.y, |_, c| c.live && c.h > z && c.p.x + c.hx >= lo.x && c.p.x - c.hx <= hi.x && c.p.y + c.hy >= lo.y && c.p.y - c.hy <= hi.y && seg_cover(a, b, c, pad)).is_none()
    }
    /// True when a body can walk straight from `a` to `b`. Doors slide aside
    /// for whoever works here, so they do not count.
    pub fn walkable(&self, a: V2, b: V2, pad: f32) -> bool { self.passable(a, b, pad, false) }
    /// The same, `over` for somebody whom a fence does not stop.
    pub fn passable(&self, a: V2, b: V2, pad: f32, over: bool) -> bool {
        let (lo, hi) = (v2(a.x.min(b.x) - pad, a.y.min(b.y) - pad), v2(a.x.max(b.x) + pad, a.y.max(b.y) + pad));
        self.each(lo.y, hi.y, |_, c| c.live && !c.door() && !(over && c.surf == Surf::Fence) && c.p.x + c.hx >= lo.x && c.p.x - c.hx <= hi.x && c.p.y + c.hy >= lo.y && c.p.y - c.hy <= hi.y && seg_cover(a, b, c, pad)).is_none()
    }
    /// The half wall someone at `p` can get down behind, seen from `from`.
    pub fn half_cover(&self, p: V2, from: V2) -> Option<usize> {
        let to = from - p;
        let l = to.len();
        let q = p + to.norm() * 1.25f32.min(l * 0.6);
        self.each(p.y.min(q.y) - 0.1, p.y.max(q.y) + 0.1, |_, c| c.live && c.h > 0.6 && c.h < CHEST && (c.p - p).len2() < 16.0 && seg_box(p, q, c, 0.08))
    }

    pub fn cell(p: V2) -> usize {
        let x = ((p.x + EXT) as i32).clamp(0, GW as i32 - 1);
        let y = ((p.y + EXY) as i32).clamp(0, GH as i32 - 1);
        (y as usize) * GW + x as usize
    }
    pub fn centre(i: usize) -> V2 { v2((i % GW) as f32 + 0.5 - EXT, (i / GW) as f32 + 0.5 - EXY) }
    /// First and last column and row of the grid that lie inside this level.
    pub fn span(&self) -> (usize, usize, usize, usize) {
        let (x, y) = ((EXT - self.hw).round() as usize, (EXY - self.hh).round() as usize);
        (x, GW - 1 - x, y, GH - 1 - y)
    }
    /// The rows of the grid this level uses.
    pub fn cells(&self) -> std::ops::Range<usize> { let (_, _, y0, y1) = self.span(); y0 * GW..(y1 + 1) * GW }
    /// Of those, the rows within `r` metres of a place.
    pub fn cells_near(&self, p: V2, r: f32) -> std::ops::Range<usize> {
        let (_, _, y0, y1) = self.span();
        let row = |y: f32| ((y + EXY).max(0.0) as usize).clamp(y0, y1);
        row(p.y - r) * GW..(row(p.y + r) + 1) * GW
    }
    /// Open floor that belongs to the level. Behind a fence is a place too.
    pub fn open_cell(&self, c: usize) -> bool { !self.wall[c] && (self.site.on || self.grid[c] != FAR) }
    /// Height a line of sight to the player runs at: over a half wall while the
    /// player stands, into it while the player is down behind it.

    pub fn rebuild_grid(&mut self) {
        self.map_walls();
        self.sort_bands();
        self.map_steps();
        self.map_sight();
        self.explore();
    }
    pub fn map_walls(&mut self) {
        self.top = self.cover.iter().rposition(|c| c.live).map_or(0, |k| k + 1);
        let (x0, x1, y0, y1) = self.span();
        self.wall = [true; CELLS];
        self.rail = [false; CELLS];
        for y in y0..=y1 { for x in x0..=x1 { self.wall[y * GW + x] = false } }
        for fence in [true, false] { for c in self.cover[..self.top].iter().filter(|c| c.live && !c.door() && (c.surf == Surf::Fence) == fence) {
            let (rx, ry) = (c.hx + 0.48, c.hy + 0.48);
            // Cell centres strictly inside the box grown by a body's width.
            let lo = |v: f32| ((v - 0.5).floor() as i32 + 1).max(0) as usize;
            let hi = |v: f32, n: usize| ((v - 0.5).ceil() as i32 - 1).clamp(0, n as i32 - 1) as usize;
            for y in lo(c.p.y - ry + EXY)..=hi(c.p.y + ry + EXY, GH) { for x in lo(c.p.x - rx + EXT)..=hi(c.p.x + rx + EXT, GW) { if bulky(c) && (Self::centre(y * GW + x) - c.p).len() >= rx { continue } self.wall[y * GW + x] = true; self.rail[y * GW + x] = fence } }
        } }
    }
    /// Steps to the player from everywhere.
    pub fn map_steps(&mut self) {
        self.grid = [FAR; CELLS];
        let mut q = [0u16; CELLS];
        let (mut a, mut b) = (0, 1);
        let s = Self::cell(self.pl.p);
        q[0] = s as u16;
        self.grid[s] = 0;
        for j in self.ways_out(s, self.pl.p) { if let Some(j) = j { self.grid[j] = 1; q[b] = j as u16; b += 1 } }
        while a < b {
            let i = q[a] as usize;
            a += 1;
            let (x, y) = (i % GW, i / GW);
            let d = self.grid[i] + 1;
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx >= GW || ny >= GH { continue }
                let j = ny * GW + nx;
                if self.grid[j] != FAR || self.wall[j] { continue }
                self.grid[j] = d;
                q[b] = j as u16;
                b += 1;
            }
        }
    }
    /// Cells where someone would be in plain sight of the player. Right behind a
    /// half wall counts as hidden: they get down.
    pub fn map_sight(&mut self) {
        self.seen = [false; CELLS];
        let me = self.pl.p;
        // A jump is no look over the walls: rooms have roofs.
        let z = (CHEST + self.pl.z * 0.6).min(if self.pl.ground > HIGH - 0.1 { 9.0 } else { HIGH - 0.05 });
        // Only what stands within sight can hide anything.
        let mut near = [0u16; MAX_COVER];
        let mut n = 0;
        let row = |v: f32| ((v + EXY) as i32).max(0) as usize;
        for (i, c) in self.cover.iter().enumerate() {
            if c.live && c.h > 0.6 && (c.p.x - me.x).abs() < SIGHT + c.hx && (c.p.y - me.y).abs() < SIGHT + c.hy { near[n] = i as u16; n += 1 }
        }
        let clear = |a: V2, b: V2, lo: f32, hi: f32, pad: f32| !near[..n].iter().any(|&i| { let c = &self.cover[i as usize]; c.h > lo && c.h <= hi && seg_cover(a, b, c, pad) });
        let mut seen = [false; CELLS];
        let (x0, x1, y0, y1) = self.span();
        for y in y0.max(row(me.y - SIGHT))..=y1.min(row(me.y + SIGHT)) { for x in x0..=x1 {
            let i = y * GW + x;
            let p = Self::centre(i);
            let d = p - me;
            if self.wall[i] || d.len2() > SIGHT * SIGHT { continue }
            seen[i] = clear(me, p, z, 99.0, 0.1) && clear(p, p - d.norm() * d.len().min(1.2), 0.6, z, 0.1);
        } }
        self.seen = seen;
    }

    /// Someone squeezed in beside a crate stands in a cell that counts as
    /// blocked, with blocked cells all round: the open cells a step away.
    pub fn ways_out(&self, c: usize, p: V2) -> [Option<usize>; 8] {
        let mut out = [None; 8];
        // An open cell shut in on all sides is no better.
        if !self.wall[c] && [c.wrapping_sub(1), c + 1, c.wrapping_sub(GW), c + GW].iter().any(|&j| j < CELLS && !self.wall[j]) { return out }
        let mut n = 0;
        let (x, y) = ((c % GW) as i32, (c / GW) as i32);
        for dy in -2..=2i32 { for dx in -2..=2i32 {
            let (nx, ny) = (x + dx, y + dy);
            if (dx, dy) == (0, 0) || nx < 0 || ny < 0 || nx >= GW as i32 || ny >= GH as i32 || n == 8 { continue }
            let j = ny as usize * GW + nx as usize;
            if !self.wall[j] && self.walkable(p, Self::centre(j), 0.25) { out[n] = Some(j); n += 1 }
        } }
        out
    }

    /// Direction toward the player around cover.
    fn path(&self, p: V2, r: f32) -> V2 {
        if self.walkable(p, self.pl.p, r * 0.9) { return (self.pl.p - p).norm() }
        match self.step_down(&self.grid, p, r, false) { Some(c) => (Self::centre(c) - p).norm(), None => (self.pl.p - p).norm() }
    }
    /// The nearby cell closest to the goal of `field` that a body of radius
    /// `r` can walk straight to. Checking the walk keeps it off wall corners.
    fn step_down(&self, field: &[u16; CELLS], p: V2, r: f32, over: bool) -> Option<usize> {
        let c = Self::cell(p);
        let (x, y) = ((c % GW) as i32, (c / GW) as i32);
        let (mut best, mut any) = ((FAR, None), (FAR, None));
        let k = if self.wall[c] || field[c] == FAR { 2 } else { 1 };
        for dy in -k..=k { for dx in -k..=k {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= GW as i32 || ny >= GH as i32 { continue }
            let j = ny as usize * GW + nx as usize;
            let g = field[j];
            if g < any.0 && (dx == 0 || dy == 0) { any = (g, Some(j)) }
            if g < best.0 && self.passable(p, Self::centre(j), (r * 0.82).min(0.42), over) { best = (g, Some(j)) }
        } }
        // Pushed up against something, their own cell counts from its far side.
        if best.0 < field[c] || field[c] == 0 || self.wall[c] && best.1.is_some() { best.1 } else { any.1 }
    }

    // ---- damage ----------------------------------------------------------

    pub fn blast(&mut self, delay: f32, p: V2, z: f32, r: f32, dmg: f32, owner: u8) {
        if let Some(b) = self.blasts.iter_mut().find(|b| !b.live) { *b = Blast { live: true, t: delay, p, z, r, dmg, owner, big: false, shock: 0 } }
    }
    fn boom(&self) -> (f32, f32) {
        let n = self.load.c(BIG_BOOM);
        (self.tune[BLAST_RADIUS] * 0.88 * (1.0 + 0.22 * n), 1.0 + 0.2 * n)
    }

    fn explode(&mut self, b: Blast) {
        self.shake_mines(b.p, b.r);
        self.emit(EV_BLAST, b.p, b.z, V2::ZERO, b.r, b.owner as f32);
        if b.big {
            // The big one brings down the walls next to it.
            for i in 0..MAX_COVER {
                let c = self.cover[i];
                if !c.live { continue }
                let d = b.p - c.p;
                let gap = v2((d.x.abs() - c.hx).max(0.0), (d.y.abs() - c.hy).max(0.0));
                // Concrete stays.
                if gap.len() < 1.25 && !matches!(c.surf, Surf::Bed | Surf::Wall | Surf::Rock) { self.cover[i].live = false; self.grid_t = 0.0; self.relight(c.p); let q = c.p + v2(d.x.clamp(-c.hx, c.hx), d.y.clamp(-c.hy, c.hy)); self.emit(EV_BREACH, q, 0.6, V2::ZERO, (c.surf == Surf::Brick) as u8 as f32, 0.0); self.smash(q, 1.3) }
            }
        }
        self.noise(b.p, BLAST_NOISE);
        self.smash(b.p, b.r);
        self.blow_out(b.p, b.r);
        if b.r > 2.0 && b.z < 1.0 && self.rng.f() < 0.4 { let t = self.rng.range(6.0, 11.0); self.ignite(b.p, t) }
        if self.portal.live && (self.portal.p - b.p).len() < b.r + 0.5 && self.los(b.p, self.portal.p, b.z + 0.5, 0.0) { self.hit_portal(b.dmg * 1.5); }
        self.hitstop = self.hitstop.max(0.045 * self.tune[HITSTOP]);
        let lift = if self.load.con(JUGGLER) { 2.0 } else { 1.0 };
        for i in 0..MAX_ENEMIES {
            let e = self.en[i];
            if !e.live || e.spawn > 0.0 { continue }
            let d = e.p - b.p;
            let l = d.len() - e.r;
            if l > b.r || !self.los(b.p, e.p, b.z.max(e.z) + 0.5, 0.0) { continue }
            let f = 1.0 - 0.6 * (l.max(0.0) / b.r);
            let n = if d.len() > 0.05 { d.norm() } else { self.rng.dir() };
            // An enemy mortar still hurts its own side: that is the crossfire.
            let dmg = b.dmg * k(BLAST_HARM) * f * if b.owner == OWN_ENEMY { 0.6 } else { 1.0 };
            let push = if b.shock != 0 { 17.0 } else { 11.0 } * f * self.tune[KNOCKBACK] / e.mass.sqrt();
            self.en[i].v += n * push;
            self.en[i].kb = 0.55;
            if e.kind != BOSS { self.en[i].vz = self.en[i].vz.max(8.0 * f * lift / e.mass.sqrt()); }
            self.en[i].fear += 0.8;
            self.hurt(i, dmg, S_BLAST, n, 0);
            // Next to a big one there is not much left of them.
            if !self.en[i].live && dmg > 34.0 && l < b.r * 0.55 && !matches!(e.kind, TURRET | DUMMY | BOSS) { self.emit(EV_GIB, e.p, 0.7, n, e.kind as f32, 0.0) }
        }
        self.shock(&b);
        if self.swarm.n > 0 { self.bug_blast(b.p, b.z, b.r, b.dmg) }
        for i in 0..MAX_BARRELS {
            let r = self.barrels[i];
            if !r.live { continue }
            let d = r.p - b.p;
            if d.len() < b.r + 0.4 && self.los(b.p, r.p, b.z + 0.5, 0.0) {
                self.barrels[i].v += d.norm() * 7.0;
                self.barrels[i].fuse = if r.fuse < 0.0 { 0.16 } else { r.fuse.min(0.16) };
            }
        }
        for i in 0..MAX_COVER {
            let c = self.cover[i];
            if !c.live { continue }
            let d = v2(((b.p.x - c.p.x).abs() - c.hx).max(0.0), ((b.p.y - c.p.y).abs() - c.hy).max(0.0)).len();
            if c.frail() && d < b.r { self.hit_solid(i, if c.surf == Surf::Wood { 150.0 } else { 99.0 }) }
            else if c.door() && c.h > 0.5 && d < b.r * 0.7 { self.hit_solid(i, b.dmg * 2.6) }
        }
        for i in 0..MAX_ORBS {
            if self.orbs[i].live && !self.orbs[i].friendly && b.owner != OWN_ENEMY && (self.orbs[i].p - b.p).len() < b.r { self.orbs[i].live = false }
        }
        if b.owner != OWN_PLAYER || self.ff { for k in 0..SLOTS { let m = self.mates[k]; if m.live && (m.p - b.p).len() < b.r * 0.85 && self.los(b.p, m.p, b.z + 0.5, 0.0) { self.hit_mate(m.p, 0.1, b.dmg, (m.p - b.p).norm()); } } }
        let d = self.pl.p - b.p;
        if d.len() < b.r + self.pl.r {
            let covered = !self.los(b.p, self.pl.p, b.z.max(self.pl.z) + 0.5, 0.0);
            let harmless = b.owner == OWN_PLAYER && !self.ff || (b.owner == OWN_BARREL && self.load.has(POWDER));
            if !covered {
                self.pl.v += d.norm() * 9.0 * self.tune[KNOCKBACK];
                if !harmless && d.len() < b.r * 0.85 + self.pl.r { self.by = BY_BLAST; self.hurt_player(1, d.norm()) }
            }
        }
    }

    /// Damage to a crate, a desk or a door.
    pub fn hit_solid(&mut self, i: usize, dmg: f32) {
        let c = self.cover[i];
        if !c.live || !(c.frail() || c.door()) { return }
        // Only the big bomb gets through a locked door, and that is not a hit.
        if c.locked { self.cover[i].flash = 0.06; return }
        self.cover[i].hp -= if c.door() { dmg.ceil() as i32 } else { (dmg / 5.0).ceil() as i32 };
        self.cover[i].flash = 0.12;
        let steel = (c.surf == Surf::Steel) as u8 as f32;
        if self.cover[i].hp > 0 { if c.door() { self.emit(EV_DOOR, c.p, 0.8, V2::ZERO, 1.0, steel) } return }
        self.cover[i].live = false;
        self.grid_t = 0.0;
        self.relight(c.p);
        if c.door() { self.emit(EV_DOOR, c.p, 0.8, V2::ZERO, 2.0, steel); self.noise(c.p, 9.0); return }
        if c.surf == Surf::Wood { self.emit(EV_BREACH, c.p, 0.8, V2::ZERO, 2.0, 0.0); self.smash(c.p, 1.6); self.noise(c.p, 9.0); return }
        self.emit(EV_BREAK, c.p, 0.5, V2::ZERO, 0.0, 0.0);
        if c.surf == Surf::Gear { self.drop_kit(c.p); self.pl.big_cd = 0.0 } else if self.rng.f() < 0.16 { self.lay(c.p, PK_AMMO) }
    }
    fn drop_heart(&mut self, p: V2) {
        if self.lab { return }
        if let Some(h) = self.picks.iter_mut().find(|h| !h.live) { *h = Pickup { live: true, p, t: 14.0, kind: PK_HEART } }
    }
    pub fn drop_kit(&mut self, p: V2) {
        if let Some(h) = self.picks.iter_mut().find(|h| !h.live) { *h = Pickup { live: true, p, t: 999.0, kind: PK_KIT } }
    }

    pub fn hurt_player(&mut self, n: i32, dir: V2) {
        if self.pl.inv > 0.0 || !self.pl.alive || self.cleared || on(UNHURT) { return }
        if self.shielded(dir) { return }
        // There is no going back from a boss, so against one two hits
        // count as one, and against the first three.
        if self.deadly && self.boss().is_some() {
            self.pl.graze += if self.wave <= 5 { 0.34 } else { 0.5 };
            if self.pl.graze < 1.0 { self.pl.inv = 0.7; self.pl.v += dir * 4.0; let p = self.pl.p; self.emit(EV_GRAZE, p, 0.6, dir, 1.0, 0.0); return }
            self.pl.graze = 0.0;
        }
        self.pl.inv = if self.deadly { 1.1 } else { 0.7 };
        self.pl.v += dir * 4.0;
        self.pl.flow = (self.pl.flow - 4.0).max(0.0);
        self.hitstop = self.hitstop.max(0.09 * self.tune[HITSTOP]);
        let p = self.pl.p;
        self.emit(EV_HURT, p, 0.5, dir, n as f32, 0.0);
        if self.god || self.lab { return }
        // On the test ground they are told, and go on.
        if self.range.on && self.pl.hp <= n { self.pl.hp = self.pl.max_hp; self.pl.inv = 2.5; self.range.said = (2, 2.5); return }
        self.pl.hp -= n;
        self.behind = dir.dot(self.pl.face) > 0.4;
        if self.pl.hp <= 0 && self.site.on { self.fall(); return }
        if self.pl.hp <= 0 {
            self.pl.hp = 0;
            self.pl.alive = false;
            self.emit(EV_DEATH, p, 0.5, V2::ZERO, 0.0, 0.0);
        }
    }

    pub fn add_flow(&mut self, x: f32) {
        self.pl.flow = (self.pl.flow + x).min(10.0);
        self.pl.flow_hold = 1.8;
    }

    pub fn hurt(&mut self, i: usize, dmg: f32, src: u8, dir: V2, banks: i32) {
        let e = self.en[i];
        if !e.live || e.spawn > 0.0 { return }
        let mut d = self.stands(&e, dmg);
        if e.foe { d /= k(TOUGH) }
        if e.z > 0.25 && self.load.has(AIRTIME) { d *= 1.7 }
        if e.state == C_DAZE { d *= 1.5 } // dazed after a missed ram
        self.en[i].hp -= d;
        self.en[i].flash = 0.09;
        self.emit(EV_HIT, e.p, 0.9 + e.z, dir, d, if src == S_DISC { banks as f32 } else { 0.0 });
        self.en[i].fear += if src == S_GUN { 0.22 } else { 0.4 };
        if e.rank == crate::chief::ROBOT { self.emit(EV_RICO, e.p, 0.9 + e.z, dir, 1.0, 0.0) } else if human(e.kind) || beast(e.kind) { self.emit(EV_BLOOD, e.p, 0.9 + e.z, dir, e.kind as f32, d) }
        if self.en[i].hp > 0.0 {
            // Only the living raise the alarm.
            if src != S_ORB && self.portal.live && human(e.kind) { self.alerted(i) }
            // Badly hit, they try to get to somebody who can help.
            if human(e.kind) && e.rank == 0 && !e.mended && !e.wound && self.portal.live && self.en[i].hp < e.max_hp * 0.5 { self.wounded(i) }
            return;
        }
        // Death. Whoever sees it loses heart.
        for j in 0..MAX_ENEMIES {
            if j != i && self.en[j].live && (self.en[j].p - e.p).len() < 6.0 && self.los(e.p, self.en[j].p, 0.6, 0.0) { self.en[j].fear += 0.35 }
        }
        self.en[i].live = false;
        self.mourn(i);
        self.body_seen(i);
        if self.stand.on && e.foe && human(e.kind) && self.site.kills % 2 == 0 { self.stand.parts += 1 }
        if self.lab { self.pulse_t = 0.8 }
        self.kills += 1;
        let mult = 1.0 + 0.5 * banks as f32 + 0.1 * self.pl.flow;
        self.score += (STATS[e.kind as usize].score as f32 * mult * if e.elite { 3.0 } else { 1.0 }) as u32;
        self.add_flow(0.5);
        self.emit(EV_KILL, e.p, 0.6 + e.z, dir, e.kind as f32, banks as f32);
        self.hitstop = self.hitstop.max(if e.kind == BOSS { 0.35 } else { 0.028 } * self.tune[HITSTOP]);
        if self.load.has(SIPHON) && !self.lab {
            self.pl.siphon += self.load.n[SIPHON] as i32;
            if self.pl.siphon >= 14 { self.pl.siphon = 0; self.heal(1) }
        }
        if src == S_DISC && banks > 0 && self.load.has(BLAST_CAP) {
            let (r, m) = self.boom();
            let heat = if self.load.con(MELTDOWN) { 1.0 + 0.22 * banks as f32 } else { 1.0 };
            self.blast(0.05, e.p, 0.3, r * 0.68 * heat.min(1.9), 16.0 * m * heat, OWN_PLAYER);
        }
        if e.rank == 0 { self.leave_behind(&e) } else { self.rank_falls(&e) }
        if e.elite {
            self.blast(0.35, e.p, 0.3, 2.2, 14.0, OWN_ENEMY);
            if self.rng.f() < 0.4 { self.drop_heart(e.p) }
        }
        match e.kind {
            SPLITTER if !self.site.on => for k in 0..3 {
                let o = from_angle(k as f32 * 2.094 + e.wob) * 0.5;
                if self.spawn(MITE, false, Some(e.p + o)) {
                    let id = self.next_id.wrapping_sub(1);
                    if let Some(m) = self.en.iter_mut().find(|m| m.live && m.id == id) { m.v = o * 12.0; m.kb = 0.3 }
                }
            },
            BOSS => {
                self.budget = 0.0;
                for k in 0..MAX_ENEMIES { if self.en[k].live { self.en[k].hp = 0.1; self.hurt(k, 1.0, S_BLAST, V2::ZERO, 0) } }
                self.drop_heart(e.p + v2(0.8, 0.0));
                self.drop_heart(e.p - v2(0.8, 0.0));
            }
            _ => {}
        }
    }

    pub fn heal(&mut self, n: i32) {
        if self.pl.hp < self.pl.max_hp && self.pl.alive {
            self.pl.hp = (self.pl.hp + n).min(self.pl.max_hp);
            self.emit(EV_HEAL, self.pl.p, 0.5, V2::ZERO, n as f32, 0.0);
        }
    }

    /// Chain lightning from a point. Damage falls slightly per jump.
    pub fn zap(&mut self, from: V2, dmg: f32) {
        let jumps = 1 + 2 * self.load.n[CHAIN] as usize;
        let mut seen = [0u16; 6];
        let (mut p, mut d) = (from, dmg);
        for j in 0..jumps.min(6) {
            let mut best = (4.6f32, usize::MAX);
            for (i, e) in self.en.iter().enumerate() {
                if !e.live || !e.foe || e.spawn > 0.0 || seen.contains(&e.id) { continue }
                let l = (e.p - p).len();
                if l < best.0 { best = (l, i) }
            }
            if best.1 == usize::MAX { break }
            let e = self.en[best.1];
            seen[j] = e.id;
            self.emit(EV_ZAP, p, 0.6, e.p, d, 0.0);
            self.en[best.1].stun = self.en[best.1].stun.max(0.12);
            self.hurt(best.1, d, S_ZAP, (e.p - p).norm(), 0);
            p = e.p;
            d *= 0.85;
        }
    }

    // ---- actions ---------------------------------------------------------

    fn assisted(&self, dir: V2, deg: f32, speed: f32) -> V2 {
        let lim = deg.to_radians();
        let mut best = (9.0f32, dir);
        if lim <= 0.0 { return dir }
        for e in self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE) {
            // Lead moving targets by their travel time.
            let d = e.p - self.pl.p;
            let lead = e.p + e.v * (d.len() / speed).min(0.6) * 0.8 - self.pl.p;
            let a = wrap_angle(lead.angle() - dir.angle()).abs();
            // The window widens for near targets by their own angular size.
            let w = lim + (e.r / d.len().max(0.6)).atan() * 0.5;
            // Of several, the one nearest the wanted direction, then the closest.
            let score = a + d.len() * 0.02;
            if a < w && score < best.0 && (e.vis > 0.3 || !self.portal.live) && self.sight(self.pl.p, e.p, LOW + 0.05 + self.pl.z * 0.6, 0.05) { best = (score, lead.norm()) }
        }
        if best.0 == 9.0 && self.swarm.n > 0 {
            for b in self.swarm.bugs.iter().filter(|b| b.live) {
                let d = b.p + b.v * ((b.p - self.pl.p).len() / speed) - self.pl.p;
                let a = wrap_angle(d.angle() - dir.angle()).abs();
                let score = a + d.len() * 0.02;
                if d.len() < 14.0 && a < lim && score < best.0 && self.los(self.pl.p, b.p, CHEST, 0.0) { best = (score, d.norm()) }
            }
        }
        best.1
    }

    fn new_disc(&mut self, p: V2, dir: V2, power: f32, child: bool) {
        let heavy = self.load.c(HEAVY);
        let r = 0.2 * (1.0 + 0.32 * heavy) * if child { 0.8 } else { 1.0 };
        let dmg = 10.0 * (1.0 + 0.03 * self.pl.flow) * (1.0 + 0.12 * heavy) * if child { 0.6 } else { 1.0 };
        let long = self.load.n[LONG_BANK] as i32;
        if let Some(d) = self.discs.iter_mut().find(|d| !d.live) {
            *d = Disc {
                live: true, p, v: dir * (self.tune[DISC_SPEED] * power), r, life: 2.1 + 0.6 * long as f32, left: 5 + 2 * long,
                dmg, child, trail: [p; TRAIL], ..D0
            };
        }
    }

    /// The gun in hand: a magazine, a reload, spread that grows while it runs,
    /// and a kick that shoves whoever fires it.
    fn gun(&mut self, cmd: &Cmd, dt: f32) {
        self.cool(dt);
        let mut turned = *cmd;
        let cmd = &mut turned;
        if self.pl.weapon != LASER_GUN || self.pl.mag <= 0 || self.pl.mag_t > 0.0 { (self.pl.salvo, self.pl.volley, self.pl.lock_n, self.pl.lock_t) = (0, 0, 0, 0.0) }
        let now = self.pl.weapon;
        let next = |w: usize| (1..=ARMS.len()).map(|k| (w + k) % ARMS.len()).find(|&k| self.has_arm(k)).unwrap_or(w);
        let dry = self.pl.mag <= 0 && self.pl.spare[now] <= 0 && !self.lab;
        let want = match cmd.pick { 0 if dry && cmd.gun => self.loaded().unwrap_or(now), 0 => now, NEXT => next(now), k => (k as usize - 1).min(ARMS.len() - 1) };
        if self.range.on && now == LASER_GUN && cmd.pick as usize == LASER_GUN + 1 { self.pl.trial = !self.pl.trial; (self.pl.salvo, self.pl.volley, self.pl.lock_n) = (0, 0, 0); self.emit(EV_SWAP, self.pl.p, 0.5, V2::ZERO, LASER_GUN as f32, 0.0) }
        // Picked again, the launcher takes the next kind of shell, and after the
        // last one it is the next weapon's turn. The bazooka's key leads to it.
        let again = cmd.pick == NEXT || cmd.pick as usize == LAUNCHER + 1 || cmd.pick as usize == BAZOOKA + 1;
        let want = if now == LAUNCHER && again {
            let last = self.pl.round as usize + 1 >= crate::rocket::ROUNDS.len();
            self.pl.round = if last { 0 } else { self.pl.round + 1 };
            self.emit(EV_SWAP, self.pl.p, 0.5, V2::ZERO, LAUNCHER as f32, 0.0);
            if last && cmd.pick as usize != LAUNCHER + 1 { want } else { now }
        } else if cmd.pick as usize == BAZOOKA + 1 && self.has_arm(LAUNCHER) && (now == BAZOOKA || !self.has_arm(BAZOOKA)) { LAUNCHER } else { want };
        if want != now && self.has_arm(want) {
            self.pl.stash[now] = self.pl.mag;
            self.pl.weapon = want;
            self.pl.mag = self.pl.stash[want];
            self.pl.mag_t = 0.0;
            self.pl.gun_cd = 0.18;
            self.emit(EV_SWAP, self.pl.p, 0.5, V2::ZERO, want as f32, 0.0);
        }
        self.pl.spin = (self.pl.spin + if self.pl.weapon == MINIGUN && cmd.gun && self.pl.mag > 0 && self.pl.mag_t <= 0.0 { dt / 0.6 } else { -dt / 0.9 }).clamp(0.0, 1.0);
        if self.pl.weapon == SWORD { if cmd.gun && self.pl.gun_cd <= 0.0 { self.slash(if cmd.aim.len2() > 0.01 { cmd.aim.norm() } else { self.pl.face }) } return }
        if self.pl.fall_t > 0.0 || self.step_jam(cmd, dt) { return }
        let cap = self.mag_cap();
        if self.pl.mag_t > 0.0 {
            let k = |t: f32| 1.0 - t / self.reload_time();
            let (a, b) = (k(self.pl.mag_t), k(self.pl.mag_t - dt));
            self.pl.mag_t -= dt;
            let steps: &[f32] = if now == SHOTGUN { &[0.12, 0.27, 0.42, 0.57, 0.72] } else { &[0.3, 0.68] };
            for &s in steps { if a < s && b >= s { self.emit(EV_RELOAD, self.pl.p, 0.5, V2::ZERO, s, now as f32) } }
            if self.pl.mag_t <= 0.0 { self.load_mag(); self.emit(EV_RELOAD, self.pl.p, 0.5, V2::ZERO, 1.0, now as f32) }
            return;
        }
        // Reloads on request, or by itself for whoever has no key for that.
        if dry || cmd.by_hand && self.pl.mag <= 0 && !cmd.reload {
            if cmd.gun && self.pl.gun_cd <= 0.0 { self.pl.gun_cd = 0.26; self.emit(EV_EMPTY, self.pl.p, 0.5, V2::ZERO, 2.0, 0.0) }
            return;
        }
        if (self.pl.spare[now] > 0 || self.lab) && (self.pl.mag <= 0 || (cmd.reload && self.pl.mag < cap) || (!cmd.by_hand && self.pl.quiet > 2.5 && self.pl.mag < cap / 2)) {
            self.pl.mag_t = self.reload_time();
            self.emit(EV_RELOAD, self.pl.p, 0.5, V2::ZERO, 0.0, now as f32);
            return;
        }
        let k = self.pl.weapon;
        let served = self.pl.volley > 0;
        if k == LASER_GUN { if !self.laser_trigger(cmd, dt) { return } }
        else if !cmd.gun || cmd.aim.len2() < 0.01 || self.pl.gun_cd > 0.0 { return }
        let arm = gun(k);
        if k == MINIGUN && self.pl.spin < 1.0 { return }
        let me = self.me();
        let fit = *self.fit();
        if k != LASER_GUN { self.pl.gun_cd = arm.gap * if k == RIFLE || k == HEAVY_GUN { 10.0 / self.tune[GUN_RATE] } else { 1.0 } * fit.gap() }
        if !on(ENDLESS) { self.pl.mag -= 1 }
        // Nobody hears the sniper rifle, so it gives nobody away.
        if k != SNIPER && fit.core != crate::forge::HUSH { self.pl.quiet = 0.0 }
        self.pl.up_t = 0.0;
        let flat = self.pl.stance == crate::body::PRONE;
        if !self.pl.manual { self.pl.duck = false }
        self.pl.spray = (self.pl.spray + 0.26).min(1.0);
        let sharp = self.pl.focus;
        let (steady, held) = ([1.0, 0.7, 0.45][self.pl.stance as usize], [1.0, 0.6, 0.2][self.pl.stance as usize]);
        let short = self.strain();
        let sharp = sharp * (1.0 - short * 1.2).max(0.2);
        let wide = (0.03 + 0.075 * self.pl.spray) * arm.spread * (1.0 - sharp) * steady * me.spread * fit.grip() + 0.22 * short;
        let aim = if served { cmd.aim } else { self.on_mark(cmd).unwrap_or_else(|| self.assisted(cmd.aim.norm(), (self.tune[AIM_ASSIST] * 0.7).max(cmd.assist), self.shot_speed())) };
        // Every shot throws the aim off again, the big ones all the way.
        self.pl.focus = (sharp - (0.3 + arm.recoil * 0.09) * me.recoil.min(1.3)).max(0.0);
        let dir = aim.rot(self.rng.range(-wide, wide));
        self.pl.face = dir;
        let kick = arm.recoil * self.tune[RECOIL] * me.recoil * fit.grip() * held * (1.0 + short);
        self.pl.v -= dir * kick;
        // The big ones take the ground from under the feet for a moment.
        if arm.recoil * me.recoil * fit.grip() * held > 5.0 { self.pl.slide = 0.2 }
        self.strained(short, dir);
        self.noise(self.pl.p, arm.noise * fit.loud());
        // Over a half wall when standing at one, or at someone behind one.
        // Otherwise low, so that crates and barrels are in the way.
        let mut far = if k == SNIPER { 40.0f32 } else { 8.0 };
        let mut over = self.half_cover(self.pl.p, self.pl.p + dir * 3.0).is_some();
        for e in self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0) {
            let d = e.p - self.pl.p;
            if d.len() < far.max(12.0) && d.norm().dot(dir) > 0.97 && self.los(self.pl.p, e.p, CHEST, 0.0) {
                far = far.min(d.len().max(1.2));
                over |= !self.los(self.pl.p, e.p, 0.6, 0.0);
            }
        }
        // Flat on the ground there is no shooting over anything.
        over &= !flat;
        if k == BAZOOKA { self.emit(EV_LOB, self.pl.p, 0.8, dir, 0.0, 2.0); self.launch(self.pl.p, dir, if over { CHEST } else { 0.55 }, true); return }
        if k == LAUNCHER { let (far, round, me) = (self.shell_range(self.pl.p, dir), self.pl.round, self.pl.p); self.shell(me, dir, far, round, true); return }
        if k == LASER_GUN { self.beam(dir, arm.dmg * fit.dmg() * (1.0 + 0.25 * self.load.c(HOLLOW)), if over { CHEST } else { 0.6 }, sharp); self.heat_up(); return }
        let z = if over { CHEST } else { 0.5 } + self.pl.z;
        let vz = ((if over { CHEST } else { 0.5 }) - z) / far.min(12.0) * self.shot_speed();
        let from = self.pl.p;
        let p = from + dir * 0.3;
        let dmg = arm.dmg * fit.dmg() * (1.0 + 0.25 * self.load.c(HOLLOW)) * (1.0 + 1.5 * sharp * sharp);
        // Now and then it is the head, more often with a settled aim.
        let lucky = self.rng.f() < 0.1 + 0.3 * sharp;
        let sure = sharp > 0.95 && arm.pellets == 1;
        let left = 1 + 2 * self.load.n[RICOCHET] as i32 + crate::knobs::k(RICO_MORE) as i32;
        // At full Flow a second round goes with the first.
        let twin = (arm.pellets == 1 && self.load.has(OVERFLOW) && self.pl.flow >= 9.5) as usize;
        let speed = self.shot_speed();
        let long = if k == SNIPER { 0.6 } else if self.range.on { 0.8 } else { 0.45 };
        let hydra = if fit.core == crate::forge::HYDRA { 2 } else { 0 };
        for k in 0..arm.pellets + twin + hydra {
            let dir = if arm.pellets == 1 && k == 1 { dir.rot(0.07) } else { dir };
            let dir = if hydra > 0 && k >= arm.pellets + twin { dir.rot(if (k - twin) % 2 == 0 { 0.075 } else { -0.075 }) } else { dir };
            let (dir, life) = if arm.pellets > 1 { (aim.rot(((k as f32 - (arm.pellets - 1) as f32 * 0.5) * 0.05 + self.rng.range(-0.03, 0.03)) * crate::knobs::k(FAN)), self.rng.range(0.125, 0.175) * crate::knobs::k(REACH)) } else { (dir, long) };
            if let Some(b) = self.shots.iter_mut().find(|b| !b.live) { *b = Shot { live: true, p, v: dir * speed, z, vz, life, left, banks: 0, dmg, from, sure, head: arm.pellets == 1 && lucky, core: fit.core, door: crate::heft::DOOR[self.pl.weapon] } }
        }
        self.emit(if k == SHOTGUN { EV_SHOTGUN } else { EV_GUN }, p, z, dir, fit.voice(k), kick);
    }
    fn duck_due(&self) -> bool { (self.t * 20.0) as i32 != ((self.t - SUBSTEP) * 20.0) as i32 || self.pl.sprint }
    /// Someone keeping their head down behind a half wall.
    pub fn low(&self, e: &Enemy, from: V2) -> bool {
        human(e.kind) && matches!(e.state, T_HIDE | T_HURT) && e.z <= 0.05 && self.half_cover(e.p, from).is_some()
    }

    /// Fear from a bullet passing or striking near `p`.
    fn scare(&mut self, p: V2, r: f32, k: f32) {
        for e in self.en.iter_mut().filter(|e| e.live && e.foe && e.spawn <= 0.0) {
            if (e.p - p).len2() < r * r { e.fear += k }
        }
    }

    pub fn step_shots(&mut self, dt: f32) {
        for i in 0..MAX_SHOTS {
            if !self.shots[i].live { continue }
            let mut b = self.shots[i];
            b.life -= dt;
            b.p += b.v * dt;
            b.z = (b.z + b.vz * dt).max(0.42);
            self.scare(b.p, 1.5, 4.2 * dt);
            if self.site.on && self.hit_box(b.p) { self.shots[i].live = false; continue }
            let mut p = b.p;
            if let Some((n, c)) = self.push_out(&mut p, 0.06, b.z) {
                let vn = b.v.dot(n);
                b.p = p;
                self.scare(p, 1.9, 0.1);
                if c != usize::MAX {
                    self.cover[c].flash = self.cover[c].flash.max(0.03);
                    let door = self.cover[c].door();
                    self.hit_solid(c, if door { b.door } else { b.dmg });
                }
                self.hit_phone(p);
                self.hit_glass(p);
                let glance = k(RICO) != 0.0 && (-vn < SHOT_SPEED * 0.45 || self.load.has(RICOCHET) || k(RICO) > 1.5);
                b.left -= 1;
                let on = vn < 0.0 && b.left >= 0 && glance;
                self.emit(EV_RICO, p, b.z, n, on as u8 as f32, 0.0);
                if on {
                    b.v -= n * (vn * 1.96);
                    b.banks += 1;
                    if self.load.con(HOT_LEAD) { b.dmg *= 1.6 }
                    b.life = b.life.max(0.25);
                } else { b.live = false }
                self.smash(p, 0.45);
            }
            if b.life <= 0.0 || !b.p.ok() { b.live = false }
            self.shots[i] = b;
            if !b.live { continue }
            if self.swarm.n > 0 && self.bug_shot(i) { continue }
            let dir = b.v.norm();
            if self.hits_friend(b.p, b.from, dir) { self.shots[i].live = false; continue }
            if self.portal.live && (self.portal.p - b.p).len() < 0.6 && self.hit_portal(b.dmg) { self.shots[i].live = false; self.emit(EV_CLANG, b.p, 0.6, -dir, 0.0, 0.0); continue }
            for j in 0..MAX_ENEMIES {
                let e = self.en[j];
                if !e.live || !e.foe || e.spawn > 0.0 || (e.p - b.p).len() > e.r + 0.1 || b.z > e.z + 1.7 || e.z > b.z + 0.4 { continue }
                if self.in_slit(&e, b.from) { self.shots[i].live = false; self.emit(EV_RICO, b.p, CHEST, -dir, 0.0, 0.0); break }
                // Somebody down behind a half wall shows next to nothing: about one
                // round in four finds them, and a settled aim always does.
                if b.z > LOW && !b.sure && self.low(&e, b.from) && self.rng.f() > 0.1 { if (e.p - b.p).dot(dir).abs() < 0.22 { self.emit(EV_DUCK, b.p, LOW + 0.1, -dir, 0.0, 0.0) } continue }
                // Peeking over a half wall, they show half of themselves.
                if b.z > LOW && !b.sure && human(e.kind) && e.stun <= 0.0 && self.rng.f() < 0.5 && self.half_cover(e.p, b.from).is_some() { self.shots[i].live = false; self.emit(EV_RICO, b.p, LOW, -dir, 0.0, 0.0); break }
                self.shots[i].live = false;
                if Self::blocked(&e, dir) {
                    self.emit(EV_CLANG, b.p, 0.6, -dir, 0.0, 0.0);
                    // Enough rounds beat a warden's guard down for a moment.
                    if e.kind == WARDEN {
                        self.off_shield(j, &b);
                        self.en[j].burst += 1;
                        if self.en[j].burst >= SHIELD_ROUNDS { self.en[j].burst = 0; self.en[j].stun = 1.6; self.emit(EV_SHATTER, b.p, 0.6, -dir, 0.0, 0.0) }
                    }
                    break;
                }
                self.en[j].v += dir * ((0.7 + b.dmg * 0.16).min(5.5) * self.tune[KNOCKBACK] / e.mass);
                if b.banks > 0 { self.add_flow(0.3) }
                // A shot that was held long enough kills whoever is made of flesh.
                let dmg = if b.sure && !matches!(e.kind, BOSS | TURRET | DEMON) { b.dmg.max(e.hp + 1.0) } else { b.dmg };
                let dmg = if b.core == crate::forge::HUSH && e.info > FIGHT { dmg * 2.0 } else { dmg };
                // The edge of somebody is an arm: less harm, and a moment to recover.
                let flesh = human(e.kind) && e.rank == 0 && !e.elite && e.kind != BOSS && e.kind != TURRET;
                let side = (e.p - b.p).dot(dir.perp()).abs() / (e.r + 0.1);
                let dmg = if flesh && !b.sure && side > 0.72 { self.en[j].cd = self.en[j].cd.max(0.9); dmg * 0.6 } else if flesh && b.head && side < 0.6 { dmg.max(e.hp + 1.0) } else { dmg };
                self.hurt(j, dmg, S_GUN, dir, b.banks);
                if b.core != crate::forge::PLAIN { self.core_hit(b.core, b.p, Some(j), dmg) }
                // A needle goes on behind them, once out of the body.
                if b.core == crate::forge::NEEDLE && b.dmg > 5.0 { let o = &mut self.shots[i]; (o.live, o.p, o.dmg) = (true, b.p + dir * (e.r * 2.0 + 0.3), b.dmg * 0.7) }
                break;
            }
            if !self.shots[i].live { continue }
            for j in 0..MAX_BARRELS {
                let r = self.barrels[j];
                if !r.live || (r.p - b.p).len() > 0.5 || b.z > 1.2 { continue }
                self.shots[i].live = false;
                self.barrels[j].v += dir * 0.8;
                if r.fuse < 0.0 { self.barrels[j].fuse = 0.85; self.emit(EV_FUSE, r.p, 0.8, V2::ZERO, 0.0, 0.0) } else { self.barrels[j].fuse -= 0.12 }
                break;
            }
        }
    }

    fn shoot(&mut self, dir: V2, power: f32) {
        let p = self.pl.p;
        self.pl.face = dir;
        self.pl.ammo -= 1;
        self.pl.fire_cd = 0.17 * (1.0 - 0.04 * self.pl.flow);
        self.pl.v -= dir * 0.9;
        self.new_disc(p, dir, power, false);
        if self.load.has(OVERFLOW) && self.pl.flow >= 9.5 { self.new_disc(p, dir.rot(0.16), power, true) }
        self.emit(EV_SHOT, p, 0.45, dir, power, 0.0);
    }

    /// Ballistic throw that lands on `target` after the tuned flight time.
    pub fn throw(&mut self, from: V2, z: f32, target: V2, time: f32, r: f32, dmg: f32, owner: u8, skips: u8, cluster: bool) {
        let g = self.tune[GRAVITY];
        let t = time.max(0.15);
        if let Some(b) = self.bombs.iter_mut().find(|b| !b.live) {
            *b = Bomb { live: true, p: from, v: (target - from) * (1.0 / t), z, vz: 0.5 * g * t - z / t, r, dmg, owner, big: false, skips, cluster, target, t: 0.0, time: t, kind: 0 };
        }
    }
    pub fn lob_target(&self, want: V2) -> V2 {
        let d = (want - self.pl.p).clamp_len(11.0);
        let mut p = self.pl.p + d;
        p.x = p.x.clamp(-self.hw + 0.3, self.hw - 0.3);
        p.y = p.y.clamp(-self.hh + 0.3, self.hh - 0.3);
        self.under_roof(self.pl.p, p)
    }
    pub fn lob_time(&self, target: V2) -> f32 {
        let t = self.tune[LOB_TIME] * (0.55 + 0.45 * ((target - self.pl.p).len() / 8.0).min(1.3));
        // Never flatter than an arc that clears low cover. Tall pillars still catch it.
        t.max((8.0 * 1.55 / self.tune[GRAVITY]).sqrt())
    }

    // ---- step ------------------------------------------------------------

    /// Advances the world. `dt` is in seconds and may cover several substeps.
    pub fn step(&mut self, cmd: &Cmd, dt: f32) {
        self.quiet_t -= dt;
        let mut left = dt.clamp(0.0, 0.1);
        if self.hitstop > 0.0 {
            let h = self.hitstop.min(left);
            self.hitstop -= h;
            left -= h * 0.92;
        }
        left *= self.tune[TIME_SCALE];
        let n = (left / SUBSTEP).ceil().max(1.0);
        let h = left / n;
        let mut c = *cmd;
        for _ in 0..n as usize {
            self.substep(&c, h);
            c.fire = false;
            c.lob = None;
            c.dash = None;
            c.big = None;
            c.pick = 0;
            c.order = None;
        }
    }

    fn substep(&mut self, cmd: &Cmd, dt: f32) {
        self.t += dt;
        self.time += dt;
        self.wave_t += dt;
        self.rise = (self.rise + dt * 1.7).min(1.0);
        self.grid_t -= dt;
        if self.grid_t <= 0.0 { if self.site.on { self.map_site() } else { self.grid_t = 0.18; self.rebuild_grid() } }
        self.step_term(dt);
        self.step_doors(dt);
        self.step_light(dt);
        self.step_blaze(dt);
        self.denied = (self.denied - dt).max(0.0);
        for q in self.says.iter_mut() { q.2 -= dt }
        self.orders(dt);
        for c in self.cover.iter_mut() { c.flash = (c.flash - dt).max(0.0) }
        self.director(dt);
        self.step_player(cmd, dt);
        self.step_discs(dt);
        self.step_seeker(cmd, dt);
        self.step_shots(dt * 0.5);
        self.step_shots(dt * 0.5);
        self.step_rockets(dt);
        self.step_drive(dt);
        self.step_mates(cmd, dt);
        self.step_aside(dt);
        self.step_recon(dt);
        self.step_watch(dt);
        self.step_chief(dt);
        self.step_shield(dt);
        self.step_tactics(dt);
        self.step_fog(dt);
        self.step_bombs(dt);
        self.step_enemies(dt);
        self.step_barrels(dt);
        self.step_orbs(dt);
        self.step_panes(dt);
        for i in 0..MAX_BLASTS {
            if self.blasts[i].live {
                self.blasts[i].t -= dt;
                if self.blasts[i].t <= 0.0 {
                    self.blasts[i].live = false;
                    let b = self.blasts[i];
                    self.explode(b);
                }
            }
        }
        for i in 0..MAX_PICKUPS {
            if !self.picks[i].live { continue }
            self.picks[i].t -= dt;
            let d = self.pl.p - self.picks[i].p;
            if self.picks[i].t <= 0.0 { self.picks[i].live = false }
            else if self.remote.on { self.contest_pick(i) }
            else if d.len() < 1.0 && self.pl.alive { self.take_pick(i) }
        }
    }

    fn step_player(&mut self, cmd: &Cmd, dt: f32) {
        if !self.pl.alive { self.pl.v = V2::ZERO; return }
        let cap = self.disc_cap();
        let pl = &mut self.pl;
        pl.inv = (pl.inv - dt).max(0.0);
        pl.dash_cd = (pl.dash_cd - dt).max(0.0);
        pl.fire_cd = (pl.fire_cd - dt).max(0.0);
        pl.lob_cd = (pl.lob_cd - dt).max(0.0);
        pl.big_cd = (pl.big_cd - dt).max(0.0);
        pl.fire_buf = (pl.fire_buf - dt).max(0.0);
        pl.flow_hold = (pl.flow_hold - dt).max(0.0);
        pl.gun_cd -= dt;
        pl.spray = (pl.spray - dt * 1.6).max(0.0);
        pl.quiet += dt;
        pl.up_t += dt;
        pl.slide = (pl.slide - dt).max(0.0);
        pl.jump_buf = (pl.jump_buf - dt).max(0.0);
        if pl.pending > 0 {
            pl.reload -= dt * (1.0 + 0.06 * pl.flow);
            if pl.reload <= 0.0 { pl.pending -= 1; pl.ammo = (pl.ammo + 1).min(cap); pl.reload = 0.42 }
        } else { pl.reload = 0.42 }
        let flying = self.discs.iter().any(|d| d.live && !d.child) || self.seeker.state != D_READY;
        if self.pl.flow_hold <= 0.0 && !(flying && self.load.con(PERPETUAL)) { self.pl.flow = (self.pl.flow - 0.8 * dt).max(0.0) }

        self.step_fall(dt);
        let up = self.pl.fall_t <= 0.0;
        let mv = if up { cmd.mv.clamp_len(1.0) } else { V2::ZERO };
        if cmd.aim.len2() > 0.01 { self.pl.face = cmd.aim.norm() } else if mv.len2() > 0.04 && self.pl.fire_cd <= 0.0 { self.pl.face = mv.norm() }
        if let Some(d) = cmd.dash {
            if up && self.pl.dash_cd <= 0.0 && self.pl.dash_t <= 0.0 {
                let d = if d.len2() > 0.01 { d.norm() } else if mv.len2() > 0.04 { mv.norm() } else { self.pl.face };
                self.pl.dash_dir = d;
                self.pl.dash_t = DASH_TIME;
                self.pl.dash_cd = DASH_COOLDOWN;
                if self.load.has(DASH_LOAD) && self.seeker.state == D_CHARGE { self.seeker.cd -= 1.5 }
                self.pl.dash_hit = false;
                self.emit(EV_DASH, self.pl.p, 0.4, d, 0.0, 0.0);
                if self.load.has(DASH_LOAD) && self.pl.pending > 0 { self.pl.pending -= 1; self.pl.ammo = (self.pl.ammo + 1).min(cap) }
            }
        }
        self.pl.sprint = cmd.sprint && mv.len2() > 0.2 && !cmd.gun && !self.pl.winded && self.site.hand == 0;
        if up { self.step_stance(cmd) }
        self.step_breath(dt);
        if self.pl.dash_t > 0.0 {
            self.pl.dash_t -= dt;
            self.pl.v = self.pl.dash_dir * self.tune[DASH_SPEED];
            if self.pl.dash_t <= 0.0 { self.pl.v = self.pl.dash_dir * self.tune[MOVE_SPEED] }
            if self.load.has(DASH_BLADE) {
                for i in 0..MAX_ENEMIES {
                    let e = self.en[i];
                    if !e.live || !e.foe || e.spawn > 0.0 || e.stun > 0.3 || (e.p - self.pl.p).len() > e.r + self.pl.r + 0.35 { continue }
                    let n = (e.p - self.pl.p).norm() * 0.5 + self.pl.dash_dir;
                    let lvl = self.load.c(DASH_BLADE);
                    self.en[i].v += n.norm() * (13.0 * self.tune[KNOCKBACK] / e.mass.sqrt());
                    self.en[i].kb = 0.5;
                    self.en[i].stun = 0.5;
                    self.hurt(i, 12.0 * lvl, S_DASH, n.norm(), 0);
                    if self.load.con(SLIPSTREAM) { self.pl.dash_cd = 0.12 }
                }
            }
        } else {
            let heavy = self.burden(self.pl.weapon, self.pl.spin);
            let want = mv * (self.tune[MOVE_SPEED] * if self.pl.sprint { 1.0 + (SPRINT - 1.0) * (0.25 + self.pl.breath * 2.2).min(1.0) } else if self.pl.winded { heavy * 0.88 } else { heavy } * self.stance_pace());
            let k = 1.0 - decay(self.tune[MOVE_ACCEL] * if self.pl.slide > 0.0 { 0.32 } else if self.pl.z > self.pl.ground { 0.45 } else { 1.0 }, dt);
            self.pl.v = self.pl.v.lerp(want, k);
        }
        if cmd.jump && up { self.pl.jump_buf = 0.12 }
        if self.pl.jump_buf > 0.0 && self.pl.z <= self.pl.ground + 0.01 {
            self.pl.jump_buf = 0.0;
            self.pl.vz = self.tune[JUMP] * if self.load.has(SPRINGS) { 1.32 } else { 1.0 };
            self.emit(EV_JUMP, self.pl.p, self.pl.z, V2::ZERO, 0.0, 0.0);
        }
        let mut p = self.pl.p + self.pl.v * dt;
        // Feet that nearly make a ledge are let up onto it.
        let feet = self.pl.z + if self.pl.z > self.pl.ground { 0.22 } else { 0.02 };
        // From up on a crate a jump would clear a tall wall: only Spring Boots may.
        let feet = if self.load.has(SPRINGS) { feet } else { feet.min(HIGH - 0.1) };
        if let Some((n, c)) = self.push_out(&mut p, self.pl.r, feet) {
            let vn = self.pl.v.dot(n);
            // A shoulder against a door, at a run.
            if c != usize::MAX && self.cover[c].door() && vn < -6.5 {
                let dash = self.pl.dash_t > 0.0;
                self.hit_solid(c, if dash { 34.0 } else { 16.0 } * (1.0 + self.load.c(KICKER)));
                self.pl.v += n * 7.0;
                self.pl.dash_t = 0.0;
                self.pl.slide = 0.15;
                self.noise(p, 7.0);
            }
            if vn < 0.0 { self.pl.v -= n * vn }
            if c != usize::MAX { self.shove(c, n, mv, dt) }
            // A second pass settles inside corners between two covers.
            self.push_out(&mut p, self.pl.r, feet);
        }
        if self.site.on && feet > 0.3 && !self.me().climbs { p = self.fenced(p) }
        self.pl.p = p;
        let mut ground = 0.0f32;
        self.each(p.y - 0.16, p.y + 0.16, |_, c| { if c.live && c.h <= feet && (p.x - c.p.x).abs() < c.hx + 0.16 && (p.y - c.p.y).abs() < c.hy + 0.16 { ground = ground.max(c.h) } false });
        self.pl.ground = ground;
        if self.pl.z > self.pl.ground || self.pl.vz > 0.0 {
            self.pl.z += self.pl.vz * dt;
            self.pl.vz -= self.tune[GRAVITY] * dt;
        }
        if self.pl.z <= self.pl.ground && self.pl.vz <= 0.0 {
            if self.pl.vz < -3.0 { self.emit(EV_LAND, p, self.pl.ground, V2::ZERO, self.pl.ground, 0.0); self.grid_t = 0.0 }
            self.pl.z = self.pl.ground;
            self.pl.vz = 0.0;
        }
        self.step_legs(dt);
        if self.duck_due() { self.take_cover() }
        self.step_focus(cmd, dt);
        self.step_knife(cmd, dt);
        self.gun(cmd, dt);

        if cmd.fire {
            self.pl.fire_buf = 0.14;
            self.pl.buf_dir = self.assisted(cmd.aim.norm(), self.tune[AIM_ASSIST].max(cmd.assist), self.tune[DISC_SPEED]);
            self.pl.buf_power = if cmd.power > 0.0 { cmd.power } else { 1.0 };
            if self.pl.ammo <= 0 { self.emit(EV_EMPTY, p, 0.4, V2::ZERO, 0.0, 0.0) }
        }
        if self.pl.fire_buf > 0.0 && self.pl.fire_cd <= 0.0 && self.pl.ammo > 0 && self.pl.buf_dir.len2() > 0.5 {
            self.pl.fire_buf = 0.0;
            let (d, w) = (self.pl.buf_dir, self.pl.buf_power);
            self.shoot(d, w);
        }
        if let Some(want) = cmd.big { self.big_bomb(want) }
        self.lob_cmd(cmd.kind, cmd.lob, p);
    }

    /// A grenade, flash, smoke or mine thrown or laid from where `pl` stands, out
    /// of what `pl` carries. The host's own throw and a guest's (`guest_throw`) are
    /// this one function.
    pub fn lob_cmd(&mut self, kind: u8, lob: Option<V2>, p: V2) {
        if let Some(want) = lob.filter(|_| kind >= crate::traps::FLOOR) { self.lay_trap(kind, want) }
        else if let Some(want) = lob.filter(|_| kind != 0) {
            let left = if kind == crate::tactics::FLASH { self.pl.flashes } else { self.pl.smokes };
            if self.pl.lob_cd <= 0.0 && left > 0 {
                if kind == crate::tactics::FLASH { self.pl.flashes -= 1 } else { self.pl.smokes -= 1 }
                let to = self.lob_target(want);
                let t = self.lob_time(to);
                self.pl.lob_cd = self.lob_cooldown();
                self.pl.face = (to - self.pl.p).norm();
                self.toss(self.pl.p, 0.6 + self.pl.z, to, t, kind, OWN_PLAYER);
                self.emit(EV_LOB, self.pl.p, 0.6, to, 0.0, 0.0);
            } else { self.emit(EV_EMPTY, p, 0.4, V2::ZERO, 1.0, 0.0) }
        } else if let Some(want) = lob {
            if self.pl.lob_cd <= 0.0 && (self.pl.nades > 0 || self.lab) {
                self.pl.nades -= 1;
                let to = self.lob_target(want);
                let (r, m) = self.boom();
                let t = self.lob_time(to);
                self.pl.lob_cd = self.lob_cooldown();
                self.pl.face = (to - self.pl.p).norm();
                self.throw(self.pl.p, 0.6 + self.pl.z, to, t, r, 26.0 * m, OWN_PLAYER, self.load.n[SKIP_LOB], self.load.has(CLUSTER));
                self.emit(EV_LOB, self.pl.p, 0.6, to, 0.0, 0.0);
            } else {
                self.emit(EV_EMPTY, p, 0.4, V2::ZERO, 1.0, 0.0);
            }
        }
    }

    /// The hall is open for good, and the card is of no use.
    pub fn unlock_hall(&mut self) {
        self.locked = false;
        for c in self.cover.iter_mut() { c.locked = false }
        for k in self.picks.iter_mut() { if k.kind == PK_CARD { k.live = false } }
    }

    #[cfg(test)]
    pub fn step_only_doors(&mut self) { self.step_doors(1.0 / 60.0) }
    /// Doors slide aside for the people who work here and shut behind them.
    fn step_doors(&mut self, dt: f32) {
        // Whoever slipped in behind somebody needs no card any more: there may
        // be no other way out of where the next door leads.
        if self.locked && !self.card && self.pl.alive && self.place[Self::cell(self.pl.p)] == crate::level::HALL {
            self.unlock_hall();
        }
        for i in 0..self.top {
            if !self.cover[i].live || !self.cover[i].door() { continue }
            let c = self.cover[i];
            let near = |p: V2, r: f32| (p.x - c.p.x).abs() < c.hx + r && (p.y - c.p.y).abs() < c.hy + r;
            let open = self.held_open(c.p) || self.en.iter().any(|e| e.live && e.spawn <= 0.0 && e.kind != DUMMY && near(e.p, 0.95)) || (c.h < 0.5 && self.pl.alive && near(self.pl.p, 0.5)) || ((!c.locked || self.card) && self.mates.iter().any(|m| m.live && near(m.p, 0.95))) || (c.locked && self.card && near(self.pl.p, 1.2)) || (!c.locked && self.pl.alive && near(self.pl.p, 0.85)) || (c.h < 0.5 && self.jammed(&c));
            if c.locked && !self.card && c.h > 0.5 && self.pl.alive && near(self.pl.p, 0.6) {
                if self.denied <= 0.0 { self.emit(EV_EMPTY, c.p, 0.8, V2::ZERO, 4.0, 0.0) }
                self.denied = 1.2;
            }
            let k = (c.open + if open { 7.0 } else { -3.0 } * dt).clamp(0.0, 1.0);
            self.cover[i].open = k;
            let h = if k > 0.45 { 0.0 } else { HIGH };
            if h != c.h { self.cover[i].h = h; self.grid_t = 0.0; self.relight(c.p); self.emit(EV_DOOR, c.p, 0.8, V2::ZERO, 0.0, (c.surf == Surf::Steel) as u8 as f32) }
        }
    }

    fn big_bomb(&mut self, want: V2) {
        if !(self.pl.bigs > 0 || self.lab) || self.pl.big_cd > 0.0 { self.emit(EV_EMPTY, self.pl.p, 0.4, V2::ZERO, 1.0, 0.0); return }
        let to = self.lob_target(want);
        let (r, m) = self.boom();
        let t = self.lob_time(to) * 1.25;
        self.pl.bigs -= 1;
        self.pl.big_cd = BIG_COOLDOWN * 0.85f32.powi(self.load.n[QUICK_LOB] as i32);
        self.pl.face = (to - self.pl.p).norm();
        self.throw(self.pl.p, 0.6 + self.pl.z, to, t, r * 1.75, 60.0 * m, OWN_PLAYER, 0, false);
        if let Some(b) = self.bombs.iter_mut().find(|b| b.live && b.t == 0.0 && b.target == to) { b.big = true }
        self.emit(EV_LOB, self.pl.p, 0.6, to, 0.0, 1.0);
    }

    fn end_disc(&mut self, i: usize, caught: bool) {
        let d = self.discs[i];
        self.discs[i].live = false;
        if caught {
            if !d.child { self.pl.ammo = (self.pl.ammo + 1).min(self.disc_cap()) }
            self.add_flow(if self.load.has(MITT) { 2.0 } else { 1.0 });
            self.emit(EV_CATCH, d.p, 0.45, V2::ZERO, self.pl.flow, 0.0);
        } else {
            if !d.child { self.pl.pending += 1 }
            self.emit(EV_FIZZLE, d.p, 0.45, V2::ZERO, 0.0, 0.0);
        }
    }

    fn bank(&mut self, i: usize, n: V2, bumper: bool) {
        self.discs[i].banks += if bumper { 2 } else { 1 };
        self.discs[i].left -= 1;
        self.discs[i].life = self.discs[i].life.max(0.7);
        let d = self.discs[i];
        self.best_bank = self.best_bank.max(d.banks);
        self.emit(EV_BANK, d.p, 0.45, n, d.banks as f32, bumper as u8 as f32);
        if self.load.has(ARC) && (!d.child || self.load.con(TESLA)) {
            let k = if self.load.con(TESLA) { 2.0 } else { 1.0 };
            self.zap(d.p, 5.0 * self.load.c(ARC) * k);
        }
        if self.load.has(SPLIT_BANK) && !d.child && !d.split {
            self.discs[i].split = true;
            let speed = d.v.len();
            self.discs[i].v = d.v.rot(-0.17);
            let slot = self.discs.iter().position(|x| !x.live);
            if let Some(s) = slot {
                self.discs[s] = Disc { v: d.v.norm().rot(0.28) * speed, child: true, split: true, dmg: d.dmg * 0.65, r: d.r * 0.8, trail: [d.p; TRAIL], ..self.discs[i] };
            }
        }
    }

    fn step_discs(&mut self, dt: f32) {
        let drag = decay(self.tune[DISC_DRAG], dt);
        for i in 0..MAX_DISCS {
            if !self.discs[i].live { continue }
            let mut d = self.discs[i];
            d.age += dt;
            d.life -= dt;
            d.last_t = (d.last_t - dt).max(0.0);
            d.v = d.v * drag;
            if self.load.has(SEEKER) && d.banks > 0 {
                // Steer without changing speed, toward the best target ahead.
                let mut best = (0.35f32, V2::ZERO);
                for e in self.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && !(e.id == d.last && d.last_t > 0.0)) {
                    let to = e.p - d.p;
                    let l = to.len();
                    let s = to.norm().dot(d.v.norm()) - l * 0.05;
                    if l < 7.0 && s > best.0 { best = (s, to.norm()) }
                }
                if best.1 != V2::ZERO {
                    let sp = d.v.len();
                    let turn = wrap_angle(best.1.angle() - d.v.angle()).clamp(-1.0, 1.0) * (2.6 * self.load.c(SEEKER)) * dt;
                    d.v = d.v.norm().rot(turn) * sp;
                }
            }
            d.p += d.v * dt;
            d.trail_t -= dt;
            if d.trail_t <= 0.0 {
                d.trail_t += 0.014;
                d.trail.copy_within(0..TRAIL - 1, 1);
            }
            d.trail[0] = d.p;
            let mut p = d.p;
            let hit = self.push_out(&mut p, d.r, 0.45);
            d.p = p;
            self.discs[i] = d;
            self.scare(d.p, 1.4, 2.0 * dt);
            if let Some((n, c)) = hit {
                let vn = d.v.dot(n);
                if vn < 0.0 {
                    let bumper = c != usize::MAX && self.cover[c].surf == Surf::Bumper;
                    let e = self.tune[RESTITUTION] * if bumper { 1.12 } else { 1.0 };
                    // Restitution acts along the normal, so glancing banks keep pace.
                    let v = d.v - n * (vn * (1.0 + e));
                    self.discs[i].v = v.clamp_len(52.0);
                    if c != usize::MAX {
                        self.cover[c].flash = 0.12;
                        self.hit_solid(c, 18.0);
                    }
                    self.bank(i, n, bumper);
                }
            }
            self.disc_hits(i);
            let d = self.discs[i];
            if !d.live { continue }
            let near = (d.p - self.pl.p).len();
            let reach = self.pl.r + d.r + if self.load.has(MITT) { 1.0 } else { 0.35 };
            if self.pl.alive && near < reach && (d.banks > 0 || d.age > 0.4) && !(d.banks > 0 && d.age < 0.1) { self.end_disc(i, true); continue }
            if d.life <= 0.0 || d.left < 0 || d.v.len2() < 9.0 || !d.p.ok() { self.end_disc(i, false) }
        }
    }

    /// True when a hit from direction `dir` lands on this enemy's armour.
    pub fn blocked(e: &Enemy, dir: V2) -> bool {
        let from = (-dir).angle();
        match e.kind {
            WARDEN => e.stun <= 0.0 && wrap_angle(from - e.face).abs() < 1.05,
            BOSS => {
                let a = (from - e.wob).rem_euclid(2.0944);
                e.state != 5 && a < 0.92
            }
            _ => false,
        }
    }

    fn inside(&self, p: V2, r: f32) -> V2 { v2(p.x.clamp(-self.hw + r, self.hw - r), p.y.clamp(-self.hh + r, self.hh - r)) }

    fn disc_hits(&mut self, i: usize) {
        for j in 0..MAX_ENEMIES {
            let d = self.discs[i];
            let e = self.en[j];
            if !e.live || !e.foe || e.spawn > 0.0 || e.z > 1.1 || (e.id == d.last && d.last_t > 0.0) { continue }
            let to = e.p - d.p;
            let l = to.len();
            if l >= e.r + d.r { continue }
            let n = if l > 1e-3 { to * (1.0 / l) } else { d.v.norm() };
            let dir = d.v.norm();
            let vn = d.v.dot(n);
            self.discs[i].last = e.id;
            self.discs[i].last_t = 0.12;
            self.discs[i].p = self.inside(e.p - n * (e.r + d.r), d.r);
            if vn > 0.0 { self.discs[i].v = d.v - n * (vn * 1.85) }
            if Self::blocked(&e, n) {
                self.emit(EV_CLANG, d.p, 0.6, -n, 0.0, 0.0);
                self.en[j].v += n * (3.0 / e.mass);
                self.bank(i, -n, false);
                continue;
            }
            let heat = 1.0 + d.banks as f32 * (self.tune[BANK_HEAT] + 0.3 * self.load.c(HOT_BANK));
            let push = vn.max(4.0) * 0.42 * self.tune[KNOCKBACK] * (1.0 + 0.7 * self.load.c(HEAVY)) / e.mass;
            self.en[j].v += dir * push + n * push * 0.4;
            self.en[j].kb = 0.32;
            if self.load.has(CRYO) { self.en[j].chill = 2.6 }
            if d.banks > 0 { self.add_flow(0.4 + 0.2 * d.banks as f32) }
            self.hitstop = self.hitstop.max((0.012 + 0.008 * d.banks as f32).min(0.05) * self.tune[HITSTOP]);
            self.hurt(j, d.dmg * heat, S_DISC, dir, d.banks);
            // An enemy is a surface too, but it does not add heat.
            self.discs[i].left -= 1;
            // Fast clean kills keep most of the disc's line.
            if !self.en[j].live { self.discs[i].v = d.v.lerp(self.discs[i].v, 0.35).norm() * (d.v.len() * 0.94) }
            return;
        }
        let d = self.discs[i];
        for j in 0..MAX_BARRELS {
            let b = self.barrels[j];
            if !b.live { continue }
            let to = b.p - d.p;
            if to.len() >= 0.45 + d.r { continue }
            let n = to.norm();
            let vn = d.v.dot(n);
            if vn <= 0.0 { continue }
            self.discs[i].v = d.v - n * (vn * 1.7);
            self.discs[i].p = self.inside(b.p - n * (0.46 + d.r), d.r);
            self.barrels[j].v += (d.v.norm() * 0.6 + n).norm() * (vn * 0.55 * self.tune[KNOCKBACK]).max(3.0);
            if b.fuse < 0.0 { self.barrels[j].fuse = 0.85; self.emit(EV_FUSE, b.p, 0.8, V2::ZERO, 0.0, 0.0) } else { self.barrels[j].fuse = b.fuse.min(0.02) }
            return;
        }
        for j in 0..MAX_ORBS {
            let o = self.orbs[j];
            if !o.live || o.friendly || (o.p - d.p).len() > o.r + d.r + 0.12 { continue }
            self.orbs[j].friendly = true;
            self.orbs[j].v = d.v.norm() * 13.0;
            self.orbs[j].life = 2.0;
            self.emit(EV_REFLECT, o.p, 0.6, d.v.norm(), 0.0, 0.0);
        }
    }

    fn step_bombs(&mut self, dt: f32) {
        let g = self.tune[GRAVITY];
        for i in 0..MAX_BOMBS {
            if !self.bombs[i].live { continue }
            let mut b = self.bombs[i];
            b.t += dt;
            b.p += b.v * dt;
            b.z += b.vz * dt - 0.5 * g * dt * dt;
            b.vz -= g * dt;
            let mut land = b.z <= 0.0;
            // A falling bomb lands on whatever cover is under it. A rising one
            // clears the block beside the thrower, so lobbing from cover works.
            if b.vz < 0.0 {
                for c in self.cover.iter().filter(|c| c.live) {
                    if b.z < c.h && (b.p.x - c.p.x).abs() < c.hx && (b.p.y - c.p.y).abs() < c.hy { land = true; b.z = c.h }
                }
            }
            let mut p = b.p;
            let (w, h) = (self.hw - 0.2, self.hh - 0.2);
            if p.x.abs() > w { p.x = p.x.clamp(-w, w); b.v.x = -b.v.x * 0.6 }
            if p.y.abs() > h { p.y = p.y.clamp(-h, h); b.v.y = -b.v.y * 0.6 }
            // Indoors there is a roof: a tall wall stops a throw.
            if self.portal.live && b.t > 0.03 {
                if let Some((n, _)) = self.push_out(&mut p, 0.12, HIGH - 0.1) {
                    let vn = b.v.dot(n);
                    if vn < 0.0 { b.v = (b.v - n * (vn * 1.4)) * 0.5; b.target = p + b.v * (b.time - b.t).max(0.0) }
                    if b.big { land = true }
                }
            }
            b.p = p;
            self.bombs[i] = b;
            if !land { continue }
            if b.kind != 0 { self.bombs[i].live = false; self.go_off(b.p, b.kind, b.owner); continue }
            self.explode(Blast { live: false, t: 0.0, p: b.p, z: b.z.max(0.0), r: b.r, dmg: b.dmg, owner: b.owner, big: b.big, shock: 0 });
            if b.cluster {
                let skip = if self.load.con(CARPET) { 1 } else { 0 };
                let a0 = self.rng.range(0.0, 6.28);
                for k in 0..3 {
                    let to = b.p + from_angle(a0 + k as f32 * 2.0944) * (b.r * 0.95);
                    self.throw(b.p, 0.5, to, 0.42, b.r * 0.62, b.dmg * 0.5, b.owner, skip, false);
                }
            }
            if b.skips > 0 {
                let t = 0.4;
                self.bombs[i].skips -= 1;
                self.bombs[i].cluster = false;
                self.bombs[i].z = b.z.max(0.0) + 0.02;
                self.bombs[i].vz = 0.5 * g * t;
                self.bombs[i].v = b.v.norm() * (b.r * 0.9 / t);
                self.bombs[i].target = b.p + b.v.norm() * (b.r * 0.9);
                self.bombs[i].t = 0.0;
                self.bombs[i].time = t;
                self.emit(EV_BOUNCE, b.p, 0.0, V2::ZERO, 0.0, 0.0);
            } else {
                self.bombs[i].live = false;
            }
        }
    }

    fn step_barrels(&mut self, dt: f32) {
        for i in 0..MAX_BARRELS {
            if !self.barrels[i].live { continue }
            let mut b = self.barrels[i];
            // A pushed one stops where it is left; a kicked one rolls on.
            b.v = b.v * decay(if b.v.len() < 2.4 { 3.0 } else { 0.95 }, dt);
            let mut p = b.p + b.v * dt;
            if let Some((n, _)) = self.push_out(&mut p, 0.45, 0.0) {
                let vn = b.v.dot(n);
                if vn < 0.0 { b.v -= n * (vn * 1.6) }
            }
            b.p = p;
            // Shove: walking into a barrel rolls it.
            let d = b.p - self.pl.p;
            if self.pl.alive && d.len() < 0.45 + self.pl.r { b.p = self.pl.p + d.norm() * (0.45 + self.pl.r); b.v += d.norm() * (self.pl.v.len() * 10.0 * dt).min(2.0); if self.pl.dash_t > 0.0 && b.v.len() < 12.0 { b.v = d.norm() * 13.0 } }
            for (j, o) in self.barrels.iter_mut().enumerate().filter(|(j, o)| *j != i && o.live) {
                let d = b.p - o.p;
                let l = d.len();
                if l < 0.88 && l > 0.01 { let n = d * (1.0 / l); let q = (0.88 - l) * 0.5; b.p += n * q; o.p -= n * q; let v = (b.v - o.v).dot(n); if v < 0.0 { b.v -= n * (v * 0.8); o.v += n * (v * 0.8) } let _ = j; }
            }
            if b.fuse >= 0.0 { b.fuse -= dt }
            self.barrels[i] = b;
            if b.fuse < 0.0 && b.fuse > -0.9 {
                self.barrels[i].live = false;
                let (r, m) = self.boom();
                self.explode(Blast { live: false, t: 0.0, p: b.p, z: 0.3, r: r * 1.1, dmg: 32.0 * m, owner: OWN_BARREL, big: false, shock: 0 });
            }
        }
    }

    fn step_orbs(&mut self, dt: f32) {
        for i in 0..MAX_ORBS {
            if !self.orbs[i].live { continue }
            let mut o = self.orbs[i];
            o.life -= dt;
            o.p += o.v * dt;
            let mut p = o.p;
            if let Some((n, c)) = self.push_out(&mut p, o.r * 0.6, o.z) {
                if c != usize::MAX && self.cover[c].frail() { self.hit_solid(c, 5.0) }
                self.smash(p, 0.4);
                // Some rounds skip off the wall and fly on, slower.
                let (vn, sp) = (o.v.dot(n), o.v.len());
                if o.from != 0 && !o.banked && vn < 0.0 && (-vn < sp * 0.5 || self.rng.f() < 0.25) {
                    o.p = p;
                    o.v = (o.v - n * (vn * 2.0)) * 0.7;
                    o.life = o.life.min(0.3);
                    o.banked = true;
                    self.orbs[i] = o;
                    self.emit(EV_RICO, p, o.z, n, 1.0, 0.0);
                    continue;
                }
                self.orbs[i].live = false;
                self.emit(EV_FIZZLE, o.p, o.z, V2::ZERO, 1.0, 0.0);
                continue;
            }
            if o.life <= 0.0 { self.orbs[i].live = false; continue }
            self.orbs[i] = o;
            // Enemy rounds hit whoever stands in the way: that is the crossfire.
            let ours = o.side == crate::side::TEAM_SIDE;
            if !o.friendly && !ours && self.hit_mate(o.p, o.r, 6.0, o.v.norm()) { self.orbs[i].live = false; continue }
            if o.friendly || o.life < 3.95 {
                for j in 0..MAX_ENEMIES {
                    let e = self.en[j];
                    if e.live && e.id != o.from && !(ours && !e.foe) && e.spawn <= 0.0 && (e.p - o.p).len() < e.r + o.r && e.z < 1.2 && !(o.z > LOW && self.low(&e, o.p - o.v)) {
                        self.orbs[i].live = false;
                        if o.friendly { self.hurt(j, 14.0, S_ORB, o.v.norm(), 0) } else { let k = self.side_dmg(o.side, j, 6.0); self.hurt_by(j, k, o.v.norm(), o.side) }
                        break;
                    }
                }
            }
            if self.orbs[i].live && !o.friendly && !ours && !o.over && self.pl.alive && (o.p - self.pl.p).len() < o.r + self.pl.r * 0.8 && self.pl.z < o.z {
                if self.sidestep(o.v.norm()) { self.orbs[i].over = true } else if self.struck(i) { self.orbs[i].live = false }
            }
        }
    }

    pub fn orb(&mut self, p: V2, v: V2, from: u16, z: f32, arm: u8, side: u8) {
        if let Some(o) = self.orbs.iter_mut().find(|o| !o.live) { *o = Orb { live: true, p, v, life: 4.0, friendly: false, r: if from == 0 { 0.22 } else { 0.15 }, from, z, arm, side, banked: false, over: false } }
    }

    // ---- enemies ---------------------------------------------------------

    fn step_enemies(&mut self, dt: f32) {
        let pace = self.tune[ENEMY_SPEED];
        self.sort_sides();
        for i in 0..MAX_ENEMIES {
            if !self.en[i].live { continue }
            if self.en[i].spawn > 0.0 { self.en[i].spawn -= dt; continue }
            if self.asleep(i) { self.en[i].v = V2::ZERO; continue }
            {
                let e = &mut self.en[i];
                e.flash = (e.flash - dt).max(0.0);
                e.chill = (e.chill - dt).max(0.0);
                e.stun = (e.stun - dt).max(0.0);
                e.kb = (e.kb - dt).max(0.0);
                e.held = (e.held - dt).max(0.0);
                e.fear = (e.fear.min(1.8) - 0.32 * dt).max(0.0);
                e.way_t -= dt;
                if e.z > 0.0 || e.vz > 0.0 {
                    e.z += e.vz * dt;
                    e.vz -= self.tune[GRAVITY] * dt;
                    if e.z <= 0.0 { e.z = 0.0; e.vz = 0.0 }
                }
            }
            let slow = if self.en[i].chill > 0.0 { 0.5 } else { 1.0 };
            let mut want = V2::ZERO;
            if self.en[i].stun <= 0.0 && (self.en[i].z <= 0.05 || self.en[i].kind == IMP) && self.pl.alive && !(on(FREEZE) && self.en[i].foe) { want = self.think(i, dt * slow * pace) * (slow * pace) }
            if !self.en[i].live { continue }
            let e = &mut self.en[i];
            if e.z <= 0.05 {
                if e.kb > 0.0 { e.v = e.v * decay(1.5, dt) } else {
                    let grip = if e.state == C_RAM { 5.0 } else { 9.0 };
                    e.v = e.v.lerp(want, 1.0 - decay(grip, dt));
                }
            }
            e.v = e.v.clamp_len(26.0);
            let (v, r, z) = (e.v, e.r, e.z);
            let mut p = e.p + v * dt;
            if let Some((n, c)) = self.push_out(&mut p, r, z) {
                let vn = v.dot(n);
                if vn < 0.0 {
                    let launched = self.en[i].kb > 0.0;
                    self.en[i].v = v - n * (vn * if launched { 1.5 } else { 1.0 });
                    let e = self.en[i];
                    if e.state == C_RAM && -vn > 6.0 {
                        // A dodged ram dazes the charger and wrecks what it hit.
                        self.en[i].state = C_DAZE;
                        self.en[i].t = 1.5;
                        self.en[i].v = n * 3.0;
                        self.emit(EV_SLAM, p - n * r, 0.6, n, 12.0, 1.0);
                    }
                    if launched && -vn > 5.5 {
                        let dmg = (-vn - 4.0) * 2.1 * self.tune[SLAM] * (1.0 + 0.8 * self.load.c(WRECKER));
                        self.emit(EV_SLAM, p - n * r, 0.6, n, dmg, 0.0);
                        self.en[i].kb *= 0.5;
                        self.slam(i, dmg, -n);
                    }
                    if c != usize::MAX && self.cover[c].frail() && -vn > 5.5 { self.hit_solid(c, 40.0) }
                    // The widest ones lean on a crate until it gives.
                    else if c != usize::MAX && self.cover[c].frail() && (e.r > 0.55 || self.grid[Self::cell(e.p)] == FAR) && self.rng.f() < 0.07 { self.hit_solid(c, 5.0) }
                }
                self.push_out(&mut p, r, z);
            }
            self.en[i].p = p;
            let l = self.en[i].v.len();
            self.en[i].walk += l * dt / (0.75 + 0.12 * l);
        }
        // Enemy against enemy, then enemy against player.
        for i in 0..MAX_ENEMIES {
            if !self.en[i].live || self.en[i].spawn > 0.0 || self.asleep(i) { continue }
            for j in i + 1..MAX_ENEMIES {
                let (a, b) = (self.en[i], self.en[j]);
                if !a.live { break }
                if !b.live || b.spawn > 0.0 || (a.z - b.z).abs() > 0.9 { continue }
                let d = b.p - a.p;
                let l2 = d.len2();
                let rr = a.r + b.r;
                if l2 >= rr * rr { continue }
                let l = l2.sqrt();
                let n = if l > 1e-3 { d * (1.0 / l) } else { from_angle(a.wob) };
                let (ia, ib) = (1.0 / a.mass, 1.0 / b.mass);
                let sep = n * ((rr - l) / (ia + ib));
                self.en[i].p -= sep * ia;
                self.en[j].p += sep * ib;
                let vn = (b.v - a.v).dot(n);
                if vn < 0.0 {
                    let hot = a.kb > 0.0 || b.kb > 0.0;
                    let imp = -(1.0 + if hot { 0.7 } else { 0.0 }) * vn / (ia + ib);
                    self.en[i].v -= n * (imp * ia);
                    self.en[j].v += n * (imp * ib);
                    if hot && -vn > 6.0 && self.load.has(DOMINO) {
                        let dmg = (-vn - 3.0) * 2.0 * self.tune[SLAM];
                        self.emit(EV_SLAM, a.p + n * a.r, 0.6, n, dmg, 0.0);
                        self.en[i].kb = 0.3;
                        self.en[j].kb = 0.3;
                        self.slam(i, dmg * 0.6, -n);
                        self.slam(j, dmg, n);
                    }
                }
            }
            for j in 0..MAX_BARRELS {
                let (e, b) = (self.en[i], self.barrels[j]);
                if !e.live || !b.live { continue }
                let d = b.p - e.p;
                if d.len() < e.r + 0.45 && e.z < 0.8 {
                    let n = d.norm();
                    self.barrels[j].p = e.p + n * (e.r + 0.45);
                    let vn = e.v.dot(n).max(0.0);
                    self.barrels[j].v += n * vn * 0.8;
                    // A rolling barrel takes the legs from under people.
                    if b.v.dot(-n) > 3.5 && e.kind != BOSS && e.stun <= 0.0 { self.en[i].stun = 0.9; self.en[i].v += b.v * 0.4; self.emit(EV_SLAM, e.p, 0.4, n, 4.0, 0.0) }
                    if b.fuse < 0.0 && vn > 9.0 { self.barrels[j].fuse = 0.05 }
                    else if b.fuse > 0.0 && b.v.len() > 5.0 { self.barrels[j].fuse = b.fuse.min(0.02) }
                }
            }
            if self.mixed { self.maul(i, dt) }
            let e = self.en[i];
            if e.live && e.kind != DUMMY && (e.z - self.pl.z).abs() < 0.7 && self.pl.alive {
                let d = self.pl.p - e.p;
                if d.len() < e.r + self.pl.r {
                    let n = d.norm();
                    let blade = self.pl.dash_t > 0.0;
                    if !blade { self.pl.p = self.inside(e.p + n * (e.r + self.pl.r), self.pl.r) }
                    if e.foe && matches!(e.kind, HOUND | MITE) && self.fend_off(i) { continue }
                    if e.foe && e.stun <= 0.0 && e.state != C_DAZE && e.kb <= 0.0 && matches!(e.kind, MITE | CHARGER | WARDEN | BOSS | HOUND | DEMON) { self.by = BY_TOUCH; self.hurt_player(1, n) }
                }
            }
        }
    }

    fn slam(&mut self, i: usize, dmg: f32, dir: V2) {
        let e = self.en[i];
        if e.live && e.chill > 0.0 && self.load.con(SHATTER) {
            self.en[i].chill = 0.0;
            self.emit(EV_SHATTER, e.p, 0.6, V2::ZERO, 0.0, 0.0);
            let (r, m) = self.boom();
            self.blast(0.02, e.p, 0.4, r * 0.75, 14.0 * m, OWN_PLAYER);
            self.hurt(i, dmg * 1.6, S_SLAM, dir, 0);
        } else {
            self.hurt(i, dmg, S_SLAM, dir, 0);
        }
    }

    /// Enemy behaviour. Returns the wanted velocity.
    fn think(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let s = &STATS[e.kind as usize];
        let to = self.prey(&e) - e.p;
        let dist = to.len();
        let dir = to.norm();
        let turn = |face: f32, want: f32, rate: f32| face + wrap_angle(want - face).clamp(-rate * dt, rate * dt);
        self.en[i].cd -= dt;
        self.en[i].t -= dt;
        if e.state == T_GIVE { self.en[i].face = turn(e.face, dir.angle(), 4.0); return V2::ZERO }
        self.sense(i, dt);
        let e = self.en[i];
        if e.beat == crate::woods::BUNKER { return self.think_bunker(i, dt) }
        // Whoever has not seen the player lately goes looking.
        let fights = e.info < FIGHT || e.fear > e.nerve || e.state >= C_TELL || e.kind == BOSS || e.kind == DUMMY;
        if e.wound { return self.think_wounded(i, dt) }
        match e.kind {
            ENGINEER => return self.think_engineer(i, dt),
            MEDIC | PRIEST => return self.think_healer(i, dt),
            TURRET => return self.think_turret(i, dt),
            HOUND if e.id == self.dog && self.dog != 0 => return self.think_dog(i, dt),
            HOUND | IMP | DEMON => return self.think_beast(i, dt, dist, dir),
            _ => {}
        }
        if matches!(e.state, T_SNEAK | T_STAB) { return self.think_sneak(i, dt) }
        if e.state == crate::tactics::T_SHOVE { return self.think_shove(i, dt) }
        if e.state == crate::watch::T_CALL { return if self.site.on { self.think_site_call(i, dt) } else { self.think_call(i, dt) } }
        if e.state == T_UP { return self.think_runner(i, dt) }
        if e.state == T_DRAG { return self.think_drag(i, dt) }
        if e.state == T_FETCH && !(e.info < 2.0 && dist < 9.0) { return self.think_fetch(i, dt) }
        if !fights { return if e.kind == GUARD && e.role != R_HUNT { self.think_guard(i, dt) } else { self.seek(i, dt) } }
        if matches!(e.state, T_SEEK | T_FETCH) { self.en[i].state = T_PICK }
        let path = if e.prey && (self.site.on || e.rival != 0) { let at = e.p + to; let d = self.walk(i, at); if d == V2::ZERO { dir } else { d } } else { self.path(e.p, e.r) };
        match e.kind {
            MITE => {
                self.en[i].face = path.angle();
                // Mites are the only ones that rush, and even they scatter.
                if e.fear > e.nerve { return (-dir + dir.perp() * 0.6).norm() * s.speed }
                let sway = path.perp() * ((self.t * 2.2 + e.wob).sin() * 0.45);
                (path + sway).norm() * s.speed
            }
            CHARGER if e.state >= C_TELL => match e.state {
                C_TELL => {
                    // Track for the first half of the tell, then commit.
                    if self.en[i].t > 0.3 { self.en[i].aim = dir; self.en[i].face = dir.angle() }
                    if self.en[i].t <= 0.0 { self.en[i].state = C_RAM; self.en[i].t = 0.8; self.en[i].v = e.aim * 14.0 }
                    -e.aim * 0.8
                }
                C_RAM => {
                    if self.en[i].t <= 0.0 { self.en[i].state = T_PICK; self.en[i].cd = 2.4 }
                    e.aim * 15.0
                }
                _ => {
                    if self.en[i].t <= 0.0 { self.en[i].state = T_PICK; self.en[i].cd = 2.0; self.en[i].fear = 1.2 }
                    V2::ZERO
                }
            },
            _ if e.state == T_STACK => self.think_stack(i, dt),
            DRIFTER | SPITTER | SPLITTER | MORTAR | CHARGER | GUARD => self.think_cover(i, dt, dist, dir, path),
            WARDEN => {
                self.en[i].face = turn(e.face, dir.angle(), 1.9);
                self.shield_arm(i, dt);
                // Walks behind the shield, and digs in while it is being shot at.
                // Snagged on a corner, it shuffles sideways until it is free.
                let slip = if e.v.len() < 0.35 { path.perp() * (1.6 * (self.t * 1.3 + e.wob).sin()) } else { V2::ZERO };
                (path + slip) * (s.speed * if e.fear > e.nerve { 0.25 } else { 1.0 })
            }
            BOSS => self.think_boss(i, dt, path, dir),
            _ => V2::ZERO,
        }
    }
    /// Picks a place to hide: out of the player's sight, near, not shared, and
    /// for a fighter next to a cell it can shoot from. Searches outward over
    /// walkable cells, so a spot is always reachable.
    pub fn pick_cover(&mut self, i: usize, panic: bool) -> bool {
        let e = self.en[i];
        let mut dist = [255u8; CELLS];
        let mut q = [0u16; CELLS];
        let (mut a, mut b) = (0, 1);
        let s = Self::cell(e.p);
        q[0] = s as u16;
        dist[s] = 0;
        let mut best = (1e9f32, usize::MAX, usize::MAX);
        let like = match (e.role, e.kind) { (R_PUSH | R_HUNT, k) if k != MORTAR => 4.2, (_, MORTAR) => 8.0, (_, SPITTER) => 9.0, (_, CHARGER) => 5.0, _ => 7.5 };
        // The longer the player stays quiet, the closer they dare to come.
        let like = like - (self.pl.quiet * 0.5).min(3.0);
        // Out in the open they keep further off.
        let like = if self.site.on && e.kind != CHARGER { like * 1.4 } else { like } / (k(CLOSE) * self.fury(&e));
        // The map of what is seen is the player's. After somebody else, they
        // look for themselves, and not as far.
        let other = e.prey && (self.site.on || e.rival != 0);
        let foe = if other { self.prey(&e) } else { self.pl.p };
        let reach = if panic || other { 9 } else { 24 };
        let shows = |w: &World, c: usize| if other { !w.wall[c] && (Self::centre(c) - foe).len() < SIGHT && w.los(Self::centre(c), foe, CHEST, 0.1) } else { w.seen[c] };
        while a < b {
            let c = q[a] as usize;
            a += 1;
            let (x, y) = (c % GW, c / GW);
            let p = Self::centre(c);
            if !self.wall[c] && (e.kind != GUARD || e.role == R_HUNT || (p - self.camp(&e)).len() < 5.6) && !shows(self, c) {
                let far = (p - foe).len();
                // What it costs at the very least; a place that cannot win
                // needs no closer look.
                let least = if panic { dist[c] as f32 * 1.6 - far * 0.35 } else { dist[c] as f32 * 0.55 + (far - like).abs() * 0.9 };
                // Behind a half wall it is enough to stand up.
                let half = least - 1.01 < best.0 && far < SIGHT && self.half_cover(p, foe).is_some() && self.los(p, foe, CHEST, 0.1);
                let mut peek = if half { c } else { usize::MAX };
                let mut seen = 0;
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= GW as i32 || ny >= GH as i32 { continue }
                    let j = ny as usize * GW + nx as usize;
                    if shows(self, j) && (dx == 0 || dy == 0 || peek == usize::MAX) { seen += 1; if peek == usize::MAX { peek = j } }
                }
                if panic || peek != usize::MAX {
                    let mut score = dist[c] as f32 * if panic { 1.6 } else { 0.55 } + seen as f32 * 0.25;
                    if panic { score -= far * 0.35 } else { score += (far - like).abs() * 0.9 }
                    if far < 3.0 { score += 8.0 }
                    let bearing = (p - foe).norm();
                    if half { score -= 1.0 }
                    // Everyone has a side to come from.
                    if !panic && e.role != R_NONE { score += wrap_angle(bearing.angle() - e.slot).abs() * if e.task >= TASK_LEFT { 4.5 } else { 2.4 } }
                    for (k, o) in self.en.iter().enumerate() {
                        if k == i || !o.live || o.kind == BOSS || o.kind == MITE { continue }
                        if (o.goal - p).len2() < 2.0 { score += 7.0 }
                        // Spread around the player: two angles make a crossfire.
                        if !panic && (o.goal - foe).norm().dot(bearing) > 0.8 { score += 1.3 }
                    }
                    score += ((c * 7 + e.id as usize * 13) % 11) as f32 * 0.12;
                    if score < best.0 { best = (score, c, if peek == usize::MAX { c } else { peek }) }
                }
            }
            if dist[c] >= reach { continue }
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx >= GW || ny >= GH { continue }
                let j = ny * GW + nx;
                if dist[j] != 255 || self.wall[j] { continue }
                // Open ground costs nothing here but shows up in the choice of route.
                dist[j] = dist[c] + 1;
                q[b] = j as u16;
                b += 1;
            }
        }
        if best.1 == usize::MAX { return false }
        self.en[i].goal = Self::centre(best.1);
        self.en[i].peek = Self::centre(best.2);
        self.en[i].way_t = 0.0;
        true
    }

    /// Next step on the shortest walk from `p` to `goal` for the player's side,
    /// to whom the hall is closed until they have the card.
    pub fn route(&self, p: V2, goal: V2, r: f32) -> V2 {
        let shut = self.locked && !self.card && self.place[Self::cell(goal)] != crate::level::HALL;
        self.route_by(p, goal, r, if shut { WAY_NO_HALL } else { WAY_ANY })
    }
    /// In front of the player and in their sight.
    pub fn glared(&self, c: usize) -> bool {
        let d = Self::centre(c) - self.pl.p;
        self.seen[c] && d.dot(self.pl.face) > 0.45 * d.len()
    }
    /// The same for anybody. `how` may rule out where the player is looking,
    /// or the hall behind its locked doors.
    pub fn route_by(&self, p: V2, goal: V2, r: f32, how: u8) -> V2 {
        let sly = how == WAY_UNSEEN;
        let over = how == WAY_OVER;
        if (how == WAY_ANY || over) && (goal - p).len2() < 400.0 && self.passable(p, goal, r * 0.92, over) { return goal }
        let mut dist = [FAR; CELLS];
        let mut q = [0u16; CELLS];
        let (mut a, mut b) = (0, 1);
        let (s, t) = (Self::cell(goal), Self::cell(p));
        q[0] = s as u16;
        dist[s] = 0;
        for j in self.ways_out(s, goal) { if let Some(j) = j { dist[j] = 1; q[b] = j as u16; b += 1 } }
        while a < b && dist[t] == FAR {
            let c = q[a] as usize;
            a += 1;
            let (x, y) = (c % GW, c / GW);
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx >= GW || ny >= GH { continue }
                let j = ny * GW + nx;
                if dist[j] != FAR || (self.wall[j] && j != t && !(over && self.rail[j])) || (sly && j != t && self.glared(j)) || (how == WAY_NO_HALL && self.place[j] == crate::level::HALL) { continue }
                dist[j] = dist[c] + 1;
                q[b] = j as u16;
                b += 1;
            }
        }
        // Follow the field a few cells and aim for the last one in a clear line.
        let Some(mut c) = self.step_down(&dist, p, r, over) else { return if sly { p } else { goal } };
        let mut best = Self::centre(c);
        for _ in 0..6 {
            let (x, y) = (c % GW, c / GW);
            let mut next = c;
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < GW && ny < GH && dist[ny * GW + nx] < dist[next] { next = ny * GW + nx }
            }
            if next == c { break }
            c = next;
            if !self.passable(p, Self::centre(c), (r * 0.85).min(0.45), over) { break }
            best = Self::centre(c);
        }
        best
    }
    pub fn walk(&mut self, i: usize, goal: V2) -> V2 {
        let e = self.en[i];
        if e.way_t <= 0.0 || (e.way - e.p).len2() < 0.04 {
            self.en[i].way = self.route_by(e.p, goal, e.r, if e.state == T_SNEAK { WAY_UNSEEN } else { WAY_ANY });
            self.en[i].way_t = 0.2;
        }
        let d = self.en[i].way - e.p;
        if d.len() < 0.12 { V2::ZERO } else { d.norm() }
    }

    /// The way every armed enemy fights: hide, wait for a lull, step out, aim,
    /// fire a burst, get back. Enough incoming fire breaks any of those off.
    fn think_cover(&mut self, i: usize, dt: f32, dist: f32, dir: V2, path: V2) -> V2 {
        let e = self.en[i];
        let speed = STATS[e.kind as usize].speed;
        let foe = self.prey(&e);
        let path = if e.kind == GUARD && e.role != R_HUNT { (self.camp(&e) - e.p).clamp_len(1.0) } else { path };
        let clear = dist < self.eyes(&e) && self.sight(e.p, foe, if e.prey { CHEST } else { self.eye() }, 0.14);
        // In plain sight, and not down behind a half wall either.
        let bare = clear && (e.state == T_HIDE || e.fear > e.nerve) && self.half_cover(e.p, foe).is_none();
        let look = |f: f32, d: V2, rate: f32| f + wrap_angle(d.angle() - f).clamp(-rate * dt, rate * dt);
        if e.fear > e.nerve && e.state != T_RUN && !(e.state == T_HIDE && !bare) {
            if self.pick_cover(i, true) { self.en[i].state = T_RUN; self.en[i].t = 2.5; if self.rng.f() < 0.2 { self.say(e.p, SAY_PINNED) } }
        }
        let busy = self.en.iter().enumerate().filter(|(k, o)| *k != i && o.live && (T_OUT..=T_FIRE).contains(&o.state)).count();
        // Covering fire is never waited for.
        let most = if self.site.on { (self.wave as usize + 2) / 3 + 1 } else { (self.wave as usize + 1) / 4 } + ((self.fury(&e) - 1.0) * 2.0) as usize;
        let token = busy < 1 + most + (e.role == R_COVER) as usize;
        let e = self.en[i];
        match e.state {
            T_PICK => {
                // Face to face there is no time to look for a wall.
                if clear && token && e.cd <= 0.0 && dist < 8.0 && e.fear < e.nerve * 0.6 { self.take_aim(i); if self.en[i].state != T_PICK { return V2::ZERO } }
                if e.role == R_PUSH && !matches!(e.kind, CHARGER | MORTAR | SPITTER) && self.take_shield(i) { return V2::ZERO }
                if self.pick_cover(i, false) {
                    self.en[i].state = T_MOVE;
                    self.en[i].t = 5.0;
                    self.en[i].n = 2 + self.rng.below(2) as u8;
                    V2::ZERO
                } else {
                    // Nowhere to hide: keep away and shoot when possible.
                    self.en[i].face = look(e.face, dir, 7.0);
                    if clear && self.en[i].cd <= 0.0 { self.take_aim(i) }
                    if dist < 6.0 { -dir * speed } else { path * (speed * 0.6) }
                }
            }
            T_MOVE | T_RUN => {
                let d = self.walk(i, e.goal);
                if d != V2::ZERO { self.en[i].face = look(e.face, d, 10.0) }
                let run = e.state == T_RUN;
                if (e.goal - e.p).len() < 0.4 {
                    self.en[i].state = T_HIDE;
                    self.en[i].t = (self.rng.range(0.4, 1.3) + e.fear.min(1.2)) / self.fury(&e);
                } else if e.t <= 0.0 { self.en[i].state = T_PICK }
                else if !run && clear && token && e.cd <= 0.0 && dist < 9.0 && e.fear < e.nerve * 0.5 { self.take_aim(i) }
                // Under covering fire they run.
                d * (speed * if run { 1.45 } else if e.role == R_PUSH && e.info < FIGHT { 1.25 } else { 1.0 })
            }
            T_HIDE => {
                self.en[i].face = look(e.face, (e.peek - e.p) + dir * 0.4, 5.0);
                // Flanked: this is no cover any more.
                if bare && e.cd < 0.0 && e.t < 0.0 || (clear && dist < 3.5) { self.en[i].state = T_PICK; return V2::ZERO }
                if e.kind == MORTAR && e.cd <= 0.0 && dist < 13.0 && e.fear < e.nerve && self.los(e.p, foe, HIGH - 0.1, 0.0) {
                    self.en[i].cd = self.rng.range(3.4, 4.8);
                    let miss = self.rng.dir() * self.rng.range(0.0, 1.0);
                    let target = self.lob_clamp(foe + if e.prey { V2::ZERO } else { self.pl.v * 0.3 } + miss);
                    self.throw(e.p, 0.9, target, 1.35, 2.1, 18.0, if e.side == crate::side::TEAM_SIDE { OWN_PLAYER } else { OWN_ENEMY }, 0, false);
                    self.emit(EV_LOB, e.p, 0.9, target, 1.0, 0.0);
                }
                if e.t <= 0.0 && e.fear < e.nerve * 0.6 {
                    if e.n == 0 || e.kind == MORTAR {
                        // Move on, so nobody can wait them out in one place.
                        self.en[i].t = 1.0;
                        if e.kind != MORTAR || self.rng.f() < 0.3 { self.en[i].state = T_PICK }
                    } else if token && e.cd <= 0.0 { self.en[i].state = T_OUT; self.en[i].t = 1.6; self.en[i].n -= 1 }
                    else { self.en[i].t = 0.25 }
                }
                let back = e.goal - e.p;
                if back.len() > 0.3 { back.norm() * speed } else { V2::ZERO }
            }
            T_OUT => {
                self.en[i].face = look(e.face, dir, 8.0);
                if clear { self.take_aim(i); return V2::ZERO }
                // Covering fire: at the place they were last seen, to keep them down
                // while somebody else moves up.
                let at = e.last - e.p;
                if e.role == R_COVER && at.len() > 3.0 && at.len() < SIGHT && self.reach(e.p, at.norm(), at.len(), CHEST) > at.len() - 1.6 {
                    self.take_aim(i);
                    if self.en[i].state == T_AIM { self.en[i].blind = true; self.en[i].aim = at.norm(); self.en[i].burst += 3 }
                    return V2::ZERO;
                }
                if e.t <= 0.0 { self.en[i].state = T_PICK }
                let d = e.peek - e.p;
                if d.len() > 0.15 { d.norm() * (speed * 0.8) } else { path * (speed * 0.5) }
            }
            T_AIM => {
                let dir = if e.blind && !clear { (e.last - e.p).norm() } else { dir };
                self.en[i].face = look(e.face, dir, 9.0);
                if self.en[i].t > 0.2 { self.en[i].aim = dir }
                if !clear && !e.blind && e.t > 0.1 { self.en[i].state = T_OUT; self.en[i].t = 0.8 }
                else if self.en[i].t <= 0.0 { self.en[i].state = T_FIRE; self.en[i].t = 0.0 }
                V2::ZERO
            }
            _ => {
                if self.en[i].t <= 0.0 {
                    if e.burst == 0 {
                        self.en[i].cd = self.rng.range(1.0, 2.2) / self.haste(&e) * if e.role == R_COVER || e.arm == 1 { 0.6 } else { 1.0 };
                        self.en[i].blind = false;
                        self.en[i].state = T_RUN;
                        self.en[i].t = 2.0;
                        return V2::ZERO;
                    }
                    self.en[i].burst -= 1;
                    self.en[i].t = if e.arm == 1 { 0.085 } else { 0.12 };
                    if e.kind == SPITTER { self.laser(i); return V2::ZERO }
                    // A burst follows the player only a little, so stepping aside works.
                    let a = e.aim.angle() + if e.blind && !clear { 0.0 } else { wrap_angle(dir.angle() - e.aim.angle()).clamp(-0.05, 0.05) };
                    let aim = from_angle(a);
                    self.en[i].aim = aim;
                    let wide = if e.kind == GUARD { 0.045 } else { 0.085 } + if e.arm == 1 { 0.03 } else { 0.0 } + if e.blind { 0.05 } else { 0.0 };
                    let wide = wide / k(MARKS);
                    let mut shot = aim.rot(self.rng.range(-wide, wide));
                    // One bullet is enough, so the first one of a fight goes
                    // past: there is always a crack before there is a hit.
                    if !self.site.on && self.quiet_t <= 0.0 && e.side != crate::side::TEAM_SIDE && !e.prey {
                        let off = (0.95 / (e.p - self.pl.p).len().max(2.0)).clamp(0.09, 0.3);
                        shot = aim.rot(if self.rng.f() < 0.5 { off } else { -off });
                    }
                    self.quiet_t = 4.0;
                    let z = self.level(&e);
                    self.orb(e.p + shot * (e.r + 0.1), shot * (ENEMY_SHOT * k(FOE_FAST)), e.id, z, e.arm, e.side);
                    self.emit(EV_SPIT, e.p + shot * e.r, 0.6, shot, 0.0, 0.0);
                }
                V2::ZERO
            }
        }
    }
    /// The height a gun is held at: over a half wall when one is in the way.
    fn level(&self, e: &Enemy) -> f32 { if e.blind || !self.los(e.p, self.prey(e), 0.6, 0.0) { CHEST } else { 0.55 } }
    /// A laser gun: the beam is there at once, along the line it aimed.
    pub fn laser(&mut self, i: usize) {
        let e = self.en[i];
        let l = self.reach(e.p, e.aim, 26.0, self.level(&e));
        let end = e.p + e.aim * l;
        self.emit(EV_LASER, e.p + e.aim * e.r, 0.6, end, 0.0, 0.0);
        self.smash(end, 0.45);
        let z = self.level(&e);
        self.scorch(end, e.aim, z, 1.6);
        self.crack(e.p, end);
        let along = |p: V2, r: f32| { let d = p - e.p; let a = d.dot(e.aim); a > 0.0 && a < l && (d - e.aim * a).len() < r };
        for j in 0..MAX_ENEMIES { if j != i && self.en[j].live && along(self.en[j].p, self.en[j].r) { let k = self.side_dmg(e.side, j, 10.0); self.hurt_by(j, k, e.aim, e.side) } }
        if e.side == crate::side::TEAM_SIDE { return }
        for k in 0..SLOTS { if self.mates[k].live && along(self.mates[k].p, 0.36) { let p = self.mates[k].p; self.hit_mate(p, 0.1, 12.0, e.aim); } }
        if self.pl.alive && self.pl.z < CHEST && along(self.pl.p, 0.34) && !self.saved(e.p) { self.by = BY_LASER; self.hurt_player(1, e.aim) }
    }
    /// Soldiers of the first bases take longer to aim, by the eighth they don't.
    pub fn patience(&self) -> f32 { 1.0 + 0.6 * (1.0 - (self.wave as f32 - 1.0) / 8.0).clamp(0.0, 1.0) }
    /// How aggressive this one is, and how quick to shoot: 1 outside the holodeck.
    pub fn fury(&self, e: &Enemy) -> f32 { if e.foe { k(AGGRESSION) } else { 1.0 } }
    fn haste(&self, e: &Enemy) -> f32 { if e.foe { k(AGGRESSION) * k(TRIGGER) } else { 1.0 } }
    fn take_aim(&mut self, i: usize) {
        let e = self.en[i];
        if on(HOLD) && e.foe { self.en[i].cd = 0.5; self.en[i].state = T_PICK; return }
        let foe = self.prey(&e);
        let dir = (foe - e.p).norm();
        self.en[i].aim = dir;
        if e.kind == CHARGER {
            // The brute rams instead of shooting, and only from close by.
            if (foe - e.p).len() < 7.5 && self.los(e.p, foe, 0.4, e.r * 0.8) {
                self.en[i].state = C_TELL;
                self.en[i].t = 0.7;
                self.emit(EV_CHARGE, e.p, 0.6, dir, 0.0, 0.0);
            } else { self.en[i].state = T_PICK; self.en[i].cd = 1.0 }
            return;
        }
        // Hold fire with a friend close in the line.
        if self.own_in_line(e.side, e.p, dir, (foe - e.p).len()) || self.en.iter().any(|o| o.live && o.id != e.id && !self.hates(e.side, o.side) && { let d = o.p - e.p; let l = d.dot(dir); l > 0.0 && l < 4.0 && (d - dir * l).len() < o.r + 0.2 }) { self.en[i].cd = 0.5; self.en[i].state = T_PICK; return }
        self.en[i].state = T_AIM;
        self.en[i].blind = false;
        self.en[i].t = match e.kind { SPITTER => 0.85, _ if e.rank != 0 => 0.9, GUARD => 0.5, _ => 0.6 } * if self.site.knows && !self.stand.on && e.p.y < 5.0 { self.site.dig.aim } else if self.site.on { 1.0 } else { self.patience() } / self.haste(&e);
        if e.kind == SPITTER { self.emit(EV_CHARGEUP, e.p, 0.6, dir, 0.0, 0.0) }
        self.en[i].burst = match e.kind { SPITTER => 1, GUARD => 4, SPLITTER => 4, _ => 3 } + if e.kind == SPITTER { 0 } else { e.elite as u8 * 2 + (self.wave / 6).min(2) as u8 + e.arm * 7 };
    }

    pub fn lob_clamp(&self, p: V2) -> V2 { v2(p.x.clamp(-self.hw + 0.5, self.hw - 0.5), p.y.clamp(-self.hh + 0.5, self.hh - 0.5)) }

    /// The Weir: three rotating plates, and a fixed cycle that speeds up at half health.
    fn think_boss(&mut self, i: usize, dt: f32, path: V2, dir: V2) -> V2 {
        let e = self.en[i];
        let rage = if e.hp < e.max_hp * 0.5 { 1.35 } else { 1.0 };
        let tier = (self.wave / 5).max(1);
        self.en[i].wob = (e.wob + dt * 0.9 * rage) % std::f32::consts::TAU;
        self.en[i].face = dir.angle();
        match e.state {
            0 => {
                if self.en[i].cd <= 0.0 {
                    let next = 1 + e.n % 4;
                    self.en[i].n = e.n.wrapping_add(1);
                    self.en[i].state = next;
                    self.en[i].t = match next { 1 => 0.75, 2 => 0.8, 3 => 0.5, _ => 0.6 };
                    self.en[i].aim = dir;
                    self.emit(EV_CHARGE, e.p, 1.0, dir, 1.0, 0.0);
                }
                return path * (STATS[BOSS as usize].speed * rage);
            }
            1 => if self.en[i].t <= 0.0 {
                // A ring with one open lane.
                let n = 14 + 4 * tier as usize;
                let open = self.rng.below(n);
                for k in 0..n {
                    if (k + n - open) % n < 3 { continue }
                    let a = from_angle(k as f32 / n as f32 * std::f32::consts::TAU);
                    self.orb(e.p + a * e.r, a * 6.2, 0, 0.55, 0, e.side);
                }
                self.emit(EV_SPIT, e.p, 1.0, V2::ZERO, 1.0, 0.0);
                self.rest(i, 1.5 / rage);
            },
            2 => {
                if self.en[i].t > 0.3 { self.en[i].aim = dir }
                if self.en[i].t <= 0.0 { self.en[i].state = 6; self.en[i].t = 0.75; self.en[i].v = e.aim * 14.0 }
            }
            3 => if self.en[i].t <= 0.0 {
                for _ in 0..3 + tier {
                    let r = self.rng.dir() * self.rng.range(0.0, 3.4);
                    let target = self.lob_clamp(self.pl.p + r);
                    let t = self.rng.range(0.95, 1.5);
                    self.throw(e.p, 1.6, target, t, 1.9, 18.0, OWN_ENEMY, 0, false);
                }
                self.emit(EV_LOB, e.p, 1.6, self.pl.p, 1.0, 0.0);
                self.rest(i, 1.9 / rage);
            },
            4 => if self.en[i].t <= 0.0 {
                for k in 0..2 + tier {
                    if self.alive() > 10 { break }
                    self.spawn(if k == 2 { SPITTER } else { DRIFTER }, false, None);
                }
                // Summoning drops the plates: this is the opening.
                self.en[i].state = 5;
                self.en[i].t = 2.6;
            },
            5 => if self.en[i].t <= 0.0 { self.rest(i, 0.8) },
            _ => {
                if self.en[i].t <= 0.0 { self.rest(i, 1.0 / rage) }
                return e.aim * 14.0;
            }
        }
        V2::ZERO
    }
    fn rest(&mut self, i: usize, cd: f32) { self.en[i].state = 0; self.en[i].cd = cd }

    pub fn take_perk(&mut self, k: usize) {
        if k >= N { return }
        self.load.n[k] = (self.load.n[k] + 1).min(PERKS[k].max);
        if k == PLATING { self.pl.max_hp += 1; self.pl.hp = (self.pl.hp + 2).min(self.pl.max_hp) }
        self.pl.ammo = self.disc_cap();
        self.resupply();
    }

    // ---- autopilot -------------------------------------------------------

    /// Plays the title scene, and drives the balance and soak tests. It fights
    /// the way the game asks: shoot from a corner, reload in cover, bomb what
    /// will not come out, and hunt when nobody is in sight.
    pub fn autopilot(&self, skill: f32) -> Cmd {
        let me = self.pl.p;
        let mut c = Cmd { power: 1.0, ..Cmd::default() };
        let mut flee = V2::ZERO;
        let mut near = (99.0f32, V2::ZERO, usize::MAX);
        let mut hid = (99.0f32, V2::ZERO, usize::MAX);
        let mut aimed = false;
        for (i, e) in self.en.iter().enumerate().filter(|(_, e)| e.live && e.foe && e.spawn <= 0.0 && e.state != T_GIVE) {
            let d = me - e.p;
            let l = d.len();
            let room = 2.4 + e.r * 1.6;
            if l < room && self.los(me, e.p, 0.5, 0.0) { flee += d.norm() * (room - l) }
            if matches!(e.kind, CHARGER | DEMON) && (e.state == C_TELL || e.state == C_RAM) && l < 9.0 {
                let side = if e.aim.perp().dot(d) >= 0.0 { 1.0 } else { -1.0 };
                flee += e.aim.perp() * (1.8 * side);
            }
            if e.kind == HOUND && l < 4.0 { flee += d.norm().perp() * 0.8 }
            if e.kind != BOSS && e.state == T_AIM && l < 12.0 { aimed = true }
            if e.state == T_AIM && l < 12.0 && self.los(me, e.p, 0.6, 0.0) { flee += d.norm().perp() * if e.id % 2 == 0 { 0.9 } else { -0.9 } }
            let lead = e.p + e.v * (l / SHOT_SPEED);
            if self.sight(me, e.p, LOW + 0.05, 0.08) && l < 13.0 && !Self::blocked(e, (e.p - me).norm()) && !self.low(e, me) { if l < near.0 { near = (l, lead, i) } }
            else if l < hid.0 { hid = (l, lead, i) }
        }
        let mut hot = false;
        for o in self.orbs.iter().filter(|o| o.live && !o.friendly) {
            let d = me - o.p;
            let along = d.dot(o.v.norm());
            let off = d - o.v.norm() * along;
            if along > 0.0 && along < 6.0 && off.len() < 0.9 && self.los(me, o.p, 0.55, 0.0) { hot = true; flee += (if off.len() > 0.05 { off.norm() } else { o.v.norm().perp() }) * 1.6 }
        }
        for b in self.bombs.iter().filter(|b| b.live && b.owner == OWN_ENEMY) {
            let d = me - b.target;
            if d.len() < b.r + 0.9 && self.los(me, b.target, 0.6, 0.0) { flee += d.norm() * 2.0 }
        }
        for f in self.fires.iter().filter(|f| f.t > 0.0) { let d = me - f.p; if d.len() < 1.5 { flee += d.norm() * 1.2 } }
        if self.blaze.air > 0.6 { flee += self.out_of_smoke(me) * 1.5 }
        for b in self.barrels.iter().filter(|b| b.live && b.fuse > 0.0) {
            let d = me - b.p;
            if d.len() < 3.8 { flee += d.norm() * 2.0 }
        }
        let tick = (self.t * 3.0) as i32 != ((self.t - SUBSTEP * 2.0) * 3.0) as i32;
        let reloading = self.pl.mag_t > 0.0;
        let mut go = V2::ZERO;
        c.knife = near.0 < 1.5 && (self.t * 4.0) as i32 % 2 == 0;
        if near.2 != usize::MAX {
            c.aim = (near.1 - me).norm();
            c.gun = true;
            c.fire = self.lab && tick && near.0 < 9.0;
            if self.portal.live && self.portal.state == P_READY { go = (self.route(me, self.portal.p, self.pl.r) - me).norm() }
            else if near.0 > 9.0 { go = (self.route(me, near.1, self.pl.r) - me).norm() * 0.6 }
            if reloading || aimed || hot {
                // Step to the nearest open cell that this enemy cannot see.
                let mut best = (9.0f32, V2::ZERO);
                for i in self.cells_near(me, 9.0) {
                    if self.wall[i] { continue }
                    let q = Self::centre(i);
                    if (q.x - me.x).abs() > 9.0 || (q.y - me.y).abs() > 9.0 { continue }
                    let l = (q - me).len();
                    if l < best.0 && l > 0.3 && !self.los(q, near.1, 0.6, 0.1) && self.walkable(me, q, 0.3) { best = (l, q) }
                }
                if best.0 < 2.2 || (reloading && best.0 < 9.0) { go = (best.1 - me).norm() }
            }
        } else if self.portal.live && !reloading && (self.portal.state == P_READY || hid.0 > 6.0) {
            // The way out, or the engineer who keeps it shut.
            let q = self.portal.p;
            let aim = self.en.iter().find(|e| e.live && e.kind == ENGINEER).map_or(q, |e| e.p);
            let (q, aim) = if self.locked && !self.card { (self.card_p, self.card_p) } else { (q, aim) };
            let d = self.route(me, if self.portal.state == P_READY && (q - self.portal.p).len2() < 0.1 { q } else { aim }, self.pl.r) - me;
            go = if (q - me).len() < 0.6 { d } else { d.norm() };
            c.aim = go;
            c.sprint = (q - me).len() > 7.0 && d.len() > 3.0;
            // A detour for a medkit when it is needed and in plain reach: by a
            // roundabout way the choice could flip for ever in a doorway.
            let short = |k: usize| self.pl.stash[k] + self.pl.spare[k] < FILL[k];
            if self.portal.state != P_READY && self.pl.ground == 0.0 && self.wave_t % 40.0 < 28.0 { if let Some(k) = self.picks.iter().find(|k| k.live && self.wants(k.kind) && (k.kind != PK_AMMO || short(self.pl.weapon)) && (k.p - me).len() < 12.0 && self.walkable(me, k.p, 0.36)) { go = (self.route(me, k.p, self.pl.r) - me).norm() } }
            if self.portal.state == P_OPEN && (q - self.portal.p).len2() < 0.1 && self.los(me, q, 0.5, 0.0) { c.gun = true; c.aim = (q - me).norm(); if (q - me).len() < 5.0 { go = V2::ZERO } }
        } else if hid.2 != usize::MAX && !reloading {
            let d = self.route(me, hid.1, self.pl.r) - me;
            go = d.norm();
            c.aim = (hid.1 - me).norm();
            c.sprint = hid.0 > 9.0 && d.len() > 3.0;
            // Beat a raised shield down from a distance.
            if Self::blocked(&self.en[hid.2], (hid.1 - me).norm()) && self.los(me, hid.1, 0.5, 0.0) { c.gun = true; go = go * if hid.0 > 6.0 { 0.5 } else { -0.3 } }
        }
        // Whoever is in sight is measured, and off it goes.
        c.seek = match self.seeker.state { D_READY => near.2 != usize::MAX && !hot, D_LOCK => self.seeker.next != 0 && self.seeker.n < 4, _ => false };
        if self.pl.lob_cd <= 0.0 {
            if hid.2 != usize::MAX && hid.0 > 2.8 && hid.0 < 9.0 { c.lob = Some(hid.1) }
            else if near.2 != usize::MAX && near.0 > 3.5 && near.0 < 9.0 { c.lob = Some(near.1) }
        }
        if self.pl.big_cd <= 0.0 && self.has_big() && self.portal.live && self.portal.state != P_READY && (self.portal.p - me).len() < 9.0 { c.big = Some(self.portal.p) }
        if self.pl.blind > 0.4 { c.gun = false }
        // Far off, only a settled aim is worth the round.
        if near.2 != usize::MAX && near.0 > 9.0 && self.pl.focus < 0.5 { c.gun = false }
        let has = |k: usize| self.has_arm(k) && (if self.pl.weapon == k { self.pl.mag } else { self.pl.stash[k] }) + self.pl.spare[k] > 0;
        let likes = if near.0 < 3.5 { [SHOTGUN, RIFLE, HEAVY_GUN] } else if near.0 > 7.0 { [LASER_GUN, MAGNUM, RIFLE] } else { [RIFLE, HEAVY_GUN, LASER_GUN] };
        // One that is loaded, before one that has to be loaded first.
        let full = |k: usize| (if self.pl.weapon == k { self.pl.mag } else { self.pl.stash[k] }) > 0;
        let want = likes.into_iter().chain([PISTOL]).find(|&k| has(k) && full(k)).or(likes.into_iter().chain([PISTOL]).find(|&k| has(k))).or((0..ARMS.len()).find(|&k| has(k))).unwrap_or(self.pl.weapon);
        // Two empty ones are not swapped to and fro: each swap ends the reload.
        if self.pl.weapon != want && (full(want) || !has(self.pl.weapon)) { c.pick = want as u8 + 1 }
        // A mine it has seen is shot, or stepped round.
        if near.2 == usize::MAX {
            if let Some(k) = self.near_mine(4.0) {
                let d = self.recon.mines[k].p - me;
                if d.len() < 2.4 { flee += -d.norm() * 1.4 }
                if d.len() > 1.2 && self.los(me, me + d, 0.5, 0.0) && !reloading { c.aim = d.norm(); c.gun = true; go = go * 0.6; c.sprint = false }
            }
        }
        // Going back and forth for minutes: a few steps another way.
        if self.portal.live && self.wave_t > 90.0 && self.wave_t % 9.0 > 8.0 { go = go.rot(1.3 + (self.wave_t / 9.0).floor() * 1.1) }
        let wall = v2(-me.x / self.hw, -me.y / self.hh);
        c.mv = (flee * skill + go + wall * (wall.len() * 0.15)).clamp_len(1.0);
        if flee.len() > 1.5 && self.pl.dash_cd <= 0.0 { c.dash = Some(flee) }
        // Snagged on a corner or facing a half wall: over it.
        let snag = go.len2() > 0.3 && self.pl.v.len2() < 0.1 && self.pl.dash_t <= 0.0;
        c.jump = (hot && self.pl.dash_cd > 0.0 && self.pl.ground == 0.0) || snag;
        c
    }
}
