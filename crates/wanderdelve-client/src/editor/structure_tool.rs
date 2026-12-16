//! The Structure tool, as the old browser editor placed structures: the structure chosen, from a
//! strip of those used last or the library, placed a click each, its anchor on the 4 ft grid and
//! its turn set by C and V; one in a variant set gives way to another of its set after each.

use super::placing::{Rolls, lead, turned};
use wanderdelve_edit::building::on_grid;
use wanderdelve_edit::growing::Shelf;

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
    rolls: Rolls,
}

impl StructureTool {
    /// Chooses `chosen` to place: its first structure.
    pub fn arm(&mut self, chosen: &Chosen) {
        self.kind = chosen.kinds.first().cloned();
        self.chosen = Some(chosen.clone());
    }

    /// Turns the next one by `deg` degrees.
    pub fn turn_by(&mut self, deg: f64) {
        self.turn = turned(self.turn, deg);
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
        lead(&mut self.recent, chosen.clone(), |c| c.kinds == chosen.kinds);
        if let Some(other) = self.rolls.another(&chosen.kinds, self.kind.as_deref()) {
            self.kind = Some(other);
        }
    }

    /// The name of the structure it places, if any.
    pub fn name(&self) -> Option<&str> {
        self.chosen.as_ref().map(|c| c.name.as_str())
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
