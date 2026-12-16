//! Arranges a template in a test window, by where things are on its lawn in feet.
use super::super::{Kind, Library};
use super::*;
use crate::testing;
use egui::Event;
use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_render::ground::TileSource;
use wanderdelve_source::{Manifest, Package};

type Window = Harness<'static, (Library, Shared)>;

/// A new template, a slab 8 ft square, with a chest and a barn there are to put in it.
fn window() -> (tempfile::TempDir, Window) {
    window_from(Harness::builder())
}

fn window_from(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("workshop", "Workshop"))
        .write(dir.path())
        .unwrap();
    let mut shared = testing::fileless();
    shared.folders = crate::folders::Folders::at(dir.path().join("app"));
    std::fs::create_dir_all(shared.folders.packages()).unwrap();
    let mut lib = Library::open(dir.path(), Kind::Template, &shared).unwrap();
    let chest = json!({"pieces": [{"type": "box", "at": [0, 1, 0], "turn": [0, 0, 0], "size": [2, 2, 2], "color": 0}]});
    for (kind, name, fields) in [
        (Kind::Object, "Chest", chest),
        (Kind::Structure, "Barn", json!({})),
    ] {
        lib.catalog
            .add_definition(kind, name, fields.as_object().unwrap())
            .unwrap();
    }
    lib.name = "Yard".into();
    lib.add(false).unwrap();
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (lib, shared): &mut (Library, Shared)| {
            crate::theme::install(ui.ctx());
            let done = lib.draw(ui, shared);
            lib.error = done.err().or(lib.error.take());
        },
        (lib, shared),
    );
    press(&mut h, "Arrange");
    assert_eq!(h.state().0.error, None);
    let tool = h.get_by_label("Structure").rect();
    let canvas = h.get_by_label("Template").rect();
    assert!(
        canvas.right() < tool.left() && tool.right() < testing::SIZE.x,
        "{tool:?}"
    );
    (dir, h)
}

/// The view's repainted as long as it's shown, so it's never done.
fn run(h: &mut Window) {
    h.run_steps(4);
}

fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    run(h);
    h.get_by_label(label).click();
    run(h);
}

fn key(h: &mut Window, key: Key) {
    h.key_press(key);
    run(h);
}

/// Where a place on the template is on the screen.
fn spot(h: &Window, [x, y, z]: [f64; 3]) -> Pos2 {
    let rect = h.get_by_label("Template").rect();
    let preview = &h.state().0.preview;
    let camera = preview.arranged_from(&preview.arranging, rect);
    let shown = Shown {
        camera: &camera,
        rect,
    };
    let [x, y] = shown.screen([x, z], y).unwrap();
    let p = egui::pos2(x, y);
    assert!(rect.contains(p), "{p} isn't in {rect}");
    p
}

fn drag_on_screen(h: &mut Window, from: Pos2, to: Pos2) {
    h.hover_at(from);
    run(h);
    h.drag_at(from);
    run(h);
    h.hover_at(to);
    run(h);
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    run(h);
}

fn drag(h: &mut Window, a: [f64; 3], b: [f64; 3]) {
    let [from, to] = [a, b].map(|p| spot(h, p));
    drag_on_screen(h, from, to);
}

fn click(h: &mut Window, p: [f64; 3]) {
    drag(h, p, p);
}

/// The template as it is in the package.
fn kept(h: &Window) -> Value {
    let lib = &h.state().0;
    assert_eq!(lib.draft, lib.original);
    Value::Object(lib.catalog.definition(Kind::Template, &lib.id).unwrap())
}

fn arranging(h: &Window) -> &Arranging {
    &h.state().0.preview.arranging
}

fn lawn(h: &Window) -> &Stand {
    h.state().0.preview.scene.as_ref().unwrap()
}

#[test]
fn objects_go_on_the_lawn_or_a_slab_and_show_where_first() {
    let (_dir, mut h) = window();
    press(&mut h, "Object");
    click(&mut h, [10., 0., 8.]);
    assert!(arranging(&h).note.is_some(), "none's chosen");
    press(&mut h, "Chest");
    press(&mut h, "Turn the next one at random");
    let over = spot(&h, [10., 0., 8.]);
    h.hover_at(over);
    run(&mut h);
    let ghosts = lawn(&h).lawn.ghost_objects();
    assert_eq!(ghosts.len(), 1);
    assert!((ghosts[0].at[0] - 10.).abs() < 0.11, "{ghosts:?}");
    assert!(lawn(&h).lawn.object_recipe(&ghosts[0].kind).is_some());

    click(&mut h, [10., 0., 8.]);
    click(&mut h, [2., 1., -1.]);
    assert_eq!(arranging(&h).note, None);
    let t = kept(&h);
    let objects = t["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2, "{t}");
    assert_eq!(objects[0]["at"], json!([10., 8.]));
    assert!(objects[0].get("y").is_none(), "on the ground");
    assert_eq!(objects[1]["y"], json!(1.), "on the slab's top");
    assert_eq!(objects[0]["yaw"], objects[1]["yaw"]);

    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    run(&mut h);
    assert_eq!(kept(&h)["objects"].as_array().unwrap().len(), 1);
    key(&mut h, Key::Escape);
    assert_eq!(arranging(&h).tool, Tool::Select);
}

#[test]
fn a_structure_goes_on_the_grid_and_is_dragged_turned_raised_and_taken_out() {
    let (_dir, mut h) = window();
    press(&mut h, "Structure");
    press(&mut h, "Barn");
    key(&mut h, Key::V);
    click(&mut h, [12.3, 0., 20.4]);
    let t = kept(&h);
    assert_eq!(t["structures"][0]["at"], json!([12., 0., 20.]));
    assert_eq!(t["structures"][0]["turn"], json!(22.5));

    press(&mut h, "Select");
    press(&mut h, "Fit in view");
    // The barn's walls are in the way of its floor, so it's held by the near side of it.
    let (_, solid) = &lawn(&h)
        .solids
        .iter()
        .find(|s| s.0 == Part::Structure(0))
        .unwrap();
    let held = solid
        .ring()
        .into_iter()
        .max_by(|a, b| a[2].total_cmp(&b[2]))
        .unwrap();
    let middle = {
        let ring = solid.ring();
        [0, 1, 2].map(|k| ring.iter().map(|p| p[k]).sum::<f64>() / 4.)
    };
    let held = [0, 1, 2].map(|k| held[k] + (middle[k] - held[k]) * 0.2);
    click(&mut h, held);
    assert_eq!(arranging(&h).picked, Some(Part::Structure(0)));
    let from = spot(&h, held);
    let to = spot(&h, [held[0] - 6., held[1], held[2] + 3.]);
    drag_on_screen(&mut h, from, to);
    let at = kept(&h)["structures"][0]["at"].clone();
    assert_ne!(at, json!([12., 0., 20.]));
    assert!(
        at.as_array()
            .unwrap()
            .iter()
            .all(|v| v.as_f64().unwrap().fract() == 0.),
        "{at}"
    );

    key(&mut h, Key::C);
    press(&mut h, "Turn left");
    assert_eq!(Part::Structure(0).turned(&kept(&h)), 22.5);
    key(&mut h, Key::Delete);
    assert_eq!(kept(&h)["structures"], json!([]));
    assert_eq!(arranging(&h).picked, None);
}

#[test]
fn the_arrows_move_whats_picked_and_the_last_part_stays() {
    let (_dir, mut h) = window();
    click(&mut h, [2., 1., 2.]);
    assert_eq!(arranging(&h).picked, Some(Part::Slab(0)));
    let end = {
        let rect = h.get_by_label("Template").rect();
        let preview = &h.state().0.preview;
        let camera = preview.arranged_from(&preview.arranging, rect);
        let shown = Shown {
            camera: &camera,
            rect,
        };
        let [x, y] = Handles::arrow_end(&shown, [0., 1., 0.], 1).unwrap();
        egui::pos2(x, y)
    };
    drag_on_screen(&mut h, end, end - egui::vec2(0., 60.));
    let at = kept(&h)["slabs"][0]["at"].clone();
    assert!(at[1].as_f64().unwrap() > 2., "{at}");
    assert_eq!((&at[0], &at[2]), (&json!(0), &json!(0)));
    press(&mut h, "Take out");
    assert!(arranging(&h).note.as_ref().unwrap().contains("needs slabs"));
    assert_eq!(kept(&h)["slabs"].as_array().unwrap().len(), 1);
}

#[test]
fn the_lawn_dragged_moves_the_view_and_nothing_else() {
    let (_dir, mut h) = window();
    let before = kept(&h);
    let was = arranging(&h).view.unwrap().0;
    drag(&mut h, [12., 0., 8.], [9., 0., 8.]);
    let now = arranging(&h).view.unwrap().0;
    assert!((now.x - was.x - 3.).abs() < 0.2, "{was} {now}");
    assert_eq!(kept(&h), before);
}

#[test]
fn a_structure_changed_since_is_upgraded_from_the_panel() {
    let (_dir, mut h) = window();
    press(&mut h, "Structure");
    press(&mut h, "Barn");
    click(&mut h, [12., 0., 20.]);
    let id = kept(&h)["structures"][0]["structure"]
        .as_str()
        .unwrap()
        .to_owned();
    let lib = &mut h.state_mut().0;
    let mut barn = Value::Object(lib.catalog.definition(Kind::Structure, &id).unwrap());
    barn["floors"][0]["height"] = json!(15);
    let floors = json!({"floors": barn["floors"]});
    lib.catalog
        .change_definition(Kind::Structure, &id, floors.as_object().unwrap())
        .unwrap();
    lib.catalog.end_step();
    lib.refresh().unwrap();
    run(&mut h);
    assert_ne!(kept(&h)["structures"][0]["structure"], json!(id));
    assert!(h.query_by_label("1 structure is an older version.").is_some());
    h.get_by_label("Barn"); // Once: its older version isn't there to place.
    press(&mut h, "Upgrade all");
    assert_eq!(kept(&h)["structures"][0]["structure"], json!(id));
    assert!(h.query_by_label("Upgrade all").is_none());
}

#[test]
#[ignore = "needs a GPU; run by hand to look the screen over"]
fn pictures_of_a_template_being_arranged() {
    let (_dir, mut h) = window_from(Harness::builder().wgpu());
    press(&mut h, "Structure");
    press(&mut h, "Barn");
    click(&mut h, [12., 0., 20.]);
    press(&mut h, "Object");
    press(&mut h, "Chest");
    click(&mut h, [2., 1., 1.]);
    press(&mut h, "Select");
    press(&mut h, "Fit in view");
    click(&mut h, [2., 1., 1.]);
    let size = (900, 600);
    let preview = &h.state().0.preview;
    let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(900., 600.));
    let camera = preview.arranged_from(&preview.arranging, rect);
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut renderer = wanderdelve_render::Renderer::new(&gpu);
    renderer.sky = wanderdelve_render::sky::Sky::day();
    renderer.ground = Some(lawn(&h).lawn.clone());
    lawn(&h).lawn.ghost(super::super::preview::gathered(
        &mut Library::open(_dir.path(), Kind::Template, &testing::fileless()).unwrap().catalog,
        &json!({"slabs": [{"at": [-10, 2, 6], "turn": [0, 0, 0], "outline": [[-3, -3], [3, -3], [3, 3], [-3, 3]], "thickness": 1, "surface": "stone"}]}),
    ).0);
    renderer.settle(&gpu, &camera);
    let shot = wanderdelve_render::Offscreen::new(&gpu, size.0, size.1);
    renderer.draw(&gpu, &camera, &shot.view(), size);
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir).unwrap();
    shot.read(&gpu).save(dir.join("arrange-lawn.png")).unwrap();
    let window = h.render().unwrap();
    window.save(dir.join("arrange-window.png")).unwrap();
}
