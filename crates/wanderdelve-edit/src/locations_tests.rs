use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::locations::{KIND, PROTECTED};
use crate::outlines::{area_of, inside};

fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

fn square(x: f64, z: f64, side: f64) -> Vec<[f64; 2]> {
    vec![[x, z], [x + side, z], [x + side, z + side], [x, z + side]]
}

#[test]
fn locations_grow_regions_that_cover_their_zone() {
    let (dir, mut editing) = open();
    let glen = editing.add_zone("Glen", &square(0.0, 0.0, 1200.0)).unwrap().zone;
    let inn = editing.add_location("Inn", &square(150.0, 550.0, 100.0)).unwrap();
    assert!(
        (area_of(&inn.region) - area_of(&glen.points)).abs() < 100.0,
        "alone, it has the zone"
    );
    let mill = editing
        .add_location("Mill", &square(950.0, 550.0, 100.0))
        .unwrap();
    let inn = editing.location(&inn.id).unwrap();
    assert!(inside(&inn.region, [300.0, 600.0]) && !inside(&inn.region, [1000.0, 600.0]));
    assert!(inside(&mill.region, [1000.0, 600.0]));
    // Drawn over the Inn: cut back to where it ends.
    let yard = editing
        .add_location(
            "Yard",
            &[[200.0, 500.0], [400.0, 500.0], [400.0, 700.0], [200.0, 700.0]],
        )
        .unwrap();
    assert!(
        (area_of(&yard.points) - 35_000.0).abs() < 1.0,
        "{:?}",
        yard.points
    );
    assert!(!inside(&yard.points, [200.0, 600.0]), "it keeps out of the Inn");
    editing.end_stroke();
    editing.save().unwrap();
    let saved = Package::read(dir.path()).unwrap();
    assert!(saved.lands["main"].records.get(KIND, &mill.id).unwrap()["region"].is_array());

    // Moving the Mill west grows the regions again.
    let mill = editing
        .change_location(&mill.id, Some("Old Mill"), Some(&square(650.0, 550.0, 100.0)))
        .unwrap();
    assert_eq!(mill.name, "Old Mill");
    assert!(
        inside(&mill.region, [1100.0, 600.0]),
        "the east is still the Mill's"
    );
    editing.remove_locations(std::slice::from_ref(&yard.id)).unwrap();
    assert_eq!(editing.locations().len(), 2);
    // With its zone gone, a location has no region.
    editing.remove_zones(std::slice::from_ref(&glen.id)).unwrap();
    assert!(editing.locations().iter().all(|l| l.region.is_empty()));
    assert!(editing.remove_locations(&[]).is_err());
}

#[test]
fn a_zone_whose_regions_are_edited_by_hand_keeps_them() {
    let (_dir, mut editing) = open();
    let glen = editing.add_zone("Glen", &square(0.0, 0.0, 1200.0)).unwrap().zone;
    let inn = editing.add_location("Inn", &square(150.0, 550.0, 100.0)).unwrap();
    let mill = editing
        .add_location("Mill", &square(950.0, 550.0, 100.0))
        .unwrap();
    let regions = editing.zone_regions(&glen.id).unwrap();
    // On the flat their boundary's straight: put a point in its middle, then move it.
    let (inn_r, mill_r) = (&regions[&inn.id], &regions[&mill.id]);
    let shared: Vec<[f64; 2]> = inn_r.iter().filter(|p| mill_r.contains(p)).copied().collect();
    assert_eq!(shared.len(), 2, "{inn_r:?} {mill_r:?}");
    let inner = [
        (shared[0][0] + shared[1][0]) / 2.0,
        (shared[0][1] + shared[1][1]) / 2.0,
    ];
    let added = editing
        .add_region_point(&glen.id, shared[0], shared[1], inner)
        .unwrap();
    assert_eq!(added.len(), 2);
    let to = [inner[0] + 40.0, inner[1]];
    let changed = editing.move_region_point(&glen.id, inner, to).unwrap();
    assert_eq!(changed.len(), 2);
    assert_eq!(editing.zone(&glen.id).unwrap().rest[PROTECTED], true);
    assert!(
        editing
            .move_region_point(&glen.id, [0.0, 0.0], [5.0, 5.0])
            .is_err()
    );

    // A new location in a zone that keeps its regions takes its region out of the one it's in.
    let well = editing.add_location("Well", &square(300.0, 300.0, 50.0)).unwrap();
    assert!(area_of(&well.region) > 2000.0);
    let inn_region = editing.location(&inn.id).unwrap().region;
    assert!(!inside(&inn_region, [325.0, 325.0]));
    // Taken away, its region goes to its neighbour.
    editing.remove_locations(std::slice::from_ref(&well.id)).unwrap();
    assert!(inside(&editing.location(&inn.id).unwrap().region, [325.0, 325.0]));
    // Neighbours taken away together leave no hole, whichever goes first.
    for turned in [false, true] {
        let a = editing.add_location("Well", &square(300.0, 300.0, 50.0)).unwrap();
        // Round three sides of it, so each is the other's nearest.
        let yard = [
            [250.0, 300.0],
            [300.0, 300.0],
            [300.0, 350.0],
            [350.0, 350.0],
            [350.0, 300.0],
            [400.0, 300.0],
            [400.0, 400.0],
            [250.0, 400.0],
        ];
        let b = editing.add_location("Yard", &yard).unwrap();
        let mut ids = [a.id, b.id];
        if turned {
            ids.reverse();
        }
        editing.remove_locations(&ids).unwrap();
        let left: f64 = editing
            .zone_regions(&glen.id)
            .unwrap()
            .values()
            .map(|r| area_of(r))
            .sum();
        assert!((left - area_of(&glen.points)).abs() < 100.0, "{left} covered");
    }
    // Letting the regions go grows them again.
    editing.keep_regions(&glen.id, false).unwrap();
    assert!(editing.zone(&glen.id).unwrap().rest.get(PROTECTED).is_none());
    assert!(!editing.location(&inn.id).unwrap().region.contains(&to));
}
