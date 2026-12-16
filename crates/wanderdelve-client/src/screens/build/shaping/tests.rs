//! Shapes an object in a test window, by where things are on its lawn in feet.
use super::super::{Kind, Library, json};
use super::*;
use crate::{
    editor::frame_handles::{Grip, grip_place},
    testing,
};
use egui::Event;
use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_render::ground::TileSource;
use wanderdelve_source::{Manifest, Package};

type Window = Harness<'static, (Library, Shared)>;

/// A post 2 ft square and 4 ft tall, with a ball 4 ft east of it, a window through the post, and a
/// light over the ball.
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
    let mut lib = Library::open(dir.path(), Kind::Object, &shared).unwrap();
    for (id, name, kind) in [
        ("sign0001", "Anchor sign", "decal"),
        ("wood0001", "Planks", "tiled"),
    ] {
        let mut pixels = wanderdelve_edit::images::Pixels::clear(32);
        let ink = |ink| Some(wanderdelve_edit::images::Pixel { ink, opacity: 4 });
        for y in 0..32 {
            let on = if kind == "tiled" {
                y % 8 == 0
            } else {
                (8..24).contains(&y)
            };
            pixels.line(
                [0, y],
                [31, y],
                ink(if on { b'7' } else { b'b' }).filter(|_| on || kind == "decal"),
            );
        }
        let image = json!({"id": id, "kind": kind, "rows": pixels.rows()});
        lib.catalog
            .add_definition(Kind::Image, name, image.as_object().unwrap())
            .unwrap();
    }
    lib.refresh().unwrap();
    lib.name = "Lamp".into();
    lib.add(false).unwrap();
    lib.draft["palette"] = json!([{"color": "#887766"}, {"color": "#ddaa44"}]);
    lib.draft["pieces"] = json!([
        {"type": "box", "size": [2, 4, 2], "at": [0, 2, 0], "turn": [0, 0, 0], "color": 0},
        {"type": "sphere", "size": [2, 2, 2], "at": [4, 1, 0], "turn": [0, 0, 0], "color": 1},
        {"type": "box", "size": [1, 1, 3], "at": [0, 3, 0], "turn": [0, 0, 0], "color": 0, "cut": true}]);
    lib.draft["light"] =
        json!({"color": "#ffcc88", "motion": "steady", "radius": 12, "strength": 1, "at": [4, 4, 0]});
    lib.apply().unwrap();
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (lib, shared): &mut (Library, Shared)| {
            crate::theme::install(ui.ctx());
            let done = lib.draw(ui, shared);
            lib.error = done.err().or(lib.error.take());
        },
        (lib, shared),
    );
    press(&mut h, "Shape");
    assert_eq!(h.state().0.error, None);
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

/// What `of` gives of the view as it's seen now.
fn seen<T>(h: &Window, of: impl FnOnce(&Shown) -> T) -> T {
    let rect = h.get_by_label("Object").rect();
    let camera = h.state().0.preview.seen_from(rect);
    of(&Shown {
        camera: &camera,
        rect,
    })
}

fn spot(h: &Window, [x, y, z]: [f64; 3]) -> Pos2 {
    let [x, y] = seen(h, |shown| shown.screen([x, z], y)).unwrap();
    egui::pos2(x, y)
}

fn grip(h: &Window, grip: Grip) -> Pos2 {
    let s = shaping(h);
    let part = s.picked.unwrap();
    let frame = frame(&h.state().0.draft, part, s.levelled(part)).unwrap();
    seen(h, |shown| grip_place(shown, &frame, grip)).unwrap()
}

fn drag(h: &mut Window, from: Pos2, to: Pos2) {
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

fn click(h: &mut Window, at: [f64; 3]) {
    let p = spot(h, at);
    drag(h, p, p);
}

fn shaping(h: &Window) -> &Shaping {
    &h.state().0.preview.shaping
}

/// The object as it is in the package.
fn kept(h: &Window) -> Value {
    let lib = &h.state().0;
    assert_eq!(lib.draft, lib.original);
    Value::Object(lib.catalog.definition(Kind::Object, &lib.id).unwrap())
}

/// How far the pointer goes for something at `at` to go `by`, on the screen.
fn over(h: &Window, at: [f64; 3], by: [f64; 3]) -> egui::Vec2 {
    let to = std::array::from_fn(|k| at[k] + by[k]);
    spot(h, to) - spot(h, at)
}

#[test]
fn a_piece_is_picked_and_moved_turned_and_sized_by_its_handles() {
    let (_dir, mut h) = window();
    click(&mut h, [4., 1., 0.]);
    assert_eq!(shaping(&h).picked, Some(Part::Piece(1)));
    let from = grip(&h, Grip::Arrow(1));
    let to = from + over(&h, [4., 1., 0.], [0., 2.1, 0.]);
    drag(&mut h, from, to);
    assert_eq!(kept(&h)["pieces"][1]["at"], json!([4, 3, 0]), "to a quarter foot");
    assert_eq!(kept(&h)["height"], json!(4.), "and what's worked out is again");

    h.key_press(Key::S);
    run(&mut h);
    let from = grip(&h, Grip::Face(0, 1.));
    let to = from + over(&h, [5., 3., 0.], [1., 0., 0.]);
    drag(&mut h, from, to);
    let p = kept(&h)["pieces"][1].clone();
    assert_eq!((&p["size"], &p["at"]), (&json!([3, 2, 2]), &json!([4.5, 3, 0])));

    press(&mut h, "Turn (R)");
    let from = grip(&h, Grip::Ring(1));
    let to = spot(&h, [4.5 + 3., 3., 0.]);
    drag(&mut h, from, to);
    let yaw = kept(&h)["pieces"][1]["turn"][0].as_f64().unwrap();
    assert!((yaw - 45.).abs() < 1e-6, "{yaw}");

    for _ in 0..3 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        run(&mut h);
    }
    assert_eq!(kept(&h)["pieces"][1]["at"], json!([4, 1, 0]), "each was a step");
    assert_eq!(shaping(&h).picked, None);
}

#[test]
fn what_is_dragged_shows_as_it_goes_and_escape_puts_it_back() {
    let (_dir, mut h) = window();
    let stand = |h: &Window| {
        let lawn = h.state().0.preview.scene.as_ref().unwrap().lawn.clone();
        let shown = lawn.ghost_objects();
        assert_eq!(shown.len(), 1);
        let recipe = lawn.object_recipe(&shown[0].kind).unwrap();
        (recipe.pieces[1].at, lawn)
    };
    let (at, lawn) = stand(&h);
    assert_eq!(at, [4., 1., 0.]);
    assert!(lawn.placed_objects(0, 0).is_empty(), "only the one shown");
    let from = spot(&h, [4., 1., 0.]);
    h.hover_at(from);
    run(&mut h);
    h.drag_at(from);
    run(&mut h);
    let to = spot(&h, [6., 1., 1.]);
    h.hover_at(to);
    run(&mut h);
    let (at, again) = stand(&h);
    assert_eq!(at, [6., 1., 1.], "as it's dragged");
    assert!(std::sync::Arc::ptr_eq(&lawn, &again), "on the same lawn");
    h.key_press(Key::Escape);
    run(&mut h);
    assert_eq!(stand(&h).0, [4., 1., 0.]);
    assert_eq!(shaping(&h).picked, Some(Part::Piece(1)));
    h.key_press(Key::Escape);
    run(&mut h);
    assert_eq!(shaping(&h).picked, None);
}

#[test]
fn the_light_is_moved_by_its_ball_and_shines_from_more() {
    let (_dir, mut h) = window();
    click(&mut h, [4., 4., 0.]);
    assert_eq!(shaping(&h).picked, Some(Part::Light(0)));
    h.key_press(Key::S);
    run(&mut h);
    let from = grip(&h, Grip::Arrow(2));
    let to = from + over(&h, [4., 4., 0.], [0., 0., 1.]);
    drag(&mut h, from, to);
    let z = kept(&h)["light"]["at"][2].as_f64().unwrap();
    assert!((z - 1.).abs() <= 0.25, "{z}");
    assert_eq!(shaping(&h).doing, Mode::Size, "which pieces go on with");
    press(&mut h, "Add another");
    assert_eq!(kept(&h)["light"]["also"].as_array().unwrap().len(), 1);
    assert_eq!(shaping(&h).picked, Some(Part::Light(1)));
    for _ in 0..2 {
        press(&mut h, "Light 1");
        press(&mut h, "Take out");
    }
    assert!(kept(&h).get("light").is_none());
    press(&mut h, "Add a light");
    assert_eq!(kept(&h)["light"]["at"], json!([0, 3.6, 0]));
}

#[test]
fn pieces_are_added_coloured_copied_and_taken_out_from_the_panel() {
    let (_dir, mut h) = window();
    press(&mut h, "Add a piece");
    press(&mut h, "cylinder");
    assert_eq!(shaping(&h).picked, Some(Part::Piece(3)));
    press(&mut h, "Colour 2, #ddaa44");
    assert_eq!(kept(&h)["pieces"][3]["color"], json!(1));
    press(&mut h, "New colour");
    assert_eq!(kept(&h)["palette"].as_array().unwrap().len(), 3);
    assert_eq!(kept(&h)["pieces"][3]["color"], json!(2));
    press(&mut h, "In the way");
    assert_eq!(kept(&h)["pieces"][3]["blocks"], json!(false));
    press(&mut h, "Hole");
    assert_eq!(kept(&h)["pieces"][3]["cut"], json!(true));
    press(&mut h, "Copy");
    assert_eq!(shaping(&h).note, None);
    assert_eq!(kept(&h)["pieces"].as_array().unwrap().len(), 5);
    assert_eq!(shaping(&h).picked, Some(Part::Piece(4)));
    h.key_press(Key::Delete);
    run(&mut h);
    press(&mut h, "4. hole, cylinder 2 × 2 × 2");
    h.key_press(Key::Delete);
    run(&mut h);
    press(&mut h, "2. sphere 2 × 2 × 2");
    h.key_press(Key::Delete);
    run(&mut h);
    press(&mut h, "1. box 2 × 4 × 2");
    h.key_press(Key::Delete);
    run(&mut h);
    assert!(shaping(&h).note.is_some(), "there'd only be a hole left");
    assert_eq!(kept(&h)["pieces"].as_array().unwrap().len(), 2);
}

#[test]
fn the_form_is_still_beside_the_3d_view_and_the_view_comes_round() {
    let (_dir, mut h) = window();
    let (view, tools) = (h.get_by_label("Object").rect(), h.get_by_label("Snap").rect());
    assert!(view.right() < tools.left(), "the tools are beside it");
    let before = seen(&h, |s| s.camera.at);
    press(&mut h, "From above");
    let above = seen(&h, |s| s.camera.at);
    assert!(above.y > before.y && above.x.abs() < 3., "{above}");
    let lawn = spot(&h, [-4., 0., 3.]);
    drag(&mut h, lawn, lawn + egui::vec2(40., 0.));
    assert!(
        seen(&h, |s| s.camera.at).x < above.x,
        "the lawn came with the pointer"
    );
    press(&mut h, "Fit in view");
    press(&mut h, "3D view");
    assert!(h.query_by_label("Far rendition").is_some());
    let lawn = &h.state().0.preview.scene.as_ref().unwrap().lawn;
    assert!(lawn.ghost_objects().is_empty(), "it stands there now");
}

#[test]
fn images_and_words_go_on_the_face_clicked_and_come_off() {
    let (_dir, mut h) = window();
    press(&mut h, "1. box 2 × 4 × 2");
    press(&mut h, "Put an image on it");
    press(&mut h, "Anchor sign");
    click(&mut h, [0.5, 1., 1.]);
    let post = |h: &Window| kept(h)["pieces"][0].clone();
    let d = post(&h)["decals"][0].clone();
    assert_eq!((&d["image"], &d["face"]), (&json!("sign0001"), &json!("0,0,1")));
    assert_eq!(d["size"], json!([1.6, 1.6]));
    assert_eq!(shaping(&h).picked, Some(Part::Piece(0)), "it's still picked");
    assert_eq!(shaping(&h).placing, None);

    press(&mut h, "Move to another place");
    click(&mut h, [0., 4., 0.]);
    assert_eq!(post(&h)["decals"][0]["face"], json!("0,1,0"));
    press(&mut h, "Take off");
    assert!(post(&h).get("decals").is_none());

    press(&mut h, "Write on it");
    click(&mut h, [0., 2., 1.]);
    h.get_by_label("Says").scroll_to_me();
    run(&mut h);
    h.get_by_label("Says").focus();
    run(&mut h);
    h.get_by_label("Says").type_text("inn & bar");
    run(&mut h);
    press(&mut h, "Write on it");
    h.key_press(Key::Escape);
    run(&mut h);
    let text = post(&h)["texts"][0].clone();
    assert_eq!(
        (&text["text"], &text["name"]),
        (&json!("INN BAR"), &json!("text 1"))
    );
    assert_eq!(shaping(&h).placing, None);
    assert_eq!(
        shaping(&h).picked,
        Some(Part::Piece(0)),
        "Escape only stops the writing"
    );
}

#[test]
fn a_piece_is_covered_with_an_image_and_a_new_one_is_painted_and_come_back_from() {
    let (_dir, mut h) = window();
    press(&mut h, "1. box 2 × 4 × 2");
    press(&mut h, "Cover it with an image");
    press(&mut h, "Planks");
    let tile = json!({"image": "wood0001", "every": 1, "jitter": 0});
    assert_eq!(kept(&h)["pieces"][0]["tile"], tile);
    press(&mut h, "Paint");
    assert_eq!(
        (h.state().0.kind, h.state().0.id.as_str()),
        (Kind::Image, "wood0001")
    );
    h.get_by_label("Colour 2, #ddaa44");
    press(&mut h, "Back to Lamp");
    assert!(h.state().0.preview.is_drawing(Kind::Object), "shaping again");

    press(&mut h, "1. box 2 × 4 × 2");
    press(&mut h, "Put an image on it");
    press(&mut h, "New image…");
    assert_eq!(h.state().0.draft["name"], "Lamp image");
    press(&mut h, "Back to Lamp");
    press(&mut h, "1. box 2 × 4 × 2");
    press(&mut h, "Take it off");
    press(&mut h, "Put an image on it");
    press(&mut h, "Lamp image");
    click(&mut h, [0.5, 1., 1.]);
    let post = kept(&h)["pieces"][0].clone();
    assert!(post["decals"][0]["image"].is_string() && post.get("tile").is_none());
}

#[test]
fn someone_stands_beside_it_for_scale_till_they_are_sent_off() {
    let (_dir, mut h) = window();
    let people = |h: &Window| {
        h.state()
            .1
            .view
            .as_ref()
            .unwrap()
            .figures
            .as_ref()
            .map(|f| f.lock().unwrap().len())
    };
    assert_eq!(people(&h), Some(1));
    let room = h.state().0.preview.room_beside();
    h.state_mut().0.draft["pieces"][1]["at"] = json!([-4, 1, 0]);
    run(&mut h);
    let now = h.state().0.preview.room_beside();
    assert!(
        (now - room - 8.).abs() < 0.01,
        "they stand clear of the ball: {room}, {now}"
    );
    press(&mut h, "3D view");
    assert_eq!(people(&h), Some(1));
    press(&mut h, "Person for scale");
    assert_eq!(people(&h), None);
    press(&mut h, "Shape");
    assert_eq!(people(&h), None);
}

#[test]
#[ignore = "needs a GPU; run by hand to look the Shape view over"]
fn pictures_of_an_object_being_shaped() {
    let (_dir, mut h) = window_from(Harness::builder().wgpu());
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    press(&mut h, "1. box 2 × 4 × 2");
    press(&mut h, "Cover it with an image");
    press(&mut h, "Planks");
    press(&mut h, "Put an image on it");
    press(&mut h, "Anchor sign");
    click(&mut h, [0.5, 1., 1.]);
    click(&mut h, [0., 1.4, 1.]);
    picture(&mut h, &gpu, &out, "faces");
    click(&mut h, [4., 1., 0.]);
    for (name, label) in [("move", "Move (G)"), ("turn", "Turn (R)"), ("size", "Size (S)")] {
        press(&mut h, label);
        picture(&mut h, &gpu, &out, name);
    }
}

/// The window with its view drawn, kept as `shape-<name>.png`.
fn picture(h: &mut Window, gpu: &wanderdelve_render::Gpu, out: &std::path::Path, name: &str) {
    use wanderdelve_render::{Offscreen, Renderer};
    let rect = h.get_by_label("Object").rect();
    let size = (rect.width() as u32, rect.height() as u32);
    let mut renderer = Renderer::new(gpu);
    renderer.fogged = false;
    renderer.figures = h.state().1.view.as_ref().unwrap().figures.clone();
    renderer.ground = Some(h.state().0.preview.scene.as_ref().unwrap().lawn.clone());
    let camera = h.state().0.preview.seen_from(rect);
    renderer.settle(gpu, &camera);
    let shot = Offscreen::new(gpu, size.0, size.1);
    renderer.draw(gpu, &camera, &shot.view(), size);
    let picture = shot.read(gpu);
    let image =
        egui::ColorImage::from_rgba_unmultiplied([size.0 as usize, size.1 as usize], picture.as_raw());
    let texture = h.ctx.load_texture("view", image, Default::default());
    h.state_mut().1.view_texture = Some(texture.id());
    run(h);
    h.render()
        .unwrap()
        .save(out.join(format!("shape-{name}.png")))
        .unwrap();
}
