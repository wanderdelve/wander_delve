use serde_json::{Map, Value, json};
use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::placements::Placement;
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::building::{KIND, StructurePlacement};

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => panic!("not an object"),
    }
}

/// The Go server's test cottage: a ground floor 32 by 24 ft from its anchor, walled.
fn cottage() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    file["structures"]["cottage"].clone()
}

/// A Land of two flat chunks at 10 ft, with the cottage as structure cott0002 and an older version
/// of it, cott0001, whose anchor is 2 ft west of the latest's.
fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut latest = cottage();
    latest["id"] = json!("cott0002");
    package
        .records
        .insert("structures", "cott0002", map(latest.clone()))
        .unwrap();
    let mut older = latest;
    older["id"] = json!("cott0001");
    older["revisionOf"] = json!("cott0002");
    older["revision"] = json!(1);
    older["shift"] = json!([2, 0, 0]);
    package
        .records
        .insert("structures", "cott0001", map(older))
        .unwrap();
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    land.ground.insert(1, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

fn ids(list: &[StructurePlacement]) -> Vec<String> {
    list.iter().map(|p| p.id.clone()).collect()
}

#[test]
fn a_structure_stands_on_the_ground_saves_as_a_record_and_undoes() {
    let (dir, mut editing) = open();
    let placed = editing.place_structure("cott0002", &[100.0, 200.0], 0.0).unwrap();
    assert_eq!(placed.at, [100.0, 10.0, 200.0]);
    assert_eq!(placed.id.len(), 8);
    let high = editing
        .place_structure("cott0002", &[300.0, 50.0, 200.0], 90.0)
        .unwrap();
    assert_eq!(high.at[1], 50.0, "a height of its own");
    assert!(
        editing
            .place_structure("cott0002", &[9000.0, 100.0], 0.0)
            .is_err(),
        "off the ground"
    );
    assert!(editing.place_structure("nothing0", &[100.0, 100.0], 0.0).is_err());
    assert!(editing.changed());
    editing.end_stroke();
    editing.save().unwrap();
    assert!(!editing.changed());
    let read = Package::read(dir.path()).unwrap();
    let rows: Vec<&str> = read.lands["main"].records.of(KIND).map(|(id, _)| id).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        read.lands["main"].records.get(KIND, &placed.id).unwrap()["at"],
        json!([100.0, 10.0, 200.0])
    );
    editing.undo();
    assert!(editing.structures().is_empty());
    assert!(editing.changed());
    editing.redo();
    assert_eq!(editing.structures().len(), 2);
}

#[test]
fn structures_may_meet_but_not_overlap_unless_both_say_they_may() {
    let (_dir, mut editing) = open();
    editing.place_structure("cott0002", &[100.0, 100.0], 0.0).unwrap();
    let problem = editing
        .place_structure("cott0002", &[110.0, 110.0], 0.0)
        .unwrap_err();
    assert!(problem.contains("would overlap"), "{problem}");
    // Its floor is 32 ft east of its anchor: the next one along meets it at an edge.
    let beside = editing.place_structure("cott0002", &[132.0, 100.0], 0.0).unwrap();
    assert!(
        editing
            .move_structures(&ids(std::slice::from_ref(&beside)), &[-10.0, 0.0], 0.0, None)
            .is_err()
    );
    assert_eq!(
        editing.structure_placement(&beside.id).unwrap(),
        beside,
        "a refused move changes nothing"
    );
    let mut walls = cottage();
    walls["overlaps"] = json!(true);
    editing
        .package
        .records
        .insert("structures", "wall0001", map(walls))
        .unwrap();
    editing.place_structure("wall0001", &[400.0, 100.0], 0.0).unwrap();
    editing.place_structure("wall0001", &[410.0, 100.0], 0.0).unwrap();
    assert!(editing.place_structure("cott0002", &[420.0, 100.0], 0.0).is_err());
}

#[test]
fn structures_move_and_turn_together_and_are_found_where_they_cover() {
    let (_dir, mut editing) = open();
    let a = editing.place_structure("cott0002", &[100.0, 100.0], 0.0).unwrap();
    let b = editing.place_structure("cott0002", &[200.0, 100.0], 0.0).unwrap();
    let moved = editing
        .move_structures(&ids(&[a.clone(), b.clone()]), &[0.0, 1.0, 50.0], 90.0, None)
        .unwrap();
    // A quarter turn about (150, 100): they stand north and south of it, then 50 ft south.
    assert_eq!(moved[0].at, [150.0, 11.0, 100.0]);
    assert_eq!(moved[1].at, [150.0, 11.0, 200.0]);
    assert_eq!(moved[0].turn, 90.0);
    // Turned a quarter, the cottage's floor runs south from its anchor and west of it.
    let found = editing.structures_at(140.0, 110.0);
    assert_eq!(ids(&found), std::slice::from_ref(&a.id));
    assert!(editing.structures_at(160.0, 110.0).is_empty());
    assert_eq!(
        ids(&editing.structures_near([150.0, 190.0], 20.0)),
        std::slice::from_ref(&b.id)
    );
    editing.remove_structures(std::slice::from_ref(&a.id)).unwrap();
    assert_eq!(ids(&editing.structures()), std::slice::from_ref(&b.id));
    assert!(
        editing.remove_structures(std::slice::from_ref(&a.id)).is_err(),
        "gone"
    );
    assert!(editing.move_structures(&[], &[1.0, 1.0], 0.0, None).is_err());
}

#[test]
fn an_older_version_upgrades_to_the_latest_where_it_stood() {
    let (_dir, mut editing) = open();
    let old = editing
        .place_structure("cott0001", &[100.0, 100.0], 90.0)
        .unwrap();
    let latest = editing.place_structure("cott0002", &[300.0, 100.0], 0.0).unwrap();
    let up = editing.upgrade_structures(&ids(&[old.clone(), latest])).unwrap();
    assert_eq!(up.len(), 1, "the latest stays");
    // Its shift, 2 ft east of its anchor, turned a quarter, is 2 ft south.
    assert_eq!(up[0].structure, "cott0002");
    assert_eq!(up[0].at, [100.0, 10.0, 102.0]);
    assert_eq!(editing.structure_placement(&old.id).unwrap(), up[0]);
}

#[test]
fn objects_poking_into_a_structures_walls_are_found() {
    let (_dir, installed) = crate::surface_tests::package();
    crate::growing_tests::objects(&installed);
    let mut editing = Editing::open(&_dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    editing
        .package
        .records
        .insert("structures", "cott0002", map(cottage()))
        .unwrap();
    let hut = editing
        .place_structure("cott0002", &[2000.0, 2000.0], 0.0)
        .unwrap();
    let in_wall = editing
        .place_object(Placement::new("bio:rock", 2000.0, 2012.0))
        .unwrap();
    editing
        .place_object(Placement::new("bio:rock", 2100.0, 2100.0))
        .unwrap();
    assert_eq!(editing.objects_inside(&hut).unwrap(), [in_wall]);
}

#[test]
fn whatever_draws_the_ground_hears_of_structures_as_they_change() {
    let (_dir, mut editing) = open();
    let terrain = editing.terrain().clone();
    terrain.take_changed_plates();
    terrain.take_changed();
    let a = editing.place_structure("cott0002", &[100.0, 200.0], 0.0).unwrap();
    editing
        .place_structure("cott0002", &[4200.0, 200.0], 0.0)
        .unwrap();
    assert_eq!(terrain.structures().len(), 2);
    assert_eq!(terrain.take_changed_plates(), [(0, 0), (1, 0)]);
    assert!(terrain.take_changed().contains(&(0, 0)), "the tiles under it");
    let in_first = terrain.plate_structures(0, 0);
    assert_eq!(in_first.len(), 1);
    assert_eq!(in_first[0].0.id, a.id);
    assert!(!in_first[0].0.tiles.is_empty());
    editing
        .move_structures(std::slice::from_ref(&a.id), &[10.0, 0.0], 0.0, None)
        .unwrap();
    assert_eq!(terrain.take_changed_plates(), [(0, 0)], "only the one moved");
    editing.end_stroke();
    editing.undo();
    assert!(terrain.structures().is_empty());
    assert_eq!(terrain.take_changed_plates(), [(0, 0), (1, 0)]);
}

#[test]
fn a_placed_copy_stays_where_it_stands_once_its_plans_anchor_moves_and_its_upgraded() {
    use crate::catalog::Catalog;
    use crate::catalog_definitions::Definition;
    use crate::plan_moves::anchor_at;
    let (dir, mut editing) = open();
    let placed = editing
        .place_structure("cott0002", &[100.0, 200.0], 90.0)
        .unwrap();
    editing.end_stroke();
    editing.save().unwrap();
    let corner = |editing: &mut Editing, p: &StructurePlacement| {
        let plan = editing.plan(&p.structure).unwrap();
        let at = plan.floors[0].areas[0][0].clone();
        let (s, c) = p.turn.to_radians().sin_cos();
        [p.at[0] + at[0] * c - at[1] * s, p.at[2] + at[0] * s + at[1] * c].map(|v| v.round())
    };
    let before = corner(&mut editing, &placed);

    let mut c = Catalog::open(dir.path()).unwrap();
    let mut plan = Value::Object(c.definition(Definition::Structure, "cott0002").unwrap());
    let ground = plan["ground"].as_str().unwrap().to_owned();
    let by = anchor_at(&mut plan, [3.0, -5.0], &ground);
    let fields = plan.as_object().unwrap().clone();
    let fields = fields.into_iter().filter(|(k, _)| k != "id").collect();
    c.change_definition(Definition::Structure, "cott0002", &fields)
        .unwrap();
    c.anchor_moved("cott0002", by).unwrap();
    c.end_step();
    c.save().unwrap();

    let mut editing = Editing::open(dir.path(), None).unwrap();
    let old = editing.structures()[0].clone();
    assert_ne!(old.structure, "cott0002", "it keeps its old plan");
    assert_eq!(corner(&mut editing, &old), before);
    let up = editing.upgrade_structures(std::slice::from_ref(&old.id)).unwrap();
    assert_eq!(up[0].structure, "cott0002");
    assert_ne!(up[0].at, placed.at);
    assert_eq!(corner(&mut editing, &up[0]), before);
    let shift = |id: &str| c.get("structures", id).unwrap()["shift"].clone();
    assert_eq!(shift("cott0001"), json!([5, 0, -5]), "and the version before it");
    assert!(c.undo());
    let shift = |id: &str| c.get("structures", id).unwrap()["shift"].clone();
    assert_eq!(shift("cott0001"), json!([2, 0, 0]), "undone in one step");
}
