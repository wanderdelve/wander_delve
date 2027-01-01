use std::path::PathBuf;

use super::build::object_mesh;
use super::primitives::{TYPES, primitive};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/objects")
}

/// The test package set's sample of the stock objects.
fn stock_objects() -> PathBuf {
    wanderdelve_source::testing::folder().join("stock-objects")
}

/// The recipes of the test package set's sample of the stock objects, trees among them, by bare id.
fn stock_recipes() -> anyhow::Result<std::collections::HashMap<String, super::recipe::Recipe>> {
    let package = wanderdelve_source::package::Package::read(&stock_objects())?;
    let recipes = super::recipes(&package);
    assert_eq!(
        recipes.len(),
        package.assets.of("objects").count(),
        "its objects all read"
    );
    Ok(recipes)
}

/// An object whose definition doesn't read is left out of the catalogue, and the package's others
/// are drawn.
#[test]
fn an_object_that_doesnt_read_is_left_out_and_the_rest_drawn() {
    let mut world = wanderdelve_source::testing::bare();
    wanderdelve_source::testing::own_kind(
        &mut world,
        "fine0001",
        serde_json::json!({"palette": [], "pieces": []}),
    );
    wanderdelve_source::testing::own_kind(&mut world, "bad00001", serde_json::json!({"pieces": 5}));
    let recipes = super::recipes(&world);
    assert!(recipes.contains_key("fine0001"));
    assert!(!recipes.contains_key("bad00001"));
}

/// The greatest difference between two lists of numbers, which must be as long.
fn worst(ours: impl Iterator<Item = f32>, theirs: &[serde_json::Value]) -> f64 {
    let ours: Vec<f32> = ours.collect();
    assert_eq!(ours.len(), theirs.len());
    ours.iter()
        .zip(theirs)
        .map(|(a, b)| (f64::from(*a) - b.as_f64().unwrap()).abs())
        .fold(0.0, f64::max)
}

/// Panics unless `ours` is the old client's `mesh` for `id`, corner for corner.
fn same_as_theirs(id: &str, ours: &super::build::ObjectMesh, mesh: &serde_json::Value) {
    let at = worst(
        ours.positions.iter().flatten().copied(),
        mesh["position"].as_array().unwrap(),
    );
    assert!(at < 1e-4, "{id}: corners off by {at}");
    let color = worst(
        ours.colors.iter().flatten().copied(),
        mesh["color"].as_array().unwrap(),
    );
    assert!(color < 1e-4, "{id}: colours off by {color}");
    let edge = worst(
        ours.edge_dist.iter().flatten().copied(),
        mesh["edgeDist"].as_array().unwrap(),
    );
    assert!(edge < 1e-4, "{id}: edge distances off by {edge}");
    let on = worst(ours.edge_on.iter().copied(), mesh["edgeOn"].as_array().unwrap());
    assert!(on < 1e-9, "{id}: edging off by {on}");
}

#[test]
fn lofi_renditions_are_built_as_the_old_client_builds_them() {
    let recipes = stock_recipes().unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("lofi.json")).unwrap()).unwrap();
    for (id, mesh) in theirs.as_object().unwrap() {
        let lofi = super::lofi::lofi_recipe(&recipes[id]).unwrap();
        assert!(lofi.pieces.len() <= recipes[id].pieces.len());
        same_as_theirs(id, &object_mesh(&lofi, &[]).unwrap(), mesh);
    }
}

#[test]
fn objects_are_built_as_the_old_client_builds_them_corner_for_corner() {
    let recipes = stock_recipes().unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("meshes.json")).unwrap()).unwrap();
    let theirs = theirs.as_object().unwrap();
    assert_eq!(theirs.len(), 15);
    for (id, mesh) in theirs {
        same_as_theirs(id, &object_mesh(&recipes[id], &[]).unwrap(), mesh);
    }
}

#[test]
fn each_primitive_fills_its_unit_box() {
    for kind in TYPES {
        for crude in [false, true] {
            let tris = primitive(kind, 1.0, crude).unwrap();
            let (mut lo, mut hi) = (glam::DVec3::splat(9.0), glam::DVec3::splat(-9.0));
            for p in tris.iter().flatten() {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
            assert!(
                hi.max_element() <= 0.5 + 1e-9 && lo.min_element() >= -0.5 - 1e-9,
                "{kind}"
            );
            assert!((hi.y - lo.y - 1.0).abs() < 1e-9, "{kind} stands a foot high");
        }
    }
    assert_eq!(primitive("sphere", 1.0, false).unwrap().len(), 80);
    assert_eq!(primitive("sphere", 1.0, true).unwrap().len(), 20);
    assert_eq!(primitive("cylinder", 1.0, false).unwrap().len(), 32);
    assert_eq!(primitive("cylinder", 1.0, true).unwrap().len(), 24);
    assert_eq!(primitive("icosahedron", 1.0, false).unwrap().len(), 20);
    assert_eq!(primitive("dome", 1.0, false).unwrap().len(), 48);
    assert!(primitive("tubes", 1.0, false).is_none());
}

#[test]
fn a_domes_curve_is_smooth_and_its_floor_flat_all_facing_out() {
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#c04040"}],
        "pieces": [{"type": "dome", "size": [2.0, 2.0, 2.0], "at": [0.0, 1.0, 0.0], "turn": [0, 0, 0], "color": 0}]
    }))
    .unwrap();
    let mesh = object_mesh(&recipe, &[]).unwrap();
    assert_eq!(mesh.triangles(), 48);
    let (mut floor, mut curve) = (0, 0);
    for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
        let (p, n) = (glam::Vec3::from(*p), glam::Vec3::from(*n));
        if n.y < -0.99 {
            floor += 1;
            assert!(p.y.abs() < 1e-6, "the floor's on the ground");
        } else {
            curve += 1;
            // Square to the curve: out from the floor's middle, in the dome's own proportions.
            let radii = glam::Vec3::new(1.0, 2.0, 1.0);
            let want = (p / (radii * radii)).normalize();
            assert!(n.dot(want) > 0.999, "{p} faces {n}, not {want}");
        }
    }
    assert_eq!((floor, curve), (24, 120));
    // Each triangle winds outward, as its corners' normals face.
    for t in mesh.positions.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(glam::Vec3::from);
        let face = (b - a).cross(c - a);
        assert!(face.dot((a + b + c) / 3.0 - glam::Vec3::new(0.0, 1.0, 0.0)) > 0.0);
    }
}

#[test]
fn a_rounded_boxs_faces_are_flat_and_its_edges_round_all_facing_out() {
    // A mat: a box 2.4 by 0.3 by 1.6 ft, its edges rounded to 0.12 ft, lying on the ground.
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#c04040"}],
        "pieces": [{"type": "roundedBox", "size": [2.4, 0.3, 1.6], "at": [0.0, 0.15, 0.0], "radius": 0.12, "color": 0}]
    }))
    .unwrap();
    let mesh = object_mesh(&recipe, &[]).unwrap();
    // Six faces, each a grid of five rows by five: two round each edge, either side of its middle.
    assert_eq!(mesh.triangles(), 6 * 25 * 2);
    let middle = glam::Vec3::new(0.0, 0.15, 0.0);
    let inner = glam::Vec3::new(1.2, 0.15, 0.8) - 0.12;
    let (mut lo, mut hi) = (glam::Vec3::splat(9.0), glam::Vec3::splat(-9.0));
    let mut flat_top = 0;
    for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
        let (p, n) = (glam::Vec3::from(*p), glam::Vec3::from(*n));
        (lo, hi) = (lo.min(p), hi.max(p));
        // Each corner is the radius out from the smaller box, facing straight away from it.
        let near = (p - middle).clamp(-inner, inner);
        let out = p - middle - near;
        assert!((out.length() - 0.12).abs() < 1e-5, "{p} is {} out", out.length());
        assert!(n.dot(out.normalize()) > 0.9999, "{p} faces {n}");
        if (p - middle).x.abs() <= inner.x + 1e-4 && (p - middle).z.abs() <= inner.z + 1e-4 && n.y > 0.0 {
            flat_top += 1;
            assert!(n.y > 0.9999, "the top's middle is flat");
        }
    }
    assert!(flat_top > 0);
    assert!(
        (lo - glam::Vec3::new(-1.2, 0.0, -0.8)).length() < 1e-5,
        "it fills its box: {lo}"
    );
    assert!(
        (hi - glam::Vec3::new(1.2, 0.3, 0.8)).length() < 1e-5,
        "it fills its box: {hi}"
    );
    for t in mesh.positions.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(glam::Vec3::from);
        let face = (b - a).cross(c - a);
        assert!(
            face.dot((a + b + c) / 3.0 - middle) > 0.0,
            "each triangle winds outward"
        );
    }
}

#[test]
fn a_rounded_box_is_crude_with_one_facet_held_to_half_its_side_and_plain_without_a_radius() {
    use super::primitives::{rounded_box, rounded_box_normal};
    let size = glam::DVec3::new(2.0, 0.4, 1.0);
    assert_eq!(rounded_box(size, 0.1, true).len(), 6 * 9 * 2);
    // Rounded past half its height, it's held there, its sides meeting with no flat middle.
    let held = rounded_box(size, 5.0, false);
    assert!(held.len() < 6 * 25 * 2);
    for p in held.iter().flatten() {
        assert!(p.abs().max_element() <= 0.5 + 1e-9);
    }
    assert_eq!(
        rounded_box(size, 0.0, false),
        primitive("box", 1.0, false).unwrap()
    );
    assert!(rounded_box_normal(glam::DVec3::splat(0.5), size, 0.0).is_none());
}

#[test]
fn a_polygon_lies_flat_facing_up_filling_its_outline_whichever_way_round() {
    // A lily pad: a disc with a notch cut to its middle, so not convex.
    let pad: Vec<[f64; 2]> = std::iter::once([0.0, 0.0])
        .chain((0..=10).map(|i| {
            let a = 0.3 + f64::from(i) / 10.0 * (std::f64::consts::TAU - 0.6);
            [0.5 * a.cos(), -0.5 * a.sin()]
        }))
        .collect();
    let area = |outline: &[[f64; 2]]| {
        let n = outline.len();
        (0..n)
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    for outline in [pad.clone(), pad.iter().rev().copied().collect()] {
        let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
            "palette": [{"color": "#30a030"}],
            "pieces": [{"type": "polygon", "outline": outline, "size": [2.0, 0.1, 2.0], "at": [0.0, 0.05, 0.0], "turn": [0, 0, 0], "color": 0}]
        }))
        .unwrap();
        let mesh = object_mesh(&recipe, &[]).unwrap();
        assert_eq!(mesh.triangles(), outline.len() - 2);
        assert!(mesh.normals.iter().all(|n| n[1] > 0.999), "facing up");
        assert!(mesh.positions.iter().all(|p| (p[1] - 0.05).abs() < 1e-6), "flat");
        let filled: f64 = mesh
            .positions
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(glam::Vec3::from);
                f64::from((b - a).cross(c - a).length()) / 2.0
            })
            .sum();
        assert!((filled - area(&outline) * 4.0).abs() < 1e-4, "{filled}");
    }
    assert!(super::primitives::polygon(&[[0.0, 0.0], [1.0, 0.0]]).is_none());
}

#[test]
fn a_leafsets_strips_are_drawn_in_its_colour_turned_and_moved_as_its_piece_is() {
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#30a030"}],
        "pieces": [{"type": "leafset", "size": [0.2, 1, 0.2], "at": [3, 0, 0], "turn": [90, 0, 0], "color": 0,
            "strips": [[[0, 0, 0, 0.2, 0], [0, 0.5, 0, 0.1, 0], [0, 1, 0, 0, 0]], [[1, 0, 0, 0.2, 0]]]}]
    }))
    .unwrap();
    let mesh = object_mesh(&recipe, &[]).unwrap();
    assert_eq!(mesh.triangles(), 8, "one blade's two spans, both ways round");
    assert!(
        mesh.positions.iter().all(|p| p[2].abs() < 1e-6),
        "wide east to west, once turned"
    );
    assert!(
        mesh.positions.iter().any(|p| (p[0] - 3.1).abs() < 1e-6),
        "about its middle"
    );
    let front = glam::Vec3::from(mesh.normals[0]);
    assert!(
        front.z.abs() > 0.999,
        "turned a quarter from facing east: {front}"
    );
    assert!(mesh.colors.iter().all(|c| c[1] > c[0] && c[1] > c[2]));
}

#[test]
fn a_pictured_leafsets_strips_each_show_its_cell_from_foot_to_tip() {
    use super::pictures::{Use, picture_sets};
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#ffffff", "ranges": [{"hue": [90, 120], "sat": [40, 60], "light": [30, 50]}]}],
        "pieces": [{"type": "leafset", "size": [0.2, 2, 0.2], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 0,
            "sheet": "grass", "cell": 3, "strips": [[[0, 0, 0, 0.2, 0], [0, 2, 0, 0.2, 0]]]}]
    }))
    .unwrap();
    assert!(recipe.pieces[0].pictured());
    assert!(
        object_mesh(&recipe, &[]).is_none(),
        "drawn with its picture alone"
    );
    let uses = |key: &str| (key == "sheet:grass").then_some(Use::Sheet { columns: 2, rows: 2 });
    let sets = picture_sets(&recipe, &[], &uses);
    assert_eq!(sets.len(), 1);
    let set = &sets[0];
    assert_eq!((set.picture.as_str(), set.positions.len()), ("sheet:grass", 12));
    // Cell 3, the bottom right of the sheet: its foot at the cell's foot, its tip at its top.
    for (p, uv) in set.positions.iter().zip(&set.uvs) {
        assert!((0.5..=1.0).contains(&uv[0]), "{uv:?}");
        let want = 1.0 - 0.5 * p[1] / 2.0;
        assert!((uv[1] - want).abs() < 1e-6, "{p:?}: {uv:?}");
    }
    assert!(
        set.swatches.iter().all(|s| *s == 0),
        "its colour picked from its range"
    );
    // Darker at its foot, by the ground.
    let foot = set.positions.iter().position(|p| p[1] == 0.0).unwrap();
    let tip = set.positions.iter().position(|p| p[1] == 2.0).unwrap();
    assert!(set.colors[foot][0] < set.colors[tip][0]);
    assert!(
        picture_sets(&recipe, &[], &|_: &str| None).is_empty(),
        "nothing without its sheet"
    );
}

#[test]
fn a_placements_params_take_the_palettes_param_colours_in_turn() {
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#ff0000", "param": true}, {"color": "#00ff00"}, {"color": "#0000ff", "param": true}],
        "pieces": []
    }))
    .unwrap();
    assert_eq!(
        recipe.colors(&["#111111".into()]),
        ["#111111", "#00ff00", "#0000ff"]
    );
    assert!(object_mesh(&recipe, &[]).is_none(), "nothing to draw");
}

/// Boxes in a ranged colour a placement may set, a plain one, and a ranged one, a box each.
fn ranged_recipe() -> super::recipe::Recipe {
    let range = |hue: [f64; 2]| serde_json::json!({"hue": hue, "sat": [40, 60], "light": [30, 50]});
    let piece = |color: usize| serde_json::json!({"type": "box", "size": [1, 1, 1], "at": [color as f64 * 2.0, 0.5, 0], "turn": [0, 0, 0], "color": color});
    serde_json::from_value(serde_json::json!({
        "palette": [
            {"color": "#ff0000", "param": true, "ranges": [range([80.0, 120.0])]},
            {"color": "#00ff00"},
            {"color": "#0000ff", "ranges": [range([350.0, 10.0]), range([200.0, 220.0])]}
        ],
        "pieces": [piece(0), piece(1), piece(2)]
    }))
    .unwrap()
}

#[test]
fn a_ranged_colours_corners_carry_their_palette_colour_and_only_their_shade() {
    use super::build::NO_RANGE;
    let recipe = ranged_recipe();
    let mesh = object_mesh(&recipe, &[]).unwrap();
    let per_box = mesh.positions.len() / 3;
    for (n, want) in [0, NO_RANGE, 2].into_iter().enumerate() {
        let corners = n * per_box..(n + 1) * per_box;
        assert!(
            mesh.swatches[corners.clone()].iter().all(|s| *s == want),
            "box {n}"
        );
        for c in &mesh.colors[corners] {
            let grey = (c[0] - c[1]).abs() < 1e-6 && (c[1] - c[2]).abs() < 1e-6;
            assert_eq!(grey, want != NO_RANGE, "box {n}: {c:?}");
        }
    }
    // A placement's own colour is kept as it is, its ranges left out.
    assert_eq!(recipe.ranges(&["#123456".into()])[0].len(), 0);
    let placed = object_mesh(&recipe, &["#123456".into()]).unwrap();
    assert!(placed.swatches[..per_box].iter().all(|s| *s == NO_RANGE));
}

#[test]
fn a_ranged_kinds_part_carries_its_ranges_and_each_copy_its_own_number() {
    let recipes = [("ranged".to_string(), std::sync::Arc::new(ranged_recipe()))]
        .into_iter()
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes));
    let made = crate::passes::objects::make(&source, (7, 0), &mut Default::default());
    let part = &made.meshes[0].1[0];
    assert_eq!(part.ranges.len(), 3);
    assert_eq!(
        (part.ranges[1].hue, part.ranges[1].sat),
        ([350.0, 10.0], [0.4, 0.6])
    );
    let swatches: std::collections::BTreeSet<[u32; 3]> = part.corners.iter().map(|c| c.swatch).collect();
    assert_eq!(swatches, [[0, 0, 0], [0, 0, 1], [2, 1, 2]].into_iter().collect());
    let copies = &made.copies[0].1;
    assert_ne!(copies[0].own, copies[1].own);
}

#[test]
fn each_copy_is_tinted_by_where_it_stands_as_the_old_client_tints_it() {
    use super::build::copy_tint;
    // The old client's copyTint for these spots and colorVarys.
    let theirs = [
        [
            100.3,
            -42.7,
            0.1,
            1.0582122398074716,
            1.0346147589774413,
            1.0454903384637175,
        ],
        [
            -3000.12,
            777.5,
            0.3,
            1.2608480431139468,
            1.1586822215881476,
            1.1644108521095573,
        ],
        [
            0.0,
            0.0,
            0.2,
            1.0363313508243412,
            1.0578460138291121,
            0.9982440778247829,
        ],
        [
            5.125,
            9.875,
            0.1,
            0.9573854438960552,
            0.9349177872819465,
            0.9471462709035063,
        ],
    ];
    for [x, z, vary, r, g, b] in theirs {
        let ours = copy_tint(x, z, vary);
        assert!(
            (ours - glam::DVec3::new(r, g, b)).abs().max_element() < 1e-9,
            "{x}, {z}: {ours}"
        );
    }
    assert_eq!(copy_tint(1.0, 2.0, 0.0), glam::DVec3::ONE);
}

/// A source with one tile of placed objects, and the sample's definitions.
struct Placed(std::collections::HashMap<String, std::sync::Arc<super::recipe::Recipe>>);

impl crate::ground::tiles::TileSource for Placed {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }
    fn placed_objects(&self, tx: i64, tz: i64) -> Vec<crate::ground::tiles::PlacedObject> {
        let at = |kind: &str, x: f64, scale: f64, height: f64| crate::ground::tiles::PlacedObject {
            kind: kind.into(),
            at: [x, 2.0, 10.0],
            yaw: 0.5,
            tilt: 0.0,
            spin: 0.0,
            scale,
            height,
            looks: None,
            night: None,
            only_for: None,
        };
        if (tx, tz) == (2, 0) {
            return vec![at("b06ehn4o", 1.0, 1.0, 8.0), at("b1gvz6c3", 3.0, 1.0, 4.0)];
        }
        if (tx, tz) == (3, 0) {
            return vec![
                at("bmill002", 1.0, 1.0, 4.0),
                at("bmill010", 3.0, 1.0, 4.0),
                at("bmill002", 5.0, 2.0, 4.0),
            ];
        }
        if (tx, tz) == (4, 0) {
            return vec![at("b0e0c5ed", 1.0, 1.0, 6.0)];
        }
        if (tx, tz) == (5, 0) {
            return vec![at("bvill014", 1.0, 1.0, 6.0)];
        }
        if (tx, tz) == (8, 0) {
            let long = wanderdelve_ground::Looks {
                segments: 3,
                ..Default::default()
            };
            return vec![
                at("fence", 1.0, 1.0, 4.0),
                crate::ground::tiles::PlacedObject {
                    looks: Some(std::sync::Arc::new(long)),
                    ..at("fence", 9.0, 1.0, 4.0)
                },
            ];
        }
        if (tx, tz) == (6, 0) {
            let looks = |colors: &[&str], east: &str| {
                Some(std::sync::Arc::new(wanderdelve_ground::Looks {
                    colors: colors.iter().map(|c| c.to_string()).collect(),
                    texts: [("east".to_string(), east.to_string())].into_iter().collect(),
                    segments: 0,
                }))
            };
            let red = looks(&["#aa2020"], "OAKBY");
            return vec![
                at("bvill014", 1.0, 1.0, 6.0),
                crate::ground::tiles::PlacedObject {
                    looks: red.clone(),
                    night: None,
                    ..at("bvill014", 2.0, 1.0, 6.0)
                },
                crate::ground::tiles::PlacedObject {
                    looks: red,
                    night: None,
                    ..at("bvill014", 3.0, 1.0, 6.0)
                },
                crate::ground::tiles::PlacedObject {
                    looks: looks(&[], "ASHFORD"),
                    ..at("bvill014", 4.0, 1.0, 6.0)
                },
            ];
        }
        if (tx, tz) == (7, 0) {
            return vec![at("ranged", 1.0, 1.0, 1.0), at("ranged", 7.0, 1.0, 1.0)];
        }
        if (tx, tz) != (0, 0) {
            return Vec::new();
        }
        vec![
            at("bfarm001", 1.0, 1.0, 2.0),
            at("bfarm001", 5.0, 6.0, 2.0),
            at("bband001", 9.0, 1.0, 3.0),
            at("nowhere", 9.0, 1.0, 3.0),
        ]
    }
    fn object_recipe(&self, kind: &str) -> Option<std::sync::Arc<super::recipe::Recipe>> {
        self.0.get(kind).cloned()
    }
    /// The fixture's images.
    fn object_image(&self, id: &str) -> Option<std::sync::Arc<super::images::Image>> {
        super::images::images(&wanderdelve_source::package::Package::read(&stock_objects()).unwrap())
            .unwrap()
            .remove(id)
            .map(std::sync::Arc::new)
    }
    /// The fixture's barks and sheets, each a 2 by 2 picture.
    fn object_picture(&self, key: &str) -> Option<std::sync::Arc<super::pictures::Picture>> {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([90, 120, 60, 255]))
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        Some(std::sync::Arc::new(super::pictures::Picture {
            use_: fixture_uses(key)?,
            bytes,
        }))
    }
}

#[test]
fn a_tiles_copies_go_with_each_kinds_mesh_made_once() {
    let recipes = stock_recipes()
        .unwrap()
        .into_iter()
        .map(|(id, r)| (id, std::sync::Arc::new(r)))
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes));
    let mut built = crate::passes::objects::Kept::default();
    let made = crate::passes::objects::make(&source, (0, 0), &mut built);
    let kinds: Vec<&str> = made.meshes.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(kinds, ["bfarm001", "bband001"], "the unknown kind isn't drawn");
    assert_eq!(made.copies[1].0, "bfarm001");
    let bales = &made.copies[1].1;
    assert_eq!(bales.len(), 2);
    assert_eq!((bales[0].foot, bales[0].yaw), ([1.0, 2.0, 10.0], 0.5));
    let reach = |c: &crate::passes::objects::Copy| c.out_to;
    assert_eq!(
        (reach(&bales[0]), reach(&bales[1])),
        (crate::passes::objects::SMALL_FT, crate::passes::objects::LARGE_FT),
        "12 ft tall as placed is large"
    );
    let again = crate::passes::objects::make(&source, (0, 0), &mut built);
    assert!(again.meshes.is_empty(), "each kind's mesh is made once");
    assert!(
        crate::passes::objects::make(&source, (1, 0), &mut built)
            .copies
            .is_empty()
    );
}

#[test]
fn holes_take_out_what_the_old_client_takes_out() {
    let recipes = stock_recipes().unwrap();
    // The old client's play meshes' enclosed volume and surface area, which don't hang on how
    // each cuts the faces into triangles.
    let theirs = [
        ("bhome007", 9.078143868252928, 39.90702515086244),
        ("bwood011", 27.74986156108692, 65.21466228719909),
        ("bfort002", 3.827615755158426, 20.27388749266542),
        ("bfort005", 21.53976839359584, 113.1689133510132),
        ("b1b2tcrz", 23.760003161331113, 104.36000573873525),
        ("bcoas008", 2.329209833082961, 23.79402712599943),
        ("b0ciijyg", 5.093538737999917, 39.08738554328158),
        ("b136ooz6", 0.7481956803389701, 8.656620598918686),
    ];
    for (id, volume, area) in theirs {
        assert!(recipes[id].pieces.iter().any(|p| p.cut), "{id} has a hole");
        let mesh = super::build::object_mesh(&recipes[id], &[]).unwrap();
        let (mut v, mut a) = (0.0, 0.0);
        for t in mesh.positions.chunks(3) {
            let [p, q, r] = [t[0], t[1], t[2]].map(|c| glam::DVec3::from_array(c.map(f64::from)));
            v += p.dot(q.cross(r)) / 6.0;
            a += (q - p).cross(r - p).length() / 2.0;
        }
        assert!(
            (v - volume).abs() < 1e-3 * volume,
            "{id}: volume {v}, theirs {volume}"
        );
        assert!((a - area).abs() < 1e-3 * area, "{id}: area {a}, theirs {area}");
    }
}

#[test]
fn a_large_lofi_copy_is_drawn_whole_near_and_lofi_far() {
    use crate::passes::objects::{FADE_FT, LARGE_FT, LOFI_FT, SMALL_FT, make};
    let mut bale = stock_recipes().unwrap().remove("bfarm001").unwrap();
    bale.lofi = true;
    let recipes = [("bfarm001".to_string(), std::sync::Arc::new(bale))].into();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes));
    let made = make(&source, (0, 0), &mut Default::default());
    let kinds: Vec<&str> = made.meshes.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(kinds, ["bfarm001", "bfarm001#lofi"]);
    let reaches = |kind: &str| -> Vec<[f32; 3]> {
        let copies = &made.copies.iter().find(|(k, _)| k == kind).unwrap().1;
        copies.iter().map(|c| [c.from, c.out_from, c.out_to]).collect()
    };
    assert_eq!(
        reaches("bfarm001"),
        [
            [0.0, SMALL_FT - FADE_FT, SMALL_FT],
            [0.0, LOFI_FT, LOFI_FT + FADE_FT]
        ],
        "the small one isn't lo-fi; the large one fades away past LOFI_FT"
    );
    assert_eq!(
        reaches("bfarm001#lofi"),
        [[LOFI_FT + FADE_FT, LARGE_FT - FADE_FT, LARGE_FT]],
        "in as the whole one goes"
    );
}

#[test]
fn tubes_are_built_as_the_old_client_builds_them_normals_and_all() {
    let recipes = stock_recipes().unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("tubes.json")).unwrap()).unwrap();
    for (id, both) in theirs.as_object().unwrap() {
        assert!(
            recipes[id].pieces.iter().any(|p| p.kind == "tubes"),
            "{id} has tubes"
        );
        let ours = object_mesh(&recipes[id], &[]).unwrap();
        let mesh = &both["mesh"];
        same_as_theirs(id, &ours, mesh);
        let normal = worst(
            ours.normals.iter().flatten().copied(),
            mesh["normal"].as_array().unwrap(),
        );
        assert!(normal < 1e-4, "{id}: normals off by {normal}");
    }
}

/// The fixture's barks and sheets, as stock-objects has them.
fn fixture_uses(key: &str) -> Option<super::pictures::Use> {
    use super::pictures::Use;
    match key {
        "bark:palm" | "bark:ridged" => Some(Use::Bark { size: [4.0, 8.0] }),
        "bark:charred" => Some(Use::Bark { size: [3.0, 6.0] }),
        "sheet:palm" | "sheet:broadleaf" | "sheet:charred" => Some(Use::Sheet { columns: 2, rows: 2 }),
        _ => None,
    }
}

#[test]
fn barked_tubes_and_cards_are_built_as_the_old_client_builds_them() {
    pictured_as_theirs("pictures.json", false);
}

#[test]
fn lofi_trees_thin_their_tubes_and_cards_as_the_old_client_does() {
    pictured_as_theirs("pictures-lofi.json", true);
}

/// The fixture's objects, or their lo-fi renditions, built as the old client builds them in
/// `file`: their pictured sets and their plain mesh.
fn pictured_as_theirs(file: &str, lofi: bool) {
    let recipes = stock_recipes().unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join(file)).unwrap()).unwrap();
    for (id, both) in theirs.as_object().unwrap() {
        let recipe = if lofi {
            let rendition = super::lofi::lofi_recipe(&recipes[id]);
            assert_eq!(rendition.is_none(), both.is_null(), "{id}: a rendition");
            let Some(rendition) = rendition else {
                continue;
            };
            rendition
        } else {
            recipes[id].clone()
        };
        let ours = super::pictures::picture_sets(&recipe, &[], &fixture_uses);
        let sets = both["pictures"].as_array().unwrap();
        assert_eq!(ours.len(), sets.len(), "{id}: sets");
        for (set, their) in ours.iter().zip(sets) {
            let (kind, name) = their["picture"].as_object().unwrap().iter().next().unwrap();
            assert_eq!(set.picture, format!("{kind}:{}", name.as_str().unwrap()), "{id}");
            let at = |n: &str| their[n].as_array().unwrap().clone();
            let flipped: Vec<serde_json::Value> = at("uv")
                .chunks(2)
                .flat_map(|uv| [uv[0].clone(), (1.0 - uv[1].as_f64().unwrap()).into()])
                .collect();
            for (what, off) in [
                (
                    "positions",
                    worst(set.positions.iter().flatten().copied(), &at("position")),
                ),
                (
                    "normals",
                    worst(set.normals.iter().flatten().copied(), &at("normal")),
                ),
                ("uvs", worst(set.uvs.iter().flatten().copied(), &flipped)),
                (
                    "colors",
                    worst(set.colors.iter().flatten().copied(), &at("color")),
                ),
            ] {
                assert!(off < 1e-3, "{id} {}: {what} off by {off}", set.picture);
            }
        }
        // Their plain pieces are in the object's mesh as before.
        let mesh = object_mesh(&recipe, &[]);
        assert_eq!(mesh.is_some(), !both["mesh"].is_null(), "{id}: mesh");
        if let Some(mesh) = mesh {
            same_as_theirs(id, &mesh, &both["mesh"]);
        }
    }
}

#[test]
fn a_tree_is_drawn_by_its_pictured_parts_each_picture_decoded_once() {
    let recipes = stock_recipes()
        .unwrap()
        .into_iter()
        .map(|(id, r)| (id, std::sync::Arc::new(r)))
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes));
    let mut kept = crate::passes::objects::Kept::default();
    let made = crate::passes::objects::make(&source, (2, 0), &mut kept);
    let parts: Vec<(&str, Vec<Option<&str>>)> = made
        .meshes
        .iter()
        .map(|(kind, parts)| {
            let wears = parts.iter().map(|p| match &p.wears {
                crate::passes::objects::Wears::Picture(key) => Some(key.as_str()),
                _ => None,
            });
            (kind.as_str(), wears.collect())
        })
        .collect();
    assert_eq!(
        parts,
        [
            ("b06ehn4o", vec![Some("bark:palm"), Some("sheet:palm")]),
            ("b1gvz6c3", vec![None, Some("sheet:broadleaf")]),
        ]
    );
    let decoded: Vec<(&str, [u32; 2], usize)> = made
        .pictures
        .iter()
        .map(|p| (p.key.as_str(), p.size, p.levels.len()))
        .collect();
    assert_eq!(
        decoded,
        [
            ("bark:palm", [2, 2], 2),
            ("sheet:palm", [2, 2], 2),
            ("sheet:broadleaf", [2, 2], 2)
        ]
    );
    assert_eq!(made.copies.len(), 2, "both are drawn");
    let again = crate::passes::objects::make(&source, (2, 0), &mut kept);
    assert!(again.meshes.is_empty() && again.pictures.is_empty());
}

#[test]
fn images_are_coloured_as_the_old_client_colours_them() {
    let images =
        super::images::images(&wanderdelve_source::package::Package::read(&stock_objects()).unwrap())
            .unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("images.json")).unwrap()).unwrap();
    let colors: Vec<&str> = theirs["colors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    for id in ["biblock0", "bi0lpqm0"] {
        let ours = images[id].rgba(&colors);
        let want: Vec<u8> = theirs[id]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(ours, want, "{id}");
    }
    assert_eq!(
        (images["biblock0"].kind.as_str(), images["biblock0"].size()),
        ("tiled", 64)
    );
}

#[test]
fn tiled_pieces_are_laid_as_the_old_client_lays_them() {
    let recipes = stock_recipes().unwrap();
    let images =
        super::images::images(&wanderdelve_source::package::Package::read(&stock_objects()).unwrap())
            .unwrap();
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("tiled.json")).unwrap()).unwrap();
    for (id, sets) in theirs.as_object().unwrap() {
        let recipe = &recipes[id];
        let ours = super::tiled::tiled_sets(recipe, &|image| images.contains_key(image));
        let sets = sets.as_array().unwrap();
        assert_eq!(ours.len(), sets.len(), "{id}: sets");
        for (set, their) in ours.iter().zip(sets) {
            assert_eq!(set.image, their["image"].as_str().unwrap(), "{id}");
            let at = |n: &str| their[n].as_array().unwrap().clone();
            if recipe.pieces.iter().any(|p| p.cut) {
                // Holes are cut by a different method, which splits the faces differently: what's
                // left has the same area.
                let area = |p: &[f64]| -> f64 {
                    p.chunks(9)
                        .map(|t| {
                            let v = |k: usize| glam::DVec3::new(t[k], t[k + 1], t[k + 2]);
                            (v(3) - v(0)).cross(v(6) - v(0)).length() / 2.0
                        })
                        .sum()
                };
                let ours: Vec<f64> = set.positions.iter().flatten().map(|&v| f64::from(v)).collect();
                let theirs: Vec<f64> = at("position").iter().map(|v| v.as_f64().unwrap()).collect();
                let (a, b) = (area(&ours), area(&theirs));
                assert!((a - b).abs() < 0.01 * b, "{id}: area {a}, theirs {b}");
                continue;
            }
            for (what, off) in [
                (
                    "positions",
                    worst(set.positions.iter().flatten().copied(), &at("position")),
                ),
                (
                    "normals",
                    worst(set.normals.iter().flatten().copied(), &at("normal")),
                ),
                ("uvs", worst(set.uvs.iter().flatten().copied(), &at("uv"))),
                ("jitter", worst(set.jitter.iter().copied(), &at("jitter"))),
            ] {
                assert!(off < 1e-3, "{id}: {what} off by {off}");
            }
        }
    }
}

#[test]
fn tiled_kinds_wear_overlays_their_images_in_their_own_colours_made_once_a_kind() {
    use crate::passes::objects::Wears;
    let recipes: std::collections::HashMap<_, _> = stock_recipes()
        .unwrap()
        .into_iter()
        .map(|(id, r)| (id, std::sync::Arc::new(r)))
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes.clone()));
    let mut kept = crate::passes::objects::Kept::default();
    let made = crate::passes::objects::make(&source, (3, 0), &mut kept);
    let parts: Vec<(&str, Vec<&Wears>)> = made
        .meshes
        .iter()
        .map(|(kind, parts)| (kind.as_str(), parts.iter().map(|p| &p.wears).collect()))
        .collect();
    let overlay = |key: &str| Wears::Overlay(key.into());
    assert_eq!(
        parts,
        [
            ("bmill002", vec![&Wears::Plain, &overlay("bmill002@bithtch0")]),
            ("bmill010", vec![&Wears::Plain, &overlay("bmill010@bithtch0")]),
        ]
    );
    let thatch =
        &super::images::images(&wanderdelve_source::package::Package::read(&stock_objects()).unwrap())
            .unwrap()["bithtch0"];
    for (picture, kind) in made.pictures.iter().zip(["bmill002", "bmill010"]) {
        assert_eq!(picture.key, format!("{kind}@bithtch0"));
        assert!(picture.crisp, "{kind}: drawn crisp");
        assert_eq!(picture.levels, [thatch.rgba(&recipes[kind].colors(&[]))]);
    }
    assert_eq!(made.pictures.len(), 2);
    let overlaid = &made.meshes[0].1[1].corners;
    assert!(
        overlaid.iter().all(|c| c.edge_on == 0.1),
        "each corner carries its jitter"
    );
}

#[test]
fn decals_are_laid_on_their_faces_as_the_old_client_lays_them() {
    let theirs: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture().join("decals.json")).unwrap()).unwrap();
    let recipe: super::recipe::Recipe = serde_json::from_value(theirs["object"].clone()).unwrap();
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut images = Vec::new();
    for piece in recipe.pieces.iter().filter(|p| !p.cut) {
        for decal in piece.decals.iter().filter(|d| d.image != "gone0000") {
            let Some((corners, normal)) = super::decals::spot_corners(piece, &decal.spot) else {
                continue;
            };
            images.push(decal.image.as_str());
            for k in [0, 1, 2, 0, 2, 3] {
                positions.extend(corners[k].as_vec3().to_array());
                normals.extend(normal.as_vec3().to_array());
            }
        }
    }
    let want: Vec<&str> = theirs["images"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(images, want);
    let at = |n: &str| theirs[n].as_array().unwrap().clone();
    assert!(worst(positions.into_iter(), &at("position")) < 1e-3, "positions");
    assert!(worst(normals.into_iter(), &at("normal")) < 1e-3, "normals");

    let sets = super::decals::decal_sets(&recipe, &|id| id != "gone0000");
    let by_image: Vec<(&str, usize)> = sets
        .iter()
        .map(|s| (s.image.as_str(), s.positions.len() / 6))
        .collect();
    assert_eq!(by_image, [("bihqgk08", 4), ("bi0lpqm0", 3)]);
}

#[test]
fn decals_are_overlays_in_their_kinds_colours() {
    use crate::passes::objects::Wears;
    let recipes: std::collections::HashMap<_, _> = stock_recipes()
        .unwrap()
        .into_iter()
        .map(|(id, r)| (id, std::sync::Arc::new(r)))
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes.clone()));
    let made = crate::passes::objects::make(&source, (4, 0), &mut Default::default());
    let (kind, parts) = &made.meshes[0];
    let overlay = parts.last().unwrap();
    assert_eq!(overlay.wears, Wears::Overlay("b0e0c5ed@bihqgk08".into()));
    assert_eq!(overlay.corners.len(), 6, "one decal, two triangles");
    assert!(
        overlay.corners.iter().all(|c| c.edge_on == 0.0),
        "decals don't jitter"
    );
    let sign = &super::images::images(&wanderdelve_source::package::Package::read(&stock_objects()).unwrap())
        .unwrap()["bihqgk08"];
    assert_eq!(made.pictures.len(), 1);
    assert_eq!(made.pictures[0].levels, [sign.rgba(&recipes[kind].colors(&[]))]);
}

#[test]
fn signs_are_lettered_as_the_old_client_letters_them() {
    let theirs: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(fixture().join("lettering.json")).unwrap()).unwrap();
    for case in theirs {
        let text = case["text"].as_str().unwrap();
        let (w, h) = (case["width"].as_f64().unwrap(), case["height"].as_f64().unwrap());
        assert_eq!(
            super::lettering::sign_text(text),
            case["says"].as_str().unwrap(),
            "{text:?}"
        );
        let ours = super::lettering::layout_text(text, w, h);
        let on: Vec<[i64; 2]> = serde_json::from_value(case["on"].clone()).unwrap();
        let want = super::lettering::Layout {
            cols: case["cols"].as_i64().unwrap(),
            rows: case["rows"].as_i64().unwrap(),
            on,
        };
        assert_eq!(ours, want, "{text:?} in {w} by {h}");
    }
}

#[test]
fn signs_show_their_words_in_their_ink() {
    use crate::passes::objects::Wears;
    let recipes: std::collections::HashMap<_, _> = stock_recipes()
        .unwrap()
        .into_iter()
        .map(|(id, r)| (id, std::sync::Arc::new(r)))
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes.clone()));
    let made = crate::passes::objects::make(&source, (5, 0), &mut Default::default());
    let signs: Vec<&Wears> = made.meshes[0]
        .1
        .iter()
        .map(|p| &p.wears)
        .filter(|w| **w != Wears::Plain)
        .collect();
    let overlay = |key: &str| Wears::Overlay(key.into());
    assert_eq!(signs, [&overlay("bvill014#sign0"), &overlay("bvill014#sign1")]);
    let recipe = &recipes["bvill014"];
    let texts: Vec<&super::decals::Text> = recipe.pieces.iter().flat_map(|p| &p.texts).collect();
    for (sign, text) in made.pictures.iter().zip(texts) {
        let layout = super::lettering::layout_text(&text.text, text.spot.size[0], text.spot.size[1]);
        assert_eq!(sign.size, [layout.cols as u32, layout.rows as u32]);
        // Ink 7 is black.
        assert_eq!(sign.levels, [layout.rgba([0, 0, 0])], "{}", text.text);
    }
    assert_eq!(made.pictures.len(), 2);
}

/// A fence: a post where it starts, a panel each segment, and an end post past the last.
fn fence() -> super::recipe::Recipe {
    super::recipe::Recipe::parse(
        br##"{"palette": [{"color": "#806040"}], "step": [4, 0, 0], "pieces": [
            {"type": "box", "size": [0.5, 4, 0.5], "at": [0, 2, 0], "turn": [0, 0, 0]},
            {"type": "box", "size": [4, 1, 0.25], "at": [2, 2, 0], "turn": [0, 0, 0], "repeat": "each"},
            {"type": "box", "size": [0.5, 4, 0.5], "at": [4, 2, 0], "turn": [0, 0, 0], "repeat": "end"}]}"##,
    )
    .unwrap()
}

#[test]
fn a_repeating_object_puts_its_pieces_a_step_apart_each_segment_and_its_end_past_the_last() {
    let fence = fence();
    let at = |r: &super::recipe::Recipe| r.pieces.iter().map(|p| p.at[0]).collect::<Vec<_>>();
    assert_eq!(at(&fence.repeated(1)), [0.0, 2.0, 4.0], "as it is");
    assert_eq!(at(&fence.repeated(0)), [0.0, 2.0, 4.0], "as for one");
    assert_eq!(at(&fence.repeated(3)), [0.0, 2.0, 6.0, 10.0, 12.0]);
    let still = super::recipe::Recipe {
        step: None,
        ..fence.clone()
    };
    assert_eq!(at(&still.repeated(3)), [0.0, 2.0, 4.0], "no step, no repeats");

    let mut recipes = std::collections::HashMap::new();
    recipes.insert("fence".to_string(), std::sync::Arc::new(fence));
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes));
    let made = crate::passes::objects::make(&source, (8, 0), &mut Default::default());
    let corners = |kind: &str| {
        let parts = &made.meshes.iter().find(|(k, _)| k == kind).unwrap().1;
        parts.iter().map(|p| p.corners.len()).sum::<usize>()
    };
    // A box is 36 corners: three pieces for one segment, five for three.
    assert_eq!((corners("fence"), corners("fence~~~3")), (3 * 36, 5 * 36));
}

#[test]
fn placed_objects_wear_their_own_colours_and_wording_sharing_a_mesh_where_they_look_alike() {
    use crate::passes::objects::Wears;
    let recipes: std::collections::HashMap<_, _> = stock_recipes()
        .unwrap()
        .into_iter()
        .map(|(id, r)| (id, std::sync::Arc::new(r)))
        .collect();
    let source: crate::ground::loader::Shared = std::sync::Arc::new(Placed(recipes.clone()));
    let made = crate::passes::objects::make(&source, (6, 0), &mut Default::default());
    let kinds: Vec<&str> = made.meshes.iter().map(|(k, _)| k.as_str()).collect();
    let (plain, red, ashford) = (
        "bvill014",
        "bvill014~#aa2020~east=OAKBY",
        "bvill014~~east=ASHFORD",
    );
    assert_eq!(kinds, [plain, red, ashford]);
    let copies: Vec<(&str, usize)> = made.copies.iter().map(|(k, c)| (k.as_str(), c.len())).collect();
    assert_eq!(
        copies,
        [(plain, 1), (red, 2), (ashford, 1)],
        "the two alike share one mesh"
    );

    // The red one's wood, its first palette parameter, is red; the rest keep the kind's colours.
    let colors = |kind: &str| -> Vec<[f32; 3]> {
        let parts = &made.meshes.iter().find(|(k, _)| k == kind).unwrap().1;
        let plain = parts.iter().find(|p| p.wears == Wears::Plain).unwrap();
        plain.corners.iter().map(|c| c.color).collect()
    };
    let recipe = &recipes["bvill014"];
    let built = |params: &[String]| super::build::object_mesh(recipe, params).unwrap().colors;
    assert_eq!(colors(red), built(&["#aa2020".to_string()]));
    assert_ne!(colors(red), colors(plain));
    assert_eq!(colors(plain), built(&[]));
    assert_eq!(colors(ashford), built(&[]));

    // Each sign says what its placement gives its name, or its own words.
    let texts: Vec<&super::decals::Text> = recipe.pieces.iter().flat_map(|p| &p.texts).collect();
    let east = texts.iter().find(|t| t.name == "east").unwrap();
    let lettered = |says: &str| super::lettering::layout_text(says, east.spot.size[0], east.spot.size[1]);
    let sign = |kind: &str| {
        made.pictures
            .iter()
            .find(|p| p.key.starts_with(kind) && p.key.ends_with("#sign0"))
            .unwrap()
    };
    let n = recipe
        .pieces
        .iter()
        .flat_map(|p| &p.texts)
        .position(|t| t.name == "east")
        .unwrap();
    assert_eq!(n, 0, "the east sign is the first");
    assert_eq!(
        sign(&format!("{red}#")).size,
        [lettered("OAKBY").cols as u32, lettered("OAKBY").rows as u32]
    );
    assert_eq!(
        sign(&format!("{red}#")).levels,
        [lettered("OAKBY").rgba([0, 0, 0])]
    );
    assert_eq!(
        sign(&format!("{ashford}#")).levels,
        [lettered("ASHFORD").rgba([0, 0, 0])]
    );
    assert_eq!(
        sign(&format!("{plain}#")).levels,
        [lettered(&east.text).rgba([0, 0, 0])]
    );
}

#[test]
fn a_flowing_surfaces_strips_of_four_numbers_a_point_read_beside_leafsets() {
    let recipe = super::recipe::Recipe::parse(
        br##"{"palette": [{"color": "#3060a0"}], "pieces": [{"type": "flowingSurface", "size": [1, 1, 1], "at": [0, 0, 0],
            "strips": [[[-8.3, 40, -6, 0.6], [-8.1, 24, -3.6, 0.6]]]}]}"##,
    )
    .unwrap();
    assert!(recipe.pieces[0].leafset_strips().iter().all(Vec::is_empty));
}

#[test]
fn the_catalogue_keeps_each_variant_set_by_its_collection_and_name() {
    let catalogue = super::Catalogue::read(&crate::testworld::assets()).unwrap();
    assert_eq!(
        catalogue.sets["stock-objects:stones/rock"],
        [
            "stock-objects:b0ewinqf",
            "stock-objects:b0tnf6fk",
            "stock-objects:b0txes4j",
            "stock-objects:b0uhdzih",
            "stock-objects:b0vbcsle",
            "stock-objects:b0xt97u5",
            "stock-objects:b18bforg"
        ]
    );
    assert!(
        catalogue.sets["stock-objects:stones/rock"]
            .iter()
            .all(|k| catalogue.recipes.contains_key(k))
    );
    assert!(
        !catalogue.sets.contains_key("stock-objects:sacred/"),
        "no set without a name"
    );
}

#[test]
fn a_piece_whose_picture_is_missing_is_drawn_in_its_own_colour() {
    use super::pictures::{Use, bare_where_missing, picture_sets};
    let tube = super::tubes::pack_tube(&super::tubes::Tube {
        parent: None,
        points: vec![[0.0, 0.0, 0.0, 0.5], [0.0, 2.0, 0.0, 0.5]],
    });
    let recipe = super::recipe::Recipe::parse(
        format!(
            r##"{{"palette": [{{"color": "#806040"}}], "pieces": [
                {{"type": "tubes", "size": [1, 2, 1], "at": [0, 1, 0], "bark": "ridged", "tubes": ["{tube}"]}},
                {{"type": "leafset", "size": [1, 1, 1], "at": [0, 0, 0], "sheet": "fir", "cell": 0,
                  "strips": [[[0, 0, 0, 1, 0], [0, 1, 0, 1, 0]]]}}]}}"##
        )
        .as_bytes(),
    )
    .unwrap();
    assert!(
        super::build::object_mesh(&recipe, &[]).is_none(),
        "both wear pictures"
    );
    let none = |_: &str| None;
    let bare = bare_where_missing(&recipe, &none);
    let mesh = super::build::object_mesh(&bare, &[]).unwrap();
    assert!(mesh.positions.iter().any(|p| p[1] > 1.5), "the tube");
    assert!(mesh.positions.iter().any(|p| p[1] < 0.5), "and the leaves");
    // Only what's missing goes bare.
    let bark = |key: &str| (key == "bark:ridged").then_some(Use::Bark { size: [2.0, 2.0] });
    let bare = bare_where_missing(&recipe, &bark);
    assert_eq!(picture_sets(&bare, &[], &bark).len(), 1);
    assert_eq!(
        (bare.pieces[0].bark.as_deref(), &bare.pieces[1].sheet),
        (Some("ridged"), &None)
    );
    let all = |key: &str| bark(key).or(Some(Use::Sheet { columns: 1, rows: 1 }));
    assert!(matches!(
        bare_where_missing(&recipe, &all),
        std::borrow::Cow::Borrowed(_)
    ));
}

#[test]
fn a_piece_can_be_ground_or_a_mark_and_is_neither_unless_it_says() {
    let recipe: super::recipe::Recipe = serde_json::from_value(serde_json::json!({
        "palette": [{"color": "#808080"}],
        "pieces": [
            {"type": "dome", "size": [4, 1, 4], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 0, "ground": true},
            {"type": "polygon", "size": [2, 0.1, 2], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 0, "mark": true},
            {"type": "box", "size": [1, 1, 1], "at": [0, 0.5, 0], "turn": [0, 0, 0], "color": 0}
        ]
    }))
    .unwrap();
    let flags: Vec<(bool, bool)> = recipe.pieces.iter().map(|p| (p.ground, p.mark)).collect();
    assert_eq!(flags, [(true, false), (false, true), (false, false)]);
}

#[test]
fn pictured_pieces_and_tiled_images_carry_their_pieces_glow() {
    use super::pictures::{Use, picture_sets};
    let tube = super::tubes::pack_tube(&super::tubes::Tube {
        parent: None,
        points: vec![[0.0, 0.0, 0.0, 0.5], [0.0, 2.0, 0.0, 0.5]],
    });
    let recipe = super::recipe::Recipe::parse(
        format!(
            r##"{{"palette": [{{"color": "#806040"}}], "pieces": [
                {{"type": "tubes", "size": [1, 2, 1], "at": [0, 1, 0], "bark": "ridged", "tubes": ["{tube}"], "glow": 0.6}},
                {{"type": "leafset", "size": [1, 1, 1], "at": [0, 0, 0], "sheet": "fir", "cell": 0,
                  "strips": [[[0, 0, 0, 1, 0], [0, 1, 0, 1, 0]]]}},
                {{"type": "box", "size": [2, 2, 2], "at": [4, 1, 0], "glow": 0.4,
                  "tile": {{"image": "biblock0", "every": 1}}}}]}}"##
        )
        .as_bytes(),
    )
    .unwrap();
    let uses = |key: &str| {
        Some(if key.starts_with("bark:") {
            Use::Bark { size: [1.0, 1.0] }
        } else {
            Use::Sheet { columns: 1, rows: 1 }
        })
    };
    let sets = picture_sets(&recipe, &[], &uses);
    let bark = sets.iter().find(|s| s.picture.starts_with("bark:")).unwrap();
    assert!(!bark.glow.is_empty() && bark.glow.iter().all(|&g| (g - 0.6).abs() < 1e-6));
    let leaves = sets.iter().find(|s| s.picture.starts_with("sheet:")).unwrap();
    assert_eq!(leaves.glow.len(), leaves.positions.len());
    assert!(leaves.glow.iter().all(|&g| g == 0.0));
    let tiled = super::tiled::tiled_sets(&recipe, &|_| true);
    assert!(!tiled[0].glow.is_empty() && tiled[0].glow.iter().all(|&g| (g - 0.4).abs() < 1e-6));
    let out = picture_sets(&recipe.out(), &[], &uses);
    assert!(
        out.iter().all(|s| s.glow.iter().all(|&g| g == 0.0)),
        "with its light out"
    );
}
