// Scene composition. Solid things are static meshes with a draw each; every
// soft or short-lived thing goes into one batched translucent mesh. The floor
// is one mesh whose tile colours carry the light, uploaded only on change.
use crate::seek::*;
use crate::mate::*;
use crate::recon::*;
use crate::math::*;
use crate::mesh::*;
use crate::fx::*;
use crate::hunt::*;
use crate::kit::*;
use crate::sim::*;
use crate::squad::C_CAST;
use crate::tune::*;
use crate::view::View;

// The export build (`--cfg scene`, src/scene.rs) takes a whole level at once.
pub const MAX_Q: usize = if cfg!(scene) { 24000 } else { 2600 };
pub const MAX_D: usize = if cfg!(scene) { 4000 } else { 260 };
/// Floor tiles sent at most: what the camera can see, not the whole level.
const TILES: usize = if cfg!(scene) { 9000 } else { 3200 };
const ROWS: usize = 110;
/// How far from the middle of the screen the floor is drawn, in metres.
pub const FAR: f32 = 42.0;
/// The five in the compound: their colours, and how wide each body is.
const CREW: [u32; crate::team::TEAM] = [0x4fe0a0, 0x9ad04a, 0x4ab8f0, 0xa48cf0, 0xe8eef4];
const BIG: [f32; 3] = [0.86, 1.0, 1.3];
const TRANSLUCENT: u32 = 1;
const UNLIT: u32 = 2;
const DOUBLE: u32 = 4;

/// Names what is drawn next, in the export build only (`--cfg scene`): `set` says
/// what and which one, `part` which piece of it, `face` that it turns to the
/// camera. In the game this is nothing at all, not even an empty call.
macro_rules! tag { ($g:ident . $f:ident ( $($a:expr),* )) => { #[cfg(scene)] $g.tags.$f($($a),*); } }
/// Kinds of things, by the names in scripts/scene/names.mjs.
#[cfg(scene)] const GROUND: u32 = 1;
#[cfg(scene)] const RIM: u32 = 2;
#[cfg(scene)] const MARKS: u32 = 3;
#[cfg(scene)] const COVER: u32 = 4;
#[cfg(scene)] const WIRES: u32 = 5;
#[cfg(scene)] const SIGHT: u32 = 6;
#[cfg(scene)] const LAMP: u32 = 7;
#[cfg(scene)] const FIRE: u32 = 8;
#[cfg(scene)] const TORCH: u32 = 9;
#[cfg(scene)] const PORTAL: u32 = 10;
#[cfg(scene)] const SIGNS: u32 = 11;
#[cfg(scene)] const STAND: u32 = 12;
#[cfg(scene)] const ENEMY: u32 = 13;
#[cfg(scene)] const MATE: u32 = 14;
#[cfg(scene)] const RECON: u32 = 15;
#[cfg(scene)] const PHONES: u32 = 16;
#[cfg(scene)] const AIR: u32 = 17;
#[cfg(scene)] const BARREL: u32 = 18;
#[cfg(scene)] const PICKUP: u32 = 19;
#[cfg(scene)] const SHOTS: u32 = 20;
#[cfg(scene)] const PLAYER_IS: u32 = 21;
#[cfg(scene)] const EFFECTS: u32 = 22;
#[cfg(scene)] const TERM: u32 = 23;
#[cfg(scene)] const SEEKER_IS: u32 = 24;

pub struct Gfx {
    pub m: Meshes,
    pub sent: bool,
    pub verts: [u32; MAX_Q * 4 * VW],
    pub idx: [u32; MAX_Q * 6],
    pub q: usize,
    pub draws: [u32; MAX_D * 20],
    pub d: usize,
    pub floor: [u32; TILES * 4 * VW],
    pub floor_col: [u32; TILES],
    pub floor_y: [i16; TILES],
    pub floor_dirty: bool,
    /// First column, end and first tile of each row, and all tiles.
    pub span: [[u16; 3]; ROWS],
    pub tiles: usize,
    pub floor_skip: bool,
    /// The floor window as first column, first row, columns and rows.
    pub win: [i32; 4],
    /// How well each cell is lit by being in sight, gliding between the two.
    pub open: [u8; CELLS],
    /// Ground on screen with a margin.
    pub see: [f32; 4],
    pub ops: [u32; 7 * 64],
    pub ops_n: usize,
    r: P3,
    u: P3,
    /// Whom each draw and quad belongs to, only in the export build.
    #[cfg(scene)]
    pub tags: crate::scene::Tags,
}
fn v3(p: V2, y: f32) -> P3 { [p.x, y, p.y] }
fn add(a: P3, b: P3, k: f32) -> P3 { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }

/// What the player is aiming at, for the guides.
#[derive(Clone, Copy, Default)]
/// Something to build, before it stands: what, where, which way, and if it can.
pub struct Plan { pub job: u8, pub p: V2, pub way: V2, pub ok: bool }
pub struct Guide { pub sel: u8, pub plan: Option<Plan>, pub aim: bool, pub lob: Option<V2>, pub send: Option<(usize, V2)>, pub sector: Option<crate::zone::Zone>, pub zones: [f32; MAX_MATES], pub kind: u8, pub big: bool }

/// Half length and half width of each weapon, and its colour.
const GUNS: [(f32, f32); ARMS.len()] = [(0.17, 0.045), (0.26, 0.06), (0.34, 0.055), (0.46, 0.085), (0.36, 0.075), (0.4, 0.07), (0.62, 0.12), (0.5, 0.13), (0.55, 0.025), (0.66, 0.04), (0.38, 0.11)];
const DISC_COL: u32 = 0x6fd8ff;
const GUN_COL: [u32; ARMS.len()] = [0xaab6c4, 0xdde6ee, 0x8d9bb0, 0x6d7688, 0xb08a58, 0x35c9a0, 0x5d7050, 0x7a7f88, 0xe4f2ff, 0x3f4a44, 0x59613f];

impl Gfx {
    pub fn init(&mut self) {
        build(&mut self.m);
        for i in 0..MAX_Q { for (k, o) in [0, 1, 2, 0, 2, 3].iter().enumerate() { self.idx[i * 6 + k] = (i * 4 + o) as u32 } }
    }
    /// Whether something of size `r` at `p` can be on screen.
    fn on(&self, p: V2, r: f32) -> bool { p.x + r > self.see[0] && p.x - r < self.see[1] && p.y + r > self.see[2] && p.y - r < self.see[3] }
    fn op(&mut self, id: u32, flags: u32, v: u32, vn: u32, i: u32, inn: u32) {
        let o = self.ops_n * 7;
        self.ops[o..o + 7].copy_from_slice(&[1, id, flags, v, vn, i, inn]);
        self.ops_n += 1;
    }
    fn draw(&mut self, id: u32, flags: u32, tint: u32, m: M4) {
        if self.d >= MAX_D { return }
        let o = self.d * 20;
        self.draws[o] = id;
        self.draws[o + 1] = flags;
        self.draws[o + 2] = tint;
        self.draws[o + 3] = 0;
        for i in 0..16 { self.draws[o + 4 + i] = m[i].to_bits() }
        #[cfg(scene)]
        { self.tags.draw[self.d] = self.tags.now }
        self.d += 1;
    }
    fn mat(p: P3, yaw: V2, s: P3, lean: V2) -> M4 {
        [yaw.x * s[0], 0.0, yaw.y * s[0], 0.0, lean.x * s[1], s[1], lean.y * s[1], 0.0, -yaw.y * s[2], 0.0, yaw.x * s[2], 0.0, p[0], p[1], p[2], 1.0]
    }

    /// Two plain legs for everybody but the player.
    fn legs(&mut self, p: V2, v: V2, face: f32, walk: f32, z: f32, hip: f32, half: f32, c: u32) {
        let l = v.len();
        let way = if l > 0.4 { v.norm() } else { from_angle(face) };
        let a = walk * 3.14159;
        for k in [-1.0f32, 1.0] {
            let a = if k > 0.0 { a + 3.14159 } else { a };
            let on = (l * 0.4).min(1.0);
            let q = p + way.perp() * (half * k);
            self.limb(v3(q + way * (0.46 * on * a.cos()), z + 0.02 + 0.16 * on * (-a.sin()).max(0.0)), v3(q, hip), 0.085, c);
        }
    }
    /// A straight limb between two points, square in section.
    fn limb(&mut self, a: P3, b: P3, w: f32, c: u32) {
        let (a, b) = if a[1] < b[1] { (a, b) } else { (b, a) };
        let h = (b[1] - a[1]).max(0.04);
        self.draw(CUBE, 0, c, Self::mat(a, v2(1.0, 0.0), [w, h, w], v2((b[0] - a[0]) / h, (b[2] - a[2]) / h)));
    }

    // ---- batched quads ---------------------------------------------------

    fn quad(&mut self, p: [P3; 4], c: [u32; 4]) {
        if self.q >= MAX_Q { return }
        let o = self.q * 4 * VW;
        for k in 0..4 {
            let v = &mut self.verts[o + k * VW..o + (k + 1) * VW];
            v[0] = p[k][0].to_bits();
            v[1] = p[k][1].to_bits();
            v[2] = p[k][2].to_bits();
            v[8] = c[k];
        }
        #[cfg(scene)]
        { self.tags.quad[self.q] = self.tags.now | (self.tags.facing as u32) << 31 }
        self.q += 1;
    }
    fn board(&mut self, p: P3, w: f32, h: f32, c: u32) {
        let (r, u) = (self.r, self.u);
        let a = add(p, r, -w);
        let b = add(p, r, w);
        tag!(self.face(true));
        self.quad([add(a, u, -h), add(b, u, -h), add(b, u, h), add(a, u, h)], [c; 4]);
        tag!(self.face(false));
    }
    fn disc(&mut self, p: V2, y: f32, r: f32, c0: u32, c1: u32, n: usize) {
        let at = |i: usize| v3(p + from_angle(i as f32 / n as f32 * 6.28319) * r, y);
        for i in (0..n).step_by(2) { self.quad([v3(p, y), at(i), at(i + 1), at(i + 2)], [c0, c1, c1, c1]) }
    }
    /// Camera-facing soft glow.
    fn glow(&mut self, p: P3, r: f32, rgb: u32, a: f32) {
        let (rt, u) = (self.r, self.u);
        let at = |i: usize| { let d = from_angle(i as f32 * 0.785398) * r; add(add(p, rt, d.x), u, d.y) };
        let (c0, c1) = (rgba(rgb, a), rgba(rgb, 0.0));
        tag!(self.face(true));
        for i in (0..8).step_by(2) { self.quad([p, at(i), at(i + 1), at(i + 2)], [c0, c1, c1, c1]) }
        tag!(self.face(false));
    }
    fn ring(&mut self, p: V2, y: f32, r0: f32, r1: f32, c0: u32, c1: u32, n: usize, from: f32, arc: f32) {
        let mut a = from_angle(from);
        for i in 0..n {
            let b = from_angle(from + arc * (i + 1) as f32 / n as f32);
            self.quad([v3(p + a * r0, y), v3(p + a * r1, y), v3(p + b * r1, y), v3(p + b * r0, y)], [c0, c1, c1, c0]);
            a = b;
        }
    }
    /// A box standing on the floor or on another, in the shared strip of quads:
    /// its top, and the sides the camera sees.
    fn slab(&mut self, p: V2, hx: f32, hy: f32, z0: f32, z1: f32, col: u32) {
        let q = |a: f32, b: f32, z: f32| v3(p + v2(a, b), z);
        let (top, side, end) = (rgba(mix(col, 0xffffff, 0.12), 1.0), rgba(mix(col, 0x05070c, 0.38), 1.0), rgba(mix(col, 0x05070c, 0.55), 1.0));
        for s in [-1.0, 1.0] { self.quad([q(hx * s, -hy, z1), q(hx * s, hy, z1), q(hx * s, hy, z0), q(hx * s, -hy, z0)], [end; 4]) }
        self.quad([q(-hx, hy, z1), q(hx, hy, z1), q(hx, hy, z0), q(-hx, hy, z0)], [side; 4]);
        self.quad([q(-hx, -hy, z1), q(hx, -hy, z1), q(hx, hy, z1), q(-hx, hy, z1)], [top; 4]);
    }
    /// A barricade somebody built: two rows of sandbags between steel posts,
    /// with stakes to both sides. The upper bags go one by one as it is worn.
    fn sandbags(&mut self, c: &Cover, col: u32, up: f32, seed: usize) {
        let flat = c.hx > c.hy;
        let (l, t) = (c.hx.max(c.hy), c.hx.min(c.hy));
        let at = |a: f32, b: f32| c.p + if flat { v2(a, b) } else { v2(b, a) };
        let k = (c.hp as f32 / crate::stand::WALL_HP as f32).clamp(0.0, 1.0);
        let (mid, h) = (c.h * 0.52 * up, c.h * up);
        let steel = mix(col, 0x39424f, 0.75);
        let spike = |s: &mut Self, a: f32, side: f32| {
            let (f, g) = (at(a, side * (t * 0.6)), at(a + 0.06, side * (t + 0.5)));
            s.line(v3(f, h * 0.3), v3(g, h * 0.8), 0.075, 0.02, rgba(mix(col, 0x2b1c10, 0.45), 1.0), rgba(mix(col, 0xffffff, 0.45), 1.0));
        };
        for n in 0..4 { spike(self, l * (n as f32 * 0.5 - 0.75), -1.0) }
        let bag = |s: &mut Self, row: usize, n: usize, of: usize| {
            let w = l / of as f32;
            let j = ((seed * 7 + n * 5 + row * 3) % 5) as f32;
            let col = mix(col, if row == 0 { 0x6e5a3a } else { 0xd8c294 }, 0.25 + 0.07 * j);
            let (hx, hy) = (w * 0.94, t * if row == 0 { 1.12 } else { 0.92 });
            let p = at((n as f32 * 2.0 + 1.0) * w - l, (j - 2.0) * 0.012);
            let (z0, z1) = if row == 0 { (0.0, mid) } else { (mid * 0.92, h - 0.03 * j * up) };
            if flat { s.slab(p, hx, hy, z0, z1, col) } else { s.slab(p, hy, hx, z0, z1, col) }
        };
        for n in 0..4 { bag(self, 0, n, 4) }
        // Which bag goes first is not always the one at the end.
        for n in 0..5 { if k > [0.5, 0.86, 0.32, 0.7, 0.14][(n + seed) % 5] { bag(self, 1, n, 5) } }
        for s in [-1.0, 1.0] { self.slab(at(s * (l - 0.02), 0.0), 0.075, 0.075, 0.0, h * 1.12, steel) }
        for n in 0..4 { spike(self, l * (n as f32 * 0.5 - 0.75), 1.0) }
    }
    /// A wedge of ground, red, as far as somebody can really shoot in it.
    fn sector(&mut self, w: &World, z: &crate::zone::Zone, k: f32) {
        let ends = w.fan(z);
        let p = z.p + z.mid() * 0.35;
        let (near, far, edge) = (rgba(0xff3b3b, 0.3 * k), rgba(0xff3b3b, 0.17 * k), rgba(0xff6a5c, 0.85 * k));
        for i in 1..ends.len() {
            let (a, b) = (ends[i - 1], ends[i]);
            self.quad([v3(p, 0.05), v3(a, 0.05), v3(b, 0.05), v3(p, 0.05)], [near, far, far, near]);
            // Its outer side, but not where a wall ends it.
            if ((a - z.p).len() - (b - z.p).len()).abs() < 1.2 { self.line(v3(a, 0.07), v3(b, 0.07), 0.025, 0.025, edge, edge) }
        }
        for e in [ends[0], ends[ends.len() - 1]] { self.line(v3(p, 0.08), v3(e, 0.08), 0.045, 0.045, edge, edge) }
    }
    fn line(&mut self, a: P3, b: P3, w0: f32, w1: f32, c0: u32, c1: u32) {
        let d = v2(b[0] - a[0], b[2] - a[2]);
        let n = d.norm().perp();
        let s = |p: P3, w: f32| [p[0] + n.x * w, p[1], p[2] + n.y * w];
        self.quad([s(a, w0), s(a, -w0), s(b, -w1), s(b, w1)], [c0, c0, c1, c1]);
    }
    fn digits(&mut self, p: P3, n: u32, s: f32, c: u32) {
        const FONT: [u16; 10] = [0x7b6f, 0x2c97, 0x73e7, 0x73cf, 0x5bc9, 0x79cf, 0x79ef, 0x7249, 0x7bef, 0x7bcf];
        let mut d = [0u8; 6];
        let mut k = 0;
        let mut n = n.min(99_999);
        loop { d[k] = (n % 10) as u8; n /= 10; k += 1; if n == 0 { break } }
        let px = 0.075 * s;
        let mut x = -(k as f32 * 4.0 - 1.0) * 0.5 * px;
        for i in (0..k).rev() {
            let g = FONT[d[i] as usize];
            for row in 0..5 {
                // Runs of lit cells become one quad.
                let bits = g >> (12 - row * 3) & 7;
                let mut col = 0;
                while col < 3 {
                    if bits & (4 >> col) == 0 { col += 1; continue }
                    let a = col;
                    while col < 3 && bits & (4 >> col) != 0 { col += 1 }
                    let w = (col - a) as f32 * px * 0.5;
                    let q = add(add(p, self.r, x + a as f32 * px + w), self.u, (2 - row as i32) as f32 * px);
                    self.board(q, w, px * 0.5, c);
                }
            }
            x += 4.0 * px;
        }
    }

    /// A 3 by 5 sign, one bit per cell.
    fn sign(&mut self, p: P3, g: u16, s: f32, c: u32) {
        for i in 0..15 {
            if g >> (14 - i) & 1 == 0 { continue }
            let q = add(add(p, self.r, (i % 3) as f32 * s - s), self.u, (2.0 - (i / 3) as f32) * s);
            self.board(q, s * 0.5, s * 0.5, c);
        }
    }
    /// The portal is a hole in the floor: dark and dead while it is built, a
    /// whirl that falls away into the deep when it is open.
    fn portal(&mut self, w: &World, t: f32) {
        let q = &w.portal;
        if !q.live || !self.on(q.p, 4.0) || !w.view[World::cell(q.p)] { return }
        let ready = q.state == P_READY;
        let turn = if ready { (q.t / TURN_TIME).min(1.0) } else { 1.0 };
        let on = q.state == P_OPEN || ready && turn >= 1.0;
        let c = match q.state { P_BUILD => 0xffc14d, P_OPEN => 0xb040ff, _ => MINT };
        let hot = match q.state { P_BUILD => 0xffe9b0, P_OPEN => 0xff4a5a, _ => 0xe8fff4 };
        let up = smooth(w.rise * 1.6).max(0.02);
        self.draw(GATE, 0, rgba(if q.flash > 0.0 { 0xffffff } else { mix(0x77839c, c, if on { 0.45 } else { 0.1 }) }, 1.0), Self::mat(v3(q.p, 0.0), v2(1.0, 0.0), [1.0, up, 1.0], V2::ZERO));
        // The hole.
        let k = match q.state { P_BUILD => 0.12 + 0.3 * q.k + if q.flash > 0.0 { 0.5 } else { 0.0 }, P_OPEN => 1.0, _ => 0.25 + 0.75 * turn };
        self.disc(q.p, 0.05, 1.42, rgba(0x05020c, 1.0), rgba(mix(0x0a0618, c, 0.35 * k), 1.0), 24);
        // Five arms wound inward. Deeper parts sink away from the viewer.
        let spin = t * match q.state { P_BUILD => 0.35, P_OPEN => 2.6, _ => -1.0 - 1.6 * turn };
        let deep = |r: f32| -> V2 { let d = 1.0 - r / 1.4; v2(0.0, 0.34 * d * d) };
        for arm in 0..5 {
            let a0 = spin + arm as f32 * 1.25664;
            let mut last = V2::ZERO;
            for i in 0..=9 {
                let f = i as f32 / 9.0;
                let r = 0.08 + 1.3 * f;
                let p = q.p + from_angle(a0 + (1.0 - f) * (1.0 - f) * 4.2) * r + deep(r);
                if i > 0 {
                    let wd = 0.03 + 0.15 * f;
                    self.line(v3(last, 0.07), v3(p, 0.07), wd * 0.85, wd, rgba(mix(hot, c, f), (0.85 * k * (1.0 - 0.4 * f)).min(1.0)), rgba(mix(hot, c, f), (0.8 * k * (1.0 - 0.45 * f)).min(1.0)));
                }
                last = p;
            }
        }
        if on {
            self.glow(v3(q.p + deep(0.0), 0.2), 0.75, hot, 0.95);
            self.glow(v3(q.p, 0.3), 2.5, c, 0.34);
            // Rings fall in when it takes you, and come out when it lets them in.
            for i in 0..3 {
                let f = (t * 0.75 + i as f32 / 3.0).fract();
                let f = if ready { 1.0 - f } else { f };
                let r = 0.15 + 1.25 * f;
                self.ring(q.p + deep(r), 0.09, r, r + 0.09, rgba(hot, 0.75 * f), rgba(c, 0.2 * f), 20, 0.0, 6.28319);
            }
            // Light stands up out of it.
            for i in 0..8 {
                let a = from_angle(i as f32 * 0.7854 + spin * 0.2) * 1.3;
                let l = 1.2 + 0.7 * (t * 3.0 + i as f32 * 2.1).sin();
                let foot = v3(q.p + a, 0.1);
                self.line(foot, [foot[0], 0.1 + l * 1.6, foot[2]], 0.1, 0.03, rgba(c, 0.5), rgba(hot, 0.0));
            }
            for i in 0..10 {
                let f = (t * 0.8 + i as f32 * 0.37).fract();
                let f = if ready { 1.0 - f } else { f };
                let p = q.p + from_angle(i as f32 * 2.4 + t * 0.7) * (0.3 + 1.7 * f);
                self.board(v3(p, 0.2 + 1.3 * f), 0.05, 0.05, rgba(hot, 1.0 - f));
            }
        } else {
            for i in 0..3 { let a = t * 7.3 + i as f32 * 2.0944; if (t * 13.0 + i as f32).sin() > 0.55 { self.line(v3(q.p + from_angle(a) * 0.3, 0.12), v3(q.p + from_angle(a + 0.5) * 1.35, 0.12), 0.02, 0.03, rgba(0x9fe0ff, 0.9), rgba(0x9fe0ff, 0.2)) } }
        }
        // Lamps round the rim say how far along it is, how long it stands, or
        // how soon it takes you.
        let full = match q.state { P_BUILD => q.k, P_OPEN => (q.hp / q.max).clamp(0.0, 1.0), _ => turn };
        for i in 0..18 {
            let lit = (i as f32 + 0.5) / 18.0 < full;
            let p = q.p + from_angle(i as f32 * 0.349066 - 1.5708) * 1.5;
            if lit { self.glow(v3(p, 0.24), 0.2, c, 0.9); self.disc(p, 0.215, 0.085, rgba(0xffffff, 1.0), rgba(c, 1.0), 6) } else { self.disc(p, 0.215, 0.07, rgba(0x232b3a, 1.0), rgba(0x232b3a, 1.0), 6) }
        }
    }

    // ---- floor -----------------------------------------------------------

    fn floor(&mut self, w: &World, fx: &Fx, view: &View, dt: f32) {
        let (lx0, lx1, ly0, ly1) = w.span();
        let col = |v: f32, lo: usize, hi: usize| (v.floor() as i32).clamp(lo as i32, hi as i32);
        // With the camera laid far back the ground goes on nearly forever.
        let at = view.ground(v2(view.w * 0.5, view.h * 0.5), 0.0);
        for k in 0..4 { let c = if k < 2 { at.x } else { at.y }; self.see[k] = self.see[k].clamp(c - FAR, c + FAR) }
        let (x0, x1) = (col(self.see[0] + EXT, lx0, lx1), col(self.see[1] + EXT, lx0, lx1));
        let (y0, y1) = (col(self.see[2] + EXY, ly0, ly1), col(self.see[3] + EXY, ly0, ly1));
        let nx = (x1 - x0 + 1).min(52);
        let ny = y1 - y0 + 1;
        let trim = view.corner || nx * ny > TILES as i32;
        // Grass has no joints. The offset only makes the change count as one.
        let grass = w.range.on && !w.range.bare() || w.site.on;
        // From a corner the screen is a diamond on the ground: each row holds
        // only the columns that show, or the rest would push rows off the end.
        let mut span = [[0u16; 3]; ROWS];
        let ny = ny.min(ROWS as i32);
        let mut count = 0;
        for y in 0..ny as usize {
            let (lo, hi) = if trim { view.columns(y0 as f32 + y as f32 - EXY - 1.6, y0 as f32 + y as f32 + 1.6 - EXY) } else { (-999.0, 999.0) };
            let a = ((lo + EXT).floor() as i32 - x0 - 1).clamp(0, nx);
            let b = ((hi + EXT).floor() as i32 - x0 + 2).clamp(a, nx).min(a + (TILES - count) as i32);
            span[y] = [a as u16, b as u16, count as u16];
            count += (b - a) as usize;
        }
        let same = self.span[..ny as usize] == span[..ny as usize];
        self.span = span;
        self.tiles = count;
        let win = [x0 + if grass { 1000 } else { 0 }, y0, nx, ny];
        let e = if grass { 0.0 } else { 0.03 };
        let moved = win != self.win || !same || !self.sent;
        // Its light changes slower than the frames go by: every other one is
        // enough and halves the largest upload.
        self.floor_skip = !self.floor_skip && !moved && dt < 0.02;
        if self.floor_skip { return }
        self.win = win;
        let (gx, gy) = (nx as usize, ny as usize);
        let corner = v2(x0 as f32 - EXT, y0 as f32 - EXY);
        if moved {
            for (y, r) in span[..gy].iter().enumerate() { for c in r[0]..r[1] {
                let i = (r[2] + c - r[0]) as usize;
                let (x, z) = (corner.x + c as f32, corner.y + y as f32);
                for (k, (a, b)) in [(e, e), (e, 1.0 - e), (1.0 - e, 1.0 - e), (1.0 - e, e)].iter().enumerate() {
                    let o = (i * 4 + k) * VW;
                    self.floor[o] = (x + a).to_bits();
                    self.floor[o + 2] = (z + b).to_bits();
                    self.floor[o + 4] = 1.0f32.to_bits();
                }
            } }
        }
        let mut acc = [[0.0f32; 3]; TILES];
        let on = w.tune[FLOOR_LIGHT] > 0.5;
        let mut put = |p: V2, r: f32, k: f32, col: u32| {
            let p = p - corner;
            if p.x + r < 0.0 || p.y + r < 0.0 || p.x - r > gx as f32 || p.y - r > gy as f32 { return }
            let c = [(col >> 16 & 255) as f32 * k, (col >> 8 & 255) as f32 * k, (col & 255) as f32 * k];
            let x0 = ((p.x - r).max(0.0)) as usize;
            let x1 = ((p.x + r).max(0.0) as usize).min(gx - 1);
            let y0 = ((p.y - r).max(0.0)) as usize;
            let y1 = ((p.y + r).max(0.0) as usize).min(gy - 1);
            let ir = 1.0 / (r * r);
            for y in y0..=y1 { let r = span[y]; for x in x0.max(r[0] as usize)..(x1 + 1).min(r[1] as usize) {
                let d = v2(x as f32 + 0.5, y as f32 + 0.5) - p;
                let f = 1.0 - d.len2() * ir;
                if f > 0.0 { let f = f * f; let a = &mut acc[r[2] as usize + x - r[0] as usize]; for i in 0..3 { a[i] += c[i] * f } }
            } }
        };
        if on {
            put(w.pl.p, 3.4, if w.pl.alive { 0.13 + 0.012 * w.pl.flow } else { 0.0 }, MINT);
            if matches!(w.seeker.state, D_FLY | D_BACK) { put(w.seeker.p, 3.4, 0.4, DISC_COL) }
            for d in w.discs.iter().filter(|d| d.live).take(MAX_LIGHTS) { put(d.p, 2.3 + 0.25 * d.banks.min(5) as f32, 0.34, heat_col(d.banks)) }
            if w.portal.live { let q = &w.portal; put(q.p, if q.state == P_BUILD { 3.6 } else { 6.0 }, if q.state == P_BUILD { 0.08 + 0.12 * q.k } else { 0.42 }, match q.state { P_BUILD => 0xffc14d, P_OPEN => 0xa040ff, _ => MINT }) }
            for o in w.orbs.iter().filter(|o| o.live).take(MAX_LIGHTS) { put(o.p, 1.5, 0.22, if o.friendly { MINT } else { 0xff5fa2 }) }
            for b in w.barrels.iter().filter(|b| b.live && b.fuse > 0.0) { put(b.p, 2.6, 0.3 + 0.2 * (b.fuse * 40.0).sin(), 0xff7a35) }
            for l in fx.lights.iter().filter(|l| l.t < l.max) { let k = 1.0 - l.t / l.max; put(l.p, l.r * (0.7 + 0.3 * k), l.k * k, l.col) }
        }
        let waves = on && fx.waves.iter().any(|v| v.t < 1.1);
        // Every kind of room has its own floor.
        const FLOORS: [[f32; 3]; 15] = [[22.0, 31.0, 45.0], [26.0, 38.0, 34.0], [27.0, 31.0, 38.0], [30.0, 34.0, 56.0], [42.0, 38.0, 30.0], [32.0, 56.0, 60.0], [42.0, 34.0, 28.0], [24.0, 44.0, 50.0], [44.0, 28.0, 46.0], [32.0, 24.0, 42.0], [40.0, 42.0, 34.0], [30.0, 44.0, 28.0], [20.0, 35.0, 27.0], [46.0, 43.0, 38.0], [41.0, 55.0, 26.0]];
        let glide = (dt * 1800.0) as i32;
        // Once the helmet lets go the world is warm; an open portal tints it.
        let (free, sick) = if w.stand.on { (w.stand.clear, if w.stand.act == crate::stand::SWARM { 1.0 } else { 0.0 }) } else { (0.0, 0.0) };
        let mood = [1.0 + 0.3 * free + 0.12 * sick, 1.0 + 0.12 * free - 0.12 * sick, 1.0 - 0.18 * free + 0.2 * sick];
        for (i, (x, y)) in span[..gy].iter().enumerate().flat_map(|(y, r)| (r[0]..r[1]).map(move |x| (x as usize, y))).enumerate() {
            let cell = (y0 as usize + y) * GW + x0 as usize + x;
            let place = w.place[cell] as usize;
            // In sight it is lit and has its colour. Out of sight a grey memory
            // is left, which blurs and fades. Never seen is black.
            let round = [cell.wrapping_sub(1) % CELLS, (cell + 1) % CELLS, cell.wrapping_sub(GW) % CELLS, (cell + GW) % CELLS];
            let sees = place == 0 || w.view[cell] || w.wall[cell] && round.iter().any(|&j| w.view[j]);
            // Out in the open the lie of the land is no secret, only who is there.
            let open = w.site.on && place >= crate::level::OUTSIDE as usize;
            let goal = if sees { 255 } else if open { 140 } else { 0 };
            let now = self.open[cell] as i32;
            let now = if self.sent { now + (goal - now).clamp(-glide / 3, glide) } else { goal };
            self.open[cell] = now as u8;
            let dim = now as f32 / 255.0;
            let mem = if sees || now == 255 { 0.0 } else { (w.memory(cell) * 2.0 + round.iter().map(|&j| w.memory(j)).sum::<f32>()) / 6.0 };
            // Lamps are warm, the light on the gun is cold.
            let (mut lamp, mut cold) = (1.0, 0.0);
            if w.portal.live && place != 0 {
                lamp = w.lum[cell] as f32 / 255.0;
                if w.wall[cell] { for &j in &round { lamp = lamp.max(w.lum[j] as f32 / 255.0) } }
                cold = w.torch_at(corner + v2(x as f32 + 0.5, y as f32 + 0.5)) + if open { 0.42 } else { 0.0 };
            }
            let warm = if w.portal.live && place != 0 { [1.12, 1.0, 0.86] } else { [1.0; 3] };
            let sight = 1.3 * dim;
            let b = if open { ((cell * 7919) >> 3 & 3) as f32 * 1.6 } else if (x0 as usize + x + y0 as usize + y) & 1 == 0 { 0.0 } else { 4.0 };
            let f = if w.range.bare() && place == crate::level::OUTSIDE as usize { [11.0, 14.0, 17.0] } else { FLOORS[place.min(14)] };
            let grey = (4.0 + 34.0 * mem) * (1.0 - dim);
            let k = |i: usize| sight * (0.22 + 1.45 * lamp * warm[i] + 1.0 * cold) * mood[i];
            let base = [(f[0] + b) * k(0) + grey, (f[1] + b) * k(1) + grey * 1.03, (f[2] + b * 1.3) * k(2) + grey * 1.1];
            // Stacked blasts roll off toward a ceiling and keep their hue, so
            // enemies stay readable on the brightest floor.
            let l = acc[i][0].max(acc[i][1]).max(acc[i][2]);
            let roll = if l > 80.0 { (80.0 + (l - 80.0) / (1.0 + (l - 80.0) / 70.0)) / l } else { 1.0 };
            // Quantizing to steps of 4 keeps a quiet floor from being uploaded.
            let q = |k: usize| ((base[k] + acc[i][k] * roll * dim).min(236.0) as u32) & !3;
            let c = 0xff00_0000 | q(2) << 16 | q(1) << 8 | q(0);
            let mut h = 0.0f32;
            if waves {
                let c = corner + v2(x as f32 + 0.5, y as f32 + 0.5);
                for v in fx.waves.iter().filter(|v| v.t < 1.1) {
                    let d = (c - v.p).len();
                    let front = v.t * 13.0;
                    let s = d - front;
                    if s.abs() < 1.7 { h += (1.0 - (s / 1.7) * (s / 1.7)) * v.a * 0.34 * (1.0 - v.t / 1.1) * (1.0 / (1.0 + d * 0.12)) }
                }
            }
            let hq = (h * 100.0) as i16;
            if self.floor_col[i] != c || self.floor_y[i] != hq || moved {
                self.floor_col[i] = c;
                self.floor_y[i] = hq;
                self.floor_dirty = true;
                for k in 0..4 {
                    let o = (i * 4 + k) * VW;
                    self.floor[o + 1] = (hq as f32 * 0.01).to_bits();
                    self.floor[o + 8] = c;
                }
            }
        }
    }

    /// Blood, in the colour of whoever lost it.
    /// What beams have burnt into walls and trees: it glows for a moment.
    fn scorched(&mut self, w: &World) {
        for m in w.blaze.marks.iter() {
            let Some(p) = w.mark_at(m) else { continue };
            // Only what faces the camera can be seen.
            if !self.on(p, 0.5) || !w.view[World::cell(p + m.n * 0.5)] { continue }
            let p = p + m.n * 0.02;
            let (s, hot) = (m.n.perp(), (1.0 - m.t / 1.3).max(0.0));
            for (r, a, c) in [(m.r, 0.85, 0x0c0807), (m.r * 0.55 * hot, hot, 0xff7a2a)] {
                if r < 0.02 { continue }
                let at = |i: usize| { let d = from_angle(i as f32 * 0.785398) * r; v3(p + s * d.x, (m.z + d.y * 1.15).max(0.03)) };
                for i in (0..8).step_by(2) { self.quad([v3(p, m.z), at(i), at(i + 1), at(i + 2)], [rgba(c, a), rgba(c, a * 0.45), rgba(c, a * 0.45), rgba(c, a * 0.45)]) }
            }
        }
    }
    /// The laser gun's heat as an arc at its owner's feet, and whom it has marked.
    fn heat(&mut self, w: &World, t: f32) {
        let p = &w.pl;
        if !p.alive || p.weapon != LASER_GUN { return }
        if p.heat > 0.12 {
            let k = p.heat.min(1.0);
            let hot = p.heat > crate::strain::WARM;
            let c = mix(0xffd070, 0xff3020, ((k - 0.4) / 0.5).clamp(0.0, 1.0));
            let a = if hot { 0.6 + 0.4 * (t * 22.0).sin() } else { 0.7 };
            self.ring(p.p, p.z + 0.08, 0.9, 1.0, rgba(c, a), rgba(c, a), 14, -1.5708 - 2.6 * k, 5.2 * k);
            if hot { self.glow(v3(p.p + p.face * 0.7, p.z + 0.75), 0.35, 0xff5020, a) }
        }
        for k in 0..p.lock_n as usize {
            let Some(j) = w.by_id(p.locks[k]) else { continue };
            let (e, col) = (&w.en[j], 0xff4a6a);
            for q in 0..4 { self.ring(e.p, 0.1, e.r + 0.22, e.r + 0.32, rgba(col, 0.95), rgba(col, 0.95), 3, t * 3.0 + q as f32 * 1.5708, 0.9) }
            self.line(v3(p.p + p.face * 0.6, 0.6), v3(e.p, 0.5), 0.015, 0.03, rgba(col, 0.1), rgba(col, 0.55));
        }
    }
    fn stains(&mut self, w: &World, fx: &Fx) {
        for s in fx.stains.iter().filter(|s| s.r > 0.0) {
            if !self.on(s.p, 0.6) || !w.view[World::cell(s.p)] { continue }
            let mut rng = Rng::new(s.seed as u64);
            let grow = (s.t * 6.0).min(1.0) * 0.5 + 0.5;
            let c = rgba(mix(s.col, 0x080610, (0.25 + s.t * 0.012).min(0.5)), 0.85);
            let n = 8;
            let mut at = [V2::ZERO; 9];
            for k in 0..n { at[k] = s.p + from_angle(k as f32 / n as f32 * 6.28319) * (s.r * grow * rng.range(0.65, 1.25)) }
            at[n] = at[0];
            for k in (0..n).step_by(2) { self.quad([v3(s.p, 0.026), v3(at[k], 0.026), v3(at[k + 1], 0.026), v3(at[k + 2], 0.026)], [c; 4]) }
            if s.r > 0.15 { for _ in 0..2 { let q = s.p + rng.dir() * (s.r * rng.range(1.3, 2.2)); let r = s.r * 0.22; self.quad([v3(q + v2(-r, -r), 0.026), v3(q + v2(r, -r), 0.026), v3(q + v2(r, r), 0.026), v3(q + v2(-r, r), 0.026)], [c; 4]) } }
        }
    }

    /// What is left in the mind of a thing no longer in sight: a soft grey
    /// patch, less sure of its place as time goes by.
    fn imprint(&mut self, w: &World, c: &Cover, i: usize) {
        let m = w.memory(World::cell(c.p)).max(w.memory(World::cell(c.p + v2(c.hx + 0.6, c.hy + 0.6)))).max(w.memory(World::cell(c.p - v2(c.hx + 0.6, c.hy + 0.6))));
        let wall = c.wall() || c.door() || c.surf == Surf::Window;
        let a = (1.0 - c.look) * if wall { 0.28 + 0.37 * m } else { 0.5 * m };
        if a < 0.01 { return }
        let grey = if wall { 0x7c8594 } else { 0x646a74 };
        let slip = if wall { V2::ZERO } else { from_angle(i as f32 * 2.4) * (0.5 * (1.0 - m)) };
        let (p, g) = (c.p + slip, 0.16 + 0.34 * (1.0 - m));
        let (x, y) = ((c.hx - g * 0.3).max(0.05), (c.hy - g * 0.3).max(0.05));
        let (s, e) = (rgba(grey, a), rgba(grey, 0.0));
        let q = |a: f32, b: f32| v3(p + v2(a, b), 0.035);
        self.quad([q(-x, -y), q(x, -y), q(x, y), q(-x, y)], [s; 4]);
        for (ax, ay, bx, by) in [(-1.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, -1.0), (1.0, -1.0, -1.0, -1.0), (-1.0, -1.0, -1.0, 1.0)] {
            self.quad([q(ax * x, ay * y), q(bx * x, by * y), q(bx * (x + g), by * (y + g)), q(ax * (x + g), ay * (y + g))], [s, s, e, e]);
        }
    }

    /// Fences, trees, rocks and trucks.
    fn outdoors(&mut self, w: &World, c: &Cover, col: u32, i: usize) {
        let id = |p: P3, s: P3| Self::mat(p, v2(1.0, 0.0), s, V2::ZERO);
        let (s, e) = (rgba(0x05080d, 0.5), rgba(0x05080d, 0.0));
        // Out there by night, things are as dark as the ground they stand on.
        let col = if w.stand.on && c.p.y > 33.0 { mix(0x070c14, col, (0.3 + 1.5 * w.light_at(c.p + v2(0.0, c.hy + 0.5)).max(w.light_at(c.p - v2(0.0, c.hy + 0.5)))).min(1.0)) } else { col };
        match c.surf {
            Surf::Fence => {
                let along = if c.hx > c.hy { v2(c.hx, 0.0) } else { v2(0.0, c.hy) };
                let (a, b, h) = (c.p - along, c.p + along, 1.25);
                let mesh = rgba(col, 0.16);
                self.quad([v3(a, h), v3(b, h), v3(b, 0.0), v3(a, 0.0)], [mesh; 4]);
                self.line(v3(a, h), v3(b, h), 0.045, 0.045, rgba(col, 1.0), rgba(col, 1.0));
                self.line(v3(a, 0.05), v3(b, 0.05), 0.16, 0.16, s, s);
                self.line(v3(a, 0.62), v3(b, 0.62), 0.025, 0.025, rgba(col, 0.6), rgba(col, 0.6));
                for k in [0.0, 0.5] { let p = a.lerp(b, k); self.line(v3(p, 0.0), v3(p, h + 0.1), 0.05, 0.05, rgba(col, 0.9), rgba(col, 1.0)) }
            }
            Surf::Tree => {
                self.disc(c.p, 0.03, c.hx + 0.95, s, e, 8);
                self.draw(CYL, 0, rgba(mix(col, 0x4a3626, 0.8), 1.0), id(v3(c.p, 0.0), [c.hx * 0.62, 1.5, c.hy * 0.62]));
                // The crown lets through whoever stands under it.
                let near = |q: V2| (q - c.p - v2(0.0, 0.9)).len2() < 5.0;
                let a = if near(w.pl.p) || w.mates.iter().any(|m| m.live && near(m.p)) || w.en.iter().any(|e| e.live && e.shown && near(e.p)) { 0.3 } else { 0.93 };
                let r = 0.75 + c.hx * 1.3;
                for (k, (y, m, n)) in [(1.35, 1.0, 10), (1.85, 0.78, 8), (2.35, 0.5, 6)].into_iter().enumerate() {
                    let off = from_angle(i as f32 * 1.7 + k as f32) * 0.07;
                    let g = mix(col, 0xa8e08a, 0.07 + 0.09 * k as f32);
                    self.disc(c.p + off, y, r * m, rgba(g, a), rgba(mix(g, 0x050a08, 0.45), a), n);
                }
            }
            Surf::Rock => {
                self.disc(c.p, 0.03, c.hx + 0.5, rgba(0x05080d, 0.75), e, 8);
                self.draw(BALL, 0, rgba(col, 1.0), Self::mat(v3(c.p, 0.05), from_angle(i as f32 * 1.3), [c.hx * 1.12, c.h * 0.95, c.hy * 1.02], V2::ZERO));
            }
            _ => {
                // A lorry: the bed with its canvas, and the cab in front.
                let (d, l, wd) = if c.hx > c.hy { (v2(1.0, 0.0), c.hx, c.hy) } else { (v2(0.0, 1.0), c.hy, c.hx) };
                let f = |p: V2, y: f32, s: P3| Self::mat(v3(p, y), d, s, V2::ZERO);
                self.draw(CUBE, 0, rgba(col, 1.0), f(c.p - d * (l * 0.28), 0.25, [l * 0.7, 1.35, wd]));
                self.draw(CUBE, 0, rgba(mix(col, 0x101418, 0.35), 1.0), f(c.p + d * (l * 0.72), 0.25, [l * 0.27, 0.95, wd * 0.94]));
                self.draw(CUBE, 0, rgba(mix(col, 0x9fd8f0, 0.5), 1.0), f(c.p + d * (l * 0.66), 0.85, [l * 0.2, 0.5, wd * 0.85]));
                let q = |a: f32, b: f32| v3(c.p + d * a + d.perp() * b, 0.04);
                let (l, wd) = (l + 0.35, wd + 0.35);
                self.quad([q(-l, -wd), q(l, -wd), q(l, wd), q(-l, wd)], [rgba(0x05080d, 0.45); 4]);
            }
        }
    }
    /// How far whoever knows nothing yet would notice the one being played.
    fn cones(&mut self, w: &World) {
        if !w.site.on || !w.pl.alive { return }
        // The lights the guards carry, and the searchlights of the bunkers.
        for e in w.en.iter() {
            let Some((p, face, far, wide)) = w.beam_of(e) else { continue };
            if !self.on(p, far) { continue }
            let big = far > 20.0;
            let hot = rgba(0xfff2cc, if big { 0.34 } else { 0.24 });
            let at = |k: i32| { let d = from_angle(face + wide * (k as f32 / 3.0 - 1.0)); let l = w.reach(p, d, far, CHEST); (v3(p + d * l, 0.06), rgba(0xfff2cc, 0.2 * (1.0 - l / far) + 0.03)) };
            let mut a = at(0);
            for k in 1..=6 { let b = at(k); self.quad([v3(p, 0.06), a.0, b.0, v3(p, 0.06)], [hot, a.1, b.1, hot]); a = b }
            self.glow(v3(p + from_angle(face) * 0.35, if big { 1.5 } else { 0.9 }), if big { 1.5 } else { 0.7 }, 0xfff2cc, 0.8);
        }
        // Which way the others look takes a trained eye.
        if w.me().sense < crate::woods::KEEN { return }
        let show = w.site_exposed();
        for e in w.en.iter().filter(|e| e.live && e.foe && e.shown && e.info > FIGHT && human(e.kind) && e.kind != TURRET && e.state != T_GIVE) {
            if !self.on(e.p, 13.0) { continue }
            let far = 13.0 * e.far * show;
            let (near, wide) = (rgba(if e.info < FORGET { 0xffb04a } else { 0xffe9a0 }, 0.16 + 0.3 * e.spot), 1.05f32);
            let at = |k: i32| { let d = from_angle(e.face + wide * (k as f32 / 4.0 - 1.0)); let l = w.reach(e.p, d, far, CHEST); (v3(e.p + d * l, 0.05), rgba(0xffe9a0, 0.1 * (1.0 - l / far) + 0.02)) };
            let mut a = at(0);
            for k in 1..=8 { let b = at(k); self.quad([v3(e.p, 0.05), a.0, b.0, v3(e.p, 0.05)], [near, a.1, b.1, near]); a = b }
        }
    }
    /// What stands in the gate mission, and the swarm.
    fn gate(&mut self, w: &World, t: f32) {
        use crate::stand::*;
        use crate::swarm::*;
        if !w.stand.on { return }
        let s = &w.stand;
        let id = |p: V2, y: f32, s: P3| Self::mat(v3(p, y), v2(1.0, 0.0), s, V2::ZERO);
        if self.on(ENGINE, 4.0) {
            // A drum with rings that turn faster while it works.
            let on = s.act >= PREPARE;
            let k = (s.engine / RULES.engine).clamp(0.0, 1.0);
            let col = if s.engine_hit > 0.0 && (t * 6.0).fract() < 0.5 { 0xffffff } else { mix(0xff5a4a, 0x6fd8ff, k) };
            let spin = t * if s.act == SWARM { 3.0 } else if on { 1.2 } else { 0.3 };
            for i in 0..3 {
                let y = 0.35 + i as f32 * 0.75;
                self.ring(ENGINE, y + 0.6, 1.36, 1.5, rgba(col, 0.9), rgba(col, 0.9), 10, spin * if i % 2 == 0 { 1.0 } else { -1.0 }, 4.6);
            }
            self.glow(v3(ENGINE, 2.1), if on { 2.0 } else { 1.1 }, col, if on { 0.7 + 0.2 * (t * 5.0).sin() } else { 0.35 });
            if s.act == SWARM && self.on(PORTAL_AT, 60.0) { let a = 0.25 + 0.15 * (t * 11.0).sin(); self.line(v3(ENGINE, 2.0), v3(PORTAL_AT, 1.4), 0.1, 0.25, rgba(col, a), rgba(0xb070ff, a)) }
        }
        // The radio, the workbench, and what there is to find.
        if self.on(RADIO_AT, 2.0) && w.known[World::cell(RADIO_AT)] {
            self.draw(CUBE, 0, rgba(0x4a5661, 1.0), id(RADIO_AT, 0.4, [0.5, 0.4, 0.28]));
            self.draw(CUBE, 0, rgba(0x2f4a3a, 1.0), id(RADIO_AT, 1.0, [0.34, 0.2, 0.18]));
            self.line(v3(RADIO_AT + v2(0.25, 0.0), 1.2), v3(RADIO_AT + v2(0.4, 0.0), 2.1), 0.03, 0.02, rgba(0xc9d4e2, 1.0), rgba(0xc9d4e2, 1.0));
            if s.act == ATTACK { self.glow(v3(RADIO_AT, 1.3), 0.5, 0xffc14d, 0.4 + 0.4 * (t * 5.0).sin().max(0.0)) }
        }
        if self.on(BENCH_AT, 2.0) && w.known[World::cell(BENCH_AT)] {
            self.draw(CUBE, 0, rgba(0x7a5a3a, 1.0), id(BENCH_AT, 0.75, [0.85, 0.07, 0.42]));
            for x in [-0.7, 0.7] { self.draw(CUBE, 0, rgba(0x4a3a2a, 1.0), id(BENCH_AT + v2(x, 0.0), 0.34, [0.08, 0.34, 0.36])) }
            self.draw(CUBE, 0, rgba(0x8b93a0, 1.0), id(BENCH_AT + v2(0.3, 0.05), 0.9, [0.3, 0.07, 0.08]));
            self.draw(CUBE, 0, rgba(0xc0392b, 1.0), id(BENCH_AT + v2(-0.45, 0.0), 0.92, [0.16, 0.12, 0.16]));
        }
        for (k, &p) in CLUE_AT.iter().enumerate() {
            if !self.on(p, 2.0) || !w.known[World::cell(p)] { continue }
            let new = s.clues & 1 << k == 0;
            if k == 0 || k == 3 {
                // Somebody lies there: a soldier, or something that was none.
                let (a, b) = if k == 0 { (0x3a4656, 0x7a1f28) } else { (0x3a2a4a, 0x3f7a35) };
                self.disc(p, 0.03, 0.8, rgba(b, 0.85), rgba(b, 0.0), 10);
                if k == 3 { self.draw(CUBE, 0, rgba(0x9aa6b4, 1.0), id(p, 0.6, [0.9, 0.05, 0.5])) }
                let y = if k == 3 { 0.75 } else { 0.18 };
                self.draw(CUBE, 0, rgba(a, 1.0), Self::mat(v3(p, y), from_angle(0.5), [0.5, 0.14, 0.24], V2::ZERO));
                self.draw(CUBE, 0, rgba(mix(a, 0xffffff, 0.15), 1.0), Self::mat(v3(p + from_angle(0.5) * 0.62, y), from_angle(0.5), [0.14, 0.13, 0.14], V2::ZERO));
            } else { self.draw(CUBE, 0, rgba(if k == 1 { 0x8a5a2a } else { 0x556070 }, 1.0), id(p, 0.3, [0.3, 0.3, 0.24])); self.draw(CUBE, UNLIT, rgba(0xe8dcc0, 1.0), id(p, 0.63, [0.17, 0.03, 0.13])) }
            if new { self.glow(v3(p, 0.8), 0.8, 0x6fd8ff, 0.35 + 0.25 * (t * 4.0).sin()) }
        }
        if s.south { for h in HOLES { if self.on(h, 3.0) { self.disc(h, 0.04, 2.2, rgba(0x030206, 1.0), rgba(0x1a1210, 0.2), 14); self.glow(v3(h, 0.3), 1.8, 0xb040ff, 0.3 + 0.15 * (t * 3.0).sin()) } } }
        if w.swarm.n == 0 { return }
        for b in w.swarm.bugs.iter().filter(|b| b.live) {
            if !self.on(b.p, 0.6) || !w.view[World::cell(b.p)] { continue }
            let fat = b.kind == FAT;
            let k = if fat { 1.9 } else { 1.0 };
            let f = if b.v.len2() > 0.2 { b.v.norm() } else { from_angle(b.wob) };
            let n = f.perp();
            // Legs flicker below, a shell above, and two eyes in front.
            let kick = b.wob.sin() * 0.1;
            let leg = rgba(0x140a18, 0.95);
            let at = |x: f32, y: f32, z: f32| v3(b.p + f * (x * k) + n * (y * k), z * k);
            self.quad([at(0.2 + kick, 0.36, 0.05), at(0.08, 0.0, 0.16), at(0.2 - kick, -0.36, 0.05), at(-0.22, 0.0, 0.1)], [leg; 4]);
            // The second pair of legs and the eyes are for those close by.
            let close = fat || (b.p - w.pl.p).len2() < if w.swarm.n > 200 { 25.0 } else { 90.0 };
            if close { self.quad([at(-0.24 - kick, 0.34, 0.05), at(0.0, 0.0, 0.16), at(-0.24 + kick, -0.34, 0.05), at(-0.06, 0.0, 0.12)], [leg; 4]) }
            let (back, side) = if fat { (0x8a3f6a, 0x3a1430) } else { (0x5f3a86, 0x24123a) };
            self.quad([at(0.3, 0.0, 0.2), at(0.0, 0.17, 0.22), at(-0.3, 0.0, 0.2), at(0.0, -0.17, 0.22)], [rgba(back, 1.0), rgba(side, 1.0), rgba(side, 1.0), rgba(mix(back, 0xffffff, 0.2), 1.0)]);
            if !close { continue }
            let e = rgba(if fat { 0x9dff4a } else { 0xff7a3a }, 1.0);
            self.quad([at(0.3, 0.07, 0.24), at(0.21, 0.09, 0.24), at(0.21, -0.09, 0.24), at(0.3, -0.07, 0.24)], [e; 4]);
        }
    }
    /// The boxes on the telephone line, the wire between them, and the way out.
    fn wires(&mut self, w: &World, t: f32) {
        use crate::site::*;
        if !w.site.on || w.stand.on && w.stand.act != crate::stand::ATTACK { return }
        let wire = |g: &mut Self, a: V2, b: V2, ok: bool| {
            if a.y.max(b.y) < g.see[2] - 3.0 || a.y.min(b.y) > g.see[3] + 3.0 { return }
            let n = ((a - b).len() / 9.0).ceil().max(1.0) as i32;
            let col = if ok { rgba(0x10161c, 0.75) } else { rgba(0x10161c, 0.2) };
            for k in 0..n {
                let (p, q) = (a.lerp(b, k as f32 / n as f32), a.lerp(b, (k + 1) as f32 / n as f32));
                if !g.on(p, 10.0) { continue }
                let m = p.lerp(q, 0.5);
                g.line(v3(p, 2.3), v3(m, 1.9), 0.04, 0.04, col, col);
                g.line(v3(m, 1.9), v3(q, 2.3), 0.04, 0.04, col, col);
                if k > 0 { g.line(v3(p, 0.0), v3(p, 2.35), 0.1, 0.07, rgba(0x4a3a2a, 1.0), rgba(0x6a543c, 1.0)) }
            }
        };
        let boxes = w.boxes();
        for (k, &b) in boxes.iter().enumerate() {
            let ok = w.line(k);
            wire(self, w.watch.phones[k].p, b, ok);
            wire(self, b, boxes.get(k + 1).copied().unwrap_or(if w.stand.on { v2(21.0, 32.0) } else { v2(-8.0, -93.0) }), ok);
        }
        for (k, &p) in boxes.iter().enumerate().filter(|(_, p)| self.see[0] < p.x && self.see[1] > p.x && self.see[2] - 2.0 < p.y && self.see[3] + 2.0 > p.y).collect::<Vec<_>>() {
            let cut = w.site.cut[k];
            self.disc(p, 0.03, 0.8, rgba(0x05080d, 0.6), rgba(0x05080d, 0.0), 12);
            self.draw(CUBE, 0, rgba(if cut { 0x5a6a62 } else { 0xb8863a }, 1.0), Self::mat(v3(p, 0.0), v2(1.0, 0.0), [0.34, 1.25, 0.2], V2::ZERO));
            self.glow(v3(p, 1.4), 0.6, if cut { MINT } else { 0xffb03a }, if cut { 0.4 } else { 0.55 + 0.35 * (t * 4.0).sin() });
            self.ring(p, 0.06, 1.35, 1.45, rgba(if cut { MINT } else { 0xffc14d }, 0.5), rgba(if cut { MINT } else { 0xffc14d }, 0.5), 28, 0.0, 6.28319);
        }
        if w.site.got && self.on(EXIT, 4.0) { for k in 0..3 { let r = 3.0 * ((t * 0.5 + k as f32 / 3.0).fract()); self.ring(EXIT, 0.06, r, r + 0.12, rgba(MINT, 1.0 - r / 3.0), rgba(MINT, 1.0 - r / 3.0), 30, 0.0, 6.28319) } }
    }

    /// Lamps, fires and the beam of the light on the gun.
    fn lights(&mut self, w: &World, t: f32) {
        if !w.portal.live { return }
        for (i, l) in w.lamps.iter().enumerate().filter(|(_, l)| l.live) {
            tag!(self.set(LAMP, i));
            let front = l.p + l.n * 0.45;
            if !self.on(l.p, 1.0) || !w.view[World::cell(front)] { continue }
            let s = if l.n.x != 0.0 { [0.09, 0.1, 0.26] } else { [0.26, 0.1, 0.09] };
            let m = Self::mat(v3(l.p + l.n * 0.05, 1.5), v2(1.0, 0.0), s, V2::ZERO);
            if l.broken {
                self.draw(CUBE, 0, rgba(0x3a3f4a, 1.0), m);
                if (t * 1.7 + i as f32 * 2.3).sin() > 0.985 { self.glow(v3(front, 1.4), 0.6, 0x9fd0ff, 0.9) }
            } else {
                self.draw(CUBE, UNLIT, rgba(mix(0x5a4a30, 0xfff2cc, l.on), 1.0), m);
                self.glow(v3(l.p + l.n * 0.25, 1.5), 1.1, 0xffdca0, 0.42 * l.on);
            }
        }
        for (i, f) in w.fires.iter().enumerate().filter(|(_, f)| f.t > 0.0) {
            if !self.on(f.p, 2.0) || !w.view[World::cell(f.p)] { continue }
            tag!(self.set(FIRE, i));
            let k = f.t.min(1.0);
            self.disc(f.p, 0.03, 0.95, rgba(0x120806, 0.85 * k), rgba(0x120806, 0.0), 14);
            self.glow(v3(f.p, 0.5), 2.3, 0xff7a2a, (0.4 + 0.08 * (t * 17.0 + i as f32).sin()) * k);
            // Tongues that rise, shrink and start over: all in the one strip.
            for q in 0..11 {
                let h = (t * (1.3 + 0.13 * q as f32) + q as f32 * 0.37).fract();
                let p = f.p + from_angle(q as f32 * 2.4 + i as f32) * (0.55 * (q as f32 / 11.0).sqrt() * (1.0 - 0.5 * h)) + v2((t * 6.0 + q as f32).sin() * 0.06, 0.0);
                let s = (0.32 * (1.0 - h) + 0.12) * k * (1.0 - h * h * h * h);
                let (rt, u) = (self.r, self.u);
                let at = |x: f32, y: f32| add(add(v3(p, 0.15 + h * 1.4), rt, x * s), u, y * s);
                let sway = (t * 9.0 + q as f32 * 1.7).sin() * 0.35;
                let c = mix(0xfff0a0, 0xe8401a, (h * 1.3).min(1.0));
                self.quad([at(0.0, -0.8), at(0.72, 0.1), at(sway, 2.1), at(-0.72, 0.1)], [rgba(mix(c, 0xffffff, 0.4), 0.95), rgba(c, 0.9), rgba(0xd8340f, 0.25), rgba(c, 0.9)]);
            }
        }
        let p = &w.pl;
        tag!(self.set(TORCH, 0));
        if w.torch && p.alive && p.dash_t <= 0.0 {
            // Plain in the dark, hardly there under a lamp.
            let a = 0.2 * (1.0 - 0.75 * (w.lum[World::cell(p.p)] as f32 / 255.0).min(1.0));
            let from = p.p + p.face * 0.55;
            // The outer wall is not in the list of things that stop a bullet.
            let edge = |d: f32, p: f32, half: f32| if d.abs() < 0.001 { 99.0 } else { ((half * d.signum() - p) / d).max(0.0) };
            let far = |k: usize| { let d = p.face.rot(-0.34 + 0.085 * k as f32); let l = w.reach(p.p, d, crate::light::TORCH * 0.92, CHEST).min(edge(d.x, p.p.x, w.hw)).min(edge(d.y, p.p.y, w.hh)); (from + d * (l - 0.55).max(0.0), l) };
            let mut last = far(0);
            for k in 1..=8 {
                let next = far(k);
                let c = |l: f32| rgba(0xdcecff, a * (1.0 - l / crate::light::TORCH).max(0.0) * 0.8);
                self.quad([v3(from, 0.06), v3(last.0, 0.06), v3(next.0, 0.06), v3(from, 0.06)], [rgba(0xdcecff, a), c(last.1), c(next.1), rgba(0xdcecff, a)]);
                last = next;
            }
            self.glow(v3(from, 0.9), 0.35, 0xf0f8ff, 0.8);
        }
    }

    // ---- frame -----------------------------------------------------------

    pub fn frame(&mut self, w: &World, fx: &Fx, view: &View, guide: &Guide, t: f32, dt: f32) {
        self.d = 0;
        self.q = 0;
        self.ops_n = 0;
        self.floor_dirty = false;
        self.r = view.right;
        self.u = view.up;
        let b = view.bounds;
        self.see = [b[0] - 0.6, b[1] + if view.corner { 1.2 } else { 0.6 }, b[2] - 0.6, b[3] + if view.deep { 1.8 } else { 1.2 }];
        tag!(self.set(GROUND, 0));
        self.floor(w, fx, view, dt);

        let id = |p: P3, s: P3| Self::mat(p, v2(1.0, 0.0), s, V2::ZERO);
        self.draw(FLOOR, UNLIT | DOUBLE, 0, id([0.0; 3], [1.0; 3]));
        let rim = if fx.hurt > 0.0 { mix(0x3a4c66, 0xff4664, fx.hurt * 2.0) } else if w.cleared { mix(0x3a4c66, MINT, 0.6) } else { 0x3a4c66 };
        // The holodeck: its lines shine up through the joints of the floor.
        if w.range.bare() { self.draw(CUBE, UNLIT, rgba(0xa8812c, 1.0), id([0.0, -0.3, 0.0], [w.hw, 0.1, w.hh])) }
        tag!(self.set(RIM, 0));
        for (p, hx, hy) in [(v2(0.0, -w.hh - 0.25), w.hw + 0.5, 0.25), (v2(0.0, w.hh + 0.25), w.hw + 0.5, 0.25), (v2(-w.hw - 0.25, 0.0), 0.25, w.hh), (v2(w.hw + 0.25, 0.0), 0.25, w.hh)] {
            self.draw(CUBE, 0, rgba(rim, 1.0), id(v3(p, -0.05), [hx, if w.place[World::cell(w.pl.p)] == 0 { 0.7 } else { HIGH + 0.06 }, hy]));
        }
        if w.site.on {
            // The land goes on behind the outer wall, into the dark.
            let (a, b) = (rgba(0x0d1713, 1.0), rgba(0x0a0e18, 1.0));
            for (p, d, l) in [(v2(0.0, w.hh), v2(0.0, 1.0), w.hw), (v2(0.0, -w.hh), v2(0.0, -1.0), w.hw), (v2(w.hw, 0.0), v2(1.0, 0.0), w.hh), (v2(-w.hw, 0.0), v2(-1.0, 0.0), w.hh)] {
                let (p, s) = (p + d * 0.4, d.perp() * l);
                self.quad([v3(p - s, -0.04), v3(p + s, -0.04), v3(p + s * (1.0 + 16.0 / l) + d * 16.0, -0.04), v3(p - s * (1.0 + 16.0 / l) + d * 16.0, -0.04)], [a, a, b, b]);
            }
        }
        tag!(self.set(MARKS, 0));
        self.stains(w, fx);
        self.scorched(w);
        for (i, c) in w.cover.iter().enumerate().filter(|(_, c)| c.live) {
            if !c.known || !self.on(c.p, c.hx.max(c.hy) + 1.0) { continue }
            tag!(self.set(COVER, i));
            if c.look < 1.0 { self.imprint(w, c, i) }
            if c.look <= 0.02 { continue }
            let up = smooth(c.look) * smooth((w.rise * 1.9 - (i % 60) as f32 * 0.012).clamp(0.0, 1.0)).max(0.02);
            let (mesh, col) = match c.surf {
                Surf::Block => (CUBE, 0x5a7296), Surf::Tall => (CYL, 0x6d6fa8), Surf::Crate => (CRATE, 0xb08a58), Surf::Bumper => (CYL, 0x2f8f9d), Surf::Wall => (CUBE, 0x6a7fa6), Surf::Brick => (CUBE, 0xa8604c), Surf::Wood => (CUBE, 0xa9824f),
                Surf::Door => (CUBE, 0xd08a34), Surf::Steel => (CUBE, 0x9aa6bc), Surf::Desk => (CUBE, 0x94714c), Surf::Bed => (CUBE, 0x8fa6b4), Surf::Shelf => (CUBE, 0x5d5a72), Surf::Gear => (CRATE, 0x4a5064), Surf::Window => (CUBE, 0x6a7fa6),
                Surf::Fence => (CUBE, 0x8c97a3), Surf::Rock => (CYL, 0x7c8088), Surf::Tree => (CYL, 0x2f6b45), Surf::Truck => (CUBE, 0x6b7a58),
            };
            // Whatever can be stood on wears the player's green.
            let col = if c.surf == Surf::Block && c.h <= LOW + 0.01 { 0x4fa088 } else { col };
            let col = if c.flash > 0.0 { mix(col, 0xffffff, c.flash * 6.0) } else { col };
            // Things are as dim as the floor round them.
            let col = if w.portal.live {
                let (x, y) = (v2(c.hx + 0.55, 0.0), v2(0.0, c.hy + 0.55));
                let l = [c.p + x, c.p - x, c.p + y, c.p - y, c.p + x * 0.5 + y, c.p - x * 0.5 - y, c.p - x * 0.5 + y, c.p + x * 0.5 - y].iter().map(|&q| { let k = World::cell(q); if w.site.on && w.place[k] >= crate::level::OUTSIDE { w.light_at(q) + 0.42 } else if w.view[k] { w.light_at(q) } else { 0.0 } }).fold(0.0, f32::max);
                mix(col, 0x0a0e18, (1.0 - l * 1.15).clamp(0.0, 1.0) * if c.wall() || c.door() { 0.58 } else { 0.7 })
            } else { col };
            let squash = 1.0 - c.flash * 0.8;
            if matches!(c.surf, Surf::Fence | Surf::Tree | Surf::Rock | Surf::Truck) { self.outdoors(w, c, col, i); continue }
            if c.door() {
                // Two leaves that slide into the wall, with a stripe on top.
                let along = if c.hx > c.hy { v2(1.0, 0.0) } else { v2(0.0, 1.0) };
                let half = c.hx.max(c.hy) * 0.5;
                let thin = c.hx.min(c.hy) * if c.flash > 0.0 { 1.3 } else { 1.0 };
                for side in [-1.0, 1.0] {
                    let p = c.p + along * (side * (half + c.open * half * 1.75));
                    let half = half * (1.0 - 0.35 * c.open);
                    let s = |l: f32, y: f32, t: f32| if along.x > 0.0 { [l, y, t] } else { [t, y, l] };
                    self.draw(CUBE, 0, rgba(col, 1.0), id(v3(p, 0.0), s(half * 0.97, 1.36 * up, thin)));
                    let (mark, wd) = if c.locked && w.card { (0x5affb0, 0.45) } else if c.surf == Surf::Steel { (0xff4a3c, 0.45) } else { (0xffd98a, 0.16) };
                    // Its stripe lies on top, in the shared strip: a box each would
                    // be a draw each, and there are many doors.
                    let (q, l, n) = (p - along * (side * half * (0.92 - wd)), along * (half * wd), along.perp() * (thin * 1.15));
                    let ink = rgba(mark, 1.0);
                    self.quad([v3(q - l - n, 1.4 * up), v3(q + l - n, 1.4 * up), v3(q + l + n, 1.4 * up), v3(q - l + n, 1.4 * up)], [ink; 4]);
                    if along.x > 0.0 { let n = v2(0.0, thin * 1.15); self.quad([v3(q - l + n, 1.4 * up), v3(q + l + n, 1.4 * up), v3(q + l + n, 1.24 * up), v3(q - l + n, 1.24 * up)], [ink; 4]) }
                }
                continue;
            }
            if c.made { self.sandbags(c, col, up * squash, i) } else { self.draw(mesh, 0, rgba(col, 1.0), id(v3(c.p, 0.0), [c.hx * (2.0 - squash), c.h * up * squash, c.hy * (2.0 - squash)])) }
            if c.surf == Surf::Window {
                // Posts at both ends, a frame on top, and the pane in between.
                let along = if c.hx > c.hy { v2(1.0, 0.0) } else { v2(0.0, 1.0) };
                let half = c.hx.max(c.hy);
                let (out, top) = (along.perp() * 0.18, HIGH * up);
                for side in [-1.0, 1.0] { self.draw(CUBE, 0, rgba(col, 1.0), id(v3(c.p + along * (side * (half - 0.07)), 0.0), if along.x > 0.0 { [0.07, top, 0.2] } else { [0.2, top, 0.07] })) }
                let bar = |s: &mut Self, a: V2, b: V2, y: f32, w: f32, c: u32| s.line(v3(a, y), v3(b, y), w, w, c, c);
                let (a, b) = (c.p - along * (half - 0.14), c.p + along * (half - 0.14));
                if c.hp > 0 {
                    let pane = rgba(0x9fe4ff, 0.34);
                    self.quad([v3(a + out, top), v3(b + out, top), v3(b - out, top), v3(a - out, top)], [pane, rgba(0xe4f8ff, 0.5), pane, rgba(0x6fb8d8, 0.3)]);
                    let face = [rgba(0x9fe4ff, 0.3), rgba(0xe4f8ff, 0.42), rgba(0x6fb8d8, 0.2), rgba(0x6fb8d8, 0.2)];
                    self.quad([v3(a + out, top), v3(b + out, top), v3(b + out, c.h), v3(a + out, c.h)], face);
                    for o in [out, -out] { bar(self, a + o, b + o, top + 0.01, 0.035, rgba(0xd8f4ff, 0.85)) }
                } else {
                    // What is left of it on the sill.
                    for k in 0..7 { let q = a.lerp(b, (k as f32 + 0.5) / 7.0) + out * ((k * 5 % 7) as f32 / 3.5 - 1.0); let l = 0.07 + 0.05 * (k % 3) as f32; bar(self, q, q + from_angle(k as f32 * 2.1) * l, c.h * up + 0.02, 0.04, rgba(0xbdf3ff, 0.75)) }
                }
            }
            if matches!(c.surf, Surf::Brick | Surf::Wood) {
                // Courses of brick, or gaps between planks, on top and sides.
                let flat = c.hx > c.hy;
                let l = c.hx.max(c.hy);
                let step = if c.surf == Surf::Brick { 0.55 } else { 0.42 };
                let dark = mix(col, 0x1a100c, 0.45);
                let n = (l * 2.0 / step).round().max(1.0);
                for k in 1..n as i32 {
                    let a = k as f32 / n * 2.0 * l - l;
                    // In the shared strip of quads: a box each would be a draw each.
                    let (top, w) = (HIGH * up + 0.01, 0.028);
                    let at = |along: f32, out: f32, y: f32| v3(c.p + if flat { v2(a + along, out) } else { v2(out, a + along) }, y);
                    let t = c.hx.min(c.hy) + 0.012;
                    let ink = rgba(dark, 1.0);
                    self.quad([at(-w, -t, top), at(w, -t, top), at(w, t, top), at(-w, t, top)], [ink; 4]);
                    let low = rgba(mix(dark, 0x05070c, 0.4), 1.0);
                    for s in if flat { [t, t] } else { [-t, t] } { self.quad([at(-w, s, top), at(w, s, top), at(w, s, 0.0), at(-w, s, 0.0)], [low; 4]); if flat { break } }
                }
            }
            if c.surf == Surf::Bumper {
                let k = if c.flash > 0.0 { 1.0 } else { 0.55 };
                self.draw(RING, UNLIT | DOUBLE, rgba(mix(0x2f8f9d, 0x9ff6ff, k), 1.0), id(v3(c.p, c.h * up * squash + 0.02), [c.hx, 1.0, c.hy]));
            }
            if c.surf == Surf::Bed {
                // A pillow at one end.
                let d = if c.hx > c.hy { v2(c.hx * 0.68, 0.0) } else { v2(0.0, -c.hy * 0.7) };
                let n = c.hx.min(c.hy) * 0.72;
                self.draw(CUBE, 0, rgba(0xffffff, 1.0), id(v3(c.p + d, c.h * up), [n * if c.hx > c.hy { 0.4 } else { 1.0 }, 0.09, n * if c.hx > c.hy { 1.0 } else { 0.4 }]));
            }
            if c.surf == Surf::Desk {
                // A screen that is still on.
                let d = if c.hx > c.hy { v2(0.0, -c.hy * 0.45) } else { v2(-c.hx * 0.45, 0.0) };
                self.draw(CUBE, UNLIT, rgba(0x6fb8d8, 1.0), id(v3(c.p + d, c.h * up), if c.hx > c.hy { [0.2, 0.2, 0.03] } else { [0.03, 0.2, 0.2] }));
            }
            if c.surf == Surf::Gear {
                self.draw(RING, UNLIT | DOUBLE, rgba(0xffd24a, 1.0), id(v3(c.p, LOW * up + 0.03), [0.3, 1.0, 0.3]));
                self.glow(v3(c.p, 1.1), 0.75, 0xffd24a, 0.35 + 0.2 * (t * 5.0).sin());
            }
            // Contact shade on the floor.
            let s = rgba(0x05080d, 0.5);
            let e = rgba(0x05080d, 0.0);
            if c.round { self.ring(c.p, 0.03, c.hx * 0.9, c.hx + 0.45, s, e, 14, 0.0, 6.28319) } else {
                let (x, y, g) = (c.hx, c.hy, 0.4);
                let q = |a: f32, b: f32| v3(c.p + v2(a, b), 0.03);
                self.quad([q(-x, y), q(x, y), q(x + g, y + g), q(-x - g, y + g)], [s, s, e, e]);
                self.quad([q(-x, -y), q(x, -y), q(x + g, -y - g), q(-x - g, -y - g)], [s, s, e, e]);
                self.quad([q(x, -y), q(x, y), q(x + g, y + g), q(x + g, -y - g)], [s, s, e, e]);
                self.quad([q(-x, -y), q(-x, y), q(-x - g, y + g), q(-x - g, -y - g)], [s, s, e, e]);
            }
        }
        tag!(self.set(WIRES, 0));
        self.wires(w, t);
        tag!(self.set(SIGHT, 0));
        self.cones(w);
        self.lights(w, t);
        tag!(self.set(PORTAL, 0));
        if !w.site.on || w.stand.on { self.portal(w, t) }
        tag!(self.set(SIGNS, 0));
        self.telegraphs(w, guide, t);
        tag!(self.set(STAND, 0));
        self.gate(w, t);
        self.entities(w, guide.sel, t);
        tag!(self.set(EFFECTS, 0));
        self.effects(fx);
        tag!(self.set(SIGNS, 0));
        self.guides(w, guide, t);

        // Uploads. Static geometry goes once, dynamic geometry when it changed.
        if !self.sent {
            for k in 0..self.m.count {
                let (id, a, n) = self.m.table[k];
                let p = self.m.v[a as usize * VW..].as_ptr() as u32;
                self.op(id, 0, p, n, 0, 0);
            }
        }
        if self.floor_dirty || !self.sent {
            let (v, i) = (self.floor.as_ptr() as u32, self.idx.as_ptr() as u32);
            let n = self.tiles as u32;
            self.op(FLOOR, UNLIT << 1 | 8, v, n * 4, i, n * 6);
        }
        let (v, i) = (self.verts.as_ptr() as u32, self.idx.as_ptr() as u32);
        let (n, m) = ((self.q * 4) as u32, (self.q * 6) as u32);
        if n > 0 {
            self.op(FX, 2 | 4 | 8, v, n, i, m);
            self.draw(FX, TRANSLUCENT | UNLIT | DOUBLE, 0, id([0.0; 3], [1.0; 3]));
        }
        self.sent = true;
    }

    fn telegraphs(&mut self, w: &World, guide: &Guide, t: f32) {
        for e in w.en.iter().filter(|e| e.live && e.vis > 0.3) {
            let c = KIND_COL[e.kind as usize];
            if e.spawn > 0.0 {
                let k = 1.0 - (e.spawn / 0.95).clamp(0.0, 1.0);
                self.disc(e.p, 0.05, e.r * (0.4 + k), rgba(c, 0.1 + 0.35 * k), rgba(c, 0.05), 14);
                self.ring(e.p, 0.06, e.r * 1.9 - k * 0.7 * e.r, e.r * 2.05 - k * 0.7 * e.r, rgba(c, 0.8 * k), rgba(c, 0.8 * k), 5, t * 3.0, 5.0);
                continue;
            }
            let ram = (matches!(e.kind, CHARGER | DEMON) && e.state == C_TELL) || (e.kind == BOSS && e.state == 2);
            if ram {
                let k = 1.0 - (e.t / 0.7).clamp(0.0, 1.0);
                let l = if e.kind == BOSS { 11.0 } else { 9.0 };
                self.line(v3(e.p, 0.06), v3(e.p + e.aim * l * (0.35 + 0.65 * k), 0.06), e.r, e.r * 0.7, rgba(0xff8a3d, 0.5), rgba(0xff8a3d, 0.02));
            }
        }
        for e in w.en.iter().filter(|e| e.live && e.kind != BOSS && e.state == T_AIM && e.vis > 0.2) {
            // The aiming line is the warning: it says who shoots, and where.
            let over = e.blind || !w.los(e.p, w.prey(e), 0.6, 0.0);
            let l = w.reach(e.p, e.aim, if e.kind == TURRET { 18.0 } else { 14.0 }, if over { CHEST } else { 0.6 });
            let y = if over { 0.96 } else { 0.5 };
            let (from, to) = (v3(e.p + e.aim * e.r, y), v3(e.p + e.aim * l, y));
            if e.kind == SPITTER || e.kind == TURRET {
                // A laser gun glows brighter until it lets go.
                let k = 1.0 - (e.t / if e.kind == TURRET { 1.1 } else { 0.85 }).clamp(0.0, 1.0);
                self.line(from, to, 0.015 + 0.03 * k, 0.015 + 0.03 * k, rgba(0xff4060, 0.2 + 0.55 * k * k), rgba(0xff4060, 0.1 + 0.4 * k * k));
                self.glow(from, 0.2 + 0.5 * k, 0xff4060, 0.3 + 0.6 * k);
            } else { self.line(from, to, 0.026, 0.02, rgba(0x6dff8a, 0.46), rgba(0x6dff8a, 0.18)) }
        }
        for (k, h) in w.stand.heavy.iter().enumerate().filter(|(_, h)| h.warm > 0.0) {
            // The heavy beam of a bunker warming up: a line that gets thicker.
            let Some(e) = w.en.iter().find(|e| e.live && e.beat == crate::woods::BUNKER && (e.p.x > 0.0) == (k == 1)) else { continue };
            let (f, p) = (h.k(), h.muzzle(e.p));
            let to = p + h.aim * 32.0;
            self.line(v3(p, 0.98), v3(to, 0.98), 0.03 + 0.08 * f, 0.03 + 0.08 * f, rgba(0xff4060, 0.25 + 0.6 * f * f), rgba(0xff4060, 0.15 + 0.5 * f * f));
            self.glow(v3(p, 1.0), 0.5 + 1.2 * f, 0xff4060, 0.4 + 0.6 * f);
        }
        for b in w.bombs.iter().filter(|b| b.live) {
            let c = if b.owner == OWN_ENEMY { 0xff5fa2 } else { 0xffc14d };
            let k = (b.t / b.time).clamp(0.0, 1.0);
            let r = if b.owner == OWN_ENEMY { b.r * 0.85 } else { b.r };
            self.ring(b.target, 0.06, r - 0.1, r, rgba(c, 0.75), rgba(c, 0.75), 24, 0.0, 6.28319);
            self.disc(b.target, 0.05, r * k, rgba(c, 0.06), rgba(c, 0.3), 20);
        }
        for b in w.barrels.iter().filter(|b| b.live && b.fuse > 0.0) {
            let r = w.tune[BLAST_RADIUS] * 1.1;
            self.ring(b.p, 0.06, r - 0.08, r, rgba(0xff7a35, 0.6), rgba(0xff7a35, 0.6), 24, 0.0, 6.28319);
        }
        // Sectors of fire: the one being marked, and those that are asked about.
        if let Some(z) = guide.sector { self.sector(w, &z, 1.0) }
        for (m, &a) in w.mates.iter().zip(&guide.zones).filter(|(m, a)| **a > 0.02 && m.live && m.down <= 0.0 && m.zone.on) { self.sector(w, &m.zone, a) }
        if let Some((k, to)) = guide.send {
            // Who would go there once the button is let go.
            let p = w.mates[k].p;
            let r = 0.42 + 0.05 * (t * 9.0).sin();
            self.ring(to, 0.08, r, r + 0.09, rgba(0x8dffd0, 0.95), rgba(0x8dffd0, 0.95), 24, 0.0, 6.28319);
            if (to - p).len() > 1.4 { let d = (to - p).norm(); self.line(v3(p + d * 0.85, 0.1), v3(to - d * 0.5, 0.1), 0.05, 0.05, rgba(0x8dffd0, 0.15), rgba(0x8dffd0, 0.7)) }
        }
        if let Some(to) = guide.lob.filter(|_| !guide.big && guide.kind >= crate::traps::FLOOR) {
            // Where the mine or the wire would go.
            let (spot, left) = (w.trap_spot(guide.kind, to), if guide.kind == crate::traps::FLOOR { w.pl.mines } else { w.pl.wires });
            if let Some((a, b)) = spot {
                let c = rgba(if left > 0 && w.pl.lob_cd <= 0.0 { 0xffc14d } else { 0x77808a }, 0.9);
                if (b - a).len() > 0.1 { self.line(v3(a, crate::traps::WIRE_Z), v3(b, crate::traps::WIRE_Z), 0.05, 0.05, c, c) } else { self.ring(a, 0.07, 0.5, 0.62, c, c, 20, t, 6.28319) }
            }
        } else if let Some(to) = guide.lob {
            let left = if guide.big { 1 } else { [w.pl.nades, w.pl.flashes, w.pl.smokes][guide.kind as usize % 3] };
            let ready = if guide.big { w.pl.big_cd <= 0.0 && w.has_big() } else { w.pl.lob_cd <= 0.0 && (left > 0 || w.lab) };
            let c = if ready { 0xffc14d } else { 0x77808a };
            let r = w.tune[BLAST_RADIUS] * 0.88 * (1.0 + 0.22 * w.load.c(crate::perks::BIG_BOOM)) * if guide.big { 1.75 } else { 1.0 };
            self.ring(to, 0.07, r - 0.1, r, rgba(c, 0.9), rgba(c, 0.9), 28, t, 6.28319);
            self.disc(to, 0.05, r, rgba(c, 0.22), rgba(c, 0.05), 20);
        }
    }

    fn entities(&mut self, w: &World, sel: u8, t: f32) {
        let shade = |g: &mut Gfx, p: V2, r: f32, z: f32| {
            let a = 0.55 / (1.0 + z * 0.6);
            g.disc(p, 0.04, r * (1.25 + z * 0.12), rgba(0x03050a, a), rgba(0x03050a, 0.0), 12);
            if !w.portal.live { return }
            // The long one falls away from the brightest light.
            let (d, k) = w.shadow(p);
            if k < 0.08 { return }
            let n = d.norm().perp() * (r * 0.62);
            let l = w.reach(p, d.norm(), d.len() + r, 0.7);
            let (s, e) = (rgba(0x03050a, 0.5 * k.min(1.0)), rgba(0x03050a, 0.0));
            let far = p + d.norm() * l;
            g.quad([v3(p - n, 0.045), v3(p + n, 0.045), v3(far + n * 1.5, 0.045), v3(far - n * 1.5, 0.045)], [s, s, e, e]);
        };
        self.mates(w, &shade, sel, t);
        for e in w.en.iter().filter(|e| e.live && e.vis > 0.3) {
            if !self.on(e.p, 3.5) { continue }
            tag!(self.set(ENEMY, e.id as usize));
            shade(self, e.p, e.r, e.z);
            if w.portal.live && e.spawn <= 0.0 && human(e.kind) && !matches!(e.kind, ENGINEER | MEDIC) && !e.wound && e.state != T_GIVE && e.info > FIGHT {
                // Where they look, while they have not found you.
                let c = if e.spot > 0.05 { mix(0xffd84d, 0xff5a4a, e.spot) } else { 0x9fb4cc };
                let a = 0.10 + 0.25 * e.spot;
                let l = 3.2;
                for q in 0..4 {
                    let (a0, a1) = (e.face - 0.8 + q as f32 * 0.4, e.face - 0.4 + q as f32 * 0.4);
                    let (p0, p1) = (e.p + from_angle(a0) * w.reach(e.p, from_angle(a0), l, 0.6), e.p + from_angle(a1) * w.reach(e.p, from_angle(a1), l, 0.6));
                    self.quad([v3(e.p, 0.05), v3(p0, 0.05), v3(p1, 0.05), v3(e.p, 0.05)], [rgba(c, a), rgba(c, 0.0), rgba(c, 0.0), rgba(c, a)]);
                }
            }
            let k = e.kind as usize;
            let grow = if e.spawn > 0.0 { smooth(1.0 - e.spawn / 0.95) * 0.9 + 0.05 } else { 1.0 };
            let s = e.r / STATS[k].r * grow;
            let hop = if e.kind == IMP { 0.16 + 0.1 * (w.t * 4.0 + e.wob).sin() } else if e.kind == HOUND && e.v.len() > 1.0 { (w.t * 14.0 + e.wob).sin().abs() * 0.1 } else if e.kind == DRIFTER || e.kind == MITE || e.kind == SPLITTER { (w.t * 9.0 + e.wob).sin().abs() * 0.07 } else { 0.03 };
            let duck = w.low(e, w.pl.p) || e.wound;
            let wind = if duck { 0.3 } else if matches!(e.state, C_TELL | C_CAST) || (e.kind != BOSS && e.state == T_AIM) { 0.12 } else { 0.0 };
            let y = e.z + hop - if e.spawn > 0.0 { (1.0 - grow) * 0.4 } else { 0.0 };
            let lean = (e.v * 0.022).clamp_len(0.3) + if e.stun > 0.0 || e.state == C_DAZE { from_angle(t * 9.0) * 0.12 } else { V2::ZERO };
            let yaw = from_angle(if e.z > 0.05 { e.face + e.z * 2.4 } else { e.face });
            let hit = if e.flash > 0.0 { 1.0 } else { 0.0 };
            let sq = 1.0 - e.flash * 2.2 - wind;
            let legs = human(e.kind) && grow >= 1.0;
            let y = if legs { y + if duck { 0.08 } else { 0.3 * s } } else { y };
            if legs { self.legs(e.p, e.v, e.face, e.walk, e.z, y + 0.12, 0.17 * s, rgba(mix(KIND_COL[k], 0x10151f, 0.45), 1.0)) }
            let m = Self::mat(v3(e.p, y), yaw, [s * (2.0 - sq), s * sq, s * (2.0 - sq)], lean);
            let mut c = KIND_COL[k];
            if e.chill > 0.0 { c = mix(c, 0x9fe8ff, 0.6) }
            // Friends wear the squad's green.
            if !e.foe { c = mix(0x2fae86, c, 0.2) }
            // At the gate the helmet shows monsters, until it lets go. Each clue
            // makes it slip a little more often.
            let masked = w.stand.on && human(e.kind) && e.kind != TURRET;
            let slip = (t * 0.55 + e.id as f32 * 0.381).fract() < 0.03 * w.stand.clues.count_ones() as f32;
            let person = masked && (w.stand.clear > 0.25 + 0.05 * (e.id % 12) as f32 || slip && w.stand.act == crate::stand::ATTACK);
            if person { c = mix(0xe0cc98, KIND_COL[k], 0.14) } else if masked { c = mix(c, 0x5a0f30, 0.62) }
            if e.rank == crate::chief::ROBOT { c = 0x9fb0c4 } else if e.rank != 0 { c = 0xb0243a } else if e.elite { c = mix(c, 0xffe9a0, 0.45) }
            let dusk = if w.portal.live { (1.0 - w.light_at(e.p) * 1.4).clamp(0.0, 1.0) * 0.5 } else { 0.0 };
            let body = mix(mix(mix(c, 0x1a2230, 0.28), 0x0a0e18, dusk), 0xffffff, hit);
            self.draw(BODY + k as u32, if hit > 0.0 { UNLIT } else { 0 }, rgba(body, 1.0), m);
            let hot = if wind > 0.0 && !duck { 0.5 + 0.5 * (t * 40.0).sin() } else { 0.0 };
            self.draw(GLOW + k as u32, UNLIT, rgba(mix(match e.kind { GUARD => 0xff2433, MEDIC => 0xff4d5e, PRIEST => 0xe0b8ff, HOUND => 0xffa02e, IMP => 0xffe03a, DEMON => 0xff6a1e, TURRET => 0xff4060, _ => mix(c, 0xffffff, 0.45) }, 0xffffff, hit.max(hot)), 1.0), m);
            let fwd = from_angle(e.face);
            if person {
                // A face under a helmet.
                let q = e.p + fwd * 0.05;
                if w.swarm.n < 150 || (e.p - w.pl.p).len2() < 16.0 { self.draw(BALL, 0, rgba(0xe2b48c, 1.0), Self::mat(v3(q + fwd * 0.13, y + 0.86 * s), yaw, [0.21; 3], V2::ZERO)) }
                self.draw(BALL, 0, rgba(0x5b8fc4, 1.0), Self::mat(v3(q - fwd * 0.07, y + 0.9 * s), yaw, [0.23; 3], V2::ZERO));
            } else if masked {
                // Horns, and eyes like coals.
                for d in [-1.0, 1.0] {
                    let n = fwd.perp() * d;
                    self.line(v3(e.p + n * e.r * 0.5, y + 0.7 * s), v3(e.p + n * e.r * 1.25 + fwd * 0.34, y + 1.05 * s), 0.09, 0.015, rgba(0x2a0a1a, 1.0), rgba(0xe8c8b0, 1.0));
                    self.glow(v3(e.p + fwd * 0.26 + n * 0.12, y + 0.72 * s), 0.22, 0xff3a1e, 0.9);
                }
            }
            if e.kind == GUARD && e.spawn <= 0.0 && !person {
                // Two red eyes in the dark.
                self.glow(v3(e.p + fwd * 0.24, y + 0.72), if e.role == crate::squad::R_HUNT { 0.6 } else { 0.42 }, 0xff2433, 0.7);
            }
            if e.rank == crate::chief::ROBOT {
                // No face: a box with one red eye that sweeps, and an antenna.
                let q = e.p + fwd * 0.04;
                self.draw(CUBE, 0, rgba(mix(0x8796aa, 0xffffff, hit), 1.0), Self::mat(v3(q, y + 0.72), yaw, [0.2, 0.2, 0.26], V2::ZERO));
                let at = q + fwd * 0.21 + fwd.perp() * (0.14 * (t * 3.0 + e.id as f32).sin());
                let n = fwd.perp() * 0.07;
                self.line(v3(at - n, y + 0.93), v3(at + n, y + 0.93), 0.06, 0.06, rgba(0xff3020, 1.0), rgba(0xff3020, 1.0));
                self.glow(v3(at, y + 0.95), 0.5, 0xff3020, 0.8);
                self.line(v3(q - fwd * 0.1, y + 1.1), v3(q - fwd * 0.16, y + 1.5), 0.025, 0.015, rgba(0xc8d6e6, 1.0), rgba(0xff6a5a, 1.0));
            } else if e.rank != 0 && !person {
                // A cap, shoulder pads, and a cigar that glows.
                self.draw(CYL, 0, rgba(0x20242e, 1.0), Self::mat(v3(e.p, y + 0.92), yaw, [0.27, 0.12, 0.27], V2::ZERO));
                self.draw(CUBE, 0, rgba(0x11141b, 1.0), Self::mat(v3(e.p + fwd * 0.27, y + 0.92), yaw, [0.12, 0.03, 0.2], V2::ZERO));
                for s in [-1.0, 1.0] { let q = e.p + fwd.perp() * (0.46 * s); self.line(v3(q - fwd * 0.17, y + 0.66), v3(q + fwd * 0.17, y + 0.66), 0.13, 0.13, rgba(0xe0b040, 1.0), rgba(0xb08020, 1.0)) }
                let tip = e.p + fwd * 0.44 + fwd.perp() * 0.1;
                self.line(v3(e.p + fwd * 0.24 + fwd.perp() * 0.06, y + 0.72), v3(tip, y + 0.72), 0.035, 0.035, rgba(0x7a4a28, 1.0), rgba(0x7a4a28, 1.0));
                self.glow(v3(tip, y + 0.72), 0.3, 0xff8a30, 0.7 + 0.3 * (t * 2.0).sin());
            }
            if e.arm == 1 {
                self.draw(CUBE, 0, rgba(0x2b303c, 1.0), Self::mat(v3(e.p + fwd * (e.r + 0.28) + fwd.perp() * 0.16, y + 0.32), yaw, [0.42, 0.13, 0.06], V2::ZERO));
                self.draw(CUBE, UNLIT, rgba(0xffd24a, 1.0), Self::mat(v3(e.p + fwd * (e.r + 0.1) + fwd.perp() * 0.16, y + 0.45), yaw, [0.09, 0.05, 0.08], V2::ZERO));
            }
            if e.state == crate::sim::T_STAB {
                // The blade, raised.
                let k = (1.0 - e.t / 0.5).clamp(0.0, 1.0);
                let q = e.p + fwd.rot(0.9 - 0.9 * k) * (e.r + 0.35);
                self.line(v3(e.p + fwd * e.r, y + 0.7), v3(q, y + 0.9), 0.07, 0.02, rgba(0xffffff, 1.0), rgba(0xff5a4a, 1.0));
                self.glow(v3(q, y + 0.9), 0.5, 0xff5a4a, 0.9);
            }
            if e.state == T_GIVE {
                // Both hands up, and a white ring: not one to shoot.
                for s in [-1.0, 1.0] { let d = fwd.perp() * s; self.line(v3(e.p + d * e.r * 0.8, y + 0.55), v3(e.p + d * (e.r + 0.12), y + 1.35), 0.07, 0.06, rgba(body, 1.0), rgba(0xffffff, 1.0)) }
                self.ring(e.p, 0.07, e.r + 0.12, e.r + 0.24, rgba(0xffffff, 0.9), rgba(0xffffff, 0.9), 22, 0.0, 6.28319 * (e.t / 16.0).clamp(0.05, 1.0));
            }
            if e.kind == BOSS && e.state != 5 && e.spawn <= 0.0 {
                for q in 0..3 { let a = from_angle(e.wob + q as f32 * 2.0944); self.draw(PLATE, 0, rgba(mix(0xf2c14e, 0xffffff, hit * 0.5), 1.0), Self::mat(v3(e.p, y), a, [s; 3], V2::ZERO)) }
            }
            if e.elite && e.spawn <= 0.0 { self.ring(e.p, 0.06, e.r * 1.2, e.r * 1.4, rgba(0xffe08a, 0.8), rgba(0xffe08a, 0.0), 14, 0.0, 6.28319) }
            if e.radio && e.spawn <= 0.0 {
                // A walkie-talkie: an antenna, and waves while it is in use.
                let q = v3(e.p - from_angle(e.face) * 0.2, y + 0.75);
                self.board(add(q, self.u, 0.16), 0.022, 0.2, rgba(0xc8d6e6, 1.0));
                let on = e.msg_t > 0.0;
                self.board(add(q, self.u, 0.38), 0.05, 0.05, rgba(if on { 0x7fd4ff } else { 0xff6a5a }, 1.0));
                if on {
                    let k = 1.0 - e.msg_t / RADIO_TIME;
                    self.ring(e.p, 0.12, 0.62, 0.74, rgba(0x7fd4ff, 0.95), rgba(0x7fd4ff, 0.95), 18, -1.5708, 6.28319 * k);
                }
            }
            if w.portal.live && human(e.kind) && e.spawn <= 0.0 && e.state != T_GIVE {
                let q = v3(e.p, y + 1.7 * s.max(0.85));
                if e.state == crate::watch::T_CALL { self.sign(q, 0b111_101_010_111_111, 0.09, rgba(0xff5a4a, 0.6 + 0.4 * (t * 9.0).sin())) }
                else if e.wound { self.sign(q, 0b010_111_010_000_000, 0.09, rgba(0xff6a7a, 0.55 + 0.45 * (t * 7.0).sin())) }
                else if e.fear > e.nerve { self.sign(q, 0b010_010_111_111_010, 0.075, rgba(0x8fd0ff, 0.95)) } // sweat
                else if matches!(e.kind, ENGINEER | MEDIC) {}
                // Who moves up shows an arrow, who covers shows a bar.
                else if e.info < FIGHT && matches!(e.role, crate::squad::R_PUSH | crate::squad::R_HUNT) { self.sign(q, 0b010_111_101_010_111, 0.08, rgba(0xff8a3d, 1.0)) }
                else if e.info < FIGHT && e.role == crate::squad::R_COVER { self.sign(q, 0b000_111_111_000_000, 0.09, rgba(0xff5a4a, 1.0)) }
                else if e.info < 1.2 { self.sign(q, 0b010_010_010_000_010, 0.095, rgba(0xff5a4a, 1.0)) }
                else if e.info < FORGET && (e.kind != GUARD || e.info < FIGHT) || e.spot > 0.1 { self.sign(q, 0b110_001_010_000_010, 0.085, rgba(0xffd84d, 0.95)) }
            }
            if e.hp < e.max_hp && e.kind != BOSS && e.spawn <= 0.0 {
                let p = v3(e.p, y + 1.25 * s.max(0.8));
                let f = (e.hp / e.max_hp).clamp(0.0, 1.0);
                self.board(p, 0.42, 0.055, rgba(0x0b1018, 0.75));
                let q = add(p, self.r, -0.4 * (1.0 - f));
                self.board(q, 0.4 * f, 0.035, rgba(mix(c, 0xffffff, 0.3), 1.0));
            }
        }
        tag!(self.set(RECON, 0));
        self.recon(w, t);
        tag!(self.set(PHONES, 0));
        self.watch(w, t);
        tag!(self.set(AIR, 0));
        self.clouds(w, t);
        for b in w.barrels.iter().filter(|b| b.live) {
            if !self.on(b.p, 1.0) || !w.view[World::cell(b.p)] { continue }
            tag!(self.set(BARREL, crate::scene::place(&w.barrels, b)));
            shade(self, b.p, 0.45, 0.0);
            let lit = b.fuse > 0.0;
            let blink = lit && (b.fuse * 34.0).sin() > 0.0;
            let c = if blink { 0xffffff } else { 0xe0523a };
            let up = smooth(w.rise * 1.6);
            let s = if lit { 1.0 + 0.1 * (b.fuse * 34.0).sin() } else { 1.0 };
            let lean = (b.v * 0.03).clamp_len(0.35);
            self.draw(CYL, if blink { UNLIT } else { 0 }, rgba(c, 1.0), Self::mat(v3(b.p, 0.0), v2(1.0, 0.0), [0.4 * s, 0.82 * up, 0.4 * s], lean));
            self.draw(CYL, UNLIT, rgba(0xffc14d, 1.0), Self::mat(v3(b.p + lean * 0.35, 0.33 * up), v2(1.0, 0.0), [0.42 * s, 0.14, 0.42 * s], lean));
        }
        tag!(self.set(SHOTS, 0));
        for r in w.rockets.iter().filter(|r| r.live) {
            let d = r.v.norm();
            if r.kind != crate::rocket::ROCKET {
                let c = crate::rocket::ROUND_COL[r.kind as usize % 4];
                self.draw(BALL, UNLIT, rgba(c, 1.0), Self::mat(v3(r.p, r.z), d, [0.15, 0.1, 0.1], V2::ZERO));
                self.glow(v3(r.p, r.z + 0.05), 0.6, c, 0.7);
                continue;
            }
            self.draw(CUBE, 0, rgba(0x5d7050, 1.0), Self::mat(v3(r.p, r.z), d, [0.24, 0.12, 0.07], V2::ZERO));
            self.draw(CUBE, UNLIT, rgba(0xff5a3a, 1.0), Self::mat(v3(r.p + d * 0.26, r.z), d, [0.08, 0.1, 0.05], V2::ZERO));
            self.glow(v3(r.p - d * 0.4, r.z + 0.1), 0.8, 0xffa040, 0.9);
        }
        for h in w.picks.iter().filter(|h| h.live && w.view[World::cell(h.p)]) {
            if !self.on(h.p, 1.0) { continue }
            tag!(self.set(PICKUP, crate::scene::place(&w.picks, h)));
            shade(self, h.p, 0.35, 0.0);
            if h.t < 3.0 && (h.t * 8.0).sin() < 0.0 { continue }
            let bob = 0.05 * (t * 2.5 + h.p.x).sin();
            let flat = |x: f32, y: f32, z: f32, s: P3| Self::mat(v3(h.p + v2(x, z), y + bob), v2(1.0, 0.0), s, V2::ZERO);
            match h.kind {
                PK_HEART => {}
                PK_KIT => {
                    let m = Self::mat(v3(h.p, 0.35 + bob), from_angle(0.3), [1.0; 3], V2::ZERO);
                    self.draw(KIT, 0, rgba(0xf2f7f6, 1.0), m);
                    self.draw(CROSS, UNLIT, rgba(0xff4d5e, 1.0), m);
                    self.glow(v3(h.p, 0.4), 0.8, 0xff9aa8, 0.28);
                    continue;
                }
                PK_AMMO => {
                    // An olive box with rounds showing on top.
                    self.draw(CUBE, 0, rgba(0x6f7a3c, 1.0), flat(0.0, 0.12, 0.0, [0.34, 0.3, 0.22]));
                    for k in 0..3 { self.draw(CUBE, UNLIT, rgba(0xffcf5a, 1.0), flat(k as f32 * 0.17 - 0.17, 0.42, 0.0, [0.05, 0.1, 0.13])) }
                    self.glow(v3(h.p, 0.4), 0.7, 0xffcf5a, 0.3);
                    continue;
                }
                PK_VEST => {
                    self.draw(CUBE, 0, rgba(0x3f7fb8, 1.0), flat(0.0, 0.25, 0.0, [0.27, 0.42, 0.13]));
                    for k in [-1.0, 1.0] { self.draw(CUBE, 0, rgba(0x2c5d8a, 1.0), flat(0.19 * k, 0.67, 0.0, [0.08, 0.14, 0.12])) }
                    self.glow(v3(h.p, 0.5), 0.9, 0x5fb4ff, 0.35);
                    continue;
                }
                PK_TURNER => {
                    self.draw(CYL, 0, rgba(0x8a5cc8, 1.0), flat(0.0, 0.2, 0.0, [0.1, 0.5, 0.1]));
                    self.draw(RING, UNLIT | DOUBLE, rgba(0xe0b0ff, 1.0), Self::mat(v3(h.p, 0.74 + bob), from_angle(t * 2.0), [0.24, 1.0, 0.24], V2::ZERO));
                    self.glow(v3(h.p, 0.6), 1.0, 0xc070ff, 0.4 + 0.15 * (t * 4.0).sin());
                    continue;
                }
                PK_PLANS => {
                    self.draw(CUBE, UNLIT, rgba(0x5aa0ff, 1.0), Self::mat(v3(h.p, 0.6 + bob), from_angle(t), [0.42, 0.05, 0.3], V2::ZERO));
                    self.draw(CUBE, UNLIT, rgba(0xffffff, 1.0), Self::mat(v3(h.p, 0.66 + bob), from_angle(t), [0.34, 0.02, 0.22], V2::ZERO));
                    self.glow(v3(h.p, 0.7), 1.7, 0x5aa0ff, 0.6 + 0.2 * (t * 4.0).sin());
                    self.ring(h.p, 0.06, 0.7, 0.8, rgba(0x9fc8ff, 0.9), rgba(0x9fc8ff, 0.9), 20, 0.0, 6.28319);
                    continue;
                }
                PK_PARTS => {
                    self.draw(CUBE, 0, rgba(0xd08a34, 1.0), Self::mat(v3(h.p, 0.4 + bob), from_angle(t), [0.24, 0.16, 0.24], V2::ZERO));
                    let d = from_angle(t + 0.7) * 0.3;
                    self.line(v3(h.p - d, 0.75 + bob), v3(h.p + d, 0.75 + bob), 0.08, 0.08, rgba(0xc9d4e2, 1.0), rgba(0xc9d4e2, 1.0));
                    self.glow(v3(h.p, 0.5), 0.9, 0xffc14d, 0.4);
                    continue;
                }
                PK_SHIELD => {
                    self.draw(CYL, 0, rgba(0x3a6f92, 1.0), flat(0.0, 0.2, 0.0, [0.16, 0.3, 0.16]));
                    for k in 0..2 { self.draw(RING, UNLIT | DOUBLE, rgba(0x9fe8ff, 1.0), Self::mat(v3(h.p, 0.45 + 0.3 * k as f32 + bob), from_angle(t * 2.0), [0.42, 1.0, 0.42], V2::ZERO)) }
                    self.glow(v3(h.p, 0.6), 1.6, 0x7fdcff, 0.6 + 0.2 * (t * 4.0).sin());
                    continue;
                }
                PK_CARD => {
                    let m = Self::mat(v3(h.p, 0.55 + bob), from_angle(t * 1.6), [0.34, 0.05, 0.22], V2::ZERO);
                    self.draw(CUBE, UNLIT, rgba(0x7fe0ff, 1.0), m);
                    self.draw(CUBE, UNLIT, rgba(0xffffff, 1.0), Self::mat(v3(h.p, 0.61 + bob), from_angle(t * 1.6), [0.34, 0.02, 0.05], V2::ZERO));
                    self.glow(v3(h.p, 0.6), 1.5, 0x5fd0ff, 0.6 + 0.2 * (t * 4.0).sin());
                    self.ring(h.p, 0.06, 0.6, 0.68, rgba(0x7fe0ff, 0.9), rgba(0x7fe0ff, 0.9), 20, 0.0, 6.28319);
                    continue;
                }
                k => {
                    // A weapon, turning slowly.
                    let k = (k - PK_ARM) as usize % ARMS.len();
                    let a = from_angle(t * 1.1);
                    let (l, wd) = GUNS[k];
                    self.draw(CUBE, 0, rgba(GUN_COL[k], 1.0), Self::mat(v3(h.p, 0.5 + bob), a, [l * 1.35, 0.13, wd * 1.4], V2::ZERO));
                    self.draw(CUBE, 0, rgba(0x3a2c22, 1.0), Self::mat(v3(h.p - a * l * 0.8, 0.38 + bob), a, [0.09, 0.16, wd * 1.2], V2::ZERO));
                    self.ring(h.p, 0.06, 0.46, 0.56, rgba(0xffdf79, 0.8), rgba(0xffdf79, 0.0), 14, 0.0, 6.28319);
                    self.glow(v3(h.p, 0.5), 1.0, 0xffdf79, 0.32);
                    continue;
                }
            }
            self.draw(HEART, UNLIT, rgba(0xff7d9c, 1.0), Self::mat(v3(h.p, 0.55 + 0.1 * (t * 3.0).sin()), from_angle(t * 1.8), [1.0; 3], V2::ZERO));
        }
        tag!(self.set(SHOTS, 0));
        for b in w.bombs.iter().filter(|b| b.live) {
            shade(self, b.p, 0.3, b.z);
            let c = if b.owner == OWN_ENEMY { 0xff5fa2 } else { 0xffc14d };
            self.draw(BALL, UNLIT, rgba(mix(c, 0xffffff, 0.3 + 0.3 * (t * 30.0).sin()), 1.0), Self::mat(v3(b.p, b.z + 0.2), v2(1.0, 0.0), [if b.big { 0.42 } else { 0.2 }; 3], V2::ZERO));
            self.glow(v3(b.p, b.z + 0.2), if b.big { 1.1 } else { 0.6 }, c, 0.45);
        }
        for d in w.discs.iter().filter(|d| d.live) {
            shade(self, d.p, d.r, 0.45);
            let c = heat_col(d.banks);
            let dir = d.v.norm();
            let k = (d.v.len() * 0.006).min(0.22);
            self.draw(PUCK, UNLIT, rgba(mix(c, 0xffffff, 0.25), 1.0), Self::mat(v3(d.p, 0.37), dir, [d.r * (1.0 + k), 0.16, d.r * (1.0 - k)], V2::ZERO));
            // Tapered ribbon through the sampled positions.
            for i in 0..TRAIL - 1 {
                let (a, b) = (d.trail[i], d.trail[i + 1]);
                if (a - b).len2() < 1e-4 { continue }
                let f = |i: usize| 1.0 - i as f32 / (TRAIL - 1) as f32;
                self.line(v3(a, 0.42), v3(b, 0.42), d.r * f(i), d.r * f(i + 1), rgba(c, 0.62 * f(i)), rgba(c, 0.62 * f(i + 1)));
            }
            self.glow(v3(d.p, 0.5), 0.85 + 0.12 * d.banks.min(5) as f32, c, 0.42);
        }
        for b in w.shots.iter().filter(|b| b.live) {
            let back = b.p - b.v * 0.026;
            use crate::forge::*;
            let c = if b.banks > 0 { 0xff9a4d } else { CORE_COL[b.core as usize % CORES] };
            // Each core flies in its own way: a comet, a crooked spark, a
            // small seed, a long thin ray, hardly anything.
            let (tail, wide, shine): (f32, f32, f32) = match b.core { EMBER => (1.3, 2.1, 0.8), STORM => (1.2, 1.0, 0.8), HYDRA => (0.7, 1.1, 0.8), NEEDLE => (2.6, 0.6, 0.9), HUSH => (0.6, 0.6, 0.25), _ => (1.0, 1.0, 0.55) };
            let back = b.p - (b.p - back) * tail;
            let tip = if b.core == HUSH { 0xb8c4d0 } else { 0xffffff };
            if b.core == STORM {
                let n = (b.p - back).perp() * (0.13 * (t * 90.0 + b.p.x * 7.0).sin());
                let mid = back.lerp(b.p, 0.5) + n;
                self.line(v3(b.p, b.z), v3(mid, b.z), 0.05, 0.045, rgba(tip, 1.0), rgba(c, 0.9));
                self.line(v3(mid, b.z), v3(back - n, b.z), 0.045, 0.02, rgba(c, 0.9), rgba(c, 0.0));
            } else { self.line(v3(b.p, b.z), v3(back, b.z), 0.05 * wide.min(1.4), 0.02, rgba(tip, if b.core == HUSH { 0.6 } else { 1.0 }), rgba(c, 0.0)) }
            self.line(v3(b.p, b.z - 0.01), v3(back, b.z - 0.01), 0.12 * wide, 0.05, rgba(c, shine), rgba(c, 0.0));
        }
        for o in w.orbs.iter().filter(|o| o.live) {
            let c = if o.friendly { MINT } else { match o.arm { 1 if o.from == 0 => 0xff8a2a, 2 => 0xc060ff, 1 => 0xffb04d, _ => 0xff5fa2 } };
            let p = v3(o.p, o.z);
            if o.from != 0 {
                let back = o.p - o.v * 0.055;
                self.disc(o.p, 0.04, 0.2, rgba(0x03050a, 0.4), rgba(0x03050a, 0.0), 6);
                self.line(p, v3(back, o.z), 0.17, 0.05, rgba(c, 0.8), rgba(c, 0.0));
                self.line(add(p, [0.0, 1.0, 0.0], 0.01), v3(back, o.z + 0.01), 0.08, 0.02, rgba(0xffffff, 1.0), rgba(c, 0.0));
                self.glow(p, 0.34, c, 0.8);
                continue;
            }
            self.disc(o.p, 0.04, 0.3, rgba(0x03050a, 0.45), rgba(0x03050a, 0.0), 8);
            self.glow(p, 0.55, c, 0.7);
            self.glow(p, 0.25, 0xffffff, 1.0);
            self.glow(p, 0.2, 0xffffff, 1.0);
        }
        tag!(self.set(PLAYER_IS, 0));
        self.player(w, shade, t);
    }

    /// Whoever changed sides, in the player's colour.
    /// Mines that were found, the drone, and the route that was suggested.
    fn recon(&mut self, w: &World, t: f32) {
        let id = |p: P3, s: P3| Self::mat(p, v2(1.0, 0.0), s, V2::ZERO);
        for m in w.recon.mines.iter().filter(|m| m.live && m.known && (m.own || w.known[World::cell(m.p)])) {
            if !self.on(m.p, 1.0) { continue }
            let hot = m.fuse >= 0.0 || (t * 1.6 + m.p.x).fract() < 0.25;
            if m.own {
                // The player's: green, and a wire is a thin red beam.
                let wire = (m.end - m.p).len() > 0.1;
                let z = crate::traps::WIRE_Z;
                if wire {
                    let c = rgba(0xff4a3a, 0.55 + 0.25 * (t * 5.0).sin());
                    self.line(v3(m.p, z), v3(m.end, z), 0.03, 0.03, c, c);
                    for q in [m.p, m.end] { self.draw(CUBE, 0, rgba(0x35564a, 1.0), id(v3(q, z - 0.12), [0.1, 0.24, 0.1])); self.glow(v3(q, z), 0.35, 0xff4a3a, 0.6) }
                } else {
                    self.draw(CYL, 0, rgba(0x35564a, 1.0), id(v3(m.p, 0.0), [0.28, 0.08, 0.28]));
                    self.draw(CYL, UNLIT, rgba(if hot { MINT } else { 0x1c4a3e }, 1.0), id(v3(m.p, 0.08), [0.09, 0.05, 0.09]));
                    self.ring(m.p, 0.05, 0.52, 0.58, rgba(MINT, 0.55), rgba(MINT, 0.55), 18, 0.0, 6.28319);
                }
                continue;
            }
            self.draw(CYL, 0, rgba(0x3a4048, 1.0), id(v3(m.p, 0.0), [0.3, 0.1, 0.3]));
            self.draw(CYL, UNLIT, rgba(if hot { 0xff3b2e } else { 0x6a1c18 }, 1.0), id(v3(m.p, 0.1), [0.1, 0.05, 0.1]));
            self.ring(m.p, 0.05, 0.56, 0.64, rgba(0xff5a4a, 0.6), rgba(0xff5a4a, 0.6), 18, 0.0, 6.28319);
            if hot { self.glow(v3(m.p, 0.2), 0.7, 0xff3b2e, 0.7) }
        }
        let d = &w.recon.drone;
        if d.live && self.on(d.p, 1.5) {
            let y = 1.5 + 0.08 * (t * 3.0).sin();
            self.draw(CUBE, 0, rgba(if d.seen > 0.1 && (t * 9.0).fract() < 0.5 { 0xff8a6a } else { 0x8dffd0 }, 1.0), id(v3(d.p, y), [0.16, 0.06, 0.16]));
            for k in 0..4 { let q = d.p + from_angle(t * 0.7 + 0.785 + k as f32 * 1.5708) * 0.3; self.ring(q, y + 0.1, 0.1, 0.15, rgba(0xdff8ff, 0.8), rgba(0xdff8ff, 0.8), 10, t * 20.0, 4.6) }
            self.ring(d.p, 0.05, 0.3, 0.42, rgba(0x05080d, 0.35), rgba(0x05080d, 0.0), 12, 0.0, 6.28319);
        }
        // Arrows on the floor that run toward the goal.
        let mut way = [V2::ZERO; TRAIL_MAX];
        let n = w.trail(&mut way);
        if n < 3 { return }
        let flow = (t * 2.2) % 2.0;
        let mut k = 1.0 + flow;
        while (k as usize) + 1 < n {
            let (a, b) = (way[k as usize], way[k as usize + 1]);
            let p = a.lerp(b, k.fract());
            // Straightened over a few steps, so that it does not zigzag.
            let f = (way[(k as usize + 2).min(n - 1)] - way[(k as usize).saturating_sub(1)]).norm();
            k += 2.0;
            if !self.on(p, 1.0) { continue }
            let fade = (1.0 - k / TRAIL_MAX as f32).clamp(0.25, 1.0) * ((k - 1.0) * 0.5).clamp(0.0, 1.0);
            let c = rgba(0xffd98a, 0.85 * fade);
            for s in [-1.0, 1.0] { self.line(v3(p + f * 0.22, 0.09), v3(p - f * 0.12 + f.perp() * (0.27 * s), 0.09), 0.055, 0.055, c, c) }
        }
        for q in w.recon.spots[..w.recon.spot_n].iter().filter(|_| w.recon.on) {
            let Some(i) = w.by_id(q.1) else { continue };
            if w.en[i].shown || !self.on(q.0, 1.0) { continue }
            self.ring(q.0, 0.08, 0.36, 0.46, rgba(0xff5a4a, 0.8), rgba(0xff5a4a, 0.8), 14, 0.0, 6.28319);
            self.ring(q.0, 0.08, 0.0, 0.12, rgba(0xff5a4a, 0.8), rgba(0xff5a4a, 0.8), 8, 0.0, 6.28319);
        }
    }
    /// Telephones on the walls, and how far the player's last sound went.
    fn watch(&mut self, w: &World, t: f32) {
        for (k, q) in w.watch.phones.iter().enumerate().filter(|(_, q)| q.live) {
            if !self.on(q.p, 1.5) || !w.known[World::cell(q.at)] { continue }
            let side = q.d.perp();
            let busy = w.watch.call > 0.0 && w.by_id(w.watch.caller).is_some_and(|i| w.en[i].n as usize == k);
            let seen = w.view[World::cell(q.at)];
            self.draw(CUBE, 0, rgba(0x9c2f2a, 1.0), Self::mat(v3(q.p + q.d * 0.09, 0.82), side, [0.2, 0.42, 0.09], V2::ZERO));
            // The handset, off the hook while somebody speaks.
            let up = if busy { 0.34 } else { 0.0 };
            self.draw(CUBE, 0, rgba(0x1a1d22, 1.0), Self::mat(v3(q.p + q.d * (0.23 + up), 1.1 + up * 0.6), side, [0.24, 0.08, 0.06], V2::ZERO));
            if !seen { continue }
            let c = if busy { 0xff3b2e } else { 0xffd98a };
            let k = if busy { 0.5 + 0.5 * (t * 14.0).sin() } else { 0.45 };
            self.draw(CUBE, UNLIT, rgba(c, 1.0), Self::mat(v3(q.p + q.d * 0.19, 0.9), side, [0.06, 0.06, 0.02], V2::ZERO));
            self.glow(v3(q.p + q.d * 0.3, 1.0), 0.8, c, 0.6 * k);
            if busy { self.ring(q.at, 0.12, 0.62, 0.74, rgba(0xff5a4a, 0.95), rgba(0xff5a4a, 0.95), 18, -1.5708, 6.28319 * (w.watch.call / crate::watch::CALL_TIME).min(1.0)) }
        }
        let (p, r, s) = w.watch.heard;
        if w.portal.live && s < 0.6 && w.alarm().0 < 2 {
            let k = s / 0.6;
            let c = rgba(0xe7eff5, 0.3 * (1.0 - k));
            self.ring(p, 0.07, r * k.sqrt() - 0.08, r * k.sqrt(), c, c, 40, 0.0, 6.28319);
        }
    }
    fn mates(&mut self, w: &World, shade: &impl Fn(&mut Gfx, V2, f32, f32), sel: u8, t: f32) {
        for (i, m) in w.mates.iter().enumerate().filter(|(_, m)| m.live) {
            tag!(self.set(MATE, i));
            let k = m.kind as usize;
            let crew = w.fighter(m);
            let who = &w.site.team[m.f as usize];
            let (big, own) = if crew { (BIG[who.body as usize], CREW[m.f as usize]) } else { (1.0, mix(0x2fae86, KIND_COL[k], 0.2)) };
            shade(self, m.p, 0.42 * big, 0.0);
            let down = m.down > 0.0;
            let hop = if m.kind == TURRET { 0.0 } else if m.v.len() > 0.5 { (m.walk * 3.14159).sin().abs() * 0.07 } else { 0.02 };
            let s = if down { [1.15 * big, 0.45, 1.15 * big] } else { [big, 0.5 + 0.5 * big, big] };
            let hop = if down || m.kind == TURRET { hop } else { hop + 0.3 };
            if i < MAX_MATES && sel & 1 << i != 0 { self.ring(m.p, 0.09, 0.78, 0.88, rgba(0xffffff, 0.95), rgba(0xffffff, 0.95), 28, 0.0, 6.28319) }
            let gun = m.kind == TURRET;
            if !down && !gun { self.legs(m.p, m.v, m.face, m.walk, 0.0, hop + 0.12, 0.17, rgba(0x1c4a3e, 1.0)) }
            let mat = Self::mat(v3(m.p, hop), from_angle(m.face), s, (m.v * 0.025).clamp_len(0.3));
            let hit = m.inv > 0.35;
            self.draw(BODY + k as u32, if hit { UNLIT } else { 0 }, rgba(if hit { 0xffffff } else { own }, 1.0), mat);
            self.draw(GLOW + k as u32, UNLIT, rgba(0xb8ffe4, 1.0), mat);
            let f = from_angle(m.face);
            if !down && !gun { let ((l, wd), c) = if crew { (GUNS[who.arm as usize], GUN_COL[who.arm as usize]) } else { ((0.3, 0.05), 0x8d9bb0) }; self.draw(CUBE, 0, rgba(c, 1.0), Self::mat(v3(m.p + f * (0.25 + l), 0.3 + hop), f, [l, 0.1, wd], V2::ZERO)) }
            let c = if down { 0xff5a6a } else { MINT };
            if down {
                self.sign(v3(m.p, 1.35), 0b010_111_010_000_000, 0.1, rgba(c, 0.55 + 0.45 * (t * 7.0).sin()));
                self.ring(m.p, 0.07, 0.75, 0.87, rgba(c, 0.8), rgba(c, 0.8), 24, -1.5708, 6.28319 * (m.down / if crew { crate::site::FALLEN } else { 30.0 }).min(1.0));
                if m.help > 0.0 { self.ring(m.p, 0.08, 0.92, 1.05, rgba(MINT, 1.0), rgba(MINT, 1.0), 24, -1.5708, 6.28319 * (m.help / if crew { 2.4 } else { 1.4 }).min(1.0)) }
            } else if gun {
                self.ring(m.p, 0.07, 0.6, 0.68, rgba(c, 0.75), rgba(c, 0.75), 20, -1.5708, 6.28319 * m.hp as f32 / 6.0);
                // What it covers.
                let a = (m.watch - m.p).angle();
                for s in [-1.2f32, 1.2] { let d = from_angle(a + s); self.line(v3(m.p + d * 0.8, 0.06), v3(m.p + d * 3.4, 0.06), 0.03, 0.03, rgba(MINT, 0.5), rgba(MINT, 0.0)) }
            } else if crew {
                let n = w.site.pack[m.f as usize].max_hp.max(1);
                let l = 6.28319 / n as f32;
                for i in 0..m.hp { self.ring(m.p, 0.07, 0.54 * big, 0.61 * big, rgba(c, 0.75), rgba(c, 0.75), 5, -1.5708 + i as f32 * l, l - 0.25) }
            } else { for i in 0..m.hp { self.ring(m.p, 0.07, 0.54, 0.61, rgba(c, 0.75), rgba(c, 0.75), 5, -1.4 + i as f32 * 2.0944, 1.8) } }
            if m.job == J_WALL || m.job == J_GUN { self.ring(m.job_p, 0.08, 0.5, 0.62, rgba(0xffc14d, 0.9), rgba(0xffc14d, 0.9), 24, -1.5708, 6.28319 * (m.build / BUILD).clamp(0.05, 1.0)) }
            if m.job == J_SCOUT { self.sign(v3(m.p, 1.75), if m.news { 0b010_111_101_000_000 } else { 0b111_101_111_001_000 }, 0.09, rgba(0xffd98a, 1.0)) }
            if m.hold && !gun { for k in 0..4 { self.ring(m.post, 0.06, 0.62, 0.72, rgba(MINT, 0.6), rgba(MINT, 0.6), 4, t * 0.8 + k as f32 * 1.5708, 0.8) } }
        }
    }
    /// What the scanner feels, drawn over everything that hides it.
    fn scanner(&mut self, w: &World, t: f32) {
        tag!(self.set(TERM, 0));
        self.term(w, t);
        // Things to read: a sheet, or the pale screen of a clock.
        for (k, p) in w.finds().into_iter().flatten() {
            if !self.on(p, 1.0) || !w.known[World::cell(p)] { continue }
            let clock = crate::finds::FINDS[k].clock;
            let turn = from_angle(0.35 + k as f32);
            if clock { self.draw(CUBE, 0, rgba(0x2a343c, 1.0), Self::mat(v3(p, 0.35), turn, [0.34, 0.35, 0.2], V2::ZERO)) }
            self.draw(CUBE, UNLIT, rgba(if clock { crate::style::CARD.edge } else { 0xe8dcc0 }, 1.0), Self::mat(v3(p, if clock { 0.72 } else { 0.05 }), turn, if clock { [0.28, 0.02, 0.15] } else { [0.24, 0.02, 0.17] }, V2::ZERO));
            self.glow(v3(p, 0.6), 0.6, crate::style::CARD.edge, 0.22 + 0.08 * (t * 2.0).sin());
        }
        tag!(self.set(SEEKER_IS, 0));
        self.seeker(w, t);
        self.heat(w, t);
        // Where somebody was last seen, or is heard: a red mist that spreads
        // and thins out.
        for (i, e) in w.en.iter().enumerate().filter(|(_, e)| e.live && e.foe && e.mist > 0.01) {
            if !self.on(e.mist_p, 4.0) { continue }
            let a = e.mist.min(1.0) * 0.3;
            for k in 0..5 {
                let d = from_angle(k as f32 * 1.2566 + i as f32 + t * 0.25 * if k % 2 == 0 { 1.0 } else { -1.0 });
                let far = e.mist_r * (0.35 + 0.2 * (t * 0.7 + k as f32 * 2.0).sin());
                self.glow(v3(e.mist_p + d * far, 0.3), e.mist_r * 0.85 + 0.3, 0xff2c34, a);
            }
        }
        // Somebody comes from where the player is not looking: ripples on that
        // side of the head.
        if w.sense > 0.0 && w.pl.alive {
            let a0 = w.sense_dir.angle();
            let c = mix(0xfff0a0, 0xff4a3a, ((w.sense - 0.4) * 1.8).clamp(0.0, 1.0));
            for k in 0..3 {
                let r = 0.95 + 0.27 * k as f32 + 0.05 * (t * 16.0 + k as f32).sin();
                let at = |j: usize| { let f = j as f32 / 8.0 - 0.5; v3(w.pl.p + from_angle(a0 + f * 1.25) * (r + if j % 2 == 0 { 0.08 } else { -0.08 }), 1.0) };
                let al = (w.sense * 1.6).min(1.0) * (1.0 - 0.25 * k as f32);
                for j in 0..8 { self.line(at(j), at(j + 1), 0.04, 0.04, rgba(c, al), rgba(c, al)) }
            }
        }
        // Who could be turned right now.
        let i = w.turnable();
        if i < MAX_ENEMIES {
            let e = &w.en[i];
            self.ring(e.p, 0.09, e.r + 0.28 + 0.06 * (t * 6.0).sin(), e.r + 0.42 + 0.06 * (t * 6.0).sin(), rgba(0xd890ff, 0.95), rgba(0xd890ff, 0.95), 20, 0.0, 6.28319);
            if w.pl.hold_t > 0.0 { self.ring(e.p, 0.1, e.r + 0.46, e.r + 0.56, rgba(0xf4e0ff, 0.95), rgba(0xf4e0ff, 0.95), 24, -1.5708, 6.28319 * (w.pl.hold_t / w.turn_time(i)).min(1.0)); self.line(v3(w.pl.p, 0.8), v3(e.p, 0.9), 0.05, 0.12, rgba(0xd890ff, 0.9), rgba(0xf4e0ff, 0.9)) }
        }
        if !w.scan || !w.portal.live || !w.load.has(crate::perks::DEEP_SCAN) { return }
        for b in w.blips.iter().filter(|b| b.1 > 0.0) {
            let k = b.1;
            self.glow(v3(b.0, 0.9), 0.75, 0x7dffb0, 0.75 * k);
            self.glow(v3(b.0, 0.9), 0.22, 0xffffff, k);
            let r = 0.3 + 0.9 * (1.0 - k);
            self.ring(b.0, 0.12, r, r + 0.07, rgba(0x7dffb0, 0.8 * k), rgba(0x7dffb0, 0.8 * k), 14, t, 6.28319);
        }
    }

    /// The computer on the wall: a green screen that wants something.
    fn term(&mut self, w: &World, t: f32) {
        let q = &w.term;
        if !q.live || !self.on(q.p, 2.0) || !w.known[World::cell(q.at)] { return }
        let seen = w.view[World::cell(q.at)];
        let col = if q.shut > 0.0 { 0xff4a3a } else if q.lock().is_none() { 0x6fd8ff } else { 0x5dffa0 };
        let side = q.d.perp();
        // A desk on the wall, and a screen that leans back so it can be read
        // from above.
        self.draw(CUBE, 0, rgba(0x4a5661, 1.0), Self::mat(v3(q.p + q.d * 0.2, 0.36), side, [0.52, 0.36, 0.2], V2::ZERO));
        let back = q.d * -0.8;
        self.draw(CUBE, 0, rgba(0x2a323a, 1.0), Self::mat(v3(q.p + q.d * 0.2, 1.0), side, [0.5, 0.27, 0.05], back));
        if !seen { return }
        let k = 0.75 + 0.25 * (t * 7.0).sin() * (t * 2.3).sin();
        let at = |y: f32, x: f32| v3(q.p + q.d * (0.27 - 0.8 * (y - 1.0)) + side * x, y + 0.03);
        self.draw(CUBE, UNLIT, rgba(col, 0.55 + 0.4 * k), Self::mat(at(1.0, 0.0), side, [0.43, 0.21, 0.02], back));
        for i in 0..3 {
            let l = 0.08 + 0.26 * ((t * 1.3 + i as f32 * 1.7).sin() * 0.5 + 0.5);
            self.draw(CUBE, UNLIT, rgba(0x04140c, 1.0), Self::mat(at(1.14 - 0.12 * i as f32, l - 0.36), side, [l, 0.025, 0.035], back));
        }
        // Keys on the desk.
        self.draw(CUBE, UNLIT, rgba(col, 0.8), Self::mat(v3(q.p + q.d * 0.33, 0.735), side, [0.3, 0.01, 0.05], V2::ZERO));
        self.glow(v3(q.p + q.d * 0.5, 0.9), 1.5, col, 0.3 * k);
        if w.at_term() || q.on { self.ring(q.at, 0.05, 0.5, 0.56, rgba(col, 0.8), rgba(col, 0.8), 18, 0.0, 6.28319) }
    }

    /// The seeker disc: its plan as a dashed line that runs, and its flight.
    fn seeker(&mut self, w: &World, t: f32) {
        let d = &w.seeker;
        if d.state == D_LOCK && d.path_n > 1 && d.n > 0 {
            let mut far = 0.0;
            for k in 1..d.path_n {
                // The first point is where the player was when it was planned.
                let (a, b) = (if k == 1 { w.pl.p } else { d.path[k - 1] }, if k + 1 == d.path_n { w.pl.p } else { d.path[k] });
                let l = (b - a).len();
                let n = (b - a).norm();
                let mut x = -((far - t * 5.0).rem_euclid(0.7));
                while x < l {
                    let (p, q) = (x.max(0.0), (x + 0.4).min(l));
                    if q > p { self.line(v3(a + n * p, 0.45), v3(a + n * q, 0.45), 0.05, 0.05, rgba(DISC_COL, 0.9), rgba(0xffffff, 0.9)) }
                    x += 0.7;
                }
                if l > 0.1 && k + 1 < d.path_n { self.ring(b, 0.44, 0.1, 0.18, rgba(DISC_COL, 0.9), rgba(DISC_COL, 0.9), 10, 0.0, 6.28319) }
                far += l;
            }
        }
        if matches!(d.state, D_FLY | D_BACK) {
            let spin = from_angle(t * 30.0);
            self.draw(PUCK, UNLIT, rgba(0xeafaff, 1.0), Self::mat(v3(d.p, 0.4), spin, [0.34, 0.14, 0.34], V2::ZERO));
            for k in 0..3 { let s = from_angle(t * 30.0 + k as f32 * 2.0944); self.line(v3(d.p + s * 0.3, 0.46), v3(d.p + s.rot(0.35) * 0.52, 0.46), 0.07, 0.01, rgba(DISC_COL, 1.0), rgba(0xffffff, 1.0)) }
            for i in 0..TRAIL - 1 {
                let (a, b) = (d.trail[i], d.trail[i + 1]);
                if (a - b).len2() < 1e-4 { continue }
                let f = |i: usize| 1.0 - i as f32 / (TRAIL - 1) as f32;
                self.line(v3(a, 0.42), v3(b, 0.42), 0.3 * f(i), 0.3 * f(i + 1), rgba(DISC_COL, 0.7 * f(i)), rgba(DISC_COL, 0.7 * f(i + 1)));
            }
            self.glow(v3(d.p, 0.5), 1.3, DISC_COL, 0.6);
        }
    }

    fn player(&mut self, w: &World, shade: impl Fn(&mut Gfx, V2, f32, f32), t: f32) {
        let p = &w.pl;
        if !p.alive { return }
        let g = p.ground;
        if g == 0.0 { shade(self, p.p, p.r, p.z) } else { self.disc(p.p, g + 0.03, p.r * 1.2, rgba(0x03050a, 0.5), rgba(0x03050a, 0.0), 12) }
        let dash = p.dash_t > 0.0;
        // Health sits in a ring under the player, discs orbit it, so the eye
        // never leaves the fight to read the numbers.
        let gap = 0.12;
        let arc = 6.28319 / p.max_hp as f32;
        for i in 0..p.max_hp {
            let on = i < p.hp;
            let c = if !on { rgba(0x5a6b80, 0.35) } else if p.hp <= if w.deadly { 1 } else { 2 } { rgba(0xff4664, 0.75 + 0.25 * (t * 9.0).sin()) } else { rgba(MINT, 0.85) };
            self.ring(p.p, g + 0.07, 0.6, 0.7, c, c, if p.max_hp < 5 { 10 } else { 4 }, -1.5708 + i as f32 * arc + gap * 0.5, arc - gap);
        }
        // The seeker disc circles its owner when it is charged.
        let cap = if w.lab { w.disc_cap() } else { 0 };
        if !w.lab && matches!(w.seeker.state, D_READY | D_LOCK) {
            let q = p.p + from_angle(t * if w.seeker.state == D_LOCK { 9.0 } else { 1.6 }) * 0.98;
            self.disc(q, p.z + 0.42, 0.17, rgba(0xffffff, 1.0), rgba(DISC_COL, 1.0), 10);
            if w.seeker.state == D_LOCK { self.glow(v3(q, p.z + 0.45), 0.6, DISC_COL, 0.7) }
        }
        for i in 0..cap {
            let a = t * 1.3 + i as f32 / cap as f32 * 6.28319;
            let q = p.p + from_angle(a) * 0.95;
            if i < p.ammo { self.disc(q, p.z + 0.42, 0.13, rgba(0xfff1c0, 1.0), rgba(AMBER, 1.0), 8) } else { self.ring(q, p.z + 0.42, 0.08, 0.12, rgba(0x8796a8, 0.45), rgba(0x8796a8, 0.45), 8, 0.0, 6.28319) }
        }
        if p.flow > 0.3 {
            let k = p.flow / 10.0;
            let c = mix(AMBER, 0xff62e0, k);
            self.ring(p.p, g + 0.08, 0.74, 0.8 + 0.05 * k, rgba(c, 0.95), rgba(c, 0.95), 24, -1.5708, 6.28319 * k);
        }
        if p.breath < 0.99 {
            // Breath, inside the ring of health.
            let c = if p.winded { rgba(0xff8a5a, 0.6 + 0.4 * (t * 8.0).sin()) } else { rgba(0xe8f6ff, 0.8) };
            self.ring(p.p, g + 0.07, 0.5, 0.56, c, c, 20, -1.5708, 6.28319 * p.breath);
        }
        if p.mag_t > 0.0 {
            let k = 1.0 - p.mag_t / w.reload_time();
            self.ring(p.p, p.z + 0.9, 0.3, 0.38, rgba(0xffe9b0, 0.95), rgba(0xffe9b0, 0.95), 16, -1.5708, 6.28319 * k);
        }
        if p.inv > 0.0 && !dash && (t * 26.0).sin() > 0.25 { return }
        // A person: legs stride under the hips the way they walk, while the
        // chest turns to where the gun points.
        if p.stance == crate::body::PRONE && !dash { return self.prone(w) }
        let v = p.v.len();
        let run = (v / w.tune[MOVE_SPEED].max(1.0)).min(1.7);
        let air = p.z > g;
        let (big, own) = if w.site.on { let me = w.site.me as usize; (BIG[w.site.team[me].body as usize], CREW[me]) } else { (1.0, MINT) };
        let lean = (p.v * if p.sprint { 0.045 } else { 0.028 }).clamp_len(0.5) - p.face * ((0.09 - p.up_t).max(0.0) * 2.0);
        let phase = p.walk * 3.14159;
        let hips = p.z + if dash || p.duck { 0.34 } else { 0.56 + 0.05 * run.min(1.3) * (phase * 2.0).sin() };
        let way = if v > 0.4 { p.v.norm() } else { p.face };
        let side = (way.perp() + p.face.perp() * 0.6 * way.dot(p.face).signum()).norm();
        let dark = rgba(0x3a8f80, 1.0);
        for k in [-1.0f32, 1.0] {
            let a = phase + if k > 0.0 { 3.14159 } else { 0.0 };
            // The foot swings forward in the air and goes back on the ground.
            let stride = if air || dash { 0.3 * k } else { 0.46 * run.min(1.4) * a.cos() };
            let lift = if air { 0.16 + 0.1 * k } else if v > 0.4 { 0.28 * run.min(1.4) * (-a.sin()).max(0.0) } else { 0.0 };
            let hip = v3(p.p + side * (0.13 * k), hips);
            let foot = v3(p.p + side * (0.15 * k) + way * stride, p.z + 0.07 + lift);
            let bend = way * (0.1 + 0.5 * lift + if p.duck { 0.16 } else { 0.0 });
            let knee = [(hip[0] + foot[0]) * 0.5 + bend.x, (hip[1] + foot[1]) * 0.5 + 0.03, (hip[2] + foot[2]) * 0.5 + bend.y];
            // Left leg 1 to 3, right leg 4 to 6.
            tag!(self.part(if k < 0.0 { 1 } else { 4 }));
            self.limb(hip, knee, 0.095, dark);
            tag!(self.part(if k < 0.0 { 2 } else { 5 }));
            self.limb(knee, foot, 0.08, dark);
            tag!(self.part(if k < 0.0 { 3 } else { 6 }));
            self.draw(CUBE, 0, rgba(0xc4d6e2, 1.0), Self::mat([foot[0] + way.x * 0.06, foot[1] - 0.07, foot[2] + way.y * 0.06], way, [0.16, 0.11, 0.09], V2::ZERO));
        }
        let m = Self::mat(v3(p.p, hips), if dash { p.dash_dir } else { p.face }, if p.duck { [big, 0.8, big] } else { [big, 1.0, big] }, lean);
        tag!(self.part(7));
        self.draw(PLAYER, 0, rgba(own, 1.0), m);
        let tall = if p.duck { 0.6 } else { 0.74 };
        tag!(self.part(8));
        self.draw(BALL, 0, rgba(0xeef6fa, 1.0), Self::mat(v3(p.p + lean * tall + p.face * 0.02, hips + tall), p.face, [0.19; 3], V2::ZERO));
        tag!(self.part(9));
        self.draw(PLAYER_GLOW, UNLIT, rgba(if p.lob_cd <= 0.0 { 0xffe9b0 } else { 0xd5fff0 }, 1.0), m);
        tag!(self.part(0));
        // The energy shield: a thin shell while it is charged, a broken ring
        // that closes while it is not.
        if w.load.has(crate::perks::SHIELD) && !w.site.on {
            if w.shield_t <= 0.0 {
                for k in 0..2 { let y = p.z + 0.25 + 0.55 * k as f32; self.ring(p.p, y, 0.52, 0.6, rgba(0x9fe8ff, 0.05), rgba(0x9fe8ff, 0.5 + 0.15 * (w.t * 3.0 + k as f32).sin()), 20, 0.0, 6.28319) }
            } else { self.ring(p.p, p.z + 0.25, 0.54, 0.59, rgba(0x9fe8ff, 0.3), rgba(0x9fe8ff, 0.3), 20, -1.5708, 6.28319 * (1.0 - w.shield_t / w.shield_time())) }
        }
        if w.chief.hum > 0.12 { let k = w.chief.hum / crate::chief::HUM; self.ring(p.p, 0.1, 9.0 * k - 0.15, 9.0 * k, rgba(0xd890ff, 0.0), rgba(0xd890ff, 0.4 * k), 40, 0.0, 6.28319) }
        // Armor shows while it holds.
        if w.deadly && p.hp > 1 && !dash {
            let y = hips + 0.2;
            tag!(self.part(10));
            self.draw(CUBE, 0, rgba(0x4a90d0, 1.0), Self::mat(v3(p.p + lean * 0.2, y), p.face, [0.2, 0.28, 0.22], lean));
        }
        tag!(self.part(0));
        // A swing of the knife, or of the sword, which is wider.
        if p.knife_t < 0.16 && p.weapon == SWORD {
            let k = p.knife_t / 0.16;
            self.ring(p.p, p.z + 0.62, 0.6, 1.75, rgba(0xffffff, 0.0), rgba(0xe8f6ff, 0.8 * (1.0 - k)), 8, p.face.rot(1.2 - 2.6 * k).angle(), 0.9);
        } else if p.knife_t < 0.16 {
            let k = p.knife_t / 0.16;
            let a = p.face.angle() + 1.1 - 2.2 * k;
            self.ring(p.p, p.z + 0.5, 0.45, 1.35, rgba(0xffffff, 0.0), rgba(0xe8f6ff, 0.9 * (1.0 - k)), 8, a, 0.9);
        }
        if p.hold_t > 0.0 {
            let k = p.hold_t / TURN_HOLD;
            self.ring(p.p, p.z + 1.0, 0.42, 0.54, rgba(0xd890ff, 1.0), rgba(0xd890ff, 1.0), 20, -1.5708, 6.28319 * k);
        }
        // The gun in hand, longer and thicker with each step up.
        tag!(self.part(11));
        if !dash && p.weapon == SWORD {
            // One blade: over the shoulder at rest, and round with the stroke.
            let k = (p.knife_t / 0.16).min(1.0);
            let back = ((p.knife_t - 0.16) / 0.2).clamp(0.0, 1.0);
            let way = p.face.rot(if k < 1.0 { 1.2 - 2.6 * k } else { -1.4 + 2.2 * back });
            let y = hips + if p.duck { 0.26 } else { 0.4 };
            let hand = p.p + lean * 0.4 + p.face * 0.2 + way * 0.2;
            let (l, fit) = (GUNS[SWORD].0 * (1.0 + 0.14 * w.mods[SWORD].lv[crate::forge::BARREL] as f32), w.mods[SWORD]);
            let tip = v3(hand + way * (l * 2.0), y + 0.1 + 0.5 * back);
            self.line(v3(hand, y + 0.12), tip, 0.075, 0.03, rgba(GUN_COL[SWORD], 1.0), rgba(0xffffff, 1.0));
            self.draw(CUBE, 0, rgba(0x2b303c, 1.0), Self::mat(v3(hand - way * 0.05, y + 0.06), way, [0.12, 0.08, 0.05], V2::ZERO));
            if fit.core != crate::forge::PLAIN { self.glow(tip, 0.25, crate::forge::CORE_COL[fit.core as usize % crate::forge::CORES], 0.9) }
            for s in [-1.0f32, 1.0] { tag!(self.part(if s < 0.0 { 12 } else { 13 })); self.limb(v3(p.p + lean * 0.5 + p.face.perp() * (0.3 * s), hips + if p.duck { 0.36 } else { 0.48 }), v3(hand, y + 0.08), 0.07, rgba(0x3fb894, 1.0)) }
            tag!(self.part(0));
        } else if !dash {
            let (l, wd) = GUNS[p.weapon];
            let kick = (0.09 - p.up_t).max(0.0) * 1.6;
let y = hips + if p.duck { 0.22 } else { 0.34 };
            let hand = p.p + lean * 0.4 + p.face * (0.3 - kick);
            // Running, the gun is carried low and swings with the arms.
            let sway = if p.sprint { p.face.perp() * (0.1 * phase.sin()) } else { V2::ZERO };
            // A longer barrel shows, and so does a core.
            let fit = w.mods[p.weapon];
            let l = l * (1.0 + 0.14 * fit.lv[crate::forge::BARREL] as f32);
            let low = y - if p.sprint { 0.1 } else { 0.0 };
            self.draw(CUBE, 0, rgba(GUN_COL[p.weapon], 1.0), Self::mat(v3(hand + sway + p.face * l, low), p.face, [l, 0.1, wd], V2::ZERO));
            if fit.core != crate::forge::PLAIN { self.glow(v3(hand + sway + p.face * (l * 1.2), low + 0.12), 0.2, crate::forge::CORE_COL[fit.core as usize % crate::forge::CORES], 0.9) }
            for k in [-1.0f32, 1.0] {
                let shoulder = v3(p.p + lean * 0.5 + p.face.perp() * (0.3 * k), hips + if p.duck { 0.36 } else { 0.48 });
                let grip = v3(hand + sway + p.face * if k > 0.0 { 0.02 } else { l * 0.9 }, y + 0.04 - if p.sprint { 0.1 } else { 0.0 });
                tag!(self.part(if k < 0.0 { 12 } else { 13 }));
                self.limb(shoulder, grip, 0.07, rgba(0x3fb894, 1.0));
            }
        }
        tag!(self.part(0));
        if dash { for i in 1..5 { self.glow(v3(p.p - p.dash_dir * (0.5 * i as f32), 0.4), 0.75, MINT, 0.42 / i as f32) } }
    }

    /// Smoke hangs in puffs that turn slowly; gas is green and lies lower.
    fn clouds(&mut self, w: &World, t: f32) {
        // Leaves and dust show where the wind goes, outdoors.
        if w.portal.live {
            let wind = w.blaze.wind;
            let (n, speed) = (wind.norm(), wind.len());
            for k in 0..18 {
                let k = k as f32;
                let at = |x: f32, s: f32| (x * s).fract();
                // Each crosses a square round the player in its own time.
                let h = (t * (0.05 + 0.055 * speed) * (0.8 + 0.4 * at(k, 0.37)) + at(k, 0.618)).fract();
                let q = w.pl.p + n * (h * 22.0 - 11.0) + n.perp() * ((at(k, 0.755) - 0.5) * 24.0 + (t * 1.3 + k).sin() * 0.3);
                if q.x.abs() > w.hw || q.y.abs() > w.hh || !w.view[World::cell(q)] || w.wind_at(q).len() < speed * 0.5 { continue }
                let a = (h * (1.0 - h) * 4.0) * (0.25 + 0.3 * speed.min(1.5)) * (0.3 + 0.7 * w.light_at(q).min(1.0));
                let y = 0.35 + 0.3 * (t * 2.0 + k * 1.9).sin();
                self.line(v3(q, y), v3(q + n * (0.12 + 0.16 * speed), y + 0.04), 0.035, 0.012, rgba(0xc9b98a, a), rgba(0xc9b98a, 0.0));
            }
        }
        for c in w.tactics.clouds.iter().filter(|c| c.live) {
            let r = c.r();
            if r < 0.05 || !self.on(c.p, 4.0) { continue }
            let l = 0.45 + 0.55 * w.light_at(c.p).min(1.0);
            let (col, a, top) = if c.gas { (mix(0x101a08, 0x9ccf4a, l), 0.34, 0.5) } else { (mix(0x20242c, 0xc3ccd4, l), 0.85, 1.25) };
            if c.haze {
                // Off a fire: brown, thin at the edges, and it leans as it rises.
                // Gray at first; the more burns, the blacker and denser.
                let col = mix(mix(0x24211f, 0x9a9590, l), mix(0x040404, 0x16130f, l), (c.soot * 1.25).min(1.0));
                let a = 0.5 + 0.3 * c.soot;
                let lean = w.wind_at(c.p) * 0.22;
                self.disc(c.p, 0.2, r, rgba(col, a * 0.8), rgba(col, 0.0), 12);
                for k in 0..4 {
                    let d = from_angle(k as f32 * 1.7 + t * 0.15 + c.long) * (r * 0.4) + lean * k as f32;
                    self.disc(c.p + d, 0.6 + 0.35 * k as f32, r * 0.75, rgba(col, a), rgba(col, 0.0), 10);
                }
                continue;
            }
            for k in 0..3 { let y = 0.12 + top * 0.55 * k as f32; self.disc(c.p, y, r * (1.0 - 0.1 * k as f32), rgba(col, a * 0.7), rgba(col, 0.0), 18) }
            for k in 0..9 {
                let d = from_angle(k as f32 * 0.698 + t * if k % 2 == 0 { 0.12 } else { -0.09 }) * (r * 0.52);
                self.disc(c.p + d, 0.3 + top * (0.35 + 0.12 * k as f32), r * 0.55, rgba(mix(col, 0xffffff, 0.04 * k as f32), a), rgba(col, 0.0), 12);
            }
        }
    }

    /// Flat on the ground, elbows and knees working.
    fn prone(&mut self, w: &World) {
        let p = &w.pl;
        let (f, s) = (p.face, p.face.perp());
        let crawl = (p.walk * 3.14159).sin() * 0.12;
        let (dark, sleeve) = (rgba(0x3a8f80, 1.0), rgba(0x3fb894, 1.0));
        // A box from one place to another: along and across the body, thick, high.
        // Its pieces are numbered from 21 in the export.
        #[cfg(scene)]
        let mut n = 20;
        let mut bar = |a: V2, b: V2, y: f32, wd: f32, h: f32, c: u32| {
            let (a, b) = (p.p + f * a.x + s * a.y, p.p + f * b.x + s * b.y);
            let d = b - a;
            tag!(self.part({ n += 1; n }));
            self.draw(CUBE, 0, c, Self::mat(v3((a + b) * 0.5, p.z + y), d.norm(), [d.len() * 0.5, h, wd], V2::ZERO));
        };
        for k in [-1.0f32, 1.0] {
            let c = crawl * k;
            bar(v2(-0.2, 0.12 * k), v2(-0.52 + c, 0.27 * k), 0.06, 0.09, 0.17, dark);
            bar(v2(-0.5 + c, 0.27 * k), v2(-0.92 + c, 0.2 * k), 0.05, 0.075, 0.14, dark);
            bar(v2(0.24, 0.27 * k), v2(0.66, 0.16 * k - 0.05), 0.08, 0.065, 0.14, sleeve);
        }
        bar(v2(-0.3, 0.0), v2(0.38, 0.0), 0.05, 0.24, 0.28, rgba(MINT, 1.0));
        if w.deadly && p.hp > 1 { bar(v2(-0.08, 0.0), v2(0.32, 0.0), 0.32, 0.2, 0.07, rgba(0x4a90d0, 1.0)) }
        let (l, wd) = GUNS[p.weapon];
        bar(v2(0.55, -0.05), v2(0.55 + l * 2.0, -0.05), 0.2, wd, 0.1, rgba(GUN_COL[p.weapon], 1.0));
        tag!(self.part(8));
        self.draw(BALL, 0, rgba(0xeef6fa, 1.0), Self::mat(v3(p.p + f * 0.5, p.z + 0.3), f, [0.17; 3], V2::ZERO));
    }

    fn effects(&mut self, fx: &Fx) {
        for r in fx.rings.iter().filter(|r| r.t < r.max) {
            let k = r.t / r.max;
            let e = 1.0 - (1.0 - k) * (1.0 - k);
            let rad = r.r * e;
            let wd = r.w * (1.0 - k);
            self.ring(r.p, r.z.max(0.09), (rad - wd).max(0.0), rad, rgba(r.col, 0.0), rgba(r.col, 0.95 * (1.0 - k)), 24, 0.0, 6.28319);
        }
        for b in fx.beams.iter().filter(|b| b.t < b.max) {
            let k = b.t / b.max;
            let own = b.max < 0.2;
            let d = b.b - b.a;
            let l = d.len();
            let n = d.norm();
            let a = (1.0 - k) * (1.0 - k);
            let wd = if own { 0.09 } else { 0.16 };
            self.line(v3(b.a, 0.6), v3(b.b, 0.6), wd * a, wd * a, rgba(b.col, 0.55 * a), rgba(b.col, 0.55 * a));
            self.line(v3(b.a, 0.61), v3(b.b, 0.61), 0.045 * a, 0.045 * a, rgba(0xffe0e4, a), rgba(0xffe0e4, a));
            // The dart inside the beam.
            let head = (b.t * 150.0).min(l + 3.0);
            let (h, tail) = (head.min(l), (head - 3.0).clamp(0.0, l));
            if h > tail { self.line(v3(b.a + n * h, 0.63), v3(b.a + n * tail, 0.63), 0.13, 0.03, rgba(0xffffff, 1.0), rgba(b.col, 0.0)); self.glow(v3(b.a + n * h, 0.6), 0.6, b.col, 0.9) }
        }
        for s in fx.shocks.iter().filter(|s| s.t < 0.34) {
            let k = s.t / 0.34;
            let rad = s.r * (1.0 - (1.0 - k) * (1.0 - k)) * 1.02;
            for i in 0..RAYS {
                let j = (i + 1) % RAYS;
                let (a, b) = (from_angle(i as f32 / RAYS as f32 * 6.28319), from_angle((i + 1) as f32 / RAYS as f32 * 6.28319));
                let (ra, rb) = (rad.min(s.reach[i]), rad.min(s.reach[j]));
                let (ia, ib) = ((ra - 0.7 * (1.0 - k)).max(0.0), (rb - 0.7 * (1.0 - k)).max(0.0));
                let (c0, c1) = (rgba(0xffb050, 0.05 * (1.0 - k)), rgba(0xfff0d0, 0.95 * (1.0 - k)));
                self.quad([v3(s.p + a * ia, 0.12), v3(s.p + a * ra, 0.12), v3(s.p + b * rb, 0.12), v3(s.p + b * ib, 0.12)], [c0, c1, c1, c0]);
            }
        }
        for b in fx.bolts.iter().filter(|b| b.t < 0.16) {
            let mut rng = Rng::new(b.seed as u64 + (b.t * 60.0) as u64);
            let a = 1.0 - b.t / 0.16;
            let mut p = b.a;
            let n = (b.b - b.a).norm().perp();
            for i in 1..=6 {
                let q = b.a.lerp(b.b, i as f32 / 6.0) + if i < 6 { n * rng.range(-0.35, 0.35) } else { V2::ZERO };
                self.line(v3(p, 0.65), v3(q, 0.65), 0.16, 0.16, rgba(0x59c8ff, 0.5 * a), rgba(0x59c8ff, 0.5 * a));
                self.line(v3(p, 0.67), v3(q, 0.67), 0.05, 0.05, rgba(0xffffff, a), rgba(0xffffff, a));
                p = q;
            }
        }
        for p in fx.part.iter().filter(|p| p.life > 0.0) {
            if !self.on(v2(p.p[0], p.p[2]), 1.0) { continue }
            let k = p.life / p.max;
            match p.kind {
                0 => {
                    // Sparks stretch along their motion.
                    let e = add(p.p, p.v, -0.028);
                    let s = p.size * k;
                    self.line(p.p, e, s, s * 0.2, rgba(mix(p.col, 0xffffff, k * 0.6), k.min(0.5) * 2.0), rgba(p.col, 0.0));
                }
                1 => self.board(p.p, p.size * (0.4 + 0.6 * k), p.size * (0.4 + 0.6 * k), rgba(p.col, (k * 2.5).min(1.0))),
                _ => self.glow(p.p, p.size * (2.2 - k), p.col, 0.4 * k),
            }
        }
        for n in fx.nums.iter().filter(|n| n.t < 0.65) {
            let k = n.t / 0.65;
            let y = n.z + 0.35 + 1.1 * (1.0 - (1.0 - k) * (1.0 - k));
            let pop = if n.t < 0.08 { 0.7 + n.t * 7.0 } else { 1.0 };
            self.digits(v3(n.p, y), n.v, n.s * 1.25 * pop, rgba(n.col, (2.4 - 2.4 * k).min(1.0)));
        }
    }

    fn guides(&mut self, w: &World, g: &Guide, t: f32) {
        if !w.pl.alive { return }
        self.scanner(w, t);
        let p = &w.pl;
        if g.aim {
            // How far a round may stray: two lines that close as the aim settles.
            let arm = &ARMS[p.weapon];
            let wide = if arm.pellets > 1 { 0.2 } else { (0.03 + 0.075 * p.spray) * arm.spread * (1.0 - p.focus) };
            let l = w.reach(p.p, p.held, 9.0, 0.6);
            for k in [-1.0, 1.0] {
                let d = p.held.rot(wide * k);
                self.line(v3(p.p + d * 0.9, 0.3), v3(p.p + d * l, 0.3), 0.018, 0.018, rgba(0xeafff6, 0.1 + 0.25 * p.focus), rgba(0xeafff6, 0.0));
            }
        }
        // A ring draws tight round whoever the aim rests on.
        if p.mark != 0 { if let Some(e) = w.en.iter().find(|e| e.live && e.foe && e.id == p.mark && e.vis > 0.3) {
            let done = p.focus >= 0.95;
            let r = e.r * 1.25 + 0.75 * (1.0 - p.focus);
            let c = if done { 0xff3b4a } else { 0xffffff };
            for k in 0..4 { self.ring(e.p, 0.08, r, r + if done { 0.12 } else { 0.07 }, rgba(c, 0.35 + 0.6 * p.focus), rgba(c, 0.35 + 0.6 * p.focus), 4, 0.785398 + k as f32 * 1.5708 - 0.45, 0.9) }
        } }
        // Where a barricade or a sentry gun would stand.
        if let Some(b) = &g.plan {
            let (to, d) = (b.p, b.way);
            let gun = matches!(b.job, crate::mate::J_GUN | crate::mate::J_OWN_GUN);
            let mine = b.job == crate::mate::J_OWN_MINE;
            let (hx, hy, top) = if gun { (0.4, 0.4, 0.8) } else if mine { (0.25, 0.25, 0.1) } else if crate::works::across(d) { (0.22, 0.95, LOW) } else { (0.95, 0.22, LOW) };
            let rgb = if b.ok { 0x7dffb8 } else { 0xff5a4a };
            let (c, side) = (rgba(rgb, 0.5 + 0.12 * (t * 5.0).sin()), rgba(rgb, 0.28));
            let q = |a: f32, b: f32, z: f32| v3(to + v2(a, b), z);
            // A see-through box of its size, so that it is clear what fits.
            self.quad([q(-hx, -hy, top), q(hx, -hy, top), q(hx, hy, top), q(-hx, hy, top)], [c; 4]);
            for (a, b) in [(v2(-hx, hy), v2(hx, hy)), (v2(-hx, -hy), v2(-hx, hy)), (v2(hx, -hy), v2(hx, hy))] { self.quad([q(a.x, a.y, top), q(b.x, b.y, top), q(b.x, b.y, 0.05), q(a.x, a.y, 0.05)], [side; 4]) }
            if gun {
                // What it covers, and an arrow the way it faces.
                let (n, far) = (10, 7.0);
                let edge = |k: i32, l: f32| v3(to + d.rot((k as f32 / n as f32 * 2.0 - 1.0) * crate::works::ARC) * l, 0.09);
                let (near, thin) = (rgba(rgb, 0.3), rgba(rgb, 0.02));
                for k in 0..n { self.quad([edge(k, 0.6), edge(k + 1, 0.6), edge(k + 1, far), edge(k, far)], [near, near, thin, thin]) }
            }
            if !mine {
                let (a, n) = (if gun { 0.7 } else { 0.35 }, d.perp());
                let c = rgba(0xffffff, 0.95);
                self.line(v3(to + d * a, 0.14), v3(to + d * (a + 0.8), 0.14), 0.07, 0.07, c, c);
                for s in [-1.0, 1.0] { self.line(v3(to + d * (a + 0.95), 0.14), v3(to + d * (a + 0.55) + n * (0.34 * s), 0.14), 0.07, 0.07, c, c) }
            }
        }
        if let Some(to) = g.lob.filter(|_| g.big || g.kind < crate::traps::FLOOR) {
            let tm = w.lob_time(to);
            let gr = w.tune[GRAVITY];
            let vz = 0.5 * gr * tm - 0.6 / tm;
            for i in 1..14 {
                let s = tm * i as f32 / 14.0;
                let p = w.pl.p.lerp(to, i as f32 / 14.0);
                let c = if w.pl.lob_cd <= 0.0 { 0xffc14d } else { 0x77808a };
                self.board(v3(p, 0.6 + w.pl.z + vz * s - 0.5 * gr * s * s), 0.07, 0.07, rgba(c, 0.85));
            }
        }
    }
}
