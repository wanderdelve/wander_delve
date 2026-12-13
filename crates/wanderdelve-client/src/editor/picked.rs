//! What the Pick tool picks: objects, structures and slabs, together, and how a structure's turn
//! goes the other way round from an object's.

use wanderdelve_edit::building::StructurePlacement;
use wanderdelve_edit::slab_shapes::SlabShape;
use wanderdelve_source::placements::Placement;

/// One thing picked.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Object(Placement),
    Structure(StructurePlacement),
    Slab(SlabShape),
}

impl Picked {
    pub fn object(&self) -> Option<&Placement> {
        match self {
            Picked::Object(p) => Some(p),
            _ => None,
        }
    }

    pub fn structure(&self) -> Option<&StructurePlacement> {
        match self {
            Picked::Structure(s) => Some(s),
            _ => None,
        }
    }

    pub fn slab(&self) -> Option<&SlabShape> {
        match self {
            Picked::Slab(s) => Some(s),
            _ => None,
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

/// The slabs among `picked`.
pub fn slabs(picked: &[Picked]) -> Vec<SlabShape> {
    picked.iter().filter_map(Picked::slab).cloned().collect()
}

/// The ids of the slabs among `picked`.
pub fn slab_ids(picked: &[Picked]) -> Vec<String> {
    picked.iter().filter_map(Picked::slab).map(slab_id).collect()
}

/// Slab `s`'s id.
pub fn slab_id(s: &SlabShape) -> String {
    s.rest
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// `objects`, `structures` and `slabs` as picked, in that order.
pub fn of(
    objects: Vec<Placement>,
    structures: Vec<StructurePlacement>,
    slabs: Vec<SlabShape>,
) -> Vec<Picked> {
    objects
        .into_iter()
        .map(Picked::Object)
        .chain(structures.into_iter().map(Picked::Structure))
        .chain(slabs.into_iter().map(Picked::Slab))
        .collect()
}

/// The turn a structure takes for an object's `deg`, to go the same way round on the ground: a
/// structure's turn goes the other way round from an object's.
pub fn structure_turn(deg: f64) -> f64 {
    -deg
}
