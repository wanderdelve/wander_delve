//! Paints an image in a test window, by its pixels.
use super::super::{Library, json};
use super::*;
use crate::{Shared, testing};
use egui::Event;
use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_source::{Manifest, Package};

type Window = Harness<'static, (Library, Shared)>;

/// An image called Sign, worn by a red and gold post.
fn window(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("workshop", "Workshop"))
        .write(dir.path())
        .unwrap();
    let mut shared = testing::fileless();
    shared.folders = crate::folders::Folders::at(dir.path().join("app"));
    std::fs::create_dir_all(shared.folders.packages()).unwrap();
    let mut lib = Library::open(dir.path(), Kind::Image, &shared).unwrap();
    for (name, wears) in [("Barrel", false), ("Post", true)] {
        let mut o = json!({"palette": [{"color": "#cc2211"}, {"color": "#ddaa44"}],
            "pieces": [{"type": "box", "size": [1, 1, 1], "at": [0, 0.5, 0], "turn": [0, 0, 0], "color": 1}]});
        if wears {
            o["pieces"][0]["tile"] = json!({"image": "sign0001", "every": 1, "jitter": 0});
        }
        lib.catalog
            .add_definition(Kind::Object, name, o.as_object().unwrap())
            .unwrap();
    }
    let id = json!({"id": "sign0001"});
    lib.catalog
        .add_definition(Kind::Image, "Sign", id.as_object().unwrap())
        .unwrap();
    lib.catalog.end_step();
    lib.refresh().unwrap();
    lib.select("sign0001").unwrap();
    let mut h = builder.with_size(testing::SIZE).build_ui_state(
        |ui, (lib, shared): &mut (Library, Shared)| {
            crate::theme::install(ui.ctx());
            let done = lib.draw(ui, shared);
            lib.error = done.err().or(lib.error.take());
        },
        (lib, shared),
    );
    h.run_steps(4);
    (dir, h)
}

fn press(h: &mut Window, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn spot(h: &Window, [x, y]: [usize; 2]) -> Pos2 {
    let rect = h.get_by_label("Image").rect();
    let cell = rect.width() / painted(h).size() as f32;
    rect.min + vec2(x as f32 + 0.5, y as f32 + 0.5) * cell
}

fn drag(h: &mut Window, button: PointerButton, from: [usize; 2], to: [usize; 2]) {
    let (from, to) = (spot(h, from), spot(h, to));
    let mut hold = |pos, pressed| {
        h.hover_at(pos);
        h.run_steps(2);
        h.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
    };
    hold(from, true);
    hold(to, false);
}

/// The image as it is in the package.
fn painted(h: &Window) -> Pixels {
    let lib = &h.state().0;
    assert_eq!(lib.error, None);
    Pixels::of(&Value::Object(
        lib.catalog.definition(Kind::Image, "sign0001").unwrap(),
    ))
    .unwrap()
}

fn pixel(ink: u8, opacity: u8) -> Option<Pixel> {
    Some(Pixel { ink, opacity })
}

#[test]
fn it_is_painted_filled_cleared_and_undone_a_stroke_at_a_time() {
    let (_dir, mut h) = window(Harness::builder());
    assert_eq!(
        h.state().0.painter.wearer.colors,
        ["#cc2211", "#ddaa44"],
        "what wears it"
    );
    press(&mut h, "Colour 2, #ddaa44");
    drag(&mut h, PointerButton::Primary, [8, 0], [8, 31]);
    assert_eq!(painted(&h).get([8, 17]), pixel(b'b', 4), "all the way along");
    h.key_press(Key::G);
    h.run_steps(2);
    press(&mut h, "Grey 8, #000000");
    press(&mut h, "50%");
    drag(&mut h, PointerButton::Primary, [2, 2], [2, 2]);
    assert_eq!(painted(&h).get([7, 31]), pixel(b'7', 2));
    assert_eq!(painted(&h).get([9, 0]), None, "up to the line");
    drag(&mut h, PointerButton::Secondary, [0, 5], [4, 5]);
    assert_eq!(painted(&h).get([3, 5]), None);
    press(&mut h, "Eraser (E)");
    drag(&mut h, PointerButton::Primary, [8, 5], [8, 6]);
    assert_eq!(painted(&h).get([8, 6]), None);
    for _ in 0..3 {
        press(&mut h, "Undo");
    }
    assert_eq!(painted(&h).get([8, 6]), pixel(b'b', 4));
    assert_eq!(painted(&h).get([2, 2]), None);
    press(&mut h, "Undo");
    assert_eq!(painted(&h), Pixels::clear(32));
}

#[test]
fn a_tiled_one_can_have_more_pixels_and_a_decal_goes_back_to_fewer() {
    let (_dir, mut h) = window(Harness::builder());
    drag(&mut h, PointerButton::Primary, [3, 3], [3, 3]);
    press(&mut h, "Kind");
    press(&mut h, "Tiled, repeated over a piece");
    h.get_by_label("Repeated");
    press(&mut h, "64 × 64");
    assert_eq!(painted(&h).get([7, 7]), pixel(b'7', 4));
    press(&mut h, "Kind");
    press(&mut h, "Decal, laid on one face");
    assert_eq!(painted(&h).size(), 32);
    assert!(h.query_by_label("Repeated").is_none());
    press(&mut h, "Clear it all");
    assert_eq!(painted(&h), Pixels::clear(32));
}

#[test]
fn a_picture_is_painted_over_it_in_the_wearers_colours() {
    let (dir, mut h) = window(Harness::builder());
    let path = dir.path().join("flag.png");
    let flag = image::RgbaImage::from_fn(64, 64, |x, _| match x {
        0..32 => image::Rgba([200, 40, 20, 255]),
        _ => image::Rgba([0, 0, 0, 0]),
    });
    flag.save(&path).unwrap();
    let lib = &mut h.state_mut().0;
    lib.painter.import(&mut lib.draft, &path).unwrap();
    h.run_steps(4);
    assert_eq!(painted(&h).get([4, 4]), pixel(b'a', 4));
    assert_eq!(painted(&h).get([30, 4]), None);
    let why = lib_import(&mut h, &dir.path().join("none.png"));
    assert!(why.contains("couldn't read"), "{why}");
}

fn lib_import(h: &mut Window, path: &std::path::Path) -> String {
    let lib = &mut h.state_mut().0;
    lib.painter.import(&mut lib.draft, path).unwrap_err()
}

#[test]
fn a_stroke_shows_on_what_wears_it_before_it_is_saved() {
    let (_dir, mut h) = window(Harness::builder());
    drag(&mut h, PointerButton::Primary, [3, 3], [3, 3]);
    let post = h.state().0.painter.wearer.id.clone();
    press(&mut h, "Objects");
    h.state_mut().0.select(&post).unwrap();
    h.run_steps(4);
    let lib = &h.state().0;
    let lawn = lib.preview.scene.as_ref().unwrap().lawn.clone();
    let image = wanderdelve_render::ground::TileSource::object_image(&*lawn, "sign0001").unwrap();
    assert_eq!(image.rows[3], format!("{}74{}", "..".repeat(3), "..".repeat(28)));
}

#[test]
fn removing_one_that_is_worn_says_by_what() {
    let (_dir, mut h) = window(Harness::builder());
    press(&mut h, "Remove");
    let id = h.state().0.painter.wearer.id.clone();
    h.get_by_label(&format!("Remove this definition? Used by objects/{id}"));
    press(&mut h, "Confirm removal");
    assert!(h.state().0.rows.is_empty());
}

#[test]
#[ignore = "needs a GPU; run by hand to look the painter over"]
fn pictures_of_an_image_being_painted() {
    let (_dir, mut h) = window(Harness::builder().wgpu());
    press(&mut h, "Kind");
    press(&mut h, "Tiled, repeated over a piece");
    press(&mut h, "Colour 1, #cc2211");
    for k in 0..4 {
        drag(
            &mut h,
            PointerButton::Primary,
            [0, k * 8 + 2],
            [31, k * 8 + 2 + k],
        );
    }
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    h.render().unwrap().save(out.join("painter.png")).unwrap();
}
