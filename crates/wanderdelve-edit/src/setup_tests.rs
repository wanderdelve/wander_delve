use super::*;
use crate::outlines::inside;
use crate::packages::new_package;
use wanderdelve_world::boundary::of_land;
use wanderdelve_world::source::is_instanced;

#[test]
fn with_no_choices_made_its_a_flat_clearing_with_a_portal_at_its_south_side() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "fen", "Fen").unwrap();
    let made = new_instanced_land(&at, " The Fen ", &Setup::default()).unwrap();
    assert_eq!((made.land.as_str(), made.name.as_str()), ("the-fen", "The Fen"));
    assert_eq!(made.squares, [1, 1], "600 ft and its margins fit one square");

    let land = wanderdelve_source::land::Land::read(
        &wanderdelve_source::files::Folder::open(&at).unwrap(),
        "the-fen",
    )
    .unwrap();
    assert!(is_instanced(&land.settings));
    let instanced = &land.settings["instanced"];
    assert_eq!(
        (&instanced["levels"], &instanced["players"]),
        (&json!([1, 5]), &json!(1))
    );
    let boundary = of_land(&land.settings).expect("its boundary reads");
    assert_eq!(boundary.points, made.boundary);
    assert_eq!(boundary.points.len(), BOUNDARY_POINTS);
    let [x0, z0, x1, z1] = boundary.bounds();
    for across in [x1 - x0, z1 - z0] {
        assert!((500.0..=700.0).contains(&across), "about 600 ft: {across}");
    }
    let middle = land_middle(made.squares);
    assert!(inside(&made.boundary, middle));

    let editing = crate::Editing::open(&at, Some("the-fen")).unwrap();
    assert_eq!(editing.terrain().height_at(middle[0], middle[1]), Some(10.0));
    let portals = editing.portals();
    assert_eq!(portals.len(), 1);
    let p = &portals[0];
    assert_eq!(
        (p.name.as_str(), p.yaw),
        ("the-fen", PI),
        "named for it, facing in"
    );
    assert!(p.at[2] > middle[1] + 200.0, "at its south side: {:?}", p.at);
    let [x, _, z] = p.at;
    assert!(inside(&made.boundary, [x, z + PORTAL_IN_FT - 1.0]));
    assert!(!inside(&made.boundary, [x, z + PORTAL_IN_FT + 1.0]));
}

#[test]
fn a_setup_sets_its_size_levels_and_players_and_is_refused_where_it_cant_be() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "fen", "Fen").unwrap();
    let setup = Setup {
        size: [4000.0, 300.0],
        levels: [10, 12],
        players: 2,
    };
    let made = new_instanced_land(&at, "Long Gorge", &setup).unwrap();
    assert_eq!(made.squares, [2, 1]);
    let xs = made.boundary.iter().map(|p| p[0]);
    let wide = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
    assert!((3400.0..=4600.0).contains(&wide), "{wide}");

    for (setup, why) in [
        (
            Setup {
                size: [50.0, 600.0],
                ..Setup::default()
            },
            "from 100",
        ),
        (
            Setup {
                size: [600.0, 40000.0],
                ..Setup::default()
            },
            "from 100",
        ),
        (
            Setup {
                players: 0,
                ..Setup::default()
            },
            "1 player",
        ),
        (
            Setup {
                levels: [0, 3],
                ..Setup::default()
            },
            "levels",
        ),
        (
            Setup {
                levels: [5, 3],
                ..Setup::default()
            },
            "levels",
        ),
    ] {
        let refused = new_instanced_land(&at, "Other", &setup).unwrap_err();
        assert!(refused.contains(why), "{refused}");
    }
    let again = new_instanced_land(&at, "Long Gorge", &Setup::default()).unwrap_err();
    assert!(again.contains("already a Land"), "{again}");
}

#[test]
fn the_same_key_always_gets_the_same_boundary() {
    let a = lumpy_oval([0.0, 0.0], [600.0, 600.0], seed_of("fen"));
    assert_eq!(a, lumpy_oval([0.0, 0.0], [600.0, 600.0], seed_of("fen")));
    assert_ne!(a, lumpy_oval([0.0, 0.0], [600.0, 600.0], seed_of("bog")));
}
