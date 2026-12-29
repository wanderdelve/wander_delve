//! The map and minimap: what they hear, what they mark, and opening the map.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wanderdelve_protocol::messages::{
    DiscoveredFromServer, GatherNode, ServerMessage, ShownProfession, ZoneFromServer,
};

use crate::map_view::{BANNER_S, Maps, Marks, ROAD, banner_opacity};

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
                        id: "herbs".into(),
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
                maps.show(ui.ctx(), &marks, nodes, professions, false);
                maps.banner(ui.ctx(), screen, None);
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

/// How many of the harness's one node's marks are drawn.
fn node_marks(h: &Harness<'static, Shown>) -> usize {
    let fill = crate::map_view::node_color("mining");
    let shapes = h.output().shapes.iter();
    shapes
        .filter(|s| matches!(&s.shape, egui::Shape::Circle(c) if c.fill == fill))
        .count()
}

#[test]
fn a_revealed_node_shows_on_the_map_and_the_minimap_whether_or_not_you_have_its_profession() {
    let mut maps = Maps::default();
    maps.open = true;
    let mut h = harness(maps);
    assert_eq!(node_marks(&h), 1, "one you track is on the minimap");
    h.state_mut().2.clear();
    h.run();
    assert_eq!(node_marks(&h), 0, "without its profession, on neither");
    h.state_mut().1[0].revealed = true;
    h.run();
    assert_eq!(node_marks(&h), 2, "revealed, on both");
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
fn the_fog_covers_a_roads_undiscovered_end() {
    use crate::map::{PLATTER_FT, Road, fog, fog_pictures};
    use wanderdelve_world::zones::{Location, Zone};
    let square = |x0: f64, side: f64| {
        let (x1, z1) = (x0 + side, side);
        vec![[x0, 0.0], [x1, 0.0], [x1, z1], [x0, z1]]
    };
    let half = PLATTER_FT / 2.0;
    let zone = Zone {
        id: "all".into(),
        points: square(0.0, PLATTER_FT),
        ..Default::default()
    };
    let part = |id: &str, x0: f64| Location {
        id: id.into(),
        region: square(x0, half),
        ..Default::default()
    };
    let parts = [part("farm", 0.0), part("wood", half)];
    let fogged = fog(&[zone], &parts, &["farm".to_string()].into(), 64.0).unwrap();
    // The road runs from the farm, clear, into the wood, wholly fogged.
    assert_eq!(
        (fogged.at(400.0, 200.0), fogged.at(half + 400.0, 200.0)),
        (0.0, 1.0)
    );
    let mut maps = Maps::default();
    maps.open = true;
    maps.roads = vec![Road {
        kind: "road".into(),
        points: vec![[400.0, 200.0, 14.0], [half + 400.0, 200.0, 14.0]],
    }];
    let mut h = harness(maps);
    let ctx = h.ctx.clone();
    h.state_mut().0.cover(&ctx, fog_pictures(&fogged));
    h.run();
    // Wherever roads are drawn, on the map and the minimap, the fog's drawn after them.
    let (mut roads, mut fogs) = (Vec::new(), Vec::new());
    for (n, s) in h.output().shapes.iter().enumerate() {
        match &s.shape {
            egui::Shape::LineSegment { stroke, .. } if stroke.color == ROAD => roads.push((n, s.clip_rect)),
            egui::Shape::Path(p) if p.stroke.color == egui::epaint::ColorMode::Solid(ROAD) => {
                roads.push((n, s.clip_rect));
            }
            shape if shape.texture_id() != egui::TextureId::default() => fogs.push((n, s.clip_rect)),
            _ => {}
        }
    }
    assert!(!roads.is_empty() && !fogs.is_empty(), "{roads:?} {fogs:?}");
    for (n, clip) in &roads {
        let over = fogs.iter().any(|(f, c)| c == clip && f > n);
        assert!(over, "a road shows over the fog");
    }
    for (f, clip) in &fogs {
        let over = roads.iter().any(|(n, c)| c == clip && n > f);
        assert!(!over, "a road shows over the fog");
    }
}

#[test]
fn the_ground_is_shaped_on_a_thread_of_its_own() {
    use wanderdelve_source::testing;
    // The fixture World, its humans arriving on two continents.
    let mut world = testing::fixture();
    let starts = [("main", [10.0, 20.0]), ("isle", [1.0, 2.0])];
    testing::set_starts(&mut world, "stock-gameplay:human", &starts);
    let (_dir, _, set) = testing::set_with(&mut world);
    let source = wanderdelve_world::source::Source::package(set, testing::FIXTURE).unwrap();
    let ground = std::sync::Arc::new(wanderdelve_ground::Ground::of(
        std::sync::Arc::new(source),
        "main",
    ));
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
    use wanderdelve_protocol::messages::{Character, PartyFromServer, PartyMember, QuestMark};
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
        ..PartyMember::default()
    };
    scene.party = Some(PartyFromServer {
        members: vec![member(2, "Ada"), member(9, "Far")],
        ..Default::default()
    });
    let mut quests = crate::quests::Quests::default();
    for npc in [3, 4] {
        let mark = QuestMark {
            npc,
            mark: "offer".into(),
            ..Default::default()
        };
        quests.marks.insert(npc, mark);
    }
    let marks = Marks::of(&scene, "main", [0.0, 0.0], 1.5, &quests, None, None);
    assert_eq!((marks.at, marks.yaw), ([0.0, 0.0], 1.5));
    assert_eq!(
        marks.party,
        vec![("Ada".to_string(), [10.0, 20.0])],
        "only those near"
    );
    assert!(marks.pins.is_empty());
    let givers: Vec<_> = marks.givers.iter().map(|(glyph, _, at)| (*glyph, *at)).collect();
    assert_eq!(givers, vec![("!", [50.0, 0.0])], "only those in reach");
    // Those in your zone with a quest to offer show from any distance, but not one that takes a
    // quest, one past the zone's edge, or one on another continent.
    let mut far = |npc: i64, mark: &str, continent: &str, at: [f64; 2]| {
        let mark = QuestMark {
            npc,
            mark: mark.into(),
            continent: continent.into(),
            at,
            ..Default::default()
        };
        quests.marks.insert(npc, mark);
    };
    far(3, "offer", "main", [60.0, 0.0]);
    far(5, "offer", "main", [900.0, 5.0]);
    far(6, "ready", "main", [900.0, 6.0]);
    far(7, "offer", "main", [2000.0, 5.0]);
    far(8, "offer", "elsewhere", [900.0, 5.0]);
    let zone = wanderdelve_world::zones::Zone {
        id: "west0001".into(),
        points: vec![[-50.0, -50.0], [1000.0, -50.0], [1000.0, 50.0], [-50.0, 50.0]],
        ..Default::default()
    };
    let marks = Marks::of(&scene, "main", [0.0, 0.0], 1.5, &quests, None, Some(&zone));
    let givers: Vec<_> = marks.givers.iter().map(|(glyph, _, at)| (*glyph, *at)).collect();
    assert_eq!(
        givers,
        vec![("!", [50.0, 0.0]), ("!", [900.0, 5.0])],
        "the near one where it stands now"
    );
}

#[test]
fn the_map_marks_your_body_or_the_portal_to_it() {
    use crate::death::Body;
    let pins = |body: Option<Body>| Marks::default().with_body(body.as_ref()).pins;
    assert!(pins(None).is_empty());
    assert!(pins(Some(Body::Away)).is_empty());
    let at = [5.0, 1.0, 6.0];
    assert_eq!(
        pins(Some(Body::Here(at))),
        [("Your body".to_string(), [5.0, 6.0])]
    );
    let through = Body::Through {
        door: at,
        name: "The Cellar".into(),
    };
    assert_eq!(
        pins(Some(through)),
        [("To your body, in The Cellar".to_string(), [5.0, 6.0])]
    );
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
                maps.banner(ui.ctx(), ui.ctx().content_rect(), None);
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

#[test]
fn the_minimap_points_to_the_nearest_quest_while_none_is_in_view() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 200.0));
    let view = crate::map::View {
        center: [0.0, 0.0],
        scale: 1.0,
    };
    let yellow = egui::Color32::YELLOW;
    let arrow = |givers: Vec<(&'static str, egui::Color32, [f64; 2])>| {
        let marks = Marks {
            givers,
            ..Default::default()
        };
        crate::map_view::nearest_offer(rect, &view, &marks)
    };
    let ((at, angle), color) = arrow(vec![("!", yellow, [0.0, 900.0]), ("!", yellow, [500.0, 0.0])]).unwrap();
    assert_eq!((at.y, angle, color), (100.0, 0.0, yellow), "east, to the nearer");
    assert!(at.x > 150.0 && at.x < 200.0, "{at}");
    assert!(arrow(vec![("!", yellow, [50.0, 0.0]), ("!", yellow, [500.0, 0.0])]).is_none());
    assert!(
        arrow(vec![("?", yellow, [500.0, 0.0])]).is_none(),
        "only new quests"
    );
}

#[test]
fn the_quick_map_shows_round_you_till_any_touch() {
    let mut maps = Maps::default();
    maps.quick = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(851.0, 393.0))
        .build_ui_state(
            |ui, maps: &mut Maps| {
                crate::theme::install(ui.ctx());
                maps.show_quick(ui.ctx(), &Marks::default(), &[]);
            },
            maps,
        );
    h.run_steps(3);
    assert!(h.state().quick, "it stays till touched");
    let at = egui::pos2(400.0, 200.0);
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Default::default(),
    });
    h.run();
    assert!(!h.state().quick);
}

#[test]
fn a_quest_ready_to_hand_in_to_an_npc_in_sight_is_marked_once_where_the_npc_is() {
    use wanderdelve_protocol::messages::{
        Character, NpcQuest, QuestEntry, QuestMap, QuestMapSpot, QuestMark,
    };
    let mut quests = crate::quests::Quests::default();
    for id in ["near", "far"] {
        quests.log.push(QuestEntry {
            id: id.into(),
            name: id.into(),
            ready: true,
            map: QuestMap {
                spots: vec![QuestMapSpot {
                    continent: "main".into(),
                    at: vec![40.0, 0.0],
                    kind: "turnIn".into(),
                }],
                ..Default::default()
            },
            ..Default::default()
        });
    }
    let ready = NpcQuest {
        id: "near".into(),
        name: "near".into(),
        state: "ready".into(),
    };
    let mark = QuestMark {
        npc: 3,
        mark: "ready".into(),
        quests: vec![ready],
        ..Default::default()
    };
    quests.marks.insert(3, mark);
    let mut scene = crate::scene::Scene::default();
    let marks = Marks::of(&scene, "main", [0.0, 0.0], 0.0, &quests, None, None);
    let spotted: Vec<&str> = marks.quests.iter().map(|q| q.name.as_str()).collect();
    assert_eq!(
        spotted,
        ["near", "far"],
        "out of sight, both show where they're handed in"
    );
    // It's walked a little way off its spot.
    let npc = Character {
        id: 3,
        at: [45.0, 0.0, 3.0],
        ..Default::default()
    };
    scene.near.insert(3, npc);
    let marks = Marks::of(&scene, "main", [0.0, 0.0], 0.0, &quests, None, None);
    let givers: Vec<_> = marks.givers.iter().map(|(glyph, _, at)| (*glyph, *at)).collect();
    assert_eq!(givers, vec![("?", [45.0, 3.0])], "the NPC, where it stands");
    let spotted: Vec<&str> = marks.quests.iter().map(|q| q.name.as_str()).collect();
    assert_eq!(spotted, ["far"], "and not again where it's handed in");
}
