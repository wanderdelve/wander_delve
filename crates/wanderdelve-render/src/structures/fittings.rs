//! The objects built into structures, an altar or a hearth, where their placements stand them, so
//! they're drawn, and shine, as objects placed in the world are. A door's leaf isn't among them:
//! it's drawn with its wall.

use std::collections::HashSet;
use std::sync::Arc;

use wanderdelve_ground::{Looks, PLATE_FT, Placement, Structure, TILE_FT};
use wanderdelve_source::names::{qualify, split};

use crate::ground::TileSource;
use crate::ground::tiles::PlacedObject;

/// The objects built into `plan` stood by `placement`, those whose kinds don't name their package
/// taken as package `slug`'s.
pub fn built_in(placement: &Placement, plan: &Structure, slug: &str) -> Vec<PlacedObject> {
    let turn = placement.turn.to_radians();
    let (s, c) = turn.sin_cos();
    let floors = plan.floors.iter();
    floors
        .flat_map(|f| f.objects.iter().map(move |o| (f, o)))
        .filter(|(_, o)| o.opening.is_none() && o.kind != "door")
        .map(|(f, o)| {
            let [x, z] = o.at;
            let at = placement.at;
            PlacedObject {
                kind: qualify(slug, &o.kind),
                at: [at[0] + x * c - z * s, at[1] + f.y + o.up, at[2] + x * s + z * c],
                yaw: o.yaw - turn,
                tilt: o.tilt,
                spin: o.spin,
                scale: if o.scale > 0.0 { o.scale } else { 1.0 },
                height: o.height.unwrap_or(0.0),
                looks: (!o.colors.is_empty()).then(|| {
                    Arc::new(Looks {
                        colors: o.colors.clone(),
                        ..Looks::default()
                    })
                }),
                night: None,
                only_for: None,
            }
        })
        .collect()
}

/// The objects built into `source`'s structures whose middles are in tile (tx, tz). Package
/// `slug`'s the one whose structures its placements name bare.
pub fn built_into_tile(source: &dyn TileSource, (tx, tz): (i64, i64), slug: &str) -> Vec<PlacedObject> {
    // A structure's given by its anchor's plate, and can reach into the tiles beside.
    let plates = |t: i64| {
        let plate = |t: i64| (t as f64 * TILE_FT / PLATE_FT).floor() as i64;
        plate(t - 1)..=plate(t + 1)
    };
    let tile = |v: f64| (v / TILE_FT).floor() as i64;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for pz in plates(tz) {
        for px in plates(tx) {
            for (placement, plan) in source.plate_structures(px, pz) {
                if seen.insert(placement.id.clone()) {
                    let here = |o: &PlacedObject| (tile(o.at[0]), tile(o.at[2])) == (tx, tz);
                    // A plan names its own package's kinds bare.
                    let (from, _) = split(slug, &placement.structure);
                    out.extend(built_in(&placement, &plan, from).into_iter().filter(here));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A chapel anchored just west of x = 512, its altar 10 ft north of its anchor and its font 4.
    struct Chapel;

    impl TileSource for Chapel {
        fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
            None
        }

        fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
            if (px, pz) != (0, 0) {
                return Vec::new();
            }
            let plan = json!({"id": "chapel", "floors": [{"id": "nave", "y": 2, "objects": [
                {"type": "stone:altar", "at": [0, -10], "up": 1, "yaw": 0.5, "scale": 2, "height": 3},
                {"type": "font", "at": [0, -4], "scale": 1, "colors": ["#112233"]},
                {"type": "door", "at": [0, 0], "scale": 1, "opening": [0, 0]},
            ]}]});
            let placement = Placement {
                id: "here".into(),
                structure: "homes:chapel".into(),
                at: [507.0, 30.0, 100.0],
                turn: 90.0,
                ..Placement::default()
            };
            vec![(placement, Arc::new(serde_json::from_value(plan).unwrap()))]
        }
    }

    #[test]
    fn whats_built_into_a_structure_stands_in_the_tile_its_middle_is_in_turned_with_it() {
        // Turned a quarter, north of the anchor is east of it.
        let east = built_into_tile(&Chapel, (1, 0), "own");
        assert_eq!(east.len(), 1, "{east:?}");
        let altar = &east[0];
        assert_eq!(altar.kind, "stone:altar");
        let off = altar
            .at
            .iter()
            .zip([517.0, 33.0, 100.0])
            .map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f64::max) < 1e-9, "{:?}", altar.at);
        assert!((altar.yaw - (0.5 - std::f64::consts::FRAC_PI_2)).abs() < 1e-9);
        assert_eq!((altar.scale, altar.height), (2.0, 3.0));

        let west = built_into_tile(&Chapel, (0, 0), "own");
        let kinds: Vec<_> = west.iter().map(|o| o.kind.as_str()).collect();
        assert_eq!(kinds, ["homes:font"], "and the door's drawn with its wall");
        assert_eq!(west[0].looks.as_ref().unwrap().colors, ["#112233"]);
        assert!(built_into_tile(&Chapel, (0, 1), "own").is_empty());
    }
}
