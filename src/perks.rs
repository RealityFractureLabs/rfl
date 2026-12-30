// Perk table, the derived modifiers and the pairwise confluences.
use crate::math::Rng;

pub const BANK: u8 = 0;
pub const BLAST: u8 = 1;
pub const VOLT: u8 = 2;
pub const FORCE: u8 = 3;
pub const FLOW: u8 = 4;
pub const GUN: u8 = 5;
pub const TAG_NAMES: [&str; 6] = ["DISC", "BLAST", "VOLT", "FORCE", "FLOW", "GUN"];

pub struct Perk {
    pub name: &'static str,
    pub desc: &'static str,
    pub tag: u8,
    pub max: u8,
}
const fn k(name: &'static str, desc: &'static str, tag: u8, max: u8) -> Perk { Perk { name, desc, tag, max } }

pub const HOT_BANK: usize = 0;
pub const LONG_BANK: usize = 1;
pub const SPLIT_BANK: usize = 2;
pub const SEEKER: usize = 3;
pub const BIG_BOOM: usize = 4;
pub const CLUSTER: usize = 5;
pub const SKIP_LOB: usize = 6;
pub const BLAST_CAP: usize = 7;
pub const QUICK_LOB: usize = 8;
pub const ARC: usize = 9;
pub const CHAIN: usize = 10;
pub const CRYO: usize = 11;
pub const HEAVY: usize = 12;
pub const WRECKER: usize = 13;
pub const DOMINO: usize = 14;
pub const AIRTIME: usize = 15;
pub const EXTRA_DISC: usize = 16;
pub const MITT: usize = 17;
pub const DASH_BLADE: usize = 18;
pub const DASH_LOAD: usize = 19;
pub const OVERFLOW: usize = 20;
pub const SIPHON: usize = 21;
pub const PLATING: usize = 22;
pub const POWDER: usize = 23;
pub const DRUM: usize = 24;
pub const HOLLOW: usize = 25;
pub const RICOCHET: usize = 26;
pub const SPRINGS: usize = 27;
/// These came with version 5, for getting in quietly.
pub const STEADY: usize = 28;
pub const SOFT: usize = 29;
pub const POCKETS: usize = 30;
pub const KICKER: usize = 31;
pub const JAMMER: usize = 32;
/// Shows in the rooms themselves what the scanner feels.
pub const DEEP_SCAN: usize = 33;
/// And these with 6.5, for talking people round.
pub const TONGUE: usize = 34;
pub const BEAM: usize = 35;
/// With 8.4: a shield, a better memory, and a voice.
pub const SHIELD: usize = 36;
pub const MEMORY: usize = 37;
pub const RESONANCE: usize = 38;
/// With 9.4: fires make smoke that kills.
pub const MASK: usize = 39;
pub const N: usize = 40;

pub const PERKS: [Perk; N] = [
    k("Quick Lock", "The disc locks on 25% faster.", BANK, 3),
    k("Long List", "The disc takes 2 more targets.", BANK, 2),
    k("Deep Lock", "The disc also locks on to whoever the scanner feels.", BANK, 1),
    k("Fast Rail", "The disc flies 35% faster.", BANK, 2),
    k("Big Boom", "Explosions reach 22% further and hit harder.", BLAST, 3),
    k("Cluster Bomb", "Bombs scatter three bomblets.", BLAST, 1),
    k("Skipping Bomb", "Bombs bounce once and explode twice.", BLAST, 1),
    k("Blast Cap", "Whoever the disc kills explodes.", BLAST, 1),
    k("Quick Bomb", "Bombs recharge 30% faster.", BLAST, 2),
    k("Arc Rail", "Every hit of the disc zaps the nearest enemy.", VOLT, 2),
    k("Chain Volt", "Zaps jump to 2 more enemies.", VOLT, 2),
    k("Cryo Disc", "Whoever the disc flies past is chilled and slow.", VOLT, 1),
    k("Heavy Disc", "The disc hits bosses and demons 40% harder.", FORCE, 2),
    k("Wrecker", "Slams into walls deal 80% more damage.", FORCE, 2),
    k("Domino", "Launched enemies wreck whoever they hit.", FORCE, 1),
    k("Airtime", "Airborne enemies take 70% more damage.", FORCE, 1),
    k("Fast Charge", "The disc charges 20% faster.", FLOW, 3),
    k("Mitt", "A caught disc is charged a third already.", FLOW, 1),
    k("Dash Blade", "Dashing cuts and launches enemies.", FORCE, 2),
    k("Dash Loader", "Each dash charges the disc by 1.5 seconds.", FLOW, 1),
    k("Overflow", "At full Flow every shot fires a twin.", FLOW, 1),
    k("Siphon", "Patch up one hit for every 14 kills.", FLOW, 2),
    k("Plating", "One more hit of armor, and patch up now.", FLOW, 3),
    k("Powder Keg", "Two more barrels each wave. They never hurt you.", BLAST, 1),
    k("Drum Magazine", "40% more rounds before you reload.", GUN, 3),
    k("Hollow Points", "Every round hits 25% harder.", GUN, 3),
    k("Ricochet Rounds", "Rounds bounce off walls three times.", GUN, 1),
    k("Spring Boots", "Jump high enough to stand on the tall walls.", GUN, 1),
    k("Steady Hands", "The crosshair sharpens 40% faster.", GUN, 2),
    k("Soft Soles", "You are heard from 30% less far and run 40% longer.", FLOW, 2),
    k("Deep Pockets", "Half as much ammo again from every box.", GUN, 2),
    k("Door Kicker", "Your shoulder breaks doors twice as fast.", FORCE, 2),
    k("Jammer", "Their radio calls take twice as long.", VOLT, 1),
    k("Deep Scanner", "Moving enemies show through the walls, not only on the scanner.", VOLT, 1),
    k("Silver Tongue", "Persuading somebody who has seen you works 20% more often.", FLOW, 3),
    k("Long Beam", "The persuader reaches 3.5 m further, as a beam. Aim at them.", VOLT, 2),
    k("Energy Shield", "Stops one hit, then charges for 25 seconds. With two, 15.", VOLT, 2),
    k("Good Memory", "Rooms you have seen stay clear in your mind far longer.", FLOW, 2),
    k("Resonance", "Hold the knife key: your voice makes everyone near lose their aim, and the shaken give up.", FORCE, 1),
    k("Gas Mask", "Smoke from fires and gas do nothing to you.", FLOW, 1),
];

pub struct Confluence {
    pub a: usize,
    pub b: usize,
    pub name: &'static str,
    pub desc: &'static str,
}
pub const TESLA: usize = 0;
pub const MELTDOWN: usize = 1;
pub const SHATTER: usize = 2;
pub const SLIPSTREAM: usize = 3;
pub const CARPET: usize = 4;
pub const JUGGLER: usize = 5;
pub const PERPETUAL: usize = 6;
pub const HOT_LEAD: usize = 7;
pub const CONFLUENCES: [Confluence; 8] = [
    Confluence { a: SPLIT_BANK, b: ARC, name: "Tesla Fan", desc: "The disc's zaps strike twice as hard." },
    Confluence { a: HOT_BANK, b: BLAST_CAP, name: "Meltdown", desc: "Each explosion on the disc's way is bigger than the last." },
    Confluence { a: CRYO, b: WRECKER, name: "Shatterpoint", desc: "Slamming a chilled enemy bursts it into shards." },
    Confluence { a: DASH_BLADE, b: DASH_LOAD, name: "Slipstream", desc: "Dash hits refund the dash." },
    Confluence { a: CLUSTER, b: SKIP_LOB, name: "Carpet Bomb", desc: "Bomblets skip as well." },
    Confluence { a: AIRTIME, b: BIG_BOOM, name: "Juggler", desc: "Explosions throw enemies twice as high." },
    Confluence { a: MITT, b: OVERFLOW, name: "Perpetual Flow", desc: "Flow never drains while the disc is out or charging." },
    Confluence { a: RICOCHET, b: HOT_BANK, name: "Hot Lead", desc: "Rounds gain 60% damage with every bounce." },
];

#[derive(Clone, Copy)]
pub struct Loadout {
    pub n: [u8; N],
}
impl Loadout {
    pub const fn new() -> Loadout { Loadout { n: [0; N] } }
    pub fn has(&self, i: usize) -> bool { self.n[i] > 0 }
    pub fn c(&self, i: usize) -> f32 { self.n[i] as f32 }
    pub fn con(&self, i: usize) -> bool { self.has(CONFLUENCES[i].a) && self.has(CONFLUENCES[i].b) }
    pub fn total(&self) -> usize { self.n.iter().map(|&x| x as usize).sum() }
    /// The confluence that taking `perk` would complete.
    pub fn completes(&self, perk: usize) -> Option<usize> {
        if self.has(perk) { return None }
        CONFLUENCES.iter().position(|c| (c.a == perk && self.has(c.b)) || (c.b == perk && self.has(c.a)))
    }
    /// Three different perks. Owned tags and confluence partners are likelier,
    /// so a build converges without ever being guaranteed.
    pub fn offer(&self, rng: &mut Rng) -> [u8; 3] {
        let mut out = [255u8; 3];
        for slot in 0..3 {
            let mut w = [0.0f32; N];
            let mut sum = 0.0;
            for i in 0..N {
                if self.n[i] >= PERKS[i].max || out.contains(&(i as u8)) { continue }
                let same = (0..N).filter(|&j| PERKS[j].tag == PERKS[i].tag).map(|j| self.n[j] as f32).sum::<f32>();
                w[i] = 1.0 + same.min(4.0) * 0.22 + if self.completes(i).is_some() { 1.6 } else { 0.0 };
                // There is one disc, and it rests most of the time.
                if PERKS[i].tag == BANK || matches!(i, EXTRA_DISC | MITT | DASH_LOAD | HEAVY) { w[i] *= 0.6 }
                sum += w[i];
            }
            if sum <= 0.0 { break }
            let mut r = rng.f() * sum;
            let mut pick = N;
            for i in 0..N {
                if w[i] <= 0.0 { continue }
                pick = i;
                r -= w[i];
                if r <= 0.0 { break }
            }
            out[slot] = pick as u8;
        }
        out
    }
}
