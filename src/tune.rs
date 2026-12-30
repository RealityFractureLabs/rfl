// Every number that shapes how the game feels. The in-game lab edits this
// table live, the save file stores it, and the simulation reads nothing else.
pub struct TuneDef {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub step: f32,
    /// Changes the difficulty or the simulation. Runs with an edited physics
    /// value are marked as lab runs and never set a record.
    pub physics: bool,
}
const fn p(name: &'static str, min: f32, max: f32, def: f32, step: f32) -> TuneDef {
    TuneDef { name, min, max, def, step, physics: true }
}
const fn f(name: &'static str, min: f32, max: f32, def: f32, step: f32) -> TuneDef {
    TuneDef { name, min, max, def, step, physics: false }
}

pub const DISC_SPEED: usize = 0;
pub const DISC_DRAG: usize = 1;
pub const RESTITUTION: usize = 2;
pub const BANK_HEAT: usize = 3;
pub const GRAVITY: usize = 4;
pub const LOB_TIME: usize = 5;
pub const BLAST_RADIUS: usize = 6;
pub const KNOCKBACK: usize = 7;
pub const SLAM: usize = 8;
pub const MOVE_SPEED: usize = 9;
pub const MOVE_ACCEL: usize = 10;
pub const DASH_SPEED: usize = 11;
pub const ENEMY_SPEED: usize = 12;
pub const TIME_SCALE: usize = 13;
pub const FLICK_SPEED: usize = 14;
pub const FLICK_TRAVEL: usize = 15;
pub const HOLD_MS: usize = 16;
pub const AIM_ASSIST: usize = 17;
pub const STICK_RADIUS: usize = 18;
pub const SHAKE: usize = 19;
pub const HITSTOP: usize = 20;
pub const CAM_TILT: usize = 21;
pub const CAM_ZOOM: usize = 22;
pub const PARTICLES: usize = 23;
pub const FLOOR_LIGHT: usize = 24;
pub const SFX: usize = 25;
pub const MUSIC: usize = 26;
pub const JUMP: usize = 27;
pub const GUN_RATE: usize = 28;
pub const RECOIL: usize = 29;
pub const COUNT: usize = 30;

pub const DEFS: [TuneDef; COUNT] = [
    p("Disc speed", 8.0, 44.0, 28.0, 1.0),
    p("Disc drag", 0.0, 2.0, 0.22, 0.02),
    p("Ricochet bounce", 0.4, 1.2, 0.96, 0.02),
    p("Heat per bank", 0.0, 1.5, 0.45, 0.05),
    p("Gravity", 4.0, 60.0, 34.0, 1.0),
    p("Bomb flight time", 0.3, 1.6, 0.72, 0.04),
    p("Blast radius", 1.0, 6.0, 2.7, 0.1),
    p("Knockback", 0.0, 3.0, 1.0, 0.05),
    p("Slam damage", 0.0, 3.0, 1.0, 0.05),
    p("Move speed", 3.0, 14.0, 5.8, 0.2),
    p("Move grip", 3.0, 40.0, 17.0, 1.0),
    p("Dash speed", 8.0, 40.0, 19.0, 1.0),
    p("Enemy speed", 0.2, 2.0, 1.0, 0.05),
    p("Time scale", 0.2, 1.6, 1.0, 0.05),
    f("Flick speed needed", 120.0, 1400.0, 380.0, 20.0),
    f("Flick travel", 8.0, 80.0, 24.0, 2.0),
    f("Hold for bomb (ms)", 80.0, 500.0, 220.0, 10.0),
    f("Aim assist (deg)", 0.0, 25.0, 7.0, 1.0),
    f("Stick radius", 24.0, 110.0, 54.0, 2.0),
    f("Screen shake", 0.0, 2.0, 1.0, 0.1),
    f("Hit stop", 0.0, 2.0, 1.0, 0.1),
    f("Camera tilt (deg)", 2.0, 55.0, 16.0, 1.0),
    f("Camera zoom", 0.8, 1.6, 1.0, 0.05),
    f("Particles", 0.0, 1.0, 1.0, 0.1),
    f("Floor light", 0.0, 1.0, 1.0, 1.0),
    f("Sound", 0.0, 1.0, 0.8, 0.1),
    f("Music", 0.0, 1.0, 0.4, 0.1),
    p("Jump strength", 5.0, 16.0, 9.0, 0.5),
    p("Rounds a second", 3.0, 20.0, 10.0, 1.0),
    p("Recoil", 0.0, 2.5, 1.0, 0.05),
];

pub struct Preset {
    pub name: &'static str,
    pub set: &'static [(usize, f32)],
}
pub const PRESETS: [Preset; 4] = [
    Preset { name: "Standard", set: &[] },
    Preset { name: "Pinball", set: &[(DISC_SPEED, 32.0), (DISC_DRAG, 0.0), (RESTITUTION, 1.06), (KNOCKBACK, 1.5), (SLAM, 1.4)] },
    Preset { name: "Heavy", set: &[(DISC_SPEED, 17.0), (DISC_DRAG, 0.7), (RESTITUTION, 0.72), (KNOCKBACK, 2.2), (SLAM, 2.0), (MOVE_ACCEL, 8.0), (GRAVITY, 52.0)] },
    Preset { name: "Moon", set: &[(GRAVITY, 7.0), (LOB_TIME, 1.3), (MOVE_ACCEL, 5.0), (KNOCKBACK, 1.7), (BLAST_RADIUS, 3.6), (DISC_DRAG, 0.05)] },
];

#[derive(Clone, Copy)]
pub struct Tune(pub [f32; COUNT]);
impl Tune {
    pub const fn new() -> Tune {
        let mut v = [0.0; COUNT];
        let mut i = 0;
        while i < COUNT {
            v[i] = DEFS[i].def;
            i += 1;
        }
        Tune(v)
    }
    pub fn set(&mut self, i: usize, v: f32) {
        let d = &DEFS[i];
        if !v.is_finite() { return }
        let snapped = d.min + ((v - d.min) / d.step).round() * d.step;
        self.0[i] = snapped.clamp(d.min, d.max);
    }
    /// Presets replace the physics values and leave feel settings alone.
    pub fn preset(&mut self, n: usize) {
        for i in 0..COUNT {
            if DEFS[i].physics { self.0[i] = DEFS[i].def }
        }
        for &(i, v) in PRESETS[n].set { self.0[i] = v }
    }
    pub fn physics_edited(&self) -> bool {
        (0..COUNT).any(|i| DEFS[i].physics && (self.0[i] - DEFS[i].def).abs() > DEFS[i].step * 0.25)
    }
}
impl std::ops::Index<usize> for Tune {
    type Output = f32;
    fn index(&self, i: usize) -> &f32 { &self.0[i] }
}
