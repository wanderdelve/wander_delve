use serde_json::json;
use wanderdelve_source::package::Package;

use crate::Editing;
use crate::cli_tests::hills;
use crate::dungeons::{DungeonChange, new_dungeon};
use crate::graph::{PathChange, SectionChange, SpaceChange};
use crate::groups::{Difficulty, GroupChange, masses_under};
use crate::masses::MassChange;
use crate::testing::fields;

/// The hills with a wolf, a lich and a dungeon, open, whose chapel, hall and barracks are masses in a row
/// along x, each 40 ft square with 2 ft between them, and a tower on its own.
pub(crate) fn keep() -> (tempfile::TempDir, Editing) {
    let dir = hills();
    let mut package = Package::read(dir.path()).unwrap();
    let wolf = fields(json!({"name": "Wolf", "family": "wolves", "tags": ["melee"]}));
    package.records.insert("creatures", "wolf", wolf).unwrap();
    let lich = fields(json!({"name": "Lich", "family": "skeletons", "tags": ["caster"]}));
    package.records.insert("creatures", "lich", lich).unwrap();
    package.write(dir.path()).unwrap();
    new_dungeon(dir.path(), "Keep", &DungeonChange::default()).unwrap();
    let mut e = Editing::open_dungeon(dir.path(), "keep").unwrap();
    e.add_graph_section("Floor", &SectionChange::default()).unwrap();
    for name in ["Chapel", "Hall", "Barracks", "Tower"] {
        e.add_graph_space("floor", name, &SpaceChange::default()).unwrap();
    }
    e.add_graph_path("chapel", "hall", &PathChange::default())
        .unwrap();
    for (i, name) in ["Chapel", "Hall", "Barracks"].into_iter().enumerate() {
        e.add_mass(name, &boxed(name, [i as f64 * 42.0, 0.0, 0.0]))
            .unwrap();
    }
    e.add_mass("Tower", &boxed("Tower", [0.0, 0.0, 200.0])).unwrap();
    (dir, e)
}

fn boxed(name: &str, at: [f64; 3]) -> MassChange {
    MassChange {
        space: Some(name.to_lowercase()),
        at: Some(at.to_vec()),
        size: Some([40.0, 40.0]),
        height: Some(16.0),
        ..MassChange::default()
    }
}

fn names(e: &Editing) -> Vec<(String, String, Vec<String>)> {
    let groups = e.groups().unwrap().into_iter();
    groups.map(|g| (g.id, g.name, g.masses)).collect()
}

fn named(list: &[(&str, &str, &[&str])]) -> Vec<(String, String, Vec<String>)> {
    let own = |(id, name, masses): &(&str, &str, &[&str])| {
        let masses = masses.iter().map(|m| m.to_string()).collect();
        (id.to_string(), name.to_string(), masses)
    };
    list.iter().map(own).collect()
}

#[test]
fn a_land_s_groups_are_in_a_flow() {
    let dir = hills();
    let mut e = Editing::open(dir.path(), Some("main")).unwrap();
    let why = e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap_err();
    assert!(why.contains("--flow"), "{why}");
    assert!(e.groups().is_err());
}

#[test]
fn a_group_keeps_the_mass_it_stands_in_and_is_named_for_it() {
    let (_dir, mut e) = keep();
    let first = e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    assert_eq!((first.radius, first.difficulty), (40.0, Difficulty::Normal));
    e.add_group([5.0, 0.0, 5.0], &GroupChange::default()).unwrap();
    e.add_group([84.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    e.add_group([0.0, 0.0, 100.0], &GroupChange::default()).unwrap();
    assert_eq!(
        names(&e),
        named(&[
            ("barracks-1", "Barracks 1", &["barracks"]),
            ("chapel-1", "Chapel 1", &["chapel"]),
            ("chapel-2", "Chapel 2", &["chapel"]),
            ("group-1", "Group 1", &[]),
        ])
    );
}

#[test]
fn a_group_moved_to_another_mass_takes_its_name_unless_it_was_given_one() {
    let (_dir, mut e) = keep();
    e.add_group([0.0, 0.0, 0.0], &GroupChange::default()).unwrap();
    let given = GroupChange {
        name: Some("Altar guard".into()),
        ..GroupChange::default()
    };
    e.add_group([5.0, 0.0, 0.0], &given).unwrap();
    let to_hall = |x| GroupChange {
        at: Some([x, 0.0, 0.0]),
        ..GroupChange::default()
    };
    e.change_group("chapel-1", &to_hall(42.0)).unwrap();
    e.change_group("altar-guard", &to_hall(45.0)).unwrap();
    assert_eq!(
        names(&e),
        named(&[
            ("altar-guard", "Altar guard", &["hall"]),
            ("chapel-1", "Hall 1", &["hall"])
        ])
    );
    let unnamed = GroupChange {
        name: Some(String::new()),
        ..GroupChange::default()
    };
    let g = e.change_group("altar-guard", &unnamed).unwrap();
    assert_eq!((g.name.as_str(), g.named), ("Hall 2", false));
}

#[test]
fn moving_or_taking_away_a_mass_sets_its_groups_masses_again() {
    let (_dir, mut e) = keep();
    e.add_group([0.0, 0.0, 200.0], &GroupChange::default()).unwrap();
    let away = MassChange {
        at: Some([500.0, 0.0, 500.0].to_vec()),
        ..MassChange::default()
    };
    e.change_mass("tower", &away).unwrap();
    assert_eq!(names(&e), named(&[("tower-1", "Group 1", &[])]));
    let back = MassChange {
        at: Some([0.0, 0.0, 200.0].to_vec()),
        ..MassChange::default()
    };
    e.change_mass("tower", &back).unwrap();
    assert_eq!(names(&e), named(&[("tower-1", "Tower 1", &["tower"])]));
    e.remove_mass("tower").unwrap();
    assert_eq!(names(&e), named(&[("tower-1", "Group 1", &[])]));
}

#[test]
fn a_patrol_keeps_every_mass_it_crosses_and_is_named_for_its_ends() {
    let (_dir, mut e) = keep();
    let walk = |to: &[[f64; 3]]| GroupChange {
        path: Some(to.to_vec()),
        ..GroupChange::default()
    };
    let p = e.add_group([0.0, 0.0, 0.0], &walk(&[[84.0, 0.0, 0.0]])).unwrap();
    assert!(p.is_patrol());
    assert_eq!(p.masses, ["chapel", "hall", "barracks"]);
    assert_eq!(p.name, "Chapel-barracks patrol 1");
    let wide = walk(&[[84.0, 0.0, 0.0], [84.0, 0.0, 60.0], [0.0, 0.0, 200.0]]);
    let w = e.change_group(&p.id, &wide).unwrap();
    assert_eq!(w.name, "Wide patrol 1");
    let w = e.change_group(&p.id, &walk(&[])).unwrap();
    assert!(!w.is_patrol());
    assert_eq!(
        (w.name.as_str(), w.masses.as_slice()),
        ("Chapel 1", &["chapel".to_string()][..])
    );
}

#[test]
fn a_paths_masses_are_listed_once_each_time_it_enters_one() {
    let (_dir, e) = keep();
    let masses = e.masses().unwrap();
    let there_and_back = [[0.0, 0.0, 0.0], [42.0, 0.0, 0.0], [0.0, 0.0, 5.0]];
    assert_eq!(
        masses_under(&there_and_back, &masses),
        ["chapel", "hall", "chapel"]
    );
    assert!(masses_under(&[], &masses).is_empty());
}

#[test]
fn a_group_on_a_floor_stands_in_the_mass_over_the_one_whose_ceiling_it_touches() {
    let (_dir, mut e) = keep();
    let loft = MassChange {
        space: Some("hall".into()),
        at: Some([42.0, 16.0, 0.0].to_vec()),
        size: Some([40.0, 40.0]),
        height: Some(10.0),
        ..MassChange::default()
    };
    e.add_mass("Loft", &loft).unwrap();
    let masses = e.masses().unwrap();
    assert_eq!(masses_under(&[[42.0, 16.0, 0.0]], &masses), ["loft"]);
    assert_eq!(masses_under(&[[42.0, 15.0, 0.0]], &masses), ["hall"]);
}

#[test]
fn a_groups_tags_are_roles_families_and_kinds_of_fight() {
    let (_dir, mut e) = keep();
    let tags = e.group_tags();
    assert!(
        ["melee", "healer", "wolves", "swarm", "mixed"]
            .iter()
            .all(|t| tags.iter().any(|k| k == t))
    );
    let tagged = |tags: &[&str]| GroupChange {
        tags: Some(tags.iter().map(|t| t.to_string()).collect()),
        ..GroupChange::default()
    };
    let g = e
        .add_group([0.0, 0.0, 0.0], &tagged(&["wolves", " swarm ", "wolves", ""]))
        .unwrap();
    assert_eq!(g.tags, ["wolves", "swarm"]);
    let why = e.change_group(&g.id, &tagged(&["pirates"])).unwrap_err();
    assert!(why.contains("\"pirates\" isn't a group tag"), "{why}");
}

#[test]
fn a_group_keeps_its_difficulty_radius_and_note_and_can_be_taken_away() {
    let (_dir, mut e) = keep();
    let change = GroupChange {
        radius: Some(25.0),
        difficulty: Some(Difficulty::Deadly),
        note: Some(" the abbot's guard ".into()),
        ..GroupChange::default()
    };
    let g = e.add_group([0.0, 0.0, 0.0], &change).unwrap();
    assert_eq!((g.radius, g.difficulty), (25.0, Difficulty::Deadly));
    assert_eq!(g.note.as_deref(), Some("the abbot's guard"));
    let tight = GroupChange {
        radius: Some(0.0),
        ..GroupChange::default()
    };
    assert!(e.change_group(&g.id, &tight).unwrap_err().contains("radius"));
    e.remove_group(&g.id).unwrap();
    assert!(e.groups().unwrap().is_empty());
    assert!(e.remove_group(&g.id).unwrap_err().contains("no group"));
}
