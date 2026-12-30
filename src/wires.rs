// The first half of getting into a computer: six pins joined by five wires in
// a tangle. Two pins at a time change places until no wire crosses another.

use crate::math::*;
use crate::sim::*;

pub const PINS: usize = 6;
/// The wire runs from the first pin to the last, by their own numbers.
pub const JOINS: usize = PINS - 1;
/// Which pin sits in each place round the ring, and the one picked up.
#[derive(Clone, Copy)]
pub struct Tangle { pub at: [u8; PINS], pub held: Option<u8>, pub done: bool, pub moves: u8 }
pub const TANGLE0: Tangle = Tangle { at: [0, 1, 2, 3, 4, 5], held: None, done: true, moves: 0 };

/// A place on the ring, for a ring of radius 1. The first is up on the left.
pub fn place(k: usize) -> V2 { from_angle(-2.0944 + k as f32 * 1.0472) }

impl Tangle {
    fn spot(&self, pin: u8) -> usize { self.at.iter().position(|&p| p == pin).unwrap_or(0) }
    /// The places a wire joins.
    pub fn wire(&self, k: usize) -> (usize, usize) { (self.spot(k as u8), self.spot(k as u8 + 1)) }
    /// Whether a wire crosses any other.
    pub fn crossed(&self, k: usize) -> bool {
        let (a, b) = self.wire(k);
        let (a, b) = (a.min(b), a.max(b));
        let inside = |x: usize| x > a && x < b;
        (0..JOINS).filter(|&j| j != k).any(|j| { let (c, d) = self.wire(j); c != a && c != b && d != a && d != b && inside(c) != inside(d) })
    }
    pub fn tangled(&self) -> usize { (0..JOINS).filter(|&k| self.crossed(k)).count() }
    pub fn swap(&mut self, a: usize, b: usize) { self.at.swap(a, b) }
}

impl World {
    pub fn tangle_wires(&mut self) {
        let mut t = Tangle { done: false, ..TANGLE0 };
        for _ in 0..60 {
            for k in (1..PINS).rev() { let j = self.rng.below(k + 1); t.at.swap(k, j) }
            if t.tangled() >= 4 { break }
        }
        self.term.wires = t;
    }
    /// A pin is picked up, or changes places with the one that was.
    pub fn pick_pin(&mut self, k: usize) {
        let t = &mut self.term.wires;
        if t.done || k >= PINS { return }
        let at = self.term.p;
        let Some(h) = t.held.take() else {
            t.held = Some(k as u8);
            self.emit(EV_EMPTY, at, 0.4, V2::ZERO, 0.0, 0.0);
            return;
        };
        if h as usize == k { return }
        t.swap(h as usize, k);
        t.moves = t.moves.saturating_add(1);
        if t.tangled() == 0 { t.done = true }
        let done = t.done;
        self.emit(EV_DOOR, at, 1.0, V2::ZERO, if done { crate::hack::HK_ON } else { crate::hack::HK_HIT }, 0.0);
    }
}
