//! A phone's action bars: three registers in a column on the right, each a button you touch and
//! flick one of eight ways, firing that way's slot as you lift. The straight ways (up, right,
//! down, left) fire the first bar of a pair, four slots a register, and the diagonals (clockwise
//! from up-right) the same slots of the second, so three registers make two bars of 12. Two
//! buttons pick the pair, bars 1 and 2 or 3 and 4, and holding shift as the flick lifts fires the
//! other pair. A fourth register, left of jump, flicks five ways, left round over the top to
//! right, firing the sixth bar, its first five slots or with shift its next five. A flick that
//! comes back inside the ring, or goes on past FAR, fires nothing, though past FAR it still
//! shows what that way holds. A quick tap that never leaves
//! the ring fires the register's tap instead, a slot on the fifth bar, with shift another.

use egui::Vec2;

use crate::bars::{PHONE_EXTRA, PHONE_MORE};

/// The ways a flick can go, clockwise from up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Up,
    UpRight,
    Right,
    DownRight,
    Down,
    DownLeft,
    Left,
    UpLeft,
}

use Way::*;

/// Every way, clockwise from up.
pub const WAYS: [Way; 8] = [Up, UpRight, Right, DownRight, Down, DownLeft, Left, UpLeft];
/// The ways the first bar of a pair holds, and those the second does.
const STRAIGHT: [Way; 4] = [Up, Right, Down, Left];
const DIAGONAL: [Way; 4] = [UpRight, DownRight, DownLeft, UpLeft];
/// The fourth register's ways, as it sits low on the screen.
pub const MORE_WAYS: [Way; 5] = [Left, UpLeft, Up, UpRight, Right];
/// The fourth register's index.
pub const MORE: usize = 3;
/// How many registers there are.
pub const REGISTERS: usize = 4;
/// The pairs of bars the first three fire.
pub const PAIRS: usize = 2;

/// How far a flick goes, in the screen's own points, before it picks a way, about 7 mm, and past
/// how far it picks nothing, so you can drag away to let it go.
pub const FLICK: f32 = 45.0;
pub const FAR: f32 = 120.0;
/// The longest a touch that never leaves the ring can last and still be a tap, in seconds.
const TAP_SECS: f64 = 0.35;

impl Way {
    /// How far round from up it is, in eighths of a turn.
    fn eighths(self) -> usize {
        WAYS.iter().position(|w| *w == self).unwrap_or_default()
    }

    /// Which way it points on screen, y down, a step of one.
    pub fn toward(self) -> Vec2 {
        let turn = self.eighths() as f32 * std::f32::consts::FRAC_PI_4;
        Vec2::new(turn.sin(), -turn.cos())
    }
}

/// The ways register `register` flicks: eight, or the fourth's five.
pub fn ways_of(register: usize) -> &'static [Way] {
    if register == MORE { &MORE_WAYS } else { &WAYS }
}

/// The way of `ways` a flick `by` points, in the screen's own points, y down: the nearest to it,
/// or None while it's inside the ring or gone past FAR.
pub fn flick_way(by: Vec2, ways: &[Way]) -> Option<Way> {
    pointed(by, ways).filter(|_| by.length() <= FAR)
}

/// The way of `ways` a finger `by` from a register points, once it's out of the ring, however
/// far: past FAR it shows what's there but fires nothing.
pub fn pointed(by: Vec2, ways: &[Way]) -> Option<Way> {
    if by.length() < FLICK {
        return None;
    }
    let turn = by.x.atan2(-by.y) / std::f32::consts::FRAC_PI_4;
    // How many eighths of a turn off it each way is, 0 to 4.
    let off = |way: &Way| ((turn - way.eighths() as f32 + 4.0).rem_euclid(8.0) - 4.0).abs();
    ways.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b)))
}

/// Whether a touch that ends this way is a tap: it never `left` the ring, and it was quick.
pub fn is_tap(left: bool, secs: f64) -> bool {
    !left && secs <= TAP_SECS
}

/// The pair the first three registers fire: `pair`, or with shift held the other.
pub fn shifted_pair(pair: usize, shifted: bool) -> usize {
    if shifted { (pair + 1) % PAIRS } else { pair }
}

/// The bar and slot register `register`'s way `way` fires, while the first three fire `pair`
/// and shift is or isn't held. The fourth's are on the sixth bar, after its first five shifted.
pub fn slot_at(register: usize, way: Way, pair: usize, shifted: bool) -> (usize, usize) {
    if register == MORE {
        let k = MORE_WAYS.iter().position(|w| *w == way).unwrap_or_default();
        return (PHONE_MORE, k + if shifted { MORE_WAYS.len() } else { 0 });
    }
    let (bar, row) = match STRAIGHT.iter().position(|w| *w == way) {
        Some(k) => (0, k),
        None => (1, DIAGONAL.iter().position(|w| *w == way).unwrap_or_default()),
    };
    (
        shifted_pair(pair, shifted) * 2 + bar,
        register * STRAIGHT.len() + row,
    )
}

/// The bar and slot of register `register`'s tap, or its shifted tap: on the fifth bar, from its
/// fifth slot, the shifted ones after.
pub fn tap_at(register: usize, shifted: bool) -> (usize, usize) {
    (PHONE_EXTRA, REGISTERS * if shifted { 2 } else { 1 } + register)
}

#[cfg(test)]
#[path = "registers_tests.rs"]
mod tests;
