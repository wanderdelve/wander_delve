//! A phone's action bars: three registers in a column on the right, each a button you touch and
//! flick one of eight ways, firing that way's slot as you lift, and a utility register left of
//! jump, flicking five ways, left round over the top to right. Each register has its own bar, its
//! tap first and then its ways in order, and holding shift fires another bar of the same shape:
//! a bar of 9 for each of the three, and of 6 for the utility register. A flick that comes back
//! inside the ring, or goes on past FAR, fires nothing, though past FAR it still shows what that
//! way holds. A quick tap that never leaves the ring fires the tap.
//!
//! With its option on, each cell of the party grid flicks the same eight ways, casting on its
//! member what the first register's shifted bar holds, without targeting them.
//!
//! The bars, in order: the three registers', their shifted ones, the utility register's and its
//! shifted one, and two kept for a second utility register.

use egui::Vec2;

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
/// The utility register's ways, as it sits low on the screen.
pub const MORE_WAYS: [Way; 5] = [Left, UpLeft, Up, UpRight, Right];
/// The utility register's index.
pub const MORE: usize = 3;
/// How many registers there are.
pub const REGISTERS: usize = 4;
/// How many bars a phone has: two for each register, and two kept for a second utility
/// register.
pub const BARS: usize = 2 * REGISTERS + 2;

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

/// The bar register `register` fires, with shift held or not.
pub fn bar_of(register: usize, shifted: bool) -> usize {
    match (register, shifted) {
        (MORE, s) => 2 * MORE + s as usize,
        (r, s) => r + if s { MORE } else { 0 },
    }
}

/// How many slots bar `bar` has: its register's tap and ways.
pub fn bar_len(bar: usize) -> usize {
    let register = if bar < 2 * MORE { bar % MORE } else { MORE };
    1 + ways_of(register).len()
}

/// The bar and slot register `register`'s way `way` fires, with shift held or not.
pub fn slot_at(register: usize, way: Way, shifted: bool) -> (usize, usize) {
    let k = ways_of(register)
        .iter()
        .position(|w| *w == way)
        .unwrap_or_default();
    (bar_of(register, shifted), 1 + k)
}

/// The bar and slot of register `register`'s tap, or its shifted tap: its bar's first.
pub fn tap_at(register: usize, shifted: bool) -> (usize, usize) {
    (bar_of(register, shifted), 0)
}

/// The bar and slot a party grid cell's way `way` casts from: the first register's, shifted.
pub fn cell_slot(way: Way) -> (usize, usize) {
    slot_at(0, way, true)
}

#[cfg(test)]
#[path = "registers_tests.rs"]
mod tests;
