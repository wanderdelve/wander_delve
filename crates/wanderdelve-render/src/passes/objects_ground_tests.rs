use serde_json::json;
use wanderdelve_ground::Slab;

use super::{COPY_WORDS, Copy, Under, under_of};
use crate::ground::tiles::TileSource;
use crate::objects::build::{Lying, MARK, ground_mesh, object_mesh};
use crate::objects::recipe::Recipe;

/// Ground rising a quarter foot a foot east, with a 16 ft slab 10 ft up at x and z 0 to 16.
struct Hill;

impl TileSource for Hill {
    fn tile(&self, _tx: i64, _tz: i64) -> Option<wanderdelve_ground::DrawnTile> {
        None
    }

    fn ground_height(&self, x: f64, _z: f64) -> Option<f64> {
        Some(x * 0.25)
    }

    fn plate_slabs(&self, px: i64, pz: i64) -> Vec<Slab> {
        if (px, pz) != (0, 0) {
            return Vec::new();
        }
        let slab = json!({
            "at": [0, 10, 0], "turn": [0, 0, 0], "outline": [[0, 0], [16, 0], [16, 16], [0, 16]],
            "thickness": 1, "surface": {"color": "#a05030"},
        });
        vec![Slab::read(slab).unwrap()]
    }
}

#[test]
fn the_shader_reads_the_copies_as_they_are_laid_out() {
    let source = include_str!("ground_pieces.wgsl");
    let words = |field: usize| field / 4;
    for (name, at) in [
        ("COPY_WORDS", COPY_WORDS),
        ("UNDER_AT", words(std::mem::offset_of!(Copy, under))),
        ("SLOPE_AT", words(std::mem::offset_of!(Copy, slope))),
        ("FLOOR_AT", words(std::mem::offset_of!(Copy, floor))),
    ] {
        let line = format!("const {name}: u32 = {at}u;");
        assert!(source.contains(&line), "the shader has {line}");
    }
    assert_eq!(std::mem::size_of::<Copy>() % 4, 0);
}

#[test]
fn a_copy_finds_the_ground_beneath_and_how_it_slopes() {
    let (under, slope, floor) = under_of(&Hill, [40.0, 10.0, 40.0], false);
    assert_eq!(under[3], Under::Ground as u8 as f32);
    assert!(
        (slope[0] - 0.25).abs() < 1e-4 && slope[1].abs() < 1e-4,
        "{slope:?}"
    );
    assert!(floor.is_none());
}

#[test]
fn a_copy_on_a_slab_takes_its_floor_and_picture() {
    let (under, slope, floor) = under_of(&Hill, [8.0, 10.0, 8.0], false);
    assert_eq!(under[3], Under::Floor as u8 as f32);
    assert_eq!(slope, [0.0, 0.0]);
    let (_, origin, picture) = floor.expect("the slab's picture");
    assert_eq!(origin, [0.0, 0.0]);
    assert!(!picture.rgba.is_empty());
    // Reddish, as the slab's surface is.
    assert!(under[0] > under[2], "{under:?}");
}

#[test]
fn a_copy_off_any_surface_keeps_its_own_colours_and_one_in_a_cave_takes_a_cave_floor() {
    let (under, ..) = under_of(&Hill, [40.0, 30.0, 40.0], false);
    assert_eq!(under[3], Under::Own as u8 as f32);
    let (under, ..) = under_of(&Hill, [40.0, 2.0, 40.0], true);
    assert_eq!(under[3], Under::Floor as u8 as f32);
}

fn recipe() -> Recipe {
    serde_json::from_value(json!({
        "palette": [{"color": "#808080"}, {"color": "#302010"}],
        "pieces": [
            {"type": "dome", "size": [4, 1, 4], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 0, "ground": true},
            {"type": "cylinder", "size": [2, 0.1, 2], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 1, "mark": true},
            {"type": "box", "size": [3, 0.1, 1], "at": [1, 0, 0], "turn": [0, 0, 0], "color": 1, "mark": true},
            {"type": "box", "size": [1, 1, 1], "at": [0, 0.5, 0], "turn": [0, 0, 0], "color": 0}
        ]
    }))
    .unwrap()
}

#[test]
fn ground_pieces_and_marks_are_left_out_of_the_mesh_and_drawn_apart() {
    let recipe = recipe();
    let plain = object_mesh(&recipe, &[]).unwrap();
    // Just the box: its 12 triangles.
    assert_eq!(plain.positions.len(), 36);
    let ground = ground_mesh(&recipe, &[], Lying::Ground).unwrap();
    assert!(ground.edge_on.iter().all(|&on| on == 0.0), "no edge lines");
    assert!(ground.positions.iter().any(|p| p[1] > 0.4), "keeping its shape");
    let marks = ground_mesh(&recipe, &[], Lying::Marks).unwrap();
    assert!(marks.edge_on.iter().all(|&on| on == MARK));
    assert!(marks.normals.iter().all(|n| *n == [0.0, 1.0, 0.0]), "facing up");
    assert!(
        marks.positions.iter().all(|p| p[1].abs() < 0.1),
        "lying at its foot"
    );
}

#[test]
fn a_mark_is_full_in_its_middle_and_fades_out_at_its_outline() {
    let marks = ground_mesh(&recipe(), &[], Lying::Marks).unwrap();
    for (p, d) in marks.positions.iter().zip(&marks.edge_dist) {
        let from_middle = p[0].hypot(p[2]);
        if d[1] == 0.0 && from_middle > 0.99 {
            assert_eq!(d[0], 0.0, "none at the round mark's outline, at {p:?}");
        }
        if from_middle < 0.01 {
            assert_eq!(d[0], 1.0, "full in its middle");
        }
    }
    // The second lies over the first.
    assert!(marks.edge_dist.iter().any(|d| d[1] == 1.0));
    let none = ground_mesh(
        &serde_json::from_value(json!({"palette": [], "pieces": []})).unwrap(),
        &[],
        Lying::Marks,
    );
    assert!(none.is_none());
}

#[test]
fn a_blended_piece_keeps_its_shape_and_colour_and_says_how_high_it_fades() {
    let recipe: Recipe = serde_json::from_value(json!({
        "palette": [{"color": "#ff0000"}],
        "pieces": [
            {"type": "dome", "size": [4, 1, 4], "at": [0, 0, 0], "turn": [0, 0, 0], "color": 0, "blend": 0.4},
            {"type": "box", "size": [1, 1, 1], "at": [0, 0.5, 0], "turn": [0, 0, 0], "color": 0}
        ]
    }))
    .unwrap();
    assert_eq!(recipe.pieces[0].blend, Some(0.4));
    assert_eq!(recipe.pieces[1].blend, None);
    assert_eq!(
        object_mesh(&recipe, &[]).unwrap().positions.len(),
        36,
        "just the box"
    );
    let blended = ground_mesh(&recipe, &[], Lying::Blended).unwrap();
    assert!(blended.edge_dist.iter().all(|d| (d[2] - 0.4).abs() < 1e-6));
    assert!(
        blended.colors.iter().all(|c| c[0] > 0.9 && c[1] < 0.1),
        "its own colour"
    );
    assert!(blended.positions.iter().any(|p| p[1] > 0.4), "keeping its shape");
    assert!(ground_mesh(&recipe, &[], Lying::Ground).is_none());
    assert!(ground_mesh(&recipe, &[], Lying::Marks).is_none());
}
