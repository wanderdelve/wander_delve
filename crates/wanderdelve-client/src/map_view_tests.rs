//! The map and minimap: what they hear, what they mark, and opening the map.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    DiscoveredFromServer, GatherNode, ServerMessage, ShownProfession, ZoneFromServer,
};

use crate::map_view::{Maps, Marks};

#[test]
fn it_keeps_what_youve_found_and_the_zone_youre_in() {
    let mut maps = Maps::default();
    maps.hear(&ServerMessage::Discovered(DiscoveredFromServer {
        locations: vec!["farm".into(), "wood".into()],
        name: String::new(),
    }));
    maps.hear(&ServerMessage::Discovered(DiscoveredFromServer {
        locations: vec!["mill".into()],
        name: "The Mill".into(),
    }));
    assert_eq!(maps.found.len(), 3);
    maps.hear(&ServerMessage::Discovered(DiscoveredFromServer {
        locations: vec!["farm".into()],
        name: String::new(),
    }));
    assert_eq!(maps.found.len(), 1, "on entering, it's every one");
    maps.hear(&ServerMessage::Zone(ZoneFromServer {
        zone: "west0001".into(),
        name: "Westfold".into(),
        ..Default::default()
    }));
    assert_eq!(maps.zone_name, "Westfold");
}

type Shown = (Maps, Vec<GatherNode>, Vec<ShownProfession>);

fn harness(maps: Maps) -> Harness<'static, Shown> {
    let nodes = vec![GatherNode {
        key: "n1".into(),
        name: "Copper vein".into(),
        profession: "mining".into(),
        at: [10.0, 10.0],
        ..Default::default()
    }];
    let professions = vec![ShownProfession {
        id: "mining".into(),
        name: "Mining".into(),
        gathers: "node".into(),
        ..Default::default()
    }];
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, (maps, nodes, professions): &mut Shown| {
                crate::theme::install(ui.ctx());
                let marks = Marks::default();
                let screen = ui.ctx().content_rect();
                maps.minimap(ui.ctx(), screen, &marks, nodes, professions);
                maps.show(ui.ctx(), &marks);
            },
            (maps, nodes, professions),
        );
    h.run();
    h
}

#[test]
fn the_minimap_names_your_zone_and_tracks_professions_nodes() {
    let mut maps = Maps::default();
    maps.zone_name = "Westfold".into();
    let mut h = harness(maps);
    h.get_by_label("Westfold");
    h.get_by_label("Track").click();
    h.run();
    h.get_by_label("Mining").click();
    h.run();
    assert!(h.state().0.untracked.contains("mining"));
}

#[test]
fn the_map_opens_with_its_fits() {
    let mut maps = Maps::default();
    maps.open = true;
    let mut h = harness(maps);
    h.get_by_label("Fit to zone").click();
    h.run();
    h.get_by_label("Whole continent").click();
    h.run();
    h.get_by_label("Close window").click();
    h.run();
    assert!(!h.state().0.open);
}

#[test]
fn pictures_are_made_on_a_thread_of_their_own() {
    let dir = tempfile::tempdir().unwrap();
    let platters = dir.path().join("places/continents/main/platters");
    std::fs::create_dir_all(&platters).unwrap();
    std::fs::write(dir.path().join("world.json"), r#"{"name": "Map test"}"#).unwrap();
    std::fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/platter/-1_0.platter"),
        platters.join("-1_0.platter"),
    )
    .unwrap();
    let files = std::sync::Arc::new(wanderdelve_world::files::Files::open(dir.path()).unwrap());
    let ground = std::sync::Arc::new(wanderdelve_ground::Ground::new(files.clone(), "main"));
    let ctx = egui::Context::default();
    let mut maps = Maps::default();
    let deadline = std::time::Instant::now() + crate::testing::WAIT;
    while maps.pictured() == 0 {
        assert!(std::time::Instant::now() < deadline, "no pictures came");
        maps.keep(&ctx, Some(&files), "main", &ground);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(maps.pictured(), 1);
}
