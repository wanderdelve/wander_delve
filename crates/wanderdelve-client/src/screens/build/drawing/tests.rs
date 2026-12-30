//! Draws on a plan in a test window, by where things are on it in feet.
use super::super::testing::{Window, window_of};
use super::super::{Kind, Library};
use super::*;
use crate::{Shared, testing};
use egui::{Event, Modifiers};
use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_source::{Manifest, Package};

/// The starter plan, a floor 20 ft square with its entrance at [0, 0], open to draw on.
fn window() -> (tempfile::TempDir, Window) {
    window_from(Harness::builder())
}

fn window_from(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    window_in(
        builder,
        Manifest::new("workshop", "Workshop"),
        testing::fileless(),
    )
}

fn window_in(
    builder: HarnessBuilder<(Library, Shared)>,
    manifest: Manifest,
    shared: Shared,
) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(manifest).write(dir.path()).unwrap();
    let mut lib = Library::open(dir.path(), Kind::Structure, &shared).unwrap();
    lib.name = "Barn".into();
    lib.add(false).unwrap();
    lib.save().unwrap();
    let mut h = window_of(builder, lib, shared);
    press(&mut h, "Edit plan");
    let tool = h.get_by_label("Entrance").rect();
    let canvas = h.get_by_label("Floor plan").rect();
    assert!(
        canvas.right() < tool.left() && tool.right() < testing::SIZE.x,
        "{tool:?}"
    );
    assert!(tool.height() < 40., "{tool:?}");
    (dir, h)
}

fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run();
    h.get_by_label(label).click();
    h.run();
}

fn drawing(h: &Window) -> &Drawing {
    &h.state().0.preview.drawing
}

/// Drags from one place on the plan to another, or clicks where they're the same.
fn drag(h: &mut Window, a: Point, b: Point) {
    let [from, to] = [a, b].map(|p| drawing(h).screen(p));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

fn click(h: &mut Window, p: Point) {
    drag(h, p, p);
}

/// The floor shown, as it is in the package.
fn floor(h: &Window) -> Value {
    let lib = &h.state().0;
    assert_eq!(lib.draft, lib.original);
    let plan = Value::Object(lib.catalog.definition(Kind::Structure, &lib.id).unwrap());
    plan["floors"][lib.preview.drawing.index(&plan).unwrap()].clone()
}

fn note(h: &Window) -> Option<&str> {
    drawing(h).note.as_deref()
}

fn count(v: &Value, key: &str) -> usize {
    v[key].as_array().map_or(0, Vec::len)
}

#[test]
fn what_is_drawn_goes_in_the_package_and_undoes_a_step_at_a_time() {
    let (_dir, mut h) = window();
    press(&mut h, "Rectangle");
    drag(&mut h, [10., -20.], [16., -10.]);
    let f = floor(&h);
    assert_eq!(f["pieces"][1], json!({"op": "add", "rect": [10, -20, 16, -10]}));
    assert_eq!(count(&f, "areas"), 1, "joined on");
    assert!(h.state().0.catalog.changed());

    press(&mut h, "Circle");
    press(&mut h, "Cut away");
    drag(&mut h, [-6., -14.], [-3., -14.]);
    assert_eq!(note(&h), None);
    let f = floor(&h);
    assert_eq!(f["pieces"][2], json!({"op": "cut", "circle": [-6, -14, 3]}));

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(count(&floor(&h), "pieces"), 2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(count(&floor(&h), "pieces"), 0, "as it began");
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run();
    assert_eq!(count(&floor(&h), "pieces"), 2, "the first again");
}

#[test]
fn a_piece_drags_by_its_middle_and_its_handles_and_delete_takes_it_away() {
    let (_dir, mut h) = window();
    press(&mut h, "Rectangle");
    drag(&mut h, [12., -10.], [18., -4.]);
    press(&mut h, "Select");
    let piece = |h: &Window| floor(h)["pieces"][1]["rect"].clone();
    drag(&mut h, [15., -7.], [17., -9.]);
    assert_eq!(piece(&h), json!([14, -12, 20, -6]));
    drag(&mut h, [20., -6.], [22., -3.]);
    assert_eq!(piece(&h), json!([14, -12, 22, -3]));
    h.key_press(Key::Delete);
    h.run();
    assert_eq!(count(&floor(&h), "pieces"), 1);
}

#[test]
fn an_outline_closes_on_its_first_corner_and_escape_lets_go_of_one_begun() {
    let (_dir, mut h) = window();
    press(&mut h, "Outline");
    for p in [[10., -20.], [18., -20.], [10., -8.], [10., -20.]] {
        click(&mut h, p);
    }
    let f = floor(&h);
    assert_eq!(f["pieces"][1]["outline"], json!([[10, -20], [18, -20], [10, -8]]));
    click(&mut h, [2., -5.]);
    assert_eq!(drawing(&h).chain.len(), 1);
    h.key_press(Key::Escape);
    h.run();
    assert!(drawing(&h).chain.is_empty());
    assert!(!h.state().0.leaving, "only let go");
}

#[test]
fn walls_are_drawn_restyled_curved_and_bent() {
    let (_dir, mut h) = window();
    press(&mut h, "Wall");
    drag(&mut h, [-10., -10.], [10., -10.]);
    assert_eq!(count(&floor(&h), "lines"), 5);
    press(&mut h, "Select");
    let held = |h: &Window| {
        let Some(Part::Wall(at)) = drawing(h).picked else {
            panic!("no wall's picked")
        };
        floor(h)["walls"][at.wall].clone()
    };
    click(&mut h, [4., -10.]);
    press(&mut h, "Low wall");
    assert_eq!(held(&h)["height"], json!(3.5));
    press(&mut h, "Rail");
    assert_eq!(held(&h)["rail"], true);
    press(&mut h, "Full wall");
    press(&mut h, "Curved");
    drag(&mut h, [0., -10.], [0., -14.]);
    assert_ne!(held(&h)["arc"].as_f64().unwrap_or_default(), 0.);
    press(&mut h, "Take away (Delete)");
    assert_eq!(count(&floor(&h), "lines"), 4);
}

#[test]
fn openings_are_cut_slid_and_set() {
    let (_dir, mut h) = window();
    press(&mut h, "Opening");
    press(&mut h, "Window");
    click(&mut h, [10., -10.]);
    let held = |h: &Window| {
        let Some(Part::Opening(at, k)) = drawing(h).picked else {
            panic!("no opening's picked")
        };
        floor(h)["walls"][at.wall]["openings"][k].clone()
    };
    let o = held(&h);
    assert_eq!((&o["kind"], &o["width"]), (&json!("window"), &json!(4)));
    assert_eq!((&o["sill"], &o["glass"]), (&json!(4), &json!(true)));
    // Its glass lets only light through, shining by itself or not, till it has none.
    press(&mut h, "Translucent");
    press(&mut h, "Shines");
    let o = held(&h);
    assert_eq!(
        (&o["translucent"], &o["shines"]),
        (&json!(true), &json!("#ffd9a0"))
    );
    press(&mut h, "Shines");
    assert!(held(&h).get("shines").is_none());
    press(&mut h, "Shines");
    press(&mut h, "Glass");
    let o = held(&h);
    assert!(o.get("translucent").is_none() && o.get("shines").is_none(), "{o}");
    press(&mut h, "Glass");
    let along = o["along"].as_f64().unwrap();
    press(&mut h, "Select");
    drag(&mut h, [10., -10.], [10., -14.]);
    assert_eq!((held(&h)["along"].as_f64().unwrap() - along).abs(), 4.);
    press(&mut h, "Kind");
    press(&mut h, "Door");
    let o = held(&h);
    assert_eq!(o["kind"], "doorway");
    assert!(o.get("glass").is_none() && o.get("sill").is_none(), "{o}");
    // One that doesn't fit says so, and changes nothing.
    press(&mut h, "Opening");
    let before = floor(&h);
    click(&mut h, [10., -14.]);
    assert!(h.query_by_label("It doesn't fit there.").is_some());
    assert_eq!(floor(&h), before);
}

#[test]
fn a_room_is_drawn_named_and_taken_away() {
    let (_dir, mut h) = window();
    press(&mut h, "Room");
    for p in [[-10., -20.], [0., -20.], [0., -10.], [-10., -20.]] {
        click(&mut h, p);
    }
    h.get_by_label("Room name").click();
    h.run();
    h.get_by_label("Room name").type_text("Pantry");
    h.run();
    // It's kept once it's typed.
    click(&mut h, [30., 10.]);
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(floor(&h)["rooms"][0]["name"], "Pantry");
    press(&mut h, "Pantry");
    press(&mut h, "Take away (Delete)");
    assert_eq!(count(&floor(&h), "rooms"), 0);
}

#[test]
fn the_entrance_moves_the_plan_about_it_and_the_view_stays() {
    let (_dir, mut h) = window();
    press(&mut h, "Entrance");
    let (door, corner) = (drawing(&h).screen([10., -10.]), drawing(&h).screen([-10., -20.]));
    click(&mut h, [10., -10.]);
    let f = floor(&h);
    assert_eq!(f["areas"][0][0], json!([-20, -10]));
    let d = drawing(&h);
    assert!(d.screen([0., 0.]).distance(door) < 0.5);
    assert!(d.screen([-20., -10.]).distance(corner) < 0.5);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(floor(&h)["areas"][0][0], json!([-10, -20]), "undone in one step");
}

#[test]
fn the_view_pans_and_zooms_toward_the_pointer() {
    let (_dir, mut h) = window();
    let at = drawing(&h).screen([5., -5.]);
    let scale = drawing(&h).scale.unwrap();
    h.hover_at(at);
    h.run();
    h.event(Event::Zoom(1.5));
    h.run();
    assert!(drawing(&h).scale.unwrap() > scale);
    assert!(drawing(&h).screen([5., -5.]).distance(at) < 0.5);
    let centre = drawing(&h).centre;
    drag(&mut h, [13., -5.], [15., -5.]);
    assert!((drawing(&h).centre[0] - centre[0] + 2.).abs() < 0.2);
    press(&mut h, "Fit in view");
    assert_eq!(drawing(&h).scale, Some(scale));
}

fn plan(h: &Window) -> Value {
    let lib = &h.state().0;
    assert_eq!(lib.draft, lib.original);
    Value::Object(lib.catalog.definition(Kind::Structure, &lib.id).unwrap())
}

/// Picks `choice` from the drop-down labelled `label`.
fn choose(h: &mut Window, label: &str, choice: &str) {
    press(h, label);
    press(h, choice);
}

#[test]
fn floors_are_added_moved_raised_and_taken_away() {
    let (_dir, mut h) = window();
    press(&mut h, "Copy this floor");
    let p = plan(&h);
    assert_eq!(p["floors"][1]["y"], 13);
    assert_eq!(drawing(&h).floor, "floor2");
    assert_eq!(drawing(&h).behind, "ground");
    press(&mut h, "Move floor");
    drag(&mut h, [0., -10.], [4., -10.]);
    assert_eq!(plan(&h)["floors"][1]["areas"][0][0], json!([-6, -20]));
    press(&mut h, "This floor");
    press(&mut h, "Turn right");
    press(&mut h, "Make it the ground floor");
    let p = plan(&h);
    assert_eq!(
        (&p["ground"], &p["floors"][1]["y"]),
        (&json!("floor2"), &json!(0))
    );
    assert_eq!(p["floors"][0]["y"], -13);
    choose(&mut h, "Floor", "ground at -13 ft");
    press(&mut h, "Take this floor away");
    assert_eq!(count(&plan(&h), "floors"), 1);
    press(&mut h, "Undo");
    assert_eq!(count(&plan(&h), "floors"), 2);
}

#[test]
fn stairs_are_drawn_dragged_and_say_whats_wrong() {
    let (_dir, mut h) = window();
    press(&mut h, "Stairs and ramps");
    drag(&mut h, [-3., -2.], [3., -2.]);
    assert!(note(&h).unwrap().contains("no floor over"));
    press(&mut h, "Copy this floor");
    choose(&mut h, "Floor", "ground at 0 ft");
    press(&mut h, "Stairs and ramps");
    drag(&mut h, [-3., -1.], [3., -1.]);
    let c = plan(&h)["connections"][0].clone();
    assert_eq!((&c["lower"], &c["upper"]), (&json!("ground"), &json!("floor2")));
    assert_eq!(c["width"], 6);
    // It climbs off the far side of the floor over it, till its head's dragged back.
    assert!(drawing(&h).trouble_of(0).is_some());
    press(&mut h, "Select");
    let head = [0, 1].map(|k| c["head"][k].as_f64().unwrap());
    drag(&mut h, head, [head[0], head[1] + 30.]);
    assert_eq!(drawing(&h).trouble_of(0), None);
    press(&mut h, "As a ramp");
    assert_eq!(plan(&h)["connections"][0]["kind"], "ramp");
    h.key_press(Key::Delete);
    h.run();
    assert_eq!(count(&plan(&h), "connections"), 0);
}

#[test]
fn a_passage_joins_two_doorways_clicked() {
    let (_dir, mut h) = window();
    press(&mut h, "New floor");
    press(&mut h, "Rectangle");
    drag(&mut h, [-8., 8.], [8., 16.]);
    press(&mut h, "This floor");
    h.get_by_label("Up").scroll_to_me();
    h.run();
    h.get_by_label("Up").click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label("Up").type_text("3");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(plan(&h)["floors"][1]["y"], 3);
    press(&mut h, "Opening");
    click(&mut h, [0., 8.]);
    press(&mut h, "Passage");
    click(&mut h, [0., 0.]);
    assert!(drawing(&h).from.is_some());
    click(&mut h, [0., 8.]);
    assert_eq!(note(&h), None);
    let p = plan(&h);
    assert_eq!(p["connections"][0]["kind"], "passage");
    assert_eq!(count(&p, "floors"), 3, "with a floor across the gap");
    assert_eq!(drawing(&h).picked, Some(Part::Connection(0)));
    press(&mut h, "Take away (Delete)");
    let p = plan(&h);
    assert_eq!((count(&p, "floors"), count(&p, "connections")), (2, 0));
}

#[test]
fn roofs_are_fitted_drawn_moved_and_restyled() {
    let (_dir, mut h) = window();
    choose(&mut h, "Floor", "Roofs");
    press(&mut h, "Fit to the top floor");
    let p = plan(&h);
    assert_eq!(
        (&p["roofs"][0]["style"], &p["roofs"][0]["y"]),
        (&json!("gable"), &json!(12))
    );
    press(&mut h, "Outline");
    for p in [[10., -20.], [16., -20.], [16., -10.], [13., -16.], [10., -20.]] {
        click(&mut h, p);
    }
    assert!(h.query_by_label_contains("It's drawn flat").is_some());
    h.key_press(Key::Delete);
    h.run();
    press(&mut h, "Rectangle");
    drag(&mut h, [10., -20.], [16., -10.]);
    assert_eq!(count(&plan(&h), "roofs"), 2);
    assert!(h.query_by_label_contains("It's drawn flat").is_none());
    choose(&mut h, "Style", "Balcony");
    let r = plan(&h)["roofs"][1].clone();
    assert_eq!((&r["style"], &r["edge"]), (&json!("balcony"), &json!("rail")));
    press(&mut h, "Select");
    drag(&mut h, [13., -15.], [15., -15.]);
    assert_eq!(plan(&h)["roofs"][1]["outline"][0], json!([12, -20]));
    h.key_press(Key::Delete);
    h.run();
    assert_eq!(count(&plan(&h), "roofs"), 1);
}

#[test]
fn a_hole_is_cut_with_a_rail_round_it() {
    let (_dir, mut h) = window();
    press(&mut h, "Rectangle");
    press(&mut h, "Hole");
    drag(&mut h, [-4., -12.], [0., -8.]);
    assert_eq!(count(&floor(&h), "holes"), 1);
    press(&mut h, "Rail round it");
    let f = floor(&h);
    assert_eq!(f["pieces"][1]["rail"], true);
    let rails = f["walls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["rail"] == true);
    assert_eq!(rails.count(), 4);
}

#[test]
fn a_walkable_hole_stays_floor_and_is_written_out_clear() {
    let (_dir, mut h) = window();
    press(&mut h, "Rectangle");
    press(&mut h, "Hole");
    drag(&mut h, [-4., -12.], [0., -8.]);
    press(&mut h, "Walkable");
    let f = floor(&h);
    assert_eq!(f["pieces"][1]["walkable"], true);
    assert_eq!(count(&f, "holes"), 0, "walked on as floor");
    assert_eq!(count(&f, "clear"), 1);
    press(&mut h, "Walkable");
    let f = floor(&h);
    assert_eq!((count(&f, "holes"), count(&f, "clear")), (1, 0));
}

#[test]
fn problems_are_listed_gone_to_and_dismissed() {
    let (_dir, mut h) = window();
    press(&mut h, "Wall");
    drag(&mut h, [10., -10.], [16., -10.]);
    press(&mut h, "Copy this floor");
    press(&mut h, "4 problems");
    press(&mut h, "A wall on floor ground stands off the floor.");
    assert_eq!(drawing(&h).here(&h.state().0.draft), "ground");
    assert!(matches!(drawing(&h).picked, Some(Part::Wall(_))));
    h.key_press(Key::Delete);
    h.run();
    press(
        &mut h,
        "Nothing reaches floor ground copy: no way in from outside, stairs, a ramp or a passage.",
    );
    assert_eq!(drawing(&h).floor, "floor2");
    let open = |h: &Window| drawing(h).problems.1.iter().filter(|p| !p.dismissed).count();
    let before = open(&h);
    h.query_all_by_label("Not a problem").next().unwrap().click();
    h.run();
    assert_eq!(open(&h), before - 1);
    assert_eq!(count(&plan(&h), "dismissed"), 1);
    press(&mut h, "Bring back");
    assert_eq!(open(&h), before);
    assert!(plan(&h).get("dismissed").is_none());
}

/// The window again, with a chest 4 ft wide and 2 ft deep in the package.
fn window_with_a_chest(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    let (dir, mut h) = window_from(builder);
    let lib = &mut h.state_mut().0;
    let made = lib
        .catalog
        .add_definition(Kind::Object, "Chest", &Default::default())
        .unwrap();
    let id = made["id"].as_str().unwrap().to_owned();
    let pieces = json!([{"type": "box", "at": [0, 0, 0], "size": [4, 3, 2], "color": 0}]);
    let fields = [("pieces".to_owned(), pieces)].into_iter().collect();
    lib.catalog.change_definition(Kind::Object, &id, &fields).unwrap();
    lib.refresh().unwrap();
    h.run();
    (dir, h)
}

#[test]
fn objects_are_chosen_stood_against_walls_turned_and_dragged() {
    let (_dir, mut h) = window_with_a_chest(Harness::builder());
    press(&mut h, "Object");
    click(&mut h, [0., -10.]);
    assert_eq!(note(&h), Some("Choose an object first."));
    press(&mut h, "Chest");
    press(&mut h, "Turn a quarter");
    click(&mut h, [0., -10.]);
    assert_eq!(note(&h), None);
    let object = |h: &Window, k: usize| floor(h)["objects"][k].clone();
    let first = object(&h, 0);
    assert_eq!(first["at"], json!([0, -10]));
    assert_eq!(first["yaw"], -1.571, "faces west");
    assert_eq!(first["footprint"]["rect"], json!([4.0, 2.0]));
    assert!(
        first.get("tilt").is_none() && first.get("spin").is_none(),
        "upright"
    );

    click(&mut h, [5., -18.8]);
    let second = object(&h, 1);
    assert_eq!(second["yaw"], 0, "it backs onto the north wall");
    let back = second["at"][1].as_f64().unwrap() - 1.;
    assert!(
        (-20. ..-19.).contains(&back),
        "its back's at the wall's face: {back}"
    );

    press(&mut h, "Select");
    drag(&mut h, [0., -10.], [2., -7.]);
    assert_eq!(object(&h, 0)["at"], json!([2, -7]));
    assert_eq!(drawing(&h).picked, Some(Part::Object(0)));
    drag(&mut h, [2., -7.], [3., -6.]);
    assert_eq!(object(&h, 0)["at"], json!([3, -6]), "it drags again");
    let retype = |h: &mut Window, label: &str, text: &str| {
        h.get_by_label(label).scroll_to_me();
        h.run();
        h.get_by_label(label).click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.get_by_label(label).type_text(text);
        h.run();
        h.key_press(Key::Enter);
        h.run();
    };
    retype(&mut h, "Tilted", "30");
    retype(&mut h, "Spun", "90");
    let tipped = object(&h, 0);
    assert_eq!(tipped["tilt"], 0.524, "leaning forward 30°");
    assert_eq!(
        tipped["spin"], 4.712,
        "a quarter clockwise, kept counterclockwise"
    );
    retype(&mut h, "Tilted", "0");
    assert!(object(&h, 0).get("tilt").is_none(), "taken away upright");
    drag(&mut h, [3., -6.], [2., -7.]);
    click(&mut h, [2., -7.]);
    assert_eq!(drawing(&h).picked, None, "past it, where no piece is");
    click(&mut h, [2., -7.]);
    h.key_press(Key::Delete);
    h.run();
    assert_eq!(count(&floor(&h), "objects"), 1);
}

#[test]
fn lights_hang_on_walls_or_stand_and_change_kind() {
    let (_dir, mut h) = window();
    press(&mut h, "Light");
    click(&mut h, [0., -10.]);
    assert_eq!(note(&h), Some("A sconce goes on a wall."));
    click(&mut h, [9., -10.]);
    let light = |h: &Window| floor(h)["lights"][0].clone();
    let sconce = light(&h);
    assert_eq!(
        (&sconce["yaw"], &sconce["up"]),
        (&json!(270), &json!(6)),
        "it faces in"
    );
    press(&mut h, "Select");
    let x = sconce["at"][0].as_f64().unwrap();
    drag(&mut h, [x, -10.], [x, -5.]);
    assert_eq!(light(&h)["at"], json!([sconce["at"][0], -5]));
    choose(&mut h, "Kind of light", "Lamp");
    assert_eq!(light(&h)["up"], 8);
    assert!(light(&h).get("yaw").is_none());
    press(&mut h, "Take away (Delete)");
    assert_eq!(count(&floor(&h), "lights"), 0);
}

#[test]
fn marks_are_put_on_walls_dragged_changed_and_taken_away() {
    let (_dir, mut h) = window();
    press(&mut h, "Mark");
    click(&mut h, [0., -10.]);
    assert_eq!(note(&h), Some("A mark goes on one of this floor's walls."));
    // The back wall runs from the east to the west, so its inside is its left or right by its way.
    press(&mut h, "Cracks");
    click(&mut h, [0., -19.]);
    let marks = |h: &Window, wall: usize| floor(h)["walls"][wall]["marks"].clone();
    let made = marks(&h, 2)[0].clone();
    assert_eq!((&made["kind"], &made["along"]), (&json!("cracks"), &json!(8.5)));
    press(&mut h, "Select");
    drag(&mut h, [0., -19.1], [4., -19.1]);
    assert_eq!(marks(&h, 2)[0]["along"], 4.5);
    press(&mut h, "Other side of the wall");
    assert_ne!(marks(&h, 2)[0]["side"], made["side"]);
    choose(&mut h, "Kind of mark", "Fresco");
    assert_eq!(marks(&h, 2)[0]["kind"], "fresco");
    press(&mut h, "Other side of the wall");
    click(&mut h, [4., -19.1]);
    assert_eq!(
        drawing(&h).picked,
        Some(Part::Wall(WallAt { floor: 0, wall: 2 })),
        "the wall's under it"
    );
    click(&mut h, [14., -10.]);
    drag(&mut h, [4., -19.1], [9.1, -10.]);
    assert_eq!(marks(&h, 2), Value::Null);
    assert_eq!(marks(&h, 1)[0]["along"], 8.5, "its middle's where it was put");
    press(&mut h, "Take away (Delete)");
    assert_eq!(marks(&h, 1), Value::Null);
}

/// The window with a new ship in it, among the stock packages.
fn window_with_a_ship(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    let mut manifest = Manifest::new("workshop", "Workshop");
    manifest.dependencies.push(wanderdelve_source::Dependency {
        slug: "stock-objects".into(),
        version: Some("1.0".parse().unwrap()),
        hash: None,
    });
    let mut shared = testing::fileless();
    shared.folders = crate::folders::Folders::at(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata"));
    let (dir, mut h) = window_in(builder, manifest, shared);
    h.state_mut().0.name = "Gull".into();
    press(&mut h, "3D view");
    press(&mut h, "Add a ship");
    press(&mut h, "Edit plan");
    assert_eq!(h.state().0.error, None);
    (dir, h)
}

#[test]
fn a_ships_deck_is_cut_to_its_hull_and_follows_it() {
    let (_dir, mut h) = window_with_a_ship(Harness::builder());
    assert!(
        h.query_by_label("Entrance").is_none(),
        "she's boarded, not entered"
    );
    choose(&mut h, "Hull", "carrack");
    assert_eq!(note(&h), None);
    let long = |h: &Window| {
        let f = floor(h);
        let xs: Vec<f64> = f["areas"][0]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_f64().unwrap())
            .collect();
        xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)
    };
    let whole = long(&h);
    assert!(whole > 130., "{whole}");
    assert_eq!(count(&floor(&h), "walls"), 0, "her hull's her walls");
    press(&mut h, "Rectangle");
    press(&mut h, "Cut away");
    drag(&mut h, [0., -40.], [90., 40.]);
    assert_eq!(note(&h), None);
    assert!(long(&h) < whole / 1.5);
    assert!(
        floor(&h)["areas"][0].as_array().unwrap().len() > 4,
        "still her shape"
    );
    choose(&mut h, "Hull", "galleon");
    assert!(plan(&h)["hull"]["shape"].as_str().unwrap().ends_with("galleon"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    assert!(plan(&h)["hull"]["shape"].as_str().unwrap().ends_with("carrack"));
}

#[test]
#[ignore = "needs a GPU; run by hand to look the floor plan over"]
fn pictures_of_the_floor_plan() {
    let (_dir, mut h) = window_with_a_chest(Harness::builder().wgpu());
    let dir = crate::testing::pictures_dir();
    let picture = |h: &mut Window, name: &str| {
        let image = h.render().expect("the GPU draws the plan");
        image.save(dir.join(format!("plan-{name}.png"))).unwrap();
    };
    press(&mut h, "Rectangle");
    drag(&mut h, [10., -20.], [22., -8.]);
    press(&mut h, "Circle");
    drag(&mut h, [-10., -20.], [-4., -20.]);
    press(&mut h, "Cut away");
    drag(&mut h, [-2., -8.], [1., -8.]);
    press(&mut h, "Wall");
    drag(&mut h, [10., -20.], [10., -8.]);
    press(&mut h, "Opening");
    press(&mut h, "Window");
    click(&mut h, [22., -14.]);
    press(&mut h, "Room");
    for p in [[10., -20.], [22., -20.], [22., -8.], [10., -8.], [10., -20.]] {
        click(&mut h, p);
    }
    press(&mut h, "Select");
    press(&mut h, "Fit in view");
    click(&mut h, [22., -14.]);
    picture(&mut h, "opening");
    click(&mut h, [18., -10.]);
    picture(&mut h, "piece");
    press(&mut h, "Circle");
    press(&mut h, "Add floor");
    let [from, to] = [[0., -2.], [5., -2.]].map(|p| drawing(&h).screen(p));
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    picture(&mut h, "drawing");
    h.drop_at(to);
    h.run();
    press(&mut h, "Object");
    press(&mut h, "Chest");
    click(&mut h, [2., -18.8]);
    click(&mut h, [-7., -11.]);
    press(&mut h, "Light");
    click(&mut h, [21., -11.]);
    press(&mut h, "Chandelier");
    click(&mut h, [4., -12.]);
    press(&mut h, "Mark");
    click(&mut h, [4., -1.]);
    press(&mut h, "Blood");
    click(&mut h, [9., -6.]);
    picture(&mut h, "decor");
    press(&mut h, "Copy this floor");
    choose(&mut h, "Floor", "ground at 0 ft");
    press(&mut h, "Stairs and ramps");
    press(&mut h, "Switchback");
    drag(&mut h, [3., -4.], [8., -4.]);
    press(&mut h, "Select");
    picture(&mut h, "stairs");
    choose(&mut h, "Floor", "Roofs");
    press(&mut h, "Fit to the top floor");
    press(&mut h, "Fit in view");
    click(&mut h, [5., -12.]);
    picture(&mut h, "roofs");

    let (_dir, mut h) = window_with_a_ship(Harness::builder().wgpu());
    choose(&mut h, "Hull", "carrack");
    press(&mut h, "Fit in view");
    picture(&mut h, "ship");
}

#[test]
fn a_buildings_walls_lean_out_as_set() {
    let (_dir, mut h) = window();
    press(&mut h, "This structure");
    assert!(h.query_by_label("Lean stops at").is_none(), "only once it leans");
    for (label, text) in [("Walls lean out", "0.08"), ("Lean stops at", "6")] {
        h.get_by_label(label).scroll_to_me();
        h.run();
        h.get_by_label(label).click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.get_by_label(label).type_text(text);
        h.run();
        h.key_press(Key::Enter);
        h.run();
    }
    let p = plan(&h);
    assert_eq!(
        (p["lean"].as_f64(), p["leanTop"].as_f64()),
        (Some(0.08), Some(6.))
    );
}
