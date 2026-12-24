use serde_json::{Map, Value, json};
use wanderdelve_source::Package;
use wanderdelve_source::placements::Placement;

use crate::Editing;
use crate::templates::{CELL_FT, SLABS, Template, TemplateObject, hull_cells};
use crate::testing::{fields, flat, hills, opened};
use wanderdelve_ground::convex_hull;

/// A Land of two flat chunks at 10 ft, with the Go server's test cottage as structure cott0001.
fn open() -> (tempfile::TempDir, Editing) {
    let mut package = hills();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut cottage = file["structures"]["cottage"].clone();
    cottage["id"] = json!("cott0001");
    package
        .records
        .insert("structures", "cott0001", fields(cottage))
        .unwrap();
    let land = flat(2);
    opened(package, land)
}

fn rock(x: f64, z: f64) -> Placement {
    Placement::new("stock-objects:rock", x, z)
}

/// A slab 10 ft square, 1 ft thick, its corner at (x, y, z).
fn slab(id: &str, x: f64, y: f64, z: f64) -> Map<String, Value> {
    fields(json!({"id": id, "at": [x, y, z], "turn": [0, 0, 0],
        "outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "thickness": 1, "surface": "floorboards"}))
}

#[test]
fn the_cells_under_a_hull_are_those_it_overlaps_by_more_than_touching() {
    let hull = convex_hull(&[[0.0, 0.0], [16.0, 0.0], [16.0, 8.0], [0.0, 8.0], [8.0, 4.0]]);
    assert_eq!(hull.len(), 4, "the middle point isn't on it");
    assert_eq!(hull_cells(&hull), [(0, 0), (1, 0)]);
    assert_eq!(hull_cells(&convex_hull(&[[3.0, 3.0]])), [(0, 0)]);
    let tilted = convex_hull(&[[4.0, 0.0], [8.0, 4.0], [4.0, 8.0], [0.0, 4.0]]);
    assert_eq!(hull_cells(&tilted), [(0, 0)]);
}

#[test]
fn a_selection_becomes_a_template_from_an_anchor_on_the_cell_grid_and_is_saved() {
    let (dir, mut editing) = open();
    let mut lamp = rock(100.0, 100.0);
    lamp.settings = Some(fields(
        json!({"texts": {"sign": "Inn"}, "light": {"night": true}}),
    ));
    lamp.tilt = -30.0;
    lamp.spin = 90.0;
    lamp.segments = 7;
    lamp.spots = Some(wanderdelve_source::placements::Spots {
        foot: [0.0, 0.0, -2.0],
        top: [0.0, 0.5, 2.0],
    });
    let objects = editing.place_objects(vec![lamp, rock(140.0, 120.0)]).unwrap();
    let hut = editing
        .place_structure("cott0001", &[120.0, 140.0], 90.0)
        .unwrap();
    editing
        .package
        .lands
        .get_mut("main")
        .unwrap()
        .records
        .insert(SLABS, "slab0001", slab("slab0001", 90.0, 12.0, 90.0))
        .unwrap();
    let t = editing
        .capture_template(
            " Inn ",
            &objects,
            std::slice::from_ref(&hut.id),
            &["slab0001".to_string()],
            true,
        )
        .unwrap();
    // Their middle is (115, 115): the nearest cell corner is (112, 112), at the ground's 10 ft.
    assert_eq!(t.name, "Inn");
    assert_eq!(t.objects[0].at, [-12.0, -12.0]);
    assert_eq!(t.objects[0].y, None, "on the ground");
    assert_eq!(t.objects[0].texts, Some(fields(json!({"sign": "Inn"}))));
    assert_eq!(t.objects[0].light, Some(fields(json!({"night": true}))));
    assert_eq!(
        (t.objects[0].tilt, t.objects[0].spin),
        ((-30.0f64).to_radians(), 90.0f64.to_radians())
    );
    assert_eq!((t.objects[1].tilt, t.objects[1].spin), (0.0, 0.0));
    assert_eq!((t.objects[0].segments, t.objects[1].segments), (7, 1));
    assert_eq!(t.objects[0].spots.unwrap().top, [0.0, 0.5, 2.0]);
    assert_eq!(t.objects[1].spots, None);
    assert_eq!(t.structures[0].at, [8.0, 0.0, 28.0]);
    assert_eq!(t.structures[0].turn, 90.0);
    assert_eq!(t.slabs[0]["at"], json!([-22.0, 2.0, -22.0]));
    assert!(t.slabs[0].get("id").is_none());
    let ground = t.ground.as_ref().unwrap();
    assert!(
        ground.len() > 20 && ground.iter().all(|c| c.2 == 0.0),
        "flat ground under it"
    );
    assert!(editing.capture_template("Nothing", &[], &[], &[], false).is_err());
    assert!(
        editing.capture_template(" ", &objects, &[], &[], false).is_err(),
        "no name"
    );

    let id = editing.save_template(t.clone(), None).unwrap();
    assert_eq!(id.len(), 8);
    let listed = editing.templates().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].id.as_str(), listed[0].name.as_str()),
        (id.as_str(), "Inn")
    );
    let read = Package::read(dir.path()).unwrap();
    let asset = read.assets.get("templates", &id).unwrap();
    assert_eq!(asset.meta["name"], "Inn");
    let saved: Template = serde_json::from_slice(&asset.bytes).unwrap();
    assert_eq!(saved.objects, t.objects);
    let mut renamed = t.clone();
    renamed.name = "Big inn".into();
    assert_eq!(editing.save_template(renamed, Some(&id)).unwrap(), id);
    assert_eq!(editing.templates().unwrap()[0].name, "Big inn");
    assert!(editing.save_template(t, Some("nothing0")).is_err());
}

#[test]
fn a_template_stamps_whole_turned_about_its_anchor_or_not_at_all_and_undoes() {
    let (_dir, mut editing) = open();
    let t = Template {
        id: "inn00001".into(),
        name: "Inn".into(),
        objects: vec![TemplateObject {
            kind: "stock-objects:rock".into(),
            at: [10.0, 0.0],
            yaw: 0.0,
            tilt: 0.25,
            spin: -std::f64::consts::FRAC_PI_2,
            scale: 1.0,
            segments: 5,
            spots: Some(wanderdelve_source::placements::Spots {
                foot: [1.0, 0.0, -2.0],
                top: [0.0; 3],
            }),
            ..TemplateObject::default()
        }],
        structures: vec![crate::templates::TemplateStructure {
            structure: "cott0001".into(),
            at: [0.0, 0.0, 20.0],
            turn: 0.0,
        }],
        slabs: vec![fields(json!({"at": [-20, 2, 0], "turn": [0, 0, 0],
            "outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "thickness": 1}))],
        ..Template::default()
    };
    let preview = editing.preview(&t, &[400.0, 400.0], 90.0).unwrap();
    assert!(
        editing.structures().is_empty() && !editing.changed(),
        "a preview changes nothing"
    );
    let stamped = editing.stamp(&t, &[400.0, 400.0], 90.0).unwrap();
    assert_eq!(
        (preview.at, &preview.structures, &preview.slabs),
        (stamped.at, &stamped.structures, &stamped.slabs),
        "the preview shows it as stamped"
    );
    assert_eq!(preview.objects[0].at, stamped.objects[0].at);
    // On the ground's mean, 10 ft. A quarter turn takes east to north, and south to east.
    assert_eq!(stamped.at, [400.0, 10.0, 400.0]);
    assert_eq!(stamped.objects[0].at, [400.0, 390.0]);
    assert_eq!(stamped.objects[0].turn, 90.0);
    assert_eq!(
        (stamped.objects[0].tilt, stamped.objects[0].spin),
        (14.3239, 270.0),
        "tilt and spin go to degrees, and turning it about the anchor leaves them"
    );
    assert_eq!(stamped.objects[0].segments, 5);
    assert_eq!(
        stamped.objects[0].spots.unwrap().foot,
        [1.0, 0.0, -2.0],
        "in its own axes, so turning leaves them"
    );
    assert_eq!(
        stamped.objects[0].settings.as_ref().unwrap()["template"],
        "inn00001"
    );
    assert_eq!(stamped.structures[0].at, [420.0, 10.0, 400.0]);
    assert_eq!(
        stamped.structures[0].turn, 270.0,
        "a structure turns the other way"
    );
    assert_eq!(stamped.structures[0].template.as_deref(), Some("inn00001"));
    assert_eq!(stamped.slabs[0]["at"], json!([400.0, 12.0, 420.0]));
    assert_eq!(stamped.slabs[0]["turn"], json!([90.0, 0, 0]));
    assert_eq!(editing.structures().len(), 1);
    assert_eq!(editing.package.lands["main"].records.of(SLABS).count(), 1);

    // Where its cottage would overlap the one standing, nothing's placed, though it previews.
    let objects = editing.terrain().read_placed(|p| p.all().count());
    assert!(editing.preview(&t, &[405.0, 405.0], 90.0).is_ok());
    assert!(editing.stamp(&t, &[405.0, 405.0], 90.0).is_err());
    assert_eq!(editing.terrain().read_placed(|p| p.all().count()), objects);
    assert_eq!(editing.package.lands["main"].records.of(SLABS).count(), 1);
    assert!(
        editing.stamp(&t, &[9000.0, 400.0], 0.0).is_err(),
        "off the ground"
    );
    let high = editing.stamp(&t, &[1000.0, 50.0, 400.0], 0.0).unwrap();
    assert_eq!(high.at[1], 50.0);

    editing.end_stroke();
    editing.undo();
    editing.undo();
    assert!(editing.structures().is_empty());
    assert_eq!(editing.package.lands["main"].records.of(SLABS).count(), 0);
    assert_eq!(editing.terrain().read_placed(|p| p.all().count()), 0);
    assert_eq!(CELL_FT, 8.0);
}

#[test]
fn another_packages_templates_are_listed_and_stamped_with_its_names() {
    let (dir, installed) = crate::surface_tests::package();
    crate::growing_tests::objects(&installed);
    let root = installed.join("bio/assets/templates");
    std::fs::create_dir_all(&root).unwrap();
    let meta = json!({"name": "Rocks", "collection": "wild", "file": "rock0001.structure.json"});
    std::fs::write(root.join("rock0001.json"), meta.to_string()).unwrap();
    let t = json!({"id": "rock0001", "name": "Rocks", "slabs": [],
        "objects": [{"type": "rock", "at": [0, 0], "yaw": 0, "scale": 1}, {"type": "rock", "at": [16, 0], "yaw": 0, "scale": 1}]});
    std::fs::write(root.join("rock0001.structure.json"), t.to_string()).unwrap();
    let mut editing = Editing::open(&dir.path().join("hills"), None).unwrap();
    editing.read_biomes(&[installed]).unwrap();
    let listed = editing.templates().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "bio:rock0001");
    assert_eq!(listed[0].collection.as_deref(), Some("wild"));
    let stamped = editing
        .stamp_template("bio:rock0001", &[500.0, 500.0], 0.0)
        .unwrap();
    assert_eq!(stamped.objects.len(), 2);
    assert_eq!(stamped.objects[0].kind, "bio:rock");
    assert!(
        editing
            .stamp_template("bio:nothing0", &[500.0, 500.0], 0.0)
            .is_err()
    );
}
