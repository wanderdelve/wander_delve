use super::object_parts::*;
use serde_json::{Value, json};
use wanderdelve_render::objects::{
    cards::{Card, pack_card, unpack_cards},
    tubes::{Tube, pack_tube, unpack_tube},
};

/// A post 1 ft square and 4 ft tall at the middle, with a lantern east of it.
fn post() -> Value {
    json!({
        "palette": [{"color": "#808080"}, {"color": "#ffcc66"}],
        "pieces": [
            {"type": "box", "size": [1, 4, 1], "at": [0, 2, 0], "turn": [0, 0, 0], "color": 0},
            {"type": "sphere", "size": [1, 1, 1], "at": [3, 2, 0], "turn": [0, 0, 0], "color": 1,
             "texts": [{"name": "sign", "text": "INN", "ink": "b", "face": "0,0,1", "at": [0.5, 0.5], "size": [1, 1]}]},
        ],
        "light": {"color": "#ffcc66", "motion": "steady", "radius": 10, "strength": 1, "at": [3, 2, 0]},
    })
}

#[test]
fn the_piece_a_line_meets_first_is_picked_and_a_miss_picks_none() {
    let o = post();
    assert_eq!(nearest_piece(&o, [0.1, 1., 20.], [0., 0., -1.]).unwrap().1, 0);
    let (t, k) = nearest_piece(&o, [20., 2., 0.05], [-1., 0., 0.]).unwrap();
    assert_eq!(k, 1, "the lantern's in front of the post");
    assert!((t - 16.5).abs() < 0.2, "{t}");
    assert_eq!(
        nearest_piece(&o, [1.5, 2., 20.], [0., 0., -1.]),
        None,
        "between them"
    );
    let mut turned = o.clone();
    Part::Piece(0).turn_to(&mut turned, [0., 0., 90.]);
    assert_eq!(
        nearest_piece(&turned, [1.5, 2., 20.], [0., 0., -1.]).unwrap().1,
        0,
        "it's lying down"
    );
}

#[test]
fn pieces_and_lights_move_turn_and_come_out() {
    let mut o = post();
    Part::Piece(0).move_to(&mut o, [1.004, 2., -0.]);
    assert_eq!(o["pieces"][0]["at"], json!([1, 2, 0]));
    Part::Piece(0).turn_to(&mut o, [270., -180., 30.006]);
    assert_eq!(o["pieces"][0]["turn"], json!([-90, 180, 30.01]));
    Part::Light(0).turn_to(&mut o, [90., 0., 0.]);
    assert_eq!(Part::Light(0).turned(&o), [0.; 3]);

    assert_eq!(add_light_point(&mut o, 0), Some(1));
    assert_eq!(Part::Light(1).place(&o), Some([4., 2., 0.]));
    Part::Light(1).move_to(&mut o, [4., 3., 0.]);
    Part::Light(0).take_out(&mut o);
    assert_eq!(light_points(&o), [[4., 3., 0.]], "the other's the first now");
    assert!(o["light"].get("also").is_none());
    for _ in 1..MOST_LIGHTS {
        assert!(add_light_point(&mut o, 0).is_some());
    }
    assert_eq!(add_light_point(&mut o, 0), None);
    for _ in 0..MOST_LIGHTS {
        Part::Light(0).take_out(&mut o);
    }
    assert!(o.get("light").is_none());
    assert!(Part::Light(0).place(&o).is_none() && Part::Piece(9).place(&o).is_none());

    Part::Piece(0).take_out(&mut o);
    assert_eq!(
        (piece_count(&o), o["pieces"][0]["type"].as_str()),
        (1, Some("sphere"))
    );
}

#[test]
fn pieces_are_added_and_copied_up_to_the_most_there_can_be() {
    let mut o = post();
    assert_eq!(
        add_piece(&mut o, "tubes", 0),
        None,
        "one can't be made from nothing"
    );
    assert_eq!(add_piece(&mut o, "cone", 1), Some(2));
    assert_eq!(Part::Piece(2).place(&o), Some([0., 1., 0.]));
    assert_eq!(o["pieces"][2].get("radius"), None);
    let rounded = add_piece(&mut o, "roundedBox", 0).unwrap();
    assert_eq!(o["pieces"][rounded]["radius"], json!(0.5), "its edges rounded");
    o["pieces"].as_array_mut().unwrap().pop();
    assert_eq!(copy_piece(&mut o, 1), Some(3));
    assert_eq!(o["pieces"][3]["at"], json!([4, 2, 0]), "beside it");
    assert_eq!(o["pieces"][3]["texts"][0]["name"], "sign 2");
    while piece_count(&o) < MOST_PIECES {
        copy_piece(&mut o, 1).unwrap();
    }
    assert_eq!((copy_piece(&mut o, 0), add_piece(&mut o, "box", 0)), (None, None));
    assert_eq!(palette_place(&mut o, "#ffcc66"), Some(1));
    assert_eq!(palette_place(&mut o, "#102030"), Some(2));
}

#[test]
fn whats_written_on_a_piece_keeps_its_colour_as_the_palette_moves() {
    use super::catalog_definitions::{palette_used, renumber_palette};
    let mut o = post();
    o["pieces"][1]["color"] = json!(0);
    assert!(palette_used(&o).contains(&1), "the sign's in it");
    renumber_palette(&mut o, |n| n + 2);
    let sign = &o["pieces"][1]["texts"][0];
    assert_eq!((&o["pieces"][1]["color"], &sign["ink"]), (&json!(2), &json!("d")));
    o["pieces"][1]["texts"][0]["ink"] = json!("7");
    renumber_palette(&mut o, |n| n + 1);
    assert_eq!(
        o["pieces"][1]["texts"][0]["ink"], "7",
        "a grey's none of the palette's"
    );
}

#[test]
fn a_piece_grows_from_the_face_across_from_the_one_dragged() {
    let mut o = post();
    let was = o["pieces"][0].clone();
    resize(&mut o, 0, &was, [3., 4., 1.], [1., 0., 0.]);
    assert_eq!(o["pieces"][0]["size"], json!([3, 4, 1]));
    assert_eq!(o["pieces"][0]["at"], json!([1, 2, 0]), "its west face stays");
    resize(&mut o, 0, &was, [1., 2., 1.], [0., -1., 0.]);
    assert_eq!(o["pieces"][0]["at"], json!([0, 3, 0]), "its top stays");
    resize(&mut o, 0, &was, [1., -5., 1.], [0., 1., 0.]);
    assert_eq!(o["pieces"][0]["size"][1], json!(LEAST_FT));
    // Lying down with its top to the west, it grows west.
    let mut lying = was.clone();
    lying["turn"] = json!([0, 0, 90]);
    resize(&mut o, 0, &lying, [1., 6., 1.], [0., 1., 0.]);
    assert_eq!(o["pieces"][0]["at"], json!([-1, 2, 0]));
}

fn near(a: &Value, b: [f64; 3], by: f64) -> bool {
    (0..3).all(|k| (a[k].as_f64().unwrap() - b[k]).abs() <= by)
}

#[test]
fn a_piece_with_a_shape_of_its_own_has_it_scaled() {
    let piece = |kind: &str, size: [f64; 3], more: Value| {
        let mut p = json!({"type": kind, "size": size, "at": [0, 2, 0], "turn": [0, 0, 0], "color": 0});
        for (k, v) in more.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    };
    let scaled = |p: &Value, size: [f64; 3]| {
        let mut o = json!({"pieces": [p]});
        resize(&mut o, 0, p, size, [0., 1., 0.]);
        o["pieces"][0].clone()
    };

    let trunk = pack_tube(&Tube {
        parent: None,
        points: vec![[0., -2., 0., 0.5], [0., 2., 0., 0.5]],
    });
    let p = scaled(
        &piece("tubes", [1., 4., 1.], json!({"tubes": [trunk]})),
        [2., 8., 2.],
    );
    assert!(near(&p["size"], [2., 8., 2.], 0.01), "{p}");
    assert!(near(&p["at"], [0., 4., 0.], 0.01), "{p}");
    let tube = unpack_tube(p["tubes"][0].as_str().unwrap());
    assert_eq!((tube.points[0][1], tube.points[1][1]), (-4., 4.));

    let card = |x: f64| Card {
        kind: 0,
        at: [x, 0., 0.],
        turn: [0.; 3],
        scale: 1.,
    };
    let cards = json!({"sheet": "fir", "kinds": [{"cell": 0, "size": [0.6, 0.8], "pivot": "middle"}],
        "crown": [0, 0, 0], "cards": [pack_card(&card(-1.)) + &pack_card(&card(1.))]});
    let p = scaled(&piece("cards", [3., 1., 1.], cards), [6., 1., 1.]);
    let texts: Vec<String> = serde_json::from_value(p["cards"].clone()).unwrap();
    let all = unpack_cards(&texts);
    assert_eq!((all[0].at[0], all[1].at[0]), (-2., 2.));
    assert!(all[0].scale > 1.2, "{all:?}");

    let blade = json!({"strips": [[[0, -1, 0, 0.2, 0], [0, 1, 0, 0.1, 0]]]});
    let p = scaled(&piece("leafset", [0.2, 2., 0.2], blade), [0.2, 4., 0.2]);
    assert_eq!(p["strips"][0][1][1], json!(2.), "{p}");
    let river = json!({"surface": "water", "speed": 2, "strips": [[[0, 0, -2, 1], [0, 0, 2, 1]]]});
    let p = scaled(&piece("flowingSurface", [1., 0.1, 4.], river), [1., 0.1, 8.]);
    assert_eq!(p["strips"][0][0][2], json!(-4.), "{p}");
    let pool = json!({"surface": "water", "patch": {"radius": 2, "out": 1}});
    let p = scaled(&piece("flowingSurface", [4., 0.1, 4.], pool), [8., 0.1, 8.]);
    assert_eq!(
        (&p["patch"]["radius"], &p["patch"]["out"]),
        (&json!(4.), &json!(1))
    );
    let smoke =
        json!({"puff": "soft", "count": 8, "cycle": 4, "motion": "rise", "sizes": [1, 2], "opacity": 0.5});
    let p = scaled(&piece("cloud", [2., 2., 2.], smoke), [4., 4., 4.]);
    assert_eq!((&p["sizes"], &p["size"]), (&json!([2., 4.]), &json!([4, 4, 4])));
}

#[test]
fn a_tube_set_given_in_the_objects_feet_is_packed_round_its_box() {
    let pole = Tube {
        parent: None,
        points: vec![[3., 0., 1., 0.5], [3., 4., 1., 0.5]],
    };
    let (packed, size, at) = crate::tube_set(std::slice::from_ref(&pole), None, None);
    assert_eq!(at, [3., 2., 1.]);
    assert_eq!(size, [1., 4., 1.]);
    let tube = unpack_tube(&packed[0]);
    assert_eq!(tube.points[0], [0., -2., 0., 0.5]);

    // A plank's section, flat-sided and twice as wide as it's deep, reaches past its radius.
    let (_, size, _) = crate::tube_set(&[pole], Some(4), Some(2.));
    assert!((size[0] - 2.83).abs() < 0.01, "{size:?}");
    assert_eq!(size[1], 4.);
}
