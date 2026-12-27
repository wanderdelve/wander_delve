use super::*;
use crate::outlines::inside;
use crate::packages::new_package;
use wanderdelve_world::boundary::of_land;
use wanderdelve_world::source::is_instanced;

#[test]
fn with_no_choices_made_its_a_flat_clearing_with_a_portal_at_its_south_side() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "fen", "Fen").unwrap();
    let made = new_instanced_land(&at, " The Fen ", &Setup::default(), &[]).unwrap();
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
        ..Setup::default()
    };
    let made = new_instanced_land(&at, "Long Gorge", &setup, &[]).unwrap();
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
        let refused = new_instanced_land(&at, "Other", &setup, &[]).unwrap_err();
        assert!(refused.contains(why), "{refused}");
    }
    let again = new_instanced_land(&at, "Long Gorge", &Setup::default(), &[]).unwrap_err();
    assert!(again.contains("already a Land"), "{again}");
}

#[test]
fn the_same_key_always_gets_the_same_boundary() {
    let a = lumpy_oval([0.0, 0.0], [600.0, 600.0], seed_of("fen"));
    assert_eq!(a, lumpy_oval([0.0, 0.0], [600.0, 600.0], seed_of("fen")));
    assert_ne!(a, lumpy_oval([0.0, 0.0], [600.0, 600.0], seed_of("bog")));
}

/// The ground's heights across a new Land of `shape` 600 by 900 ft, and its boundary and portal.
fn shaped(shape: GroundShape) -> (tempfile::TempDir, crate::Editing, Made) {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "fen", "Fen").unwrap();
    let setup = Setup {
        size: [600.0, 900.0],
        shape,
        ..Setup::default()
    };
    let made = new_instanced_land(&at, "Fen", &setup, &[]).unwrap();
    let editing = crate::Editing::open(&at, Some("fen")).unwrap();
    (dir, editing, made)
}

/// The steepest slope between neighbouring points 8 ft apart inside `boundary`, degrees.
fn steepest(editing: &crate::Editing, boundary: &[[f64; 2]]) -> f64 {
    let [x0, z0, x1, z1] = crate::outlines::bounds(boundary);
    let h = |x: f64, z: f64| editing.terrain().height_at(x, z).unwrap();
    let mut most: f64 = 0.0;
    let mut z = z0;
    while z < z1 {
        let mut x = x0;
        while x < x1 {
            if inside(boundary, [x, z]) && inside(boundary, [x + 8.0, z + 8.0]) {
                let rise = (h(x + 8.0, z) - h(x, z))
                    .abs()
                    .max((h(x, z + 8.0) - h(x, z)).abs());
                most = most.max((rise / 8.0).atan().to_degrees());
            }
            x += 8.0;
        }
        z += 8.0;
    }
    most
}

#[test]
fn rolling_ground_rises_and_falls_gently_everywhere_inside_its_boundary() {
    let (_dir, editing, made) = shaped(GroundShape::Rolling);
    let [x0, z0, x1, z1] = crate::outlines::bounds(&made.boundary);
    let heights: Vec<f64> = (0..20)
        .flat_map(|i| {
            (0..20).map(move |j| [x0 + (x1 - x0) * i as f64 / 20.0, z0 + (z1 - z0) * j as f64 / 20.0])
        })
        .filter(|&p| inside(&made.boundary, p))
        .map(|[x, z]| editing.terrain().height_at(x, z).unwrap())
        .collect();
    let low = heights.iter().copied().fold(f64::MAX, f64::min);
    let high = heights.iter().copied().fold(f64::MIN, f64::max);
    assert!(high - low > 10.0, "it rolls: {low} to {high}");
    let steepest = steepest(&editing, &made.boundary);
    assert!(steepest < 20.0, "gently: {steepest}°");
}

#[test]
fn a_basin_is_ringed_by_hills_that_rise_from_inside_its_boundary_and_can_be_walked() {
    let (_dir, editing, made) = shaped(GroundShape::Basin);
    let middle = land_middle(made.squares);
    let h = |x: f64, z: f64| editing.terrain().height_at(x, z).unwrap();
    let floor = h(middle[0], middle[1]);
    assert!(floor < 25.0, "a low floor: {floor}");
    for &[x, z] in &made.boundary {
        let (dx, dz) = (x - middle[0], z - middle[1]);
        let out = 200.0 / dx.hypot(dz);
        let crest = h(x + dx * out, z + dz * out);
        assert!(crest > floor + 40.0, "hills round it: {crest} over {floor}");
        assert!(h(x, z) > floor + 5.0, "rising by the boundary: {}", h(x, z));
    }
    let steepest = steepest(&editing, &made.boundary);
    assert!(steepest < 30.0, "soft hills: {steepest}°");
}

#[test]
fn a_gorge_runs_north_to_south_between_steep_walls_past_its_boundarys_sides() {
    let (_dir, editing, made) = shaped(GroundShape::Gorge);
    let [x0, z0, x1, z1] = crate::outlines::bounds(&made.boundary);
    let h = |x: f64, z: f64| editing.terrain().height_at(x, z).unwrap();
    for z in [z0 + 100.0, (z0 + z1) / 2.0, z1 - 100.0] {
        let floor = h((x0 + x1) / 2.0, z);
        assert_eq!(floor, 10.0, "its floor is flat");
        for (x, out) in [(x0, -1.0), (x1, 1.0)] {
            let wall = h(x + out * 70.0, z);
            assert!(wall > floor + 50.0, "a wall at {x}: {wall}");
        }
        assert_eq!(h(x0 + 20.0, z), 10.0, "inside the boundary it's floor");
    }
}

#[test]
fn the_first_portal_end_stands_on_about_level_ground_whatever_the_shape() {
    for shape in GroundShape::ALL {
        let (_dir, editing, made) = shaped(shape);
        let [x, y, z] = made.portal.at;
        assert!(inside(&made.boundary, [x, z]), "{shape:?}");
        for [dx, dz] in [[-12.0, 0.0], [12.0, 0.0], [0.0, -12.0], [0.0, 12.0]] {
            let near = editing.terrain().height_at(x + dx, z + dz).unwrap();
            assert!((near - y).abs() < 1.0, "{shape:?}: {near} by {y}");
        }
    }
}

#[test]
fn a_setup_paints_its_biome_over_all_its_ground() {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    crate::surface_tests::biomes(&installed);
    let at = new_package(dir.path(), "fen", "Fen").unwrap();
    crate::packages::change_manifest(&at, |m| {
        crate::packages::depend_on(m, "bio", "1.0".parse().unwrap(), None);
    })
    .unwrap();
    let setup = Setup {
        biome: Some("bio:woods".into()),
        ..Setup::default()
    };
    let names = biome_names(&at, std::slice::from_ref(&installed)).unwrap();
    assert_eq!(names, ["bio:crag", "bio:grass", "bio:snow", "bio:woods"]);
    let made = new_instanced_land(&at, "Fen", &setup, std::slice::from_ref(&installed)).unwrap();
    let mut editing = crate::Editing::open(&at, Some("fen")).unwrap();
    editing.read_biomes(std::slice::from_ref(&installed)).unwrap();
    let woods = editing.biome_code("bio:woods", false).unwrap();
    let terrain = |x: f64, z: f64| {
        editing
            .terrain()
            .read(|g| g.terrain((x / 8.0) as i64, (z / 8.0) as i64))
            .unwrap()
    };
    let middle = land_middle(made.squares);
    for [x, z] in [middle, [100.0, 100.0], [4000.0, 4000.0]] {
        assert_eq!(terrain(x, z), woods, "at {x}, {z}");
    }

    let moss = Setup {
        biome: Some("bio:moss".into()),
        ..Setup::default()
    };
    let refused = new_instanced_land(&at, "Bog", &moss, std::slice::from_ref(&installed)).unwrap_err();
    assert!(refused.contains("bio:moss"), "{refused}");
    assert!(!at.join("lands/bog").exists(), "nothing's left of it");
}

#[test]
fn a_cave_way_in_stands_the_first_portal_end_on_a_first_caverns_floor_under_its_middle() {
    let dir = tempfile::tempdir().unwrap();
    let at = new_package(dir.path(), "fen", "Fen").unwrap();
    let setup = Setup {
        shape: GroundShape::Rolling,
        way_in: WayIn::Cave { depth: 100.0 },
        ..Setup::default()
    };
    let made = new_instanced_land(&at, "Fen", &setup, &[]).unwrap();
    let editing = crate::Editing::open(&at, Some("fen")).unwrap();
    let middle = land_middle(made.squares);
    let [x, y, z] = made.portal.at;
    assert_eq!([x, z], middle, "under its middle");
    let ground = editing.terrain().height_at(x, z).unwrap();
    assert!((ground - y - 100.0).abs() <= 4.0, "100 ft under {ground}: {y}");
    let nets = editing.cave_networks();
    assert_eq!(nets.len(), 1, "{nets:?}");
    let air = crate::cave_ops::air_of(editing.land_ref(), "fen-cave");
    let column = |dx: f64| {
        air.get(&(
            (((x + dx) / 4.0).floor() * 4.0) as i32,
            ((z / 4.0).floor() * 4.0) as i32,
        ))
    };
    let spans = column(0.0).expect("air over the portal's foot");
    assert!(
        spans
            .iter()
            .any(|s| (f64::from(s.lo) - y).abs() <= 4.0 && s.hi - s.lo >= 16),
        "it stands on the cavern's floor: {y} in {spans:?}"
    );
    assert!(column(30.0).is_some(), "with room round it");

    for depth in [20.0, f64::NAN] {
        let shallow = Setup {
            way_in: WayIn::Cave { depth },
            ..Setup::default()
        };
        let refused = new_instanced_land(&at, "Bog", &shallow, &[]).unwrap_err();
        assert!(refused.contains("56 ft"), "{refused}");
    }
}
