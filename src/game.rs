// RFL (CROSSFLOW until 0.101): ABI glue, screens and the bridge between input, simulation and
// presentation. The simulation (`sim`) and gestures (`input`) are free of any
// host detail, so the same code runs in native tests.
mod audio;
mod blaze;
mod body;
mod clear;
mod coop;
mod fx;
mod hack;
mod heft;
mod knobs;
#[cfg(lab)]
mod lab;
#[cfg(lab)]
mod program;
mod art;
mod finds;
mod hover;
mod style;
mod hunt;
mod input;
mod kit;
mod level;
mod light;
mod mate;
mod math;
mod mesh;
mod perks;
mod range;
mod recon;
mod reflex;
mod render;
mod rocket;
mod seek;
mod sim;
mod fighter;
mod mission;
mod site;
mod team;
mod side;
#[cfg(scene)]
mod scene;
mod stand;
mod story;
mod gate_ui;
mod forge;
mod forge_ui;
mod swarm;
#[cfg(test)]
mod stand_tests;
#[cfg(test)]
mod side_tests;
mod squad;
mod strain;
mod tactics;
mod traps;
mod watch;
mod wires;
mod pane;
mod drive;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod site_tests;
mod tune;
mod allies;
mod chief;
mod wits;
mod touch;
mod woods;
mod works;
mod zone;
mod ui;
mod view;

use audio::*;
use input::*;
use hack::*;
use kit::*;
use level::PLACES;
use mate::*;
use math::*;
use mission::{B_SITE, J_BE};
use perks::*;
use render::{Gfx, Guide};
use seek::*;
use sim::*;
use traps::THROWS;
use tune::*;
use ui::*;

const STEP_RENDER: u32 = 1;
const STEP_SAVE: u32 = 4;
const STEP_POINTS: u32 = 128;
/// Shown on screen; `haps.toml` has the same with a zero after it.
pub const VERSION: &str = "0.104";
const SAVE_WORDS: usize = 128;
const SAVE_MAGIC: u32 = 0x574c_4643; // "CFLW"
const SAVE_VERSION: u32 = 9;
/// Weapons there were up to version 4.
const OLD_ARMS: usize = 6;
/// Upgrades there were in versions 2, 3, 4 and 5, 6, and 7 and 8 of the record.
const OLD_PERKS: [usize; 5] = [28, 33, 34, 36, 39];
/// Tries for a run: a death costs one and starts the same base again.
const TRIES: u32 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen { Title, Team, Play, Perk, Pause, Over, Win }

// Button ids.
const B_PLAY: u16 = 1;
const B_CONT: u16 = 2;
const B_LAB: u16 = 3;
const B_PAUSE: u16 = 4;
const B_RESUME: u16 = 5;
const B_QUIT: u16 = 6;
const B_TUNE: u16 = 7;
const B_CLOSE: u16 = 8;
const B_SWAP: u16 = 9;
const B_RESET: u16 = 10;
const B_STATS: u16 = 11;
const B_ENDLESS: u16 = 12;
const B_KEYS: u16 = 13;
const B_JUMP: u16 = 14;
const B_ARMS: u16 = 15;
const B_WEAPON: u16 = 16;
const B_THROW: u16 = 17;
const B_HITS: u16 = 18;
const B_AGAIN: u16 = 19;
const B_GUARD: u16 = 23;
const B_KNIFE: u16 = 24;
const B_CORNER: u16 = 25;
const B_FF: u16 = 327;
/// A run with some of the team, how many of them, and time while placing them.
const B_RUN: u16 = 328;
const B_FEWER: u16 = 329;
const B_MORE: u16 = 330;
const B_SLOW: u16 = 331;
const B_FEEL: u16 = 332;
const B_STILL: u16 = 333;
const B_SEEK: u16 = 26;
const B_CARD: u16 = 20;
const B_RANGE: u16 = 27;
/// Title: play with a friend. Asks the page to open its multiplayer panel.
const B_FRIEND: u16 = 334;
const STEP_OPEN_MULTIPLAYER: u32 = 8;
const B_RAID: u16 = 28;
/// Rows of the squad's menu, and the four of them at the top.
const B_ORDER: u16 = 50;
/// From here on a right click is a long one: it sends whoever is closest.
const LONG: f32 = 0.3;
/// So far the mouse has to go before it counts as dragged.
const PULL: f32 = 14.0;
/// The right button is down: for how long, who would go, where to, how long
/// until that is worked out again, on whom and where on the screen it went
/// down, and whether that one has been dragged away since. The left button marks
/// the edges of a sector of fire meanwhile: the first, and whether one is given.
#[derive(Clone, Copy)]
struct Hold { t: f32, k: Option<usize>, to: V2, again: f32, on: Option<usize>, start: V2, drag: bool, edge: Option<V2>, given: bool }
const B_PICK: u16 = 60;
/// From `mission::B_SITE` up to here, and from 64 to 99, buttons are the compound's.
const B_LAST_SITE: u16 = 39;
const B_TAB: u16 = 30;
const B_PRESET: u16 = 40;
const B_SLIDER: u16 = 100;
const B_PANEL: u16 = 200;

// One-time control hints.
const HINTS: [(&str, &str); 14] = [
    ("Push the right thumb toward an enemy and hold to fire", ""), // names the shoot keys, see `shoot_hint`
    ("Drag the left side to move", "Move with WASD"),
    ("One hit kills, armor saves you once: stay behind walls", "One hit kills, armor saves you once: stay behind walls"),
    ("Pull the Throw button to where it should land, and let go", "Hold E to aim a grenade, let go to throw. F is the big bomb"),
    ("Dodge gets you out of the way. Push the left thumb all the way to run", "Press a direction twice to sprint"),
    ("Walk at a green half wall and tap Jump. Behind one you duck by yourself", "Left Shift: crouch behind half walls and crates. Again: lie flat. Again: up"),
    ("Hold Disc: it locks on to everybody in sight. Let go and it gets them all", "Hold Q: the disc locks on to everybody in sight. Let go and it gets them all"),
    ("Get the key card, open the portal hall, stop the engineer, enter the portal", "Get the key card, open the portal hall, stop the engineer, enter the portal"),
    ("Tap the weapon at the bottom to change it. More lie in the rooms", "Keys 5 to 0 change weapon. More lie in the rooms"),
    ("Stand still and face an enemy: after two seconds one shot is enough", "With the mouse, hold the crosshair on an enemy: after two seconds one shot is enough"),
    ("Sneak up behind an enemy who has not seen you and tap Knife", "Sneak up behind an enemy who has not seen you and press V"),
    ("Hold Knife near an enemy: they join you. If they saw you, only perhaps", "Hold V near an enemy: they join you. If they saw you, only perhaps"),
    ("Tap one of your squad at the top, then tap where they should go", "1 to 4 picks one of your squad, right click sends them. Hold it: whoever is closest goes. Or drag one, or point at one"),
    ("Tap Hack at a computer. Untangle the wires, then tap in the green", "Press V at a computer. Untangle the wires, then V when the marker is in the green"),
];
/// Said by `World::say`.
const SAID: [&str; 30] = ["Cover me!", "Covering!", "Grenade!", "There!", "Lost him!", "Go round the back!", "I'm hit!", "Surround him!", "Going left!", "Going right!", "I'll keep him down!", "Contact!", "Moving!", "Right behind you!", "Clear!", "I'm down!", "Building cover!", "Hang on!", "Holding fire!", "Firing at will!", "Can't do that!", "I know the way!", "Haven't found it yet.", "Careful, a mine!", "I'll take a look.", "Don't shoot!", "We only want to go home.", "You don't know what's in there.", "We never wanted to fight you.", "It wasn't us who opened it."];
/// The rooms as they say them, in the order of `PLACES`.
const WHERE: [&str; 12] = ["He's here!", "In the yard!", "In the corridor!", "In the office!", "In the barracks!", "In the infirmary!", "In the depot!", "In the laboratory!", "In the chapel!", "In the portal hall!", "In the canteen!", "He's out in the open!"];
/// From `tactics`, after the rooms.
const CALLS: [&str; 26] = ["Get those boxes over here!", "Flashbang!", "Smoke!", "Masks on!", "Go, go, go!", "My eyes!", "That way is locked!", "I'm calling it in!", "Intruder alert!", "All clear.", "Mine! Stay back!", "Nice try!", "Nobody in there.", "One in there!", "Two in there!", "They're all in there!", "I'll cut that line.", "There's a computer here!", "I'll look through the window.",
    "The line is dead!", "I'll run up and tell them!", "The line is cut.", "The gate is open.", "This gate reports to the house. Cut its line first.", "Man down!", "We're out!"];
const HINT_ORDER: [usize; 14] = [13, 1, 7, 0, 2, 11, 10, 5, 6, 4, 3, 9, 8, 12];
/// Seconds a hint stays up when nobody follows it, and rests before it returns.
const HINT_TIME: f32 = 11.0;
const HINT_REST: f32 = 40.0;
const H_SHOOT: u32 = 0;
const H_MOVE: u32 = 1;
const H_COVER: u32 = 2;
const H_BOMB: u32 = 3;
const H_SPRINT: u32 = 4;
const H_JUMP: u32 = 5;
const H_DISC: u32 = 6;
const H_PORTAL: u32 = 7;
const H_WEAPON: u32 = 8;
const H_FOCUS: u32 = 9;
const H_KNIFE: u32 = 10;
const H_TURN: u32 = 11;
const H_MATE: u32 = 12;
const H_HACK: u32 = 13;

#[derive(Clone, Copy, Default)]
struct Record { wave: u32, score: u32, runs: u32, wins: u32, hints: u32, bank: u32 }
#[derive(Clone, Copy)]
struct Snapshot {
    live: bool, wave: u32, hp: i32, max_hp: i32, score: u32, kills: u32, load: Loadout, lab: bool,
    tries: u32, seed: u64, own: u16, weapon: usize, spare: [i32; ARMS.len()], stash: [i32; ARMS.len()], nades: i32, bigs: i32, turners: i32,
    /// Kinds of the followers, plus one.
    mate: [u8; MAX_MATES],
}
const SNAP0: Snapshot = Snapshot { live: false, wave: 1, hp: 2, max_hp: 2, score: 0, kills: 0, load: Loadout::new(), lab: false, tries: TRIES, seed: 0, own: 1, weapon: 0, spare: SPARE, stash: [0; ARMS.len()], nades: 2, bigs: 1, turners: 0, mate: [0; MAX_MATES] };
/// First word of the part of the record that version 3 added.
const MORE: usize = 18 + N + COUNT;
/// What has been built and what is there to build with, where nothing was before.
const FORGE: usize = CREW - 7;
/// The word and the bit where the workshop's parts of a weapon are kept. The bank
/// sits between the first ten and the grenade launcher.
fn mod_at(k: usize) -> (usize, usize) { if k < 10 { (FORGE + k / 2, k % 2 * 16) } else { (FORGE + 6, (k - 10) * 16) } }
/// The team for the compound, in the last words of all.
const CREW: usize = SAVE_WORDS - team::TEAM;

#[repr(C, align(16))]
struct Game {
    header: [u32; 32],
    input: [u32; 32],
    scene: [u32; 32],
    touch: [u32; 32],
    save: [u32; SAVE_WORDS],
    pcm: [i16; MAX_FRAMES * 2],
    ui: Ui,
    gfx: Gfx,
    world: World,
    fx: fx::Fx,
    synth: Synth,
    view: view::View,
    gest: Gestures,
    screen: Screen,
    panel: bool,
    tab: usize,
    stats: bool,
    offer: [u8; 3],
    t: f32,
    screen_t: f32,
    quiet: f32,
    calm: f32,
    was_active: bool,
    was_touch: bool,
    /// Where the row of buttons under the team is.
    row_y: f32,
    size: [f32; 3],
    save_due: bool,
    rec: Record,
    snap: Snapshot,
    marked: bool, // physics was edited during this run
    new_best: bool,
    seed: u32,
    mouse: V2,
    pad_aim: V2,
    pad: bool,
    /// Steered with sticks, which have no key to reload with.
    sticks: bool,
    /// Soldiers along on this run, how many to take next time, and whether
    /// the team screen is about a run.
    crew: u8,
    take: u8,
    crewing: bool,
    /// The right button slows time, whose turn it is to be placed, and whom
    /// the order of this step is for.
    slow: bool,
    turn: u8,
    /// The right button while it is down.
    hold: Option<Hold>,
    hover: hover::Hover,
    /// How early that menu comes (`hover::FEELS`, or off), and whether the screen
    /// is to move less.
    feel: u8,
    still: bool,
    reading: finds::Reading,
    art: art::Art,
    /// The left button went down for an edge: no shooting until it is up.
    mute: bool,
    /// The next right click is for all of them.
    all_go: bool,
    touch_ui: [(u16, u16, V2); 4], // touch id + 1, button id, start
    drag: u16,
    aim_dir: V2,
    lob_at: Option<V2>,
    /// The button is down over the pins of a computer.
    dragging: bool,
    hint_t: f32,
    hint_now: Option<usize>,
    /// When each hint may come back.
    hint_at: [f32; 14],
    ms: [f32; 2],
    renders: u32,
    ijkl: bool,
    wide: bool, // the host delivers Ö and Ä
    tapped: [f32; 4], // when each move key last went down
    sprint: bool,
    run_t: f32,
    jump: bool,
    all: bool, // every weapon from the start, for testing
    easy: bool, // six hits instead of one
    manual: bool, // no shots without being asked
    threat_t: f32, // how long somebody dangerous has been in view
    mouse_t: f32, // since the mouse was last used
    tries: u32,
    /// Whether this base has cost a try already, and for how long to say that
    /// one came back.
    fell: bool, back: bool,
    lob_big: bool, // the throw being aimed with a key is the big bomb
    knife: bool, // the touch button is down
    seek: bool, // the disc button is down
    lab_q: bool,
    note: (f32, u8), // seconds since something was picked up, and what
    gate: bool, // the mission that was picked is the gate
    /// The workshop is open, at which weapon, what is at home, and what came last.
    shop: bool, shop_arm: usize, bank: i32, brought: i32,
    raise: bool, // what to build is being chosen
    /// What is being placed: turned by hand to one of eight directions, where a
    /// finger left it, and which finger that is.
    way_to: Option<u8>, plan_p: V2, plan_f: u16,
    /// The throw button: where the finger went down, how far it is by now, and
    /// the pull when it was let go.
    pull: Option<(V2, V2)>, thrown: Option<V2>,
    toss: u8, // what E or the Grenade button throws: 0 grenade, 1 flash, 2 smoke
    big: bool, // touch throws the big bomb instead of a grenade
    pick: u8,
    wheel_t: f32,
    who: u8, // who gets the next order, a bit for each of the squad
    who_t: f32, // since they were picked
    num_t: f32, // how long the number has been held
    menu: Option<V2>, // the squad's menu is open, and where
    place: Option<u8>, // waiting for a place to be pointed at, for this job
    spot: Option<V2>,
    job: Option<u8>,
    /// The compound: the five, which of them is being changed, the map, and
    /// how far the view leans towards what the mouse is on.
    team: [team::Fighter; team::TEAM],
    sel: usize,
    map: bool,
    map_y: f32,
    sent: Option<(V2, Option<u16>)>,
    lean: V2,
    zoom: f32,
    /// Two humans on the test ground: the session, the packet buffers, and
    /// where the camera looks.
    co: coop::Coop,
    net: coop::Net,
    cam: V2,
    /// "Play with a friend" was pressed: told to the page once, on that step.
    friend: bool,
}

/// What the menu offers: a job, and what it is called.
struct Orders { rows: [(u8, Txt); 8], n: usize }

// Zero-initialised so the buffers cost no bytes in the module. `init` writes
// every field whose starting value is not all zeroes.
static mut GAME: std::mem::MaybeUninit<Game> = std::mem::MaybeUninit::zeroed();

fn game() -> &'static mut Game { unsafe { &mut *(&raw mut GAME).cast::<Game>() } }

#[no_mangle]
pub extern "C" fn init(seed: i32, role: i32) -> u32 {
    let g = game();
    unsafe { std::ptr::write(&mut g.co, coop::Coop::new()) }
    g.world = World::new();
    g.fx = fx::Fx::new();
    g.synth = Synth::new();
    g.view = view::View::new();
    g.gest = Gestures::new();
    g.screen = Screen::Title;
    g.offer = [255; 3];
    g.lob_at = None;
    g.hold = None;
    g.hover = hover::HOVER0;
    g.reading = finds::READING0;
    unsafe { std::ptr::write(&mut g.art, art::Art::new()) }
    g.aim_dir = v2(1.0, 0.0);
    g.snap = SNAP0;
    g.team = team::FIRST_TEAM;
    g.zoom = 1.0;
    g.note = (9.0, 0);
    g.who = u8::MAX;
    g.who_t = 9.0;
    g.take = 2;
    g.seed = seed as u32 ^ 0x5bd1_e995;
    g.header[0] = 0x5741_534d;
    g.header[1] = 1;
    g.header[2] = g.input.as_ptr() as usize as u32;
    g.header[3] = g.scene.as_ptr() as usize as u32;
    g.header[4] = g.gfx.ops.as_ptr() as usize as u32;
    g.header[8] = g.gfx.draws.as_ptr() as usize as u32;
    g.header[10] = g.ui.ops.as_ptr() as usize as u32;
    g.header[14] = g.net.inb.as_ptr() as usize as u32;
    g.header[15] = coop::NET_CAP as u32;
    g.header[17] = g.net.out.as_ptr() as usize as u32;
    g.header[18] = coop::NET_CAP as u32;
    g.header[20] = g.save.as_ptr() as usize as u32;
    g.header[21] = (SAVE_WORDS * 4) as u32;
    g.header[22] = g.pcm.as_ptr() as usize as u32;
    g.header[24] = RATE;
    g.header[31] = g.touch.as_ptr() as usize as u32;
    g.world.deadly = true;
    g.gfx.init();
    g.demo();
    // A session that starts as host or guest goes straight to the test ground.
    if role == 1 || role == 2 { g.coop_enter(role as u32, seed as u32) }
    g.header.as_ptr() as usize as u32
}

#[no_mangle]
pub extern "C" fn step(dt_ms: f32) -> u32 { game().step(dt_ms) }

#[no_mangle]
pub extern "C" fn write_save() -> u32 { game().write_save() }
#[no_mangle]
pub extern "C" fn load_save(len: i32) -> i32 { game().load_save(len) as i32 }

fn fnv(w: &[u32]) -> u32 { w.iter().fold(0x811c_9dc5, |h, x| (h ^ x).wrapping_mul(16_777_619)) }

impl Game {
    // ---- save ------------------------------------------------------------

    fn write_save(&mut self) -> u32 {
        // A shared game never writes the solo record.
        if self.co.role != 0 { return 0 }
        let s = &mut self.save;
        *s = [0; SAVE_WORDS];
        s[0] = SAVE_MAGIC;
        s[1] = SAVE_VERSION;
        s[3..9].copy_from_slice(&[self.rec.wave, self.rec.score, self.rec.runs, self.rec.wins, self.rec.hints, self.rec.bank]);
        s[9] = self.gest.swap as u32 | (self.stats as u32) << 1 | (self.ijkl as u32) << 2 | (self.all as u32) << 4 | (self.easy as u32) << 5 | (!self.world.scan as u32) << 6 | (self.manual as u32) << 7 | (self.world.drive.off as u32) << 8 | (self.view.corner as u32) << 9 | (self.view.deep as u32) << 10 | (self.world.ff as u32) << 11 | (self.crew as u32 & 7) << 12 | (self.take as u32 & 7) << 15 | (self.slow as u32) << 18 | (self.feel as u32 & 3) << 19 | (self.still as u32) << 21 | (self.reading.seen & 0x1ff) << 22;
        let n = &self.snap;
        s[10..17].copy_from_slice(&[n.live as u32, n.wave, n.hp as u32, n.max_hp as u32, n.score, n.kills, n.lab as u32]);
        for i in 0..N { s[17 + i] = n.load.n[i] as u32 }
        s[17 + N] = COUNT as u32;
        for i in 0..COUNT { s[18 + N + i] = self.world.tune.0[i].to_bits() }
        let m = &mut s[MORE..];
        m[..10].copy_from_slice(&[n.tries, n.seed as u32, (n.seed >> 32) as u32, n.own as u32, n.weapon as u32, n.nades as u32, n.bigs as u32, n.turners as u32, u32::from_le_bytes(n.mate), 0]);
        for k in 0..KEPT { m[10 + k] = n.spare[k] as u32; m[10 + KEPT + k] = n.stash[k] as u32 }
        // The grenade launcher came later and shares one word.
        m[9] = n.spare[LAUNCHER].clamp(0, 999) as u32 | (n.stash[LAUNCHER].clamp(0, 99) as u32) << 16;
        for (k, f) in self.team.iter().enumerate() { s[CREW + k] = f.word() | 1 << 16 }
        for k in 0..ARMS.len() { let (at, by) = mod_at(k); s[at] |= self.world.mods[k].word() << by }
        s[FORGE + 5] = self.bank as u32 | (self.world.dog_lv as u32) << 16;
        s[2] = fnv(&s[3..]);
        (SAVE_WORDS * 4) as u32
    }
    /// Validates the whole record before touching any state.
    fn load_save(&mut self, len: i32) -> bool {
        // ... and never reads it.
        if self.co.role != 0 { return false }
        let s = self.save;
        if len as usize != SAVE_WORDS * 4 || s[0] != SAVE_MAGIC || s[2] != fnv(&s[3..]) { return false }
        // Version 1 was a different game to score: keep only the hand setting.
        if s[1] == 1 { self.gest.swap = s[9] & 1 != 0; return true }
        // Version 2 had fewer upgrades, and nothing after the sliders.
        let n = match s[1] { SAVE_VERSION => N, 7 | 8 => OLD_PERKS[4], 6 => OLD_PERKS[3], 4 | 5 => OLD_PERKS[2], 2 => OLD_PERKS[0], 3 => OLD_PERKS[1], _ => return false };
        if s[17 + n] as usize > COUNT { return false }
        let mut load = Loadout::new();
        for i in 0..n { if s[17 + i] > PERKS[i].max as u32 { return false } load.n[i] = s[17 + i] as u8 }
        let mut tune = Tune::new();
        // A record from before a slider was added leaves it as shipped.
        for i in 0..s[17 + n] as usize {
            let v = f32::from_bits(s[18 + n + i]);
            // Up to version 7 the tilt was counted from the ground, not from above.
            let v = if i == CAM_TILT && s[1] < 8 { (90.0 - v).clamp(DEFS[i].min, DEFS[i].max) } else { v };
            if !v.is_finite() || v < DEFS[i].min - 0.01 || v > DEFS[i].max + 0.01 { return false }
            tune.0[i] = v;
        }
        let mut snap = Snapshot { live: s[10] == 1, wave: s[11], hp: s[12] as i32, max_hp: s[13] as i32, score: s[14], kills: s[15], load, lab: s[16] == 1, ..SNAP0 };
        if snap.live && (snap.wave == 0 || snap.wave > 9999 || snap.hp < 1 || snap.hp > snap.max_hp || snap.max_hp > 12) { return false }
        if s[1] >= 3 {
            if s[17 + n] as usize != COUNT { return false }
            let m = &s[18 + n + COUNT..];
            let few = |v: u32, most: i32| (v.min(9999) as i32).min(most);
            (snap.tries, snap.seed, snap.own, snap.weapon) = (m[0].clamp(1, 9), m[1] as u64 | (m[2] as u64) << 32, m[3] as u16 & OWNABLE | 1, (m[4] as usize).min(ARMS.len() - 1));
            (snap.nades, snap.bigs, snap.turners, snap.mate) = (few(m[5], 9), few(m[6], 9), few(m[7], 9), m[8].to_le_bytes().map(|k| k.min(KINDS as u8)));
            let arms = if s[1] < 5 { OLD_ARMS } else { KEPT };
            for k in 0..arms { snap.spare[k] = few(m[10 + k], 999); snap.stash[k] = few(m[10 + arms + k], 999) }
            if !kept(snap.weapon) { snap.weapon = 0 }
            (snap.spare[LAUNCHER], snap.stash[LAUNCHER]) = (few(m[9] & 0xffff, 999), few(m[9] >> 16, ARMS[LAUNCHER].mag * 3));
        } else if snap.live {
            // A run from before one hit was enough goes on with what it had.
            (snap.hp, snap.max_hp) = (2 + load.n[PLATING] as i32, 2 + load.n[PLATING] as i32);
            snap.seed = snap.score as u64 + 1;
            for (k, a) in ARMS.iter().enumerate() { if kept(k) && snap.wave >= a.from { snap.own |= 1 << k; snap.spare[k] = FILL[k]; snap.stash[k] = a.mag } }
        }
        self.rec = Record { wave: s[3], score: s[4], runs: s[5], wins: s[6], hints: s[7], bank: s[8] };
        self.gest.swap = s[9] & 1 != 0;
        self.stats = s[9] & 2 != 0;
        self.ijkl = s[9] & 4 != 0;
        self.all = s[9] & 16 != 0;
        self.easy = s[9] & 32 != 0;
        self.world.scan = s[9] & 64 == 0;
        self.manual = s[9] & 128 != 0;
        self.world.drive.off = s[9] & 256 != 0;
        self.view.corner = s[9] & 512 != 0;
        self.view.deep = s[9] & 1024 != 0;
        self.world.ff = s[9] & 2048 != 0;
        self.crew = (s[9] >> 12 & 7).min(MAX_MATES as u32) as u8;
        self.take = match s[9] >> 15 & 7 { 0 => 2, n => n.min(MAX_MATES as u32) as u8 };
        self.slow = s[9] & 1 << 18 != 0;
        (self.feel, self.still, self.reading.seen) = ((s[9] >> 19 & 3).min(hover::OFF as u32) as u8, s[9] & 1 << 21 != 0, s[9] >> 22 & 0x1ff);
        for k in 0..team::TEAM { if let (Some(f), true) = (team::Fighter::read(s[CREW + k] & 0xffff), s[CREW + k] >> 16 == 1) { self.team[k] = f } }
        for k in 0..ARMS.len() { self.world.mods[k] = { let (at, by) = mod_at(k); forge::Mod::read(s[at] >> by & 0x7ff) } }
        (self.bank, self.world.dog_lv) = ((s[FORGE + 5] & 0xffff).min(9999) as i32, (s[FORGE + 5] >> 16 & 3) as u8);
        self.world.armory = self.all;
        self.world.deadly = !self.easy;
        self.snap = snap;
        self.world.tune = tune;
        true
    }

    // ---- run control -----------------------------------------------------

    fn next_seed(&mut self) -> u64 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed as u64 | (self.t.to_bits() as u64) << 32
    }
    fn go(&mut self, s: Screen) {
        self.screen = s;
        self.screen_t = 0.0;
        self.calm = 0.0;
        self.panel = false;
        self.drag = 0;
        self.ui.focus = 0;
        self.gest.reset();
        self.lob_at = None;
        self.hold = None;
        self.hover = hover::HOVER0;
        self.shop = false;
        self.menu = None;
        self.place = None;
        self.spot = None;
        self.job = None;
        self.map = false;
        self.sent = None;
    }
    fn demo(&mut self) {
        let s = self.next_seed();
        self.world.armory = self.all;
        self.world.reset(s);
        for k in [EXTRA_DISC, SPLIT_BANK, RICOCHET] { self.world.take_perk(k) }
        self.world.start_wave(4);
        self.world.god = true;
        self.synth.playing = false;
        self.go(Screen::Title);
    }
    fn start(&mut self, resume: bool) {
        let s = self.next_seed();
        self.world.armory = self.all;
        self.who = u8::MAX;
        self.world.reset(s);
        self.marked = self.world.tune.physics_edited();
        self.new_best = false;
        self.turn = 0;
        if resume && self.snap.live { self.again(); return }
        self.world.take_crew(self.team, self.crew);
        self.rec.runs += 1;
        self.tries = TRIES;
        (self.fell, self.back) = (false, false);
        self.synth.playing = true;
        self.next_wave(1);
    }
    /// Back to the start of the level, with what the player had there. The
    /// base is built from the same seed, so it is the same base.
    fn again(&mut self) {
        let n = self.snap;
        self.world.reset(n.seed);
        self.restore(&n);
        self.synth.playing = true;
        self.world.start_wave(n.wave);
        self.go(Screen::Play);
    }
    fn restore(&mut self, n: &Snapshot) {
        self.turn = 0;
        self.world.take_crew(self.team, self.crew);
        let w = &mut self.world;
        w.load = n.load;
        w.score = n.score;
        w.kills = n.kills;
        w.pl.hp = n.hp;
        w.pl.max_hp = n.max_hp;
        (w.pl.own, w.pl.weapon, w.pl.spare, w.pl.stash) = (n.own, n.weapon, n.spare, n.stash);
        w.pl.mag = n.stash[n.weapon];
        (w.pl.nades, w.pl.bigs, w.pl.turners) = (n.nades, n.bigs, n.turners);
        for k in 0..MAX_MATES { if n.mate[k] > 0 { w.mates[k] = Mate { live: true, kind: n.mate[k] - 1, ..MATE0 } } }
        self.marked |= n.lab;
        self.tries = n.tries;
        self.fit_hits();
    }
    /// Health as the chosen rule has it: armor and one hit, or six.
    fn fit_hits(&mut self) {
        let w = &mut self.world;
        let max = if w.deadly { 2 } else { 6 } + w.load.n[PLATING] as i32;
        if w.pl.max_hp != max { w.pl.max_hp = max; w.pl.hp = max }
    }
    fn next_wave(&mut self, wave: u32) {
        let seed = self.next_seed();
        let w = &mut self.world;
        w.pl.stash[w.pl.weapon] = w.pl.mag;
        let p = &w.pl;
        let mate = std::array::from_fn(|k| if w.mates[k].live { w.mates[k].kind + 1 } else { 0 });
        self.snap = Snapshot { live: true, wave, hp: p.hp, max_hp: p.max_hp, score: w.score, kills: w.kills, load: w.load, lab: self.marked, tries: self.tries, seed, own: p.own, weapon: p.weapon, spare: p.spare, stash: p.stash, nades: p.nades, bigs: p.bigs, turners: p.turners, mate };
        w.rng = Rng::new(seed);
        w.start_wave(wave);
        self.save_due = true;
        self.go(Screen::Play);
    }
    /// The test ground: everything there is, and nothing is kept.
    fn range(&mut self) {
        let s = self.next_seed();
        self.world.reset(s);
        self.world.start_range();
        self.who = u8::MAX;
        self.synth.playing = true;
        self.go(Screen::Play);
    }
    /// The field, with a weapon from the workshop in hand.
    pub fn try_out(&mut self, arm: usize) {
        self.shop = false;
        self.range();
        let cap = self.world.cap_of(arm);
        let pl = &mut self.world.pl;
        pl.own |= 1 << arm;
        (pl.weapon, pl.mag) = (arm, cap);
        pl.spare[arm] = pl.spare[arm].max(cap * 6);
    }
    fn lab(&mut self) {
        let s = self.next_seed();
        self.world.reset(s);
        self.world.start_lab();
        self.synth.playing = true;
        self.go(Screen::Play);
        self.panel = true;
    }
    fn finish(&mut self, won: bool) {
        let w = &self.world;
        let reached = if won { w.wave } else { w.wave.saturating_sub(1) };
        if !self.marked {
            self.new_best = w.score > self.rec.score;
            self.rec.wave = self.rec.wave.max(reached);
            self.rec.score = self.rec.score.max(w.score);
            self.rec.bank = self.rec.bank.max(w.best_bank.max(0) as u32);
            if won { self.rec.wins += 1 }
        }
        if self.world.wave > 0 && !self.marked { self.bring_home(won) }
        // A death costs a try. The last one ends the run.
        self.tries = if won { self.tries } else { (self.fell, self.back) = (true, false); self.tries.saturating_sub(1) };
        self.snap.tries = self.tries.max(1);
        self.snap.live = !won && self.tries > 0;
        self.save_due = true;
        self.synth.playing = false;
        self.go(if won { Screen::Win } else { Screen::Over });
    }

    fn press(&mut self, id: u16, at: V2) {
        if self.coop_press(id) { return }
        if id == B_FRIEND { self.friend = true; return }
        if !self.coop_allows(id) { return }
        let vol = self.world.tune[SFX];
        self.synth.ui(520.0, vol);
        self.calm = 0.0;
        match id {
            B_PLAY => { self.crew = 0; self.start(false) }
            B_CONT => self.start(true),
            B_LAB => self.lab(),
            B_RANGE => self.range(),
            forge_ui::B_SHOP..=forge_ui::B_SHOP_LAST => self.shop_press(id),
            mission::B_GATE_ID..=gate_ui::B_GATE_LAST => self.gate_press(id),
            B_SITE..=B_LAST_SITE | 64..=99 => self.mission_press(id),
            B_RAID => if self.world.range.on { self.world.raid() },
            _ if (B_ORDER..B_ORDER + 8).contains(&id) => self.choose((id - B_ORDER) as usize),
            _ if (B_PICK..B_PICK + MAX_MATES as u16).contains(&id) => self.call(1 << (id - B_PICK), Some(at + v2(-20.0, 34.0))),
            B_PAUSE => if self.screen == Screen::Play && self.world.pl.alive { self.go(Screen::Pause) },
            B_RESUME => self.go(Screen::Play),
            B_QUIT => { self.save_due = true; self.demo() }
            B_TUNE => { self.panel = true; self.tab = if self.screen == Screen::Play { self.tab } else { 1 }; self.ui.focus = 0 }
            B_CLOSE => { self.panel = false; self.save_due = true; self.gest.reset(); self.ui.focus = 0 }
            B_SWAP => { self.gest.swap = !self.gest.swap; self.save_due = true }
            B_STATS => { self.stats = !self.stats; self.save_due = true }
            B_KEYS => { self.ijkl = !self.ijkl; self.save_due = true }
            B_JUMP => self.jump = true,
            B_ARMS => { self.all = !self.all; self.world.armory = self.all && !self.world.site.on; if self.world.armory { self.world.resupply() } self.save_due = true }
            B_RUN => { self.crewing = true; self.sel = self.sel.max(1); self.demo(); self.go(Screen::Team) }
            B_FEWER | B_MORE => { self.take = if id == B_MORE { (self.take + 1).min(MAX_MATES as u8) } else { self.take.max(2) - 1 }; self.sel = self.sel.min(self.take as usize); self.save_due = true }
            B_FEEL => { self.feel = (self.feel + 1) % (hover::OFF + 1); self.hover = hover::HOVER0; self.save_due = true }
            B_STILL => { self.still = !self.still; self.save_due = true }
            B_SLOW => { self.slow = !self.slow; self.save_due = true }
            B_FF => { self.world.ff = !self.world.ff; self.save_due = true }
            B_CORNER => { let v = &mut self.view; (v.corner, v.deep) = match (v.corner, v.deep) { (false, false) => (true, false), (true, false) => (true, true), (true, true) => (false, true), _ => (false, false) }; self.save_due = true }
            B_HITS => { self.easy = !self.easy; self.world.deadly = !self.easy; if !self.world.site.on { self.fit_hits() } self.save_due = true }
            B_GUARD => { self.manual = !self.manual; self.save_due = true }
            B_AGAIN => if self.snap.live { self.again() },
            B_KNIFE => self.knife = true,
            touch::B_LOB => self.pull = Some((at, at)),
            touch::B_PUT => if self.plan_bad(true) == 0 { self.put(true) } else { let p = self.world.pl.p; self.world.emit(EV_EMPTY, p, 0.5, V2::ZERO, 0.0, 0.0) },
            touch::B_SPIN => self.spin(true),
            touch::B_STOP => self.place = None,
            B_SEEK => self.seek = true,
            B_WEAPON => self.pick = NEXT,
            // Round and round: grenade, flash, smoke, and the big bomb if there is one.
            B_THROW => { (self.big, self.toss) = if self.big { (false, 0) } else if self.toss < THROWS.len() as u8 - 1 { (false, self.toss + 1) } else { (self.world.has_big(), 0) } }
            B_ENDLESS => { self.synth.playing = true; self.offer_perks() }
            B_RESET => { let sound = (self.world.tune[SFX], self.world.tune[MUSIC]); self.world.tune = Tune::new(); self.world.tune.0[SFX] = sound.0; self.world.tune.0[MUSIC] = sound.1; self.save_due = true }
            _ if (B_CARD..B_CARD + 3).contains(&id) => {
                let k = self.offer[(id - B_CARD) as usize];
                if self.screen == Screen::Perk && self.screen_t > 0.35 && k != 255 {
                    self.world.take_perk(k as usize);
                    let w = self.world.wave + 1;
                    self.next_wave(w);
                }
            }
            _ if (B_TAB..B_TAB + 3).contains(&id) => self.tab = (id - B_TAB) as usize,
            _ if (B_PRESET..B_PRESET + 4).contains(&id) => { self.world.tune.preset((id - B_PRESET) as usize); self.edited() }
            _ if (B_SLIDER..B_SLIDER + COUNT as u16).contains(&id) => { self.drag = id; self.slide(at.x) }
            _ => {}
        }
    }
    /// Picks who gets the next order. The same again opens the menu.
    fn call(&mut self, who: u8, menu: Option<V2>) {
        let there = self.squad_bits() & who;
        if there == 0 { return }
        self.place = None;
        let again = self.who == who;
        self.who = who;
        self.who_t = 0.0;
        self.num_t = 0.0;
        self.menu = if (again || menu.is_some() && self.was_touch) && self.menu.is_none() { self.open_at(menu) } else { None };
    }
    /// Beside whoever it is about, unless told otherwise.
    fn open_at(&self, at: Option<V2>) -> Option<V2> {
        let k = self.who.trailing_zeros() as usize;
        let p = if self.who.count_ones() == 1 && k < MAX_MATES { self.world.mates[k].p } else { self.world.pl.p };
        Some(at.unwrap_or(self.view.screen(p, 0.8) + v2(38.0, -40.0)))
    }
    fn squad_bits(&self) -> u8 { (0..MAX_MATES).fold(0, |a, k| a | ((self.world.mates[k].live && !self.world.mates[k].remote) as u8) << k) }
    fn orders(&self) -> Orders {
        let mut o = Orders { rows: [const { (0, Txt::new()) }; 8], n: 0 };
        let site = self.world.site.on;
        let mut add = |job: u8, t: Txt| { o.rows[o.n] = (job, t); o.n += 1 };
        let ours = |k: usize| self.world.mates[k].live && self.who & 1 << k != 0;
        let t = |s: &str| Txt::new().s(s);
        if site && self.who.count_ones() == 1 { add(J_BE, t("Play as them")) }
        add(J_FOLLOW, t("Follow me"));
        add(J_STAY, t("Stay there"));
        add(J_GO, t("Go to..."));
        let crew = (0..MAX_MATES).any(|k| ours(k) && self.world.fighter(&self.world.mates[k]));
        let hush = (0..MAX_MATES).find(|&k| ours(k)).is_some_and(|k| self.world.mates[k].hush);
        let single = self.who.count_ones() == 1;
        add(J_QUIET, t(if hush { if site { "Fire if need be" } else { "Fire at will" } } else if site { "Creep, hold fire" } else { "Hold fire" }));
        for k in (0..MAX_MATES).filter(|&k| ours(k)) {
            let m = &self.world.mates[k];
            if m.kind == ENGINEER { add(J_WALL, t("Barricade (").i(m.planks as i64).s(")")); add(J_GUN, t("Sentry gun (").i(m.guns as i64).s(")")); let d = &self.world.recon.drone; if !site { add(J_DRONE, if d.live { t("Drone (out)") } else if d.cd > 0.0 { t("Drone (").i(d.cd.ceil() as i64).s(" s)") } else { t("Drone") }) } break }
        }
        // The whole squad's menu stays short.
        if !site && !crew && single && (0..MAX_MATES).any(|k| ours(k) && !matches!(self.world.mates[k].kind, ENGINEER | MEDIC)) { add(J_SCOUT, t("Scout ahead")) }
        if single && (0..MAX_MATES).any(|k| ours(k) && self.world.mates[k].kind == MEDIC) { add(J_HEAL, t("Patch me up")) }
        if self.who.count_ones() == 1 { let with = (0..MAX_MATES).any(|k| ours(k) && self.world.mates[k].with); add(J_WITH, t(if with { "Always with me: on" } else { "Always with me: off" })) }
        if !single && !site && !crew { add(crate::drive::J_OWN, t(if self.world.drive.off { "Act by themselves: off" } else { "Act by themselves: on" })) }
        o
    }
    /// A row of the menu: done at once, or after a place has been pointed at.
    fn choose(&mut self, row: usize) {
        let o = self.orders();
        if self.menu.is_none() || row >= o.n { return }
        self.menu = None;
        let job = o.rows[row].0;
        if job == J_BE { self.switch(); return }
        if matches!(job, J_GO | J_WALL | J_GUN | J_DRONE) { self.ask_place(job) } else { self.job = Some(job) }
    }
    fn edited(&mut self) {
        self.save_due = true;
        if !self.world.lab && self.world.tune.physics_edited() { self.marked = true }
    }
    fn slide(&mut self, x: f32) {
        let i = (self.drag.wrapping_sub(B_SLIDER)) as usize;
        if i >= COUNT { return }
        if let Some(h) = self.ui.hits[..self.ui.hits_n].iter().find(|h| h.id == self.drag).copied() {
            let d = &DEFS[i];
            let (x0, w) = track(&h);
            self.world.tune.set(i, d.min + (d.max - d.min) * ((x - x0) / w).clamp(0.0, 1.0));
            self.edited();
        }
    }
    fn offer_perks(&mut self) {
        let w = &mut self.world;
        self.offer = w.load.offer(&mut w.rng);
        if self.offer[0] == 255 { let n = w.wave + 1; self.next_wave(n) } else { self.go(Screen::Perk) }
    }

    // ---- step ------------------------------------------------------------

    fn step(&mut self, dt_ms: f32) -> u32 {
        let out = self.step_inner(dt_ms);
        #[cfg(coop_qa)]
        self.qa_update();
        out
    }

    fn step_inner(&mut self, dt_ms: f32) -> u32 {
        let dt = if dt_ms.is_finite() { dt_ms.clamp(0.0, 100.0) * 0.001 } else { 0.016 };
        let mut raw = Raw::read(&self.input, &self.touch);
        // The session can change at any time: solo, host or guest.
        let role = match self.input[16] { 1 => 1, 2 => 2, _ => 0 };
        if role != self.co.role { self.coop_enter(role, (self.t.to_bits() ^ self.seed) | 1) }
        if self.co.role != 0 { self.coop_net() }
        let points = if raw.flags & F_POINTS != 0 { STEP_POINTS } else { 0 };
        let size = [raw.w, raw.h, raw.dpr];
        let resized = size != self.size;
        self.size = size;
        let active = raw.flags & F_ACTIVE != 0;
        let woke = active != self.was_active;
        self.was_active = active;
        if !active {
            self.hold = None;
            // Host overlay or lost focus: hold one still frame and do nothing.
            if woke { self.gest.reset(); self.synth.silence(); self.drag = 0 }
            // Whatever was held is let go, and the other player is told.
            self.coop_idle();
            if (woke || resized || !self.gfx.sent) && raw.flags & F_SKIP == 0 {
                self.present(&raw, 0.0);
                return points | STEP_RENDER;
            }
            return points;
        }
        self.t += dt;
        self.screen_t += dt;
        self.ms[0] = lerp(self.ms[0], dt * 1000.0, 0.06);

        let moved = v2(raw.mx, raw.my) != self.mouse;
        let any = raw.pressed != 0 || raw.btn_p != 0 || raw.nt > 0 || raw.btn != 0 || raw.wheel != 0.0 || moved || raw.tmx != 0.0 || raw.tmy != 0.0 || raw.dx != 0.0 || raw.dy != 0.0;
        self.quiet = if any || woke || resized { 0.0 } else { self.quiet + dt };
        if any || woke || resized { self.calm = 0.0 } else { self.calm += dt }
        self.mouse_t = if moved || raw.btn != 0 { 0.0 } else { self.mouse_t + dt };
        if moved || raw.btn_p != 0 { self.pad = false; self.ui.keys = false }
        else if (raw.dx != 0.0 || raw.dy != 0.0) && raw.flags & F_TOUCH == 0 { self.pad = true; let d = v2(raw.dx, raw.dy); if d.len() > 2.0 { self.pad_aim = d.norm() } }
        self.mouse = v2(raw.mx, raw.my);

        self.wide = raw.flags & F_WIDE_KEYS != 0;
        self.was_touch = raw.flags & F_TOUCH != 0;
        self.jump = false;
        self.pick = 0;
        self.note.0 += dt;
        self.route_ui(&mut raw);
        self.untangle(&mut raw);
        self.map_input(&mut raw, dt);
        self.drag_plan(&mut raw);
        self.point(&mut raw);
        self.keys(&raw);
        let playing = self.screen == Screen::Play;
        if playing { if self.coop_gate(&mut raw, dt) { self.play(&raw, dt); if self.co.role == 1 { self.coop_post() } } } else if self.screen == Screen::Title { self.title(dt) }
        if self.screen == Screen::Over && self.screen_t < 1.2 { self.world.step(&Cmd::default(), dt * 0.3) }
        self.fx.density = self.world.tune[PARTICLES];
        self.drain_events();
        self.fx.step(dt);
        self.sound(dt);

        let mut out = points;
        if self.friend { self.friend = false; if self.co.role == 0 { out |= STEP_OPEN_MULTIPLAYER } }
        if self.co.role != 0 { self.save_due = false }
        if self.save_due && self.drag == 0 && !(playing && self.panel) { self.save_due = false; out |= STEP_SAVE }

        // Still screens stop rendering once their last motion has settled.
        let still = match self.screen {
            Screen::Play => false,
            Screen::Title => self.quiet > 15.0,
            _ => self.calm > 0.5 && self.screen_t > 1.3 && !self.fx.busy(),
        };
        if raw.flags & F_SKIP != 0 || (still && self.gfx.sent) { return out }
        self.present(&raw, dt);
        out | STEP_RENDER
    }

    /// Gives pointer presses and touches to buttons first. Whatever a button
    /// takes is removed from the raw input before the gestures see it.
    fn route_ui(&mut self, raw: &mut Raw) {
        let p = v2(raw.mx, raw.my);
        self.ui.hover = 0;
        if raw.flags & F_TOUCH == 0 && !self.pad {
            if let Some(h) = self.ui.find(p) { self.ui.hover = h.id }
        }
        if raw.btn_p & 1 != 0 && !self.pad {
            if let Some(h) = self.ui.find(p) {
                raw.btn_p &= !1;
                self.press(h.id, p);
                self.touch_ui[3] = (0xffff, h.id, p);
            }
        }
        if self.touch_ui[3].0 == 0xffff {
            if raw.btn & 1 != 0 { raw.btn &= !1; self.slide(p.x) } else { self.touch_ui[3].0 = 0; self.drag = 0 }
        }
        let mut n = 0;
        for i in 0..raw.nt {
            let t = raw.touches[i];
            let (id, q) = (t.id.wrapping_add(1).max(1), v2(t.x, t.y));
            if t.flags & 1 != 0 {
                if let Some(h) = self.ui.find(q) {
                    if let Some(s) = self.touch_ui[..3].iter_mut().find(|s| s.0 == 0) { *s = (id, h.id, q) }
                    // Sliders answer on contact, buttons on a clean lift.
                    if touch::at_once(h.id) { self.press(h.id, q) }
                    else if h.id >= B_SLIDER && h.id < B_PANEL { self.press(h.id, q) }
                }
            }
            if let Some(k) = self.touch_ui[..3].iter().position(|s| s.0 == id) {
                let b = self.touch_ui[k].1;
                if self.drag == b { self.slide(q.x) }
                if b == touch::B_LOB { if let Some(l) = &mut self.pull { l.1 = q } }
                if t.flags & 2 != 0 {
                    self.touch_ui[k].0 = 0;
                    if b == B_KNIFE { self.knife = false }
                    if b == B_SEEK { self.seek = false }
                    if b == touch::B_LOB { if let Some((a, _)) = self.pull.take() { self.thrown = Some(q - a) } }
                    if self.drag == b { self.drag = 0 }
                    else if (b < B_SLIDER || b >= forge_ui::B_SHOP) && !touch::at_once(b) && self.ui.find(q).map(|h| h.id) == Some(b) { self.press(b, q) }
                }
                continue;
            }
            raw.touches[n] = t;
            n += 1;
        }
        if raw.nt == 0 { self.seek = false; self.knife = false; self.pull = None; for s in self.touch_ui[..3].iter_mut() { s.0 = 0 } }
        raw.nt = n;
    }

    /// Middle and radius of the ring of pins.
    fn board(w: f32, h: f32) -> (V2, f32) {
        let r = (h * 0.16).clamp(52.0, 92.0);
        (v2((w * 0.5).round(), (if h < 480.0 { 34.0 } else { h * 0.09 } + r + 40.0).round()), r)
    }
    /// At a tangle of wires the number keys, clicks and taps are for the pins.
    /// A pin can also be dragged onto another.
    fn untangle(&mut self, raw: &mut Raw) {
        let t = self.world.term;
        if self.screen != Screen::Play || self.panel || !t.on || t.wires.done { return }
        const NUM: [u64; wires::PINS] = [K_1, K_2, K_3, K_4, K_5, K_6];
        for (k, &key) in NUM.iter().enumerate() {
            if raw.pressed & key != 0 { self.world.pick_pin(k) }
            raw.pressed &= !key;
            raw.keys &= !key;
        }
        let (m, r) = Self::board(raw.w, raw.h);
        let pin = |p: V2| (0..wires::PINS).find(|&k| (m + wires::place(k) * r - p).len() < 26.0);
        if raw.flags & F_TOUCH == 0 {
            if (raw.mx - m.x).abs() < r + 34.0 && (raw.my - m.y).abs() < r + 52.0 {
                let p = v2(raw.mx, raw.my);
                if raw.btn_p & 1 != 0 { if let Some(k) = pin(p) { self.world.pick_pin(k) } }
                else if raw.btn & 1 == 0 && self.dragging { if let (Some(k), Some(h)) = (pin(p), self.world.term.wires.held) { if k != h as usize { self.world.pick_pin(k) } } }
                self.dragging = raw.btn & 1 != 0;
                (raw.btn, raw.btn_p) = (raw.btn & !1, raw.btn_p & !1);
            } else { self.dragging = false }
            return;
        }
        let mut n = 0;
        for i in 0..raw.nt {
            let q = raw.touches[i];
            if let (true, Some(k)) = (q.flags & 1 != 0, pin(v2(q.x, q.y))) { self.world.pick_pin(k); continue }
            raw.touches[n] = q;
            n += 1;
        }
        raw.nt = n;
    }

    /// While a place is asked for, the next click or tap in the open is it.
    fn point(&mut self, raw: &mut Raw) {
        if self.screen != Screen::Play || self.panel || self.place.is_none() && self.menu.is_none() { return }
        let planning = self.place.is_some_and(Self::planned);
        let mut at = None;
        if raw.flags & F_TOUCH == 0 {
            if raw.btn_p & 1 != 0 && raw.btn & 1 != 0 || raw.btn_p & 1 != 0 && self.touch_ui[3].0 == 0 {
                at = Some(self.mouse);
                self.touch_ui[3] = (0xffff, 0, self.mouse);
                (raw.btn, raw.btn_p) = (raw.btn & !1, raw.btn_p & !1);
            }
            // The right button takes a place back. Beside an open menu it still
            // sends whoever the menu is about.
            if raw.btn_p & 2 != 0 { if self.place.is_some() { raw.btn_p &= !2; } self.all_go = self.place.is_none() && self.menu.is_some() && self.who == u8::MAX; self.place = None; self.menu = None; return }
        } else if let Some(i) = (0..raw.nt).find(|&i| raw.touches[i].flags & 1 != 0 && !planning) {
            let t = raw.touches[i];
            at = Some(v2(t.x, t.y));
            if t.flags & 2 == 0 { if let Some(s) = self.touch_ui[..3].iter_mut().find(|s| s.0 == 0) { *s = (t.id.wrapping_add(1).max(1), 0, v2(t.x, t.y)) } }
            for k in i + 1..raw.nt { raw.touches[k - 1] = raw.touches[k] }
            raw.nt -= 1;
        }
        let Some(p) = at else { return };
        // A click beside the menu closes it. A tap is an order as well: whoever
        // it was about goes there, or after somebody.
        if planning { self.put(false) } else if self.place.is_some() { self.spot = Some(self.view.ground(p, 0.0)) }
        else if raw.flags & F_TOUCH != 0 && self.menu.is_some() {
            let to = self.view.ground(p, 0.0);
            let foe = self.world.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.shown && (e.p - to).len() < e.r + 1.0).min_by(|a, b| (a.p - to).len2().total_cmp(&(b.p - to).len2())).map(|e| e.id);
            self.sent = Some((to, foe));
        }
        self.menu = None;
    }

    /// The number keys pick somebody, or a row of the menu while it is open.
    fn squad_keys(&mut self, raw: &Raw, dt: f32) {
        self.who_t += dt;
        const NUM: [u64; 8] = [K_1, K_2, K_3, K_4, K_5, K_6, K_7, K_8];
        if self.menu.is_some() {
            if let Some(i) = NUM.iter().position(|&k| raw.hit(k)) { if i < self.orders().n { self.choose(i); return } }
            // Whoever it was about is gone.
            if self.squad_bits() & self.who == 0 { self.menu = None }
        } else if self.world.site.on {
            self.mission_keys(raw);
        } else {
            for (k, &key) in NUM[..MAX_MATES].iter().enumerate() {
                if raw.hit(key) { self.call(1 << k, None); return }
                // Held, it opens the menu as well.
                if raw.held(key) && self.who == 1 << k && self.squad_bits() & self.who != 0 && self.place.is_none() && self.job.is_none() {
                    self.num_t += dt;
                    if self.num_t > 0.35 && self.num_t - dt <= 0.35 { self.menu = self.open_at(None) }
                }
            }
        }
        if raw.hit(K_X | K_TICK) { self.call(u8::MAX, None) }
        // Nobody left of those who were picked: the next order is for all.
        if self.squad_bits() & self.who == 0 { self.who = u8::MAX; self.place = None }
    }

    fn keys(&mut self, raw: &Raw) {
        // No pause, menus or settings in a shared game.
        if self.co.role != 0 { return }
        let play = self.screen == Screen::Play;
        if raw.hit(K_TAB | K_ESC) && self.shop { self.shop = false; return }
        if self.shop { return }
        if raw.hit(K_M) && play && self.world.site.on { self.open_map(!self.map); return }
        if raw.hit(K_TAB | K_ESC) && self.map { self.map = false; return }
        if self.screen == Screen::Team { for (k, key) in [K_1, K_2, K_3, K_4, K_5].into_iter().enumerate() { if raw.hit(key) { if !self.crewing { self.sel = k } else if k < self.take as usize { self.sel = k + 1 } } } if raw.hit(K_TAB | K_ESC) { self.press(B_QUIT, V2::ZERO); return } }
        if raw.hit(K_M) {
            let on = self.world.tune[MUSIC] > 0.0;
            self.world.tune.0[MUSIC] = if on { 0.0 } else { DEFS[MUSIC].def };
            self.save_due = true;
        }
        if raw.hit(K_TAB | K_ESC) && play && (self.menu.is_some() || self.place.is_some()) { self.menu = None; self.place = None; return }
        if raw.hit(K_TAB | K_ESC) {
            if self.panel { self.press(B_CLOSE, V2::ZERO) }
            else if play { self.press(B_PAUSE, V2::ZERO) }
            else if self.screen == Screen::Pause { self.press(B_RESUME, V2::ZERO) }
            return;
        }
        if raw.hit(K_T) && (self.world.lab || self.screen == Screen::Pause) { self.press(if self.panel { B_CLOSE } else { B_TUNE }, V2::ZERO); return }
        if self.screen == Screen::Perk {
            for (i, k) in [K_1, K_2, K_3].iter().enumerate() { if raw.hit(*k) { self.press(B_CARD + i as u16, V2::ZERO); return } }
        }
        if play && !self.panel { return }
        // Directional focus. While the lab panel is open during play only the
        // arrows steer it, so WASD still moves the player.
        let wasd = if play { 0 } else { u64::MAX };
        let dx = raw.hit(K_RIGHT | K_D & wasd) as i32 - raw.hit(K_LEFT | K_A & wasd) as i32;
        let dy = raw.hit(K_DOWN | K_S & wasd) as i32 - raw.hit(K_UP | K_W & wasd) as i32;
        let f = self.ui.focus;
        if dx != 0 && f >= B_SLIDER && f < B_SLIDER + COUNT as u16 {
            let i = (f - B_SLIDER) as usize;
            let v = self.world.tune[i] + DEFS[i].step * dx as f32;
            self.world.tune.set(i, v);
            self.edited();
            self.ui.keys = true;
        } else if dx != 0 || dy != 0 {
            self.ui.nav(dx, dy);
            let vol = self.world.tune[SFX];
            self.synth.ui(340.0, vol * 0.5);
        }
        let go = if play { K_ENTER } else { K_ENTER | K_SPACE };
        if raw.hit(go) && self.screen_t > 0.2 {
            let f = self.ui.focus;
            let known = self.ui.hits[..self.ui.hits_n].iter().any(|h| h.id == f && h.nav);
            if known && self.ui.keys { if f < B_SLIDER || f >= forge_ui::B_SHOP { self.press(f, V2::ZERO) } }
            else if let Some(h) = self.ui.hits[..self.ui.hits_n].iter().find(|h| h.nav && h.id < B_SLIDER) {
                // On the perk screen the first press only shows the focus.
                if self.screen == Screen::Perk { self.ui.focus = h.id; self.ui.keys = true } else { let id = h.id; self.press(id, V2::ZERO) }
            }
        }
    }

    fn title(&mut self, dt: f32) {
        if self.quiet > 15.0 { return }
        let mut c = self.world.autopilot(0.9);
        if self.world.cleared && self.world.clear_t > 1.0 {
            let w = 2 + self.world.wave % 4 + 1;
            self.world.start_wave(w);
        }
        c.power = 1.0;
        self.world.step(&c, dt);
    }

    fn done(&mut self, hint: u32) {
        if self.rec.hints & (1 << hint) == 0 { self.rec.hints |= 1 << hint; self.hint_t = 0.0; self.save_due = true }
    }

    fn play(&mut self, raw: &Raw, dt: f32) {
        let g = self.gest.step(raw, dt, &self.world.tune);
        let busy = self.menu.is_some();
        self.squad_keys(raw, dt);
        let me = self.world.pl.p;
        let mut c = Cmd { power: 1.0, ..Cmd::default() };
        // Movement: analog first, then keys. Up on the stick is positive.
        let mut mv = v2(raw.tmx, -raw.tmy);
        if mv.len2() < 0.002 {
            let k = |b: u64| raw.held(b) as i32 as f32;
            mv = v2(k(K_D) - k(K_A), k(K_S) - k(K_W));
        }
        if g.mv.len2() > 0.0 { mv = g.mv }
        if mv.len2() > 0.0 {
            c.mv = self.view.dir(me, mv) * mv.len().min(1.0);
            self.done(H_MOVE);
        }
        // A direction pressed twice sprints for as long as any is held.
        let mut dash = false;
        for (i, k) in [K_W, K_A, K_S, K_D].iter().enumerate() {
            if raw.hit(*k) {
                if self.t - self.tapped[i] < 0.3 { dash = true; self.sprint = true }
                self.tapped[i] = self.t;
            }
        }
        if mv.len2() < 0.002 { self.sprint = false }
        c.jump = raw.hit(K_SPACE);
        // One button gets out of the way and over things.
        if self.jump { if self.leap(mv) { c.jump = true } else { c.dash = Some(c.mv) } }
        // While something is being placed, R and the wheel turn it.
        let planning = self.place.is_some_and(Self::planned);
        if planning && (raw.hit(K_R) || raw.wheel != 0.0 && self.t - self.wheel_t > 0.18) { self.wheel_t = self.t; self.spin(false) } else { c.reload = raw.hit(K_R) }
        if raw.flags & F_TOUCH != 0 || raw.tmx.abs() + raw.tmy.abs() > 0.1 { self.sticks = true } else if raw.held(K_W) || raw.held(K_A) || raw.held(K_S) || raw.held(K_D) || raw.hit(K_R) { self.sticks = false }
        c.by_hand = !self.sticks;
        let arm = [K_5, K_6, K_7, K_8, K_9, K_0, K_H].iter().position(|&k| raw.hit(k)).filter(|_| !busy);
        // In the compound 1 to 5 are the team, and nobody carries many weapons.
        let arm = if self.world.site.on { arm.and_then(|k| k.checked_sub(1)).and_then(|n| (0..ARMS.len()).filter(|&k| self.world.has_arm(k)).nth(n)) } else { arm };
        c.pick = if let Some(k) = arm { k as u8 + 1 } else if raw.wheel != 0.0 && !planning && self.t - self.wheel_t > 0.25 { self.wheel_t = self.t; NEXT } else { self.pick };
        if raw.hit(K_N) && self.world.range.on { self.world.raid() }
        if c.pick != 0 { self.done(H_WEAPON) }
        if raw.hit(K_Z) { self.toss = (self.toss + 1) % THROWS.len() as u8; let p = self.world.pl.p; self.world.emit(EV_EMPTY, p, 0.4, V2::ZERO, 0.0, 0.0) }
        c.kind = THROWS[self.toss as usize];
        c.knife = raw.held(K_V) || self.knife;
        if raw.hit(K_B) && self.world.portal.live { self.world.torch = !self.world.torch; let p = self.world.pl.p; self.world.emit(EV_EMPTY, p, 0.4, V2::ZERO, 0.0, 0.0) }
        if raw.hit(K_C) { self.world.scan = !self.world.scan; self.save_due = true }
        // One key or button does both: stay here, or come along.
        if raw.hit(K_G) {
            if let Some(k) = (0..MAX_MATES).find(|&k| self.world.mates[k].live && self.who & 1 << k != 0) { c.order = Some(me); c.job = if self.world.mates[k].hold { J_FOLLOW } else { J_STAY } }
        }
        let mut to_whom = None;
        let touch = raw.flags & F_TOUCH != 0;
        let lab = self.world.lab;
        if !touch {
            // The other hand shoots along the four directions, two keys at once
            // along a diagonal. Arrow keys do the same.
            let on = |b: u64| (raw.held(b) && !self.panel) as i32 as f32;
            let (l, r, u, d) = self.shoot_keys();
            let ar = v2(on(r | K_RIGHT) - on(l | K_LEFT), on(d | K_DOWN) - on(u | K_UP));
            c.gun = raw.btn & 1 != 0;
            if ar.len2() > 0.0 {
                self.aim_dir = self.view.dir(me, ar);
                self.pad = true;
                self.pad_aim = ar.norm();
                c.assist = 30.0;
                c.gun = true;
            } else if self.pad {
                // Without the shoot keys the gun points where they walk.
                if c.mv.len2() > 0.01 && self.lob_at.is_none() { self.aim_dir = self.aim_dir.lerp(c.mv.norm(), 1.0 - decay(14.0, dt)).norm(); self.pad_aim = V2::ZERO }
                else if self.pad_aim.len2() > 0.0 { self.aim_dir = self.view.dir(me, self.pad_aim) }
                c.assist = 12.0;
            } else {
                let d = self.view.ground(self.mouse, 0.45) - me;
                if d.len() > 0.2 { self.aim_dir = d.norm() }
            }
            c.aim = self.aim_dir;
            c.rough = self.pad;
            c.seek = raw.held(K_Q) || raw.btn & 4 != 0;
            // Hold to aim a throw, let go to throw it. A tap throws at once.
            let spot = if self.pad { self.ahead(me).unwrap_or(me + self.aim_dir * 6.5) } else { self.view.ground(self.mouse, 0.0) };
            if raw.held(K_E | K_F) || raw.hit(K_E | K_F) { self.lob_big = raw.held(K_F) || raw.hit(K_F); self.lob_at = Some(self.world.lob_target(spot)) }
            if self.lob_at.is_some() && !raw.held(K_E | K_F) { self.lob_at = None; if self.lob_big { c.big = Some(spot) } else { c.lob = Some(spot) } }
            // The right button sends whoever is picked: to a place, or after somebody.
            // On a row of the menu round a soldier it takes that one.
            self.step_hover(raw, dt);
            self.step_finds(dt);
            let took = raw.btn_p & 2 != 0 && self.on_row();
            if took { to_whom = self.take_hover(&mut c) }
            // A short click is for the next in turn, a long one for whoever is
            // closest to where it is let go. Whoever it went down on can be
            // dragged to a place, also those who always stay with the player.
            if raw.btn_p & 2 != 0 && !self.pad && !took {
                let at = self.view.ground(self.mouse, 0.0);
                let gap = |k: &usize| (self.world.mates[*k].p - at).len();
                let on = (0..MAX_MATES).filter(|k| { let m = &self.world.mates[*k]; m.live && m.down <= 0.0 && gap(k) < 0.85 }).min_by(|a, b| gap(a).total_cmp(&gap(b)));
                self.hold = Some(Hold { t: 0.0, k: None, to: me, again: 0.0, on, start: self.mouse, drag: false, edge: None, given: false });
            }
            if let Some(mut h) = self.hold.filter(|_| raw.btn & 2 != 0) {
                h.t += dt;
                h.again -= dt;
                h.to = self.view.ground(self.mouse, 0.0);
                // Two left clicks: from here to there. They stay where they are.
                if let (Some(k), true) = (h.on, raw.btn_p & 1 != 0) {
                    self.mute = true;
                    if (h.to - self.world.stand_of(k)).len() > zone::LEAST {
                        h.drag = true;
                        if let Some(a) = h.edge {
                            (c.order, c.dir, c.job, to_whom) = (Some(a), h.to, zone::J_SECTOR, Some(1 << k));
                            (h.edge, h.given) = (None, true);
                        } else { h.edge = Some(h.to); self.world.emit(EV_EMPTY, me, 0.4, V2::ZERO, 0.0, 0.0) }
                    }
                }
                h.drag |= h.on.is_some() && (self.mouse - h.start).len() > PULL;
                if (h.t >= LONG || h.drag) && (h.drag || !self.all_go) && h.again <= 0.0 {
                    h.again = 0.1;
                    let k = h.on.filter(|&k| self.world.mates[k].live && self.world.mates[k].down <= 0.0).or_else(|| self.sent_by(h.to, true).filter(|_| h.on.is_none()));
                    if k != h.k { if let Some(k) = k { self.world.emit(EV_DING, me, 0.5, V2::ZERO, k as f32, 0.0) } }
                    h.k = k;
                }
                self.hold = Some(h);
            } else if let Some(h) = self.hold.take() {
                let to = self.view.ground(self.mouse, 0.0);
                // Let go on themselves it was no drag, only a click on them.
                let drag = h.on.filter(|&k| h.drag && (self.world.mates[k].p - to).len() > 0.9);
                let long = h.t >= LONG && h.on.is_none();
                let foe = self.world.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.shown && (e.p - to).len() < e.r + 0.7).min_by(|a, b| (a.p - to).len2().total_cmp(&(b.p - to).len2()));
                let (order, foe) = (Some(to), foe.map(|e| e.id));
                // On one of them it picks that one, otherwise it is a place for
                // whoever is picked, or else for the next in turn.
                let on = (foe.is_none() && !long && drag.is_none()).then(|| (0..MAX_MATES).find(|&k| { let m = &self.world.mates[k]; m.live && self.who != 1 << k && (m.p - to).len() < 0.75 })).flatten();
                let picked = self.who.count_ones() == 1;
                let mine = (to - me).len() < 0.9;
                if h.edge.is_none() && h.given {
                    // The sector is theirs already.
                    self.who = u8::MAX; self.who_t = 9.0;
                } else if let (Some(a), Some(k)) = (h.edge, h.on) {
                    // Let go at the other edge, as it was shown.
                    (c.order, c.dir, c.job, to_whom) = (Some(a), to, zone::J_SECTOR, Some(1 << k));
                    self.who = u8::MAX; self.who_t = 9.0;
                } else if let Some(k) = drag {
                    // Dropped on the player: always with them. On one of the
                    // others: after that one.
                    let m = self.world.mates[k];
                    if m.live && m.down <= 0.0 && !(mine && m.with) {
                        c.order = order;
                        to_whom = Some(1 << k);
                        if mine { c.job = J_WITH } else if let Some(id) = foe { c.job = J_ATTACK; c.foe = id }
                        if self.next_up() == Some(k) { self.turn = (k as u8 + 1) % MAX_MATES as u8 }
                        self.who = u8::MAX; self.who_t = 9.0;
                    }
                } else if let (Some(k), false) = (on, mine) {
                    self.who = 1 << k; self.who_t = 0.0;
                    self.world.emit(EV_DING, me, 0.5, V2::ZERO, k as f32, 0.0);
                } else if self.all_go || mine && !picked && !long { c.order = order; to_whom = Some(u8::MAX) }
                else if let Some(k) = self.sent_by(to, long) {
                    c.order = order;
                    to_whom = Some(1 << k);
                    // On the player's own feet: that one is always with them.
                    if mine && (picked || !long) && !self.world.mates[k].with { c.job = J_WITH }
                    if let Some(id) = foe { c.job = J_ATTACK; c.foe = id }
                    // Out of turn it stays with whoever was next.
                    if !long || self.next_up() == Some(k) { self.turn = (k as u8 + 1) % MAX_MATES as u8 }
                    self.who = u8::MAX; self.who_t = 9.0;
                }
                if let (true, Some(id)) = (self.all_go, foe) { c.job = J_ATTACK; c.foe = id }
                self.all_go = false;
            }
            self.mute &= raw.btn & 1 != 0;
            if self.mute { c.gun = false }
            c.sprint = self.sprint;
            c.manual = true;
            c.stance = raw.hit(K_SHIFT);
            if c.stance { self.sprint = false; self.done(H_JUMP) }
            if dash { c.dash = Some(c.mv) }
        } else {
            c.stance = raw.hit(K_SHIFT);
            if raw.hit(K_E | K_F) { let to = self.nearest(me).or(Some(me + self.world.pl.face * 6.0)); if raw.hit(K_E) { c.lob = to } else { c.big = to } }
            // A legacy touch host turns a canvas tap into a click.
            if lab && raw.btn_p & 1 != 0 { c.aim = (self.view.ground(self.mouse, 0.45) - me).norm(); c.fire = true }
            if let Some(d) = g.gun { c.aim = self.view.dir(me, d); c.gun = true; c.assist = 17.0 }
            // A thumb held at the rim without shooting breaks into a run.
            self.run_t = if g.mv.len() > 0.97 && !c.gun { self.run_t + dt } else { 0.0 };
            c.sprint = self.run_t > 0.45;
        }
        // From the menu.
        if let Some(j) = self.job.take() { c.order = Some(me); c.job = j }
        if let (Some(j), Some(to)) = (self.place.filter(|&j| gate_ui::own(j)), self.spot) { self.spot = None; let way = self.plan_way(raw.flags & F_TOUCH != 0); self.raise_at(j, to, way) }
        if let (Some(j), Some(to)) = (self.place, self.spot.take()) { c.order = Some(to); c.job = j; if Self::planned(j) { c.dir = works::heading(self.plan_way(raw.flags & F_TOUCH != 0)) } self.place = None }
        if let Some((to, foe)) = self.sent.take() { c.order = Some(to); if let Some(id) = foe { c.job = J_ATTACK; c.foe = id } }
        c.who = to_whom.unwrap_or(self.who);
        c.seek |= self.seek;
        // The old disc that banks off walls lives on in the lab.
        if lab && c.seek { c.seek = false; c.fire = !self.lab_q; self.lab_q = true } else { self.lab_q = false }
        if let Some((d, power)) = g.flick.filter(|_| lab) {
            c.aim = self.view.dir(me, d);
            c.fire = true;
            c.power = power;
        }
        if let Some(p) = g.tap.filter(|_| lab) { c.aim = (self.view.ground(p, 0.45) - me).norm(); c.fire = true }
        if touch {
            self.lob_at = None;
            self.hover.calm = if c.gun || c.fire || c.knife || c.seek || self.pull.is_some() || self.thrown.is_some() { 0.0 } else { self.hover.calm + dt };
            self.step_finds(dt);
            // A thumb sweep of 110 px covers the full lob range.
            let map = |v: &view::View, d: V2| if d.len() < 9.0 { None } else { Some(me + v.dir(me, d) * (1.6 + (d.len() - 9.0) / 11.0)) };
            if let Some((a, b)) = self.pull {
                let d = b - a;
                let spot = map(&self.view, d).or(self.nearest(me)).unwrap_or(me + self.world.pl.face * 5.0);
                self.lob_at = Some(self.world.lob_target(spot));
            }
            if let Some(d) = self.thrown.take() {
                let to = map(&self.view, d).or(self.nearest(me));
                if self.big && self.world.has_big() { c.big = to } else { c.lob = to }
            }
        }
        // Nothing pressed and somebody about to shoot: they defend themselves.
        // Never at people who have not noticed them, nor against the mouse.
        let threat = if self.manual || c.gun || c.fire || c.knife || c.seek || self.lob_at.is_some() || self.world.lab || self.world.pl.stance != 0 || (!touch && !self.pad && self.mouse_t < 1.2) { None } else { self.world.threat() };
        self.threat_t = if threat.is_some() { self.threat_t + dt } else { 0.0 };
        if let (Some(d), true) = (threat, self.threat_t > 0.3) { c.aim = d; c.gun = true; c.assist = 14.0; c.rough = true }
        else if c.gun { self.done(H_SHOOT) }
        if self.world.pl.focus >= 1.0 && self.world.pl.mark != 0 && c.gun { self.done(H_FOCUS) }
        if c.knife { self.done(H_KNIFE) }
        if c.order.is_some() && self.world.mates.iter().any(|m| m.live) { self.done(H_MATE) }
        if c.jump { self.done(H_JUMP) }
        if c.lob.is_some() && self.world.pl.lob_cd <= 0.0 || c.big.is_some() && self.world.pl.big_cd <= 0.0 { self.done(H_BOMB) }
        if c.dash.is_some() { self.done(H_SPRINT) }
        let h = self.hint();
        if h != self.hint_now { self.hint_now = h; self.hint_t = 0.0 }
        // Nothing to press here, so it leaves by itself. The others make way
        // for the next after a while, and come again later.
        if let Some(i) = h {
            if self.hint_t > 7.0 && matches!(i as u32, H_COVER | H_PORTAL) { self.done(i as u32) }
            else if self.hint_t > HINT_TIME { self.hint_at[i] = self.t + HINT_REST; self.hint_t = 0.0 }
        }
        self.hint_t += dt;
        // Time to think while the menu is open.
        if self.world.stand.bench { self.world.stand.bench = false; self.open_shop(true) }
        if self.shop { return }
        let dt = if self.world.stand.talk > 0 { c = Cmd { power: 1.0, ..Cmd::default() }; dt * 0.02 } else if self.map { c.gun = false; dt * 0.1 } else if self.menu.is_some() || self.place.is_some() || self.slow && raw.btn & 2 != 0 && raw.flags & F_TOUCH == 0 && self.squad_bits() != 0 { dt * 0.3 } else { dt };
        if raw.flags & F_BOT != 0 { c = self.world.autopilot(1.0) }
        self.world.step(&c, dt);
        #[cfg(lab)]
        self.step_hall(dt);
        if self.world.lab || self.world.range.on { return }
        // Two humans: the host's session decides how a mission or a base ends.
        if self.co.role == 1 { self.coop_outcome(); return }
        if self.world.site.on {
            let s = &self.world.site;
            let out = if s.lost { Some(Screen::Over) } else if s.won && self.world.clear_t > 1.0 { Some(Screen::Win) } else { None };
            if let Some(s) = out { self.bring_home(s == Screen::Win); self.world.hitstop = 0.0; self.synth.playing = false; self.go(s) }
            return;
        }
        if !self.world.pl.alive { self.world.hitstop = 0.0; self.finish(false); return }
        if self.world.cleared && self.world.clear_t > 1.15 {
            let last = self.world.wave == FINAL_WAVE;
            if self.world.wave % 5 == 0 { self.world.heal(3); self.tries = (self.tries + 1).min(5) } else {
                self.world.heal(1);
                // A base taken at the first go brings a lost try back.
                if !self.fell && self.tries < TRIES { self.tries += 1; self.back = true } else { self.back = false }
            }
            self.fell = false;
            if last { self.finish(true) } else { self.offer_perks() }
        }
    }
    /// Who goes to `to`: whoever is picked, else the closest or the next one.
    fn sent_by(&self, to: V2, long: bool) -> Option<usize> {
        if self.who.count_ones() == 1 { Some(self.who.trailing_zeros() as usize) } else if long { self.world.closest_mate(to) } else { self.next_up() }
    }
    /// Whose turn it is to be placed: round and round, without those who are
    /// always with the player or lie hurt.
    fn next_up(&self) -> Option<usize> { (0..MAX_MATES).map(|d| (self.turn as usize + d) % MAX_MATES).find(|&k| { let m = &self.world.mates[k]; m.live && m.down <= 0.0 && !m.with }) }
    /// Masks for left, right, up and down of the shooting hand.
    fn shoot_keys(&self) -> (u64, u64, u64, u64) {
        if self.ijkl { (K_J, K_L, K_I, K_K) } else { (K_L, K_QUOTE | K_BRACKET, K_P, K_SEMI | K_SLASH | K_DOT) }
    }
    fn shoot_names(&self) -> &'static str { if self.ijkl { "J I K L" } else if self.wide { "L P Ö Ä" } else { "L P - Å" } }
    /// The hint on show: the first that is new and can be used right now.
    fn hint(&self) -> Option<usize> {
        // On the test ground the squad is there from the start.
        if self.world.range.on && self.rec.hints & 1 << H_MATE == 0 && !(self.world.range.bare() && !self.world.mates.iter().any(|m| m.live)) { return Some(H_MATE as usize) }
        let w = &self.world;
        let me = w.pl.p;
        let foes = |r: f32| w.en.iter().any(|e| e.live && e.foe && e.spawn <= 0.0 && e.kind != DUMMY && e.vis > 0.3 && (e.p - me).len() < r);
        let (seen, close) = (foes(15.0), foes(8.0));
        let calm = w.alarm().0 == 0;
        HINT_ORDER.iter().copied().find(|&i| self.rec.hints & (1 << i) == 0 && self.t >= self.hint_at[i] && match i as u32 {
            H_HACK => w.at_term(),
            H_PORTAL => !w.range.on,
            H_SHOOT | H_DISC | H_FOCUS => seen,
            H_COVER | H_BOMB => !calm,
            H_TURN => w.pl.turners > 0 && close && calm,
            H_KNIFE => close && calm,
            H_WEAPON => (0..ARMS.len()).filter(|&k| w.has_arm(k)).count() > 1,
            H_MATE => w.mates.iter().any(|m| m.live),
            _ => true,
        })
    }
    /// The nearest enemy roughly the way the player is aiming, seen or not.
    fn ahead(&self, me: V2) -> Option<V2> {
        let mut b = (10.5f32, None);
        for e in self.world.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.vis > 0.3) {
            let d = e.p - me;
            if d.len() > 2.4 && d.len() < b.0 && d.norm().dot(self.aim_dir) > 0.8 { b = (d.len(), Some(e.p + e.v * 0.4)) }
        }
        b.1
    }
    fn nearest(&self, me: V2) -> Option<V2> {
        let mut b = (12.0f32, None);
        for e in self.world.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && e.vis > 0.3) {
            let l = (e.p - me).len();
            if l < b.0 { b = (l, Some(e.p + e.v * 0.4)) }
        }
        b.1
    }

    fn drain_events(&mut self) {
        if self.world.seeker.state == crate::seek::D_LOCK { self.done(H_DISC) }
        let n = self.world.ev_n;
        let vol = if self.screen == Screen::Title { 0.0 } else { self.world.tune[SFX] };
        for i in 0..n {
            let e = self.world.ev[i];
            self.fx.event(&e);
            if e.k == EV_PICK { self.note = (0.0, e.a as u8) }
            if e.k == EV_TURN { self.note = (0.0, 255); self.done(H_TURN) }
            if e.k == EV_DOOR && e.a >= HK_ALARM && !(self.world.site.on && e.a >= watch::WT_ALERT) { self.note = (0.0, 200 + (e.a - HK_ALARM) as u8); if e.a >= HK_DONE && e.a < watch::WT_ALERT { self.done(H_HACK) } }
            if e.k == EV_BLAST && e.b < tactics::BLAST_FLASH {
                // The pressure wave stops where a wall stops it.
                let mut reach = [0.0f32; fx::RAYS];
                for (k, r) in reach.iter_mut().enumerate() { *r = self.world.reach(e.p, from_angle(k as f32 / fx::RAYS as f32 * 6.28319), e.a, e.z + 0.5) }
                self.fx.shock(e.p, e.a, reach);
            }
            // What is far away is faint.
            let d = e.p - self.world.pl.p;
            let far = (1.0 - (d.len() - 9.0).max(0.0) / 22.0).max(0.12);
            self.synth.event(&e, d.x / HALF_W * 0.8, vol * far * far);
        }
        self.world.ev_n = 0;
    }

    fn sound(&mut self, dt: f32) {
        let w = &self.world;
        let mut heat = if w.lab { 0.35 } else { (if w.portal.live { 0.14 + 0.22 * w.alarm().0 as f32 + if w.portal.state == hunt::P_OPEN { 0.2 } else { 0.0 } } else { 0.2 + (w.alive() as f32 / 14.0).min(0.45) }) + w.pl.flow * 0.035 };
        if self.screen != Screen::Play { heat = 0.1 }
        if w.boss().is_some() { heat += 0.2 }
        self.synth.intensity = lerp(self.synth.intensity, heat.min(1.0), 1.0 - decay(1.2, dt));
        // Menus over a run rest the band; the run brings it back.
        let music = if self.screen == Screen::Play { w.tune[MUSIC] * 0.8 } else { 0.0 };
        let n = self.synth.render(&mut self.pcm, dt, music);
        self.header[23] = n as u32;
        self.header[24] = RATE;
    }

    // ---- drawing ---------------------------------------------------------

    fn present(&mut self, raw: &Raw, dt: f32) {
        self.renders += 1;
        let shake = self.fx.shake_px(if self.still { 0.0 } else { self.world.tune[SHAKE] });
        self.view.inset = match (self.panel && self.world.lab, panel_size(raw.w, raw.h)) {
            (true, (true, w, _)) => if raw.flags & F_TOUCH != 0 { [w, 0.0, 0.0] } else { [0.0, w, 0.0] },
            (true, (false, _, h)) => [0.0, 0.0, h],
            _ => [0.0; 3],
        };
        let pl = &self.world.pl;
        // A little ahead of the player: where they look and where they go.
        let focus = pl.p + if self.world.lab { V2::ZERO } else { pl.face * 1.3 + pl.v.clamp_len(8.0) * 0.18 };
        // In the compound more of the ground shows, and with a scope or good
        // eyes the view leans a long way towards whatever the mouse is on.
        let far = if self.world.site.on && self.screen == Screen::Play { self.world.me().far } else { 0.0 };
        let scoped = far > 0.0 && pl.weapon == SNIPER;
        let want = if far > 0.0 && raw.flags & F_TOUCH == 0 && !self.pad { let d = v2((self.mouse.x / raw.w.max(1.0) - 0.5) * 2.0, (self.mouse.y / raw.h.max(1.0) - 0.5) * 2.0); let d = d.clamp_len(1.0); if scoped { v2(d.x * 15.0, d.y * 10.0) } else { d * 6.0 } } else if scoped { pl.face * 11.0 * pl.focus.max(0.4) } else { V2::ZERO };
        self.lean = self.lean.lerp(want, 1.0 - decay(3.0, dt));
        self.zoom = lerp(self.zoom, if !self.world.site.on || self.screen != Screen::Play { 1.0 } else if scoped { 0.7 } else { 0.8 }, 1.0 - decay(3.0, dt));
        if (self.zoom - 1.0).abs() < 0.003 { self.zoom = 1.0 }
        let mut tune = self.world.tune;
        tune.0[CAM_ZOOM] *= (self.zoom * 100.0).round() / 100.0;
        let focus = focus + self.lean;
        self.cam = focus;
        self.view.update(raw.w, raw.h, &tune, focus, v2(self.world.hw, self.world.hh), shake, dt);
        let play = self.screen == Screen::Play;
        let bits = self.squad_bits() & self.who;
        let mouse = raw.flags & F_TOUCH == 0 && !self.pad;
        let g = Guide {
            // All of them are only marked for a moment.
            sel: if let Some(k) = self.hold.and_then(|h| h.k).or((self.hover.a > 0.25).then_some(self.hover.k)).filter(|_| play) { 1 << k } else if play && (self.who != u8::MAX || self.who_t < 1.5) { bits } else { 0 },
            plan: self.place.filter(|&j| play && Self::planned(j)).map(|j| render::Plan { job: j, p: self.plan_at(!mouse), way: works::heading(self.plan_way(!mouse)), ok: self.plan_bad(!mouse) == 0 }),
            aim: play && self.lob_at.is_none() && self.place.is_none(),
            lob: if play { self.lob_at } else { None },
            sector: self.hold.and_then(|h| Some(zone::Zone::new(self.world.stand_of(h.on?), h.edge?, h.to))).filter(|_| play),
            zones: self.zones_shown(play),
            send: self.hold.filter(|h| h.edge.is_none() && !h.given).and_then(|h| h.k.map(|k| (k, h.to))).filter(|_| play),
            kind: THROWS[self.toss as usize],
            big: if raw.flags & F_TOUCH != 0 { self.big && self.world.has_big() } else { self.lob_big },
        };
        self.gfx.frame(&self.world, &self.fx, &self.view, &g, self.t, dt);
        for i in 0..16 { self.scene[i] = self.view.vp[i].to_bits() }
        for i in 0..3 { self.scene[16 + i] = self.view.eye[i].to_bits() }
        self.scene[19] = 2;
        for (i, v) in [0.42f32, 0.86, 0.3].iter().enumerate() { self.scene[20 + i] = v.to_bits() }
        self.scene[25] = 0xff16_0e0a;
        self.scene[26] = 0xff24_170f;
        self.scene[28] = 0xffc8_d8e6;
        self.scene[29] = 0xff9c_8474;
        self.hud(raw);
        self.coop_hud(raw);
        self.header[4] = self.gfx.ops.as_ptr() as usize as u32;
        self.header[5] = (self.gfx.ops_n * 28) as u32;
        (self.header[6], self.header[7]) = self.art.send();
        self.header[8] = self.gfx.draws.as_ptr() as usize as u32;
        self.header[9] = self.gfx.d as u32;
        self.header[11] = (self.ui.n * 4) as u32;
    }

    /// The scanner's screen: its side, left and top.
    fn scanner_at(&self) -> (f32, f32, f32) {
        let s = if self.view.portrait() { 104.0 } else { (self.view.h * 0.23).clamp(112.0, 190.0) }.round();
        (s, self.view.w - s - 14.0, 64.0)
    }

    fn hud(&mut self, raw: &Raw) {
        let (w, h) = (raw.w, raw.h);
        let u = (w.min(h * 1.5) / 560.0).clamp(0.82, 1.35);
        self.ui.begin();
        match self.screen {
            Screen::Team => self.team_ui(w, h, u),
            Screen::Title => self.title_ui(w, h, u, raw.flags & F_TOUCH != 0),
            Screen::Play => { self.hover_ui(); self.play_ui(w, h, u, raw); self.finds_ui(w, h) }
            Screen::Perk => self.perk_ui(w, h, u),
            Screen::Pause => self.pause_ui(w, h, u),
            Screen::Over | Screen::Win => self.over_ui(w, h, u),
        }
        if self.panel { self.panel_ui(w, h, raw.flags & F_TOUCH != 0) }
        if self.shop { self.ui.hits_n = 0; self.shop_ui(w, h, u, raw.flags & F_TOUCH != 0) }
        // Which version this is, small, in the free corner of every screen.
        let v = Txt::new().s(style::NAME).s(" ").s(style::EDITION).s("   ").s(VERSION);
        if raw.flags & F_TOUCH == 0 || self.screen == Screen::Title && !self.shop {
            self.ui.text(0, false, 10.0, h - 21.0, 13.0, c(crate::style::SOFT, 0.75), v.str());
        }
        self.ui.end();
    }

    fn title_ui(&mut self, w: f32, h: f32, u: f32, touch: bool) {
        let names = Txt::new().s("WASD move, ").s(self.shoot_names()).s(" or mouse shoot, Space jumps, V knife, E grenade, 5 to 0 weapons, 1 to 4 squad");
        let (ui, art) = (&mut self.ui, &self.art);
        if art.has(art::BACKDROP) { let k = (w / 640.0).max(h / 360.0); art.draw(ui, art::BACKDROP, (w - 640.0 * k) * 0.5, (h - 360.0 * k) * 0.5, 640.0 * k, 360.0 * k, 1.0); }
        ui.rect(0.0, 0.0, w, h, c(crate::style::SCRIM, 0.62));
        let side = w >= 500.0 && h < 560.0;
        let wide = side || w > h * 1.05 && w >= 700.0;
        let mobile = touch || side || w < 600.0;
        let bw = (250.0 * u).min(w - 48.0).min(if side { w * 0.41 } else { w });
        let x = if side { (w * 0.05).min(42.0) } else if wide { w * 0.07 } else { (w - bw) * 0.5 };
        let al = if wide { 0 } else { 1 };
        let tx = if wide { x } else { w * 0.5 };
        let live = self.snap.live;
        let rows = if live { 5.0 } else { 4.0 };
        let gap = if h < 430.0 { 5.0 } else { 10.0 };
        let notice_w = if side { (w - x - bw - 28.0).min(368.0) } else { (w - 20.0).min(368.0) };
        let extra = if mobile { 55.0 } else { 0.0 };
        let reserve = if side { 0.0 } else { notice_w * 0.336 + extra + 8.0 + if self.rec.runs > 0 { 26.0 } else { 0.0 } };
        let room = h - reserve - 34.0;
        let bh = (50.0 * u).max(44.0).min((room - 51.0) / rows - gap).max(36.0);
        let head = room - rows * (bh + gap);
        let caption = if head < 90.0 { 0.0 } else { 34.0 * u };
        let ts = (66.0 * u).min(w * 0.135).min(h * 0.17).min((head - caption) / 1.18).max(20.0);
        let total = ts * 1.14 + caption + rows * (bh + gap);
        let desktop = !mobile && h >= 640.0;
        let mut y = if desktop {
            let extent = ts * 1.1 + 60.0 * u + rows * (bh + 10.0);
            ((h - extent) * 0.46).max(48.0)
        } else { 8.0 + ((room - total) * 0.46).max(0.0) };
        // The name: a picture once there is one, plain type until then.
        let mark = (bw.min(ts * 1.1 * 320.0 / 88.0), ts * 1.1);
        if !art.draw(ui, art::WORDMARK, if wide { x } else { (w - mark.0) * 0.5 }, y, mark.0, mark.0 * 88.0 / 320.0, 1.0) {
            let across = ts * 1.75;
            let x = if wide { x } else { w * 0.5 - across * 0.5 - 40.0 * u };
            ui.text(0, true, x, y, ts, c(crate::style::ACCENT, 1.0), style::NAME);
            ui.rect(x + across + 6.0 * u, y + ts * 0.18, 1.0, ts * 0.62, c(crate::style::ACCENT, 0.5));
            ui.text(0, false, x + across + 18.0 * u, y + ts * 0.36, 19.0 * u, c(crate::style::TEXT, 0.92), style::EDITION);
        }
        y += ts * 1.14;
        if caption > 0.0 {
            ui.text(al, false, tx, y, (17.0 * u).min(if side { (bw + 8.0) / 22.0 } else { (w - 18.0) / 23.0 }), c(crate::style::TEXT, 0.92), if side { "Reach the portal." } else { "Break into their base before the portal opens." });
            y += if desktop { 40.0 * u } else { caption };
        }
        if live {
            let t = Txt::new().s("Continue: base ").i(self.snap.wave as i64);
            ui.button(B_CONT, x, y, bw, bh, t.str(), 19.0 * u, true);
            y += bh + gap;
        }
        ui.button2(B_RUN, x + (bw - 8.0) * 0.5 + 8.0, y, (bw - 8.0) * 0.5, bh, "With a team", "The same, take 1 to 4", 15.5 * u, false);
        ui.button2(B_PLAY, x, y, (bw - 8.0) * 0.5, bh, "New run", "Base after base, alone", 15.5 * u, !live);
        y += bh + gap;
        let half = (bw - 8.0) * 0.5;
        ui.button2(B_SITE, x, y, half, bh, "The compound", "Sneak, with a team", 15.5 * u, false);
        ui.button2(mission::B_GATE, x + half + 8.0, y, half, bh, story::MISSION, "Hold the line", 15.5 * u, false);
        y += bh + gap;
        let third = (bw - 16.0) / 3.0;
        ui.button2(B_RANGE, x, y, third, bh, "Range", "Practise", 15.0 * u, false);
        ui.button2(B_LAB, x + third + 8.0, y, third, bh, "Lab", "Physics", 15.0 * u, false);
        ui.button2(forge_ui::B_SHOP, x + (third + 8.0) * 2.0, y, third, bh, "Workshop", "Weapons", 15.0 * u, false);
        y += bh + gap;
        // Two humans, in a private game: Iris opens its own multiplayer panel.
        ui.button2(B_FRIEND, x, y, bw, bh, "Play with a friend", "Iris co-op   rfl.fi", 15.5 * u, false);
        y += bh + gap;
        let cx = if side { (w + x + bw) * 0.5 } else if wide { (x + bw * 0.5).max(notice_w * 0.5 + 6.0) } else { w * 0.5 };
        if side { y = ((h - notice_w * 0.336 - extra) * 0.5).max(40.0) }
        y = ui.network_notice(cx, y, notice_w);
        if mobile {
            ui.rect(cx - notice_w * 0.5, y, notice_w, 55.0, c(0x050e18, 0.94));
            ui.text(1, true, cx, y + 5.0, 14.0, c(crate::style::ACCENT, 1.0), "Mobile support is experimental");
            ui.text(1, false, cx, y + 25.0, 13.0, INK, if self.gest.swap { "Move on the right. Aim and fire on the left." } else { "Move on the left. Aim and fire on the right." });
            y += 55.0;
        }
        if self.rec.runs > 0 {
            let t = Txt::new().s("Best score ").i(self.rec.score as i64).s("   Bases cleared ").i(self.rec.wave as i64);
            ui.text(1, false, cx, (y + 5.0).min(h - 44.0), 14.0 * u, c(crate::style::SOFT, 1.0), t.str());
        }
        if !mobile && y + 44.0 * u < h - 24.0 { ui.text(al, false, tx, h - 44.0, 13.5 * u.min(1.1), c(crate::style::FAINT, 1.0), names.str()) }
    }

    fn play_ui(&mut self, w: f32, h: f32, u: f32, raw: &Raw) {
        let touch = raw.flags & F_TOUCH != 0;
        let names = self.shoot_names();
        let tip = self.hint_now;
        let world = &self.world;
        let scanner = self.scanner_at();
        let orders = self.menu.map(|at| (at, self.orders()));
        let marks = self.marks(4.0 + 17.0 * (1.0 - self.world.pl.focus) + 9.0 * self.world.pl.spray);
        let ui = &mut self.ui;
        // Blinded: white at first, then the world comes back.
        if world.pl.blind > 0.0 && world.pl.alive { ui.rect(0.0, 0.0, w, h, c(0xf6f8ff, (world.pl.blind / tactics::BLIND * 1.5).min(0.95))) }
        // Short of breath: it closes in from the edges, and says why.
        let air = if world.pl.alive { (world.blaze.air / blaze::BREATH).min(1.0) } else { 0.0 };
        if air > 0.05 {
            for k in 0..5 { let e = (k as f32 + 1.0) * 0.045 * h * air; let col = c(0x0a0807, 0.32 * air); ui.rect(0.0, 0.0, w, e, col); ui.rect(0.0, h - e, w, e, col); ui.rect(0.0, 0.0, e, h, col); ui.rect(w - e, 0.0, e, h, col) }
            if air > 0.3 { ui.text(1, true, w * 0.5, h * 0.3, 24.0, c(if air > 0.75 { 0xff6a4a } else { 0xffd27a }, 1.0), if touch { "Smoke! Get out of it" } else { "Smoke! Get out of it, or lie low" }) }
        }
        let b = 44.0;
        // Iris keeps its overlay button in a corner: top right on touch screens,
        // a pill at the top left otherwise. Both corners stay clear of ours.
        let bx = w - b - if touch { 66.0 } else { 10.0 };
        let lx = if touch { 14.0 } else { 168.0 };
        if !self.panel && self.co.role == 0 {
            let lit = ui.lit(B_PAUSE);
            ui.rect(bx, 8.0, b, b, c(if lit { crate::style::CONTROL_LIT } else { 0x1a2538 }, 0.85));
            ui.rect(bx + 15.0, 21.0, 5.0, 18.0, INK);
            ui.rect(bx + 25.0, 21.0, 5.0, 18.0, INK);
            ui.hit(B_PAUSE, bx, 8.0, b, b, false);
        }
        if world.lab {
            ui.text(0, true, lx, 14.0, 18.0 * u, c(crate::style::ACCENT, 1.0), "Physics lab");
            if !self.panel {
                ui.button(B_TUNE, bx - 100.0 - 8.0, 8.0, 100.0, b, "Sliders", 16.0, true);
            }
        } else {
            let range = world.range.on;
            let site = world.site.on;
            let t = if site { Txt::new() } else if range { Txt::new().s(self.world.range.title()) } else { Txt::new().s("Base ").i(world.wave as i64) };
            ui.text(0, true, lx, 11.0, 19.0 * u, INK, t.str());
            // One mark for each try left.
            for k in 0..if range || site { 0 } else { self.tries.min(5) } { ui.rect(lx + 78.0 * u + k as f32 * 13.0, 15.0, 9.0, 9.0, c(crate::style::ACCENT, 1.0)) }
            if w > 420.0 && !site {
                let left = world.en.iter().filter(|e| e.live && e.foe && e.kind != DUMMY).count() as i64;
                let t = if world.cleared { Txt::new().s("Clear") } else { Txt::new().i(left).s(if left == 1 { " enemy" } else { " enemies" }) };
                let t = if world.pl.turners > 0 { t.s(", persuader ready") } else { t };
                ui.text(0, false, lx, 11.0 + 22.0 * u, 13.0 * u, c(crate::style::SOFT, 1.0), t.str());
            }
            // Whose turn the right button is, beside the crosshair.
            let (mut next, mut turn_k) = (None, None);
            if !touch && !self.pad && self.menu.is_none() && self.place.is_none() && !self.map {
                let k = if self.who.count_ones() == 1 { Some(self.who.trailing_zeros() as usize).filter(|&k| k < MAX_MATES && world.mates[k].live) } else { let turn = self.turn as usize; (0..MAX_MATES).map(|d| (turn + d) % MAX_MATES).find(|&k| { let m = &world.mates[k]; m.live && m.down <= 0.0 && !m.with }) };
                let k = self.hold.and_then(|h| h.k).or(k);
                (next, turn_k) = (k, k.filter(|_| !self.hover.sure()));
            }
            // The squad: a figure each, with what they can still take.
            let step = if touch { 46.0 } else { 38.0 };
            // Upright, what the enemies know stands in between.
            let top = if self.view.portrait() { 100.0 } else { 11.0 + 62.0 * u };
            for (i, m) in world.mates[..MAX_MATES].iter().enumerate().filter(|(_, m)| m.live && !site) {
                let (x, y) = (lx + i as f32 * step, top);
                let hurt = m.down > 0.0;
                let picked = if self.who == u8::MAX && next.is_some() { next == Some(i) } else { self.who & 1 << i != 0 };
                ui.rect(x - 6.0, y - 6.0, step - 4.0, 36.0, c(if picked { 0x2a5a4c } else { 0x101a28 }, if picked { 0.95 } else { 0.7 }));
                if picked && self.who != u8::MAX { ui.rect(x - 6.0, y + 30.0, step - 4.0, 2.0, c(0xffffff, 1.0)) }
                let col = c(if hurt { 0xff5a6a } else { 0x8dffd0 }, if hurt && (self.t * 5.0).fract() < 0.4 { 0.35 } else { 1.0 });
                ui.rect(x + 6.0, y, 7.0, 7.0, col);
                ui.rect(x + 3.0, y + 8.0, 13.0, 9.0, col);
                for k in 0..MATE_HP { ui.rect(x + k as f32 * 7.0, y + 20.0, 5.0, 3.0, c(if k < m.hp { 0x8dffd0 } else { 0x33443f }, 1.0)) }
                // What they are good at.
                if m.kind == MEDIC { ui.rect(x + 8.5, y + 9.5, 2.0, 6.0, c(0xd02030, 1.0)); ui.rect(x + 6.5, y + 11.5, 6.0, 2.0, c(0xd02030, 1.0)) }
                if m.kind == ENGINEER { ui.rect(x + 3.0, y - 2.0, 13.0, 3.0, c(0xffc14d, 1.0)) }
                // Always with the player.
                if m.with { ui.rect(x - 6.0, y - 6.0, step - 4.0, 2.0, c(0xffc14d, 1.0)) }
                // Holding fire.
                if m.hush { ui.rect(x + 1.0, y + 11.0, 17.0, 3.0, c(0xff8a6a, 1.0)) }
                if !touch { let t = Txt::new().i(i as i64 + 1); ui.text(0, true, x + 20.0, y - 4.0, 12.0, c(if picked { 0xffffff } else { crate::style::FAINT }, 1.0), t.str()) }
                if !self.panel { ui.hit(B_PICK + i as u16, x - 7.0, y - 8.0, step - 2.0, 44.0, false) }
            }
            if let Some(k) = turn_k { let n = if site { world.mates[k].f as i64 + 1 } else { k as i64 + 1 }; ui.text(0, true, self.mouse.x + 13.0, self.mouse.y + 8.0, 17.0, c(if self.who == u8::MAX { 0x8dffd0 } else { 0xffffff }, 0.95), Txt::new().i(n).str()) }
            if range && self.co.role != 2 && !world.range.bare() && !self.panel { ui.button(B_RAID, bx - 164.0, 8.0, 156.0, b, if touch { "Send an attack" } else { "N: send an attack" }, 15.0, false) }
            let t = Txt::new().i(world.score as i64);
            if !range && !site { ui.text(2, true, bx - 12.0, 11.0, 19.0 * u, INK, t.str()) }
            if self.marked { ui.text(2, false, bx - 12.0, 11.0 + 22.0 * u, 13.0 * u, c(0xffc14d, 1.0), "Lab physics") }
            if let Some(e) = world.boss() {
                let bw = (w * 0.42).min(420.0);
                let x = (w - bw) * 0.5;
                ui.text(1, true, w * 0.5, 8.0, 14.0 * u, c(0xffb0bd, 1.0), "THE WEIR");
                ui.rect(x, 8.0 + 19.0 * u, bw, 9.0, c(0x0b1018, 0.85));
                ui.rect(x + 1.0, 9.0 + 19.0 * u, (bw - 2.0) * (e.hp / e.max_hp).clamp(0.0, 1.0), 7.0, c(0xff4664, 1.0));
            }
        }
        if world.wave_t < 1.8 && !world.lab && !(self.co.role != 0 && world.range.on) {
            let t = if world.site.on { Txt::new().s(if world.stand.on { story::MISSION } else { "The compound" }) } else if world.range.on { Txt::new().s(world.range.title()) } else if world.wave % 5 == 0 { Txt::new().s("The Weir rises") } else { Txt::new().s("Base ").i(world.wave as i64) };
            ui.text(1, true, w * 0.5, h * 0.27, 44.0 * u, INK, t.str());
        }
        // What it is about, a little longer than the name.
        if world.wave_t < 4.5 && !world.lab && !world.site.on && !world.range.on {
            let t = if world.wave % 5 == 0 { "Nothing here but you and it" } else if self.back { "Taken at the first go: you got a try back" } else { "Get the key card, open the portal hall, leave through the portal" };
            ui.text(1, true, w * 0.5, h * 0.27 + 54.0 * u, (17.0 * u).min((w - 30.0) / (t.len() as f32 * 0.52)), c(crate::style::GOLD, 1.0), t);
        }
        // Lob and dash readiness, in coarse steps so the HUD stays cached.
        let pl = &world.pl;
        let gauge = |ui: &mut Ui, x: f32, y: f32, label: &str, k: f32, col: u32| {
            let bw = 74.0 * u;
            ui.text(0, true, x, y - 17.0 * u, 12.5 * u, c(if k >= 1.0 { col } else { crate::style::FAINT }, 1.0), label);
            ui.rect(x, y, bw, 6.0, c(0x0b1018, 0.85));
            ui.rect(x, y, bw * (k * 12.0).floor() / 12.0, 6.0, c(col, if k >= 1.0 { 1.0 } else { 0.55 }));
        };
        let gy = h - if self.view.portrait() { 26.0 } else { 18.0 };
        let gx = if self.panel && w > h { if touch { w - 16.0 - 452.0 * u } else { 16.0 } } else { w * 0.5 - 226.0 * u };
        let reload = pl.mag_t > 0.0;
        let rounds = Txt::new().s(if pl.weapon == LAUNCHER { rocket::ROUNDS[pl.round as usize % rocket::ROUNDS.len()] } else if pl.trial && pl.weapon == LASER_GUN { "Hunter laser" } else { ARMS[pl.weapon].name }).s(" ").i(pl.mag as i64);
        let rounds = if pl.weapon == SWORD { Txt::new().s("Sword") } else if world.lab { rounds } else { rounds.s(" / ").i(pl.spare[pl.weapon] as i64) };
        let left = [pl.nades, pl.flashes, pl.smokes, pl.mines, pl.wires][self.toss as usize];
        let throws = if world.lab { Txt::new().s("Grenade") } else { Txt::new().s(["Grenades ", "Flashes ", "Smoke ", "Mines ", "Tripwires "][self.toss as usize]).i(left as i64) };
        let full = pl.mag as f32 / world.mag_cap() as f32;
        if !touch {
            let short = world.strain() > 0.2;
            gauge(ui, gx, gy, if world.is_jammed() { "Jammed: R" } else if reload { "Reloading" } else if pl.mag <= 0 && pl.weapon != SWORD && (world.lab || pl.spare[pl.weapon] > 0) { "Empty: R" } else if short { if pl.stance == crate::body::UP { "Heavy: crouch" } else { "Too heavy" } } else { rounds.str() }, if reload { 0.999 - pl.mag_t / world.reload_time() } else { full.max(0.0) }, if full > 0.27 && !reload && !short && !world.is_jammed() { 0xffe9b0 } else { 0xff8a6a });
            gauge(ui, gx + 136.0 * u, gy, throws.str(), if left > 0 || world.lab { 1.0 - pl.lob_cd / world.lob_cooldown() } else { 0.0 }, 0xffc14d);
            if world.has_big() { gauge(ui, gx + 220.0 * u, gy, "Big bomb", 1.0 - pl.big_cd / BIG_COOLDOWN, 0xff9a4d) }
            gauge(ui, gx + 298.0 * u, gy, "Dash", 1.0 - pl.dash_cd / DASH_COOLDOWN, crate::style::ACCENT);
            // On touch the button itself shows this.
            if !world.lab && !touch {
                let d = &world.seeker;
                let (t, k) = match d.state { D_READY => ("Disc", 1.0), D_LOCK => ("Locking", d.n as f32 / world.max_locks() as f32), D_CHARGE => ("Charging", 1.0 - d.cd / world.charge_time()), _ => ("In flight", 0.0) };
                gauge(ui, gx + 378.0 * u, gy, t, k, 0x6fd8ff);
            }
        }
        if world.portal.live && !world.cleared && !self.panel && !world.site.on && !(world.range.bare() && !world.en.iter().any(|e| e.live && e.foe)) {
            // What they know, and how the portal stands.
            let (a, n) = world.alarm();
            let t = match a { 2 => Txt::new().s("They see you"), 1 if world.watch.on > 0.0 => Txt::new().s("Intruder alert ").i(world.watch.on.ceil() as i64).s(" s, ").i(n as i64).s(" searching"), 1 => Txt::new().i(n as i64).s(" searching for you"), _ if world.watch.on > 0.0 => Txt::new().s("Intruder alert ").i(world.watch.on.ceil() as i64).s(" s"), _ => Txt::new().s("Nobody knows where you are") };
            let q = &world.portal;
            let p = match q.state {
                hunt::P_BUILD => Txt::new().s(if world.locked && !world.card { "Get the key card, portal " } else { "Stop the engineer, portal " }).i((q.k * 100.0) as i64).s("% built"),
                hunt::P_OPEN => Txt::new().s("Portal open: shoot it shut, ").i((q.hp / q.max * 100.0).ceil() as i64).s("%"),
                _ if q.t < hunt::TURN_TIME => Txt::new().s("Portal ready in ").i((hunt::TURN_TIME - q.t).ceil() as i64),
                _ => Txt::new().s("Enter the portal"),
            };
            let y = if self.view.portrait() { 62.0 } else { 7.0 };
            let fs = if h < 480.0 { 13.0 } else { 15.0 * u.min(1.1) };
            // Beside the scanner, not under it.
            let mid = if self.view.portrait() { scanner.1 * 0.5 } else { w * 0.5 };
            ui.text(1, true, mid, y, fs, c(match a { 2 => 0xff7a6a, 0 if world.watch.on > 0.0 => 0xffa14d, 0 => crate::style::ACCENT, _ => 0xffd84d }, 1.0), t.str());
            if !world.range.on { ui.text(1, true, mid, y + fs * 1.3, fs, c([0xffc14d, 0xff7a6a, crate::style::ACCENT][q.state as usize], 1.0), p.str()); }
        }
        if world.portal.live && !world.cleared && !self.panel && !world.site.on {
            // Which way to go while it is off the screen: the card, then the portal.
            let card = world.locked && !world.card;
            let to = if card { world.card_p } else { world.portal.p };
            let at = self.view.screen(to, 0.3);
            if card && !world.view[World::cell(to)] && at.x > 0.0 && at.x < w && at.y > 0.0 && at.y < h {
                ui.text(1, true, at.x.round(), (at.y - 8.0).round(), 14.0, c(0x7fe0ff, 0.9), "Key card");
            }
            if world.denied > 0.0 { ui.text(1, true, w * 0.5, h * 0.4, 20.0 * u, c(0xff8a6a, 1.0), "Locked: you need the key card") }
            if !world.range.on && (at.x < 0.0 || at.x > w || at.y < 0.0 || at.y > h) {
                let d = to - pl.p;
                let k = ((d.angle() / 0.785398).round() as i32).rem_euclid(8) as usize;
                let t = Txt::new().s(["\u{2192}", "\u{2198}", "\u{2193}", "\u{2199}", "\u{2190}", "\u{2196}", "\u{2191}", "\u{2197}"][k]).s(if card { " Key card " } else { " Portal " }).i(d.len() as i64).s(" m");
                let bw = if card { 148.0 } else { 128.0 };
                let n = d.norm();
                let reach = ((w * 0.5 - bw * 0.5 - 14.0) / n.x.abs().max(0.01)).min((h * 0.5 - if self.view.portrait() { 124.0 } else { 88.0 }) / n.y.abs().max(0.01));
                let (x, mut y) = (w * 0.5 + n.x * reach, h * 0.5 + n.y * reach);
                // Not behind the scanner.
                let (s, sx, sy) = scanner;
                if world.scan && x + bw * 0.5 > sx - 8.0 { y = y.max(sy + s * 1.2 + 26.0) }
                // Nor on the thumb's buttons.
                let x = if touch && y > h - 190.0 { x.min(w - 190.0 - bw * 0.5) } else { x };
                ui.rect((x - bw * 0.5).round(), (y - 13.0).round(), bw, 26.0, c(crate::style::PANEL, 0.8));
                ui.text(1, true, x.round(), (y - 8.0).round(), 15.0, c(if card { 0x7fe0ff } else { [0xffc14d, 0xd890ff, crate::style::ACCENT][world.portal.state as usize] }, 1.0), t.str());
            }
            // The name of the room, on the way in.
            let here = PLACES[world.place[World::cell(pl.p)] as usize % PLACES.len()];
            if world.wave_t > 1.8 && !here.is_empty() { ui.text(0, false, lx, 11.0 + 40.0 * u, 13.0 * u, c(crate::style::FAINT, 1.0), here) }
        }
        if world.range.on && !self.panel {
            for &(x, y, s) in range::SIGNS.iter().filter(|_| !world.range.bare()) {
                let at = self.view.screen(v2(x, y), 0.0);
                if at.x < 20.0 || at.x > w - 20.0 || at.y < 50.0 || at.y > h - 50.0 { continue }
                ui.text(1, true, at.x.round(), (at.y - 7.0).round(), 14.0, c(0xe8f2d8, 0.75), s);
            }
            let (k, t) = world.range.said;
            if t > 0.0 { ui.text(1, true, w * 0.5, h * 0.24, 24.0 * u, c(if k == 1 { 0xffc14d } else { 0xff7a6a }, t.min(1.0)), if k == 1 { "Attack coming: hold your ground" } else { "That would have killed you" }) }
        }
        if !self.panel {
            // What they call to each other, where it comes from.
            // Never on top of each other, nor on the buttons of a phone's team.
            let roof = if touch && world.site.on { self.row_y + 62.0 } else { 100.0 };
            let (mut taken, mut taken_n) = ([(0.0f32, 0.0f32, 0.0f32); 8], 0);
            for q in world.says.iter().filter(|q| q.2 > 0.0 && (q.0 - pl.p).len() < if q.1 >= 7 { 20.0 } else { 15.0 }) {
                let mut at = self.view.screen(q.0, 2.1);
                // A plan is heard from further off than it can be seen.
                let ours = q.1 >= SAY_CONTACT && q.1 < SAY_GIVE || matches!(q.1, wits::SAY_REAR | wits::SAY_PANIC) || matches!(q.1, site::SAY_SNIP..=site::SAY_WIRE | site::SAY_OUT) || (allies::SAY_ALLY..wits::SAY_WITS).contains(&q.1);
                let gives = q.1 >= SAY_GIVE && q.1 < crate::squad::SAY_WHERE;
                let plan = q.1 >= 7 && !ours && !gives && q.1 != tactics::SAY_EYES;
                if plan { at = v2(at.x.clamp(90.0, w - if touch { 160.0 } else { 90.0 }), at.y.clamp(roof, h - 90.0)) }
                if touch && at.x < 290.0 && at.y < roof && world.site.on { continue }
                if at.x < 40.0 || at.x > w - 40.0 || at.y < 60.0 || at.y > h - 50.0 { continue }
                let text = if q.1 >= wits::SAY_WITS { wits::LINES[(q.1 - wits::SAY_WITS) as usize % wits::LINES.len()] } else if q.1 >= allies::SAY_ALLY { story::ALLIES[(q.1 - allies::SAY_ALLY) as usize % story::ALLIES.len()] } else if q.1 >= tactics::SAY_BOX { CALLS[(q.1 - tactics::SAY_BOX) as usize % CALLS.len()] } else if q.1 >= crate::squad::SAY_WHERE { WHERE[(q.1 - crate::squad::SAY_WHERE) as usize % WHERE.len()] } else { SAID[q.1 as usize % SAID.len()] };
                let half = text.len() as f32 * 4.2;
                for _ in 0..4 {
                    if let Some(o) = taken[..taken_n].iter().find(|o| (o.0 - at.x).abs() < o.2 + half && (o.1 - at.y).abs() < 17.0) { at.y = o.1 + 18.0 }
                }
                if taken_n < taken.len() { taken[taken_n] = (at.x, at.y, half); taken_n += 1 }
                ui.text(1, true, at.x.round(), (at.y - 14.0).round(), if plan { 16.0 } else { 14.0 }, c(if gives { 0xffffff } else if ours { 0x8dffd0 } else if plan { 0xffd08a } else { 0xffb27a }, (q.2 * 2.5).min(1.0)), text);
            }
            // The chief: name and strength over their head, and what they say.
            let q = &world.chief;
            if let Some(e) = world.by_id(q.id).map(|i| &world.en[i]).filter(|e| q.id != 0 && q.met && e.shown) {
                let at = self.view.screen(e.p, 2.0);
                let name = chief::CHIEFS[(e.rank.max(2) - 2) as usize % chief::CHIEFS.len()];
                ui.text(1, true, at.x.round(), (at.y - 34.0).round(), 15.0, c(0xffc0a0, 1.0), name);
                ui.rect(at.x.round() - 50.0, at.y.round() - 15.0, 100.0, 7.0, c(0x0b1018, 0.85));
                ui.rect(at.x.round() - 49.0, at.y.round() - 14.0, 98.0 * (e.hp / e.max_hp).clamp(0.0, 1.0), 5.0, c(0xff4664, 1.0));
            }
            if q.line_t > 0.0 {
                let fs = (19.0 * u).min((w - 40.0) / (q.line.len() as f32 * 0.53));
                let half = q.line.len() as f32 * fs * 0.27 + 10.0;
                let at = self.view.screen(q.at, 2.0);
                let (x, y) = (at.x.clamp(half.min(w * 0.5), (w - half).max(w * 0.5)), (at.y - 62.0).clamp(116.0, h - 150.0));
                ui.rect(x - half, y - 6.0, half * 2.0, fs + 13.0, c(0x200a10, 0.8));
                ui.text(1, true, x.round(), y.round(), fs, c(0xff9a7a, (q.line_t * 2.0).min(1.0)), q.line);
            }
            // What only the cameras see.
            if world.filmed() {
                for e in world.en.iter().filter(|e| e.live && e.foe && e.spawn <= 0.0 && !e.shown) {
                    let (a, b) = (self.view.screen(e.p, 0.0), self.view.screen(e.p, 1.5));
                    if a.x < 0.0 || a.x > w || a.y < 40.0 || b.y > h { continue }
                    let l = (a.y - b.y).max(16.0);
                    let col = c(0x7fe0ff, 0.8);
                    ui.text(1, true, a.x.round(), (b.y - 17.0).round(), 12.0, col, "CAMERA");
                    ui.rect(a.x - l * 0.12, b.y, l * 0.24, l * 0.24, col);
                    ui.rect(a.x - l * 0.2, b.y + l * 0.3, l * 0.4, l * 0.38, col);
                    for k in [-0.17, 0.05] { ui.rect(a.x + l * k, b.y + l * 0.7, l * 0.12, l * 0.3, col) }
                }
            }
            // The disc's targets, as a fighter pilot sees them.
            let d = &world.seeker;
            let mark = |ui: &mut Ui, e: &Enemy, k: f32, col: u32| {
                let at = self.view.screen(e.p, 0.5);
                let r = ((self.view.screen(e.p + v2(e.r + 0.35, 0.0), 0.5).x - at.x).abs() * (1.0 + 1.6 * (1.0 - k))).max(12.0);
                let l = (r * 0.5).round();
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let (x, y) = (at.x + sx * r, at.y + sy * r);
                    ui.rect(if sx < 0.0 { x } else { x - l }, y - 1.0, l, 2.0, col);
                    ui.rect(x - 1.0, if sy < 0.0 { y } else { y - l }, 2.0, l, col);
                }
                (at, r)
            };
            if matches!(d.state, D_LOCK | D_FLY) {
                for k in 0..d.n {
                    let Some(i) = world.by_id(d.locks[k]) else { continue };
                    let (at, r) = mark(ui, &world.en[i], 1.0, c(0xff4a3a, 1.0));
                    ui.rect(at.x - 1.0, at.y - 1.0, 3.0, 3.0, c(0xff4a3a, 1.0));
                    let t = Txt::new().i(k as i64 + 1);
                    ui.text(0, true, (at.x + r + 4.0).round(), (at.y - r - 3.0).round(), 13.0, c(0xff8a7a, 1.0), t.str());
                }
                if let (D_LOCK, Some(i)) = (d.state, world.by_id(d.next)) { mark(ui, &world.en[i], (d.t / world.lock_time()).min(1.0), c(0xffe08a, 0.95)); }
            }
        }
        if let (Some(i), false) = (tip, world.term.on || orders.is_some() || world.site.on) {
            // The goal stands on the screen anyway while a base starts.
            let twice = i as u32 == H_PORTAL && world.wave_t < 4.5;
            if self.hint_t > 0.8 && !twice && !self.panel && !world.cleared {
                let first = Txt::new().s("Shoot: hold ").s(names).s(", or the mouse button");
                let s = if touch { HINTS[i].0 } else if i == 0 { first.str() } else { HINTS[i].1 };
                // Short screens have no floor to spare, so hints share the top bar,
                // between the name of the base and the scanner.
                let low = h < 480.0 && w > h;
                let (x0, x1) = if low { (186.0, scanner.1 - 8.0) } else { (10.0, w - 10.0) };
                let mid = if low { (x0 + x1) * 0.5 } else { w * 0.5 };
                let fs = (16.0 * u).min((x1 - x0 - 30.0) / (s.len() as f32 * 0.5));
                let bw = s.len() as f32 * fs * 0.52 + 30.0;
                let y = if low { 52.0 } else if touch { (h * 0.26).max(scanner.2 + scanner.0 * 1.2 + 14.0) } else { gy - 62.0 * u };
                // Nor may they lie on top of the player at the edge of a level.
                let y = if (self.view.screen(world.pl.p, 0.5).y - y).abs() < 62.0 { h * if touch { 0.36 } else { 0.2 } } else { y };
                ui.rect(mid - bw * 0.5, y - 8.0, bw, fs + 17.0, c(crate::style::PANEL, 0.86));
                ui.text(1, true, mid, y, fs, c(crate::style::GOLD, 1.0), s);
            }
        }
        let q = &world.term;
        if q.live && !self.panel && pl.alive && world.view[World::cell(q.at)] && !q.on && q.lock().is_some() {
            let at = self.view.screen(q.p, 1.7);
            let t = if q.shut > 0.0 { Txt::new().s("Shut for ").i(q.shut.ceil() as i64) } else if world.at_term() && !touch { Txt::new().s(if q.gate { "V: open the gate" } else { "V: hack" }) } else { Txt::new().s("Computer") };
            ui.text(1, true, at.x.round(), (at.y - 14.0).round(), 15.0, c(if q.shut > 0.0 { 0xff8a6a } else { 0x8dffb8 }, 1.0), t.str());
        }
        if q.on && !q.wires.done && !self.panel {
            // Six pins on a ring and the wires between them.
            let (m, r) = Self::board(w, h);
            ui.rect(m.x - r - 34.0, m.y - r - 26.0, 2.0 * r + 68.0, 2.0 * r + 92.0, c(0x04140c, 0.95));
            ui.rect(m.x - r - 34.0, m.y - r - 26.0, 2.0 * r + 68.0, 2.0, c(0x5dffa0, 0.9));
            for k in 0..wires::JOINS {
                let (a, b) = q.wires.wire(k);
                let (a, b) = (m + wires::place(a) * r, m + wires::place(b) * r);
                let col = c(if q.wires.crossed(k) { 0xff6a4a } else { 0x5dffa0 }, 1.0);
                let n = ((b - a).len() / 3.0).ceil() as i32;
                for i in 0..=n { let p = a.lerp(b, i as f32 / n as f32); ui.rect(p.x - 2.0, p.y - 2.0, 4.0, 4.0, col) }
            }
            for k in 0..wires::PINS {
                let p = m + wires::place(k) * r;
                let held = q.wires.held == Some(k as u8);
                let s = if held { 17.0 } else { 14.0 };
                ui.rect(p.x - s, p.y - s, s * 2.0, s * 2.0, c(if held { crate::style::GOLD } else { 0x9dffc8 }, 1.0));
                ui.rect(p.x - s + 2.0, p.y - s + 2.0, s * 2.0 - 4.0, s * 2.0 - 4.0, c(if held { 0x5a4a10 } else { 0x0d3322 }, 1.0));
                let t = Txt::new().i(k as i64 + 1);
                ui.text(1, true, p.x, p.y - 9.0, 16.0, INK, t.str());
            }
            ui.text(1, true, m.x, m.y + r + 20.0, 15.0, INK, "Untangle the wires");
            ui.text(1, false, m.x, m.y + r + 41.0, 13.0, c(0x9dffc8, 1.0), if touch { "Tap two pins to swap them" } else { "Swap two pins: 1 to 6, or click" });
        } else if q.on && !self.panel {
            // Three locks, the marker runs along the one being worked on.
            let bw = (w - 40.0).min(340.0);
            let rh = 34.0;
            let (bx, by) = (((w - bw) * 0.5).round(), if h < 480.0 { 52.0 } else { (h * 0.17).round() });
            ui.rect(bx - 12.0, by - 12.0, bw + 24.0, rh * 3.0 + 40.0, c(0x04140c, 0.93));
            ui.rect(bx - 12.0, by - 12.0, bw + 24.0, 2.0, c(0x5dffa0, 0.9));
            let now = q.lock();
            for (k, name) in (if q.gate { ["", "Steel gate", ""] } else { ["Cameras", "All doors", "Disc link"] }).iter().enumerate() {
                let y = by + k as f32 * rh;
                let (x, l) = (bx + 88.0, bw - 88.0);
                if q.gate && k != 1 { continue }
                let (did, mine) = (q.done(k), now == Some(k));
                ui.text(0, mine, bx, y + 5.0, 15.0, c(if did { 0x6fd8ff } else if mine { 0xffffff } else { 0x5a8a70 }, 1.0), name);
                ui.rect(x, y, l, 24.0, c(if did { 0x1f5a78 } else { 0x0d3322 }, 1.0));
                if did { ui.text(1, true, x + l * 0.5, y + 4.0, 14.0, c(0xbfeaff, 1.0), "Open") }
                if !mine { continue }
                let z = q.half();
                ui.rect(x + (q.zone - z) * l, y, 2.0 * z * l, 24.0, c(0x35d07a, 1.0));
                if q.since < 0.18 { ui.rect(x, y, l, 24.0, c(if q.good { 0xffffff } else { 0xff3b4a }, 0.6 * (1.0 - q.since / 0.18))) }
                ui.rect(x + q.x * l - 2.0, y - 3.0, 4.0, 30.0, c(0xffffff, 1.0));
                // How many presses are done.
                for i in 0..HITS { ui.rect(x + l - 9.0 - 9.0 * i as f32, y + 28.0, 6.0, 3.0, c(if i < q.hits { 0x5dffa0 } else { 0x2a5a42 }, 1.0)) }
            }
            let t = Txt::new().s(if touch { "Tap in the green. " } else { "V in the green. " }).s(["Three misses: alarm", "Two more misses: alarm", "One more miss: alarm"][q.miss.min(2) as usize]);
            ui.text(1, false, w * 0.5, by + rh * 3.0 + 5.0, 14.0, c(if q.miss > 1 { 0xff8a6a } else { 0x9dffc8 }, 1.0), t.str());
        }
        let covered = q.on && self.view.portrait();
        if covered {
            // The locks need the room.
        } else if world.filmed() && world.portal.live && !self.panel && pl.alive {
            // The cameras: the whole base from above, in the scanner's place.
            let (s, x, y) = scanner;
            let foot = (s * 0.2).round();
            let at = self.view.screen(pl.p, 0.5);
            let over = |q: V2, m: f32| q.x > x - m && q.y < y + s + foot + m;
            let k = if over(at, 60.0) || !touch && self.mouse_t < 2.0 && over(self.mouse, 10.0) { 0.4 } else { 1.0 };
            let c = |rgb: u32, a: f32| c(rgb, a * k);
            ui.rect(x - 7.0, y - 7.0, s + 14.0, s + foot + 12.0, c(0x2c3f4c, 0.96));
            ui.rect(x - 4.0, y - 4.0, s + 8.0, s + 8.0, c(0x04101a, 1.0));
            let rooms = &world.plan.rooms[..world.plan.n];
            let lo = rooms.iter().fold(v2(99.0, 99.0), |a, r| v2(a.x.min(r.x0 as f32), a.y.min(r.y0 as f32)));
            let hi = rooms.iter().fold(v2(-99.0, -99.0), |a, r| v2(a.x.max(r.x1 as f32), a.y.max(r.y1 as f32)));
            let z = s / ((hi.x - lo.x).max(hi.y - lo.y) + 1.0);
            let off = v2(x + (s - (hi.x - lo.x + 1.0) * z) * 0.5, y + (s - (hi.y - lo.y + 1.0) * z) * 0.5);
            let map = |p: V2| v2(off.x + (p.x - lo.x + 0.5) * z, off.y + (p.y - lo.y + 0.5) * z);
            for (i, r) in rooms.iter().enumerate() {
                let a = map(v2(r.x0 as f32 - 0.5, r.y0 as f32 - 0.5));
                ui.rect(a.x + 0.5, a.y + 0.5, (r.x1 - r.x0 + 1) as f32 * z, (r.y1 - r.y0 + 1) as f32 * z, c(if i == 1 { 0x5a4420 } else { 0x173a50 }, 1.0));
            }
            let dot = |ui: &mut Ui, p: V2, r: f32, col: u32| { let a = map(p); ui.rect(a.x - r, a.y - r, r * 2.0, r * 2.0, col) };
            dot(ui, q.p, 2.0, c(0x5dffa0, 1.0));
            // The rounds they walk, and the telephones.
            for b in &world.watch.beats[..world.watch.beat_n] { for k in 0..watch::STOPS { let (a, z) = (b[k], b[(k + 1) % watch::STOPS]); for i in 0..6 { dot(ui, a.lerp(z, i as f32 / 6.0), 0.5, c(0xff8a6a, 0.6)) } } }
            for f in world.watch.phones.iter().filter(|f| f.live) { dot(ui, f.p, 1.5, c(0xffd98a, 1.0)) }
            for e in world.en.iter().filter(|e| e.live && e.spawn <= 0.0) { dot(ui, e.p, if e.kind == TURRET { 1.5 } else { 2.3 }, c(if world.seeker.locks[..world.seeker.n].contains(&e.id) { 0xffe08a } else if e.foe { 0xff4a4a } else { 0x4fe0a0 }, 1.0)) }
            for m in world.mates.iter().filter(|m| m.live) { dot(ui, m.p, 2.0, c(0xc08aff, 1.0)) }
            if matches!(world.seeker.state, D_FLY | D_BACK) { dot(ui, world.seeker.p, 3.0, c(0xffffff, 1.0)) }
            if (self.t * 3.0).fract() < 0.75 { dot(ui, pl.p, 3.0, c(crate::style::ACCENT, 1.0)) }
            // A line that runs down the picture.
            ui.rect(x, y + (self.t * 0.35).fract() * (s - 2.0), s, 2.0, c(0x9fd8ff, 0.16));
            let size = (foot * 0.55).round();
            let t = Txt::new().s("Cameras ").i(q.cams.ceil() as i64);
            ui.text(1, true, x + s * 0.5, (y + s + 3.0 + (foot - size * 1.25) * 0.5).round(), size, c(if q.cams < 10.0 { 0xff8a6a } else { 0x9fd8ff }, 1.0), t.str());
        } else if world.scan && world.portal.live && !self.panel && pl.alive {
            // The motion scanner: a hand-held box with its own green screen. Up
            // is up on the level, the player is in the middle, and the fan
            // points where they look.
            let (s, x, y) = scanner;
            let foot = (s * 0.2).round();
            // Whatever matters behind it shines through.
            let at = self.view.screen(pl.p, 0.5);
            let over = |q: V2, m: f32| q.x > x - m && q.y < y + s + foot + m;
            let k = if over(at, 60.0) || !touch && self.mouse_t < 2.0 && over(self.mouse, 10.0) { 0.4 } else { 1.0 };
            let c = |rgb: u32, a: f32| c(rgb, a * k);
            ui.rect(x - 7.0, y - 7.0, s + 14.0, s + foot + 12.0, c(0x4a4f45, 0.96));
            ui.rect(x - 5.0, y - 5.0, s + 10.0, s + foot + 8.0, c(0x22261f, 1.0));
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] { ui.rect(x - 6.0 + a * (s + 9.0), y - 6.0 + b * (s + foot + 7.0), 3.0, 3.0, c(0x9aa08c, 1.0)) }
            ui.rect(x, y, s, s, c(0x03170f, 0.97));
            let (cx, cy, r) = (x + s * 0.5, y + s * 0.5, s * 0.47);
            let face = self.view.flat(pl.face.norm());
            let lit = |d: V2| d.norm().dot(face) > 0.5;
            for (m, n) in [(1.0f32, 60), (0.75, 46), (0.5, 32), (0.25, 16)] {
                for i in 0..n {
                    let d = from_angle(i as f32 / n as f32 * 6.28319);
                    let on = lit(d);
                    let q = if on { 1.5 } else { 1.0 };
                    ui.rect(cx + d.x * r * m - q * 0.5, cy + d.y * r * m - q * 0.5, q, q, c(if on { 0x6fe6a4 } else { 0x2a8a5c }, if on { 0.9 } else { 0.5 }));
                }
            }
            for a in [-1.0472f32, 1.0472] { for i in 2..20 { let d = face.rot(a) * (r * i as f32 / 20.0); ui.rect(cx + d.x - 0.5, cy + d.y - 0.5, 1.0, 1.0, c(0x6fe6a4, 0.7)) } }
            // A wave runs out from the middle through the fan.
            let g = (self.t * 0.9).fract();
            for i in 0..17 { let d = face.rot((i as f32 / 16.0 - 0.5) * 2.0944) * (r * g); ui.rect(cx + d.x - 1.5, cy + d.y - 1.5, 3.0, 3.0, c(0xb6ffd6, 0.9 * (1.0 - g * 0.8))) }
            let mut near = 99.0f32;
            for b in world.blips.iter().filter(|b| b.1 > 0.02) {
                let d = self.view.flat(b.0 - pl.p);
                near = near.min(d.len());
                let p = d.clamp_len(SCAN_RANGE) * (r / SCAN_RANGE);
                let a = b.1 * if lit(d) { 1.0 } else { 0.6 };
                for (m, l) in [(0.085, 0.14), (0.058, 0.32), (0.032, 0.95)] {
                    // Rounded: a wide bar over a tall one.
                    let q = s * m;
                    let col = c(if m < 0.04 { 0xf2fff8 } else { 0x7dffb8 }, l * a);
                    ui.rect(cx + p.x - q, cy + p.y - q * 0.6, q * 2.0, q * 1.2, col);
                    ui.rect(cx + p.x - q * 0.6, cy + p.y - q, q * 1.2, q * 2.0, col);
                }
            }
            ui.rect(cx - 2.0, cy - 2.0, 4.0, 4.0, c(crate::style::ACCENT, 1.0));
            let t = if near < 90.0 { Txt::new().s(if near < 9.5 { "0" } else { "" }).i(near.round() as i64).s(" m") } else { Txt::new().s("-- m") };
            ui.rect(x, y + s + 3.0, s, foot - 3.0, c(0x0a0d08, 1.0));
            let size = (foot * 0.62).round();
            ui.text(1, true, cx, (y + s + 1.0 + (foot - size * 1.25) * 0.5).round(), size, c(if near < 5.0 { 0xff6a4a } else if near < 90.0 { 0x9dffc8 } else { 0x4f8a6a }, 1.0), t.str());
        }
        // What was just picked up.
        if self.note.0 < 2.2 && !self.panel && !world.term.on && self.place.is_none() {
            let t = match self.note.1 {
                PK_AMMO => "Ammunition and a grenade", PK_PARTS => if world.stand.on { "Parts: build something with them" } else { "Parts: 4 more for the workshop at home" }, PK_SHIELD => "Energy shield: stops one hit, then charges again", PK_KIT => "Patched up", PK_VEST => "Body armor", PK_HEART => "Patched up", PK_TURNER => "Persuader: turns one more enemy", PK_CARD => "Key card: the portal hall is open to you", 255 => "They are with you now",
                221 => "No workbench here, and only an engineer does without, in a quiet moment",
                200 => "Alarm! Everybody heard that", 201 => "The cameras are off again", 217 => "Intruder alert! The whole base knows", 218 => "They have given up the search", 219 => "Line cut: nobody calls from here", 220 => "A tripwire needs a wall on both sides", 202 => "Your scout found a way: follow the arrows", 203 => "The drone found a way: follow the arrows", 204 => "Not found yet: send somebody further", 205 => "Mine cleared: one more grenade", 206 => "They shot the drone down", 207 => "Cameras: you see everybody", 208 => "All doors are open", 209 => if touch { "Disc linked: hold Disc for everybody in the base" } else { "Disc linked: hold Q for everybody in the base" },
                k if k == PK_ARM + LAUNCHER as u8 => "Grenade launcher: pick it again for other shells",
                k => ARMS[(k.wrapping_sub(PK_ARM)) as usize % ARMS.len()].name,
            };
            ui.text(1, true, w * 0.5, h * 0.41, 22.0 * u, c(crate::style::GOLD, 1.0), t);
        }
        if !touch && !self.panel && world.pl.alive {
            // Close enough and unseen: say what the knife can do.
            let turn = world.turnable() != usize::MAX;
            let g = world.giver();
            if g != usize::MAX {
                let at = self.view.screen(world.en[g].p, 1.9);
                let room = world.mates[..MAX_MATES].iter().any(|m| !m.live);
                ui.text(1, true, at.x.round(), (at.y - 22.0).round(), 15.0, INK, if room { "V: take them along" } else { "V: ask the way, let them go" });
            } else if world.stabbable() || turn {
                let at = self.view.screen(pl.p, 1.9);
                let t = match (world.stabbable(), turn) { (true, true) => "V: knife, hold V: turn", (false, _) => "Hold V: turn them", _ => "V: knife" };
                let t = Txt::new().s(t);
                let odds = if turn { world.odds(&world.en[world.turnable()]) } else { 1.0 };
                let t = if odds < 1.0 { t.s(" (").i((odds * 100.0).round() as i64).s("%)") } else { t };
                ui.text(1, true, at.x.round(), (at.y - 22.0).round(), 15.0, c(if turn { 0xe0b0ff } else { crate::style::GOLD }, 1.0), t.str());
            } else if let Some(k) = world.at_phone() {
                let at = self.view.screen(world.watch.phones[k].p, 1.6);
                ui.text(1, true, at.x.round(), (at.y - 14.0).round(), 15.0, c(crate::style::GOLD, 1.0), "V: cut the line");
            } else if let Some(k) = world.own_gun().filter(|_| !world.site.on) {
                let at = self.view.screen(world.mates[k].p, 1.6);
                ui.text(1, true, at.x.round(), (at.y - 14.0).round(), 15.0, c(0x8dffd0, 1.0), "V: turn it to where you look");
            }
            // Holding a soldier: what the left button does.
            if let Some(h) = self.hold.filter(|h| h.on.is_some() && h.drag) {
                let s = if h.edge.is_some() { "Left click: the other edge" } else if h.given { "Sector set. Let go" } else { "Let go: go there. Left click: first edge of a sector of fire" };
                ui.text(1, true, self.mouse.x, self.mouse.y + 30.0, 13.5, c(0x8dffd0, 0.9), s);
            }
            // The crosshair: four marks that close as the aim settles.
            if !self.pad && self.menu.is_none() {
            // On a menu they snap to the lit row. The dot in the middle stays where
            // the gun points.
            let (dot, (at, gap)) = (self.mouse, marks);
            let on = pl.mark != 0;
            let col = c(if on && pl.focus >= 0.95 { 0xff3b4a } else if on { 0xffe08a } else { 0xffffff }, 0.95);
            let shade = c(0x05080d, 0.6);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let (lx, ly) = if dx != 0.0 { (9.0, 2.0) } else { (2.0, 9.0) };
                let (x, y) = (at.x + dx * (gap.x + 4.5) - lx * 0.5, at.y + dy * (gap.y + 4.5) - ly * 0.5);
                ui.rect(x - 1.0, y - 1.0, lx + 2.0, ly + 2.0, shade);
                ui.rect(x, y, lx, ly, col);
            }
            if at != dot { ui.rect(dot.x - 3.0, dot.y - 3.0, 6.0, 6.0, shade); ui.rect(dot.x - 2.0, dot.y - 2.0, 4.0, 4.0, col) } else { ui.rect(dot.x - 1.0, dot.y - 1.0, 2.0, 2.0, col) }
            }
        }
        if world.pl.stance != 0 && world.pl.alive {
            let at = self.view.screen(world.pl.p, 0.0);
            ui.text(1, true, at.x.round(), (at.y + 26.0 * u).round(), 13.0, c(0x9fd8c4, 0.9), if world.pl.stance == body::CROUCH { "Crouched" } else { "Lying flat" });
        }
        if let Some(j) = self.place.filter(|&j| !gate_ui::own(j)) {
            let t = match (j, touch) { (J_GUN, false) => "Click where the sentry gun should stand. R turns it", (J_WALL, false) => "Click where the barricade should stand. R turns it", (J_DRONE, false) => "Click where the drone should look", (J_DRONE, _) => "Tap where the drone should look", (_, false) => "Click where to go", (J_GUN | J_WALL, _) => "Drag it into place, then Here", _ => "Tap where to go" };
            ui.text(1, true, w * 0.5, h * 0.24, 20.0 * u, c(0xffc14d, 1.0), t);
        }
        if let Some((at, o)) = orders {
            // Beside whoever it is about, and always on the screen.
            let (rw, rh) = (176.0, if touch { 44f32.min(((h - 94.0) / o.n as f32 - 2.0).floor()) } else { 32.0 });
            let th = o.n as f32 * (rh + 2.0) + 26.0;
            let (x, y) = (at.x.min(w - rw - 12.0).max(12.0).round(), at.y.min(h - th - 12.0).max(56.0).round());
            ui.rect(x - 5.0, y - 5.0, rw + 10.0, th + 8.0, c(crate::style::PANEL, 0.94));
            let k = self.who.trailing_zeros() as usize;
            let site = world.site.on;
            let who = if self.who.count_ones() == 1 && k < MAX_MATES { Txt::new().i(if site { world.mates[k].f as i64 } else { k as i64 } + 1).s(if site { "" } else { match world.mates[k].kind { ENGINEER => ": engineer", MEDIC => ": medic", _ => ": soldier" } }).s(if site { " " } else { "" }).s(if site { team::CALLED[world.mates[k].f as usize] } else { "" }) } else { Txt::new().s("Everybody") };
            ui.text(0, true, x + 4.0, y + 1.0, 14.0, c(0x8dffd0, 1.0), who.str());
            for (i, (_, t)) in o.rows[..o.n].iter().enumerate() {
                let y = y + 22.0 + i as f32 * (rh + 2.0);
                let id = B_ORDER + i as u16;
                ui.rect(x, y, rw, rh, c(if ui.lit(id) { crate::style::CONTROL_LIT } else { crate::style::CONTROL }, 1.0));
                let l = if touch { Txt::new() } else { Txt::new().i(i as i64 + 1).s("  ") };
                ui.text(0, true, x + 10.0, y + rh * 0.5 - 9.0, 15.0, INK, l.s(t.str()).str());
                ui.hit(id, x, y, rw, rh + 2.0, false);
            }
        }
        // The guest has no buttons of the host's: its own are drawn by `coop_hud`.
        if touch && !self.panel && !self.map && self.world.stand.talk == 0 && self.world.pl.alive && self.co.role != 2 { self.touch_ui(u) }
        if self.world.site.on && !self.world.term.on { self.mission_hud(w, h, u, touch) }
        if self.stats { self.stats_ui(w, h) }
    }

    fn stats_ui(&mut self, _w: f32, h: f32) {
        let ms = self.ms[0].max(0.1);
        let t = Txt::new().f((1000.0 / ms / 5.0).round() * 5.0, 0).s(" fps   ").i(self.gfx.d as i64 / 5 * 5).s(" draws   ").i(self.gfx.q as i64 / 50 * 50).s(" quads");
        self.ui.text(0, false, 14.0, h - 22.0, 12.0, c(crate::style::SOFT, 1.0), t.str());
    }

    fn perk_ui(&mut self, w: f32, h: f32, u: f32) {
        let ui = &mut self.ui;
        ui.rect(0.0, 0.0, w, h, c(crate::style::SCRIM, 0.7));
        let row = w > 620.0 && w > h * 0.95;
        let pad = 12.0;
        let (cw, ch) = if row { (((w - 40.0 - pad * 2.0) / 3.0).min(270.0 * u), (h * 0.62).min(190.0 * u)) } else { ((w - 32.0).min(460.0), ((h - 190.0) / 3.0 - pad).min(150.0 * u)) };
        let n = self.offer.iter().filter(|&&k| k != 255).count() as f32;
        let tw = if row { n * cw + (n - 1.0) * pad } else { cw };
        let th = if row { ch } else { n * ch + (n - 1.0) * pad };
        let top = ((h - th) * 0.5 + 18.0 * u).max(82.0);
        ui.text(1, true, w * 0.5, top - 58.0 * u, 27.0 * u, INK, "Choose an upgrade");
        let load = self.world.load;
        for (i, &k) in self.offer.iter().enumerate() {
            if k == 255 { continue }
            let p = &PERKS[k as usize];
            let id = B_CARD + i as u16;
            let (x, y) = if row { ((w - tw) * 0.5 + i as f32 * (cw + pad), top) } else { ((w - cw) * 0.5, top + i as f32 * (ch + pad)) };
            let col = [0xffb03a, 0xff7a35, 0x7fdcff, 0xc9b8ff, crate::style::ACCENT, 0xffe9b0][p.tag as usize];
            let lit = ui.lit(id);
            ui.rect(x, y, cw, ch, c(if lit { 0x2f4364 } else { 0x182338 }, 0.98));
            ui.rect(x, y, cw, 30.0 * u, c(col, if lit { 1.0 } else { 0.86 }));
            ui.text(0, true, x + 14.0, y + 7.0 * u, 14.0 * u, c(crate::style::PANEL, 1.0), TAG_NAMES[p.tag as usize]);
            let k0 = ui.n - 7;
            ui.ops[k0] &= !(2 << 24);
            if p.max > 1 {
                let t = Txt::new().s("Level ").i(load.n[k as usize] as i64 + 1).s(" of ").i(p.max as i64);
                ui.text(2, true, x + cw - 14.0, y + 7.0 * u, 14.0 * u, c(crate::style::PANEL, 1.0), t.str());
                let k0 = ui.n - 7;
                ui.ops[k0] &= !(2 << 24);
            }
            ui.text(0, true, x + 14.0, y + 41.0 * u, 21.0 * u, INK, p.name);
            let used = ui.wrap(0, x + 14.0, y + 70.0 * u, cw - 26.0, 15.0 * u, c(0xc4d2de, 1.0), p.desc);
            if let Some(q) = load.completes(k as usize) {
                let q = &CONFLUENCES[q];
                let y = if row { y + 82.0 * u + used } else { y + ch - 24.0 * u };
                let t = Txt::new().s("Confluence: ").s(q.name);
                ui.text(0, true, x + 14.0, y, 14.5 * u, c(crate::style::GOLD, 1.0), t.str());
                if row { ui.wrap(0, x + 14.0, y + 20.0 * u, cw - 26.0, 13.5 * u, c(crate::style::GOLD, 0.9), q.desc); }
            }
            ui.hit(id, x, y, cw, ch, true);
        }
        // What the build already holds.
        let mut t = Txt::new();
        let mut first = true;
        for (i, q) in CONFLUENCES.iter().enumerate() { if load.con(i) { t = t.s(if first { "Active: " } else { ", " }).s(q.name); first = false } }
        if !first && top + th + 34.0 < h { ui.text(1, false, w * 0.5, top + th + 14.0, 14.0 * u, c(crate::style::GOLD, 1.0), t.str()) }
    }

    fn pause_ui(&mut self, w: f32, h: f32, u: f32) {
        let swap = self.gest.swap;
        let shoot = Txt::new().s("Shoot: ").s(self.shoot_names());
        let ui = &mut self.ui;
        ui.rect(0.0, 0.0, w, h, c(crate::style::SCRIM, 0.74));
        if self.panel { return }
        let bw = (270.0 * u).min(w - 40.0);
        let bh = (46.0 * u).max(40.0).min((h - 62.0) / if w > h * 1.2 && h < 560.0 { 7.0 } else { 14.0 } - 6.0);
        let sight = match (self.view.corner, self.view.deep) { (false, false) => "View: straight", (true, false) => "View: from a corner", (true, true) => "View: corner, close camera", _ => "View: straight, close camera" };
        let rows: [(u16, &str); 14] = [
            (B_RESUME, "Resume"),
            (B_TUNE, "Controls and feel"),
            (B_SWAP, if swap { "Move: right hand" } else { "Move: left hand" }),
            (B_KEYS, shoot.str()),
            (B_GUARD, if self.manual { "Defend yourself: off" } else { "Defend yourself: on" }),
            (B_CORNER, sight),
            (B_HITS, if self.easy { "Hits: forgiving, six" } else { "Hits: deadly, armor saves one" }),
            (B_FF, if self.world.ff { "Friendly fire: on" } else { "Friendly fire: off" }),
            (B_SLOW, if self.slow { "Placing soldiers: slows time" } else { "Placing soldiers: time runs" }),
            (B_FEEL, hover::FEEL_NAMES[self.feel as usize % 3]),
            (B_STILL, if self.still { "Movement on screen: less" } else { "Movement on screen: full" }),
            (B_ARMS, if self.all { "Weapons: all, for testing" } else { "Weapons: find them" }),
            (B_STATS, if self.stats { "Performance: shown" } else { "Performance: hidden" }),
            (B_QUIT, if self.world.lab { "Leave lab" } else if self.world.site.on { "Leave the mission" } else if self.world.range.on { "Leave test ground" } else { "Save and quit" }),
        ];
        let gap = 6.0;
        // On a low screen the rows go in two columns.
        let two = w > h * 1.2 && h < 560.0;
        let th = if two { 7.0 } else { rows.len() as f32 } * (bh + gap);
        let split = !two && w > h * 1.2 && self.world.load.total() > 0;
        let x = if two { w * 0.5 - bw - 5.0 } else if split { w * 0.5 - bw - 16.0 } else { (w - bw) * 0.5 };
        let mut y = ((h - th) * 0.5 + 14.0).max(58.0).min((h - th - 4.0).max(50.0));
        ui.text(1, true, w * 0.5, (y - 48.0 * u).max(8.0), 28.0 * u, INK, "Paused");
        let y0 = y;
        for (i, (id, s)) in rows.iter().enumerate() {
            let x = if two && i >= 7 { x + bw + 10.0 } else { x };
            if two && i == 7 { y = y0 }
            ui.button(*id, x, y, bw, bh, s, 17.0 * u, i == 0);
            y += bh + gap;
        }
        if split {
            let x = w * 0.5 + 16.0;
            ui.text(0, true, x, y0 + 4.0, 16.0 * u, INK, "Your build");
            let mut y = y0 + 30.0 * u;
            for (i, p) in PERKS.iter().enumerate() {
                let n = self.world.load.n[i];
                if n == 0 || y > h - 20.0 { continue }
                let t = if n > 1 { Txt::new().s(p.name).s(" ").i(n as i64) } else { Txt::new().s(p.name) };
                ui.text(0, false, x, y, 14.0 * u, c(0xc4d2de, 1.0), t.str());
                y += 19.0 * u;
            }
            for (i, q) in CONFLUENCES.iter().enumerate() {
                if self.world.load.con(i) && y < h - 20.0 { ui.text(0, true, x, y, 14.0 * u, c(crate::style::GOLD, 1.0), q.name); y += 19.0 * u }
            }
        }
    }

    fn over_ui(&mut self, w: f32, h: f32, u: f32) {
        let k = smooth(self.screen_t * 1.6);
        let won = self.screen == Screen::Win;
        let ui = &mut self.ui;
        ui.rect(0.0, 0.0, w, h, c(crate::style::SCRIM, 0.72 * (k * 10.0).round() / 10.0));
        if self.screen_t < 0.5 { return }
        if self.world.site.on { return self.mission_over(w, h, u) }
        let bw = (250.0 * u).min(w - 48.0);
        let bh = (48.0 * u).max(44.0);
        let mut y = (h * 0.5 - 150.0 * u).max(20.0);
        ui.text(1, true, w * 0.5, y, 42.0 * u, c(if won { crate::style::ACCENT } else { crate::style::ALARM }, 1.0), if won { "You made it through" } else if self.snap.live { "You were hit" } else { "Run over" });
        y += 58.0 * u;
        let t = Txt::new().i(self.world.score as i64).s(" points");
        ui.text(1, true, w * 0.5, y, 26.0 * u, INK, t.str());
        y += 34.0 * u;
        if !won {
            let t = self.world.lesson();
            ui.text(1, true, w * 0.5, y, (17.0 * u).min((w - 30.0) / (t.len() as f32 * 0.52)), c(crate::style::GOLD, 1.0), t);
            y += 28.0 * u;
        }
        let t = Txt::new().s("Base ").i(self.world.wave as i64).s("   ").i(self.world.kills as i64).s(" kills   Longest bank ").i(self.world.best_bank as i64);
        ui.text(1, false, w * 0.5, y, 15.0 * u, c(0xc4d2de, 1.0), t.str());
        y += 25.0 * u;
        let s = if self.marked { "Lab physics: this run sets no record" } else if self.new_best { "New best score" } else { "" };
        ui.text(1, true, w * 0.5, y, 15.0 * u, c(crate::style::GOLD, 1.0), s);
        y += 32.0 * u;
        let x = (w - bw) * 0.5;
        if won { ui.button(B_ENDLESS, x, y, bw, bh, "Keep going", 18.0 * u, true); y += bh + 9.0 }
        if self.snap.live {
            let t = Txt::new().s("Try this base again (").i(self.tries as i64).s(" left)");
            ui.button(B_AGAIN, x, y, bw, bh, t.str(), 18.0 * u, true);
            y += bh + 9.0;
        }
        ui.button(B_PLAY, x, y, bw, bh, "New run", 18.0 * u, !won && !self.snap.live);
        y += bh + 9.0;
        ui.button(B_QUIT, x, y, bw, bh, "Title", 18.0 * u, false);
    }

    /// The lab panel: a side sheet in landscape, a bottom sheet in portrait.
    fn panel_ui(&mut self, w: f32, h: f32, touch: bool) {
        const TABS: [(&str, &[usize]); 3] = [
            ("Physics", &[DISC_SPEED, DISC_DRAG, RESTITUTION, BANK_HEAT, GRAVITY, LOB_TIME, BLAST_RADIUS, KNOCKBACK, SLAM, RECOIL, GUN_RATE, JUMP]),
            ("Feel", &[FLICK_SPEED, FLICK_TRAVEL, HOLD_MS, STICK_RADIUS, AIM_ASSIST, SHAKE, HITSTOP, SFX, MUSIC]),
            ("World", &[MOVE_SPEED, MOVE_ACCEL, DASH_SPEED, ENEMY_SPEED, TIME_SCALE, CAM_TILT, CAM_ZOOM, PARTICLES, FLOOR_LIGHT]),
        ];
        let (side, pw, ph) = panel_size(w, h);
        let (x, y) = if side { (if touch { 0.0 } else { w - pw }, 0.0) } else { (0.0, h - ph) };
        let tune = self.world.tune;
        let ui = &mut self.ui;
        ui.rect(x, y, pw, ph, c(0x0f1828, 0.95));
        ui.hit(B_PANEL, x, y, pw, ph, false);
        let m = 10.0;
        let tw = (pw - m * 2.0 - 50.0 - 12.0) / 3.0;
        for i in 0..3 {
            let on = self.tab == i;
            let bx = x + m + i as f32 * (tw + 4.0);
            let id = B_TAB + i as u16;
            ui.rect(bx, y + 8.0, tw, 38.0, c(if on { crate::style::ACCENT } else if ui.lit(id) { crate::style::CONTROL_LIT } else { crate::style::CONTROL }, 1.0));
            ui.text(1, true, bx + tw * 0.5, y + 18.0, 15.0, c(if on { crate::style::ON_ACCENT } else { crate::style::TEXT }, 1.0), TABS[i].0);
            if on { let k = ui.n - 7; ui.ops[k] &= !(2 << 24) }
            ui.hit(id, bx, y + 8.0, tw, 38.0, true);
        }
        ui.button(B_CLOSE, x + pw - m - 48.0, y + 8.0, 48.0, 38.0, "Hide", 14.0, false);
        let foot = 48.0;
        let list = TABS[self.tab].1;
        let rh = ((ph - 54.0 - foot) / list.len() as f32).min(46.0);
        let fs = (rh * 0.38).clamp(11.0, 15.0);
        for (k, &i) in list.iter().enumerate() {
            let d = &DEFS[i];
            let ry = y + 52.0 + k as f32 * rh;
            let id = B_SLIDER + i as u16;
            if ui.lit(id) { ui.rect(x + 4.0, ry, pw - 8.0, rh - 1.0, c(crate::style::CONTROL, 1.0)) }
            let edited = (tune[i] - d.def).abs() > d.step * 0.25;
            ui.text(0, false, x + m, ry + rh * 0.08, fs, c(0xd6e1ea, 1.0), d.name);
            let dec = if d.step >= 1.0 { 0 } else if d.step >= 0.1 { 1 } else { 2 };
            let t = Txt::new().f(tune[i], dec);
            ui.text(2, true, x + pw - m, ry + rh * 0.08, fs, c(if edited { crate::style::GOLD } else { 0xffffff }, 1.0), t.str());
            let hit = Hit { id, x, y: ry, w: pw, h: rh, nav: true };
            let (tx, tw) = track(&hit);
            let ty = ry + rh * 0.68;
            let at = (tune[i] - d.min) / (d.max - d.min);
            ui.rect(tx, ty, tw, 5.0, c(0x33445f, 1.0));
            ui.rect(tx, ty, tw * at, 5.0, c(crate::style::ACCENT, 1.0));
            // A tick shows where the shipped value sits.
            ui.rect(tx + tw * (d.def - d.min) / (d.max - d.min) - 1.0, ty - 3.0, 2.0, 11.0, c(crate::style::FAINT, 1.0));
            ui.rect(tx + tw * at - 6.0, ty - 5.0, 12.0, 15.0, c(0xf4fbf8, 1.0));
            ui.hit(id, x, ry, pw, rh, true);
        }
        let by = y + ph - foot + 4.0;
        if self.tab == 0 && self.world.lab {
            let bw = (pw - m * 2.0 - 12.0) / 4.0;
            for (i, p) in PRESETS.iter().enumerate() { ui.button(B_PRESET + i as u16, x + m + i as f32 * (bw + 4.0), by, bw, 38.0, p.name, 12.5, false) }
        } else {
            ui.button(B_RESET, x + m, by, pw - m * 2.0, 38.0, "Restore shipped values", 14.0, false);
        }
    }
}

/// Slider track inside a panel row, as (left, width).
fn panel_size(w: f32, h: f32) -> (bool, f32, f32) {
    if w > h * 1.05 { (true, (w * 0.42).clamp(270.0, 360.0), h) } else { (false, w, (h * 0.52).min(430.0)) }
}
fn track(h: &Hit) -> (f32, f32) { (h.x + 16.0, h.w - 32.0) }
