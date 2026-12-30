// Camera: a tilted perspective view of a piece of the level about 25 by 15 m,
// or 15 by 25 upright, that follows the player and stops at the outer walls.
use crate::math::*;
use crate::sim::*;
use crate::tune::*;

pub struct View {
    pub vp: M4,
    pub eye: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub fwd: [f32; 3],
    pub w: f32,
    pub h: f32,
    pub px: f32, // CSS pixels per metre at the arena centre
    /// Trial: seen from a corner of the level instead of from its south side.
    pub corner: bool,
    /// The camera close by and lower, so that what is near looks larger.
    pub deep: bool,
    pub inset: [f32; 3], // left, right and bottom pixels taken by a panel
    key: [f32; 10],
    dist: f32,
    base: [f32; 4], // ndc scale and offset that fit the window of ground
    follow: V2,
    /// Ground on screen, as west, east, north and south edges.
    pub bounds: [f32; 4],
    /// The same as its corners, in order round it.
    pub edge: [V2; 4],
    half: V2, // metres from the middle of the free screen to its edges
}

fn perspective(fov: f32, aspect: f32) -> M4 {
    let f = 1.0 / (fov * 0.5).tan();
    let (n, fr) = (4.0, 140.0);
    [f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, (fr + n) / (n - fr), -1.0, 0.0, 0.0, 2.0 * fr * n / (n - fr), 0.0]
}

impl View {
    pub const fn new() -> View {
        View { vp: [0.0; 16], eye: [0.0; 3], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], fwd: [0.0, -1.0, 0.0], w: 1.0, h: 1.0, px: 30.0, corner: false, deep: false, inset: [0.0; 3], key: [0.0; 10], dist: 50.0, base: [1.0, 1.0, 0.0, 0.0], follow: V2::ZERO, bounds: [-HALF_W, HALF_W, -HALF_H, HALF_H], edge: [V2::ZERO; 4], half: v2(HALF_W, HALF_H) }
    }
    pub fn portrait(&self) -> bool { self.h > self.w * 1.05 }

    /// Screen right and down as ground directions: turned an eighth from a corner.
    fn turned(&self, d: V2) -> V2 { if self.corner { v2(d.x + d.y, d.y - d.x) * 0.70711 } else { d } }

    /// The other way: a ground direction as it lies on the screen.
    pub fn flat(&self, d: V2) -> V2 { if self.corner { v2(d.x - d.y, d.x + d.y) * 0.70711 } else { d } }

    fn raw_vp(&mut self, tilt: f32, dist: f32, at: V2) -> M4 {
        let yaw = if self.corner { v2(-0.70711, -0.70711) } else { v2(0.0, -1.0) }; // ground direction pointing up the screen
        let (s, c) = tilt.sin_cos();
        self.fwd = [yaw.x * c, -s, yaw.y * c];
        self.right = norm3(cross3(self.fwd, [0.0, 1.0, 0.0]));
        self.up = cross3(self.right, self.fwd);
        self.eye = [at.x - self.fwd[0] * dist, -self.fwd[1] * dist, at.y - self.fwd[2] * dist];
        let (r, u, f, e) = (self.right, self.up, self.fwd, self.eye);
        let view: M4 = [r[0], u[0], -f[0], 0.0, r[1], u[1], -f[1], 0.0, r[2], u[2], -f[2], 0.0, -dot3(r, e), -dot3(u, e), dot3(f, e), 1.0];
        mul4(&perspective(0.42, self.w / self.h), &view)
    }

    /// Refits when the screen or the camera settings change, then follows.
    /// `half` is half the size of the level.
    pub fn update(&mut self, w: f32, h: f32, tune: &Tune, focus: V2, level: V2, shake: V2, dt: f32) {
        self.w = w;
        self.h = h;
        let lean = tune[CAM_TILT] + if self.corner { 14.0 } else { 0.0 } + if self.deep { 17.0 } else { 0.0 };
        let tilt = (90.0 - lean).clamp(28.0, 88.0).to_radians();
        let top = if h > 480.0 { 58.0 } else { 40.0 };
        let bottom: f32 = if self.portrait() { 96.0 } else { 14.0 };
        let [il, ir, ib] = self.inset;
        let bottom = bottom.max(ib + 8.0);
        let zoom = tune[CAM_ZOOM];
        let key = [w, h, tilt, top, bottom, il, ir, zoom, self.corner as u8 as f32, self.deep as u8 as f32];
        // From far off the ground hardly narrows towards the back; from close by it does.
        let dist = if self.deep { 21.0 } else { 60.0 };
        if key != self.key {
            self.key = key;
            self.dist = dist;
            let m = self.raw_vp(tilt, dist, V2::ZERO);
            let win = if self.portrait() { v2(HALF_H, HALF_W) } else { v2(HALF_W, HALF_H) } + v2(0.55, 0.55);
            let (mut lo, mut hi) = (v2(9e9, 9e9), v2(-9e9, -9e9));
            for sx in [-1.0, 1.0] { for sy in [-1.0, 1.0] { for z in [0.0, 0.9] {
                let at = self.turned(v2(win.x * sx, win.y * sy));
                let q = project(&m, at.x, z, at.y);
                lo = v2(lo.x.min(q.x), lo.y.min(q.y));
                hi = v2(hi.x.max(q.x), hi.y.max(q.y));
            } } }
            // Free screen area in clip space.
            let (fx, fy0, fy1) = (1.0 - (16.0 + il + ir) / w, -1.0 + 2.0 * bottom / h, 1.0 - 2.0 * top / h);
            let s = ((2.0 * fx) / (hi.x - lo.x)).min((fy1 - fy0).max(0.4) / (hi.y - lo.y));
            let across = { let a = self.turned(v2(0.5, 0.0)); (project(&m, a.x, 0.0, a.y) - project(&m, -a.x, 0.0, -a.y)).len() } * w * 0.5;
            let along = { let a = self.turned(v2(0.0, 0.5)); (project(&m, a.x, 0.0, a.y) - project(&m, -a.x, 0.0, -a.y)).len() } * h * 0.5;
            // Small screens come closer, until a person is a readable size.
            let s = s * zoom * if il + ir + ib > 0.0 { 1.0 } else { (22.0 / (across * s).max(1.0)).clamp(1.0, 1.4) };
            self.px = across * s;
            self.half = v2(fx * w * 0.5 / self.px, (fy1 - fy0) * h * 0.25 / (along * s));
            let o = project(&m, 0.0, 0.0, 0.0);
            self.base = [s, s, (il - ir) / w - s * o.x, (fy0 + fy1) * 0.5 - s * o.y];
        }
        // Follows the player, but never far past the outer wall.
        let room = |half: f32, see: f32| (half + 0.7 - see).max(0.0);
        // From a corner the walls run across the screen, so it may look past them.
        let k = if self.corner { 0.45 } else { 1.0 };
        let (rx, ry) = (room(level.x, self.half.x * k), room(level.y, self.half.y * k));
        let want = v2(focus.x.clamp(-rx, rx), focus.y.clamp(-ry, ry));
        self.follow = if (want - self.follow).len() > 14.0 { want } else { self.follow.lerp(want, 1.0 - decay(5.5, dt)) };
        let m = self.raw_vp(tilt, dist, self.follow);
        let b = self.base;
        let t: M4 = [b[0], 0.0, 0.0, 0.0, 0.0, b[1], 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, b[2] + shake.x * 2.0 / w, b[3] + shake.y * 2.0 / h, 0.0, 1.0];
        self.vp = mul4(&t, &m);
        // Laid far back, the upper corners look over the horizon: the first
        // ground below that counts.
        let (mid, up) = (self.ground(v2(w * 0.5, h * 0.6), 0.0), v2(self.fwd[0], self.fwd[2]));
        let top = |x: f32| (0..10).map(|k| self.ground(v2(x, h * 0.05 * k as f32), 0.0)).find(|p| (*p - mid).dot(up) > 0.0 && (*p - mid).len() < 120.0).unwrap_or(mid + up * 60.0);
        let c = [top(0.0), top(w), self.ground(v2(0.0, h), 0.0), self.ground(v2(w, h), 0.0)];
        self.edge = [c[0], c[1], c[3], c[2]];
        self.bounds = [c.iter().fold(9e9, |a: f32, p| a.min(p.x)), c.iter().fold(-9e9, |a: f32, p| a.max(p.x)), c.iter().fold(9e9, |a: f32, p| a.min(p.y)), c.iter().fold(-9e9, |a: f32, p| a.max(p.y))];
    }

    /// The first and last x on screen between two lines across the ground.
    pub fn columns(&self, y0: f32, y1: f32) -> (f32, f32) {
        let mut r = (9e9f32, -9e9f32);
        for k in 0..4 {
            let (a, b) = (self.edge[k], self.edge[(k + 1) % 4]);
            let (a, b) = if a.y < b.y { (a, b) } else { (b, a) };
            if b.y < y0 || a.y > y1 { continue }
            for y in [a.y.max(y0), b.y.min(y1)] { let x = a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y).max(0.001)); r = (r.0.min(x), r.1.max(x)) }
        }
        if r.0 > r.1 { (0.0, 0.0) } else { r }
    }

    pub fn screen(&self, p: V2, z: f32) -> V2 {
        let q = project(&self.vp, p.x, z, p.y);
        v2((q.x * 0.5 + 0.5) * self.w, (0.5 - q.y * 0.5) * self.h)
    }

    /// Screen point to the ground plane at height `z`: solves the 2x2 system
    /// that the projection leaves once the height is fixed.
    pub fn ground(&self, s: V2, z: f32) -> V2 {
        let (nx, ny) = (s.x / self.w * 2.0 - 1.0, 1.0 - s.y / self.h * 2.0);
        let m = &self.vp;
        let row = |r: usize, n: f32| {
            (m[r] - n * m[3], m[8 + r] - n * m[11], -(m[4 + r] * z + m[12 + r] - n * (m[7] * z + m[15])))
        };
        let (a, b, e) = row(0, nx);
        let (c, d, f) = row(1, ny);
        let det = a * d - b * c;
        if det.abs() < 1e-9 { return V2::ZERO }
        v2((e * d - b * f) / det, (a * f - e * c) / det)
    }
    /// A screen direction as a world direction at the player's position.
    pub fn dir(&self, at: V2, d: V2) -> V2 {
        let s = self.screen(at, 0.45);
        (self.ground(s + d.norm() * 40.0, 0.45) - at).norm()
    }
}
pub fn project(m: &M4, x: f32, y: f32, z: f32) -> V2 {
    let w = m[3] * x + m[7] * y + m[11] * z + m[15];
    v2((m[0] * x + m[4] * y + m[8] * z + m[12]) / w, (m[1] * x + m[5] * y + m[9] * z + m[13]) / w)
}
