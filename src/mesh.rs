// Procedural meshes. Everything is built once at start from a few convex
// primitives; vertex colours are near-white so the draw tint picks the hue.
use crate::math::*;

pub const VW: usize = 9; // words per vertex
pub type P3 = [f32; 3];

pub fn rgba(rgb: u32, a: f32) -> u32 {
    let (r, g, b) = (rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255);
    ((a.clamp(0.0, 1.0) * 255.0) as u32) << 24 | b << 16 | g << 8 | r
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| lerp((a >> s & 255) as f32, (b >> s & 255) as f32, t.clamp(0.0, 1.0)) as u32;
    f(16) << 16 | f(8) << 8 | f(0)
}

pub const CAP: usize = 9600;
pub struct Meshes { pub v: [u32; CAP * VW], pub n: usize, pub table: [(u32, u32, u32); 64], pub count: usize, open: usize }
impl Meshes {
    fn vert(&mut self, p: P3, n: P3, c: u32) {
        if self.n >= CAP { return }
        let o = self.n * VW;
        for i in 0..3 { self.v[o + i] = p[i].to_bits(); self.v[o + 3 + i] = n[i].to_bits(); }
        self.v[o + 6] = 0;
        self.v[o + 7] = 0;
        self.v[o + 8] = c;
        self.n += 1;
    }
    /// Triangle of a convex part, wound to face away from `inside`.
    fn tri(&mut self, a: P3, b: P3, c: P3, inside: P3, col: u32) {
        let s = |p: P3, q: P3| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        let n = norm3(cross3(s(b, a), s(c, a)));
        if dot3(n, s(a, inside)) >= 0.0 { for p in [a, b, c] { self.vert(p, n, col) } }
        else { let n = [-n[0], -n[1], -n[2]]; for p in [a, c, b] { self.vert(p, n, col) } }
    }
    fn quad(&mut self, q: [P3; 4], inside: P3, col: u32) {
        self.tri(q[0], q[1], q[2], inside, col);
        self.tri(q[0], q[2], q[3], inside, col);
    }
    /// Box given its centre and half size, turned by `yaw` about its centre.
    pub fn block(&mut self, c: P3, h: P3, yaw: f32, side: f32, top: f32) {
        let f = from_angle(yaw);
        let at = |x: f32, y: f32, z: f32| [c[0] + x * h[0] * f.x - z * h[2] * f.y, c[1] + y * h[1], c[2] + x * h[0] * f.y + z * h[2] * f.x];
        let (s, t) = (grey(side), grey(top));
        for k in [-1.0, 1.0] {
            self.quad([at(k, -1.0, -1.0), at(k, 1.0, -1.0), at(k, 1.0, 1.0), at(k, -1.0, 1.0)], c, s);
            self.quad([at(-1.0, -1.0, k), at(-1.0, 1.0, k), at(1.0, 1.0, k), at(1.0, -1.0, k)], c, s);
        }
        self.quad([at(-1.0, 1.0, -1.0), at(1.0, 1.0, -1.0), at(1.0, 1.0, 1.0), at(-1.0, 1.0, 1.0)], c, t);
    }
    /// Frustum about the vertical axis through (cx, cz), open at the bottom.
    pub fn frustum(&mut self, n: usize, cx: f32, cz: f32, r0: f32, r1: f32, y0: f32, y1: f32, turn: f32, side: f32, top: f32) {
        let c = [cx, (y0 + y1) * 0.5, cz];
        let at = |i: usize, r: f32, y: f32| { let a = from_angle(turn + i as f32 / n as f32 * std::f32::consts::TAU) * r; [cx + a.x, y, cz + a.y] };
        for i in 0..n {
            if r1 > 0.001 {
                self.quad([at(i, r0, y0), at(i + 1, r0, y0), at(i + 1, r1, y1), at(i, r1, y1)], c, grey(side));
                self.tri([cx, y1, cz], at(i, r1, y1), at(i + 1, r1, y1), c, grey(top));
            } else {
                self.tri(at(i, r0, y0), at(i + 1, r0, y0), [cx, y1, cz], c, grey(side));
            }
        }
    }
    pub fn ball(&mut self, c: P3, r: f32, n: usize, rings: usize, k: f32) {
        let at = |i: usize, j: usize| {
            let a = from_angle(i as f32 / n as f32 * std::f32::consts::TAU);
            let (s, co) = (j as f32 / rings as f32 * std::f32::consts::PI).sin_cos();
            [c[0] + a.x * s * r, c[1] + co * r, c[2] + a.y * s * r]
        };
        for j in 0..rings { for i in 0..n {
            if j == 0 { self.tri(at(i, 0), at(i, 1), at(i + 1, 1), c, grey(k)) }
            else if j + 1 == rings { self.tri(at(i, j), at(i + 1, j), at(i, rings), c, grey(k)) }
            else { self.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], c, grey(k)) }
        } }
    }
    /// Flat ring facing up.
    pub fn ring(&mut self, n: usize, r0: f32, r1: f32, y: f32, k: f32) {
        for i in 0..n {
            let (a, b) = (from_angle(i as f32 / n as f32 * 6.28319), from_angle((i + 1) as f32 / n as f32 * 6.28319));
            self.quad([[a.x * r0, y, a.y * r0], [a.x * r1, y, a.y * r1], [b.x * r1, y, b.y * r1], [b.x * r0, y, b.y * r0]], [0.0, y - 1.0, 0.0], grey(k));
        }
    }
    pub fn end(&mut self, id: u32) {
        self.table[self.count] = (id, self.open as u32, (self.n - self.open) as u32);
        self.count += 1;
        self.open = self.n;
    }
}
fn grey(k: f32) -> u32 {
    let v = (k.clamp(0.0, 1.0) * 255.0) as u32;
    0xff00_0000 | v << 16 | v << 8 | v
}

pub const FLOOR: u32 = 1;
pub const FX: u32 = 2;
pub const CUBE: u32 = 10;
pub const CYL: u32 = 11;
pub const PUCK: u32 = 12;
pub const BALL: u32 = 13;
pub const RING: u32 = 14;
pub const BODY: u32 = 64; // + kind
pub const GLOW: u32 = 96; // + kind
pub const PLATE: u32 = 44;
pub const PLAYER: u32 = 45;
pub const PLAYER_GLOW: u32 = 46;
pub const HEART: u32 = 48;
pub const CRATE: u32 = 49;
pub const GATE: u32 = 50;
pub const KIT: u32 = 51;
pub const CROSS: u32 = 52;

pub fn build(m: &mut Meshes) {
    use crate::sim::*;
    m.block([0.0, 0.5, 0.0], [1.0, 0.5, 1.0], 0.0, 0.72, 1.0); m.end(CUBE);
    m.frustum(20, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.72, 1.0); m.end(CYL);
    m.frustum(16, 0.0, 0.0, 1.0, 0.72, 0.0, 1.0, 0.0, 0.8, 1.0); m.end(PUCK);
    m.ball([0.0; 3], 1.0, 8, 5, 1.0); m.end(BALL);
    m.ring(24, 0.86, 1.0, 0.0, 1.0); m.end(RING);
    m.block([0.0, 0.5, 0.0], [1.0, 0.5, 1.0], 0.0, 0.7, 0.9);
    m.block([0.0, 0.53, 0.0], [1.06, 0.5, 0.2], 0.0, 0.95, 1.0);
    m.block([0.0, 0.53, 0.0], [0.2, 0.5, 1.06], 0.0, 0.95, 1.0); m.end(CRATE);

    // Bodies face +x.
    m.frustum(6, 0.0, 0.0, 0.46, 0.30, 0.08, 0.52, 0.0, 0.7, 0.95);
    m.block([0.32, 0.3, 0.2], [0.2, 0.07, 0.07], 0.5, 0.9, 1.0);
    m.block([0.32, 0.3, -0.2], [0.2, 0.07, 0.07], -0.5, 0.9, 1.0); m.end(BODY + DRIFTER as u32);
    m.block([0.22, 0.5, 0.0], [0.13, 0.05, 0.17], 0.0, 1.0, 1.0); m.end(GLOW + DRIFTER as u32);

    m.frustum(5, 0.0, 0.0, 0.5, 0.22, 0.08, 0.72, 0.3, 0.68, 0.9);
    m.block([0.34, 0.55, 0.0], [0.28, 0.1, 0.1], 0.0, 0.85, 1.0); m.end(BODY + SPITTER as u32);
    m.ball([0.0, 0.86, 0.0], 0.2, 7, 4, 1.0); m.end(GLOW + SPITTER as u32);

    m.block([-0.1, 0.4, 0.0], [0.5, 0.3, 0.38], 0.0, 0.66, 0.85);
    m.block([0.48, 0.38, 0.0], [0.12, 0.32, 0.56], 0.0, 0.9, 1.0);
    m.frustum(4, 0.66, 0.0, 0.2, 0.0, 0.3, 0.62, 0.0, 1.0, 1.0); m.end(BODY + CHARGER as u32);
    m.block([-0.1, 0.72, 0.16], [0.36, 0.03, 0.06], 0.0, 1.0, 1.0);
    m.block([-0.1, 0.72, -0.16], [0.36, 0.03, 0.06], 0.0, 1.0, 1.0); m.end(GLOW + CHARGER as u32);

    for k in 0..3 { let a = from_angle(k as f32 * 2.0944) * 0.3; m.ball([a.x, 0.38, a.y], 0.33, 7, 4, 0.82); }
    m.end(BODY + SPLITTER as u32);
    m.ball([0.0, 0.62, 0.0], 0.17, 6, 4, 1.0); m.end(GLOW + SPLITTER as u32);

    m.frustum(8, -0.08, 0.0, 0.55, 0.38, 0.08, 0.74, 0.39, 0.62, 0.85); m.end(BODY + WARDEN as u32);
    for k in -2..=2i32 {
        let a = k as f32 * 0.42;
        let p = from_angle(a) * 0.74;
        m.block([p.x, 0.56, p.y], [0.06, 0.48, 0.16], a, 0.85, 1.0);
    }
    m.end(GLOW + WARDEN as u32);

    m.frustum(8, 0.0, 0.0, 0.6, 0.46, 0.05, 0.42, 0.0, 0.66, 0.85);
    m.frustum(8, 0.06, 0.0, 0.27, 0.23, 0.42, 1.0, 0.0, 0.8, 0.3); m.end(BODY + MORTAR as u32);
    m.ring(12, 0.32, 0.42, 0.44, 1.0); m.end(GLOW + MORTAR as u32);

    m.frustum(4, 0.0, 0.0, 0.34, 0.0, 0.2, 0.62, 0.0, 0.85, 1.0);
    m.block([0.0, 0.14, 0.0], [0.2, 0.07, 0.2], 0.785, 0.6, 0.8); m.end(BODY + MITE as u32);
    m.block([0.14, 0.3, 0.0], [0.09, 0.05, 0.1], 0.0, 1.0, 1.0); m.end(GLOW + MITE as u32);

    m.frustum(12, 0.0, 0.0, 1.35, 1.1, 0.1, 0.7, 0.0, 0.55, 0.75);
    m.frustum(12, 0.0, 0.0, 0.9, 0.62, 0.7, 1.35, 0.26, 0.65, 0.85);
    for k in 0..6 { let a = k as f32 * 1.0472; let p = from_angle(a) * 1.18; m.block([p.x, 0.55, p.y], [0.2, 0.4, 0.13], a, 0.85, 1.0); }
    m.end(BODY + BOSS as u32);
    m.ball([0.0, 1.5, 0.0], 0.46, 10, 6, 1.0);
    m.ring(18, 0.95, 1.05, 0.73, 1.0); m.end(GLOW + BOSS as u32);
    for k in 0..5 {
        // 0 to 0.92 rad, the arc `World::blocked` tests.
        let a = 0.09 + k as f32 * 0.185;
        let p = from_angle(a) * 1.72;
        m.block([p.x, 0.75, p.y], [0.08, 0.62, 0.17], a, 0.85, 1.0);
    }
    m.end(PLATE);

    m.frustum(14, 0.0, 0.0, 0.42, 0.34, 0.0, 0.22, 0.0, 0.6, 0.8);
    m.frustum(14, 0.0, 0.0, 0.26, 0.26, 0.22, 1.15, 0.0, 0.85, 1.0); m.end(BODY + DUMMY as u32);
    m.frustum(14, 0.0, 0.0, 0.29, 0.29, 0.66, 0.82, 0.0, 1.0, 1.0); m.end(GLOW + DUMMY as u32);

// The player from the hips up; `person` in render.rs adds the limbs.
    m.block([-0.01, 0.1, 0.0], [0.12, 0.11, 0.17], 0.0, 0.35, 0.42);
    m.block([0.0, 0.36, 0.0], [0.14, 0.17, 0.22], 0.0, 0.5, 0.6);
    m.block([0.0, 0.5, 0.29], [0.12, 0.08, 0.1], 0.0, 0.8, 0.95);
    m.block([0.0, 0.5, -0.29], [0.12, 0.08, 0.1], 0.0, 0.8, 0.95);
    m.block([-0.23, 0.36, 0.0], [0.1, 0.16, 0.15], 0.0, 0.28, 0.36);
    m.block([0.02, 0.58, 0.0], [0.06, 0.05, 0.06], 0.0, 0.4, 0.4); m.end(PLAYER);
    // Visor, and a lamp on the pack.
    m.block([0.17, 0.75, 0.0], [0.05, 0.05, 0.13], 0.0, 1.0, 1.0);
    m.block([-0.33, 0.44, 0.0], [0.02, 0.05, 0.1], 0.0, 1.0, 1.0); m.end(PLAYER_GLOW);

    // Engineer: hard hat, pack and a tool. Guard: broad plates and a beret.
    m.frustum(8, 0.0, 0.0, 0.36, 0.26, 0.06, 0.5, 0.0, 0.7, 0.9);
    m.block([-0.3, 0.34, 0.0], [0.14, 0.2, 0.2], 0.0, 0.55, 0.7);
    m.block([0.36, 0.3, 0.16], [0.18, 0.04, 0.04], 0.0, 0.8, 0.9); m.end(BODY + ENGINEER as u32);
    m.frustum(10, 0.0, 0.0, 0.3, 0.16, 0.5, 0.68, 0.0, 0.9, 1.0);
    m.block([0.22, 0.54, 0.0], [0.16, 0.025, 0.14], 0.0, 1.0, 1.0); m.end(GLOW + ENGINEER as u32);
    // Commando: a hooded helmet over wide shoulders, two slits for eyes.
    m.frustum(6, 0.0, 0.0, 0.5, 0.36, 0.05, 0.52, 0.52, 0.7, 0.9);
    m.block([-0.02, 0.5, 0.4], [0.2, 0.13, 0.15], 0.0, 1.0, 1.0);
    m.block([-0.02, 0.5, -0.4], [0.2, 0.13, 0.15], 0.0, 1.0, 1.0);
    m.frustum(8, -0.03, 0.0, 0.29, 0.13, 0.52, 0.96, 0.39, 0.85, 1.0);
    m.block([-0.38, 0.4, 0.0], [0.1, 0.26, 0.24], 0.0, 0.6, 0.8);
    m.block([0.46, 0.4, 0.17], [0.4, 0.07, 0.06], 0.0, 0.5, 0.7); m.end(BODY + GUARD as u32);
    m.block([0.2, 0.7, 0.085], [0.09, 0.03, 0.045], 0.35, 1.0, 1.0);
    m.block([0.2, 0.7, -0.085], [0.09, 0.03, 0.045], -0.35, 1.0, 1.0); m.end(GLOW + GUARD as u32);
    // Medic: a white coat, a bag and the cross on the cap.
    m.frustum(8, 0.0, 0.0, 0.4, 0.27, 0.06, 0.5, 0.0, 0.85, 1.0);
    m.frustum(10, 0.0, 0.0, 0.25, 0.22, 0.5, 0.68, 0.0, 0.95, 1.0);
    m.block([-0.24, 0.3, 0.26], [0.17, 0.14, 0.09], 0.0, 0.6, 0.8); m.end(BODY + MEDIC as u32);
    m.block([0.0, 0.7, 0.0], [0.19, 0.03, 0.065], 0.0, 1.0, 1.0);
    m.block([0.0, 0.705, 0.0], [0.065, 0.03, 0.19], 0.0, 1.0, 1.0); m.end(GLOW + MEDIC as u32);
    // Priest: a robe to the floor, a hood, and a ring of light.
    m.frustum(9, 0.0, 0.0, 0.52, 0.22, 0.02, 0.72, 0.0, 0.7, 0.9);
    m.frustum(8, -0.05, 0.0, 0.24, 0.05, 0.62, 1.05, 0.0, 0.85, 1.0);
    m.block([0.32, 0.5, 0.0], [0.05, 0.5, 0.05], 0.0, 0.9, 1.0); m.end(BODY + PRIEST as u32);
    m.ring(14, 0.3, 0.38, 1.02, 1.0);
    m.ball([0.32, 1.06, 0.0], 0.09, 6, 4, 1.0); m.end(GLOW + PRIEST as u32);
    // Hound: long and low, all shoulders and jaw.
    m.block([0.0, 0.36, 0.0], [0.44, 0.13, 0.17], 0.0, 0.75, 0.95);
    m.block([0.24, 0.42, 0.0], [0.2, 0.17, 0.24], 0.0, 0.85, 1.0);
    m.block([0.6, 0.42, 0.0], [0.2, 0.1, 0.12], 0.0, 0.8, 1.0);
    for (x, z) in [(0.3, 0.2), (0.3, -0.2), (-0.34, 0.17), (-0.34, -0.17)] { m.block([x, 0.14, z], [0.06, 0.15, 0.05], 0.0, 0.6, 0.7) }
    m.block([-0.6, 0.46, 0.0], [0.2, 0.035, 0.035], 0.0, 0.7, 0.9); m.end(BODY + HOUND as u32);
    m.block([0.66, 0.53, 0.075], [0.05, 0.03, 0.035], 0.0, 1.0, 1.0);
    m.block([0.66, 0.53, -0.075], [0.05, 0.03, 0.035], 0.0, 1.0, 1.0);
    for k in 0..4 { m.frustum(4, 0.3 - k as f32 * 0.22, 0.0, 0.07, 0.0, 0.5, 0.72, 0.0, 1.0, 1.0) }
    m.end(GLOW + HOUND as u32);
    // Imp: a ball with wings and horns that hangs in the air.
    m.ball([0.0, 0.8, 0.0], 0.27, 8, 5, 0.85);
    for k in [-1.0, 1.0] {
        m.block([-0.14, 0.95, 0.5 * k], [0.16, 0.025, 0.3], 0.5 * k, 0.7, 1.0);
        m.block([-0.3, 0.98, 0.82 * k], [0.09, 0.02, 0.17], 0.9 * k, 0.7, 1.0);
        m.frustum(4, 0.1, 0.16 * k, 0.07, 0.0, 0.98, 1.24, 0.0, 1.0, 1.0);
    }
    m.end(BODY + IMP as u32);
    m.ball([0.21, 0.86, 0.1], 0.065, 5, 4, 1.0);
    m.ball([0.21, 0.86, -0.1], 0.065, 5, 4, 1.0); m.end(GLOW + IMP as u32);
    // Demon: a hunched mass with horns and fists.
    m.frustum(7, -0.12, 0.0, 0.62, 0.44, 0.06, 0.8, 0.2, 0.6, 0.85);
    m.frustum(6, 0.22, 0.0, 0.3, 0.2, 0.62, 1.06, 0.0, 0.8, 1.0);
    for k in [-1.0, 1.0] {
        m.block([0.3, 0.42, 0.56 * k], [0.24, 0.2, 0.17], 0.2 * k, 0.75, 1.0);
        m.block([0.3, 1.02, 0.33 * k], [0.07, 0.07, 0.17], 0.0, 1.0, 1.0);
        m.frustum(5, 0.36, 0.5 * k, 0.09, 0.0, 0.98, 1.4, 0.0, 1.0, 1.0);
    }
    m.end(BODY + DEMON as u32);
    m.block([0.44, 0.9, 0.1], [0.07, 0.035, 0.05], 0.3, 1.0, 1.0);
    m.block([0.44, 0.9, -0.1], [0.07, 0.035, 0.05], -0.3, 1.0, 1.0);
    m.block([-0.2, 0.8, 0.0], [0.3, 0.03, 0.05], 0.4, 1.0, 1.0);
    m.block([-0.2, 0.8, 0.0], [0.22, 0.032, 0.04], -0.9, 1.0, 1.0); m.end(GLOW + DEMON as u32);
    // The mounted laser: three legs, a shield and a long barrel.
    for k in 0..3 { let a = 3.14 + (k as f32 - 1.0) * 1.7; let p = from_angle(a) * 0.36; m.block([p.x, 0.16, p.y], [0.32, 0.05, 0.07], a, 0.55, 0.75) }
    m.frustum(8, 0.0, 0.0, 0.24, 0.2, 0.1, 0.62, 0.0, 0.7, 0.9);
    m.block([0.1, 0.74, 0.0], [0.42, 0.14, 0.17], 0.0, 0.8, 1.0);
    m.block([0.3, 0.74, 0.0], [0.05, 0.3, 0.44], 0.0, 0.7, 0.95);
    m.block([0.85, 0.76, 0.0], [0.5, 0.06, 0.06], 0.0, 0.6, 0.8); m.end(BODY + TURRET as u32);
    for k in 0..3 { m.block([0.6 + k as f32 * 0.25, 0.76, 0.0], [0.05, 0.09, 0.09], 0.0, 1.0, 1.0) }
    m.ball([1.38, 0.76, 0.0], 0.1, 6, 4, 1.0); m.end(GLOW + TURRET as u32);
    // Portal frame: a ring of plates with four claws leaning over it.
    for k in 0..18 {
        let a = k as f32 * 0.349066 + 0.17;
        let p = from_angle(a) * 1.5;
        m.block([p.x, 0.1, p.y], [0.15, 0.1, 0.27], a, 0.55, if k % 2 == 0 { 0.8 } else { 0.95 });
    }
    for k in 0..4 {
        let a = k as f32 * 1.5708 + 0.785;
        let p = from_angle(a) * 1.74;
        m.block([p.x, 0.36, p.y], [0.16, 0.36, 0.16], a, 0.7, 1.0);
        m.block([p.x * 0.92, 0.78, p.y * 0.92], [0.26, 0.09, 0.1], a, 0.8, 1.0);
    }
    m.end(GATE);

    m.ball([0.0, 0.0, 0.17], 0.24, 7, 5, 1.0);
    m.ball([0.0, 0.0, -0.17], 0.24, 7, 5, 1.0);
    m.block([0.0, -0.14, 0.0], [0.2, 0.2, 0.2], 0.785, 1.0, 1.0); m.end(HEART);
    // A white case with a cross.
    m.block([0.0, 0.0, 0.0], [0.34, 0.2, 0.24], 0.0, 0.8, 1.0); m.end(KIT);
    m.block([0.0, 0.21, 0.0], [0.19, 0.02, 0.06], 0.0, 1.0, 1.0);
    m.block([0.0, 0.212, 0.0], [0.06, 0.02, 0.17], 0.0, 1.0, 1.0); m.end(CROSS);
}
