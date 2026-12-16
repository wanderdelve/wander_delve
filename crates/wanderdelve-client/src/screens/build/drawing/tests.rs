//! Draws on a plan in a test window, by where things are on it in feet.
use super::super::{Kind, Library};
use super::*;
use crate::{Shared, testing};
use egui::{Event, Modifiers};
use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_source::{Manifest, Package};

type Window = Harness<'static, (Library, Shared)>;

/// The starter plan, a floor 20 ft square with its entrance at [0, 0], open to draw on.
fn window() -> (tempfile::TempDir, Window) {
    window_from(Harness::builder())
}

fn window_from(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("workshop", "Workshop"))
        .write(dir.path())
        .unwrap();
    let shared = testing::fileless();
    let mut lib = Library::open(dir.path(), Kind::Structure, &shared).unwrap();
    lib.name = "Barn".into();
    lib.add(false).unwrap();
    lib.save().unwrap();
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (lib, shared): &mut (Library, Shared)| {
            crate::theme::install(ui.ctx());
            let done = lib.draw(ui, shared);
            lib.error = done.err().or(lib.error.take());
        },
        (lib, shared),
    );
    press(&mut h, "Edit plan");
    let tool = h.get_by_label("Entrance").rect();
    assert!(tool.right() < testing::SIZE.x && tool.height() < 40., "{tool:?}");
    (dir, h)
}

fn press(h: &mut Window, label: &str) {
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

#[test]
#[ignore = "needs a GPU; run by hand to look the floor plan over"]
fn pictures_of_the_floor_plan() {
    let (_dir, mut h) = window_from(Harness::builder().wgpu());
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir).unwrap();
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
}
