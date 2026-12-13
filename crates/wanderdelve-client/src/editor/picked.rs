//! What the Pick tool picks: objects and structures, together, and how a structure's turn goes the
//! other way round from an object's.

use wanderdelve_edit::building::StructurePlacement;
use wanderdelve_source::placements::Placement;

/// One thing picked.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Object(Placement),
    Structure(StructurePlacement),
}

impl Picked {
    pub fn object(&self) -> Option<&Placement> {
        match self {
            Picked::Object(p) => Some(p),
            Picked::Structure(_) => None,
        }
    }

    pub fn structure(&self) -> Option<&StructurePlacement> {
        match self {
            Picked::Structure(s) => Some(s),
            Picked::Object(_) => None,
        }
    }
}

/// The objects among `picked`.
pub fn objects(picked: &[Picked]) -> Vec<Placement> {
    picked.iter().filter_map(Picked::object).cloned().collect()
}

/// The structures among `picked`.
pub fn structures(picked: &[Picked]) -> Vec<StructurePlacement> {
    picked.iter().filter_map(Picked::structure).cloned().collect()
}

/// The ids of the structures among `picked`.
pub fn structure_ids(picked: &[Picked]) -> Vec<String> {
    picked
        .iter()
        .filter_map(Picked::structure)
        .map(|s| s.id.clone())
        .collect()
}

/// `objects` and `structures` as picked, in that order.
pub fn of(objects: Vec<Placement>, structures: Vec<StructurePlacement>) -> Vec<Picked> {
    objects
        .into_iter()
        .map(Picked::Object)
        .chain(structures.into_iter().map(Picked::Structure))
        .collect()
}

/// The turn a structure takes for an object's `deg`, to go the same way round on the ground: a
/// structure's turn goes the other way round from an object's.
pub fn structure_turn(deg: f64) -> f64 {
    -deg
}
