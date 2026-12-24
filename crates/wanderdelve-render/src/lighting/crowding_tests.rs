use super::crowding::{Crowded, crowded, crowded_of};
use super::sources::{Motion, Source};
use crate::ground::tiles::{PlacedObject, TileSource};
use crate::objects::recipe::Recipe;
use std::sync::Arc;
use wanderdelve_ground::{DrawnTile, Placement, Structure};

/// Lamps on flat ground by where they are, each of a colour of its own, and with `brazier`, a
/// structure at the origin with a dim brazier in it. With `cave`, there's a cave's shaft open to
/// the sky at the origin.
#[derive(Default)]
struct Lamps {
    at: Vec<[f64; 2]>,
    brazier: bool,
    cave: bool,
}

impl TileSource for Lamps {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<DrawnTile> {
        None
    }
    fn ground_height(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(40.0)
    }
    fn near_caves(&self, _x: f64, _z: f64) -> bool {
        self.cave
    }
    fn cave_air(&self, x: f64, z: f64) -> Vec<[f64; 2]> {
        let shaft = (0.0..8.0).contains(&x) && (0.0..8.0).contains(&z);
        shaft.then_some([0.0, 44.0]).into_iter().collect()
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<PlacedObject> {
        let here = |v: f64| (v / 512.0).floor() as i64;
        self.at
            .iter()
            .enumerate()
            .filter(|(_, [x, z])| (here(*x), here(*z)) == (tx, tz))
            .map(|(k, &[x, z])| PlacedObject {
                kind: format!("lamp-{k}"),
                at: [x, 40.0, z],
                yaw: 0.0,
                tilt: 0.0,
                spin: 0.0,
                scale: 1.0,
                height: 8.0,
                looks: None,
                night: None,
                only_for: None,
            })
            .collect()
    }
    fn object_recipe(&self, kind: &str) -> Option<Arc<Recipe>> {
        // The later ones are the dimmer, and by a cave they all outshine the day at its mouth.
        let k: usize = kind.strip_prefix("lamp-")?.parse().ok()?;
        let light = serde_json::json!({"color": format!("#{:02x}40ff", k * 8), "radius": if self.cave { 60 } else { 20 },
            "strength": 1.0 - k as f64 * 0.01, "at": [0, 8, 0]});
        let recipe = serde_json::json!({"palette": [], "pieces": [], "light": light});
        Some(Arc::new(Recipe::parse(recipe.to_string().as_bytes()).unwrap()))
    }
    fn plate_structures(&self, px: i64, pz: i64) -> Vec<(Placement, Arc<Structure>)> {
        if !self.brazier || (px, pz) != (0, 0) {
            return Vec::new();
        }
        let structure = serde_json::json!({"id": "hall", "floors": [{"id": "f", "y": 0, "height": 10,
            "lights": [{"kind": "brazier", "at": [4, 4], "up": 0, "light": {"strength": 0.1}}]}]});
        let placement = serde_json::json!({"id": "p1", "structure": "hall", "at": [0, 40, 0], "turn": 0});
        let structure = serde_json::from_value(structure).unwrap();
        vec![(serde_json::from_value(placement).unwrap(), Arc::new(structure))]
    }
}

/// `n` lamps in a row, 1 ft apart, from x = 4.
fn row(n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|k| [4.0 + k as f64, 4.0]).collect()
}

fn kinds_of(found: &[Crowded]) -> Vec<(Option<&str>, Option<&str>, usize)> {
    let one = |c| {
        let Crowded {
            object,
            structure,
            kinds,
            ..
        }: &Crowded = c;
        (object.as_deref(), structure.as_deref(), *kinds)
    };
    found.iter().map(one).collect()
}

#[test]
fn the_dimmest_of_nine_kinds_of_light_in_a_place_looks_like_another() {
    let lamps = |n| Lamps {
        at: row(n),
        ..Lamps::default()
    };
    assert_eq!(crowded(&lamps(8), 0.0, 0.0, 100.0), (vec![], 8));
    let (found, count) = crowded(&lamps(9), 0.0, 0.0, 100.0);
    assert_eq!(count, 9);
    assert_eq!(kinds_of(&found), [(Some("lamp-8"), None, 9)]);
    assert_eq!(found[0].source.at, [12.0, 48.0, 4.0]);
}

#[test]
fn a_structures_light_can_be_the_one_thats_lost() {
    let lamps = Lamps {
        at: row(8),
        brazier: true,
        ..Lamps::default()
    };
    let (found, count) = crowded(&lamps, 0.0, 0.0, 100.0);
    assert_eq!(count, 9);
    assert_eq!(kinds_of(&found), [(None, Some("p1"), 9)]);
}

#[test]
fn the_day_at_a_caves_mouth_can_be_lost_to_the_lamps_round_it() {
    let lamps = |n| Lamps {
        at: row(n),
        cave: true,
        ..Lamps::default()
    };
    assert_eq!(crowded(&lamps(7), 0.0, 0.0, 100.0), (vec![], 7));
    let (found, count) = crowded(&lamps(8), 0.0, 0.0, 100.0);
    assert_eq!(count, 8);
    assert_eq!(kinds_of(&found), [(None, None, 9)]);
    assert_eq!(found[0].source.motion, Motion::Day);
}

#[test]
fn only_lights_within_reach_are_told_of_but_those_just_past_it_count() {
    let lamps = Lamps {
        at: row(9),
        ..Lamps::default()
    };
    // The ninth, at x = 12, is in reach and five of the others aren't.
    let (found, count) = crowded(&lamps, 20.0, 4.0, 11.5);
    assert_eq!((found.len(), count), (1, 4));
    assert_eq!(crowded(&lamps, 100.0, 4.0, 50.0), (vec![], 0));
}

#[test]
fn lights_alike_are_one_kind_however_many() {
    let light = |k: usize, color: &str| {
        let source = Source {
            at: [k as f64, 0.0, 0.0],
            radius: 20.0,
            strength: 1.0,
            color: color.into(),
            motion: Motion::Steady,
            night: false,
            variant: 0,
        };
        (source, None)
    };
    let alike: Vec<_> = (0..20).map(|k| light(k, "#ffaa00")).collect();
    assert!(crowded_of(&alike).is_empty());
    assert!(crowded_of(&[]).is_empty());
    let unlike: Vec<_> = (0..10).map(|k| light(k, &format!("#{k}0aa00"))).collect();
    assert_eq!(crowded_of(&unlike), [(8, 10), (9, 10)]);
}
