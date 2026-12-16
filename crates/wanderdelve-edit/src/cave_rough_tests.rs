use crate::{
    Editing,
    cave_air::strays,
    cave_caverns::{Cavern, KINDS, edge_distance, ray_to_edge},
    cave_ops::{Point, air_of},
    cave_ops_tests::dig,
    cave_passage::{line, offshoots, pieces, size},
    cave_rough::{Connection, Description},
    cave_route::{Style, route},
    cave_shapes::{Piece, Shape},
    cli_tests::hills,
    outlines::inside,
};
use serde_json::{Value, json};

/// A Land with a plateau 400 ft up, its west face at x 808, and an entrance `e1` in it.
fn plateau() -> (tempfile::TempDir, Editing) {
    let dir = hills();
    let mut e = Editing::open(dir.path(), None).unwrap();
    for x in 101..=260 {
        for z in 10..=190 {
            e.set_height((x, z), 1600);
        }
    }
    e.end_stroke();
    let way =
        json!({"op":"caveEntrance","net":"den","id":"e1","at":[800.,800.],"yaw":90,"width":18,"length":64});
    dig(&mut e, way);
    (dir, e)
}

/// How many spots in the den a character can't get to, or can't get out of.
fn cut_off(e: &Editing) -> usize {
    let t = e.terrain();
    strays(&air_of(&e.package.lands["main"], "den"), |x, z| t.height_at(x, z))
        .iter()
        .map(Vec::len)
        .sum()
}

/// Whether the den has air at a spot.
fn air(e: &Editing, [x, y, z]: Point) -> bool {
    let corner = |v: f64| (v / 4.).floor() as i32 * 4;
    air_of(&e.package.lands["main"], "den")
        .get(&(corner(x), corner(z)))
        .is_some_and(|col| col.iter().any(|s| f64::from(s.lo) <= y && y < f64::from(s.hi)))
}

fn rough(seed: i64, density: f64, caverns: Value, connections: Value) -> Value {
    json!({"op":"caveRoughOut","net":"den","seed":seed,"density":density,"caverns":caverns,"connections":connections})
}

#[test]
fn every_cavern_can_be_walked_into_round_and_out_of() {
    let turns = [(0., false), (30., true), (120., false)];
    for (n, kind) in KINDS.iter().enumerate() {
        let (_dir, mut e) = plateau();
        let (yaw, mirror) = turns[n % turns.len()];
        let done = dig(
            &mut e,
            rough(
                3,
                0.4,
                json!([
                    {"id":"k","shape":kind.name,"at":[1200,40,800],"size":kind.size,"yaw":yaw,"mirror":mirror},
                    {"id":"far","at":[1540,60,700],"size":[48,20,40]}
                ]),
                json!([{"from":"e1","to":"k"}, {"from":"k","to":"far"}]),
            ),
        );
        let found: Vec<_> = done["passages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["found"] == true)
            .collect();
        assert_eq!(found, [true, true], "{}", kind.name);
        assert_eq!(cut_off(&e), 0, "{} {}", kind.name, done["warnings"]);
        assert_eq!(done["warnings"], json!([]), "{}", kind.name);
        assert!(air(&e, [1540., 62., 700.]), "{}", kind.name);
    }
}

#[test]
fn every_style_of_passage_joins_caverns_that_climb_and_drop() {
    for seed in [1, 2] {
        let (_dir, mut e) = plateau();
        let caverns = json!([
            {"id":"c1","at":[1120,20,900],"size":[96,40,80]},
            {"id":"c2","at":[1400,60,860],"size":[96,40,80]},
            {"id":"c3","at":[1300,80,1100],"size":[96,40,80]},
            {"id":"c4","shape":"square","at":[1500,60,1100],"size":[60,24,60]}
        ]);
        let ways = json!([
            {"from":"e1","to":"c1"}, {"from":"c1","to":"c2","style":"wide"},
            {"from":"c2","to":"c3","style":"squeeze"}, {"from":"c3","to":"c1","style":"ramped"},
            {"from":"c2","to":"c4","style":"hewn"}
        ]);
        let done = dig(&mut e, rough(seed, 0.6, caverns, ways));
        assert!(
            done["passages"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["found"] == true)
        );
        assert_eq!(cut_off(&e), 0, "{done}");
        // a squeeze is a tight spot to pass, not a way to travel
        assert!(
            done["warnings"][0].as_str().unwrap().contains("squeeze"),
            "{done}"
        );
    }
}

#[test]
fn a_chasms_bridge_stays_rock_with_a_passage_to_both_its_ends() {
    let (_dir, mut e) = plateau();
    let chasm = json!({"id":"rift","shape":"chasm","at":[1240,20,800],"size":[32,64,160]});
    let c: Cavern = serde_json::from_value(chasm.clone()).unwrap();
    let stubs = c.stubs();
    let beside = |n: usize, past: f64| {
        let [x, y, z] = stubs[n].end;
        json!({"id":format!("side{n}"),"at":[x + past,y,z],"size":[48,20,40]})
    };
    let done = dig(
        &mut e,
        rough(
            2,
            0.,
            json!([chasm, beside(0, -140.), beside(1, 140.)]),
            json!([{"from":"e1","to":"side0"}, {"from":"side0","to":"rift"}, {"from":"rift","to":"side1"}]),
        ),
    );
    assert!(
        done["passages"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["found"] == true)
    );
    let top = stubs[0].at[1];
    let over = |y: f64| air(&e, [1240., y, 800.]);
    assert_eq!([over(22.), over(top - 2.), over(top + 4.)], [true, false, true]);
    for s in &stubs {
        assert!(air(&e, [s.end[0], s.end[1] + 4., s.end[2]]));
    }
    assert_eq!(cut_off(&e), 0, "{done}");
}

#[test]
fn pillars_stand_from_floor_to_roof_but_where_a_passage_runs() {
    let (_dir, mut e) = plateau();
    let hall = json!({"id":"k","shape":"pillared","at":[1200,40,800],"size":[160,40,140],"seed":3});
    let c: Cavern = serde_json::from_value(hall.clone()).unwrap();
    let (_, pillars) = c.carve(3, &[]);
    dig(
        &mut e,
        rough(1, 0., json!([hall]), json!([{"from":"e1","to":"k"}])),
    );
    // at a pillar's middle there's rock all the way up, or air from the floor
    let standing = pillars
        .iter()
        .filter(|p| {
            let [x, _, z] = p.at;
            let floor = air(&e, [x, 42., z]);
            assert!(
                floor || (42..76).step_by(4).all(|y| !air(&e, [x, f64::from(y), z])),
                "{p:?}"
            );
            !floor
        })
        .count();
    assert!(
        standing * 2 >= pillars.len() && standing < pillars.len(),
        "{standing}"
    );
}

#[test]
fn a_chasms_ledge_climbs_back_from_its_floor_however_its_turned() {
    for yaw in (0..180).step_by(10) {
        for size in [json!([64, 96, 200]), json!([40, 60, 120])] {
            let (_dir, mut e) = plateau();
            // reached only at its bridge, so the ledge is the one way up from its floor
            let mut rift = json!({"id":"rift","shape":"chasm","at":[1240,20,800],"size":size,"yaw":yaw});
            let c: Cavern = serde_json::from_value(rift.clone()).unwrap();
            let near = c.stubs()[0].clone();
            let way = [near.end[0] - near.at[0], near.end[2] - near.at[2]];
            let far = 140. / way[0].hypot(way[1]);
            let side = [
                near.end[0] + way[0] * far,
                near.end[1],
                near.end[2] + way[1] * far,
            ];
            rift["seed"] = json!(yaw);
            let done = dig(
                &mut e,
                rough(
                    2,
                    0.,
                    json!([rift, {"id":"side","at":side,"size":[48,20,40]}]),
                    json!([{"from":"e1","to":"side"}, {"from":"side","to":"rift"}]),
                ),
            );
            assert!(air(&e, [1240., 22., 800.]));
            assert_eq!(cut_off(&e), 0, "{yaw} {size} {done}");
        }
    }
}

#[test]
fn a_rough_out_comes_out_the_same_undoes_and_keeps_its_entrances_tubes() {
    let (dir, mut e) = plateau();
    let before = e.cave_networks();
    let op = rough(
        4,
        0.5,
        json!([{"id":"hall","shape":"hall","at":[1200,40,900],"size":[72,40,160]}]),
        json!([{"from":"e1","to":"hall"}]),
    );
    dig(&mut e, op.clone());
    let made = e.package.lands["main"].caves.get("den").cloned();
    assert_eq!(e.cave_networks()[0]["roughed"], true);
    e.undo();
    assert_eq!(e.cave_networks(), before);
    dig(&mut e, op.clone());
    assert_eq!(e.package.lands["main"].caves.get("den").cloned(), made);
    e.save().unwrap();
    let again = Editing::open(dir.path(), None).unwrap();
    assert_eq!(again.package.lands["main"].caves.get("den").cloned(), made);
    // the tube it shortens stays open, as the rough-out's air may run through it
    dig(&mut e, json!({"op":"caveSet","id":"e1","fields":{"length":32}}));
    let floor = e.cave_networks()[0]["entrances"][0]["mouth"][1].as_f64().unwrap();
    assert!(air(&e, [840., floor + 4., 800.]));
}

#[test]
fn a_rough_out_that_cant_be_made_changes_nothing() {
    let (_dir, mut e) = plateau();
    let other = json!({"op":"caveEntrance","net":"other","id":"e2","at":[800.,1000.],"yaw":90,"length":64});
    dig(&mut e, other);
    let before = e.cave_networks();
    let room = json!({"id":"a","at":[1200,40,800],"size":[60,24,40]});
    let with = |key: &str, v: Value| {
        let mut r = room.clone();
        r[key] = v;
        json!([r])
    };
    let none = || json!([]);
    for (op, why) in [
        (rough(1, 0.3, none(), none()), "caverns or connections"),
        (rough(1, 2., json!([room]), none()), "density"),
        (rough(1, 0.3, with("size", json!([8, 24, 40])), none()), "size"),
        (rough(1, 0.3, with("shape", json!("cube")), none()), "shape"),
        (rough(1, 0.3, with("id", json!("e1")), none()), "id of its own"),
        (rough(1, 0.3, with("tall", json!(4)), none()), "tall"),
        (rough(1, 0.3, json!([room, room]), none()), "id of its own"),
        (
            rough(1, 0.3, json!([room]), json!([{"from":"a","to":"e2"}])),
            "not e2",
        ),
        (
            rough(1, 0.3, json!([room]), json!([{"from":"a","to":"a"}])),
            "to itself",
        ),
        // over the other network's entrance
        (
            rough(1, 0.3, with("at", json!([850, 8, 1000])), none()),
            "too close to cave other",
        ),
    ] {
        let err = e.cave_op(&op).unwrap_err();
        assert!(err.contains(why), "{err}");
        assert_eq!(e.cave_networks(), before);
    }
}

const FROM: Point = [0., -60., 0.];
fn under(ground: impl Fn(f64) -> f64, tall: f64) -> impl Fn(Point) -> bool {
    move |[x, y, _]| y <= ground(x) - 4. - tall
}
fn grades(points: &[Point]) -> Vec<f64> {
    points
        .windows(2)
        .map(|p| (p[1][1] - p[0][1]).abs() / (p[1][0] - p[0][0]).hypot(p[1][2] - p[0][2]))
        .collect()
}

#[test]
fn a_passage_is_routed_under_the_ground_and_round_whats_in_its_way() {
    let level = under(|_| 0., 16.);
    let way = route(FROM, [400., -60., 0.], Style::Winding, &level).unwrap();
    assert!(way.length < 408.);
    assert_eq!(
        (way.points[0], way.points[way.points.len() - 1]),
        (FROM, [400., -60., 0.])
    );
    // under a valley 60 ft deep
    let valley = under(|x| if x > 160. && x < 240. { -60. } else { 0. }, 16.);
    let way = route([0., -40., 0.], [400., -40., 0.], Style::Winding, &valley).unwrap();
    assert!(way.points[1..way.points.len() - 1].iter().all(|p| valley(*p)));
    // through the gap in a wall, or not at all
    let wall = |gap: bool| move |[x, _, z]: Point| x <= 180. || x >= 220. || gap && z > 120. && z < 160.;
    let way = route(FROM, [400., -60., 0.], Style::Winding, wall(true)).unwrap();
    assert!(way.points.iter().any(|p| p[2] > 120.));
    assert!(route(FROM, [400., -60., 0.], Style::Winding, wall(false)).is_none());
}

#[test]
fn a_passage_climbs_no_steeper_than_its_style() {
    for style in Style::ALL {
        let way = route([0., -140., 0.], [120., -40., 40.], style, |_| true).unwrap();
        let steps = grades(&way.points);
        let most = |g: &[f64]| g.iter().copied().fold(0., f64::max);
        assert!(
            most(&steps[1..steps.len() - 1]) <= style.grade() + 1e-9,
            "{style:?}"
        );
        let spots = line(&way.points, style, 2);
        let at: Vec<Point> = spots.iter().map(|s| s.at).collect();
        assert!(most(&grades(&at)) <= style.grade() * 1.25, "{style:?}");
        let sizes = size(style);
        for s in &spots {
            assert!((sizes.width[0]..=sizes.width[1]).contains(&s.width), "{style:?}");
            assert!(
                (sizes.height[0]..=sizes.height[1]).contains(&s.height),
                "{style:?}"
            );
        }
    }
}

#[test]
fn a_hewn_passage_bends_so_no_sight_line_runs_far_and_its_dead_ends_are_square() {
    let way = route([0.; 3], [0., 24., 800.], Style::Hewn, |_| true).unwrap();
    let spots = line(&way.points, Style::Hewn, 2);
    let walls = pieces(&spots, 2);
    // standing mid-passage, 3 ft off the walls
    let inside = |x: f64, z: f64| {
        walls.iter().any(|p| {
            let Shape::Box([hx, _, hz]) = p.shape else {
                panic!("square-cut")
            };
            let (dx, dz) = (x - p.at[0], z - p.at[2]);
            let (s, c) = p.yaw.sin_cos();
            (dx * c - dz * s).abs() <= hx - 3. && (dx * s + dz * c).abs() <= hz + 2.
        })
    };
    let mut farthest = 0f64;
    for n in (30..walls.len() - 30).step_by(10) {
        for a in (0..360).step_by(5) {
            let (s, c) = f64::from(a).to_radians().sin_cos();
            let mut r = 0.;
            while r < 800. && inside(walls[n].at[0] + s * r, walls[n].at[2] + c * r) {
                r += 4.;
            }
            farthest = farthest.max(r);
        }
    }
    assert!(farthest < 200., "{farthest}");
    let shoots = offshoots(&spots, 1., 2, Style::Hewn);
    assert!(!shoots.is_empty());
    assert!(shoots.iter().flatten().all(|s| s.square && s.pitch == 0.));
    assert!(offshoots(&spots, 0., 2, Style::Hewn).is_empty());
}

fn cavern(shape: &str, at: Point, yaw: f64) -> Cavern {
    let size = KINDS.iter().find(|k| k.name == shape).unwrap().size;
    serde_json::from_value(json!({"id":"c","shape":shape,"at":at,"size":size,"yaw":yaw})).unwrap()
}

#[test]
fn caverns_carve_inside_their_footprints() {
    for kind in KINDS {
        let c = cavern(kind.name, [100., -50., 200.], 30.);
        let footprint = c.footprint();
        assert!(footprint.len() > 8, "{}", kind.name);
        let (air, _) = c.carve(2, &[]);
        assert!(!air.is_empty());
        let reach = kind.size.iter().copied().fold(0., f64::max) * 0.2;
        for Piece { at, .. } in air {
            let p = [at[0], at[2]];
            assert!(
                inside(&footprint, p) || edge_distance(&footprint, p) < reach.max(16.),
                "{}",
                kind.name
            );
        }
        for stub in c.stubs() {
            assert!(c.carve(2, &[stub.id]).0.len() > c.carve(2, &[]).0.len());
        }
    }
}

#[test]
fn caverns_floors_rise_in_steps_a_character_can_walk() {
    let funnel = cavern("funnel", [0., -40., 0.], 0.);
    let floors: Vec<f64> = (0..10)
        .map(|k| funnel.floor_at([f64::from(k) * 8., 0.]))
        .collect();
    assert_eq!(floors[0], -40.);
    assert!(
        floors.windows(2).all(|f| (0. ..=4.).contains(&(f[1] - f[0]))),
        "{floors:?}"
    );
    let mut split = cavern("split", [0.; 3], 0.);
    assert_eq!(
        [[-40., 20.], [0., 0.], [30., 20.]].map(|p| split.floor_at(p)),
        [0., 8., 16.]
    );
    split.mirror = true;
    assert_eq!(split.floor_at([-30., 20.]), 16.);
    let (_, pillars) = cavern("pillared", [0.; 3], 0.).carve(3, &[]);
    assert!(pillars.len() > 3);
    assert!(pillars.iter().all(|p| p.at[0].hypot(p.at[2]) > 10.));
}

#[test]
fn a_polygons_inside_edge_and_crossings() {
    let square = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
    assert!(inside(&square, [5., 5.]) && !inside(&square, [15., 5.]));
    assert_eq!(edge_distance(&square, [5., 2.]), 2.);
    assert_eq!(ray_to_edge(&square, [5., 5.], [1., 0.]), 5.);
    assert_eq!(ray_to_edge(&square, [20., 5.], [1., 0.]), 0.);
}

#[test]
fn a_connection_with_no_way_is_left_out() {
    let asked = Description {
        net: "den".into(),
        seed: 1,
        density: 0.3,
        caverns: [[0., -80., 0.], [300., -70., 100.]]
            .iter()
            .zip(["a", "b"])
            .map(|(at, id)| Cavern {
                id: id.into(),
                ..cavern("dome", *at, 0.)
            })
            .collect(),
        connections: vec![Connection {
            from: "a".into(),
            to: "b".into(),
            style: Style::Winding,
        }],
    };
    // no ground between them to go through
    let made = asked
        .carve(|_| None, |x, _| (x <= 140. || x >= 180.).then_some(1000.), &[])
        .unwrap();
    assert!(!made.passages[0].passage.found);
    assert_eq!(made.air.len(), made.passages_from);
    let made = asked.carve(|_| None, |_, _| Some(1000.), &[]).unwrap();
    assert!(made.passages[0].passage.found && made.air.len() > made.passages_from);
    // another network in the way
    let wall = [[140., -1000., -5000., 180., 1000., 5000.]];
    let made = asked.carve(|_| None, |_, _| Some(1000.), &wall).unwrap();
    assert!(!made.passages[0].passage.found);
}

#[test]
fn a_draft_planned_on_another_thread_carves_the_same_as_at_once() {
    use crate::cave_ops_tests::{entrance, hill};
    let op = json!({"op":"caveRoughOut","net":"den","seed":3,"density":0.5,
        "caverns":[{"id":"c1","shape":"dome","at":[960,4,880],"size":[40,20,40]}],
        "connections":[{"from":"e1","to":"c1"}]});
    let (_dir, mut at_once) = hill();
    dig(&mut at_once, entrance("den", "e1", 800.));
    let said = dig(&mut at_once, op.clone());

    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let mut fields = op.as_object().unwrap().clone();
    fields.remove("op");
    let asked: crate::cave_rough::Description = serde_json::from_value(json!(fields)).unwrap();
    let plan = e.plan_rough(&asked).unwrap();
    let made = std::thread::spawn(plan).join().unwrap().unwrap();
    let way = &made.passages[0];
    assert!(way.passage.found && way.lines.len() >= 3, "{way:?}");
    assert_eq!(e.carve_rough("den", made).unwrap(), said);
    e.end_stroke();
    let air = |e: &crate::Editing| e.package.lands["main"].caves.get("den").unwrap().voxels.clone();
    assert_eq!(air(&e), air(&at_once));
    assert!(
        e.plan_rough(&crate::cave_rough::Description {
            caverns: vec![],
            ..asked
        })
        .is_err(),
        "c1's gone"
    );
}

#[test]
fn a_cavern_is_drawn_round_and_says_when_its_roof_is_too_near_the_ground() {
    let mut c: crate::cave_caverns::Cavern =
        serde_json::from_value(json!({"id":"c1","at":[0,0,0],"size":[64,32,48]})).unwrap();
    let ground = |h: f64| move |_: f64, _: f64| Some(h);
    for kind in &crate::cave_caverns::KINDS {
        (c.shape, c.size) = (kind.name.into(), kind.size);
        assert!(c.lines().len() >= 6, "{}", kind.name);
        assert_eq!(c.problem(ground(kind.size[1] * 1.5 + 8.)), None, "{}", kind.name);
        assert!(
            c.problem(ground(kind.size[1] / 2.))
                .unwrap()
                .contains("under the ground")
        );
    }
    let plain = c.lines().len();
    c.mirror = true;
    assert_eq!(c.lines().len(), plain + 1);
    assert!(c.problem(|_, _| None).unwrap().contains("no ground"));
}
