// Turns raw host input into gestures. The left thumb is a stick, the right one
// pushes toward a target and the gun runs for as long as it stays there. In the
// lab a quick flick throws a disc. All else is a button, see `touch.rs`.
use crate::math::*;
use crate::tune::*;

pub const K_W: u64 = 1 << 0;
pub const K_A: u64 = 1 << 1;
pub const K_S: u64 = 1 << 2;
pub const K_D: u64 = 1 << 3;
pub const K_SPACE: u64 = 1 << 4;
pub const K_SHIFT: u64 = 1 << 5;
pub const K_E: u64 = 1 << 7;
pub const K_Q: u64 = 1 << 8;
pub const K_F: u64 = 1 << 9;
pub const K_R: u64 = 1 << 10;
pub const K_I: u64 = 1 << 14;
pub const K_TAB: u64 = 1 << 15;
pub const K_UP: u64 = 1 << 16;
pub const K_DOWN: u64 = 1 << 17;
pub const K_LEFT: u64 = 1 << 18;
pub const K_RIGHT: u64 = 1 << 19;
pub const K_ENTER: u64 = 1 << 20;
pub const K_ESC: u64 = 1 << 21;
pub const K_1: u64 = 1 << 22;
pub const K_2: u64 = 1 << 23;
pub const K_3: u64 = 1 << 24;
pub const K_4: u64 = 1 << 25;
pub const K_5: u64 = 1 << 26;
pub const K_6: u64 = 1 << 27;
pub const K_7: u64 = 1 << 28;
pub const K_8: u64 = 1 << 29;
pub const K_9: u64 = 1 << 30;
pub const K_0: u64 = 1 << 31;
pub const K_X: u64 = 1 << 32;
pub const K_Z: u64 = 1 << (32 + 1);
pub const K_TICK: u64 = 1 << (32 + 22); // the key left of 1
pub const K_H: u64 = 1 << (32 + 3);
pub const K_N: u64 = 1 << (32 + 5);
pub const K_C: u64 = 1 << 11;
pub const K_G: u64 = 1 << 12;
pub const K_B: u64 = 1 << 13;
pub const K_V: u64 = 1 << (32 + 2);
pub const K_M: u64 = 1 << (32 + 4);
pub const K_K: u64 = 1 << (32 + 6);
pub const K_L: u64 = 1 << (32 + 7);
pub const K_BRACKET: u64 = 1 << (32 + 11); // Å on a Nordic keyboard
pub const K_J: u64 = 1 << (32 + 16);
pub const K_T: u64 = 1 << (32 + 18);
pub const K_SLASH: u64 = 1 << (32 + 19); // - on a Nordic keyboard
pub const K_DOT: u64 = 1 << (32 + 20);
// Ö and Ä. The Iris player never sends these two, our own preview page does.
pub const K_SEMI: u64 = 1 << (32 + 30);
pub const K_QUOTE: u64 = 1 << (32 + 31);
pub const K_P: u64 = 1 << (32 + 17);

pub const F_TOUCH: u32 = 2;
pub const F_ACTIVE: u32 = 4;
pub const F_SKIP: u32 = 256;
pub const F_POINTS: u32 = 65536;
/// Set by the preview page: the host delivers Ö and Ä.
pub const F_WIDE_KEYS: u32 = 1 << 30;
/// Set by the scripts: the game plays itself, as it does behind the title.
pub const F_BOT: u32 = 1 << 29;

#[derive(Clone, Copy, Default)]
pub struct Touch { pub id: u16, pub flags: u16, pub x: f32, pub y: f32 }

#[derive(Clone, Copy, Default)]
pub struct Raw {
    pub w: f32, pub h: f32, pub dpr: f32, pub flags: u32, pub keys: u64, pub pressed: u64,
    pub dx: f32, pub dy: f32, pub mx: f32, pub my: f32, pub wheel: f32, pub btn: u32, pub btn_p: u32,
    pub tmx: f32, pub tmy: f32, pub touches: [Touch; 10], pub nt: usize,
}
fn fin(x: f32) -> f32 { if x.is_finite() { x } else { 0.0 } }
impl Raw {
    pub fn read(i: &[u32; 32], t: &[u32; 32]) -> Raw {
        let f = |k: usize| fin(f32::from_bits(i[k]));
        let mut r = Raw {
            w: (i[0] as f32).max(1.0), h: (i[1] as f32).max(1.0), dpr: f(2), flags: i[3],
            keys: i[4] as u64 | (i[5] as u64) << 32, pressed: i[6] as u64 | (i[7] as u64) << 32,
            dx: f(8), dy: f(9), mx: f(10), my: f(11), wheel: f(12), btn: i[13] & 7, btn_p: (i[13] >> 8) & 7,
            tmx: f(14), tmy: f(15), ..Raw::default()
        };
        if r.flags & F_POINTS != 0 {
            r.nt = (t[0] as usize).min(10);
            for k in 0..r.nt {
                let a = 1 + k * 3;
                r.touches[k] = Touch { id: t[a] as u16, flags: (t[a] >> 16) as u16, x: fin(f32::from_bits(t[a + 1])), y: fin(f32::from_bits(t[a + 2])) };
            }
        }
        r
    }
    pub fn held(&self, k: u64) -> bool { self.keys & k != 0 }
    pub fn hit(&self, k: u64) -> bool { self.pressed & k != 0 }
}

/// Gestures in screen space. `game.rs` maps them into the world.
#[derive(Clone, Copy, Default)]
pub struct Gesture {
    pub mv: V2,
    pub gun: Option<V2>,
    pub flick: Option<(V2, f32)>, // direction and power
    pub tap: Option<V2>,
}

const RING: usize = 10;
#[derive(Clone, Copy)]
struct Finger {
    on: bool, id: u16, start: V2, pos: V2, age: f32, far: f32, gun: bool,
    ring: [(f32, V2); RING],
}
const F0: Finger = Finger { on: false, id: 0, start: V2::ZERO, pos: V2::ZERO, age: 0.0, far: 0.0, gun: false, ring: [(0.0, V2::ZERO); RING] };
impl Finger {
    fn begin(id: u16, p: V2) -> Finger { Finger { on: true, id, start: p, pos: p, ring: [(0.0, p); RING], ..F0 } }
    fn track(&mut self, p: V2, dt: f32) {
        self.age += dt;
        self.pos = p;
        self.far = self.far.max((p - self.start).len());
        self.ring.copy_within(0..RING - 1, 1);
        self.ring[0] = (self.age, p);
    }
    /// Pixels per second over the last ~45 ms of samples.
    fn vel(&self) -> V2 {
        let (t0, p0) = self.ring[0];
        for &(t, p) in &self.ring[1..] {
            if t0 - t >= 0.045 || t == 0.0 {
                let dt = t0 - t;
                return if dt > 1e-4 { (p0 - p) * (1.0 / dt) } else { V2::ZERO };
            }
        }
        V2::ZERO
    }
}

pub struct Gestures {
    mv: Finger,
    aim: Finger,
    look: V2,
    look_idle: f32,
    pub swap: bool,
}
impl Gestures {
    pub const fn new() -> Gestures { Gestures { mv: F0, aim: F0, look: V2::ZERO, look_idle: 0.0, swap: false } }
    pub fn reset(&mut self) {
        self.mv = F0;
        self.aim = F0;
        self.look = V2::ZERO;
    }
    pub fn stick(&self) -> Option<(V2, V2)> { if self.mv.on { Some((self.mv.start, self.mv.pos)) } else { None } }

    fn aim_step(f: &mut Finger, ended: bool, tune: &Tune, g: &mut Gesture) {
        let v = f.vel();
        let speed = v.len();
        let need = tune[FLICK_SPEED];
        let off = f.pos - f.start;
        if ended {
            if f.age < 0.32 && f.far >= tune[FLICK_TRAVEL] && speed >= need * 0.6 {
                g.flick = Some((v.norm(), lerp(0.82, 1.22, ((speed - need) / (need * 4.0)).clamp(0.0, 1.0))));
            } else if f.age < 0.26 && f.far < 14.0 { g.tap = Some(f.pos) }
            return;
        }
        // A fast young finger may be a flick, so the gun waits a moment for it.
        if f.far >= 13.0 && (f.gun || speed < need || f.age > 0.13) {
            f.gun = true;
            // The base follows the thumb, so turning around takes a short move.
            let r = 42.0;
            if off.len() > r { f.start = f.pos - off.norm() * r }
            if off.len() > 7.0 { g.gun = Some(off.norm()) }
        }
    }

    pub fn step(&mut self, raw: &Raw, dt: f32, tune: &Tune) -> Gesture {
        let mut g = Gesture::default();
        if raw.flags & F_POINTS == 0 {
            self.mv.on = false;
            if raw.flags & F_TOUCH != 0 { self.look_drag(raw, dt, &mut g) }
            self.aim.on = false;
            return g;
        }
        let (mut saw_m, mut saw_a) = (false, false);
        for t in raw.touches[..raw.nt].iter() {
            let p = v2(t.x, t.y);
            let ended = t.flags & 2 != 0;
            if t.flags & 1 != 0 {
                let left = (p.x < raw.w * 0.5) != self.swap;
                if left {
                    if !self.mv.on { self.mv = Finger::begin(t.id, p) }
                } else if !self.aim.on { self.aim = Finger::begin(t.id, p) }
            }
            if self.mv.on && self.mv.id == t.id {
                saw_m = true;
                self.mv.track(p, dt);
                if ended {
                    self.mv.on = false;
                }
            } else if self.aim.on && self.aim.id == t.id {
                saw_a = true;
                self.aim.track(p, dt);
                Self::aim_step(&mut self.aim, ended, tune, &mut g);
                if ended { self.aim.on = false }
            }
        }
        // The host ends every touch on pause or focus loss.
        if !saw_m { self.mv.on = false }
        if !saw_a { self.aim.on = false }
        if self.mv.on {
            let r = tune[STICK_RADIUS];
            let d = self.mv.pos - self.mv.start;
            // The base follows a thumb that slides past the rim.
            if d.len() > r { self.mv.start = self.mv.pos - d.norm() * r }
            let l = d.len() / r;
            if l > 0.14 { g.mv = d.norm() * ((l - 0.14) / 0.72).min(1.0) }
        }
        g
    }

    /// Older touch hosts keep the manifest controls and send look deltas.
    /// Dragging there turns the gun, which runs until the drag has rested.
    fn look_drag(&mut self, raw: &Raw, dt: f32, g: &mut Gesture) {
        let d = v2(raw.dx, raw.dy);
        if d.len2() > 0.0 { self.look = (self.look + d).clamp_len(42.0); self.look_idle = 0.0 } else { self.look_idle += dt }
        if self.look_idle > 0.3 { self.look = V2::ZERO }
        if self.look.len() > 13.0 { g.gun = Some(self.look.norm()) }
    }
}
