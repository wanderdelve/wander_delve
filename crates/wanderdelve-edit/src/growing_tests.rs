use std::path::Path;

use serde_json::json;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::biomes::paint::{Only, Shape};
use crate::growing::Grow;
use crate::surface_tests::package;

/// Gives package "bio" a set of firs, trees with a 2 ft trunk, and a rock, and its woods biome
/// scatters of them.
pub(crate) fn objects(installed: &Path) {
    let root = installed.join("bio/assets/objects");
    std::fs::create_dir_all(&root).unwrap();
    for (id, collection, set, circle) in [
        ("fir1", "trees", Some("fir"), 2.0),
        ("fir2", "trees", Some("fir"), 2.0),
        ("rock", "stones", None, 1.0),
    ] {
        let mut meta = json!({"name": id, "file": format!("{id}.object.json"), "collection": collection});
        if let Some(set) = set {
            meta["set"] = json!(set);
        }
        std::fs::write(root.join(format!("{id}.json")), meta.to_string()).unwrap();
        let def = json!({"footprint": {"circle": circle}, "height": 20});
        std::fs::write(root.join(format!("{id}.object.json")), def.to_string()).unwrap();
    }
    let woods = installed.join("bio/assets/biomes/woods.biome.json");
    let mut def: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&woods).unwrap()).unwrap();
    def["scatters"] = json!([
        {"objects": ["bio:trees/fir"], "spacing": 40},
        {"objects": ["rock"], "spacing": 80}
    ]);
    std::fs::write(&woods, def.to_string()).unwrap();
}

/// The Land open, its biomes read, woods painted over its middle mile.
fn wooded() -> (tempfile::TempDir, Editing) {
    let (dir, installed) = package();
    objects(&installed);
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let middle = Shape::Area(vec![
        [1000.0, 1000.0],
        [3000.0, 1000.0],
        [3000.0, 3000.0],
        [1000.0, 3000.0],
    ]);
    editing
        .paint_biome(&middle, &Only::default(), Some(("bio:woods", false)))
        .unwrap();
    editing.end_stroke();
    (dir, editing)
}

fn placed(editing: &Editing) -> Vec<Placement> {
    let mut all: Vec<Placement> = editing.terrain().read_placed(|p| p.all().cloned().collect());
    all.sort_by(|a, b| a.order(b));
    all
}

#[test]
fn growing_a_biomes_region_places_its_scatters_and_undoes() {
    let (_dir, mut editing) = wooded();
    let (cleared, grown) = editing
        .grow(&Grow::BiomeAt([2000.0, 2000.0]), 1, &mut |_| {})
        .unwrap();
    assert_eq!(cleared, 0);
    let all = placed(&editing);
    assert_eq!(all.len(), grown);
    assert!(grown > 500, "{grown}");
    assert!(all.iter().any(|p| p.kind == "bio:rock") && all.iter().any(|p| p.kind == "bio:fir2"));
    assert!(all.iter().all(|p| p.check().is_ok()));
    assert!(
        all.iter().all(|p| (500.0..3500.0).contains(&p.x())),
        "in the woods, its borders wide"
    );
    editing.end_stroke();
    editing.undo();
    assert!(placed(&editing).is_empty());
}

#[test]
fn growing_again_clears_what_it_grew_but_keeps_what_was_placed_by_hand() {
    let (_dir, mut editing) = wooded();
    let mut hand = Placement::new("bio:rock", 2000.0, 2000.0);
    hand.by_hand = true;
    let stroke = editing.stroke.get_or_insert_with(Default::default);
    editing.terrain.edit_all(|_, p| {
        stroke.set_placements(p, (0, 0), vec![hand.clone()]);
        Vec::new()
    });
    editing.end_stroke();
    let outline = Grow::Outline(vec![[1500.0, 1500.0], [2500.0, 1500.0], [2000.0, 2500.0]]);
    let (_, first) = editing.grow(&outline, 1, &mut |_| {}).unwrap();
    let (cleared, again) = editing.grow(&outline, 2, &mut |_| {}).unwrap();
    assert_eq!(cleared, first);
    let all = placed(&editing);
    assert_eq!(all.len(), again + 1);
    assert!(all.contains(&hand));
    assert!(
        all.iter()
            .all(|p| p == &hand || (p.x() - 2000.0).hypot(p.z() - 2000.0) >= 3.0),
        "clear of it"
    );
}

#[test]
fn the_same_seed_grows_the_same() {
    let (_dir, mut editing) = wooded();
    let outline = Grow::Outline(vec![[1500.0, 1500.0], [2500.0, 1500.0], [2000.0, 2500.0]]);
    editing.grow(&outline, 5, &mut |_| {}).unwrap();
    let first = placed(&editing);
    editing.grow(&outline, 6, &mut |_| {}).unwrap();
    assert_ne!(placed(&editing), first);
    editing.grow(&outline, 5, &mut |_| {}).unwrap();
    assert_eq!(placed(&editing), first);
}

#[test]
fn clearing_takes_whats_near_trees_or_objects_or_the_nearest() {
    let (_dir, mut editing) = wooded();
    editing
        .grow(&Grow::BiomeAt([2000.0, 2000.0]), 1, &mut |_| {})
        .unwrap();
    let before = placed(&editing).len();
    let rocks = |e: &Editing| placed(e).iter().filter(|p| p.kind == "bio:rock").count();
    let near = |e: &Editing| {
        placed(e)
            .iter()
            .filter(|p| (p.x() - 2000.0).hypot(p.z() - 2000.0) <= 200.0)
            .count()
    };
    let (rocks_before, near_before) = (rocks(&editing), near(&editing));
    let took = editing
        .clear_scatter([2000.0, 2000.0], 200.0, true, false)
        .unwrap();
    assert!(took > 0);
    assert_eq!(rocks(&editing), rocks_before, "only trees");
    assert_eq!(near(&editing), near_before - took);
    let p = placed(&editing)[0].clone();
    assert_eq!(
        editing
            .clear_scatter([p.x() + 1.0, p.z()], 0.0, true, true)
            .unwrap(),
        1
    );
    assert_eq!(placed(&editing).len(), before - took - 1);
    assert!(
        editing
            .grow(&Grow::Outline(vec![[0.0, 0.0], [1.0, 1.0]]), 1, &mut |_| {})
            .is_err()
    );
}

#[test]
fn a_planting_can_be_worked_on_another_thread() {
    fn send<T: Send + 'static>(_: &T) {}
    let (_dir, mut editing) = wooded();
    let planting = editing.planting(&Grow::BiomeAt([2000.0, 2000.0]), 1).unwrap();
    send(&planting);
    let grown = std::thread::spawn(move || planting.work(&mut |_| {}))
        .join()
        .unwrap();
    let (_, placed) = editing.plant(grown);
    assert_eq!(self::placed(&editing).len(), placed);
}

#[test]
fn the_objects_make_a_library_of_shelves_a_variant_set_one_tile() {
    let (_dir, mut editing) = wooded();
    let objects = editing.objects().unwrap();
    let library = objects.library();
    let names: Vec<(&str, &str)> = library
        .iter()
        .map(|s| (s.package.as_str(), s.name.as_str()))
        .collect();
    assert_eq!(names, [("bio", "stones"), ("bio", "trees")]);
    assert_eq!(library[1].tiles.len(), 1);
    assert_eq!(library[1].tiles[0].name, "fir");
    assert_eq!(library[1].tiles[0].kinds, ["bio:fir1", "bio:fir2"]);
    assert_eq!(library[0].tiles[0].name, "rock");
    assert_eq!(objects.variants("bio:fir1"), ["bio:fir1", "bio:fir2"]);
    assert!(objects.variants("bio:rock").is_empty());
}

#[test]
fn growing_keeps_clear_of_structures_and_roads() {
    let (dir, installed) = package();
    objects(&installed);
    // The test cottage: a ground floor 32 by 24 ft from its anchor.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut cottage = file["structures"]["cottage"].clone();
    cottage["id"] = json!("cott0001");
    let at = dir.path().join("hills");
    let mut hills = wanderdelve_source::Package::read(&at).unwrap();
    hills
        .records
        .insert("structures", "cott0001", crate::testing::fields(cottage))
        .unwrap();
    hills.write(&at).unwrap();
    let mut editing = Editing::open(&at, None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let all = Shape::Area(vec![[0.0, 0.0], [4000.0, 0.0], [4000.0, 4000.0], [0.0, 4000.0]]);
    editing
        .paint_biome(&all, &Only::default(), Some(("bio:woods", false)))
        .unwrap();
    editing
        .place_structure("cott0001", &[2000.0, 2000.0], 0.0)
        .unwrap();
    editing
        .route_road(&crate::roads::RoadRoute {
            id: None,
            pins: vec![[1800.0, 1800.0], [1800.0, 2400.0]],
            kind: Some("footpath".into()),
            width: None,
            grade: None,
        })
        .unwrap();
    editing.end_stroke();
    let square = Grow::Outline(vec![
        [1700.0, 1700.0],
        [2300.0, 1700.0],
        [2300.0, 2300.0],
        [1700.0, 2300.0],
    ]);
    let (_, grown) = editing.grow(&square, 1, &mut |_| {}).unwrap();
    assert!(grown > 50, "{grown}");
    let all = placed(&editing);
    // A fir reaches 2 ft; the cottage keeps 3 ft clear past its walls, the path 1 ft past its edge.
    let in_cottage = |p: &Placement| (1995.0..2037.0).contains(&p.x()) && (1995.0..2029.0).contains(&p.z());
    assert!(!all.iter().any(in_cottage), "none in the cottage");
    let half = editing.roads()[0].width() / 2.0;
    assert!(
        !all.iter()
            .any(|p| (p.x() - 1800.0).abs() < half + 1.0 && (1800.0..2400.0).contains(&p.z())),
        "none on the path"
    );
    assert!(
        all.iter().any(|p| (2040.0..2100.0).contains(&p.x())),
        "the woods round them grow"
    );
}
