// Small math kit: 2D vectors, a deterministic RNG and column-major 4x4 matrices.
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}
pub const fn v2(x: f32, y: f32) -> V2 {
    V2 { x, y }
}
impl Add for V2 { type Output = V2; fn add(self, o: V2) -> V2 { v2(self.x + o.x, self.y + o.y) } }
impl Sub for V2 { type Output = V2; fn sub(self, o: V2) -> V2 { v2(self.x - o.x, self.y - o.y) } }
impl Mul<f32> for V2 { type Output = V2; fn mul(self, k: f32) -> V2 { v2(self.x * k, self.y * k) } }
impl Neg for V2 { type Output = V2; fn neg(self) -> V2 { v2(-self.x, -self.y) } }
impl AddAssign for V2 { fn add_assign(&mut self, o: V2) { self.x += o.x; self.y += o.y; } }
impl SubAssign for V2 { fn sub_assign(&mut self, o: V2) { self.x -= o.x; self.y -= o.y; } }
impl V2 {
    pub const ZERO: V2 = v2(0.0, 0.0);
    pub fn dot(self, o: V2) -> f32 { self.x * o.x + self.y * o.y }
    pub fn len2(self) -> f32 { self.dot(self) }
    pub fn len(self) -> f32 { self.len2().sqrt() }
    pub fn norm(self) -> V2 {
        let d = self.len();
        if d > 1e-5 { self * (1.0 / d) } else { V2::ZERO }
    }
    pub fn perp(self) -> V2 { v2(-self.y, self.x) }
    pub fn rot(self, a: f32) -> V2 {
        let (s, c) = a.sin_cos();
        v2(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn lerp(self, o: V2, t: f32) -> V2 { self + (o - self) * t }
    pub fn clamp_len(self, m: f32) -> V2 {
        let d = self.len();
        if d > m { self * (m / d) } else { self }
    }
    pub fn angle(self) -> f32 { self.y.atan2(self.x) }
    pub fn ok(self) -> bool { self.x.is_finite() && self.y.is_finite() }
}
pub fn from_angle(a: f32) -> V2 {
    let (s, c) = a.sin_cos();
    v2(c, s)
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Frame-rate independent decay factor for a rate in 1/s.
pub fn decay(rate: f32, dt: f32) -> f32 { (-rate * dt).exp() }
pub fn wrap_angle(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    a %= TAU;
    if a > PI { a -= TAU } else if a < -PI { a += TAU }
    a
}

#[derive(Clone, Copy)]
pub struct Rng(pub u64);
impl Rng {
    pub const fn new(seed: u64) -> Rng { Rng(seed ^ 0x9e37_79b9_7f4a_7c15) }
    pub fn next(&mut self) -> u32 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as u32
    }
    pub fn f(&mut self) -> f32 { (self.next() >> 8) as f32 / 16_777_216.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    pub fn below(&mut self, n: usize) -> usize { if n == 0 { 0 } else { self.next() as usize % n } }
    pub fn dir(&mut self) -> V2 { from_angle(self.range(0.0, std::f32::consts::TAU)) }
}

pub type M4 = [f32; 16];
pub fn mul4(a: &M4, b: &M4) -> M4 {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for i in 0..4 {
            r[c * 4 + i] = a[i] * b[c * 4] + a[4 + i] * b[c * 4 + 1] + a[8 + i] * b[c * 4 + 2] + a[12 + i] * b[c * 4 + 3];
        }
    }
    r
}
pub fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm3(a: [f32; 3]) -> [f32; 3] {
    let d = dot3(a, a).sqrt().max(1e-6);
    [a[0] / d, a[1] / d, a[2] / d]
}
