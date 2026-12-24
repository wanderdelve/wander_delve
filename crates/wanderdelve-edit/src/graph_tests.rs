use crate::Editing;
use crate::cli_tests::hills;
use crate::dungeons::{DungeonChange, new_dungeon};
use crate::graph::{PathChange, RouteChange, SectionChange, SpaceChange, SpaceKind};

/// The hills with a dungeon, open.
fn cellar() -> (tempfile::TempDir, Editing) {
    let dir = hills();
    new_dungeon(dir.path(), "Cellar", &DungeonChange::default()).unwrap();
    let e = Editing::open_dungeon(dir.path(), "cellar").unwrap();
    (dir, e)
}

fn ids<T>(all: &[T], id: impl Fn(&T) -> &str) -> Vec<String> {
    all.iter().map(|t| id(t).to_string()).collect()
}

fn strings(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| s.to_string()).collect()
}

#[test]
fn only_a_dungeon_has_a_graph() {
    let dir = hills();
    let mut e = Editing::open(dir.path(), Some("main")).unwrap();
    let why = e
        .add_graph_section("Main floor", &SectionChange::default())
        .unwrap_err();
    assert!(why.contains("only a dungeon"), "{why}");
    assert!(e.graph().is_err());
}

#[test]
fn sections_come_in_order_and_move() {
    let (_dir, mut e) = cellar();
    let floor = e
        .add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    assert_eq!((floor.id.as_str(), floor.order), ("main-floor", 1));
    let noted = SectionChange {
        note: Some(" the goblins' squat ".into()),
        ..SectionChange::default()
    };
    let tower = e.add_graph_section("Tower", &noted).unwrap();
    assert_eq!(
        (tower.order, tower.note.as_deref()),
        (2, Some("the goblins' squat"))
    );
    e.add_graph_section("Lab", &SectionChange::default()).unwrap();
    let first = SectionChange {
        order: Some(1),
        ..SectionChange::default()
    };
    e.change_graph_section("lab", &first).unwrap();
    let order = |e: &Editing| ids(&e.graph().unwrap().sections, |s| &s.id);
    assert_eq!(order(&e), strings(&["lab", "main-floor", "tower"]));
    let last = SectionChange {
        order: Some(9),
        ..SectionChange::default()
    };
    e.change_graph_section("lab", &last).unwrap();
    assert_eq!(order(&e), strings(&["main-floor", "tower", "lab"]));
    let zero = SectionChange {
        order: Some(0),
        ..SectionChange::default()
    };
    assert!(e.change_graph_section("lab", &zero).is_err());
    let unnamed = SectionChange {
        name: Some(" ".into()),
        ..SectionChange::default()
    };
    assert!(
        e.change_graph_section("lab", &unnamed)
            .unwrap_err()
            .contains("needs a name")
    );

    e.remove_graph_section("main-floor").unwrap();
    let graph = e.graph().unwrap();
    let orders: Vec<u32> = graph.sections.iter().map(|s| s.order).collect();
    assert_eq!(orders, [1, 2], "those after move up");
    assert!(e.remove_graph_section("main-floor").is_err());
}

#[test]
fn spaces_are_kept_in_order_in_their_sections() {
    let (_dir, mut e) = cellar();
    e.add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    e.add_graph_section("Tower", &SectionChange::default()).unwrap();
    let boss = SpaceChange {
        kind: Some(SpaceKind::Boss),
        encounters: Some(1),
        note: Some("the goblin chief".into()),
        ..SpaceChange::default()
    };
    let hall = e.add_graph_space("main-floor", "Great hall", &boss).unwrap();
    assert_eq!(
        (hall.id.as_str(), hall.kind, hall.encounters, hall.note.as_deref()),
        ("great-hall", SpaceKind::Boss, 1, Some("the goblin chief"))
    );
    e.add_graph_space("main-floor", "Kitchens", &SpaceChange::default())
        .unwrap();
    let first = SpaceChange {
        after: Some(String::new()),
        ..SpaceChange::default()
    };
    e.add_graph_space("main-floor", "Gatehouse", &first).unwrap();
    let after = SpaceChange {
        after: Some("gatehouse".into()),
        ..SpaceChange::default()
    };
    e.add_graph_space("main-floor", "Courtyard", &after).unwrap();
    let in_floor = |e: &Editing| e.graph().unwrap().sections[0].spaces.clone();
    assert_eq!(
        in_floor(&e),
        strings(&["gatehouse", "courtyard", "great-hall", "kitchens"])
    );
    let nowhere = SpaceChange {
        after: Some("attic".into()),
        ..SpaceChange::default()
    };
    assert!(e.add_graph_space("main-floor", "Pantry", &nowhere).is_err());
    assert!(
        e.add_graph_space("attic", "Pantry", &SpaceChange::default())
            .is_err()
    );

    let up = SpaceChange {
        section: Some("tower".into()),
        name: Some("Kitchen stair".into()),
        ..SpaceChange::default()
    };
    let moved = e.change_graph_space("kitchens", &up).unwrap();
    assert_eq!(
        (moved.id.as_str(), moved.name.as_str()),
        ("kitchens", "Kitchen stair")
    );
    let graph = e.graph().unwrap();
    assert_eq!(graph.section_of("kitchens").unwrap().id, "tower");
    assert_eq!(graph.sections[0].spaces.len(), 3, "it left its old section");
    let back = SpaceChange {
        after: Some("gatehouse".into()),
        ..SpaceChange::default()
    };
    e.change_graph_space("courtyard", &back).unwrap();
    let plain = SpaceChange {
        note: Some(String::new()),
        kind: Some(SpaceKind::Plain),
        ..SpaceChange::default()
    };
    let plain = e.change_graph_space("great-hall", &plain).unwrap();
    assert_eq!((plain.kind, plain.note), (SpaceKind::Plain, None));
    let why = e.remove_graph_section("main-floor").unwrap_err();
    assert!(why.contains("holds spaces"), "{why}");
}

#[test]
fn paths_join_two_spaces_once_and_routes_follow_them() {
    let (_dir, mut e) = cellar();
    e.add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    e.add_graph_section("Tower", &SectionChange::default()).unwrap();
    for name in ["Gatehouse", "Courtyard", "Great hall"] {
        e.add_graph_space("main-floor", name, &SpaceChange::default())
            .unwrap();
    }
    e.add_graph_space("tower", "Library", &SpaceChange::default())
        .unwrap();
    let gated = PathChange {
        gate: Some(true),
        note: Some("the portcullis is down".into()),
    };
    let gate = e.add_graph_path("gatehouse", "courtyard", &gated).unwrap();
    assert_eq!((gate.id.as_str(), gate.gate), ("gatehouse-courtyard", true));
    let why = e
        .add_graph_path("courtyard", "gatehouse", &PathChange::default())
        .unwrap_err();
    assert!(why.contains("joined already"), "{why}");
    assert!(
        e.add_graph_path("courtyard", "courtyard", &PathChange::default())
            .is_err()
    );
    assert!(
        e.add_graph_path("courtyard", "attic", &PathChange::default())
            .is_err()
    );
    e.add_graph_path("courtyard", "great-hall", &PathChange::default())
        .unwrap();
    e.add_graph_path("great-hall", "library", &PathChange::default())
        .unwrap();
    let open = PathChange {
        gate: Some(false),
        note: Some(String::new()),
    };
    let open = e.change_graph_path("gatehouse-courtyard", &open).unwrap();
    assert_eq!((open.gate, open.note), (false, None));
    let graph = e.graph().unwrap();
    let across = graph.between_sections();
    assert_eq!(ids(&across, |p| &p.id), strings(&["great-hall-library"]));

    let through = strings(&["gatehouse", "courtyard", "great-hall", "library"]);
    let route = e
        .add_graph_route("Straight up", &through, &RouteChange::default())
        .unwrap();
    assert_eq!(route.id, "straight-up");
    let skips = strings(&["gatehouse", "great-hall"]);
    let why = e
        .add_graph_route("Skip", &skips, &RouteChange::default())
        .unwrap_err();
    assert!(why.contains("no path from gatehouse to great-hall"), "{why}");
    let one = strings(&["gatehouse"]);
    assert!(e.add_graph_route("One", &one, &RouteChange::default()).is_err());
    let shorter = RouteChange {
        spaces: Some(strings(&["courtyard", "great-hall"])),
        name: Some("Hall only".into()),
        note: Some("for a short run".into()),
    };
    let changed = e.change_graph_route("straight-up", &shorter).unwrap();
    assert_eq!(
        (
            changed.name.as_str(),
            changed.spaces.len(),
            changed.note.as_deref()
        ),
        ("Hall only", 2, Some("for a short run"))
    );
    e.change_graph_route(
        "straight-up",
        &RouteChange {
            spaces: Some(through.clone()),
            ..RouteChange::default()
        },
    )
    .unwrap();
    assert!(e.graph_not_ready().is_empty());

    e.remove_graph_path("courtyard-great-hall").unwrap();
    let found = e.graph_not_ready();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind, found[0].why.as_str()), ("route", "broken"));
    assert!(
        found[0].say.contains("courtyard to great-hall"),
        "{}",
        found[0].say
    );

    e.remove_graph_space("great-hall").unwrap();
    let graph = e.graph().unwrap();
    assert_eq!(ids(&graph.paths, |p| &p.id), strings(&["gatehouse-courtyard"]));
    assert_eq!(
        graph.routes[0].spaces,
        strings(&["gatehouse", "courtyard", "library"]),
        "it leaves the route, which is still broken where it was"
    );
    assert_eq!(graph.sections[0].spaces.len(), 2);
    e.remove_graph_route("straight-up").unwrap();
    assert!(e.graph().unwrap().routes.is_empty());
    assert!(e.remove_graph_route("straight-up").is_err());
    assert!(e.remove_graph_path("great-hall-library").is_err());
}

#[test]
fn a_graph_is_saved_with_its_dungeon_and_undone() {
    let (dir, mut e) = cellar();
    e.add_graph_section("Main floor", &SectionChange::default())
        .unwrap();
    e.add_graph_space("main-floor", "Gatehouse", &SpaceChange::default())
        .unwrap();
    e.end_stroke();
    e.add_graph_space("main-floor", "Courtyard", &SpaceChange::default())
        .unwrap();
    e.end_stroke();
    e.undo();
    assert_eq!(e.graph().unwrap().spaces.len(), 1);
    e.save().unwrap();
    let again = Editing::open_dungeon(dir.path(), "cellar").unwrap();
    let graph = again.graph().unwrap();
    assert_eq!(graph.sections[0].spaces, strings(&["gatehouse"]));
    let file = dir
        .path()
        .join("dungeons/cellar/records/graph-spaces/gatehouse.json");
    assert!(file.exists(), "{}", file.display());
}
