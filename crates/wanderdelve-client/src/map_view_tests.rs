//! The map and minimap: what they hear, what they mark, and opening the map.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    DiscoveredFromServer, GatherNode, ServerMessage, ShownProfession, ZoneFromServer,
};

use crate::map_view::{BANNER_S, Maps, Marks, banner_opacity};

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
                let marks = Marks {
                    pins: vec![("Your body".into(), [5.0, 5.0])],
                    givers: vec![("!", egui::Color32::YELLOW, [3.0, 3.0])],
                    quests: vec![crate::quest_map::Shown {
                        name: "Herbs".into(),
                        areas: vec![
                            vec![[0.0, 0.0], [40.0, 0.0], [20.0, 30.0]],
                            vec![[9e5, 0.0], [9e5, 9.0], [9e5 + 9.0, 0.0]],
                        ],
                        spots: vec![([10.0, 10.0], false), ([-9e5, 0.0], true)],
                    }],
                    ..Default::default()
                };
                let screen = ui.ctx().content_rect();
                maps.minimap(ui.ctx(), screen, &marks, nodes, professions);
                maps.show(ui.ctx(), &marks);
                maps.banner(ui.ctx(), screen);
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
    maps.roads = ["road", "footpath"]
        .map(|kind| crate::map::Road {
            kind: kind.into(),
            points: vec![[0.0, 0.0, 14.0], [200.0, 80.0, 14.0]],
        })
        .to_vec();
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
fn the_ground_is_shaped_on_a_thread_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let platters = dir.path().join("places/continents/main/platters");
    std::fs::create_dir_all(&platters).unwrap();
    std::fs::write(
        dir.path().join("world.json"),
        r#"{"name": "Map test", "origins": [{"origin": "stock/human", "spawns": [
            {"continent": "main", "at": [10, 20]}, {"continent": "isle", "at": [1, 2]}]}]}"#,
    )
    .unwrap();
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
    while !maps.shaped() {
        assert!(std::time::Instant::now() < deadline, "no shapes came");
        maps.keep(&ctx, "main", &ground, [0.0, 0.0]);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(maps.pictured(), 0, "no zones, no fog to picture");
    // With them come the pins: where new characters start, and your home on this continent.
    let home = |continent: &str| {
        ServerMessage::Home(wanderdelve_protocol::messages::HomeFromServer {
            home: "inn1".into(),
            continent: continent.into(),
            at: [5.0, 1.0, 6.0],
        })
    };
    maps.hear(&home("isle"));
    let body = ("Your body".to_string(), [7.0, 8.0]);
    assert_eq!(
        maps.pins(std::slice::from_ref(&body)),
        [("Spawn".to_string(), [10.0, 20.0]), body.clone()]
    );
    maps.hear(&home("main"));
    assert_eq!(maps.pins(&[])[1], ("Home".to_string(), [5.0, 6.0]));
}

#[test]
fn the_map_marks_npcs_with_a_quest_to_offer_or_hand_in() {
    assert_eq!(crate::map_view::map_mark("offer").unwrap().0, "!");
    assert_eq!(crate::map_view::map_mark("repeatReady").unwrap().0, "?");
    assert!(crate::map_view::map_mark("active").is_none());
}

#[test]
fn the_map_marks_your_party_your_body_and_the_quest_givers_near_you() {
    use wanderdelve_protocol::messages::{
        Character, Corpse, DeathFromServer, PartyFromServer, PartyMember, QuestMark,
    };
    let character = |id: i64, at: [f64; 3]| Character {
        id,
        at,
        ..Default::default()
    };
    let mut scene = crate::scene::Scene::default();
    scene.near.insert(2, character(2, [10.0, 0.0, 20.0]));
    scene.near.insert(3, character(3, [50.0, 0.0, 0.0]));
    scene.near.insert(4, character(4, [400.0, 0.0, 0.0]));
    let member = |id: i64, name: &str| PartyMember {
        id,
        name: name.into(),
        online: true,
    };
    scene.party = Some(PartyFromServer {
        members: vec![member(2, "Ada"), member(9, "Far")],
        ..Default::default()
    });
    let ghost = |continent: &str| {
        let death = DeathFromServer {
            state: "ghost".into(),
            corpse: Some(Corpse {
                continent: continent.into(),
                at: [5.0, 0.0, 6.0],
            }),
            ..Default::default()
        };
        Some((death, 0.0))
    };
    scene.death = ghost("main");
    let mut quests = crate::quests::Quests::default();
    for npc in [3, 4] {
        let mark = QuestMark {
            npc,
            mark: "offer".into(),
            ..Default::default()
        };
        quests.marks.insert(npc, mark);
    }
    let marks = Marks::of(&scene, "main", [0.0, 0.0], 1.5, &quests, None);
    assert_eq!((marks.at, marks.yaw), ([0.0, 0.0], 1.5));
    assert_eq!(
        marks.party,
        vec![("Ada".to_string(), [10.0, 20.0])],
        "only those near"
    );
    assert_eq!(marks.pins, vec![("Your body".to_string(), [5.0, 6.0])]);
    let givers: Vec<_> = marks.givers.iter().map(|(glyph, _, at)| (*glyph, *at)).collect();
    assert_eq!(givers, vec![("!", [50.0, 0.0])], "only those in reach");
    scene.death = ghost("elsewhere");
    let marks = Marks::of(&scene, "main", [0.0, 0.0], 1.5, &quests, None);
    assert!(marks.pins.is_empty(), "your body's on another continent");
}

#[test]
fn a_zones_name_shows_large_as_you_come_into_it_then_fades() {
    assert_eq!(banner_opacity(0.0), 0.0);
    assert_eq!(banner_opacity(1.0), 1.0);
    assert!((banner_opacity(BANNER_S + 0.6) - 0.5).abs() < 1e-5);
    assert_eq!(banner_opacity(BANNER_S + 2.0), 0.0);
    let mut maps = Maps::default();
    let zone = |id: &str, name: &str| {
        ServerMessage::Zone(ZoneFromServer {
            zone: id.into(),
            name: name.into(),
            ..Default::default()
        })
    };
    maps.hear(&zone("west0001", "Westfold"));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui_state(
            |ui, maps: &mut Maps| {
                crate::theme::install(ui.ctx());
                maps.banner(ui.ctx(), ui.ctx().content_rect());
            },
            maps,
        );
    h.run_steps(2);
    h.get_by_label("Westfold");
    h.state_mut().hear(&zone("west0001", "Westfold"));
    h.state_mut().hear(&zone("east0001", "Eastmarch"));
    h.run_steps(2);
    assert!(
        h.query_by_label("Westfold").is_none(),
        "the new one takes its place"
    );
    h.get_by_label("Eastmarch");
}
