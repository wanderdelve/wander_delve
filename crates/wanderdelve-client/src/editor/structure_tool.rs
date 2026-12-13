//! The Structure tool, as the old browser editor placed structures: the structure chosen, from a
//! strip of those used last or the library, placed a click each, its anchor on the 4 ft grid and
//! its turn set by C and V; one in a variant set gives way to another of its set after each.

use wanderdelve_edit::building::on_grid;
use wanderdelve_edit::growing::Shelf;

/// How many structures the strip of those used last keeps.
pub const RECENT: usize = 12;

/// A structure to place, as the library lists it: its name and its variant set's structures, the
/// one to place among them.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub name: String,
    pub kinds: Vec<String>,
}

/// The Structure tool's state.
#[derive(Default)]
pub struct StructureTool {
    /// The structure it places, as `place_structure` names it, and its set.
    pub kind: Option<String>,
    pub chosen: Option<Chosen>,
    /// Those used last, newest first, one to a variant set.
    pub recent: Vec<Chosen>,
    /// The next one's turn, degrees.
    pub turn: f64,
    /// Whether the library's open.
    pub library_open: bool,
    rolls: u64,
}

impl StructureTool {
    /// Chooses `chosen` to place: its first structure.
    pub fn arm(&mut self, chosen: &Chosen) {
        self.kind = chosen.kinds.first().cloned();
        self.chosen = Some(chosen.clone());
    }

    /// Turns the next one by `deg` degrees.
    pub fn turn_by(&mut self, deg: f64) {
        self.turn = (self.turn + deg).rem_euclid(360.0);
    }

    /// Where a click at [x, z] puts the anchor: on the grid.
    pub fn anchor(at: [f64; 2]) -> [f64; 2] {
        [on_grid(at[0]), on_grid(at[1])]
    }

    /// After one's placed: its set leads the strip, and one in a variant set gives way to another
    /// of its set at random.
    pub fn placed(&mut self) {
        let Some(chosen) = self.chosen.clone() else {
            return;
        };
        self.recent.retain(|c| c.kinds != chosen.kinds);
        self.recent.insert(0, chosen.clone());
        self.recent.truncate(RECENT);
        let others: Vec<&String> = chosen
            .kinds
            .iter()
            .filter(|k| Some(*k) != self.kind.as_ref())
            .collect();
        if !others.is_empty() {
            let pick = (self.roll() * others.len() as f64) as usize;
            self.kind = Some(others[pick.min(others.len() - 1)].clone());
        }
    }

    /// The name of the structure it places, if any.
    pub fn name(&self) -> Option<&str> {
        self.chosen.as_ref().map(|c| c.name.as_str())
    }

    /// A number from 0 to 1, the next of its own.
    fn roll(&mut self) -> f64 {
        if self.rolls == 0 {
            self.rolls = 0x9e37_79b9_7f4a_7c15;
        }
        // xorshift64*
        self.rolls ^= self.rolls >> 12;
        self.rolls ^= self.rolls << 25;
        self.rolls ^= self.rolls >> 27;
        (self.rolls.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// What's on the library's shelves, as tiles to choose.
pub fn chosen_of(shelves: &[Shelf]) -> impl Iterator<Item = Chosen> + '_ {
    shelves.iter().flat_map(|s| {
        s.tiles.iter().map(|t| Chosen {
            name: t.name.clone(),
            kinds: t.kinds.clone(),
        })
    })
}
