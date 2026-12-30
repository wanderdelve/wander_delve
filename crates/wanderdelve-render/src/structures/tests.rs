use serde_json::{Value, json};
use wanderdelve_ground::Structure;

use super::faces::Faces;
use super::place;
use crate::slabs::mesh::{SlabVertex, V3, cross, dot, sub};

/// A structure built with no objects' definitions to hand.
fn build(s: &Structure) -> Faces {
    super::build(s, &|_| None)
}

fn plan(key: &str) -> Structure {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/structures.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    crate::structures::themes::stock_worn(serde_json::from_value(file["structures"][key].clone()).unwrap())
}

fn corners(v: &[SlabVertex]) -> impl Iterator<Item = [V3; 3]> + '_ {
    v.as_chunks::<3>()
        .0
        .iter()
        .map(|t| [0, 1, 2].map(|i| t[i].at.map(f64::from)))
}

/// The surfaces of the triangles the segment from `a` to `b` passes through.
/// The solid surfaces the line from a to b passes through, leaving out see-through marks and glass.
fn hits(faces: &Faces, a: V3, b: V3) -> Vec<Value> {
    all_hits(faces, a, b)
        .into_iter()
        .filter(|s| super::marks::mark_key(s).is_none())
        .collect()
}

/// Every surface the line from a to b passes through.
fn all_hits(faces: &Faces, a: V3, b: V3) -> Vec<Value> {
    let d = sub(b, a);
    let mut out = Vec::new();
    for part in &faces.parts {
        for [p, q, r] in corners(&part.corners) {
            let (e1, e2) = (sub(q, p), sub(r, p));
            let h = cross(d, e2);
            let det = dot(e1, h);
            if det.abs() < 1e-12 {
                continue;
            }
            let s = sub(a, p);
            let u = dot(s, h) / det;
            let qv = cross(s, e1);
            let v = dot(d, qv) / det;
            let t = dot(e2, qv) / det;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t) {
                out.push(part.surface.clone());
            }
        }
    }
    out
}

#[test]
fn a_wall_is_solid_but_for_its_openings() {
    let faces = build(&plan("cottage"));
    // The north wall's window, 12 to 16 ft along and 4 to 10 ft up.
    assert!(hits(&faces, [14.0, 7.0, -2.0], [14.0, 7.0, 2.0]).is_empty());
    assert_eq!(hits(&faces, [14.3, 2.1, -2.0], [14.3, 2.1, 2.0]).len(), 2);
    assert_eq!(hits(&faces, [6.3, 7.1, -2.0], [6.3, 7.1, 2.0]).len(), 2);
    // The south wall's doorway, 12 to 20 ft along from its east end, 11 ft high.
    assert!(hits(&faces, [16.0, 5.0, 22.0], [16.0, 5.0, 26.0]).is_empty());
    // Over its head's frame and under the beam along the wall's top.
    assert_eq!(hits(&faces, [16.3, 11.8, 22.0], [16.3, 11.8, 24.6]).len(), 2);
}

#[test]
fn a_walls_sides_wear_the_outside_and_the_inside_walls() {
    let faces = build(&plan("cottage"));
    // From outside the east wall in: its outside face, then its inside one.
    let surfaces = hits(&faces, [34.0, 6.1, 12.3], [30.0, 6.1, 12.3]);
    assert_eq!(surfaces.len(), 2);
    let cottage = super::themes::stock_theme("cottage");
    assert!(surfaces.contains(&cottage.walls.outside));
    assert!(surfaces.contains(&cottage.walls.inside));
}

#[test]
fn walls_meeting_at_a_corner_are_mitred() {
    // Plain, so no trim covers its corners.
    let mut cottage = plan("cottage");
    cottage.theme = "plain".into();
    let faces = build(&cottage);
    let all: Vec<V3> = faces
        .parts
        .iter()
        .flat_map(|p| corners(&p.corners).flatten())
        .collect();
    let has = |x: f64, z: f64| {
        all.iter()
            .any(|p| (p[0] - x).abs() < 1e-4 && (p[2] - z).abs() < 1e-4)
    };
    // The cottage's walls are a foot thick: the corner at 0, 0 meets out at -0.5, -0.5 and in at
    // 0.5, 0.5, with no end drawn across either wall there.
    assert!(has(-0.5, -0.5) && has(0.5, 0.5));
    assert!(hits(&faces, [-0.25, 6.1, -2.0], [-0.25, 6.1, 0.25]).len() == 1);
}

#[test]
fn floors_leave_their_holes_and_drops_open() {
    let cottage = build(&plan("cottage"));
    // The loft's drop, 2 to 6 ft each way.
    assert!(hits(&cottage, [4.0, 16.0, 4.0], [4.0, 12.0, 4.0]).is_empty());
    assert_eq!(hits(&cottage, [10.3, 16.0, 9.1], [10.3, 12.0, 9.1]).len(), 2);
    let courtyard = build(&plan("courtyard"));
    assert!(hits(&courtyard, [15.0, 1.0, 15.0], [15.0, -2.0, 15.0]).is_empty());
    assert_eq!(hits(&courtyard, [5.3, 1.0, 7.1], [5.3, -2.0, 7.1]).len(), 2);
}

#[test]
fn a_flat_roof_is_a_slab_grown_by_its_overhang() {
    let s: Structure = crate::structures::themes::stock_worn(serde_json::from_value(json!({
        "theme": "brick",
        "floors": [{"id": "g", "y": 0, "height": 10, "areas": [[[0, 0], [10, 0], [10, 10], [0, 10]]]}],
        "roofs": [{"outline": [[0, 0], [10, 0], [10, 10], [0, 10]], "y": 10, "style": "flat", "overhang": 1}]
    }))
    .unwrap());
    let faces = build(&s);
    let roof = hits(&faces, [10.5, 12.0, 5.0], [10.5, 9.0, 5.0]);
    assert_eq!(roof, vec![json!("clayTiles"), json!("clayTiles")]);
}

#[test]
fn every_triangle_faces_out_of_a_closed_wall() {
    let faces = build(&plan("cottage"));
    for part in &faces.parts {
        for (t, [p, q, r]) in corners(&part.corners).enumerate() {
            let n = cross(sub(q, p), sub(r, p));
            let given = part.corners[t * 3].normal.map(f64::from);
            assert!(dot(n, given) > 0.0, "wound as its normal");
        }
    }
    assert!(faces.triangles() > 100);
}

#[test]
fn a_placement_turns_its_structure_about_its_anchor() {
    let faces = build(&plan("cottage"));
    let mut out = Vec::new();
    place(
        &faces.parts[0],
        [100.0, 10.0, 200.0],
        90.0,
        3,
        2.0,
        None,
        &mut out,
    );
    let (from, to) = (&faces.parts[0].corners[0], &out[0]);
    assert!((to.at[0] - (100.0 - from.at[2])).abs() < 1e-3);
    assert!((to.at[1] - (10.0 + from.at[1])).abs() < 1e-3);
    assert!((to.at[2] - (200.0 + from.at[0])).abs() < 1e-3);
    assert_eq!(to.layer, 3);
    assert!((to.uv[0] - from.uv[0] / 2.0).abs() < 1e-6);
}

#[test]
fn a_gable_roof_slopes_to_its_ridge_over_its_overhang_with_end_walls() {
    let faces = build(&plan("cottage"));
    let thatch = json!("thatch");
    // Over the middle, and over the 2 ft overhang: its top and its underside.
    assert_eq!(
        hits(&faces, [20.3, 40.0, 12.1], [20.3, 22.5, 12.1]),
        vec![thatch.clone(), thatch.clone()]
    );
    assert_eq!(
        hits(&faces, [20.3, 40.0, -1.4], [20.3, 10.0, -1.4]),
        vec![thatch.clone(), thatch]
    );
    // Its underside rises 40° from the eaves at 13 ft: at 5 ft in, it's over 17 ft.
    let low = hits(&faces, [20.3, 17.0, 5.0], [20.3, 17.6, 5.0]);
    assert_eq!(low.len(), 1, "the underside, crossed going up");
    // The end walls fill the gables, but not past the roof.
    assert_eq!(
        hits(&faces, [-3.0, 18.1, 12.3], [3.0, 18.1, 12.3]),
        vec![json!("plaster"), json!("plaster")]
    );
    assert!(hits(&faces, [-3.0, 18.1, 1.3], [3.0, 18.1, 1.3]).is_empty());
}

#[test]
fn a_roof_wears_its_own_surface_over_its_themes() {
    let mut plan = plan("cottage");
    plan.roofs[0].surface = Some(json!("slateTiles"));
    let faces = build(&plan);
    assert_eq!(
        hits(&faces, [20.3, 40.0, 12.1], [20.3, 22.5, 12.1]),
        vec![json!("slateTiles"), json!("slateTiles")]
    );
}

#[test]
fn stairs_climb_to_the_floor_over_through_its_stairwell() {
    let faces = build(&plan("cottage"));
    // The stairwell's open over the flight, 11 to 15 ft across and 4 to 20 ft along.
    assert!(hits(&faces, [13.3, 16.0, 10.1], [13.3, 11.0, 10.1]).is_empty());
    // A step's tread 9.9 ft up its 16 ft run is 15/23 of the way to the loft's 14 ft.
    let tread = 14.0 * 15.0 / 23.0;
    assert_eq!(
        hits(&faces, [13.3, tread + 0.05, 10.1], [13.3, tread - 0.05, 10.1]),
        vec![json!("woodgrain")]
    );
    // Beside the stairwell, the loft's floor.
    assert_eq!(
        hits(&faces, [9.3, 14.5, 10.1], [9.3, 13.5, 10.1]),
        vec![json!("floorboards")]
    );
}

#[test]
fn a_ramp_slopes_from_floor_to_floor() {
    let faces = build(&plan("ramped"));
    // Halfway up its run from 5 to 20 ft, it's 2.5 ft up, in stone.
    assert_eq!(
        hits(&faces, [12.5, 2.6, 5.3], [12.5, 2.4, 5.3]),
        vec![json!("stone")]
    );
}

#[test]
fn a_switchbacks_landing_and_a_spirals_steps_are_slabs() {
    for key in ["switchback", "spiral"] {
        let with = build(&plan(key));
        let mut bare = plan(key);
        bare.connections.clear();
        let without = build(&bare);
        assert!(
            with.triangles() > without.triangles() + 50,
            "{key}: {} against {}",
            with.triangles(),
            without.triangles()
        );
    }
    // The switchback's landing, at half the rise, by its landing point.
    let faces = build(&plan("switchback"));
    assert_eq!(
        hits(&faces, [15.3, 7.05, 3.1], [15.3, 6.95, 3.1]),
        vec![json!("woodgrain")]
    );
}

#[test]
fn a_rail_wall_is_a_bar_on_posts() {
    let faces = build(&plan("courtyard"));
    let wood = json!("woodgrain");
    // Its bar, 2.75 to 3 ft up, all along it; its posts no more than 4 ft apart, at 0, 3.75, ...
    assert_eq!(
        hits(&faces, [-2.0, 2.9, 16.9], [2.0, 2.9, 16.9]),
        vec![wood.clone(), wood.clone()]
    );
    assert!(hits(&faces, [-2.0, 1.5, 16.9], [2.0, 1.5, 16.9]).is_empty());
    assert_eq!(
        hits(&faces, [-2.0, 1.5, 15.05], [2.0, 1.5, 15.05]),
        vec![wood.clone(), wood]
    );
}

#[test]
fn a_balconys_open_sides_have_its_rail_or_parapet() {
    let faces = build(&plan("balconied"));
    // The south balcony's rail, round its far edge at z 26, its top at 14 ft.
    assert_eq!(hits(&faces, [10.3, 13.9, 24.0], [10.3, 13.9, 28.0]).len(), 2);
    // The east one's parapet, in the outside walls, all the way up.
    assert_eq!(
        hits(&faces, [24.0, 12.0, 10.3], [28.0, 12.0, 10.3]),
        vec![json!("plaster"), json!("plaster")]
    );
    // Neither runs along the wall it's against.
    assert!(hits(&faces, [20.6, 12.0, 10.3], [21.5, 12.0, 10.3]).is_empty());
}

#[test]
fn a_railed_flight_has_rails_up_its_sides() {
    let mut with = plan("switchback");
    let without = {
        let mut p = with.clone();
        p.connections[0].rail = false;
        build(&p).triangles()
    };
    with.connections[0].rail = true;
    assert!(build(&with).triangles() > without + 24);
}

/// A structure's footings at (100, 10, 200) unturned, over ground `ground(x, z)` in its own feet.
fn footings_over(s: &Structure, ground: impl Fn(f64, f64) -> f64) -> Faces {
    super::footings(s, [100.0, 10.0, 200.0], 0.0, &|x, z| {
        Some(10.0 + ground(x - 100.0, z - 200.0))
    })
}

#[test]
fn on_a_slope_a_foundation_reaches_down_past_the_lowest_ground() {
    let cottage = plan("cottage");
    // Falling a foot in four to the south: 6.125 ft down at the foundation's outer face.
    let faces = footings_over(&cottage, |_, z| -z / 4.0);
    let stone = json!("stoneBlocks");
    assert_eq!(
        hits(&faces, [16.3, -9.9, 26.0], [16.3, -9.9, 22.0]),
        vec![stone.clone(), stone]
    );
    assert!(hits(&faces, [16.3, -10.3, 26.0], [16.3, -10.3, 22.0]).is_empty());
}

#[test]
fn on_level_ground_a_foundation_isnt_drawn_and_under_ground_a_kerb_holds_it_back() {
    let cottage = plan("cottage");
    assert_eq!(footings_over(&cottage, |_, _| 0.0).triangles(), 0);
    // With the ground 2 ft over the floor, a kerb round its edge up to it.
    let kerb = footings_over(&cottage, |_, _| 2.0);
    assert_eq!(hits(&kerb, [16.3, 1.0, 1.0], [16.3, 1.0, -1.0]).len(), 2);
    assert!(hits(&kerb, [16.3, 2.5, 1.0], [16.3, 2.5, -1.0]).is_empty());
}

#[test]
fn a_plinth_steps_down_from_each_doorway() {
    let mut cottage = plan("cottage");
    cottage.plinth = Some(Default::default());
    let faces = footings_over(&cottage, |_, z| -z / 4.0);
    // Its band, a foot past the walls, level with the floor; and its steps down from the doorway
    // in the south wall, the first 0.75 ft down and 2.2 ft out.
    assert_eq!(hits(&faces, [5.3, 0.5, -0.5], [5.3, -0.5, -0.5]).len(), 1);
    assert_eq!(hits(&faces, [16.3, -0.5, 26.0], [16.3, -1.0, 26.0]).len(), 1);
}

#[test]
fn a_foundation_keeps_out_of_a_cellar_and_its_doorway() {
    for plinth in [false, true] {
        let square = json!([[[0, 0], [24, 0], [24, 24], [0, 24]]]);
        let door = json!([{"kind": "doorway", "along": 12, "width": 6, "height": 8}]);
        let mut house: Structure = serde_json::from_value(json!({
            "id": "house", "version": 1, "name": "House", "foundation": "solid", "floors": [
            {"id": "cellar", "y": -12, "height": 11, "areas": square,
                "walls": [{"from": [24, 0], "to": [24, 24], "openings": door}]},
            {"id": "ground", "y": 0, "height": 10, "areas": square, "walls": []}]}))
        .unwrap();
        house.plinth = plinth.then(Default::default);
        // Falling a foot in two to the east, the foundation reaches under the cellar's floor.
        let faces = footings_over(&house, |x, _| -x / 2.0);
        // Two faces each for the foundation and the plinth.
        let both = if plinth { 4 } else { 2 };
        let across = |y: f64, z: f64| hits(&faces, [20.0, y, z], [28.0, y, z]).len();
        assert_eq!(across(-8.0, 15.3), 0, "through the doorway");
        assert_eq!(across(-8.0, 6.3), both, "beside it");
        assert_eq!(across(-3.0, 15.3), both, "over it");
        assert_eq!(across(-14.0, 15.3), both, "under it");
        assert!(
            hits(&faces, [20.0, -8.0, 6.3], [23.9, -8.0, 6.3]).is_empty(),
            "in the cellar"
        );
    }
}

#[test]
fn a_structure_on_stilts_stands_on_posts_into_the_ground() {
    let stilted = plan("stilted");
    let faces = footings_over(&stilted, |_, _| 0.0);
    // Its floor's underside is 7 ft up; its posts reach 4 ft into the ground, every 8 ft.
    assert_eq!(hits(&faces, [8.3, 3.0, -2.0], [8.3, 3.0, 2.0]).len(), 2);
    assert_eq!(hits(&faces, [8.3, -3.9, -2.0], [8.3, -3.9, 2.0]).len(), 2);
    assert!(hits(&faces, [8.3, -4.1, -2.0], [8.3, -4.1, 2.0]).is_empty());
    assert!(hits(&faces, [4.3, 3.0, -2.0], [4.3, 3.0, 2.0]).is_empty());
}

/// The cottage with its north window and south doorway in the styles given.
fn styled(window: &str, door: &str) -> Structure {
    let mut s = plan("cottage");
    s.floors[0].walls[0].openings[0].style = window.into();
    s.floors[0].walls[2].openings[0].style = door.into();
    s
}

#[test]
fn arched_heads_curve_over_their_openings() {
    use super::pieces::head_curve;
    let round = head_curve("round", 0.0, 4.0, 10.0, 10.0).unwrap();
    assert_eq!(round.spring, 8.0);
    assert_eq!(round.points[round.crown], [2.0, 10.0]);
    assert_eq!(round.points[0], [0.0, 8.0]);
    let pointed = head_curve("pointed", 0.0, 4.0, 10.0, 10.0).unwrap();
    let crown = pointed.points[pointed.crown];
    assert!((crown[0] - 2.0).abs() < 1e-9 && (crown[1] - 10.0).abs() < 1e-9);
    assert!((pointed.spring - (10.0 - 2.0 * 3f64.sqrt())).abs() < 1e-9);
    assert!(head_curve("flat", 0.0, 4.0, 10.0, 10.0).is_none());
    // The wall fills a round-headed doorway's corners: 11 ft high, 8 wide, springing at 7 ft.
    let faces = build(&styled("plain", "round-arch"));
    assert_eq!(hits(&faces, [19.7, 10.5, 22.0], [19.7, 10.5, 24.6]).len(), 2);
    assert!(hits(&faces, [16.3, 10.5, 22.0], [16.3, 10.5, 24.6]).is_empty());
}

#[test]
fn a_framed_opening_is_lined_but_left_open() {
    let bare = build(&styled("plain", "plain"));
    let framed = build(&styled("frame", "frame"));
    assert!(framed.triangles() > bare.triangles());
    // The window's frame lines its sides a little way in; its middle's open.
    assert!(hits(&bare, [12.02, 7.1, -2.0], [12.02, 7.1, 2.0]).is_empty());
    assert!(!hits(&framed, [12.02, 7.1, -2.0], [12.02, 7.1, 2.0]).is_empty());
    assert!(hits(&framed, [14.3, 7.1, -2.0], [14.3, 7.1, 2.0]).is_empty());
}

#[test]
fn a_windows_style_sets_mullions_lattices_or_shutters_in_it() {
    // A 4 ft window has two lights, a mullion between them at its middle, 14 ft along.
    let mullioned = build(&styled("mullioned", "plain"));
    assert!(!hits(&mullioned, [14.05, 7.1, -2.0], [14.05, 7.1, 2.0]).is_empty());
    let latticed = build(&styled("latticed", "plain"));
    assert!(latticed.triangles() > build(&styled("frame", "plain")).triangles() + 100);
    // Shutters open flat on its outside either side.
    let shuttered = build(&styled("shuttered", "plain"));
    let framed = build(&styled("frame", "plain"));
    assert!(hits(&framed, [10.3, 7.1, -0.62], [10.3, 7.1, -0.75]).is_empty());
    assert!(!hits(&shuttered, [10.3, 7.1, -0.62], [10.3, 7.1, -0.75]).is_empty());
}

#[test]
fn a_raised_portcullis_hangs_in_its_doorway() {
    let faces = build(&styled("plain", "portcullis"));
    let iron = json!("ironPlate");
    // Its foot's 1.5 ft under the doorway's 11 ft head.
    assert!(hits(&faces, [16.0, 10.0, 22.0], [16.0, 10.0, 24.6]).contains(&iron));
    assert!(hits(&faces, [16.3, 5.1, 22.0], [16.3, 5.1, 24.6]).is_empty());
}

#[test]
fn a_doors_leaves_hang_where_its_floor_writes_them() {
    let mut s = styled("plain", "planked");
    s.floors[0].doors = vec![
        serde_json::from_value(json!({
            "type": "door", "at": [16, 24], "yaw": 0, "footprint": {"rect": [8, 0.2]}, "opening": [2, 0]
        }))
        .unwrap(),
    ];
    let faces = build(&s);
    // The leaf wears the theme's trim a shade lighter than its frame.
    let wood = super::openings::leaf_of(&json!("woodgrain"));
    assert_eq!(wood, json!({"preset": "woodgrain", "color": "#9f8062"}));
    assert_eq!(
        hits(&faces, [16.3, 5.1, 22.0], [16.3, 5.1, 24.6]),
        vec![wood.clone(), wood]
    );
}

#[test]
fn a_themes_trim_dresses_its_walls() {
    let faces = build(&plan("cottage"));
    let (wood, stone) = (json!("woodgrain"), json!("stone"));
    // A post up the corner at 0, 0, standing out past both faces.
    assert!(hits(&faces, [-0.6, 6.1, -2.0], [-0.6, 6.1, 0.3]).contains(&wood));
    // A beam along the top of the east wall's outside, and a base course along its foot.
    assert!(hits(&faces, [33.0, 12.6, 12.3], [32.0, 12.6, 12.3]).contains(&wood));
    assert!(hits(&faces, [33.0, 1.0, 12.3], [32.0, 1.0, 12.3]).contains(&stone));
    assert!(hits(&faces, [33.0, 6.1, 12.3], [32.0, 6.1, 12.3]).len() == 1);
    // A sill under the north window, standing out on both sides.
    assert!(hits(&faces, [14.3, 3.85, -2.0], [14.3, 3.85, 2.0]).contains(&wood));
    // A baseboard inside, but none across the doorway.
    assert!(hits(&faces, [5.3, 0.3, 22.0], [5.3, 0.3, 23.5]).contains(&wood));
    assert!(hits(&faces, [16.3, 0.3, 22.0], [16.3, 0.3, 23.5]).is_empty());
    // Plain has no trim at all.
    let plain = build(&{
        let mut p = plan("cottage");
        p.theme = "plain".into();
        p
    });
    assert!(faces.triangles() > plain.triangles() + 100);
}

#[test]
fn a_ships_hull_is_planked_outside_and_in() {
    let mut carrack = plan("carrack");
    carrack.theme = "ship".into();
    let faces = build(&carrack);
    let ship = super::themes::stock_theme("ship");
    // Down through its middle: its deck, its hold's floor, then its keel's inside and outside.
    let down = hits(&faces, [0.3, 40.0, 0.2], [0.3, -40.0, 0.2]);
    assert!(down.contains(&ship.walls.outside) && down.contains(&ship.walls.inside));
    // Across it amidships, through both sides.
    let across = hits(&faces, [1.37, -2.13, -40.0], [1.37, -2.13, 40.0]);
    assert_eq!(across.iter().filter(|s| **s == ship.walls.outside).count(), 2);
    assert_eq!(across.iter().filter(|s| **s == ship.walls.inside).count(), 2);
    // A ship whose hull shape its looks haven't got is drawn without one.
    let mut odd = carrack.clone();
    odd.hull.as_mut().unwrap().shape = "nosuch".into();
    let odd = crate::structures::themes::stock_worn(odd);
    assert!(build(&odd).triangles() + 900 < faces.triangles());
}

#[test]
fn a_glazed_window_has_a_pane_of_its_styles_glass_facing_both_ways() {
    let mut s = styled("round-leaded", "plain");
    s.floors[0].walls[0].openings[0].glass = true;
    let faces = build(&s);
    let leaded = json!({"mark": "glass|leaded|0"});
    assert_eq!(
        all_hits(&faces, [14.3, 7.1, -2.0], [14.3, 7.1, 2.0]),
        vec![leaded.clone(), leaded]
    );
    let mut plain = styled("plain", "plain");
    plain.floors[0].walls[0].openings[0].glass = true;
    let clear = json!({"mark": "glass|clear|0"});
    assert!(all_hits(&build(&plain), [14.3, 7.1, -2.0], [14.3, 7.1, 2.0]).contains(&clear));
}

#[test]
fn a_translucent_window_has_a_milky_pane_that_can_shine_by_itself() {
    use super::ambient::shines;
    use super::marks::{look_pixels, pane_shine};
    let mut s = styled("round-leaded", "plain");
    s.floors[0].walls[0].openings[0].translucent = true;
    let pane = json!({"mark": "glass|leaded|1"});
    let through = |s: &Structure| all_hits(&build(s), [14.3, 7.1, -2.0], [14.3, 7.1, 2.0]);
    assert_eq!(through(&s), vec![pane.clone(), pane.clone()]);
    assert_eq!(pane_shine(&pane), Some([0.0; 3]), "only what comes through it");
    assert_eq!(pane_shine(&json!({"mark": "glass|leaded|0"})), None);
    assert_eq!(pane_shine(&json!({"mark": "wall|crack|1"})), None);
    for kind in ["clear", "leaded", "stained"] {
        let alphas = |look: u8| {
            let pixels = look_pixels(&format!("glass|{kind}|{look}")).unwrap();
            pixels.rgba.chunks(4).map(|p| p[3]).collect::<Vec<u8>>()
        };
        assert!(alphas(1).iter().all(|&a| a == 255), "{kind} is seen through");
        assert!(alphas(0).iter().any(|&a| a < 255), "{kind}");
    }
    assert!(shines(&s).is_empty());

    s.floors[0].walls[0].openings[0].shines = Some("#ff0000".into());
    assert_eq!(pane_shine(&through(&s)[0]), Some([1.0, 0.0, 0.0]));
    let lights = shines(&s);
    assert_eq!(
        lights.len(),
        1,
        "inside, and not out where there's no floor: {lights:?}"
    );
    assert_eq!(lights[0].color, "#ff0000");
    assert!((lights[0].point[2].abs() - 1.0).abs() < 1e-6, "{lights:?}");
}

/// A plain box with a dungeon room in its west half, a wall between.
fn roomed() -> Structure {
    crate::structures::themes::stock_worn(
        serde_json::from_value(json!({
            "id": "box", "theme": "plain", "floors": [
                {"id": "ground", "y": 0, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]],
                 "rooms": [{"outline": [[0, 0], [10, 0], [10, 16], [0, 16]], "theme": "dungeon"}],
                 "walls": [{"from": [10, 0], "to": [10, 16]}]}
            ]
        }))
        .unwrap(),
    )
}

#[test]
fn a_room_with_a_theme_wears_its_floor_and_walls() {
    use super::themes::stock_theme;
    let (plain, dungeon) = (stock_theme("plain"), stock_theme("dungeon"));
    let faces = build(&roomed());
    // Floors, down through each half.
    assert_eq!(
        hits(&faces, [5.3, 2.0, 8.1], [5.3, -2.0, 8.1]),
        vec![dungeon.floor.clone(); 2]
    );
    assert_eq!(
        hits(&faces, [15.3, 2.0, 8.1], [15.3, -2.0, 8.1]),
        vec![plain.floor.clone(); 2]
    );
    // The wall between: its west side the dungeon's inside walls, its east the plain's.
    assert_eq!(
        hits(&faces, [5.3, 5.1, 8.1], [10.0, 5.1, 8.1]),
        vec![dungeon.walls.inside.clone()]
    );
    assert_eq!(
        hits(&faces, [15.3, 5.1, 8.1], [10.0, 5.1, 8.1]),
        vec![plain.walls.inside.clone()]
    );
}

#[test]
fn a_walls_paint_covers_its_themes_walls() {
    let mut s = roomed();
    s.floors[0].walls[0].paint = serde_json::from_value(json!({"left": "marble"})).unwrap();
    let across = hits(&build(&s), [5.3, 5.1, 8.1], [15.3, 5.1, 8.1]);
    assert!(across.contains(&json!("marble")), "{across:?}");
}

#[test]
fn a_floors_light_fixtures_are_drawn_where_its_lights_are() {
    let mut s = roomed();
    s.floors[0].lights = serde_json::from_value(json!([
        {"kind": "chandelier", "at": [15, 8], "up": 9},
        {"kind": "sconce", "at": [10.5, 4], "up": 6, "yaw": 90},
        {"kind": "brazier", "at": [5, 4], "up": 0}
    ]))
    .unwrap();
    let faces = build(&s);
    let iron = json!("ironPlate");
    // The chandelier's ring, 1.6 ft round its chain at 9 ft, and the chain up to the ceiling.
    assert!(hits(&faces, [14.0, 9.2, 8.1], [14.0, 8.8, 8.1]).contains(&iron));
    assert!(hits(&faces, [14.9, 9.6, 8.03], [15.2, 9.6, 8.03]).contains(&iron));
    // The sconce's bracket out from the wall's east face, and the brazier's stand and bowl.
    assert!(hits(&faces, [10.6, 6.0, 3.9], [10.6, 6.0, 4.2]).contains(&iron));
    assert!(hits(&faces, [4.5, 1.0, 4.03], [5.5, 1.0, 4.03]).contains(&iron));
    assert!(hits(&faces, [4.3, 2.7, 3.0], [4.3, 2.7, 5.0]).contains(&iron));
}

#[test]
fn a_structures_corners_each_sit_on_a_light_face_a_rooms_floor_one_face() {
    let faces = build(&roomed());
    let corners: Vec<&crate::slabs::mesh::SlabVertex> = faces.parts.iter().flat_map(|p| &p.corners).collect();
    assert!(
        corners
            .iter()
            .all(|c| c.light > 0 && c.light as usize <= faces.lights.len())
    );
    // A light face's corners all lie on it, and their spots on its grid.
    for c in &corners {
        let f = &faces.lights[c.light as usize - 1];
        let d: [f64; 3] = std::array::from_fn(|k| f64::from(c.at[k]) - f.origin[k]);
        let off = d[0] * f.normal[0] + d[1] * f.normal[1] + d[2] * f.normal[2];
        assert!(off.abs() < 1e-3, "{c:?} is {off} off its face");
        let grid = f.face(0, &|p| p, &|w| w);
        assert!(
            c.spot[0] >= 0.0
                && c.spot[0] <= (grid.nu - 1) as f32
                && c.spot[1] >= 0.0
                && c.spot[1] <= (grid.nv - 1) as f32
        );
    }
    // Each half of the floor's top, a room's 10 by 16 ft, is one face, its spots 8 ft apart or a
    // little less: 3 by 3 of them.
    let tops: std::collections::HashSet<u32> = corners
        .iter()
        .filter(|c| c.normal[1] > 0.9 && c.at[1].abs() < 1e-3)
        .map(|c| c.light)
        .collect();
    assert!(!tops.is_empty());
    let widest = tops
        .iter()
        .map(|&l| faces.lights[l as usize - 1].face(0, &|p| p, &|w| w))
        .map(|f| (f.nu, f.nv))
        .max()
        .unwrap();
    assert_eq!(widest, (3, 3));
    assert!(tops.len() >= 2, "a face a room");
}

#[test]
fn a_cottages_floor_inside_is_out_of_the_day_and_its_roof_and_walls_outside_in_it() {
    let faces = build(&plan("cottage"));
    let corners: Vec<&SlabVertex> = faces.parts.iter().flat_map(|p| &p.corners).collect();
    // The ground floor's top, away from its doors and windows.
    let floor: Vec<_> = corners
        .iter()
        .filter(|c| {
            c.normal[1] > 0.9
                && c.at[1].abs() < 0.01
                && (8.0..24.0).contains(&c.at[0])
                && (6.0..18.0).contains(&c.at[2])
        })
        .collect();
    let all: Vec<_> = corners
        .iter()
        .filter(|c| c.normal[1] > 0.9 && c.at[1].abs() < 0.01)
        .map(|c| (c.at, c.day))
        .collect();
    assert!(!floor.is_empty(), "{all:?}");
    assert!(
        floor.iter().all(|c| c.day[0] < 0.5),
        "{:?}",
        floor.iter().map(|c| c.day).collect::<Vec<_>>()
    );
    assert!(
        floor.iter().all(|c| (c.day[1] - 0.35).abs() < 1e-6),
        "a dim room's sky share"
    );
    // The highest corners facing up are the roof's top, under the open sky.
    let top = corners.iter().map(|c| c.at[1]).fold(f32::MIN, f32::max);
    let roof: Vec<_> = corners
        .iter()
        .filter(|c| c.at[1] > top - 0.5 && c.normal[1] > 0.3)
        .collect();
    assert!(
        !roof.is_empty() && roof.iter().all(|c| c.day[0] == 1.0),
        "{:?}",
        roof.iter().map(|c| c.day).collect::<Vec<_>>()
    );
    // The wall along z = 0 faces out -z; its outside's in the day, a little shaded under the eaves.
    let outside: Vec<_> = corners
        .iter()
        .filter(|c| c.normal[2] < -0.9 && c.at[2] < 0.0 && (1.0..8.0).contains(&c.at[1]))
        .collect();
    let days: Vec<f32> = outside.iter().map(|c| c.day[0]).collect();
    assert!(!outside.is_empty() && days.iter().all(|&d| d > 0.5), "{days:?}");
}

#[test]
fn a_package_worlds_themes_and_their_opening_styles_come_from_its_looks() {
    use crate::structures::themes::{opening_style, style_in, theme_in};
    let mut looks = wanderdelve_ground::StructureLooks::default();
    looks.themes.insert(
        "stock-objects:keep".into(),
        json!({"id": "keep", "door": "stock-objects:arch", "window": "slit"}),
    );
    looks.themes.insert(
        "stock-objects:hall".into(),
        json!({"id": "hall", "door": "arch", "window": "slit"}),
    );
    looks.openings.insert(
        "stock-objects:arch".into(),
        json!({"id": "arch", "frame": "columns"}),
    );
    let looks: &'static _ = Box::leak(Box::new(looks));

    let keep = theme_in(Some(looks), "stock-objects:keep");
    assert_eq!(keep.id, "keep");
    assert!(
        std::ptr::eq(keep, theme_in(Some(looks), "stock-objects:keep")),
        "read once"
    );
    assert_eq!(
        theme_in(Some(looks), "keep").id,
        "plain",
        "not by bare id: it isn't the World's own"
    );
    assert_eq!(theme_in(None, "stone").id, "plain", "without looks, plain");

    let door = wanderdelve_ground::StructureOpening {
        kind: "doorway".into(),
        ..Default::default()
    };
    assert_eq!(opening_style(&door, keep).frame, "columns");
    let window = wanderdelve_ground::StructureOpening {
        kind: "window".into(),
        ..Default::default()
    };
    assert_eq!(
        opening_style(&window, keep).id,
        "plain",
        "a style its looks haven't got"
    );
    assert_eq!(style_in(None, "frame").id, "plain", "without looks, a plain gap");
    // A style a stock theme names bare is its own package's.
    let hall = theme_in(Some(looks), "stock-objects:hall");
    assert_eq!(hall.door, "stock-objects:arch");
    assert_eq!(opening_style(&door, hall).frame, "columns");
}

/// A hearth 5 ft wide and 4 ft tall, its firebox 3 ft each way and reaching `back` ft behind its
/// middle.
fn hearth(back: f64) -> std::sync::Arc<crate::objects::recipe::Recipe> {
    let turn = [0, 0, 0];
    let recipe = json!({
        "palette": [{"color": "#808080"}, {"color": "#2a2622", "param": true}],
        "pieces": [
            {"type": "box", "at": [0, 2, 0], "size": [5, 4, 1], "turn": turn, "color": 0},
            {"type": "box", "at": [0, 1.5, -back / 2.], "size": [3, 3, back], "turn": turn, "color": 1, "cut": true}]});
    serde_json::from_value::<crate::objects::recipe::Recipe>(recipe)
        .unwrap()
        .into()
}

/// A plain room 20 ft by 10 with a hearth against the inside of its north wall, 1 ft thick.
fn hearthed(back: f64, more: Value) -> (Structure, Faces) {
    let sq = [[0, 0], [20, 0], [20, 10], [0, 10]];
    let walls: Vec<Value> = (0..4)
        .map(|n| json!({"from": sq[n], "to": sq[(n + 1) % 4], "thickness": 1}))
        .collect();
    let mut object = json!({"type": "hearth", "at": [10, 1], "scale": 1});
    object
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let s = json!({"theme": "stock-objects:plain", "ground": "ground", "floors": [
        {"id": "ground", "y": 0, "height": 12, "areas": [sq], "walls": walls, "objects": [object]}]});
    let s = crate::structures::themes::stock_worn(serde_json::from_value(s).unwrap());
    let recipe = hearth(back);
    let faces = super::build(&s, &|kind| (kind == "hearth").then(|| recipe.clone()));
    (s, faces)
}

#[test]
fn a_wall_is_recessed_where_an_objects_hole_reaches_into_it() {
    let (_, faces) = hearthed(1., json!({}));
    let firebox = [json!({"color": "#2a2622"})];
    // The firebox's back is at the wall's middle, half a foot in from its face.
    assert_eq!(
        hits(&faces, [10.3, 1.7, 0.6], [10.3, 1.7, 0.1]),
        Vec::<Value>::new()
    );
    assert_eq!(hits(&faces, [10.3, 1.7, 0.6], [10.3, 1.7, -0.1]), firebox);
    // Beside it and over it, the wall's whole.
    assert_eq!(hits(&faces, [5., 1.5, 0.6], [5., 1.5, 0.1]).len(), 1);
    assert_eq!(hits(&faces, [10.3, 3.5, 0.6], [10.3, 3.5, 0.1]).len(), 1);
    // Its top and sides are the hole's colour.
    assert_eq!(hits(&faces, [10.3, 0.5, 0.3], [10.3, 3.1, 0.3]), firebox);
    assert_eq!(hits(&faces, [10.3, 1.7, 0.3], [11.6, 1.7, 0.3]), firebox);
    // From outside, the wall's whole.
    assert_eq!(hits(&faces, [10.3, 1.7, -0.6], [10.3, 1.7, -0.4]).len(), 1);
    // A placement's own colours are the recess's too.
    let (_, painted) = hearthed(1., json!({"colors": ["#402010"]}));
    let found = hits(&painted, [10.3, 1.7, 0.6], [10.3, 1.7, -0.1]);
    assert_eq!(found, [json!({"color": "#402010"})]);
}

#[test]
fn a_hole_reaching_out_of_a_walls_far_side_goes_right_through_it() {
    let (_, faces) = hearthed(3., json!({}));
    assert_eq!(
        hits(&faces, [10.3, 1.7, 0.6], [10.3, 1.7, -0.6]),
        Vec::<Value>::new()
    );
    assert_eq!(hits(&faces, [5., 1.5, 0.6], [5., 1.5, -0.6]).len(), 2);
}

#[test]
fn cuts_turn_rise_and_grow_with_their_object() {
    use super::cuts::{cuts_in, holes_of};
    use super::walls::Line;
    let turned = json!({"at": [10, -1], "yaw": std::f64::consts::PI, "up": 1, "scale": 1.1});
    let (s, _) = hearthed(1., turned);
    let floor = &s.floors[0];
    let holes = holes_of(floor, &|_| Some(hearth(1.)));
    let cuts = cuts_in(&holes, &Line::of(&floor.walls[0]), 0.5);
    let [cut] = cuts.as_slice() else {
        panic!("{cuts:?}")
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-3, "{a} is not {b}: {cut:?}");
    near(cut.to - cut.from, 3.3);
    near(cut.low, 1.);
    near(cut.high, 4.3);
    let recess = cut.recess.as_ref().expect("it stops in the wall");
    assert!(recess.left, "it goes in from outside");
    near(recess.depth, 0.6);
}

#[test]
fn marks_put_on_a_wall_are_drawn_in_a_look_of_their_own() {
    let marked = |marks: Value| {
        let mut s = plan("cottage");
        s.floors[0].walls[0].openings.clear();
        s.floors[0].walls[0].marks = serde_json::from_value(marks).unwrap();
        build(&s)
    };
    let own = |faces: &Faces| -> Vec<Value> {
        let parts = faces.parts.iter().map(|p| p.surface.clone());
        parts.filter(|s| s.get("own").is_some()).collect()
    };
    let fresco = json!({"kind": "fresco", "side": "right", "along": 2, "up": 3, "width": 4, "height": 2});
    let faces = marked(
        json!([fresco, {"kind": "graffito", "side": "left", "along": 1, "up": 1, "width": 1, "height": 1}]),
    );
    let found = own(&faces);
    assert_eq!(found.len(), 1, "one of no kind there is isn't drawn: {found:?}");
    let pixels = super::marks::own_pixels(&found[0], &|_| None).unwrap();
    assert_eq!((pixels.w, pixels.h), (48, 24), "it's painted at its own size");
    assert!(pixels.rgba.iter().any(|b| *b != 0));
    assert_eq!(own(&marked(json!([]))).len(), 0);

    // One with an image shows that, in its kind's colours.
    let mut pictured = fresco;
    pictured["image"] = json!("abcd1234");
    let surface = own(&marked(json!([pictured]))).remove(0);
    let image = crate::objects::images::Image {
        kind: "decal".into(),
        rows: vec!["a4..".into(), "..74".into()],
    };
    let image = std::sync::Arc::new(image);
    let pixels = super::marks::own_pixels(&surface, &|id| (id == "abcd1234").then(|| image.clone())).unwrap();
    assert_eq!((pixels.w, pixels.h), (2, 2));
    assert_eq!(pixels.rgba[..4], [0xb5, 0x55, 0x2e, 255]);
}

#[test]
fn scattered_marks_keep_clear_of_those_put_on_the_wall() {
    use super::marks::wall_marks;
    let mut s = plan("cottage");
    s.theme = "stock-objects:dungeon".into();
    for f in &mut s.floors {
        f.theme = String::new();
        for w in &mut f.walls {
            w.marks = serde_json::from_value(json!([
                {"kind": "blood", "side": "left", "along": 1, "up": 1, "width": 6, "height": 6},
                {"kind": "blood", "side": "right", "along": 1, "up": 1, "width": 6, "height": 6}]))
            .unwrap();
        }
    }
    let theme = super::themes::theme_in(s.looks, &s.theme);
    let mut scattered = 0;
    for floor in &s.floors {
        let cx = super::walls::WallContext {
            structure: &s,
            floor,
            outside: theme,
            inside: theme,
            areas: &[],
            rooms: &[],
            holes: &[],
            day: None,
        };
        for wall in &floor.walls {
            let marks = wall_marks(&cx, wall, &super::walls::Line::of(wall));
            for m in marks.iter().filter(|m| m.own.is_none()) {
                scattered += 1;
                let over = m.along < 7. && m.along + m.width > 1. && m.up < 7. && m.up + m.height > 1.;
                assert!(!over, "{m:?}");
            }
        }
    }
    assert!(scattered > 0);
}

#[test]
fn a_leaf_lifts_its_trims_own_colour_keeping_its_tile() {
    let tiled = json!({"color": "#000000", "tile": {"image": "grain", "every": 2.5, "jitter": 0.15}});
    assert_eq!(
        super::openings::leaf_of(&tiled),
        json!({"color": "#2e2e2e", "tile": {"image": "grain", "every": 2.5, "jitter": 0.15}})
    );
    assert_eq!(super::openings::leaf_of(&json!(null)), json!("woodgrain"));
}

#[test]
fn a_floor_is_drawn_open_where_it_s_clear() {
    let s: Structure = crate::structures::themes::stock_worn(
        serde_json::from_value(json!({
            "theme": "brick",
            "floors": [{"id": "g", "y": 0, "height": 10, "areas": [[[0, 0], [10, 0], [10, 10], [0, 10]]],
                "clear": [[[2, 2], [5, 2], [5, 5], [2, 5]]]}]
        }))
        .unwrap(),
    );
    let faces = build(&s);
    assert!(hits(&faces, [3.5, 1.0, 3.5], [3.5, -2.0, 3.5]).is_empty());
    assert!(
        !hits(&faces, [7.5, 1.0, 7.5], [7.5, -2.0, 7.5]).is_empty(),
        "drawn round it"
    );
}

#[test]
fn a_themes_ceiling_is_the_underside_of_its_floors_and_flat_roofs() {
    let mut looks = wanderdelve_ground::StructureLooks::default();
    let vault = json!({"id": "vault", "floor": "flagstones", "ceiling": "plaster"});
    looks.themes.insert("stock-objects:vault".into(), vault);
    let looks: &'static _ = Box::leak(Box::new(looks));
    let mut s: Structure = serde_json::from_value(json!({
        "id": "box", "theme": "stock-objects:vault", "floors": [
            {"id": "ground", "y": 0, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]]},
            {"id": "upper", "y": 10, "height": 10, "areas": [[[0, 0], [20, 0], [20, 16], [0, 16]]]}
        ],
        "roofs": [{"style": "flat", "y": 20, "outline": [[0, 0], [20, 0], [20, 16], [0, 16]]}]
    }))
    .unwrap();
    s.wear(Some(looks));
    let faces = build(&s);
    let up = |y0: f64, y1: f64| hits(&faces, [5.3, y0, 8.1], [5.3, y1, 8.1]);
    assert_eq!(
        up(5.0, 9.99),
        vec![json!("plaster")],
        "the upper floor's underside"
    );
    assert_eq!(up(15.0, 9.999), vec![json!("flagstones")], "and its top");
    assert_eq!(up(15.0, 20.001), vec![json!("plaster")], "the roof's underside");

    let plain = crate::structures::themes::plain_theme();
    assert_eq!(plain.ceiling(), &plain.floor, "a theme with none is its floor's");
}

#[test]
fn rails_are_wood_whatever_a_themes_trim_unless_it_gives_its_own() {
    use super::edges::{rail_surface, trim_surface};
    let theme = |v: Value| -> super::themes::Theme { serde_json::from_value(v).unwrap() };
    let keep = theme(json!({"trim": {"surface": "stone"}}));
    assert_eq!(rail_surface(&keep), json!("woodgrain"));
    assert_eq!(trim_surface(&keep), json!("stone"));
    let iron = theme(json!({"trim": {"surface": "stone"}, "rail": "iron"}));
    assert_eq!(rail_surface(&iron), json!("iron"));
}

/// The heights at (x, z) of every triangle wearing `surface`, highest first.
fn heights_at(faces: &Faces, surface: &Value, x: f64, z: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for part in faces.parts.iter().filter(|p| p.surface == *surface) {
        for [p, q, r] in corners(&part.corners) {
            let d = (q[0] - p[0]) * (r[2] - p[2]) - (r[0] - p[0]) * (q[2] - p[2]);
            if d.abs() < 1e-9 {
                continue;
            }
            let u = ((x - p[0]) * (r[2] - p[2]) - (r[0] - p[0]) * (z - p[2])) / d;
            let v = ((q[0] - p[0]) * (z - p[2]) - (x - p[0]) * (q[2] - p[2])) / d;
            if u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 {
                out.push(p[1] + u * (q[1] - p[1]) + v * (r[1] - p[1]));
            }
        }
    }
    out.sort_by(|a, b| b.total_cmp(a));
    out
}

/// The cottage, its roof changed by `change`, and how high its thatch's top is at (x, z).
fn cottage_roof(change: impl Fn(&mut wanderdelve_ground::StructureRoof)) -> impl Fn(f64, f64) -> f64 {
    let mut plan = plan("cottage");
    change(&mut plan.roofs[0]);
    let faces = build(&plan);
    move |x, z| heights_at(&faces, &json!("thatch"), x, z)[0]
}

#[test]
fn a_kicked_roof_turns_its_eaves_up_over_its_overhang_and_keeps_the_rest() {
    let plain = cottage_roof(|_| {});
    let kicked = cottage_roof(|r| r.kick = 2.0);
    // At the eaves' edge, 2 ft of slope eased from 40° to 15°.
    let want = 2.0 * (40f64.to_radians().tan() - 15f64.to_radians().tan());
    let up = kicked(16.0, -1.95) - plain(16.0, -1.95);
    assert!((up - want * 0.975).abs() < 0.05, "{up} up, want about {want}");
    assert!(
        (kicked(16.0, 25.95) - plain(16.0, 25.95) - up).abs() < 0.05,
        "both sides"
    );
    for z in [1.0, 6.0, 12.0] {
        assert!(
            (kicked(16.0, z) - plain(16.0, z)).abs() < 1e-6,
            "the walls' tops and the ridge stay"
        );
    }
    // A kick reaches no further in than the overhang.
    let far = cottage_roof(|r| r.kick = 10.0);
    assert!((far(16.0, -1.95) - kicked(16.0, -1.95)).abs() < 1e-6);
}

#[test]
fn a_kick_steeper_than_its_roof_rolls_its_eaves_down() {
    let plain = cottage_roof(|_| {});
    let rolled = cottage_roof(|r| {
        r.kick = 2.0;
        r.kick_pitch = Some(70.0);
    });
    assert!(rolled(16.0, -1.95) < plain(16.0, -1.95) - 1.0);
}

#[test]
fn an_upswept_roof_lifts_its_eaves_at_its_corners_and_keeps_the_rest() {
    let plain = cottage_roof(|_| {});
    let swept = cottage_roof(|r| r.upsweep = 3.0);
    let up = |x: f64, z: f64| swept(x, z) - plain(x, z);
    // The thatch's grown corners are 2 ft out past the walls; it eases over 6 ft from each.
    assert!((up(-1.95, -1.95) - 3.0).abs() < 0.2, "{}", up(-1.95, -1.95));
    assert!((up(33.95, 25.95) - 3.0).abs() < 0.2, "every corner");
    assert!(up(1.0, -1.95) < up(-1.0, -1.95), "less away from it");
    assert!(up(1.0, -1.95) > 0.5, "curving up toward it");
    for (x, z) in [(16.0, -1.95), (16.0, 12.0), (8.0, 6.0)] {
        assert!(up(x, z).abs() < 1e-6, "the middle of the eaves and the rest stay");
    }
    let near = cottage_roof(|r| {
        r.upsweep = 3.0;
        r.upsweep_reach = Some(2.0);
    });
    assert!(
        (near(1.0, -1.95) - plain(1.0, -1.95)).abs() < 1e-6,
        "a shorter reach"
    );
}

#[test]
fn an_upswept_square_hip_rises_only_at_its_corners() {
    // A square hip's grown outline has points along its edges too, where its faces meet them.
    let roof = |upsweep: f64| {
        let mut plan = plan("cottage");
        let r = &mut plan.roofs[0];
        r.style = "hip".into();
        r.outline = vec![
            vec![-7.0, -19.0],
            vec![7.0, -19.0],
            vec![7.0, -5.0],
            vec![-7.0, -5.0],
        ];
        r.overhang = 4.0;
        r.upsweep = upsweep;
        r.upsweep_reach = Some(8.0);
        let faces = build(&plan);
        move |x: f64, z: f64| heights_at(&faces, &json!("thatch"), x, z)[0]
    };
    let (plain, swept) = (roof(0.0), roof(4.0));
    assert!(
        (swept(-10.9, -12.0) - plain(-10.9, -12.0)).abs() < 1e-6,
        "the middle of an eave"
    );
    assert!(swept(-10.9, -22.9) - plain(-10.9, -22.9) > 3.5, "a corner");
}

/// The cottage, its roof changed by `change`: its highest corner wearing its trim over its roof, on
/// each side of its middle, x 16, near its ridge, which runs east-west at z 12.
fn horn_tops(change: impl Fn(&mut wanderdelve_ground::StructureRoof)) -> (f64, f64) {
    let mut plan = plan("cottage");
    change(&mut plan.roofs[0]);
    let theme = crate::structures::themes::theme_in(plan.looks, &plan.theme);
    let trim = super::edges::trim_surface(theme);
    let faces = build(&plan);
    // Only a horn's trim stands more than a foot over the roof's top.
    let over = faces
        .parts
        .iter()
        .filter(|p| p.surface == json!("thatch"))
        .flat_map(|p| corners(&p.corners))
        .flatten()
        .map(|c| c[1])
        .fold(f64::NEG_INFINITY, f64::max)
        + 1.0;
    let top = |west: bool| {
        faces
            .parts
            .iter()
            .filter(|p| p.surface == trim)
            .flat_map(|p| corners(&p.corners))
            .flatten()
            .filter(|c| c[1] > over && (c[2] - 12.0).abs() < 6.0)
            .filter(|c| if west { c[0] < 16.0 } else { c[0] > 16.0 })
            .map(|c| c[1])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    (top(true), top(false))
}

#[test]
fn a_roofs_horns_curve_up_from_both_ends_of_its_ridge() {
    let ridge = cottage_roof(|_| {})(16.0, 12.0);
    let (west, east) = horn_tops(|r| r.horns = 6.0);
    // Each rises about its length over the ridge's top, out past its end.
    for top in [west, east] {
        assert!(top > ridge + 4.0 && top < ridge + 7.0, "{top} over {ridge}");
    }
    // A long hip's ridge is shorter than its outline: its horns rise from its ends, not over them.
    let hip_ridge = cottage_roof(|r| r.style = "hip".into())(16.0, 12.0);
    let (west, east) = horn_tops(|r| {
        r.style = "hip".into();
        r.horns = 6.0;
    });
    for top in [west, east] {
        assert!(
            top > hip_ridge + 4.0 && top < hip_ridge + 7.0,
            "a hip's horn tops at {top}, over {hip_ridge}"
        );
    }
    assert_eq!(
        horn_tops(|_| {}),
        (f64::NEG_INFINITY, f64::NEG_INFINITY),
        "none without"
    );
}

#[test]
fn a_roof_peaking_at_a_point_has_no_ridge_for_horns() {
    let mut plan = plan("cottage");
    let r = &mut plan.roofs[0];
    r.style = "hip".into();
    r.outline = vec![vec![0.0, 0.0], vec![24.0, 0.0], vec![24.0, 24.0], vec![0.0, 24.0]];
    r.horns = 6.0;
    let with = build(&plan).triangles();
    plan.roofs[0].horns = 0.0;
    assert_eq!(with, build(&plan).triangles());
}

#[test]
fn a_topped_roof_is_drawn_open_above_where_it_stops_and_carries_no_horns() {
    let topped = |r: &mut wanderdelve_ground::StructureRoof| {
        r.style = "hip".into();
        r.top = Some(r.y + 3.0);
    };
    let plain = cottage_roof(|r| r.style = "hip".into());
    assert!(
        (cottage_roof(topped)(16.0, 1.0) - plain(16.0, 1.0)).abs() < 1e-6,
        "its slopes stay"
    );
    let mut plan = plan("cottage");
    topped(&mut plan.roofs[0]);
    let open = heights_at(&build(&plan), &json!("thatch"), 16.0, 12.0);
    assert!(open.is_empty(), "open above: {open:?}");
    // Its chimney stands over it, so it's matched against itself without horns.
    let horned = horn_tops(|r| {
        topped(r);
        r.horns = 6.0;
    });
    assert_eq!(horned, horn_tops(topped));
}

#[test]
fn an_upswept_hip_stays_closed_along_its_hips() {
    let mut plan = plan("cottage");
    plan.roofs[0].style = "hip".into();
    plan.roofs[0].upsweep = 3.0;
    let faces = build(&plan);
    // Just off the hip from the corner, the two faces there meet at the same height.
    for d in [0.5, 1.5, 3.0] {
        let hits = heights_at(&faces, &json!("thatch"), -2.0 + d, -2.0 + d);
        assert!(hits.len() >= 2, "{hits:?}");
        assert!((hits[0] - hits[1]).abs() < 0.05, "{d}: {hits:?}");
    }
}

#[test]
fn a_sagging_ridge_dips_at_its_middle_and_its_eaves_stay() {
    let plain = cottage_roof(|_| {});
    let sagged = cottage_roof(|r| r.sag = 2.0);
    let dip = |x: f64, z: f64| plain(x, z) - sagged(x, z);
    assert!((dip(16.0, 12.0) - 2.0).abs() < 0.05, "{}", dip(16.0, 12.0));
    assert!(dip(4.0, 12.0) < dip(10.0, 12.0) && dip(10.0, 12.0) < dip(16.0, 12.0));
    assert!(dip(16.0, -1.99) < 0.01, "the eaves stay");
    assert!(
        (dip(16.0, 6.0) - 1.0 * 8.0 / 14.0 * 2.0).abs() < 0.3,
        "half way up, about half"
    );
}

#[test]
fn a_gables_end_wall_follows_its_sagging_roof_down() {
    let top = |sag: f64| {
        let mut plan = plan("cottage");
        plan.roofs[0].sag = sag;
        heights_at(&build(&plan), &json!("plaster"), 0.0, 12.0)[0]
    };
    // The end wall stands on the wall's line, 2 ft in from the roof's end of 36 ft.
    let want = 2.0 * 4.0 * (2.0 / 36.0) * (34.0 / 36.0);
    let drop = top(0.0) - top(2.0);
    assert!((drop - want).abs() < 0.05, "{drop}, want {want}");
}

#[test]
fn a_lifted_roofs_top_is_under_the_open_sky() {
    let mut plan = plan("cottage");
    plan.roofs[0].sag = 2.0;
    plan.roofs[0].kick = 2.0;
    let faces = build(&plan);
    let top: Vec<_> = faces
        .parts
        .iter()
        .filter(|p| p.surface == json!("thatch"))
        .flat_map(|p| &p.corners)
        .filter(|c| c.normal[1] > 0.3 && c.at[1] > 16.0)
        .collect();
    assert!(!top.is_empty() && top.iter().all(|c| c.day[0] == 1.0));
}

#[test]
fn a_leaning_structures_walls_lean_out_as_they_rise_to_its_lean_top() {
    let widest = |lean: f64, top: Option<f64>, low: f32, high: f32| {
        let mut plan = plan("cottage");
        plan.lean = lean;
        plan.lean_top = top;
        let faces = build(&plan);
        faces
            .parts
            .iter()
            .filter(|p| p.surface == json!("plaster"))
            .flat_map(|p| &p.corners)
            .filter(|c| (low..high).contains(&c.at[1]))
            .map(|c| c.at[0])
            .fold(f32::MIN, f32::max)
    };
    // The ground floor's 32 ft across: its east wall leans out 0.1 ft for every foot up.
    assert_eq!(
        widest(0.1, None, -0.1, 0.1),
        widest(0.0, None, -0.1, 0.1),
        "its foot stays"
    );
    // At the wall's top, 13 ft up, a point moves out in proportion to how far it is from the middle.
    let plain = widest(0.0, None, 12.99, 13.01);
    let out = widest(0.1, None, 12.99, 13.01) - plain;
    let want = (plain - 16.0) * 0.1 * 13.0 / 16.0;
    assert!((out - want).abs() < 0.01, "{out}, want {want}");
    let capped = widest(0.1, Some(4.0), 12.99, 13.01) - plain;
    assert!(
        (capped - want * 4.0 / 13.0).abs() < 0.01,
        "level over its lean top: {capped}"
    );
}

/// A box 24 ft by 16 wearing a theme with trim `trim`, with a window in its south wall and a gable
/// roof along it.
fn framed(trim: Value) -> Faces {
    let mut looks = wanderdelve_ground::StructureLooks::default();
    let theme = json!({"id": "framed", "walls": {"outside": "plaster", "inside": "plaster"}, "roof": "thatch", "trim": trim});
    looks.themes.insert("framed".into(), theme);
    let looks: &'static _ = Box::leak(Box::new(looks));
    let mut s: Structure = serde_json::from_value(json!({
        "id": "box", "theme": "framed", "floors": [{
            "id": "ground", "y": 0, "height": 12, "areas": [[[0, 0], [24, 0], [24, 16], [0, 16]]],
            "walls": [
                {"from": [0, 0], "to": [24, 0]},
                {"from": [24, 0], "to": [24, 16]},
                {"from": [24, 16], "to": [0, 16], "openings": [{"kind": "window", "along": 10, "width": 4, "height": 4, "sill": 3}]},
                {"from": [0, 16], "to": [0, 0]}
            ]
        }],
        "roofs": [{"style": "gable", "y": 12, "pitch": 45, "overhang": 1, "ridge": 0, "outline": [[0, 0], [24, 0], [24, 16], [0, 16]]}]
    }))
    .unwrap();
    s.wear(Some(looks));
    build(&s)
}

#[test]
fn a_timber_frame_has_posts_rails_and_braces_clear_of_openings() {
    let oak = json!("oak");
    let faces =
        framed(json!({"frame": {"spacing": 6, "width": 1, "braces": true, "rails": [6], "surface": "oak"}}));
    // Out from the north wall's face (z = 0, outside toward -z): what's on it at x, y.
    let on = |x: f64, y: f64| hits(&faces, [x, y, -2.0], [x, y, -0.3]).contains(&oak);
    assert!(
        on(12.0, 3.0) && on(12.0, 9.0),
        "a post at each 6 ft, up between the rails"
    );
    assert!(
        on(3.0, 0.5) && on(3.0, 6.5) && on(3.0, 11.5),
        "rails at the foot, at 6 ft and under the top"
    );
    assert!(
        on(2.75, 3.5) && !on(2.75, 5.0),
        "a brace rising across the first panel"
    );
    // On the south wall, nothing over the window.
    let south = |x: f64, y: f64| hits(&faces, [x, y, 18.0], [x, y, 16.3]).contains(&oak);
    assert!(!south(12.0, 5.0), "the window stays open");
    assert!(south(9.0, 5.0) || south(9.5, 5.0), "a post beside it");
}

#[test]
fn a_timber_frame_dresses_the_gables_and_wears_the_trims_surface_unless_its_own() {
    let faces = framed(json!({"surface": "walnut", "frame": {}}));
    let walnut = json!("walnut");
    // Out from the west gable (x = 0), over the wall's top: the collar rail across it.
    let collar = 12.0 + 8.0 * 0.45 + 0.5;
    assert!(hits(&faces, [-2.0, collar, 8.1], [-0.3, collar, 8.1]).contains(&walnut));
    // A post at its middle, up to the roof.
    assert!(hits(&faces, [-2.0, 18.0, 8.0], [-0.3, 18.0, 8.0]).contains(&walnut));
}

#[test]
fn a_floor_all_of_stone_has_no_timber_frame() {
    let stone = framed(json!({"base": "stone", "baseHeight": "floor", "frame": {"surface": "oak"}}));
    assert!(!hits(&stone, [12.0, 3.0, -2.0], [12.0, 3.0, -0.3]).contains(&json!("oak")));
    let low = framed(json!({"base": "stone", "frame": {"surface": "oak"}}));
    assert!(
        hits(&low, [12.0, 3.0, -2.0], [12.0, 3.0, -0.3]).contains(&json!("oak")),
        "over a base course"
    );
}
