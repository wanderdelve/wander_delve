use glam::DVec3;

use super::flowing::*;
use super::recipe::Recipe;

fn recipe(piece: &str) -> Recipe {
    let text = format!(
        r##"{{"palette": [{{"color": "#ffffff", "param": true}}, {{"color": "#000000"}}], "pieces": [{{"type": "flowingSurface",
            "size": [1, 1, 1], "at": [0, 5, 0], "turn": [90, 0, 0], {piece}}}]}}"##
    );
    Recipe::parse(text.as_bytes()).unwrap()
}

fn near(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1e-9
}

#[test]
fn a_ribbon_lies_level_across_its_way_and_stretches_its_pattern_where_it_quickens() {
    // Runs 10 ft south, level, 4 ft wide, three times as fast at its end.
    let r =
        recipe(r#""surface": "water", "speed": 2, "quicken": 3, "strips": [[[0, 0, 0, 4], [0, 0, 10, 4]]]"#);
    let corners = flowing_geometry(&r.pieces[0]);
    // Four steps of 2.5 ft, one across, two triangles each.
    assert_eq!(corners.len(), 4 * 6);
    for c in &corners {
        assert!(near(c.normal, DVec3::Y), "{c:?}");
        assert!((c.at.x.abs() - 2.0).abs() < 1e-9);
        assert_eq!((c.mask[1], c.around, c.speed), (1.0, 0.0, [2.0, 0.0]));
    }
    let end = corners.iter().find(|c| c.at.z == 10.0).unwrap();
    // 10 ft at 2 to 6 ft/s takes ln(3) * 10 / 4 s, which is that many times 2 ft of pattern.
    assert!((end.uv[1] - 2.0 * 2.5 * 3f64.ln()).abs() < 1e-9, "{end:?}");
    assert!((end.mask[0] - 1.0).abs() < 1e-9);
    assert!((end.mask[2] - 6.0 / 30.0).abs() < 1e-9);
}

#[test]
fn a_ribbon_falling_straight_down_keeps_the_way_across_it_had() {
    let r = recipe(
        r#""surface": "water", "speed": 2, "strips": [[[0, 9, 0, 4], [5, 9, 0, 4], [5, 0, 0, 4], [5, -9, 0, 4]]]"#,
    );
    let corners = flowing_geometry(&r.pieces[0]);
    let foot: Vec<_> = corners.iter().filter(|c| c.at.y == -9.0).collect();
    assert!(!foot.is_empty());
    for c in foot {
        assert!(
            (c.at.x - 5.0).abs() < 1e-9 && (c.at.z.abs() - 2.0).abs() < 1e-9,
            "{c:?}"
        );
    }
}

#[test]
fn a_patch_is_a_flat_disc_turning_by_its_swirl() {
    let r = recipe(r#""surface": "foam", "patch": {"radius": 3, "out": 15, "swirl": 6}"#);
    let corners = flowing_geometry(&r.pieces[0]);
    let widest = corners.iter().map(|c| c.at.length()).fold(0.0, f64::max);
    assert!((widest - 3.0).abs() < 1e-9);
    let around = std::f64::consts::TAU * 3.0;
    for c in &corners {
        assert_eq!((c.at.y, c.normal), (0.0, DVec3::Y));
        assert!((c.uv[1] - c.at.length()).abs() < 1e-9);
        assert_eq!((c.speed, c.mask[2]), ([15.0, 6.0 / around], 0.5));
    }
}

#[test]
fn a_tube_faces_out_all_round_and_each_has_its_own_seed() {
    let tube = super::tubes::pack_tube(&super::tubes::Tube {
        parent: None,
        points: vec![[0.0, 0.0, 0.0, 0.5], [0.0, 2.0, 0.0, 0.5]],
    });
    let r = recipe(&format!(
        r#""surface": "flame", "speed": 1, "tubes": ["{tube}", "{tube}"]"#
    ));
    let corners = flowing_geometry(&r.pieces[0]);
    for t in corners.chunks(3) {
        let face = (t[1].at - t[0].at).cross(t[2].at - t[0].at);
        assert!(face.dot(t[0].normal) > 0.0, "wound to face out");
    }
    for c in &corners {
        let out = DVec3::new(c.at.x, 0.0, c.at.z);
        assert!((out.length() - 0.5).abs() < 1e-9 && near(out.normalize(), c.normal));
        assert_eq!(c.mask[1], 0.0, "a tube has no edges");
    }
    assert_eq!(corners.first().unwrap().seed, 0);
    assert_eq!(corners.last().unwrap().seed, 1);
}

#[test]
fn a_set_is_placed_and_coloured_by_its_palette_and_its_over_by_its_own() {
    let r = recipe(
        r#""surface": "lava", "speed": 1, "over": {"surface": "crust", "color": 1, "edges": 0.5}, "ramp": 1,
           "strips": [[[0, 0, 0, 2], [0, 0, 2, 2]]]"#,
    );
    let sets = flowing_sets(&r, &["#ff0000".into()]);
    let (look, corners) = &sets[0];
    // Turned a quarter about up, south runs east; and stood 5 ft up.
    assert!(corners.iter().all(|c| (c.at.y - 5.0).abs() < 1e-9));
    assert!(corners.iter().any(|c| (c.at.x - 2.0).abs() < 1e-9));
    assert_eq!((look.color, look.ramp), (DVec3::X, DVec3::ZERO));
    let over = look.over.as_ref().unwrap();
    assert_eq!(
        (over.color, over.mask.edges, over.mask.end),
        (DVec3::ZERO, 0.5, 0.0)
    );
    assert!((over.soft - 0.27).abs() < 1e-9);
    assert!(look.solid(), "lava under crust hides what's behind");
}

#[test]
fn water_and_whats_eaten_away_show_whats_behind() {
    let strip = r#""speed": 1, "strips": [[[0, 0, 0, 2], [0, 0, 2, 2]]]"#;
    for how in [
        r#""surface": "water""#,
        r#""surface": "flame", "dissolve": {"end": 0.5}"#,
        r#""surface": "lava", "over": {"surface": "foam", "color": 1}"#,
    ] {
        let r = recipe(&format!("{how}, {strip}"));
        assert!(!flowing_sets(&r, &[])[0].0.solid(), "{how}");
    }
}

#[test]
fn every_stock_flame_and_fall_has_its_moving_pieces() {
    let catalogue = super::Catalogue::read(&crate::testworld::assets()).unwrap();
    let mut seen = 0;
    for (kind, recipe) in &catalogue.recipes {
        let pieces = recipe
            .pieces
            .iter()
            .filter(|p| p.kind == "flowingSurface")
            .count();
        let sets = flowing_sets(recipe, &[]);
        assert_eq!(sets.len(), pieces, "{kind}");
        for c in sets.iter().flat_map(|(_, corners)| corners) {
            assert!(
                c.at.is_finite() && (c.normal.length() - 1.0).abs() < 1e-6,
                "{kind}: {c:?}"
            );
        }
        seen += pieces;
    }
    assert!(seen > 0);
}

#[test]
fn pools_and_level_ribbons_lie_flat_but_falls_do_not() {
    let flat = |piece: &str| lies_flat(&flowing_sets(&recipe(piece), &[])[0].1);
    assert!(flat(
        r#""surface": "foam", "patch": {"radius": 3, "out": 1, "swirl": 1}"#
    ));
    assert!(flat(
        r#""surface": "lava", "strips": [[[0, 0, 0, 2], [3, 0.5, 6, 1]]]"#
    ));
    assert!(!flat(
        r#""surface": "water", "strips": [[[0, 9, 0, 4], [0, 0, 0, 4]]]"#
    ));
    assert!(!lies_flat(&[]));
}
