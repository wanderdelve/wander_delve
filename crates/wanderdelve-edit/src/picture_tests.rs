use super::*;
use wanderdelve_render::ground::TileSource;

/// Package "hills" with a chest 4 ft wide, 2 ft tall and 3 ft deep, and a template of two of them,
/// 10 ft apart, played among the test stock-models.
fn chests() -> (tempfile::TempDir, Catalog, Subject, Subject) {
    let dir = crate::cli_tests::hills();
    // It's played among the test person models, so someone can stand beside it.
    wanderdelve_source::testing::depend_on_stock_models(dir.path());
    wanderdelve_source::testing::install_stock_models(&dir.path().join("packages"));
    let mut c = Catalog::open(dir.path()).unwrap();
    c.read_among(&[dir.path().join("packages")]).unwrap();
    let mut add = |kind, name: &str, fields: Value| {
        let made = c.add_definition(kind, name, fields.as_object().unwrap()).unwrap();
        Subject::Defined(kind, made["id"].as_str().unwrap().to_owned())
    };
    let piece = json!({"type": "box", "at": [0, 1, 0], "turn": [0, 0, 0], "size": [4, 2, 3], "color": 0});
    let chest = add(Definition::Object, "Chest", json!({ "pieces": [piece] }));
    let Subject::Defined(_, id) = &chest else {
        unreachable!()
    };
    let two = json!([{"type": id, "at": [-5, 0], "yaw": 0, "scale": 1},
        {"type": id, "at": [5, 0], "yaw": 0, "scale": 2}]);
    let pair = add(Definition::Template, "Pair", json!({ "objects": two }));
    (dir, c, chest, pair)
}

#[test]
fn whats_asked_for_stands_in_a_row_at_true_scale_as_the_source_has_it() {
    let (dir, mut c, chest, pair) = chests();
    let shown = stand(&mut c, &[chest.clone(), pair.clone()], &How::default()).unwrap();
    assert_eq!(shown.feet, [[4.0, 2.0, 3.0], [16.0, 4.0, 6.0]]);
    assert!(shown.figures.is_empty());
    // 4 ft, a gap of 2.4, then 16.
    let mut across: Vec<f64> = [(-1, 0), (0, 0)]
        .iter()
        .flat_map(|&(x, z)| shown.lawn.placed_objects(x, z))
        .map(|o| (o.at[0] * 100.0).round() / 100.0)
        .collect();
    across.sort_by(f64::total_cmp);
    assert_eq!(across, [-9.2, -2.8, 7.2]);

    let look = dir.path().join("me.json");
    std::fs::write(&look, r#"{"height": 5}"#).unwrap();
    let how = How {
        person: true,
        ..How::default()
    };
    let shown = stand(&mut c, &[chest, Subject::Character(look)], &how).unwrap();
    assert_eq!(shown.figures.len(), 2);
    let [by, me] = [0, 1].map(|k| shown.figures[k].foot[0]);
    assert!(
        by < -3.0 && me > 3.0,
        "the person first, then the chest: {by} {me}"
    );
    assert!((4.5..5.5).contains(&shown.feet[1][1]), "{:?}", shown.feet);
}

#[test]
fn what_cant_be_shown_says_why() {
    let (dir, mut c, ..) = chests();
    let wolf = c.add_definition(Definition::Creature, "Wolf", &Default::default());
    let wolf = wolf.unwrap()["id"].as_str().unwrap().to_owned();
    let look = dir.path().join("me.json");
    std::fs::write(&look, "[]").unwrap();
    for (subject, why) in [
        ("object:nope".to_owned(), "nope"),
        ("structure:nope".to_owned(), "no structure:nope in hills"),
        ("template:nope".to_owned(), "nope"),
        ("creature:nope".to_owned(), "no creature:nope in hills"),
        (format!("creature:{wolf}"), "have no model for creature:"),
        (format!("character:{}", look.display()), "isn't a look"),
        ("character:nobody.json".to_owned(), "nobody.json"),
    ] {
        let Err(said) = stand(&mut c, &[subject.parse().unwrap()], &How::default()) else {
            panic!("{subject} was shown");
        };
        assert!(said.contains(why), "{subject}: {said}");
    }
}

fn bounds(x: f64, y: f64) -> Bounds {
    Bounds([-x / 2.0, 0.0, -1.0], [x / 2.0, y, 1.0])
}

#[test]
fn what_hangs_below_its_place_is_raised_onto_the_lawn_and_nothing_else_is() {
    let hung = Bounds([-1.0, -6.0, -1.0], [1.0, 0.0, 1.0]);
    assert_eq!(hung.lift(), 6.0);
    assert_eq!(
        hung.raised(hung.lift()),
        Bounds([-1.0, 0.0, -1.0], [1.0, 6.0, 1.0])
    );
    // A post sunk a little into the ground still stands where it is.
    assert_eq!(Bounds([-1.0, -0.5, -1.0], [1.0, 4.0, 1.0]).lift(), 0.0);
    assert_eq!(bounds(2.0, 3.0).lift(), 0.0);
}

#[test]
fn a_wall_thing_is_turned_to_face_the_front_and_nothing_else_is() {
    let sconce = Bounds([0.0, 4.0, -0.5], [1.2, 5.0, 0.5]);
    assert!(sconce.on_a_wall());
    assert_eq!(sconce.quartered(), Bounds([-0.5, 4.0, 0.0], [0.5, 5.0, 1.2]));
    // A barrel stands about its middle, and a fence runs out along x from its start.
    assert!(!bounds(2.0, 3.0).on_a_wall());
    assert!(!Bounds([0.0, 0.0, -0.2], [8.0, 3.0, 0.2]).on_a_wall());
}

#[test]
fn a_subject_is_a_kind_and_an_id_or_a_look_file() {
    for text in [
        "object:barrel",
        "structure:stock-objects:hut",
        "template:camp",
        "creature:wolf",
        "npc:smith",
        "character:looks/me.json",
    ] {
        assert_eq!(text.parse::<Subject>().unwrap().to_string(), text);
    }
    assert_eq!(
        "object:stock-objects:barrel".parse(),
        Ok(Subject::Defined(
            Definition::Object,
            "stock-objects:barrel".into()
        ))
    );
    for text in ["barrel", "image:moss", "object:"] {
        assert!(text.parse::<Subject>().unwrap_err().starts_with(text), "{text}");
    }
}

#[test]
fn a_repeating_object_is_drawn_with_its_segments() {
    let ladder = serde_json::json!({"height": 5.8, "step": [0, 4.5, 0], "footprint": {"rect": [3.6, 0.45]},
        "pieces": [{"at": [0, 2.4, 0], "repeat": "each"}, {"at": [0, 5, 0], "repeat": "end"}, {"at": [0, 0, 0]}]});
    let four = crate::lawn::repeated(&ladder, 4);
    let ys: Vec<f64> = four["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["at"][1].as_f64().unwrap())
        .collect();
    assert_eq!(ys, [2.4, 6.9, 11.4, 15.9, 18.5, 0.0]);
    assert_eq!(four["height"], 19.3);
    assert_eq!(crate::lawn::repeated(&ladder, 1), ladder);
    let still = serde_json::json!({"height": 2, "pieces": [{"at": [0, 1, 0], "repeat": "each"}]});
    assert_eq!(crate::lawn::repeated(&still, 4), still, "no step, no segments");
}

#[test]
fn a_row_stands_in_order_about_its_middle_with_room_between() {
    assert_eq!(row(&[bounds(2.0, 1.0), bounds(4.0, 1.0)]), [-2.75, 1.75]);
    // Wide things stand farther apart.
    assert_eq!(row(&[bounds(100.0, 9.0), bounds(100.0, 9.0)]), [-57.5, 57.5]);
    // One that's off its own middle still has its box in the middle.
    assert_eq!(row(&[Bounds([4.0, 0.0, 0.0], [6.0, 1.0, 1.0])]), [-5.0]);
    assert_eq!(Bounds::round([]).wide(1), 1.0);
}

#[test]
fn every_side_shows_all_of_it_and_fills_the_picture() {
    for size in [(900, 300), (300, 900)] {
        let how = How {
            size,
            angles: 4,
            ..How::default()
        };
        let points = bounds(30.0, 8.0).corners(0.0);
        let sides = cameras(&points, &how);
        assert_eq!(sides.len(), 4);
        let reach = |camera: &Camera| {
            let seen = points.map(|p| camera.to_screen(Vec3::from(p.map(|v| v as f32))).unwrap());
            seen.iter().map(|p| p.abs().max_element()).fold(0.0, f32::max)
        };
        let most = sides.iter().map(reach).fold(0.0, f32::max);
        assert!((0.85..1.0).contains(&most), "{most}");
        // Turned to the right and seen from above, from the same way off all round.
        assert!(sides[0].at.y > 4.0);
        let off = |c: &Camera| (c.at - Vec3::new(0.0, 4.0, 0.0)).length();
        assert!(sides.iter().all(|c| (off(c) - off(&sides[0])).abs() < 0.01));
        let nearer = cameras(&points, &How { zoom: 2.0, ..how });
        assert!((off(&nearer[0]) * 2.0 - off(&sides[0])).abs() < 0.01);
    }
}

#[test]
fn a_sheet_holds_every_side_and_the_reference_at_its_height() {
    let of = |v: u8, w, h| RgbaImage::from_pixel(w, h, image::Rgba([v, v, v, 255]));
    let sides: Vec<RgbaImage> = (1..=3).map(|k| of(k * 60, 40, 30)).collect();
    let both = sheet(&sides, Some(&of(250, 10, 10)));
    assert_eq!(both.dimensions(), (84 + 4 + 64, 64));
    let at = |x, y| both.get_pixel(x, y).0[0];
    assert_eq!((at(5, 5), at(50, 5), at(5, 40)), (60, 120, 180));
    assert_eq!((at(50, 40), at(41, 5)), (SEAM.0[0], SEAM.0[0]), "nothing there");
    assert_eq!(at(100, 60), 250);
    assert_eq!(sheet(&sides[..1], None), sides[0]);
}

#[test]
fn each_pose_moves_as_it_says() {
    let of = |pose: Pose| pose.stance().0;
    assert_eq!(of(Pose::Idle), Stance::default());
    assert!(of(Pose::Walk).walking && of(Pose::Walk).speed < of(Pose::Run).speed);
    assert!(of(Pose::Dead).dead && !of(Pose::Run).walking);
    assert!(of(Pose::Sit).sitting);
    assert!(of(Pose::Use).using);
    assert!(of(Pose::Sneak).sneaking && of(Pose::Sneak).speed > 0.0);
    // Attacks and casts stand still, partway into what they do.
    for (pose, role) in [
        (Pose::Attack, "attack"),
        (Pose::BigAttack, "bigAttack"),
        (Pose::Cast, "cast"),
    ] {
        assert_eq!(of(pose), Stance::default());
        let act = pose.act().unwrap();
        assert_eq!(act.role, role);
        assert!(act.since > 0.1 && !act.looped);
    }
    assert!(Pose::Walk.act().is_none());
}

#[test]
fn a_sunset_picture_has_the_sun_low_but_still_up() {
    let sun = |t: Time| sky_at(t.cycles()).sun_dir;
    let low = sun(Time::Sunset);
    assert!(low.y > 0.03 && low.y < 0.25, "{low:?}");
    assert!(sun(Time::Midday).y > 0.8);
    assert!(sun(Time::Night).y < 0.);
}
