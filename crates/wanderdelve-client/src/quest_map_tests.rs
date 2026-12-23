//! What the map shows of your quests.

use egui::{Pos2, Rect, pos2};
use wanderdelve_protocol::messages::{QuestEntry, QuestMap, QuestMapArea, QuestMapSpot};

use crate::quest_map::{Shown, edge_arrow, inside, on_map, shown, smooth_loop, under};

fn quest(id: &str, ready: bool, areas: bool) -> QuestEntry {
    QuestEntry {
        id: id.into(),
        name: format!("Quest {id}"),
        ready,
        map: QuestMap {
            areas: if areas {
                vec![
                    QuestMapArea {
                        continent: "main".into(),
                        points: vec![
                            vec![0.0, 0.0],
                            vec![100.0, 0.0],
                            vec![100.0, 100.0],
                            vec![0.0, 100.0],
                        ],
                    },
                    QuestMapArea {
                        continent: "isle".into(),
                        points: vec![vec![0.0, 0.0], vec![1.0, 0.0], vec![1.0, 1.0]],
                    },
                ]
            } else {
                Vec::new()
            },
            spots: vec![
                QuestMapSpot {
                    continent: "main".into(),
                    at: vec![50.0, 60.0],
                    kind: "turnIn".into(),
                },
                QuestMapSpot {
                    continent: "main".into(),
                    at: vec![5.0, 6.0],
                    kind: "give".into(),
                },
            ],
        },
        ..Default::default()
    }
}

#[test]
fn smoothing_cuts_each_corner_into_two() {
    let square = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
    let once = smooth_loop(&square, 1);
    assert_eq!(once.len(), 8);
    assert_eq!(&once[..2], &[[1.0, 0.0], [3.0, 0.0]]);
    assert_eq!(smooth_loop(&square, 3).len(), 32);
}

#[test]
fn a_quest_shows_its_areas_or_else_where_its_handed_in_and_once_ready_only_that() {
    let with_areas = shown(&quest("a", false, true), "main").unwrap();
    assert_eq!((with_areas.areas.len(), with_areas.spots.len()), (1, 0));
    assert_eq!(with_areas.areas[0].len(), 32);
    let no_areas = shown(&quest("b", false, false), "main").unwrap();
    assert_eq!(no_areas.spots, [([50.0, 60.0], false)]);
    let ready = shown(&quest("c", true, true), "main").unwrap();
    assert_eq!(
        (ready.areas.len(), ready.spots.clone()),
        (0, vec![([50.0, 60.0], true)])
    );
    assert!(shown(&quest("d", false, false), "elsewhere").is_none());
}

#[test]
fn the_map_shows_the_tracked_quests_and_the_one_picked_in_the_log() {
    let log: Vec<QuestEntry> = ["a", "b", "c"].map(|id| quest(id, false, false)).to_vec();
    let names = |picked| {
        on_map(&log, 1, picked, "main")
            .into_iter()
            .map(|q| q.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(None), ["Quest a"]);
    assert_eq!(names(Some("c")), ["Quest a", "Quest c"]);
}

#[test]
fn whats_off_the_map_gets_an_arrow_at_its_edge() {
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 100.0));
    assert!(edge_arrow(rect, pos2(50.0, 50.0)).is_none());
    let (at, angle) = edge_arrow(rect, pos2(500.0, 50.0)).unwrap();
    assert_eq!(at, pos2(200.0 - crate::quest_map::EDGE_PX, 50.0));
    assert_eq!(angle, 0.0);
}

#[test]
fn hovering_a_mark_or_area_names_its_quest() {
    let square = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
    assert!(inside(&square, pos2(5.0, 5.0)));
    assert!(!inside(&square, pos2(15.0, 5.0)));
    let quests = [
        Shown {
            id: String::new(),
            name: "Area".into(),
            areas: vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]],
            spots: Vec::new(),
        },
        Shown {
            id: String::new(),
            name: "Spot".into(),
            areas: Vec::new(),
            spots: vec![([50.0, 58.0], true)],
        },
    ];
    let at = |p: [f64; 2]| pos2(p[0] as f32, p[1] as f32);
    assert_eq!(under(&quests, pos2(50.0, 50.0), at), ["Spot", "Area"]);
    assert_eq!(under(&quests, pos2(10.0, 10.0), at), ["Area"]);
    assert!(under(&quests, pos2(300.0, 10.0), at).is_empty());
}
