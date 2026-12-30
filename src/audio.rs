// Synthesizer: every sound is generated into the host's PCM buffer. Voices are
// swept oscillators with an exponential envelope and a one-pole filter. When
// nothing sounds, nothing is generated and no buffer is sent.
use crate::hack::*;
use crate::sim::*;
use Wave::*;

pub const RATE: u32 = 24_000;
pub const MAX_FRAMES: usize = 2_600; // 100 ms plus slack
const VOICES: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub enum Wave { Sine, Tri, Saw, Square, Noise }
#[derive(Clone, Copy)]
struct Voice {
    on: bool, wave: Wave, ph: f32, f: f32, f1: f32, sweep: f32, amp: f32, env: f32, dec: f32, att: f32, att_k: f32, lp: f32, lp_k: f32,
    l: f32, r: f32, delay: u32, n: u32,
}
const V0: Voice = Voice { on: false, wave: Wave::Sine, ph: 0.0, f: 0.0, f1: 0.0, sweep: 0.0, amp: 0.0, env: 0.0, dec: 0.0, att: 0.0, att_k: 0.0, lp: 0.0, lp_k: 1.0, l: 0.0, r: 0.0, delay: 0, n: 1 };

/// Sound description: frequencies in Hz, times in seconds.
#[derive(Clone, Copy)]
pub struct Snd { pub w: Wave, pub f0: f32, pub f1: f32, pub t: f32, pub a: f32, pub lp: f32, pub pan: f32, pub delay: f32, pub att: f32 }
pub const fn snd(w: Wave, f0: f32, f1: f32, t: f32, a: f32) -> Snd { Snd { w, f0, f1, t, a, lp: 9000.0, pan: 0.0, delay: 0.0, att: 0.002 } }

pub struct Synth {
    v: [Voice; VOICES],
    frac: f32,
    seq_t: f32,
    step: u32,
    pub intensity: f32,
    pub playing: bool,
    seed: u32,
    last: [f32; 72],
    clock: f32,
    dc: [f32; 2],
    pub idle: f32,
}
const SCALE: [f32; 5] = [1.0, 1.189, 1.335, 1.498, 1.782]; // minor pentatonic
impl Synth {
    pub const fn new() -> Synth { Synth { v: [V0; VOICES], frac: 0.0, seq_t: 0.0, step: 0, intensity: 0.0, playing: false, seed: 1, last: [-9.0; 72], clock: 0.0, dc: [0.0; 2], idle: 9.0 } }
    pub fn silence(&mut self) { for v in self.v.iter_mut() { v.on = false } }

    pub fn play(&mut self, s: Snd, gain: f32) {
        if gain <= 0.001 || s.a <= 0.0 { return }
        // Take a free voice, or steal the quietest one.
        let mut k = 0;
        for i in 0..VOICES {
            if !self.v[i].on { k = i; break }
            if self.v[i].env * self.v[i].amp < self.v[k].env * self.v[k].amp { k = i }
        }
        let n = (s.t * RATE as f32).max(8.0);
        let pan = s.pan.clamp(-1.0, 1.0) * 0.7;
        self.v[k] = Voice {
            on: true, wave: s.w, ph: 0.0, f: s.f0 / RATE as f32, f1: s.f1 / RATE as f32, sweep: 1.0 - (-3.2 / n).exp(), amp: s.a * gain,
            env: 1.0, dec: (-5.2 / n).exp(), att: 0.0, att_k: 1.0 / (s.att * RATE as f32).max(1.0), lp: 0.0,
            lp_k: 1.0 - (-std::f32::consts::TAU * s.lp / RATE as f32).exp(), l: (1.0 - pan).min(1.0), r: (1.0 + pan).min(1.0),
            delay: (s.delay * RATE as f32) as u32, n: 0x1234_5677 ^ (self.step.wrapping_mul(2_654_435_761)) | 1,
        };
    }

    /// Metal on metal: a hard tick that rings for a moment.
    fn metal(&mut self, delay: f32, a: f32, g: f32) {
        self.play(Snd { delay, lp: 8500.0, att: 0.0005, ..snd(Noise, 900.0, 900.0, 0.018, a) }, g);
        self.play(Snd { delay, att: 0.0005, ..snd(Sine, 2650.0, 2600.0, 0.07, a * 0.3) }, g);
        self.play(Snd { delay, att: 0.0005, ..snd(Sine, 4130.0, 4080.0, 0.05, a * 0.2) }, g);
    }
    /// Something heavy going home.
    fn clunk(&mut self, delay: f32, f: f32, a: f32, g: f32) {
        self.play(Snd { delay, ..snd(Sine, f, f * 0.55, 0.07, a) }, g);
        self.play(Snd { delay, lp: 1900.0, ..snd(Noise, 500.0, 200.0, 0.04, a * 0.9) }, g);
        self.metal(delay + 0.006, a * 0.5, g);
    }
    /// Metal sliding, from rough to smooth.
    fn slide(&mut self, delay: f32, t: f32, a: f32, g: f32) { self.play(Snd { delay, lp: 3600.0, att: t * 0.4, ..snd(Noise, 900.0, 900.0, t, a) }, g) }

    /// A short hard click: noise cut off at `f`, with hardly any ring.
    fn click(&mut self, delay: f32, f: f32, a: f32, g: f32) {
        self.play(Snd { delay, lp: f, att: 0.0004, ..snd(Noise, f, f, 0.022, a * 1.5) }, g);
        self.play(Snd { delay, lp: f, att: 0.0004, ..snd(Tri, f * 0.52, f * 0.44, 0.016, a * 0.5) }, g);
    }
    /// Steel and polymer rubbing past each other, swelling towards the end.
    fn rub(&mut self, delay: f32, t: f32, f: f32, a: f32, g: f32) { self.play(Snd { delay, lp: f, att: t * 0.7, ..snd(Noise, f, f, t, a) }, g) }
    /// The weight behind it.
    fn thud(&mut self, delay: f32, f: f32, a: f32, g: f32) {
        self.play(Snd { delay, ..snd(Sine, f, f * 0.5, 0.05, a) }, g);
        self.play(Snd { delay, lp: 700.0, ..snd(Noise, 300.0, 200.0, 0.045, a) }, g);
    }

    /// Each weapon is loaded in its own way. `k` runs from 0 to 1.
    fn reload(&mut self, arm: usize, k: f32, g: f32) {
        match (arm, k) {
            (LASER_GUN, k) if k <= 0.0 => { self.play(snd(Saw, 900.0, 60.0, 0.4, 0.1), g); self.metal(0.05, 0.25, g); self.play(Snd { delay: 0.1, lp: 5000.0, att: 0.05, ..snd(Noise, 900.0, 900.0, 0.35, 0.16) }, g) }
            (LASER_GUN, k) if k < 0.5 => { self.slide(0.0, 0.12, 0.2, g); self.clunk(0.1, 210.0, 0.3, g) }
            (LASER_GUN, k) if k < 1.0 => self.play(Snd { att: 0.3, ..snd(Sine, 180.0, 1500.0, 0.55, 0.16) }, g),
            (LASER_GUN, _) => for i in 0..2 { self.play(Snd { delay: 0.07 * i as f32, ..snd(Sine, 1200.0 + 600.0 * i as f32, 1200.0 + 600.0 * i as f32, 0.1, 0.16) }, g) },
            // Shells go in one by one, then the pump.
            (SHOTGUN, k) if k <= 0.0 => self.slide(0.0, 0.1, 0.2, g),
            (SHOTGUN, k) if k < 1.0 => { self.slide(0.0, 0.05, 0.16, g); self.clunk(0.045, 260.0 + 60.0 * k, 0.3, g) }
            (SHOTGUN, _) => { self.slide(0.0, 0.09, 0.4, g); self.clunk(0.07, 170.0, 0.45, g); self.slide(0.15, 0.08, 0.36, g); self.clunk(0.22, 230.0, 0.5, g) }
            // The cylinder swings out, brass falls, a loader goes in, it spins shut.
            (MAGNUM, k) if k <= 0.0 => { self.metal(0.0, 0.4, g); for i in 0..5 { self.play(Snd { delay: 0.16 + 0.05 * i as f32 + 0.013 * (i * i % 3) as f32, ..snd(Sine, 3300.0 + 420.0 * (i * 2 % 5) as f32, 3200.0, 0.09, 0.07) }, g) } }
            (MAGNUM, k) if k < 0.5 => { self.slide(0.0, 0.07, 0.2, g); self.clunk(0.07, 300.0, 0.32, g) }
            (MAGNUM, k) if k < 1.0 => for i in 0..7 { self.metal(0.028 * i as f32 + 0.003 * (i * i) as f32, 0.17, g) },
            (MAGNUM, _) => { self.clunk(0.0, 240.0, 0.45, g); self.metal(0.12, 0.35, g) }
            // The catch, the magazine drops out; the next one finds the well and
            // is slapped home; the bolt comes back and slams shut.
            (_, k) => {
                let low = if arm == HEAVY_GUN { 0.7 } else if arm == PISTOL { 1.3 } else { 1.0 };
                if k <= 0.0 { self.click(0.0, 3400.0 * low, 0.3, g); self.rub(0.03, 0.09, 1500.0, 0.3, g); self.thud(0.3, 150.0 * low, 0.13, g); self.click(0.31, 1700.0 * low, 0.1, g) }
                else if k < 0.5 { self.click(0.0, 2100.0 * low, 0.16, g); self.rub(0.02, 0.1, 1200.0, 0.22, g) }
                else if k < 1.0 { self.thud(0.0, 190.0 * low, 0.5, g); self.click(0.004, 2500.0 * low, 0.42, g); self.click(0.022, 3600.0 * low, 0.16, g) }
                else { self.click(0.0, 2900.0 * low, 0.24, g); self.rub(0.01, 0.07, 2400.0, 0.34, g); self.click(0.085, 2300.0 * low, 0.32, g); self.thud(0.15, 230.0 * low, 0.42, g); self.click(0.152, 3100.0 * low, 0.5, g) }
            }
        }
    }

    /// Same-kind sounds closer than `gap` seconds are dropped, so a chain
    /// reaction stays loud without stacking identical transients.
    fn gate(&mut self, k: u8, gap: f32) -> bool {
        let i = (k as usize).min(71);
        if self.clock - self.last[i] < gap { return false }
        self.last[i] = self.clock;
        true
    }

    /// What the core and the barrel add to a shot. How loud the shot itself is comes back.
    fn built(&mut self, a: f32, pan: f32, g: f32) -> f32 {
        use crate::forge::*;
        let p = |s: Snd| Snd { pan, ..s };
        let (core, barrel) = Mod::heard(a);
        let k = 0.9 + (self.clock * 53.0).fract() * 0.2;
        if barrel > 0 { let b = barrel as f32; self.play(p(Snd { att: 0.0005, ..snd(Sine, 120.0 - 14.0 * b, 32.0, 0.1 + 0.05 * b, 0.16 + 0.12 * b) }), g) }
        match core {
            EMBER => { self.play(p(Snd { att: 0.02, lp: 2600.0, ..snd(Noise, 700.0, 250.0, 0.2, 0.26) }), g); 1.0 }
            STORM => { self.play(p(snd(Saw, 1700.0 * k, 210.0, 0.09, 0.15)), g); self.play(p(Snd { delay: 0.05, lp: 7000.0, ..snd(Noise, 2400.0, 1400.0, 0.05, 0.12) }), g); 0.85 }
            HYDRA => { for i in 1..3 { self.play(p(Snd { delay: 0.022 * i as f32, lp: 5000.0, att: 0.0005, ..snd(Noise, 900.0 + 300.0 * i as f32, 250.0, 0.03, 0.4) }), g) } 0.8 }
            NEEDLE => { self.play(p(Snd { att: 0.0005, ..snd(Sine, 3300.0 * k, 1900.0, 0.08, 0.13) }), g); 0.8 }
            HUSH => { self.play(p(Snd { lp: 1100.0, att: 0.003, ..snd(Noise, 500.0, 150.0, 0.09, 0.26) }), g); 0.16 }
            _ => 1.0,
        }
    }

    pub fn event(&mut self, e: &Ev, pan: f32, g: f32) {
        let p = |s: Snd| Snd { pan, ..s };
        let gap = match e.k { EV_BANK | EV_HIT | EV_ZAP => 0.022, EV_BLAST => 0.03, EV_KILL => 0.03, EV_SPAWN => 0.12, EV_GUN => 0.03, EV_RICO => 0.035, EV_SHOUT => 0.25, EV_ORDER => if e.b > 1.5 { 0.3 } else { 1.2 }, EV_BLOOD => 0.06, EV_SWARM => 0.05, EV_MEND => 0.12, EV_DOOR => 0.07, EV_BEAST => 0.12, EV_SPOT => 0.3, EV_RADIO => 0.15, _ => 0.05 };
        if !self.gate(e.k, gap) { return }
        match e.k {
            EV_SHOT => {
                self.play(p(Snd { lp: 3200.0, ..snd(Noise, 900.0, 300.0, 0.05, 0.22) }), g);
                self.play(p(snd(Tri, 520.0 * e.a, 170.0, 0.09, 0.34)), g);
            }
            EV_BANK => {
                // Each bank climbs one scale step: a good line is a melody.
                let n = (e.a as usize).saturating_sub(1);
                let f = 392.0 * SCALE[n % 5] * (1 << (n / 5).min(2)) as f32;
                self.play(p(snd(Sine, f, f, 0.16, 0.30)), g);
                self.play(p(snd(Tri, f * 2.76, f * 2.7, 0.05, 0.14)), g);
                if e.b > 0.0 { self.play(p(snd(Square, 220.0, 660.0, 0.09, 0.10)), g) }
            }
            EV_HIT => {
                let k = (e.a / 30.0).min(1.0);
                self.play(p(Snd { lp: 1800.0, ..snd(Noise, 400.0, 100.0, 0.06 + 0.05 * k, 0.32) }), g);
                self.play(p(Snd { lp: 5200.0, att: 0.0005, ..snd(Noise, 900.0, 300.0, 0.03, 0.24) }), g);
                self.play(p(snd(Tri, 240.0 + 60.0 * e.b, 70.0, 0.08 + 0.06 * k, 0.36)), g);
            }
            EV_KILL => {
                self.play(p(snd(Square, 330.0, 55.0, 0.18, 0.15)), g);
                self.play(p(Snd { lp: 2600.0, ..snd(Noise, 800.0, 100.0, 0.16, 0.34) }), g);
                if e.b >= 2.0 { self.play(p(Snd { delay: 0.05, ..snd(Sine, 1046.0, 1046.0, 0.22, 0.2) }), g) }
            }
            EV_CLANG => { self.play(p(snd(Square, 1500.0, 1380.0, 0.12, 0.12)), g); self.play(p(snd(Sine, 2210.0, 2100.0, 0.2, 0.16)), g) }
            EV_BLAST if e.b == crate::tactics::BLAST_FLASH => {
                self.play(p(Snd { lp: 7000.0, att: 0.0005, ..snd(Noise, 900.0, 200.0, 0.12, 0.8) }), g);
                self.play(p(snd(Sine, 220.0, 50.0, 0.2, 0.7)), g);
                // Ears ring for whoever was near.
                if g > 0.4 { self.play(Snd { att: 0.02, ..snd(Sine, 3900.0, 3850.0, 1.6, 0.05) }, g) }
            }
            EV_BLAST if e.b == crate::tactics::BLAST_CLOUD => self.play(p(Snd { att: 0.02, lp: 3000.0, ..snd(Noise, 900.0, 350.0, 1.1, 0.3) }), g),
            EV_BLAST => {
                let k = (e.a / 3.0).clamp(0.5, 1.4);
                self.play(p(snd(Sine, 130.0, 30.0, 0.5 * k, 0.85)), g);
                self.play(p(Snd { lp: 900.0, ..snd(Noise, 400.0, 60.0, 0.45 * k, 0.85) }), g);
                self.play(p(Snd { lp: 5200.0, ..snd(Noise, 400.0, 60.0, 0.1, 0.62) }), g);
            }
            // A rocket: the kick out of the tube, then the motor.
            EV_LOB if e.b == 2.0 => {
                self.play(p(Snd { lp: 1500.0, att: 0.001, ..snd(Noise, 500.0, 80.0, 0.22, 0.85) }), g);
                self.play(p(Snd { att: 0.001, ..snd(Sine, 150.0, 42.0, 0.25, 0.8) }), g);
                self.play(p(Snd { delay: 0.05, att: 0.03, lp: 4200.0, ..snd(Noise, 700.0, 1500.0, 0.6, 0.42) }), g);
            }
            EV_LOB if e.b == 3.0 => {}
            // The launcher: a hollow thump, and the drum turns.
            EV_LOB if e.b == 4.0 => {
                self.play(p(Snd { att: 0.001, ..snd(Sine, 210.0, 62.0, 0.16, 0.85) }), g);
                self.play(p(Snd { lp: 1300.0, att: 0.001, ..snd(Noise, 500.0, 120.0, 0.12, 0.6) }), g);
                self.play(p(Snd { delay: 0.22, lp: 4500.0, att: 0.001, ..snd(Noise, 1700.0, 900.0, 0.04, 0.16) }), g);
            }
            EV_GIB => { self.play(p(Snd { lp: 1200.0, ..snd(Noise, 500.0, 70.0, 0.3, 0.7) }), g); self.play(p(Snd { delay: 0.04, lp: 700.0, ..snd(Saw, 120.0, 38.0, 0.18, 0.4) }), g) }
            EV_LOB => {
                self.play(p(snd(Sine, 240.0, 620.0, 0.24, 0.24)), g);
                // One that comes at the player: the pin, then a falling whistle.
                if e.a > 0.0 { self.metal(0.0, 0.3, g); self.play(p(Snd { delay: 0.1, att: 0.03, ..snd(Sine, 1900.0, 700.0, 0.5, 0.2) }), g) }
            }
            EV_DASH => self.play(p(Snd { lp: 2400.0, att: 0.03, ..snd(Noise, 300.0, 900.0, 0.2, 0.42) }), g),
            EV_HURT => { self.play(snd(Saw, 190.0, 48.0, 0.34, 0.42), g); self.play(Snd { lp: 1400.0, ..snd(Noise, 300.0, 60.0, 0.2, 0.5) }, g) }
            EV_CATCH => { self.play(p(snd(Sine, 587.0, 587.0, 0.09, 0.26)), g); self.play(p(Snd { delay: 0.055, ..snd(Sine, 880.0 + 30.0 * e.a, 880.0 + 30.0 * e.a, 0.16, 0.26) }), g) }
            EV_FIZZLE => if e.a == 0.0 { self.play(p(snd(Tri, 200.0, 90.0, 0.08, 0.10)), g) },
            EV_GUN => {
                let g = self.built(e.a, pan, g);
                // Crack, body and thump. Pitch wanders so a burst never drones.
                let k = 0.92 + (self.clock * 37.0).fract() * 0.16;
                match e.a as usize {
                    PISTOL => {
                        self.play(p(Snd { lp: 8200.0, att: 0.0005, ..snd(Noise, 900.0, 300.0, 0.035, 0.6) }), g);
                        self.play(p(Snd { lp: 1900.0, att: 0.0005, ..snd(Noise, 500.0, 120.0, 0.12, 0.42) }), g);
                        self.play(p(Snd { att: 0.0005, ..snd(Tri, 340.0 * k, 90.0, 0.07, 0.4) }), g);
                    }
                    MAGNUM => {
                        self.play(p(Snd { lp: 8500.0, att: 0.0005, ..snd(Noise, 900.0, 200.0, 0.07, 0.9) }), g);
                        self.play(p(Snd { lp: 900.0, att: 0.0005, ..snd(Noise, 400.0, 60.0, 0.42, 0.85) }), g);
                        self.play(p(Snd { att: 0.0005, ..snd(Sine, 190.0, 34.0, 0.3, 0.85) }), g);
                    }
                    // Silenced: a cough of air and the bolt.
                    SNIPER => {
                        self.play(p(Snd { lp: 1500.0, att: 0.002, ..snd(Noise, 700.0, 160.0, 0.13, 0.3) }), g);
                        self.play(p(Snd { att: 0.001, ..snd(Sine, 170.0 * k, 70.0, 0.06, 0.2) }), g);
                        self.play(p(Snd { delay: 0.3, lp: 4200.0, att: 0.001, ..snd(Noise, 1900.0, 900.0, 0.04, 0.14) }), g);
                        self.play(p(Snd { delay: 0.45, lp: 4200.0, att: 0.001, ..snd(Noise, 1300.0, 700.0, 0.05, 0.16) }), g);
                    }
                    // Short, so that twenty a second stay apart.
                    MINIGUN => {
                        self.play(p(Snd { lp: 5200.0, att: 0.0005, ..snd(Noise, 900.0, 250.0, 0.035, 0.5) }), g);
                        self.play(p(Snd { lp: 1100.0, att: 0.0005, ..snd(Saw, 130.0 * k, 48.0, 0.05, 0.36) }), g);
                    }
                    HEAVY_GUN => {
                        self.play(p(Snd { lp: 5200.0, att: 0.0005, ..snd(Noise, 900.0, 200.0, 0.05, 0.62) }), g);
                        self.play(p(Snd { lp: 950.0, att: 0.0005, ..snd(Noise, 400.0, 80.0, 0.13, 0.7) }), g);
                        self.play(p(Snd { att: 0.0005, ..snd(Saw, 150.0 * k, 40.0, 0.09, 0.4) }), g);
                    }
                    _ => {
                        self.play(p(Snd { lp: 7500.0, att: 0.0005, ..snd(Noise, 900.0, 200.0, 0.045, 0.62) }), g);
                        self.play(p(Snd { lp: 1500.0, att: 0.0005, ..snd(Noise, 500.0, 100.0, 0.11, 0.5) }), g);
                        self.play(p(Snd { lp: 2600.0, att: 0.0005, ..snd(Saw, 250.0 * k, 62.0, 0.06, 0.34) }), g);
                    }
                }
            }
            EV_SHOTGUN => {
                let g = self.built(e.a, pan, g);
                self.play(p(Snd { lp: 8000.0, att: 0.0005, ..snd(Noise, 900.0, 200.0, 0.09, 0.85) }), g);
                self.play(p(Snd { lp: 1100.0, att: 0.0005, ..snd(Noise, 400.0, 80.0, 0.3, 0.9) }), g);
                self.play(p(Snd { att: 0.0005, ..snd(Sine, 170.0, 38.0, 0.22, 0.7) }), g);
                // The pump, forward and back.
                self.play(p(Snd { delay: 0.27, lp: 3000.0, ..snd(Noise, 700.0, 300.0, 0.04, 0.26) }), g);
                self.play(p(Snd { delay: 0.38, lp: 4200.0, ..snd(Noise, 900.0, 300.0, 0.04, 0.3) }), g);
            }
            EV_GRAZE => { self.play(snd(Tri, 420.0, 160.0, 0.09, 0.3), g); self.play(Snd { lp: 3500.0, ..snd(Noise, 800.0, 200.0, 0.05, 0.25) }, g) }
            EV_KNIFE => {
                self.play(p(Snd { lp: 7500.0, att: 0.02, ..snd(Noise, 900.0, 500.0, 0.09, 0.3) }), g);
                if e.a > 0.0 { self.play(p(Snd { delay: 0.05, lp: 900.0, ..snd(Noise, 400.0, 100.0, 0.13, 0.5) }), g); self.babble(1, 120.0, 0.08, 700.0, 0.2, pan, g) }
            }
            EV_TURN => {
                self.play(Snd { att: 0.06, ..snd(Sine, 220.0, 880.0, 0.5, 0.24) }, g);
                for i in 0..3 { self.play(Snd { delay: 0.3 + i as f32 * 0.09, ..snd(Tri, 440.0 * SCALE[i], 440.0 * SCALE[i], 0.4, 0.18) }, g) }
                self.babble(3, 170.0, 0.6, 1600.0, 0.26, pan, g);
            }
            EV_TREAD => {
                // A fire crackles.
                if e.b == 2.0 {
                    let k = (self.clock * 71.0).fract();
                    self.play(p(Snd { lp: 1400.0 + 2600.0 * k, att: 0.004, ..snd(Noise, 500.0 + 1500.0 * k, 300.0, 0.03 + 0.1 * k, 0.16 * e.a) }), g);
                    return;
                }
                if e.b > 0.0 {
                    // Out of breath: in, then out.
                    self.play(Snd { att: 0.1, lp: 2600.0, ..snd(Noise, 900.0, 1500.0, 0.2, 0.07) }, g);
                    self.play(Snd { att: 0.05, delay: 0.27, lp: 1300.0, ..snd(Noise, 900.0, 400.0, 0.24, 0.1) }, g);
                    return;
                }
                // A boot: heel, sole, and a little of the pack when running.
                let k = 0.94 + (self.clock * 47.0).fract() * 0.14;
                let a = 0.13 + 0.12 * (e.a - 0.6).clamp(0.0, 1.0);
                self.play(Snd { att: 0.002, lp: 620.0, ..snd(Noise, 240.0, 80.0, 0.055, a * 1.3) }, g);
                self.play(snd(Sine, 118.0 * k, 52.0, 0.075, a * 1.4), g);
                self.play(Snd { delay: 0.045, lp: 1900.0, ..snd(Noise, 800.0, 500.0, 0.035, a * 0.75) }, g);
                if e.a > 1.2 { self.play(Snd { delay: 0.07, lp: 4200.0, ..snd(Noise, 2400.0, 1800.0, 0.03, 0.035) }, g) }
            }
            EV_STEP => {
                // Heel and scrape, louder and clearer the nearer they are.
                let a = 0.1 + 0.6 * e.a * e.a;
                let k = 0.9 + (self.clock * 31.0).fract() * 0.2;
                self.play(p(Snd { lp: if e.b > 0.0 { 420.0 } else { 900.0 } + 900.0 * e.a, ..snd(Noise, 300.0, 90.0, 0.06, a) }), g);
                self.play(p(snd(Sine, if e.b > 0.0 { 88.0 } else { 135.0 } * k, 55.0, 0.07, a * 0.9)), g);
                // The grit under it is what a small speaker has left of a step.
                self.play(p(Snd { lp: 3400.0, delay: 0.012, ..snd(Noise, 900.0, 500.0, 0.045, a * 0.5) }), g);
            }
            EV_SENSE => for i in 0..3 { self.play(Snd { att: 0.05, delay: 0.05 * i as f32, ..snd(Sine, 1320.0 + 190.0 * i as f32, 1980.0 + 260.0 * i as f32, 0.34, 0.12) }, g) },
            EV_FOCUS => self.play(snd(Sine, 1760.0, 1760.0, 0.05, 0.14), g),
            EV_PING => {
                // The closer, the higher and the sooner the next one.
                let f = 760.0 + 900.0 * e.a;
                self.play(Snd { att: 0.002, ..snd(Sine, f, f * 0.97, 0.13 - 0.07 * e.a, 0.08 + 0.1 * e.a) }, g);
                self.play(Snd { lp: 2200.0, ..snd(Noise, 700.0, 300.0, 0.03, 0.08) }, g);
            }
            EV_PICK => {
                self.play(Snd { lp: 4200.0, ..snd(Noise, 900.0, 400.0, 0.04, 0.28) }, g);
                self.play(Snd { delay: 0.06, lp: 3200.0, ..snd(Square, 360.0, 520.0, 0.06, 0.13) }, g);
                if e.a >= 3.0 { for i in 0..2 { self.play(Snd { delay: 0.12 + 0.08 * i as f32, ..snd(Tri, 523.0 + 261.0 * i as f32, 523.0 + 261.0 * i as f32, 0.22, 0.18) }, g) } }
            }
            EV_MATE => {
                let f = match e.a as u8 { 2 => 105.0, 1 => 150.0, _ => 185.0 };
                self.babble(if e.a == 2.0 { 4 } else { 2 }, f, 0.0, 1500.0, 0.3, pan, g);
            }
            EV_COUGH => for i in 0..2 {
                // Air forced out twice, the throat behind it.
                let (at, k) = (0.17 * i as f32, 1.0 - 0.3 * i as f32);
                self.play(Snd { delay: at, lp: 1500.0, pan, att: 0.006, ..snd(Noise, 900.0, 400.0, 0.13, 0.5 * k) }, g);
                self.play(Snd { delay: at, lp: 900.0, pan, att: 0.006, ..snd(Saw, 190.0 + 25.0 * e.b, 95.0, 0.11, 0.2 * k) }, g);
            },
            EV_DING => {
                // A small bell for each of them, going up.
                let f = 784.0 * [1.0, 1.26, 1.498, 2.0, 2.52][(e.a as usize).min(4)];
                self.play(Snd { att: 0.001, ..snd(Sine, f, f, 0.34, 0.24) }, g);
                self.play(Snd { att: 0.001, ..snd(Sine, f * 2.76, f * 2.76, 0.09, 0.07) }, g);
            }
            EV_LASER if e.a > 0.0 => {
                // The player's: short, bright and never twice the same.
                let k = 0.92 + (self.clock * 17.0).fract() * 0.16;
                self.play(Snd { att: 0.0005, ..snd(Square, 2300.0 * k, 520.0, 0.06, 0.11) }, g);
                self.play(Snd { att: 0.0005, ..snd(Sine, 1500.0 * k, 240.0, 0.08, 0.2) }, g);
                self.play(Snd { lp: 7000.0, ..snd(Noise, 900.0, 900.0, 0.02, 0.12) }, g);
            }
            EV_LASER => {
                self.play(p(Snd { att: 0.0005, ..snd(Saw, 3400.0, 190.0, 0.2, 0.3) }), g);
                self.play(p(Snd { att: 0.0005, lp: 5000.0, ..snd(Square, 2100.0, 140.0, 0.12, 0.16) }), g);
                self.play(p(Snd { delay: 0.03, ..snd(Sine, 1500.0, 90.0, 0.32, 0.26) }), g);
            }
            EV_CHARGEUP => { self.play(p(Snd { att: 0.45, ..snd(Sine, 300.0, 2100.0, 1.0, 0.42) }), g); self.play(p(Snd { att: 0.4, lp: 3200.0, ..snd(Saw, 150.0, 1050.0, 1.0, 0.24) }), g) }
            EV_SPOT => { self.play(p(snd(Square, 620.0, 620.0, 0.07, 0.13)), g); self.play(p(Snd { delay: 0.075, ..snd(Square, 930.0, 960.0, 0.14, 0.15) }), g) }
            EV_SHOUT => {
                if e.a as u8 == GUARD { self.growl(4, pan, g); return }
                let k = (self.clock * 53.0).fract();
                if k < 0.5 {
                    // Two fingers: up, then down.
                    self.play(p(Snd { att: 0.02, ..snd(Sine, 1500.0, 2700.0, 0.2, 0.2) }), g);
                    self.play(p(Snd { delay: 0.17, att: 0.01, ..snd(Sine, 2650.0, 1600.0, 0.26, 0.2) }), g);
                }
                self.babble(5, 150.0 + 70.0 * k, if k < 0.5 { 0.42 } else { 0.0 }, 1500.0, 0.34, pan, g);
            }
            EV_RADIO => {
                // Key click, a burst of static, a voice squeezed thin, and the end beep.
                self.play(p(Snd { lp: 5200.0, ..snd(Noise, 900.0, 900.0, if e.a > 0.0 { 0.12 } else { 0.2 }, 0.2) }), g);
                if e.a == 0.0 {
                    self.babble(7, 330.0, 0.12, 2300.0, 0.15, pan, g);
                    self.play(p(Snd { delay: 0.1, att: 0.05, lp: 3800.0, ..snd(Noise, 900.0, 900.0, 0.95, 0.045) }), g);
                } else { self.play(p(Snd { delay: 0.05, ..snd(Sine, 1250.0, 1250.0, 0.13, 0.17) }), g); self.babble(4, 360.0, 0.24, 2300.0, 0.1, pan, g) }
            }
            EV_WELD => self.play(p(Snd { lp: 7000.0, ..snd(Noise, 900.0, 900.0, 0.06, 0.08) }), g),
            EV_PORTAL => if e.a == 1.0 {
                self.play(snd(Saw, 55.0, 110.0, 1.2, 0.4), g);
                for i in 0..3 { self.play(Snd { delay: i as f32 * 0.32, ..snd(Square, 440.0, 330.0, 0.26, 0.16) }, g) }
            } else if e.a == 2.0 {
                for i in 0..4 { self.play(Snd { delay: i as f32 * 0.08, ..snd(Tri, 262.0 * SCALE[i], 262.0 * SCALE[i], 0.5, 0.24) }, g) }
            } else {
                self.play(Snd { att: 0.25, ..snd(Noise, 300.0, 900.0, 0.6, 0.35) }, g);
                self.play(snd(Sine, 180.0, 1400.0, 0.6, 0.3), g);
            },
            EV_SWAP => { self.play(Snd { lp: 4500.0, ..snd(Noise, 900.0, 400.0, 0.03, 0.26) }, g); self.play(Snd { delay: 0.06, ..snd(Square, 300.0, 420.0, 0.04, 0.12) }, g) }
            EV_BREACH if e.a == 2.0 => {
                // Planks crack one after the other.
                for i in 0..4 { self.play(p(Snd { delay: 0.035 * i as f32, lp: 3400.0, att: 0.001, ..snd(Noise, 1100.0 - 170.0 * i as f32, 160.0, 0.09, 0.42) }), g) }
                self.play(p(snd(Tri, 210.0, 80.0, 0.14, 0.3)), g);
            }
            EV_BREACH => self.play(p(Snd { lp: 1300.0, ..snd(Noise, 300.0, 60.0, 0.7, 0.7) }), g),
            EV_GROWL => { self.growl(6, pan, g); self.play(p(Snd { att: 0.25, lp: 260.0, ..snd(Saw, 41.0, 33.0, 1.5, 0.5) }), g) }
            EV_ORDER => {
                // One line of a plan, from one of them.
                if e.b > 1.5 { let k = (self.clock * 13.0).fract(); self.babble(4, 140.0 + 80.0 * k, 0.0, 2600.0, 0.32, pan, g); return }
                // One calls, another answers from further off.
                self.babble(3, 165.0, 0.0, 2600.0, 0.32, pan, g);
                self.babble(2, 215.0, 0.42, 1300.0, 0.2, -pan, g);
            }
            EV_BLOOD => self.play(p(Snd { lp: 1100.0, ..snd(Noise, 500.0, 120.0, 0.07, 0.16) }), g),
            EV_DOOR if e.a >= HK_ON => {
                let mut beep = |f: f32, d: f32, l: f32, v: f32| self.play(Snd { delay: d, lp: 5000.0, ..snd(Square, f, f, l, v) }, g);
                if e.a == crate::watch::WT_ALERT {
                    // A siren over the loudspeakers.
                    for i in 0..3 { self.play(Snd { delay: 0.75 * i as f32, att: 0.05, lp: 2600.0, ..snd(Saw, 420.0, 880.0, 0.7, 0.2) }, g); self.play(Snd { delay: 0.75 * i as f32, att: 0.05, lp: 1400.0, ..snd(Square, 210.0, 440.0, 0.7, 0.12) }, g) }
                    return;
                }
                if e.a == crate::watch::WT_CLEAR { for (i, f) in [660.0, 523.0, 392.0].iter().enumerate() { beep(*f, 0.16 * i as f32, 0.14, 0.1) } return }
                if e.a == crate::watch::WT_CUT { self.play(p(Snd { lp: 4000.0, ..snd(Noise, 900.0, 200.0, 0.06, 0.3) }), g); return }
                if e.a == crate::watch::WT_WALLS { beep(330.0, 0.0, 0.1, 0.1); beep(247.0, 0.12, 0.16, 0.1); return }
                if e.a == HK_ON { for (i, f) in [440.0, 660.0, 550.0, 880.0].iter().enumerate() { beep(*f, 0.06 * i as f32, 0.04, 0.09) } }
                else if e.a == HK_HIT { beep(990.0 + 160.0 * e.b, 0.0, 0.05, 0.11); beep(1480.0 + 240.0 * e.b, 0.05, 0.07, 0.1) }
                else if e.a == HK_MISS { beep(170.0, 0.0, 0.16, 0.16); beep(125.0, 0.09, 0.2, 0.14) }
                else if e.a == HK_ALARM { for i in 0..4 { beep(620.0, 0.36 * i as f32, 0.16, 0.18); beep(830.0, 0.36 * i as f32 + 0.17, 0.16, 0.18) } }
                else if e.a == HK_DARK { for (i, f) in [660.0, 440.0, 220.0].iter().enumerate() { beep(*f, 0.09 * i as f32, 0.08, 0.09) } }
                else if e.a == crate::recon::RC_NOTHING || e.a == crate::recon::RC_SHOT { beep(330.0, 0.0, 0.1, 0.1); beep(247.0, 0.12, 0.16, 0.1) }
                else if e.a < HK_DONE { beep(587.0, 0.0, 0.07, 0.1); beep(784.0, 0.09, 0.12, 0.1) }
                else { let k = 1.0 + 0.19 * (e.a - HK_DONE); for (i, f) in [523.0, 659.0, 784.0, 1047.0].iter().enumerate() { beep(f * k, 0.075 * i as f32, 0.09, 0.11) } }
            }
            EV_DOOR => {
                let steel = e.b > 0.0;
                if e.a == 0.0 { self.play(p(Snd { lp: 1700.0, att: 0.04, ..snd(Noise, 300.0, 700.0, 0.2, 0.16) }), g); self.play(p(Snd { delay: 0.16, ..snd(Sine, 120.0, 70.0, 0.07, 0.2) }), g) }
                else if e.a == 1.0 { self.play(p(Snd { lp: if steel { 5000.0 } else { 1500.0 }, ..snd(Noise, 500.0, 100.0, 0.07, 0.35) }), g); if steel { self.play(p(snd(Square, 430.0, 390.0, 0.16, 0.1)), g) } else { self.play(p(snd(Tri, 170.0, 80.0, 0.1, 0.4)), g) } }
                else { self.play(p(Snd { lp: 2400.0, ..snd(Noise, 600.0, 60.0, 0.5, 0.8) }), g); self.play(p(snd(Sine, 120.0, 38.0, 0.35, 0.7)), g); if steel { self.play(p(snd(Square, 310.0, 180.0, 0.5, 0.12)), g) } }
            }
            EV_DUCK => { self.play(p(Snd { lp: 6000.0, ..snd(Noise, 900.0, 500.0, 0.05, 0.22) }), g); self.play(p(snd(Sine, 2300.0, 900.0, 0.14, 0.1)), g) }
            EV_GEAR => { self.play(p(snd(Sine, 140.0, 55.0, 0.2, 0.5)), g); for i in 0..2 { self.play(p(Snd { delay: 0.12 + 0.1 * i as f32, lp: 3500.0, ..snd(Square, 520.0 + 260.0 * i as f32, 500.0 + 260.0 * i as f32, 0.09, 0.1) }), g) } }
            EV_MEND => self.play(p(snd(Sine, 700.0, 1050.0, 0.12, 0.07)), g),
            EV_CHANT => for (i, f) in [73.0, 110.0, 146.0].iter().enumerate() { self.play(p(Snd { att: 0.25, lp: 520.0, delay: 0.05 * i as f32, ..snd(Saw, *f, f * if e.a == 2.0 { 1.5 } else { 0.98 }, 0.9, 0.2) }), g) },
            EV_BEAST => {
                let k = 0.85 + (self.clock * 43.0).fract() * 0.3;
                match e.a as u8 {
                    HOUND => for i in 0..2 { self.play(p(Snd { delay: 0.11 * i as f32, lp: 1500.0, att: 0.01, ..snd(Saw, 190.0 * k, 85.0, 0.13, 0.4) }), g); self.play(p(Snd { delay: 0.11 * i as f32, lp: 1200.0, ..snd(Noise, 400.0, 120.0, 0.1, 0.25) }), g) },
                    IMP => { self.play(p(Snd { lp: 4200.0, att: 0.02, ..snd(Square, 640.0 * k, 1300.0, 0.17, 0.12) }), g); self.play(p(Snd { delay: 0.12, att: 0.01, lp: 2500.0, ..snd(Noise, 500.0, 200.0, 0.25, 0.3) }), g) }
                    DEMON => { self.play(p(Snd { lp: 480.0, att: 0.08, ..snd(Saw, 74.0 * k, 38.0, 1.0, 0.7) }), g); self.play(p(Snd { lp: 700.0, att: 0.1, ..snd(Noise, 300.0, 80.0, 0.8, 0.35) }), g) }
                    _ => for i in 0..3 { self.play(p(Snd { delay: 0.05 * i as f32, ..snd(Square, 900.0 * k + 150.0 * i as f32, 500.0, 0.05, 0.1) }), g) },
                }
            }
            EV_SWARM => {
                let k = 0.8 + (self.clock * 37.0).fract() * 0.5;
                if e.b == 1.0 {
                    self.play(p(Snd { lp: 2600.0, ..snd(Square, 310.0 * k, 90.0, 0.09, 0.12) }), g);
                    self.play(p(Snd { lp: 5200.0, ..snd(Noise, 1500.0, 500.0, 0.07, 0.22) }), g);
                } else if e.b == 2.0 {
                    for i in 0..2 { self.play(p(Snd { delay: 0.06 * i as f32, lp: 1500.0, ..snd(Noise, 600.0 * k, 160.0, 0.05, 0.5) }), g) }
                } else {
                    // A few dry clicks for a few, a rolling hiss with a low rumble under it for many.
                    for i in 0..3 { self.play(p(Snd { delay: 0.037 * i as f32 * k, lp: 5000.0, ..snd(Square, 1500.0 * k + 260.0 * i as f32, 900.0, 0.02, 0.09) }), g) }
                    self.play(p(Snd { att: 0.09, lp: 1500.0 + 2200.0 * e.a, ..snd(Noise, 700.0, 500.0, 0.3, 0.07 + 0.3 * e.a) }), g);
                    if e.a > 0.4 { self.play(p(Snd { att: 0.12, lp: 220.0, ..snd(Saw, 46.0 * k, 38.0, 0.35, 0.4 * e.a) }), g) }
                }
            }
            EV_SPIT => {
                let k = 0.9 + (self.clock * 29.0).fract() * 0.2;
                self.play(p(Snd { lp: 3000.0, att: 0.0005, ..snd(Noise, 700.0, 200.0, 0.06, 0.5) }), g);
                self.play(p(Snd { lp: 2600.0, ..snd(Square, 520.0 * k, 160.0, 0.07, 0.2) }), g);
            }
            EV_RICO => {
                if e.a > 0.0 { let k = 0.8 + (self.clock * 41.0).fract() * 0.5; self.play(p(snd(Sine, 2600.0 * k, 1250.0 * k, 0.16, 0.075)), g) }
                self.play(p(Snd { lp: 4200.0, ..snd(Noise, 800.0, 200.0, 0.025, 0.14) }), g);
            }
            EV_JUMP => { self.play(p(snd(Sine, 190.0, 430.0, 0.11, 0.22)), g); self.play(p(Snd { lp: 3000.0, att: 0.01, ..snd(Noise, 700.0, 1100.0, 0.09, 0.16) }), g) }
            EV_LAND => self.play(p(Snd { lp: 700.0, ..snd(Noise, 200.0, 60.0, 0.08, 0.4) }), g),
            EV_RELOAD => self.reload(e.b as usize, e.a, g),
            EV_HEAT => {
                // One rough low buzz, always the same: two saws that grind
                // against each other.
                self.play(Snd { lp: 2200.0, att: 0.004, ..snd(Saw, 392.0, 392.0, 0.3, 0.2) }, g);
                self.play(Snd { lp: 2200.0, att: 0.004, ..snd(Saw, 415.0, 415.0, 0.3, 0.2) }, g);
                self.play(Snd { lp: 900.0, att: 0.004, ..snd(Square, 98.0, 98.0, 0.26, 0.14) }, g);
            }
            EV_LOCK => {
                // A fighter's radar: higher with every target.
                let f = 1050.0 * 1.09f32.powi(e.a as i32);
                self.play(snd(Square, f, f, 0.045, 0.1), g);
                self.play(Snd { delay: 0.06, ..snd(Square, f * 1.5, f * 1.5, 0.09, 0.11) }, g);
            }
            EV_SEEK => match e.a as u8 {
                0 => { self.play(Snd { lp: 6000.0, att: 0.01, ..snd(Noise, 900.0, 200.0, 0.3, 0.32) }, g); self.play(Snd { att: 0.01, ..snd(Saw, 240.0, 1500.0, 0.34, 0.2) }, g); self.play(snd(Sine, 90.0, 420.0, 0.25, 0.3), g) }
                1 => {
                    let f = 520.0 * 1.12f32.powi(e.b as i32 % 10);
                    self.play(p(snd(Sine, f * 2.0, f * 1.9, 0.35, 0.26)), g);
                    self.play(p(snd(Sine, f * 3.76, f * 3.7, 0.2, 0.13)), g);
                    self.play(p(Snd { lp: 5200.0, ..snd(Noise, 900.0, 200.0, 0.07, 0.4) }), g);
                }
                2 => { self.metal(0.0, 0.3, g); self.play(snd(Sine, 660.0, 990.0, 0.18, 0.2), g) }
                _ => for i in 0..2 { self.play(Snd { delay: 0.09 * i as f32, ..snd(Tri, 660.0 + 330.0 * i as f32, 660.0 + 330.0 * i as f32, 0.16, 0.14) }, g) },
            },
            EV_SLAM => { self.play(p(snd(Sine, 150.0, 45.0, 0.2, 0.6)), g); self.play(p(Snd { lp: 1500.0, ..snd(Noise, 300.0, 100.0, 0.12, 0.45) }), g) }
            EV_ZAP => { self.play(p(snd(Saw, 1900.0, 240.0, 0.08, 0.14)), g); self.play(p(Snd { lp: 7000.0, ..snd(Noise, 900.0, 900.0, 0.05, 0.16) }), g) }
            EV_BREAK if e.a == 2.0 => {
                // A lamp: a pop, then glass.
                self.play(p(Snd { lp: 5200.0, ..snd(Noise, 1900.0, 300.0, 0.07, 0.4) }), g);
                for i in 0..5 { let f = 2300.0 + 610.0 * i as f32; self.play(p(Snd { delay: 0.05 + 0.045 * i as f32, ..snd(Sine, f, f * 0.96, 0.09, 0.07) }), g) }
            }
            EV_BREAK => self.play(p(Snd { lp: 2200.0, ..snd(Noise, 700.0, 100.0, 0.22, 0.5) }), g),
            EV_SPAWN => self.play(p(Snd { att: 0.08, ..snd(Sine, 90.0, 220.0, 0.35, 0.10) }), g),
            EV_WAVE => for i in 0..3 { self.play(Snd { delay: i as f32 * 0.09, ..snd(Tri, 196.0 * SCALE[i * 2 % 5], 196.0 * SCALE[i * 2 % 5], 0.3, 0.22) }, g) },
            EV_CLEAR => for i in 0..5 { self.play(Snd { delay: i as f32 * 0.07, ..snd(Sine, 392.0 * SCALE[i], 392.0 * SCALE[i], 0.4, 0.2) }, g) },
            EV_HEAL => for i in 0..2 { self.play(Snd { delay: i as f32 * 0.08, ..snd(Sine, 523.0 + 262.0 * i as f32, 523.0 + 262.0 * i as f32, 0.3, 0.22) }, g) },
            EV_FUSE => self.play(p(Snd { lp: 6000.0, att: 0.05, ..snd(Noise, 900.0, 900.0, 0.5, 0.14) }), g),
            EV_CHARGE => { self.play(p(Snd { att: 0.05, ..snd(Saw, 90.0, 260.0, 0.45, 0.3) }), g); self.play(p(Snd { att: 0.08, lp: 3000.0, ..snd(Saw, 420.0, 1150.0, 0.45, 0.24) }), g) }
            EV_DEATH => { self.play(snd(Saw, 330.0, 30.0, 1.1, 0.4), g); self.play(snd(Sine, 110.0, 25.0, 1.3, 0.7), g) }
            EV_EMPTY => { self.play(snd(Square, 140.0, 120.0, 0.04, 0.08), g); self.metal(0.0, 0.2, g) }
            EV_BOUNCE => self.play(p(snd(Sine, 180.0, 360.0, 0.1, 0.3)), g),
            EV_SHATTER => for i in 0..3 { self.play(p(Snd { delay: i as f32 * 0.025, ..snd(Sine, 1800.0 + 700.0 * i as f32, 1500.0, 0.2, 0.14) }), g) },
            crate::chief::EV_TAUNT if e.a == 2.0 => {
                // The player's own: one deep note that grows and opens.
                for (i, f) in [98.0, 147.0, 196.0, 294.0, 392.0].iter().enumerate() { self.play(Snd { att: 0.12 + 0.05 * i as f32, lp: 900.0 + 500.0 * i as f32, pan: (i as f32 - 2.0) * 0.25, ..snd(Saw, *f, f * 1.01, 1.4, 0.2) }, g) }
                self.play(Snd { att: 0.02, ..snd(Sine, 70.0, 48.0, 0.7, 0.5) }, g);
            }
            crate::chief::EV_TAUNT => {
                // From the bottom of the throat, heard wherever they are.
                let g = g.max(0.45);
                let k = 0.94 + (self.clock * 19.0).fract() * 0.12;
                let mut t = 0.0;
                for i in 0..7 {
                    let f = (66.0 + [6.0, -4.0, 9.0, 0.0, -8.0, 3.0, -14.0][i]) * k;
                    let l = [0.16, 0.12, 0.2, 0.13, 0.12, 0.18, 0.34][i];
                    self.play(p(Snd { delay: t, att: 0.02, lp: 700.0, ..snd(Saw, f, f * 0.86, l * 1.3, 0.62) }), g);
                    self.play(p(Snd { delay: t, att: 0.02, lp: 2300.0 - 180.0 * i as f32, ..snd(Saw, f * 2.02, f * 1.7, l * 1.2, 0.3) }), g);
                    t += l + 0.03;
                }
                if e.a == 1.0 {
                    // Ha. Ha. Ha: each one lower and slower than the one before.
                    for i in 0..5 {
                        let (d, f) = (t + 0.15 + 0.2 * i as f32 + 0.012 * (i * i) as f32, (118.0 - 9.0 * i as f32) * k);
                        self.play(p(Snd { delay: d, att: 0.015, lp: 1100.0, ..snd(Saw, f * 1.15, f * 0.8, 0.2, 0.6) }), g);
                        self.play(p(Snd { delay: d, att: 0.02, lp: 2600.0, ..snd(Saw, f * 3.0, f * 2.2, 0.15, 0.2) }), g);
                        self.play(p(Snd { delay: d, att: 0.01, lp: 1500.0, ..snd(Noise, 500.0, 200.0, 0.12, 0.26) }), g);
                    }
                }
            }
            EV_REFLECT => self.play(p(snd(Tri, 700.0, 1300.0, 0.1, 0.22)), g),
            _ => {}
        }
    }
    /// A voice an octave and a half below everyone else's, with breath in it.
    fn growl(&mut self, n: usize, pan: f32, g: f32) {
        self.babble(n, 58.0, 0.0, 420.0, 0.85, pan, g);
        self.babble(n, 87.0, 0.01, 300.0, 0.6, pan, g);
        // The rasp on top, or a small speaker has nothing of it.
        self.babble(n, 116.0, 0.01, 2200.0, 0.34, pan, g);
        self.play(Snd { pan, att: 0.05, lp: 380.0, ..snd(Wave::Noise, 200.0, 80.0, 0.14 * n as f32, 0.5) }, g);
    }
    /// Short voiced syllables that wander in pitch: speech without words.
    fn babble(&mut self, n: usize, f: f32, delay: f32, lp: f32, a: f32, pan: f32, g: f32) {
        let mut s = (self.clock * 977.0) as u32 | 1;
        let mut t = delay;
        for _ in 0..n {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let k = (s >> 16) as f32 / 65_536.0;
            let f = f * (0.8 + 0.7 * k);
            let len = 0.05 + 0.06 * ((s >> 8) as u8 as f32 / 255.0);
            self.play(Snd { delay: t, lp, pan, att: 0.012, ..snd(Wave::Saw, f, f * (0.8 + 0.4 * k), len * 1.5, a) }, g);
            t += len + 0.018;
        }
    }
    pub fn ui(&mut self, f: f32, g: f32) { self.play(snd(Wave::Tri, f, f * 1.2, 0.06, 0.22), g) }

    /// Generative backing: a kick and bass that gain hats and an arpeggio as
    /// the fight heats up. Sixteenths at 118 bpm.
    fn music(&mut self, dt: f32, g: f32) {
        self.seq_t -= dt;
        if self.seq_t > 0.0 { return }
        self.seq_t += 60.0 / 118.0 / 4.0;
        let s = self.step;
        self.step = self.step.wrapping_add(1);
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let bar = (s / 16) as usize;
        let root = 55.0 * [1.0, 1.0, 1.189, 0.891][bar / 2 % 4];
        let k = self.intensity;
        let i = s % 16;
        if i % 4 == 0 && k > 0.12 { self.play(snd(Sine, 120.0, 42.0, 0.16, 0.42), g) }
        if [0, 3, 6, 10, 12].contains(&i) {
            let f = root * if i == 10 { 1.498 } else { 1.0 };
            self.play(Snd { lp: 260.0 + 700.0 * k, ..snd(Saw, f, f, 0.2, 0.3) }, g);
        }
        if k > 0.35 && i % 2 == 1 { self.play(Snd { lp: 9000.0, ..snd(Noise, 900.0, 900.0, 0.03, 0.08) }, g) }
        if k > 0.55 && i % 8 == 4 { self.play(Snd { lp: 3000.0, ..snd(Noise, 500.0, 200.0, 0.11, 0.2) }, g) }
        if (self.seed >> 16) as f32 / 65_536.0 < 0.18 + k * 0.42 {
            let n = (self.seed >> 8) as usize;
            let f = root * 4.0 * SCALE[n % 5] * if n & 32 != 0 { 2.0 } else { 1.0 };
            let pan = if n & 64 != 0 { 0.5 } else { -0.5 };
            self.play(Snd { lp: 2400.0, pan, ..snd(Tri, f, f, 0.24, 0.10) }, g);
        }
        if i == 0 && bar % 2 == 0 {
            for (j, m) in [2.0, 2.378, 2.997].iter().enumerate() {
                self.play(Snd { att: 0.5, lp: 900.0, pan: j as f32 - 1.0, ..snd(Saw, root * m, root * m, 3.6, 0.05) }, g);
            }
        }
    }

    /// Fills `out` with interleaved stereo frames for `dt` seconds.
    pub fn render(&mut self, out: &mut [i16], dt: f32, music: f32) -> usize {
        self.clock += dt;
        if self.playing && music > 0.0 { self.music(dt, music) }
        let want = dt * RATE as f32 + self.frac;
        let n = (want as usize).min(out.len() / 2);
        self.frac = (want - n as f32).clamp(0.0, 1.0);
        let any = self.v.iter().any(|v| v.on);
        self.idle = if any { 0.0 } else { self.idle + dt };
        // Trail a little silence so the stream fades instead of clicking.
        if self.idle > 0.12 { return 0 }
        let mut buf = [0.0f32; MAX_FRAMES * 2];
        for v in self.v.iter_mut().filter(|v| v.on) {
            for i in 0..n {
                if v.delay > 0 { v.delay -= 1; continue }
                v.f += (v.f1 - v.f) * v.sweep;
                v.ph += v.f;
                if v.ph >= 1.0 { v.ph -= v.ph.floor() }
                let s = match v.wave {
                    // Parabolic sine: close enough by ear and much cheaper.
                    Wave::Sine => { let x = v.ph * 2.0 - 1.0; 4.0 * x * (1.0 - x.abs()) }
                    Wave::Tri => 1.0 - 4.0 * (v.ph - 0.5).abs(),
                    Wave::Saw => v.ph * 2.0 - 1.0,
                    Wave::Square => if v.ph < 0.5 { 1.0 } else { -1.0 },
                    Wave::Noise => { v.n ^= v.n << 13; v.n ^= v.n >> 17; v.n ^= v.n << 5; v.n as i32 as f32 / 2_147_483_648.0 }
                };
                v.lp += (s - v.lp) * v.lp_k;
                v.att = (v.att + v.att_k).min(1.0);
                v.env *= v.dec;
                let a = v.lp * v.env * v.att * v.amp;
                buf[i * 2] += a * v.l;
                buf[i * 2 + 1] += a * v.r;
            }
            if v.env < 0.006 { v.on = false }
        }
        for i in 0..n {
            for c in 0..2 {
                let x = buf[i * 2 + c] * 0.62;
                self.dc[c] += (x - self.dc[c]) * 0.0015;
                let x = x - self.dc[c];
                out[i * 2 + c] = ((x / (1.0 + x.abs()) * 1.25).clamp(-1.0, 1.0) * 32_000.0) as i16;
            }
        }
        n
    }
}
