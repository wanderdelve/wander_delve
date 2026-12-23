use super::kit::*;
use serde_json::json;

#[test]
fn the_palette_is_paints_in_order_of_first_use_the_first_three_named_ones_parameters() {
    let pieces = vec![
        cuboid([1., 1., 1.], [0., 0.5, 0.], Paint::Wood),
        cuboid([1., 0.2, 1.], [0., 1.1, 0.], Paint::Fixed("#ff9a40")),
        post(0.4, 2., [0., 1., 0.], Paint::Worn),
        cuboid([0.5, 0.5, 0.5], [0., 0.5, 0.], Paint::Glow).hole(),
        cuboid([1., 0.2, 1.], [0., 1.3, 0.], Paint::Wood),
        cuboid([1., 0.2, 1.], [0., 1.5, 0.], Paint::Rope),
        cuboid([1., 0.2, 1.], [0., 1.7, 0.], Paint::Stitching),
    ];
    let d = made("crate", pieces).first(&[Paint::Red]).definition().unwrap();
    assert_eq!(
        d["palette"],
        json!([
            {"color": "#a83228", "param": true, "name": "red paint"},
            {"color": "#b8742f", "param": true, "name": "wood"},
            {"color": "#ff9a40", "param": false},
            {"color": "#aaa49c", "param": true, "name": "worn iron"},
            {"color": "#c8a860", "param": false},
            {"color": "#2a2a36", "param": false},
        ])
    );
    let colours: Vec<_> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["color"].clone())
        .collect();
    assert_eq!(colours, [1, 2, 3, 0, 1, 4, 5].map(|c| json!(c)));
    assert_eq!(d["pieces"][3]["cut"], json!(true));
}

#[test]
fn a_piece_carries_its_turn_material_and_fields_tidied() {
    let p = cuboid([1.23456, 1., 1.], [0., -0.0001, 0.], Paint::Wood)
        .turned([3., 0., 0.])
        .wearing(Material::Planks, 1.5);
    let d = made("board", vec![p]).definition().unwrap();
    assert_eq!(
        d["pieces"][0],
        json!({"type": "box", "size": [1.235, 1., 1.], "at": [0., 0., 0.], "turn": [3., 0., 0.], "color": 0,
               "tile": {"image": "biplank0", "every": 1.5, "jitter": 0.12}})
    );
}

#[test]
fn too_many_or_too_thin_pieces_are_refused() {
    let many = (0..33)
        .map(|k| cuboid([1., 1., 1.], [f64::from(k), 0.5, 0.], Paint::Wood))
        .collect();
    assert!(made("heap", many).definition().unwrap_err().contains("33 pieces"));
    let thin = made("leaf", vec![cuboid([1., 0.05, 1.], [0., 0., 0.], Paint::Leaves)]);
    assert!(thin.definition().unwrap_err().contains("thinner"));
}

#[test]
fn an_objects_other_fields_come_after_its_pieces() {
    let d = made("bush", vec![sphere([2., 2., 2.], [0., 1., 0.], Paint::Leaves)])
        .walk_through()
        .see_through()
        .lofi()
        .varying([0.8, 1.2], 0.1)
        .definition()
        .unwrap();
    let keys: Vec<_> = d.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "palette",
            "pieces",
            "walkThrough",
            "blocksSight",
            "lofi",
            "size",
            "colorVary"
        ]
    );
}

#[test]
fn wobbles_and_seeded_streams_are_the_old_kits_numbers() {
    assert!((wob(1.) - -0.765_080_092_984_135_3).abs() < 1e-9);
    assert!((wob(7.5) - -0.373_544_132_857_205_1).abs() < 1e-9);
    let mut r = Steady::named("farm/hay/1");
    assert!((r.next(0., 1.) - 0.994_476_597_756_147_4).abs() < 1e-12);
    assert!((r.next(0., 1.) - 0.805_419_081_123_545_8).abs() < 1e-12);
    assert!((r.next(0., 10.) - 3.878_798_421_937_972_3).abs() < 1e-9);
}

#[test]
fn a_wavering_line_keeps_its_ends_and_wanders_between() {
    let line = wavering([0., 0., 0.], [4., 0., 0.], 4, 0.2, 0.25, 3.);
    assert_eq!(line.len(), 5);
    assert_eq!(line[0], [0., 0., 0., 0.25]);
    assert_eq!(line[4], [4., 0., 0., 0.25]);
    assert!(line[1..4].iter().all(|p| p[1].abs() <= 0.2 && p[1] != 0.));
}

#[test]
fn a_lashing_winds_round_its_post() {
    let rope = lashing([1., 0.], 0.5, [2., 3.], 2., 0.05);
    assert_eq!(rope.len(), 17);
    let reach = 0.5 * 1.12 + 0.05;
    assert!(
        rope.iter()
            .all(|p| ((p[0] - 1.).hypot(p[2]) - reach).abs() < 1e-9)
    );
    assert_eq!((rope[0][1], rope[16][1]), (2., 3.));
}

#[test]
fn a_tube_set_sits_round_its_tubes() {
    let rail = tube(vec![[0., 3., 0., 0.25], [6., 3., 0., 0.25]]);
    let p = tubes(&[rail], Paint::Weathered, Section::plank(2.));
    assert_eq!(p.at, [3., 3., 0.]);
    assert_eq!(
        (p.fields["sides"].clone(), p.fields["aspect"].clone()),
        (json!(4), json!(2.))
    );
    assert_eq!(p.fields["tubes"].as_array().unwrap().len(), 1);
}

#[test]
fn a_tipped_piece_swings_about_its_pivot() {
    let p = cuboid([1., 1., 1.], [1., 0., 0.], Paint::Wood).tipped(90., [0., 0.]);
    assert!(p.at[0].abs() < 1e-9 && (p.at[1] - 1.).abs() < 1e-9);
    assert_eq!(p.turn, [0., 0., 90.]);
}

#[test]
fn a_set_names_its_variants_and_seeds_each_its_own_way() {
    let all = set("farm", "hay", 3, |r, k| {
        vec![cuboid(
            [r.next(1., 2.), 1., 1.],
            [f64::from(k as u8), 0.5, 0.],
            Paint::Straw,
        )]
    });
    let names: Vec<_> = all.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["hay 1", "hay 2", "hay 3"]);
    assert_ne!(all[0].pieces[0].size, all[1].pieces[0].size);
    assert_eq!(
        all,
        set("farm", "hay", 3, |r, k| {
            vec![cuboid(
                [r.next(1., 2.), 1., 1.],
                [f64::from(k as u8), 0.5, 0.],
                Paint::Straw,
            )]
        })
    );
}
