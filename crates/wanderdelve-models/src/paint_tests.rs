use serde_json::{Map, Value, json};

use super::paint::{Painter, ShaderMark};

fn painter(areas: Value, groups: Value) -> Painter {
    let colors: Map<String, Value> =
        serde_json::from_value(json!({"coat": "#804020", "ink": "#101010"})).unwrap();
    let pattern = json!({ "areas": areas });
    Painter::new(Some(&pattern), &colors, groups.as_object().unwrap(), 1.0, 7)
}

#[test]
fn a_coloration_names_its_areas_and_those_its_groups_hold() {
    let p = painter(
        json!({"coat": "coat", "ears": null}),
        json!({"coat": ["back", "belly"]}),
    );
    assert!(p.names("coat"));
    assert!(p.names("belly"), "a group's area");
    assert!(!p.names("ears"), "left empty");
    assert!(!p.names("tail"));
}

#[test]
fn the_shader_draws_an_areas_spots_patches_and_stripes_and_the_rest_are_painted() {
    let p = painter(
        json!({"coat": {"color": "coat", "marks": [
            {"kind": "speckled", "color": "ink", "amount": 0.2},
            {"kind": "stripes", "style": "bands", "color": "ink", "width": 0.1, "gap": 0.3, "across": "horizontal"},
            {"kind": "spots", "color": "ink", "size": 0.1, "amount": 0.6},
            {"kind": "patches", "color": "ink"},
        ]}}),
        json!({}),
    );
    let marks = p.shader_marks_of("coat");
    assert_eq!(marks.len(), 2, "the shader's first two");
    assert_eq!(marks[0].style, 10, "bands are the third stripe style");
    assert!((marks[0].scale - 0.4).abs() < 1e-9 && (marks[0].a - 0.25).abs() < 1e-9);
    assert!((marks[0].b - 10.0).abs() < 1e-9, "running across");
    assert_eq!(marks[1].style, 1);
    assert!((marks[1].a - 0.95).abs() < 1e-9, "spots cover at most 95%");
    assert_ne!(marks[0].seed, marks[1].seed);
}

#[test]
fn tattoos_and_angular_bands_are_the_last_stripe_styles() {
    let p = painter(
        json!({"skin": {"color": "skin", "marks": [
            {"kind": "stripes", "style": "angular", "color": "ink"},
            {"kind": "stripes", "style": "tattoo", "color": "ink"},
        ]}}),
        json!({}),
    );
    let marks = p.shader_marks_of("skin");
    assert_eq!((marks[0].style, marks[1].style), (13, 14));
}

#[test]
fn seams_and_cracks_are_lines_the_shader_draws_round_pieces_of_skin() {
    let p = painter(
        json!({"skin": {"color": "skin", "marks": [
            {"kind": "seams", "color": "thread", "width": 0.01, "gap": 0.09},
            {"kind": "cracks", "color": "glow", "width": 0.01, "gap": 0.04, "break": 0.3},
        ]}}),
        json!({}),
    );
    let marks = p.shader_marks_of("skin");
    assert_eq!((marks[0].style, marks[1].style), (15, 16));
    assert!((marks[0].scale - 0.1).abs() < 1e-9 && (marks[0].a - 0.1).abs() < 1e-9);
    assert!((marks[1].a - 0.2).abs() < 1e-9 && (marks[1].b - 0.3).abs() < 1e-9);
}

#[test]
fn a_tattoos_often_says_how_many_units_wear_it_all_over() {
    let a = |mark: serde_json::Value| {
        let p = painter(json!({"skin": {"color": "skin", "marks": [mark]}}), json!({}));
        p.shader_marks_of("skin")[0].a
    };
    let all = a(json!({"kind": "stripes", "style": "tattoo", "color": "ink", "width": 0.02, "gap": 0.08}));
    assert!((all - 0.2).abs() < 1e-9, "{all}");
    // A third wear it all over: seven tenths left out, two to a step past the width.
    let third = a(
        json!({"kind": "stripes", "style": "tattoo", "color": "ink", "width": 0.02, "gap": 0.08, "often": 0.33}),
    );
    assert!((third - 14.2).abs() < 1e-9, "{third}");
    // Other stripes take no often.
    let bands = a(
        json!({"kind": "stripes", "style": "bands", "color": "ink", "width": 0.02, "gap": 0.08, "often": 0.33}),
    );
    assert!((bands - 0.2).abs() < 1e-9, "{bands}");
}

#[test]
fn a_mark_left_to_the_shader_isnt_painted_in() {
    let p = painter(
        json!({"coat": {"color": "coat", "marks": [{"kind": "patches", "color": "ink", "amount": 1.0, "size": 5.0}]}}),
        json!({}),
    );
    let coat = [128.0 / 255.0, 64.0 / 255.0, 32.0 / 255.0];
    let plain = p.paint_marked("coat", 1.0, [0.3, 0.2, 0.1], false);
    assert!(
        plain.iter().zip(coat).all(|(a, b)| (a - b).abs() < 1e-9),
        "{plain:?}"
    );
}

#[test]
fn a_mark_packs_its_color_style_size_and_numbers_for_a_corner() {
    let m = ShaderMark {
        style: 8,
        color: [1.0, 0.5, 0.0],
        scale: 0.5,
        a: 0.25,
        b: 20.5,
        seed: 3.0,
    };
    let [color, scale, halves, seed] = m.packed(2.0);
    assert_eq!(color, 255 | (128 << 8) | (8 << 24));
    assert_eq!(f32::from_bits(scale), 1.0);
    // Sixteen-bit fractions of 32, near enough for the shader.
    let back = |v: u32| f64::from(v) / 65535.0 * 32.0;
    assert!((back(halves & 0xffff) - 0.25).abs() < 1e-3);
    assert!((back(halves >> 16) - 20.5).abs() < 1e-3);
    assert_eq!(seed, 3);
}
