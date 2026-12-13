use wanderdelve_source::land::{Chunk, Land};
use wanderdelve_source::{Manifest, Package};

use crate::Editing;
use crate::ops::Op;
use crate::roads::{KIND, RoadChange, RoadRoute, Why, gaps_in};

fn open() -> (tempfile::TempDir, Editing) {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground.insert(0, 0, Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    let editing = Editing::open(dir.path(), None).unwrap();
    (dir, editing)
}

fn trail(pins: Vec<[f64; 2]>) -> RoadRoute {
    RoadRoute {
        pins,
        ..RoadRoute::default()
    }
}

#[test]
fn a_road_is_routed_through_its_pins_kept_and_painted() {
    let (dir, mut editing) = open();
    editing.terrain().take_changed();
    let (road, routed) = editing
        .route_road(&trail(vec![[600.0, 600.0], [1000.0, 700.0], [1400.0, 600.0]]))
        .unwrap();
    assert!(routed.found && routed.steep.is_empty());
    assert_eq!(
        (road.kind.as_str(), road.width(), road.grade()),
        ("trail", 6.0, 0.3)
    );
    assert!(road.id.starts_with("road") && road.id.len() == 8);
    assert_eq!(
        road.pin_points(),
        vec![[600.0, 600.0], [1000.0, 700.0], [1400.0, 600.0]]
    );
    let changed = editing.terrain().take_changed();
    assert!(
        changed.contains(&(2, 1)),
        "the tiles under it are drawn again: {changed:?}"
    );
    let cells = editing.terrain().tile_road(1, 1).unwrap();
    assert_eq!(
        cells[(600 % 512 / 8) * 64 + 600 % 512 / 8],
        2,
        "a trail's cell at its first pin"
    );

    // Changing its kind keeps its line, and holds its grade to the kind's.
    let road = editing
        .change_road(
            &road.id,
            &RoadChange {
                kind: Some("road".into()),
                width: Some(14.0),
                grade: None,
            },
        )
        .unwrap();
    assert_eq!((road.grade(), road.width()), (0.15, 14.0));
    assert!(
        editing
            .change_road(
                &road.id,
                &RoadChange {
                    grade: Some(0.3),
                    ..RoadChange::default()
                }
            )
            .is_err()
    );
    // Routing it again keeps what's left out.
    let (again, _) = editing
        .route_road(&RoadRoute {
            id: Some(road.id.clone()),
            pins: vec![[600.0, 600.0], [1400.0, 600.0]],
            ..RoadRoute::default()
        })
        .unwrap();
    assert_eq!(
        (again.kind.as_str(), again.width(), again.seed),
        ("road", 14.0, road.seed)
    );
    editing.end_stroke();
    editing.save().unwrap();
    let saved = Package::read(dir.path()).unwrap().lands["main"]
        .records
        .get(KIND, &road.id)
        .unwrap()
        .clone();
    assert_eq!(saved["kind"], "road");
    assert_eq!(saved["grade"], 0.15);
    assert!(saved.get("bed").is_none());

    editing.remove_roads(std::slice::from_ref(&road.id)).unwrap();
    assert!(editing.roads().is_empty());
    assert_eq!(editing.terrain().tile_road(1, 1), None, "its paint goes with it");
    editing.end_stroke();
    editing.undo();
    assert_eq!(editing.roads().len(), 1);
    assert!(editing.terrain().tile_road(1, 1).is_some());
}

#[test]
fn a_road_that_cant_be_is_refused() {
    let (_dir, mut editing) = open();
    let refused = |e: &mut Editing, r: RoadRoute| e.route_road(&r).unwrap_err();
    assert!(refused(&mut editing, trail(vec![[600.0, 600.0]])).contains("two pins"));
    assert!(
        refused(
            &mut editing,
            RoadRoute {
                kind: Some("highway".into()),
                ..trail(vec![[600.0, 600.0], [700.0, 600.0]])
            }
        )
        .contains("one of")
    );
    assert!(
        refused(
            &mut editing,
            RoadRoute {
                grade: Some(0.5),
                ..trail(vec![[600.0, 600.0], [700.0, 600.0]])
            }
        )
        .contains("at most 0.3")
    );
    assert!(refused(&mut editing, trail(vec![[0.0, 0.0], [4100.0, 0.0]])).contains("add one between"));
    assert!(
        refused(
            &mut editing,
            RoadRoute {
                id: Some("roadzzzz".into()),
                ..trail(vec![[600.0, 600.0], [700.0, 600.0]])
            }
        )
        .contains("no road")
    );
    assert!(editing.remove_roads(&[]).is_err());
}

#[test]
fn checking_a_road_finds_steep_ground_and_the_gaps_it_needs_bridges_for() {
    let (_dir, mut editing) = open();
    let (road, _) = editing
        .route_road(&trail(vec![[600.0, 600.0], [1400.0, 600.0]]))
        .unwrap();
    let check = &editing.check_roads(&[]).unwrap()[0];
    assert!(check.trouble.is_empty() && check.steepest < 0.01, "{check:?}");

    // The ground shaped under it after: roads never stop that.
    editing
        .apply(&Op::Raise {
            at: [800.0, 600.0],
            radius: 60.0,
            height: 40.0,
        })
        .unwrap();
    editing
        .apply(&Op::Lower {
            at: [1200.0, 600.0],
            radius: 12.0,
            height: 20.0,
        })
        .unwrap();
    let check = &editing.check_roads(std::slice::from_ref(&road.id)).unwrap()[0];
    let why: Vec<Why> = check.trouble.iter().map(|t| t.why).collect();
    assert!(why.contains(&Why::Steep), "{check:?}");
    let gap = check.trouble.iter().find(|t| t.why == Why::Gap).expect("a gap");
    assert!((gap.at[0] - 1200.0).abs() < 16.0, "{gap:?}");
    assert!(check.steepest > 0.3);

    editing
        .change_road(
            &road.id,
            &RoadChange {
                kind: Some("footpath".into()),
                ..RoadChange::default()
            },
        )
        .unwrap();
    let check = &editing.check_roads(&[]).unwrap()[0];
    assert!(
        check.trouble.iter().any(|t| t.why == Why::Wide),
        "a footpath bridges nothing"
    );
}

#[test]
fn gaps_are_where_the_ground_falls_away_and_comes_back() {
    let mut ground = vec![10.0; 20];
    for (k, g) in ground.iter_mut().enumerate().skip(8).take(3) {
        *g = 10.0 - 6.0 * (2.0 - (k as f64 - 9.0).abs());
    }
    assert_eq!(gaps_in(&ground, 0.3), vec![[64.0, 80.0]]);
    let shallow: Vec<f64> = ground.iter().map(|g| 10.0 + (g - 10.0) / 4.0).collect();
    assert!(gaps_in(&shallow, 0.3).is_empty(), "under 4 ft deep");
    let slope: Vec<f64> = (0..20).map(|k| f64::from(k) * -5.0).collect();
    assert!(gaps_in(&slope, 0.3).is_empty(), "the ground never comes back");
}

#[test]
fn the_level_road_brush_levels_across_a_road_never_along_it() {
    let (_dir, mut editing) = open();
    editing
        .route_road(&trail(vec![[600.0, 600.0], [1400.0, 600.0]]))
        .unwrap();
    // The ground tilts across the road, north to south, and climbs along it, west to east.
    editing
        .apply(&Op::Ramp {
            from: [1000.0, 560.0],
            to: [1000.0, 640.0],
            width: 200.0,
            from_height: Some(0.0),
            to_height: Some(16.0),
        })
        .unwrap();
    editing.end_stroke();
    let height = |e: &Editing, x: f64, z: f64| e.terrain().height_at(x, z).unwrap();
    let road = &editing.roads()[0];
    let middle = road
        .track()
        .unwrap()
        .points()
        .into_iter()
        .min_by(|a, b| (a[0] - 1000.0).abs().total_cmp(&(b[0] - 1000.0).abs()))
        .unwrap();
    let (mx, mz) = (middle[0], middle[1]);
    let before = height(&editing, mx, mz);
    assert!((height(&editing, mx, mz - 3.0) - height(&editing, mx, mz + 3.0)).abs() > 0.5);
    let changed = editing.level_road([mx, mz], 60.0, 1.0).unwrap();
    assert!(changed > 0);
    assert!(
        (height(&editing, mx, mz) - before).abs() < 0.3,
        "its middle stays put"
    );
    assert!(
        (height(&editing, mx, mz - 2.0) - height(&editing, mx, mz + 2.0)).abs() < 0.6,
        "level across it"
    );
    assert!(editing.level_road([mx, mz], 0.0, 1.0).is_err());
    assert!(editing.level_road([mx, mz], 60.0, 1.5).is_err());
    assert_eq!(
        editing.level_road([3000.0, 3000.0], 60.0, 1.0).unwrap(),
        0,
        "off every road"
    );
}

#[test]
fn a_route_works_out_on_another_thread_the_same_as_in_place() {
    let (_dir, mut editing) = open();
    let pins = [[100.0, 100.0], [600.0, 300.0], [900.0, 900.0]];
    let routing = editing.routing(&pins, "trail", 6.0, 0.15).unwrap();
    let routed = std::thread::spawn(move || routing.work())
        .join()
        .unwrap()
        .unwrap();
    assert_eq!(editing.route_through(&pins, "trail", 6.0, 0.15).unwrap(), routed);
    assert_eq!(routed.pins.len(), 3);
    let r = RoadRoute {
        pins: pins.to_vec(),
        kind: Some("trail".into()),
        width: Some(6.0),
        grade: Some(0.15),
        ..RoadRoute::default()
    };
    assert_eq!(editing.road_way(&r).unwrap(), ("trail".into(), 6.0, 0.15));
    let kept = editing.keep_routed(&r, &routed).unwrap();
    assert_eq!(kept.pin_points(), pins);
    assert_eq!(editing.roads(), [kept]);
}
