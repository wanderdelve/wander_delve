use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use wanderdelve_source::Package;

use super::caves::tests::{Window, press, window};
use super::*;

/// Runs frames till the Land's open.
fn open_again(h: &mut Window) {
    for _ in 0..800 {
        h.step();
        if h.state().0.editing.is_some() {
            h.run_ok();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the Land never opened: {:?}", h.state().0.problem);
}

#[test]
fn a_land_written_to_elsewhere_is_read_again_where_it_was_looked_at() {
    let (dir, mut h) = window(Harness::builder());
    let hills = dir.path().join("hills");
    press(&mut h, "Zones");
    h.state_mut().0.fly.as_mut().unwrap().at.x = 700.0;
    let mut package = Package::read(&hills).unwrap();
    let den = json!({"id": "den", "points": [[10, 10], [50, 10], [50, 50]]});
    let land = package.lands.get_mut("main").unwrap();
    land.records
        .insert("regions", "den", den.as_object().unwrap().clone())
        .unwrap();
    package.write(&hills).unwrap();

    // Coming back with nothing written, it's as it was.
    let (screen, shared) = h.state_mut();
    screen.returned(shared);
    assert!(screen.editing.as_ref().unwrap().areas().is_empty());

    shared.written.insert(hills);
    screen.returned(shared);
    assert!(shared.written.is_empty());
    open_again(&mut h);
    let screen = &h.state().0;
    assert_eq!(screen.editing.as_ref().unwrap().areas().len(), 1);
    assert_eq!(screen.brush.tool, Tool::Zone);
    assert_eq!(screen.fly.as_ref().unwrap().at.x, 700.0);
}

#[test]
fn records_ask_to_save_a_changed_land_first() {
    let (dir, mut h) = window(Harness::builder());
    let outline = [[10.0, 10.0], [50.0, 10.0], [50.0, 50.0]];
    let editing = h.state_mut().0.editing.as_mut().unwrap();
    editing.add_area(&outline, None).unwrap();
    editing.end_stroke();
    h.run_ok();
    let areas = || {
        let saved = Package::read(&dir.path().join("hills")).unwrap();
        saved.lands["main"].records.of("regions").count()
    };
    press(&mut h, "Records…");
    assert!(h.query_by_label("Save and open records").is_some());
    press(&mut h, "Cancel");
    assert!(h.state().0.records.is_none());
    assert_eq!(areas(), 0);
    press(&mut h, "Records…");
    press(&mut h, "Save and open records");
    assert_eq!(areas(), 1);
    assert!(h.state().0.records.is_none() && h.state().0.problem.is_none());
}

#[test]
fn paint_is_drawn_with_the_textures_of_the_packages_the_lands_edited_with() {
    let (dir, mut h) = window(Harness::builder());
    let installed = dir.path().join("installed");
    let grounds = installed.join("bio/assets/grounds");
    std::fs::create_dir_all(&grounds).unwrap();
    let meta = json!({"file": "grass.png", "ft": 14});
    std::fs::write(grounds.join("grass.json"), meta.to_string()).unwrap();
    image::RgbaImage::new(8, 8)
        .save(grounds.join("grass.png"))
        .unwrap();
    let screen = &mut h.state_mut().0;
    let editing = screen.editing.as_mut().unwrap();
    let drawn = drawn_objects(editing, &dir.path().join("hills"), &installed).unwrap();
    let tiles = Tiles::of(editing.terrain().clone());
    let textures = |tiles: &Tiles| wanderdelve_render::ground::TileSource::ground_textures(tiles);
    assert!(textures(&tiles).is_none());
    tiles.set_objects(drawn);
    assert!(textures(&tiles).unwrap().any());
}
