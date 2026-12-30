// What the holodeck can turn while the game runs: `make lab`, docs/holodeck.md.
//
// `k` reads a knob and `gun` a weapon's numbers. In the game itself both are
// constants, so everything written here with a knob costs nothing there and
// plays exactly as it would without. Only a build with `--cfg lab` keeps them
// in memory. A new knob is one line in the list, and `k(NAME)` where it counts.
use crate::sim::{Arm, ARMS};

#[cfg_attr(not(lab), allow(dead_code))]
pub struct Knob { pub key: &'static str, pub min: f32, pub max: f32, pub def: f32, pub help: &'static str }

macro_rules! knobs {
    ($($id:ident $key:literal $min:literal $max:literal $def:literal $help:literal)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Place { $($id),* }
        $(pub const $id: usize = Place::$id as usize;)*
        pub const KNOBS: &[Knob] = &[$(Knob { key: $key, min: $min, max: $max, def: $def, help: $help }),*];
    };
}
// Factors stand at 1, switches at 0 or 1.
knobs! {
    RICO "ricochet" 0.0 2.0 1.0 "0 bullets never bounce, 1 as in the game (only when they graze), 2 always"
    RICO_MORE "ricochet.more" 0.0 8.0 0.0 "Bounces more than usual for each bullet"
    SHOT_FAST "bullet.speed" 0.1 2.0 1.0 "How fast the player's bullets fly, factor"
    FAN "shotgun.fan" 0.0 4.0 1.0 "How wide the pellets fan out, factor"
    REACH "shotgun.reach" 0.3 4.0 1.0 "How far the pellets go, factor"
    JAMS "weapon.jams" 0.0 50.0 1.0 "How often weapons jam, factor, 0 never"
    ENDLESS "weapon.endless" 0.0 1.0 0.0 "1: the magazine never empties"
    CATCHES "fire.catch" 0.0 40.0 1.0 "How easily a shot or rocket sets things alight, factor"
    SPREADS "fire.spread" 0.0 20.0 1.0 "How fast fire goes from one thing to the next, factor"
    LASTS "fire.life" 0.1 10.0 1.0 "How long a fire burns, factor"
    BURNS "fire.harm" 0.0 10.0 1.0 "How much fire hurts enemies, factor"
    FIRE_SMOKE "fire.smoke" 0.0 3.0 1.0 "Size of the smoke from fire, factor, 0 none"
    WIND_FAST "wind.speed" 0.0 10.0 1.0 "How strong the wind is, factor"
    BLAST_HARM "blast.harm" 0.0 10.0 1.0 "How much explosions hurt enemies, factor"
    AGGRESSION "enemy.aggression" 0.2 5.0 1.0 "All of it at once: nerve, how often they shoot, how close they come, how many attack together"
    NERVE "enemy.nerve" 0.1 20.0 1.0 "How much fire they stand before they hide, factor"
    TRIGGER "enemy.fire_rate" 0.2 6.0 1.0 "How soon they aim and shoot again, factor"
    CLOSE "enemy.closeness" 0.3 4.0 1.0 "How close they come, factor"
    MARKS "enemy.aim" 0.1 10.0 1.0 "How well they aim, factor"
    FOE_FAST "enemy.bullet_speed" 0.1 1.5 1.0 "How fast their bullets fly, factor"
    EYES "enemy.sight" 0.0 3.0 1.0 "How far they see, factor, 0 blind"
    EARS "enemy.hearing" 0.0 4.0 1.0 "How far they hear, factor, 0 deaf"
    TOUGH "enemy.health" 0.05 50.0 1.0 "How much they stand, factor"
    TACTICS "enemy.tactics" 0.0 1.0 1.0 "0: no flanking and covering fire together, everybody fights alone"
    HOLD "enemy.hold_fire" 0.0 1.0 0.0 "1: guns stay silent"
    FREEZE "enemy.freeze" 0.0 1.0 0.0 "1: they stand still and do nothing"
    UNHURT "player.unhurt" 0.0 1.0 0.0 "1: nothing hurts the player"
    TIRELESS "player.tireless" 0.0 1.0 0.0 "1: never out of breath"
    MATES_UNHURT "squad.unhurt" 0.0 1.0 0.0 "1: nothing hurts the squad"
    MATES_HARM "squad.damage" 0.0 20.0 1.0 "How much the squad's guns hurt, factor"
    DAY "range.light" 0.0 1.0 1.0 "Daylight on the Range: 1 day, 0 night"
    REFILL "range.refill" 0.0 1.0 1.0 "0: nobody comes to the Range by themselves"
}

#[cfg(not(lab))]
#[inline(always)]
pub const fn k(i: usize) -> f32 { KNOBS[i].def }
#[cfg(not(lab))]
#[inline(always)]
pub fn gun(i: usize) -> &'static Arm { &ARMS[i] }

#[cfg(lab)]
pub static mut NOW: [f32; KNOBS.len()] = { let mut a = [0.0; KNOBS.len()]; let mut i = 0; while i < a.len() { a[i] = KNOBS[i].def; i += 1 } a };
#[cfg(lab)]
pub static mut GUNS: [Arm; ARMS.len()] = ARMS;
#[cfg(lab)]
#[inline(always)]
pub fn k(i: usize) -> f32 { unsafe { NOW[i] } }
#[cfg(lab)]
#[inline(always)]
pub fn gun(i: usize) -> &'static Arm { unsafe { &(*(&raw const GUNS))[i] } }

pub fn on(i: usize) -> bool { k(i) > 0.5 }
