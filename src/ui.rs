// HUD command builder with immediate-mode buttons. Text lives in two arenas:
// the host compares HUD bytes, not the strings they point to, so changed text
// must move to a new address or the player would keep showing the old frame.
use crate::math::V2;

const TEXT: usize = 8192;
#[derive(Clone, Copy)]
pub struct Hit { pub id: u16, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub nav: bool }
impl Hit { pub fn has(&self, p: V2) -> bool { p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h } }

pub struct Ui {
    pub ops: [u32; 6000],
    pub n: usize,
    text: [[u8; TEXT]; 2],
    len: [usize; 2],
    cur: usize,
    refs: [u16; 400],
    refs_n: usize,
    pub hits: [Hit; 64],
    pub hits_n: usize,
    pub focus: u16,
    pub hover: u16,
    pub keys: bool,
}

/// Small stack string for labels with numbers.
pub struct Txt { b: [u8; 120], n: usize }
impl Txt {
    pub const fn new() -> Txt { Txt { b: [0; 120], n: 0 } }
    pub fn s(mut self, s: &str) -> Txt {
        for &c in s.as_bytes() { if self.n < 120 { self.b[self.n] = c; self.n += 1 } }
        self
    }
    pub fn i(self, v: i64) -> Txt {
        let mut d = [0u8; 20];
        let mut k = 20;
        let mut x = v.unsigned_abs();
        loop { k -= 1; d[k] = b'0' + (x % 10) as u8; x /= 10; if x == 0 { break } }
        if v < 0 { k -= 1; d[k] = b'-' }
        let mut t = self;
        for &c in &d[k..] { if t.n < 120 { t.b[t.n] = c; t.n += 1 } }
        t
    }
    pub fn f(self, v: f32, dec: u32) -> Txt {
        let m = 10i64.pow(dec);
        let x = (v.abs() * m as f32).round() as i64;
        let t = if v < 0.0 && x > 0 { self.s("-") } else { self };
        let t = t.i(x / m);
        if dec == 0 { return t }
        let mut t = t.s(".");
        let mut p = m / 10;
        while p > 1 && x % m < p { t = t.s("0"); p /= 10 }
        t.i(x % m)
    }
    pub fn str(&self) -> &str { std::str::from_utf8(&self.b[..self.n]).unwrap_or("") }
}

pub const INK: u32 = 0xff_e7eff5; // style::TEXT, opaque
pub fn c(rgb: u32, a: f32) -> u32 { crate::mesh::rgba(rgb, a) }

impl Ui {
    pub fn begin(&mut self) {
        self.n = 0;
        self.refs_n = 0;
        self.hits_n = 0;
        self.cur ^= 1;
        self.len[self.cur] = 0;
    }
    pub fn end(&mut self) {
        let (a, b) = (self.cur, self.cur ^ 1);
        if self.len[a] == self.len[b] && self.text[a][..self.len[a]] == self.text[b][..self.len[b]] {
            // Same text as last frame: point back at the old arena.
            let (pa, pb) = (self.text[a].as_ptr() as usize as u32, self.text[b].as_ptr() as usize as u32);
            for i in 0..self.refs_n { let k = self.refs[i] as usize; self.ops[k] = self.ops[k].wrapping_sub(pa).wrapping_add(pb) }
            self.cur = b;
        }
    }
    fn push(&mut self, w: &[u32]) -> bool {
        if self.n + w.len() > self.ops.len() { return false }
        self.ops[self.n..self.n + w.len()].copy_from_slice(w);
        self.n += w.len();
        true
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: u32) {
        // Whole pixels keep edges crisp and unchanged frames identical.
        self.push(&[1, x.round().to_bits(), y.round().to_bits(), w.round().max(1.0).to_bits(), h.round().max(1.0).to_bits(), col]);
    }
    pub fn text(&mut self, align: u32, bold: bool, x: f32, y: f32, size: f32, col: u32, s: &str) {
        let k = self.cur;
        let b = s.as_bytes();
        let b = &b[..b.len().min(250)];
        let at = self.len[k];
        if at + b.len() > TEXT || self.refs_n >= self.refs.len() || b.is_empty() { return }
        self.text[k][at..at + b.len()].copy_from_slice(b);
        self.len[k] += b.len();
        let ptr = self.text[k][at..].as_ptr() as usize as u32;
        let head = 3 | align << 16 | (bold as u32 | 2) << 24;
        if self.push(&[head, x.round().to_bits(), y.round().to_bits(), size.to_bits(), col, ptr, b.len() as u32]) {
            self.refs[self.refs_n] = (self.n - 2) as u16;
            self.refs_n += 1;
        }
    }
    /// A picture the host has, by its number. Only the alpha of a tint counts in
    /// the player, so pictures carry their own colours.
    pub fn sprite(&mut self, tex: u32, x: f32, y: f32, w: f32, h: f32, a: f32) {
        self.push(&[2 | tex << 16, x.round().to_bits(), y.round().to_bits(), w.round().to_bits(), h.round().to_bits(), 0, 0, 1.0f32.to_bits(), 1.0f32.to_bits(), c(0xffffff, a), 0]);
    }
    /// Greedy wrap by an average glyph width; returns the height used.
    pub fn wrap(&mut self, align: u32, x: f32, y: f32, width: f32, size: f32, col: u32, s: &str) -> f32 {
        let max = (width / (size * 0.5)).max(6.0) as usize;
        let (mut a, mut last, mut line) = (0, 0, 0.0);
        let b = s.as_bytes();
        for i in 0..=b.len() {
            if i == b.len() || b[i] == b' ' {
                if i - a > max && last > a { self.text(align, false, x, y + line * size * 1.3, size, col, &s[a..last]); a = last + 1; line += 1.0 }
                last = i;
            }
        }
        if a < b.len() { self.text(align, false, x, y + line * size * 1.3, size, col, &s[a..]); line += 1.0 }
        line * size * 1.3
    }
    pub fn hit(&mut self, id: u16, x: f32, y: f32, w: f32, h: f32, nav: bool) {
        if self.hits_n < self.hits.len() { self.hits[self.hits_n] = Hit { id, x, y, w, h, nav }; self.hits_n += 1 }
    }
    pub fn lit(&self, id: u16) -> bool { self.hover == id || (self.keys && self.focus == id) }
    pub fn button(&mut self, id: u16, x: f32, y: f32, w: f32, h: f32, label: &str, size: f32, primary: bool) {
        let lit = self.lit(id);
        let bg = if primary { if lit { c(0xb4ffdc, 1.0) } else { c(crate::style::ACCENT, 1.0) } } else if lit { c(crate::style::CONTROL_LIT, 0.98) } else { c(crate::style::CONTROL, 0.94) };
        self.rect(x, y, w, h, bg);
        let ink = if primary { c(crate::style::ON_ACCENT, 1.0) } else { c(crate::style::TEXT, 1.0) };
        self.hit(id, x, y, w, h, true);
        if label.is_empty() { return }
        // No drop shadow on light buttons.
        self.text(1, true, x + w * 0.5, y + (h - size * 1.05) * 0.5, size, ink, label);
        if primary { let k = self.n - 7; self.ops[k] &= !(2 << 24) }
    }
    /// A button with a second line that says what it is.
    #[allow(clippy::too_many_arguments)]
    pub fn button2(&mut self, id: u16, x: f32, y: f32, w: f32, h: f32, label: &str, note: &str, size: f32, primary: bool) {
        let small = (size * 0.72).max(11.0).min((w - 8.0) / (note.len() as f32 * 0.5));
        self.button(id, x, y, w, h, "", size, primary);
        let y = y + (h - size * 1.15 - small * 1.2) * 0.5;
        for (s, y, bold, fs, rgb) in [(label, y, true, size, if primary { crate::style::ON_ACCENT } else { crate::style::TEXT }), (note, y + size * 1.25, false, small, if primary { 0x1d5a44 } else { 0x9fb3c6 })] {
            self.text(1, bold, x + w * 0.5, y, fs, c(rgb, 1.0), s);
            if primary { let k = self.n - 7; self.ops[k] &= !(2 << 24) }
        }
    }
    pub fn find(&self, p: V2) -> Option<Hit> { self.hits[..self.hits_n].iter().rev().find(|h| h.has(p)).copied() }
    /// Moves keyboard focus to the nearest control in a direction.
    pub fn nav(&mut self, dx: i32, dy: i32) {
        self.keys = true;
        let list = &self.hits[..self.hits_n];
        let Some(cur) = list.iter().find(|h| h.id == self.focus && h.nav).copied() else {
            if let Some(h) = list.iter().find(|h| h.nav) { self.focus = h.id }
            return;
        };
        let mid = |h: &Hit| (h.x + h.w * 0.5, h.y + h.h * 0.5);
        let (cx, cy) = mid(&cur);
        let mut best = (f32::MAX, self.focus);
        for h in list.iter().filter(|h| h.nav && h.id != cur.id) {
            let (x, y) = mid(h);
            let (along, off) = if dx != 0 { ((x - cx) * dx as f32, (y - cy).abs()) } else { ((y - cy) * dy as f32, (x - cx).abs()) };
            if along > 2.0 && along + off * 2.0 < best.0 { best = (along + off * 2.0, h.id) }
        }
        self.focus = best.1;
    }
}

impl Ui {
    pub fn network_notice(&mut self, cx: f32, y: f32, width: f32) -> f32 {
        let size = (width / 23.0).min(16.0);
        let step = size * 1.32;
        let bottom = y + step * 5.85;
        self.rect(cx - width * 0.5, y, width, bottom - y, c(0x050e18, 0.94));
        for (i, line) in [
            "Experimental",
            "Network play is in active development.",
            "Expect occasional lag, sync issues",
            "and other bugs. Solo play is more mature.",
            "Feedback and bug reports are welcome.",
        ].iter().enumerate() {
            let color = if i == 0 { 0xffcb70 } else { crate::style::TEXT };
            self.text(1, i == 0, cx, y + step * (0.38 + i as f32), size, c(color, 1.0), line);
        }
        bottom
    }
}
