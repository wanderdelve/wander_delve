//! Finds objects in the gallery and changes their collections, in a test window.
use super::super::{Library, json};
use super::*;
use crate::testing;
use egui_kittest::{Harness, HarnessBuilder, kittest::Queryable};
use wanderdelve_source::{Manifest, Package};

type Window = Harness<'static, (Library, Shared)>;

/// Two oaks in a variant set and a bench in "yard", with an image, and a rock in no collection.
fn window(builder: HarnessBuilder<(Library, Shared)>) -> (tempfile::TempDir, Window) {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("workshop", "Workshop"))
        .write(dir.path())
        .unwrap();
    let mut shared = testing::fileless();
    shared.folders = crate::folders::Folders::at(dir.path().join("app"));
    std::fs::create_dir_all(shared.folders.packages()).unwrap();
    let mut lib = Library::open(dir.path(), Kind::Object, &shared).unwrap();
    let trunk = |tall: f64| {
        json!({"palette": [{"color": "#775533"}, {"color": "#557733"}], "collection": "yard",
            "set": "great oak", "tags": ["tree"], "pieces": [
            {"type": "cylinder", "size": [1, tall, 1], "at": [0, tall / 2., 0], "turn": [0, 0, 0], "color": 0},
            {"type": "sphere", "size": [5, 5, 5], "at": [0, tall, 0], "turn": [0, 0, 0], "color": 1}]})
    };
    let bench = json!({"collection": "yard", "palette": [{"color": "#aa8855"}], "pieces": [
        {"type": "box", "size": [5, 0.5, 2], "at": [0, 1.75, 0], "turn": [0, 0, 0], "color": 0}]});
    for (id, name, o) in [
        ("oak00001", "Young oak", trunk(6.)),
        ("oak00002", "Old oak", trunk(9.)),
        ("bench001", "Bench", bench),
        ("rock0001", "Rock", json!({})),
    ] {
        let mut o = o.as_object().unwrap().clone();
        o.insert("id".into(), json!(id));
        lib.catalog.add_definition(Kind::Object, name, &o).unwrap();
    }
    let image = json!({"collection": "yard"});
    lib.catalog
        .add_definition(Kind::Image, "Moss", image.as_object().unwrap())
        .unwrap();
    lib.catalog.end_step();
    lib.refresh().unwrap();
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

fn type_in(h: &mut Window, label: &str, text: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
    h.get_by_label(label).type_text(text);
    h.run_steps(4);
}

/// The tiles called `name`, apart from the list at the left.
fn tiles(h: &Window, name: &str) -> usize {
    let all = h.query_all_by_label(name);
    all.filter(|n| n.rect().left() > 220.).count()
}

fn collections(h: &Window) -> Vec<String> {
    let lib = &h.state().0;
    assert_eq!(lib.error, None);
    lib.catalog.collections().unwrap().into_iter().collect()
}

#[test]
fn objects_show_by_collection_with_a_set_as_one_and_are_found_by_tag() {
    let (_dir, mut h) = window(Harness::builder());
    h.get_by_label("3 objects, 1 image");
    assert_eq!((tiles(&h, "Bench"), tiles(&h, "Rock")), (1, 1));
    assert_eq!(tiles(&h, "Young oak"), 0);
    press(&mut h, "great oak (2)");
    assert_eq!((tiles(&h, "Young oak"), tiles(&h, "Old oak")), (1, 1));
    let shared = &mut h.state_mut().1;
    let wanted = std::iter::from_fn(|| shared.thumbnails.take_next());
    let wanted: Vec<_> = wanted.filter(|w| w.kind.contains("oak00002")).collect();
    assert_eq!((wanted[0].height, wanted[0].reach), (11.5, 2.5 * 2f64.sqrt()));
    assert!(wanted[0].catalogue.recipes.contains_key(&wanted[0].kind));

    type_in(&mut h, "Find by name, tag or collection", "tree");
    assert_eq!((tiles(&h, "Bench"), tiles(&h, "Old oak")), (0, 1));
    let old = h.query_all_by_label("Old oak").last().unwrap();
    old.click();
    h.run_steps(4);
    assert_eq!(h.state().0.id, "oak00002");
    press(&mut h, "Gallery");
    assert!(h.state().0.draft.is_null());
}

#[test]
fn a_collection_is_started_renamed_and_taken_away() {
    let (_dir, mut h) = window(Harness::builder());
    type_in(&mut h, "New collection", "stones");
    press(&mut h, "Start it");
    type_in(&mut h, "New name", "Boulder");
    press(&mut h, "Add");
    assert_eq!(h.state().0.draft["collection"], "stones");
    assert_eq!(collections(&h), ["stones", "yard"]);
    press(&mut h, "Gallery");
    press(&mut h, "Rename");
    type_in(&mut h, "Its new name", " 2");
    press(&mut h, "Rename it");
    assert_eq!(collections(&h).len(), 2);
    assert!(!collections(&h).contains(&"stones".to_owned()));
    press(&mut h, "Take away");
    press(&mut h, "Take it away");
    assert_eq!(collections(&h), ["yard"]);
    press(&mut h, "Undo");
    assert_eq!(collections(&h).len(), 2);
}

#[test]
fn an_object_is_put_in_a_collection_from_a_list_or_a_new_one() {
    let (_dir, mut h) = window(Harness::builder());
    h.state_mut().0.select("rock0001").unwrap();
    h.run_steps(4);
    press(&mut h, "Collection");
    press(&mut h, "yard");
    assert_eq!(h.state().0.draft["collection"], "yard");
    press(&mut h, "New collection…");
    type_in(&mut h, "Its name", "stones");
    press(&mut h, "Put it there");
    press(&mut h, "Apply");
    assert_eq!(collections(&h), ["stones", "yard"]);
    press(&mut h, "Collection");
    press(&mut h, "None");
    press(&mut h, "Apply");
    assert_eq!(collections(&h), ["yard"]);
}

#[test]
fn a_collection_is_exported_and_imported_by_file() {
    let (dir, mut h) = window(Harness::builder());
    let path = dir.path().join("yard.json");
    let lib = &mut h.state_mut().0;
    lib.gallery.export(&lib.catalog, "yard", &path).unwrap();
    lib.gallery.import(&mut lib.catalog, &path).unwrap();
    lib.refresh().unwrap();
    h.run_steps(4);
    h.get_by_label("Imported yard 2 with 3 objects and 0 new images.");
    assert_eq!(collections(&h), ["yard", "yard 2"]);
    assert_eq!(tiles(&h, "Bench"), 1, "only the new one's shown");
    let lib = &mut h.state_mut().0;
    std::fs::write(&path, "{").unwrap();
    let why = lib.gallery.import(&mut lib.catalog, &path).unwrap_err();
    assert!(why.starts_with("that isn't a collection"), "{why}");
}

#[test]
#[ignore = "needs a GPU; run by hand to look the gallery over"]
fn pictures_of_the_gallery() {
    let (_dir, mut h) = window(Harness::builder().wgpu());
    press(&mut h, "great oak (2)");
    let gpu = wanderdelve_render::Gpu::headless().unwrap();
    let mut thumbnailer = wanderdelve_render::thumbnails::Thumbnailer::new(&gpu, 96);
    while let Some(w) = h.state_mut().1.thumbnails.take_next() {
        let picture = thumbnailer.draw(&gpu, w.catalogue, &w.kind, w.height, w.reach);
        let image = egui::ColorImage::from_rgba_unmultiplied([96, 96], picture.as_raw());
        let texture = h.ctx.load_texture(&w.kind, image, Default::default());
        h.state_mut().1.thumbnails.made(w.kind, texture);
    }
    h.run_steps(4);
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    h.render().unwrap().save(out.join("gallery.png")).unwrap();
}
