// Pictures for the interface. Each has a named place ("slot") and is optional:
// without one the code draws its own rectangles and text, so the game never
// depends on a picture. `scripts/art.py` packs `art/slots/*.png` into
// `art/bank.bin`, which is part of the module; nothing is loaded from outside.
// docs/art-contract.md is the agreement with whoever makes them.
use crate::ui::Ui;

/// Name, and size in CSS pixels. `scripts/art.py` reads this table.
pub const SLOTS: [(&str, u16, u16); 26] = [
    ("title-wordmark", 320, 88),
    ("title-backdrop", 640, 360),
    ("menu-row-idle", 134, 29),
    ("menu-row-lit", 134, 29),
    ("panel-paper", 330, 120),
    ("menu-icon-follow", 18, 18),
    ("menu-icon-stay", 18, 18),
    ("menu-icon-sector", 18, 18),
    ("menu-icon-with", 18, 18),
    ("menu-icon-attack", 18, 18),
    ("menu-icon-quiet", 18, 18),
    ("menu-icon-switch", 18, 18),
    ("menu-icon-barricade", 18, 18),
    ("menu-icon-sentry", 18, 18),
    ("menu-icon-drone", 18, 18),
    ("menu-icon-heal", 18, 18),
    ("menu-icon-scout", 18, 18),
    ("find-rfl-001", 72, 72),
    ("find-rfl-002", 72, 72),
    ("find-rfl-003", 72, 72),
    ("find-rfl-004", 72, 72),
    ("find-rfl-005", 72, 72),
    ("find-rfl-006", 72, 72),
    ("find-rfl-007", 72, 72),
    ("find-rfl-008", 72, 72),
    ("find-rfl-009", 72, 72),
];
pub const WORDMARK: usize = 0;
pub const BACKDROP: usize = 1;
pub const ROW: usize = 2;
pub const ROW_LIT: usize = 3;
pub const PAPER: usize = 4;
pub const ICONS: usize = 5;
pub const FINDS: usize = 17;

/// "RFLA", how many, then for each: slot, width, height, 0 (u16 each), start and
/// length (u32 each). A picture is 256 RGBA colours, then PackBits of indices.
static BANK: &[u8] = include_bytes!("../art/bank.bin");
const MOST: usize = 512;

fn u16_at(b: &[u8], o: usize) -> usize { b.get(o..o + 2).map_or(0, |x| x[0] as usize | (x[1] as usize) << 8) }

pub struct Art {
    /// Which are with the player, and how many of the bank were handled.
    have: u32, next: usize,
    op: [u32; 4],
    px: Vec<u8>,
}
impl Art {
    pub const fn new() -> Art { Art { have: 0, next: 0, op: [0; 4], px: Vec::new() } }
    /// Hands over one picture a frame, so that starting never stalls. Returns
    /// the address and length of the texture command, for the host's header.
    pub fn send(&mut self) -> (u32, u32) { self.send_from(BANK) }
    fn send_from(&mut self, bank: &[u8]) -> (u32, u32) {
        self.px = Vec::new();
        if bank.get(..4) != Some(b"RFLA") || self.next >= u16_at(bank, 4) { return (0, 0) }
        let e = 6 + self.next * 16;
        self.next += 1;
        let (slot, w, h) = (u16_at(bank, e), u16_at(bank, e + 2), u16_at(bank, e + 4));
        let (from, len) = (u16_at(bank, e + 8) | u16_at(bank, e + 10) << 16, u16_at(bank, e + 12) | u16_at(bank, e + 14) << 16);
        if slot >= SLOTS.len() || w == 0 || h == 0 || w > MOST || h > MOST { return (0, 0) }
        let Some(px) = bank.get(from..from + len).and_then(|d| unpack(d, w * h)) else { return (0, 0) };
        self.px = px;
        self.have |= 1 << slot;
        self.op = [1 | (slot as u32 + 1) << 16, w as u32 | (h as u32) << 16, 0, self.px.as_ptr() as usize as u32];
        (self.op.as_ptr() as usize as u32, 16)
    }
    pub fn has(&self, slot: usize) -> bool { self.have & 1 << slot != 0 }
    /// Draws one, or says that there is none, and then the caller draws instead.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, ui: &mut Ui, slot: usize, x: f32, y: f32, w: f32, h: f32, a: f32) -> bool {
        if self.has(slot) { ui.sprite(slot as u32 + 1, x, y, w, h, a) }
        self.has(slot)
    }
}

/// Colours and run lengths to RGBA. Anything damaged gives nothing.
fn unpack(d: &[u8], n: usize) -> Option<Vec<u8>> {
    let (pal, mut d) = (d.get(..1024)?, d.get(1024..)?);
    let mut out = Vec::with_capacity(n * 4);
    let mut put = |i: u8| { let k = i as usize * 4; out.extend_from_slice(&pal[k..k + 4]) };
    let mut left = n;
    while left > 0 {
        let k = d[..].first().copied()? as usize;
        let many = if k < 128 { k + 1 } else { 257 - k };
        if k == 128 || many > left { return None }
        if k < 128 { for &i in d.get(1..1 + many)? { put(i) } d = &d[1 + many..] } else { let i = *d.get(1)?; for _ in 0..many { put(i) } d = &d[2..] }
        left -= many;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bank(slot: u8, body: &[u8]) -> Vec<u8> {
        let mut b = b"RFLA".to_vec();
        b.extend([1, 0, slot, 0, 3, 0, 1, 0, 0, 0, 22, 0, 0, 0]);
        let len = 1024 + body.len();
        b.extend([len as u8, (len >> 8) as u8, 0, 0]);
        let mut pal = [0u8; 1024];
        pal[4..8].copy_from_slice(&[9, 8, 7, 255]);
        b.extend(pal);
        b.extend(body);
        b
    }
    #[test]
    fn a_picture_unpacks_once_and_a_damaged_one_is_left_out() {
        let mut a = Art::new();
        let b = bank(2, &[255, 1, 0, 0]);
        assert_eq!(a.send_from(&b).1, 16);
        assert_eq!((a.px.as_slice(), a.op[0], a.op[1]), (&[9, 8, 7, 255, 9, 8, 7, 255, 0, 0, 0, 0][..], 1 | 3 << 16, 3 | 1 << 16));
        assert!(a.has(2) && !a.has(3));
        assert_eq!((a.send_from(&b), a.px.len()), ((0, 0), 0), "sent twice, or kept in memory");
        for bad in [bank(2, &[255]), bank(2, &[3, 1, 1, 1, 1]), bank(99, &[254, 1]), b"RFL".to_vec()] {
            let mut a = Art::new();
            assert_eq!((a.send_from(&bad), a.have), ((0, 0), 0));
        }
    }
    #[test]
    fn the_bank_in_the_module_is_whole() {
        let mut a = Art::new();
        assert_eq!(&BANK[..4], b"RFLA");
        for _ in 0..u16_at(BANK, 4) { assert_eq!(a.send().1, 16) }
        assert_eq!(SLOTS[FINDS].0, "find-rfl-001");
        assert_eq!(SLOTS[ICONS].0, "menu-icon-follow");
    }
}
