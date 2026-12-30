// The workshop: what weapons are built of. Every kind of weapon has four parts
// that can be made better and one core that gives it something of its own. The
// robot dog is built here too. All of it is paid with parts.
use crate::math::*;
use crate::side::*;
use crate::sim::*;

pub const TRACKS: usize = 4;
pub const BARREL: usize = 0;
pub const MAGAZINE: usize = 1;
pub const ACTION: usize = 2;
pub const GRIP: usize = 3;
pub const MOST: u8 = 3;
/// Cores.
pub const PLAIN: u8 = 0;
pub const EMBER: u8 = 1;
pub const STORM: u8 = 2;
pub const HYDRA: u8 = 3;
pub const NEEDLE: u8 = 4;
pub const HUSH: u8 = 5;
pub const HUNTER: u8 = 6;
pub const CORES: usize = 7;
pub const CORE_COST: i32 = 12;
pub const DOG_COST: [i32; 3] = [20, 25, 35];

pub struct Part { pub name: &'static str, pub text: &'static str, pub word: &'static str }
const fn part(name: &'static str, text: &'static str, word: &'static str) -> Part { Part { name, text, word } }
pub const TRACK: [Part; TRACKS] = [
    part("Barrel", "hits harder", "Heavy"), part("Magazine", "holds more", "Deep"), part("Action", "fires faster", "Quick"), part("Grip", "kicks less, shoots straighter", "Steady"),
];
pub const CORE: [Part; CORES] = [
    part("No core", "Nothing special", ""),
    part("Ember", "Sets fire to whatever it hits", "Ember"),
    part("Storm", "Jumps on to others close by and stuns them", "Storm"),
    part("Hydra", "Three rounds for one, each weaker", "Hydra"),
    part("Needle", "Goes through bodies", "Needle"),
    part("Hush", "Hardly a sound, and deadly to the unaware", "Hush"),
    part("Hunter", "A strange mind: hold to mark up to four, then it takes them all", "Hunter"),
];
/// The colour of what each core does.
pub const CORE_COL: [u32; CORES] = [0xffe08a, 0xff6a1e, 0x6fc8ff, 0x9dff5a, 0xd49aff, 0x7f8a9a, 0xff4a6a];
pub const DOG: [&str; 4] = ["Build a robot dog", "Better teeth", "Armor and a shock bite", "As good as it gets"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mod { pub lv: [u8; TRACKS], pub core: u8 }
pub const MOD0: Mod = Mod { lv: [0; TRACKS], core: PLAIN };
impl Mod {
    pub fn dmg(&self) -> f32 { (1.0 + 0.2 * self.lv[BARREL] as f32) * if self.core == HYDRA { 0.55 } else { 1.0 } }
    pub fn mag(&self) -> f32 { 1.0 + 0.3 * self.lv[MAGAZINE] as f32 }
    pub fn gap(&self) -> f32 { 1.0 - 0.12 * self.lv[ACTION] as f32 }
    pub fn grip(&self) -> f32 { 1.0 - 0.22 * self.lv[GRIP] as f32 }
    pub fn loud(&self) -> f32 { if self.core == HUSH { 0.3 } else { 1.0 } }
    pub fn plain(&self) -> bool { *self == MOD0 }
    /// Which weapon was fired and how it is built, in one number for the events
    /// that make light and sound: the kind, a tenth for the core, a hundredth
    /// for each step of the barrel.
    pub fn voice(&self, arm: usize) -> f32 { arm as f32 + (self.core as f32 + 0.05) * 0.1 + self.lv[BARREL] as f32 * 0.01 }
    /// The core and the barrel out of such a number.
    pub fn heard(a: f32) -> (u8, u8) { let n = (a.fract() * 100.0) as u32; ((n / 10) as u8, (n % 10) as u8) }
    /// Eleven bits for the record.
    pub fn word(&self) -> u32 { self.lv.iter().enumerate().fold((self.core as u32) << 8, |a, (k, &l)| a | (l as u32) << (k * 2)) }
    pub fn read(w: u32) -> Mod { let core = (w >> 8 & 7) as u8; Mod { lv: [0, 1, 2, 3].map(|k| (w >> (k * 2) & 3) as u8), core: if core < CORES as u8 { core } else { PLAIN } } }
    /// What such a weapon is called: its best part, its core, its kind.
    pub fn name(&self, arm: usize) -> [&'static str; 3] {
        let best = (0..TRACKS).max_by_key(|&k| (self.lv[k], TRACKS - k)).unwrap_or(0);
        [if self.lv[best] > 0 { TRACK[best].word } else { "" }, CORE[self.core as usize].word, ARMS[arm].name]
    }
}
pub fn part_cost(level: u8) -> i32 { 3 + 3 * level as i32 }
/// What makes no sense on some weapons.
pub fn fits(arm: usize, track: usize) -> bool { match arm { SWORD => matches!(track, BARREL | ACTION), BAZOOKA | LAUNCHER => track != BARREL, _ => true } }
pub fn core_fits(arm: usize, core: u8) -> bool { match arm { SWORD => core <= STORM, _ if core == HUNTER => arm == LASER_GUN, BAZOOKA | LAUNCHER => core == PLAIN || core == HUSH, LASER_GUN => core != NEEDLE && core != HYDRA, SHOTGUN => core != HYDRA, _ => true } }

impl World {
    pub fn fit(&self) -> &Mod { &self.mods[self.pl.weapon] }
    /// A round of a weapon with a core has struck the one at `j`, or a small
    /// creature at `p`.
    pub fn core_hit(&mut self, core: u8, p: V2, j: Option<usize>, dmg: f32) {
        match core {
            EMBER => {
                self.ignite(p, 2.2);
                if self.swarm.n > 0 { self.bug_blast(p, 0.2, 0.9, 6.0) }
            }
            STORM => {
                let mut n = 0;
                for i in 0..MAX_ENEMIES {
                    let e = self.en[i];
                    if Some(i) == j || !e.live || !e.foe || e.spawn > 0.0 || e.kind == BOSS || (e.p - p).len() > 3.2 || n >= 2 || !self.los(p, e.p, CHEST, 0.0) { continue }
                    n += 1;
                    self.emit(EV_LASER, p, 0.9, e.p, 1.0, 0.0);
                    self.en[i].stun = self.en[i].stun.max(0.35);
                    self.hurt(i, dmg * 0.4, S_ORB, (e.p - p).norm(), 0);
                }
                if let Some(i) = j { self.en[i].stun = self.en[i].stun.max(0.25) }
                if self.swarm.n > 0 { for _ in 0..3 { let Some(k) = self.nearest_bug(p, 2.6, None) else { break }; let q = self.swarm.bugs[k].p; self.emit(EV_LASER, p, 0.5, q, 1.0, 0.0); self.squash(k, 9.0, (q - p).norm()) } }
            }
            _ => {}
        }
    }

    // ---- the dog -----------------------------------------------------------

    pub fn send_dog(&mut self) {
        self.dog = 0;
        if self.dog_lv == 0 { return }
        let p = self.open_near(self.pl.p + v2(0.8, 0.8));
        if !self.spawn(HOUND, false, Some(p)) { return }
        self.dog = self.next_id.wrapping_sub(1);
        let Some(i) = self.by_id(self.dog) else { return };
        // In a run it is one beside one: it can take less there.
        let hp = [0.0, 90.0, 130.0, 230.0][self.dog_lv.min(3) as usize] * if self.site.on { 1.0 } else { 0.55 };
        self.join(i, TEAM_SIDE);
        let e = &mut self.en[i];
        (e.spawn, e.hp, e.max_hp, e.mass) = (0.0, hp, hp, 2.0);
    }
    /// It runs with whoever plays, and at whatever comes near them. Unseen it
    /// stays unseen: as long as nobody has noticed the team it keeps to heel.
    pub fn think_dog(&mut self, i: usize, dt: f32) -> V2 {
        let e = self.en[i];
        let me = self.pl.p;
        let heel = me + self.pl.face.perp() * 1.1 - self.pl.face * 0.6;
        self.en[i].bite = (e.bite - dt).max(0.0);
        let hush = !self.en.iter().any(|o| o.live && o.foe && o.info < crate::hunt::FIGHT);
        let mut prey = None;
        if !hush || e.hp < e.max_hp { if let Some(j) = (0..MAX_ENEMIES).filter(|&j| { let o = &self.en[j]; o.live && o.foe && o.spawn <= 0.0 && o.state != T_GIVE && o.kind != TURRET && (o.p - me).len() < 11.0 && self.los(e.p, o.p, CHEST, 0.0) }).min_by(|&a, &b| (self.en[a].p - e.p).len2().total_cmp(&(self.en[b].p - e.p).len2())) { prey = Some((self.en[j].p, self.en[j].r, j)) } }
        let bug = if self.swarm.n > 0 { self.nearest_bug(e.p, 7.0, None).filter(|&k| (self.swarm.bugs[k].p - me).len() < 11.0) } else { None };
        if let Some((p, r, j)) = prey {
            if (p - e.p).len() < e.r + r + 0.25 && e.bite <= 0.0 {
                self.en[i].bite = 0.55;
                let d = (p - e.p).norm();
                if self.dog_lv >= 3 && self.en[j].kind != BOSS && self.en[j].rank < crate::chief::CHIEF { self.en[j].stun = self.en[j].stun.max(0.5) }
                self.en[j].v += d * 3.0;
                self.emit(EV_KNIFE, p, 0.6, d, 1.0, 0.0);
                self.hurt(j, [0.0, 12.0, 20.0, 24.0][self.dog_lv.min(3) as usize], S_KNIFE, d, 0);
            }
        }
        if let Some(k) = bug {
            let p = self.swarm.bugs[k].p;
            if (p - e.p).len() < 1.0 && e.bite <= 0.0 {
                self.en[i].bite = 0.22;
                self.squash(k, 20.0, (p - e.p).norm());
                if self.dog_lv >= 3 { self.core_hit(STORM, p, None, 10.0) }
            }
        }
        let to = match (prey, bug) { (Some(p), _) => p.0, (_, Some(k)) => self.swarm.bugs[k].p, _ => heel };
        let d = to - e.p;
        self.en[i].face = if d.len() > 0.4 { d.angle() } else { self.pl.face.angle() };
        if prey.is_none() && bug.is_none() && d.len() < 0.7 { return V2::ZERO }
        let go = if self.los(e.p, to, 0.3, e.r) { d } else { self.route(e.p, to, e.r) - e.p };
        let far = d.len() > 5.0;
        go.norm() * if prey.is_some() || bug.is_some() || far { 7.4 } else { 4.4 }
    }
}
