use crate::Editing;
use crate::cli_tests::hills;
use crate::dungeons::{DungeonChange, new_dungeon};
use crate::graph::{PathChange, SectionChange, SpaceChange};
use crate::masses::{MarkChange, MarkEnd, MarkKind, MassChange, Shape};

/// The hills with a dungeon, open, whose graph is a hall and a tower joined by a path.
fn cellar() -> (tempfile::TempDir, Editing) {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let mut e = Editing::open_dungeon(dir.path(), "cellar").unwrap();
    e.add_graph_section("Floor", &SectionChange::default()).unwrap();
    for name in ["Hall", "Tower"] {
        e.add_graph_space("floor", name, &SpaceChange::default()).unwrap();
    }
    e.add_graph_path("hall", "tower", &PathChange::default()).unwrap();
    (dir, e)
}

fn boxed(space: &str, at: [f64; 3], size: [f64; 2]) -> MassChange {
    MassChange {
        space: Some(space.into()),
        at: Some(at),
        size: Some(size),
        height: Some(16.0),
        ..MassChange::default()
    }
}

fn end(mass: &str, at: [f64; 3]) -> MarkEnd {
    MarkEnd {
        mass: mass.into(),
        at,
    }
}

/// What isn't ready of the masses, by kind, id and why.
fn whys(e: &Editing) -> Vec<(&'static str, String, String)> {
    let found = e.masses_not_ready().into_iter();
    found.map(|f| (f.kind, f.id, f.why)).collect()
}

fn is(list: &[(&'static str, &str, &str)]) -> Vec<(&'static str, String, String)> {
    let own = |&(kind, id, why): &(&'static str, &str, &str)| (kind, id.to_string(), why.to_string());
    list.iter().map(own).collect()
}

#[test]
fn only_a_dungeon_has_masses() {
    let dir = hills();
    let mut e = Editing::open(dir.path(), Some("main")).unwrap();
    let why = e
        .add_mass("Hall", &boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]))
        .unwrap_err();
    assert!(why.contains("only a dungeon"), "{why}");
    assert!(e.masses().is_err());
}

#[test]
fn a_mass_is_a_box_or_a_round_made_from_a_space() {
    let (_dir, mut e) = cellar();
    let hall = e
        .add_mass("Great hall", &boxed("hall", [0.0, 0.0, 0.0], [60.0, 30.0]))
        .unwrap();
    assert_eq!(
        (hall.id.as_str(), hall.shape, hall.space.as_deref()),
        ("great-hall", Shape::Box, Some("hall"))
    );
    let round = MassChange {
        radius: Some(15.0),
        turn: Some(10.0),
        note: Some(" the library ".into()),
        ..MassChange::default()
    };
    let tower = e.change_mass("great-hall", &round).unwrap();
    assert_eq!(
        (tower.shape, tower.size, tower.radius, tower.turn),
        (Shape::Round, None, Some(15.0), 10.0)
    );
    assert_eq!(tower.note.as_deref(), Some("the library"));
    let unspaced = MassChange {
        space: Some(String::new()),
        note: Some(String::new()),
        ..MassChange::default()
    };
    let m = e.change_mass("great-hall", &unspaced).unwrap();
    assert_eq!((m.space, m.note), (None, None));
    assert_eq!(e.masses().unwrap().len(), 1);
}

#[test]
fn a_mass_needs_a_place_a_height_a_size_and_a_space_in_the_graph() {
    let (_dir, mut e) = cellar();
    let mut change = boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]);
    change.at = None;
    assert!(e.add_mass("Hall", &change).unwrap_err().contains("place"));
    let mut change = boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]);
    change.height = None;
    assert!(e.add_mass("Hall", &change).unwrap_err().contains("height"));
    let mut change = boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]);
    change.size = None;
    assert!(e.add_mass("Hall", &change).unwrap_err().contains("size"));
    change.size = Some([4.0, 4.0]);
    change.radius = Some(4.0);
    assert!(e.add_mass("Hall", &change).unwrap_err().contains("not both"));
    let change = boxed("cellar", [0.0, 0.0, 0.0], [40.0, 20.0]);
    assert!(
        e.add_mass("Hall", &change)
            .unwrap_err()
            .contains("no space cellar")
    );
    assert!(e.masses().unwrap().is_empty());
}

#[test]
fn a_marking_joins_points_in_two_masses_for_a_path() {
    let (_dir, mut e) = cellar();
    e.add_mass("Hall", &boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]))
        .unwrap();
    e.add_mass("Tower", &boxed("tower", [40.0, 0.0, 0.0], [20.0, 20.0]))
        .unwrap();
    let door = MarkChange {
        kind: Some(MarkKind::Door),
        path: Some("hall-tower".into()),
        ..MarkChange::default()
    };
    let k = e
        .add_mark(
            end("hall", [20.0, 0.0, 0.0]),
            end("tower", [30.0, 0.0, 0.0]),
            &door,
        )
        .unwrap();
    assert_eq!(
        (k.id.as_str(), k.kind, k.path.as_deref()),
        ("hall-tower", MarkKind::Door, Some("hall-tower"))
    );
    let stairs = MarkChange {
        kind: Some(MarkKind::Stairs),
        ..MarkChange::default()
    };
    let level = e.change_mark("hall-tower", &stairs).unwrap_err();
    assert!(
        level.contains("stairs go between a mass and one under it"),
        "{level}"
    );
    assert!(level.contains("stand at one height"), "{level}");
    let outside = e
        .add_mark(
            end("hall", [25.0, 0.0, 0.0]),
            end("tower", [30.0, 0.0, 0.0]),
            &MarkChange::default(),
        )
        .unwrap_err();
    assert!(outside.contains("isn't in Hall"), "{outside}");
    let same = e
        .add_mark(
            end("hall", [0.0, 0.0, 0.0]),
            end("hall", [1.0, 0.0, 0.0]),
            &MarkChange::default(),
        )
        .unwrap_err();
    assert!(same.contains("two different masses"), "{same}");
    let nowhere = MarkChange {
        path: Some("nowhere".into()),
        ..MarkChange::default()
    };
    assert!(
        e.change_mark("hall-tower", &nowhere)
            .unwrap_err()
            .contains("no path")
    );
    e.add_mass("Loft", &boxed("hall", [0.0, 16.0, 0.0], [20.0, 20.0]))
        .unwrap();
    e.add_mass("Turret", &boxed("tower", [40.0, 16.0, 0.0], [20.0, 20.0]))
        .unwrap();
    let up = |to: &str, at: [f64; 3], kind: MarkKind| MarkChange {
        kind: Some(kind),
        to: Some(end(to, at)),
        ..MarkChange::default()
    };
    let aside = e.change_mark("hall-tower", &up("turret", [40.0, 16.0, 0.0], MarkKind::Hole));
    assert!(aside.unwrap_err().contains(
        "a hole goes between a mass and one under it, and Hall and Turret aren't one over the other"
    ));
    let k = e
        .change_mark("hall-tower", &up("loft", [5.0, 16.0, 0.0], MarkKind::Hole))
        .unwrap();
    assert_eq!((k.kind, k.to.at), (MarkKind::Hole, [5.0, 16.0, 0.0]));
    e.remove_mass("loft").unwrap();
    assert!(e.marks().unwrap().is_empty(), "its markings go with it");
}

#[test]
fn masses_are_ready_when_each_space_has_one_and_each_path_a_marking() {
    let (_dir, mut e) = cellar();
    assert_eq!(whys(&e), [], "a dungeon with no masses yet hasn't begun them");
    e.add_mass("Hall", &boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]))
        .unwrap();
    let mut loose = boxed("hall", [0.0, 0.0, 100.0], [10.0, 10.0]);
    loose.space = None;
    e.add_mass("Shed", &loose).unwrap();
    assert_eq!(
        whys(&e),
        is(&[("space", "tower", "unmassed"), ("path", "hall-tower", "unmarked"),]),
        "a mass with no space is a spare room"
    );
    e.add_mass("Tower", &boxed("tower", [40.0, 0.0, 0.0], [20.0, 20.0]))
        .unwrap();
    let door = MarkChange {
        path: Some("hall-tower".into()),
        ..MarkChange::default()
    };
    e.add_mark(
        end("hall", [20.0, 0.0, 0.0]),
        end("tower", [30.0, 0.0, 0.0]),
        &door,
    )
    .unwrap();
    assert_eq!(whys(&e), []);
    let moved = MassChange {
        at: Some([80.0, 0.0, 0.0]),
        ..MassChange::default()
    };
    e.change_mass("tower", &moved).unwrap();
    e.remove_graph_path("hall-tower").unwrap();
    let found = e.masses_not_ready();
    assert_eq!(whys(&e), is(&[("mark", "hall-tower", "loose")]));
    assert_eq!(
        found[0].say,
        "[30.0, 0.0, 0.0] isn't in Tower; its path hall-tower isn't in the graph"
    );
    e.remove_mark("hall-tower").unwrap();
    e.remove_graph_space("tower").unwrap();
    assert_eq!(whys(&e), is(&[("mass", "tower", "unknown-space")]));
    e.save().unwrap();
}

#[test]
fn stairs_left_between_masses_no_longer_one_over_the_other_arent_ready() {
    let (_dir, mut e) = cellar();
    e.add_mass("Hall", &boxed("hall", [0.0, 0.0, 0.0], [40.0, 20.0]))
        .unwrap();
    e.add_mass("Tower", &boxed("tower", [10.0, 16.0, 0.0], [20.0, 20.0]))
        .unwrap();
    let stairs = MarkChange {
        kind: Some(MarkKind::Stairs),
        path: Some("hall-tower".into()),
        ..MarkChange::default()
    };
    e.add_mark(
        end("hall", [-10.0, 0.0, 0.0]),
        end("tower", [10.0, 16.0, 0.0]),
        &stairs,
    )
    .unwrap();
    assert_eq!(whys(&e), []);
    let moved = MassChange {
        at: Some([60.0, 16.0, 0.0]),
        ..MassChange::default()
    };
    e.change_mass("tower", &moved).unwrap();
    let to = MarkChange {
        to: Some(end("tower", [60.0, 16.0, 0.0])),
        ..MarkChange::default()
    };
    assert!(
        e.change_mark("hall-tower", &to).is_err(),
        "refused while it's aside"
    );
    let found = e.masses_not_ready();
    assert_eq!(whys(&e), is(&[("mark", "hall-tower", "loose")]));
    assert!(
        found[0].say.contains("Hall and Tower aren't one over the other"),
        "{}",
        found[0].say
    );
}
