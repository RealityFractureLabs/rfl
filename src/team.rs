// Fighters are mixed, not picked from a list: a body, a main weapon, a craft
// and a talent, each with its price. What such a mix is called follows from
// what is in it.
use crate::sim::*;

pub const TEAM: usize = 5;

pub const LIGHT: u8 = 0;
pub const MEDIUM: u8 = 1;
pub const HEAVY: u8 = 2;

pub const SOLDIER: u8 = 0;
pub const FIXER: u8 = 1;
pub const DOCTOR: u8 = 2;
pub const HACKER: u8 = 3;
pub const CUTTER: u8 = 4;

pub const BLADE: u8 = 0;
pub const SCOUT: u8 = 1;
pub const MARKSMAN: u8 = 2;
pub const MUSCLE: u8 = 3;
pub const RUNNER: u8 = 4;
pub const SHADE: u8 = 5;

pub struct Trait { pub name: &'static str, pub text: &'static str }
const fn tr(name: &'static str, text: &'static str) -> Trait { Trait { name, text } }
pub const BODIES: [Trait; 3] = [
    tr("Light", "Fast and hard to notice, jumps over fences. Takes one hit, too weak for heavy guns."),
    tr("Medium", "Takes two hits. Good at nothing, bad at nothing."),
    tr("Heavy", "Takes four hits and holds any gun. Slow, loud and easy to notice."),
];
pub const CRAFTS: [Trait; 5] = [
    tr("Soldier", "Twice the ammunition, and more grenades."),
    tr("Engineer", "Builds barricades and sentry guns, cuts fences. Has a gas mask."),
    tr("Medic", "Patches people up, gets the fallen back up. Has a gas mask."),
    tr("Hacker", "Opens the gate at its computer. Anybody else will probably set off the alarm."),
    tr("Saboteur", "Cuts wires and fences fast and without a sound. Carries more mines."),
];
pub const TALENTS: [Trait; 6] = [
    tr("Blade", "Kills with a blade from any side, turns bullets with a sword, sneaks well."),
    tr("Scout", "Sees far, finds mines early, sees which way guards look. Hard to notice."),
    tr("Marksman", "Aims twice as fast, sees further."),
    tr("Strong", "Holds heavy guns: half the recoil, and steady."),
    tr("Runner", "Runs twice as long and reloads faster."),
    tr("Shadow", "Much harder to notice, and walks without a sound."),
];
/// Main weapons on offer, and what they mean. Everybody has a pistol besides.
pub const MAINS: [(usize, &str); 10] = [
    (RIFLE, "Quick and handy."),
    (SHOTGUN, "Terrible up close, nothing beyond ten metres."),
    (SNIPER, "Silent. One shot, one kill, from very far away."),
    (SWORD, "Silent. Up close it needs one stroke."),
    (MINIGUN, "A storm of bullets once it spins. Needs a heavy body behind it."),
    (HEAVY_GUN, "Seventy rounds without a break. Needs strong arms."),
    (BAZOOKA, "Opens walls and gates. Knocks weak or tired people over."),
    (LAUNCHER, "Six shells: impact, bouncing, smoke or flash."),
    (MAGNUM, "Six shots that count."),
    (LASER_GUN, "Bursts of three, through everybody in line. Gets hot."),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fighter { pub body: u8, pub arm: u8, pub craft: u8, pub talent: u8 }
const fn mix(body: u8, arm: usize, craft: u8, talent: u8) -> Fighter { Fighter { body, arm: arm as u8, craft, talent } }
/// Mixes that are known to work.
pub const CLASSES: [(&str, Fighter); 7] = [
    ("Ninja", mix(LIGHT, SWORD, CUTTER, BLADE)),
    ("Sniper", mix(MEDIUM, SNIPER, SOLDIER, MARKSMAN)),
    ("Hacker", mix(MEDIUM, RIFLE, HACKER, SHADE)),
    ("Tank", mix(HEAVY, MINIGUN, SOLDIER, MUSCLE)),
    ("Medic", mix(MEDIUM, RIFLE, DOCTOR, RUNNER)),
    ("Engineer", mix(MEDIUM, SHOTGUN, FIXER, MUSCLE)),
    ("Scout", mix(LIGHT, RIFLE, SOLDIER, SCOUT)),
];
pub const FIRST_TEAM: [Fighter; TEAM] = [CLASSES[0].1, CLASSES[1].1, CLASSES[2].1, CLASSES[3].1, CLASSES[4].1];
/// What they call each other, by place in the team.
pub const CALLED: [&str; TEAM] = ["Fox", "Moss", "Rune", "Echo", "Pike"];

/// What a mix comes to, as factors on what everybody has.
#[derive(Clone, Copy)]
pub struct Build {
    pub speed: f32, pub recoil: f32, pub spread: f32, pub show: f32, pub steps: f32, pub aim: f32, pub breath: f32, pub reload: f32,
    pub hp: i32, pub far: f32, pub climbs: bool, pub blade: bool,
    /// How strong: what the heavy weapons ask for, see `heft`.
    pub arms: f32,
    /// Perception from 0 to 1: how soon they hear what is behind them.
    pub sense: f32,
}
pub const PLAIN: Build = Build { speed: 1.0, recoil: 1.0, spread: 1.0, show: 1.0, steps: 1.0, aim: 1.0, breath: 1.0, reload: 1.0, hp: 2, far: 0.0, climbs: false, blade: false, arms: 1.0, sense: 0.4 };

impl Fighter {
    pub fn build(&self) -> Build {
        let mut b = PLAIN;
        match self.body {
            LIGHT => (b.speed, b.recoil, b.show, b.steps, b.hp, b.climbs, b.arms) = (1.16, 1.6, 0.85, 0.6, 1, true, 0.6),
            HEAVY => (b.speed, b.recoil, b.spread, b.show, b.steps, b.hp, b.arms) = (0.7, 0.28, 0.6, 1.2, 1.5, 4, 1.5),
            _ => {}
        }
        match self.talent {
            BLADE => { b.blade = true; b.show *= 0.62; b.steps *= 0.35 }
            SCOUT => { b.far += 9.0; b.show *= 0.68; b.steps *= 0.4 }
            MARKSMAN => { b.aim = 2.0; b.far += 5.0 }
            MUSCLE => { b.recoil *= 0.5; b.spread *= 0.75; b.arms += 0.45 }
            RUNNER => { b.breath = 2.0; b.reload = 0.7 }
            _ => { b.show *= 0.62; b.steps = 0.0 }
        }
        if self.arm as usize == SNIPER { b.far += 14.0 }
        b.sense += match self.talent { SCOUT => 0.5, SHADE | BLADE => 0.25, MARKSMAN => 0.15, _ => 0.0 } + match self.body { LIGHT => 0.1, HEAVY => -0.2, _ => 0.0 } + if self.craft == FIXER { 0.1 } else { 0.0 };
        b.sense = b.sense.min(1.0);
        b
    }
    /// The trade the squad's own thinking goes by.
    pub fn kind(&self) -> u8 { match self.craft { FIXER => ENGINEER, DOCTOR => MEDIC, _ => DRIFTER } }
    /// Up to three words: how, with what, and which trade.
    pub fn title(&self) -> [&'static str; 3] {
        if let Some(c) = CLASSES.iter().find(|c| c.1 == *self) { return [c.0, "", ""] }
        let arm = self.arm as usize;
        let ninja = self.body == LIGHT && arm == SWORD;
        let tank = self.body == HEAVY && matches!(arm, MINIGUN | HEAVY_GUN | BAZOOKA);
        let how = if ninja || tank { "" } else { ["Swift", "", "Heavy"][self.body as usize] };
        let with = if ninja { "Ninja" } else if tank { "Tank" } else { match arm { SNIPER => "Sniper", SWORD => "Blade", MINIGUN | HEAVY_GUN => "Gunner", BAZOOKA => "Rocketeer", LAUNCHER => "Grenadier", SHOTGUN => "Breacher", MAGNUM => "Gunslinger", LASER_GUN => "Beamer", _ => "" } };
        let trade = match self.craft { SOLDIER if with.is_empty() => match self.talent { SCOUT => "Scout", MARKSMAN => "Marksman", SHADE => "Shadow", _ => "Soldier" }, SOLDIER => "", c => CRAFTS[c as usize].name };
        [how, with, trade]
    }
    pub fn word(&self) -> u32 { self.body as u32 | (self.arm as u32) << 4 | (self.craft as u32) << 8 | (self.talent as u32) << 12 }
    pub fn read(w: u32) -> Option<Fighter> {
        let f = Fighter { body: (w & 15) as u8, arm: (w >> 4 & 15) as u8, craft: (w >> 8 & 15) as u8, talent: (w >> 12 & 15) as u8 };
        (w >> 16 == 0 && f.body < 3 && MAINS.iter().any(|m| m.0 == f.arm as usize) && (f.craft as usize) < CRAFTS.len() && (f.talent as usize) < TALENTS.len()).then_some(f)
    }
    /// One step through what is on offer for a trait: body, weapon, craft, talent.
    pub fn turn(&mut self, which: usize, by: i32) {
        let go = |k: usize, n: usize| (k as i32 + by).rem_euclid(n as i32) as usize;
        match which {
            0 => self.body = go(self.body as usize, BODIES.len()) as u8,
            1 => { let k = MAINS.iter().position(|m| m.0 == self.arm as usize).unwrap_or(0); self.arm = MAINS[go(k, MAINS.len())].0 as u8 }
            2 => self.craft = go(self.craft as usize, CRAFTS.len()) as u8,
            _ => self.talent = go(self.talent as usize, TALENTS.len()) as u8,
        }
    }
    pub fn roll(rng: &mut crate::math::Rng) -> Fighter {
        Fighter { body: rng.below(3) as u8, arm: MAINS[rng.below(MAINS.len())].0 as u8, craft: rng.below(CRAFTS.len()) as u8, talent: rng.below(TALENTS.len()) as u8 }
    }
}
/// Any mix goes, but somebody has to be able to open the gate and somebody to
/// deal with the wires.
pub fn roll_team(rng: &mut crate::math::Rng) -> [Fighter; TEAM] {
    let mut t = std::array::from_fn(|_| Fighter::roll(rng));
    if !t.iter().any(|f| f.craft == HACKER) { t[rng.below(TEAM)].craft = HACKER }
    if !t.iter().any(|f| f.craft == CUTTER) { if let Some(f) = t.iter_mut().find(|f| f.craft != HACKER) { f.craft = CUTTER } }
    t
}
