use serde_json::{Value, json};

use crate::object_faces::{
    Laid, face_at, has_faces, lay_image, move_laid, name_taken, on_a_face, take_off, write_words,
};

/// A board 6 ft wide, 4 ft tall and 1 ft deep, turned to face east.
fn board() -> Value {
    json!({"palette": [{"color": "#886644"}], "pieces": [
        {"type": "box", "size": [6, 4, 1], "at": [10, 2, 0], "turn": [90, 0, 0], "color": 0}]})
}

const WEST: [f64; 3] = [-1., 0., 0.];

#[test]
fn an_image_goes_where_the_face_is_clicked_and_stays_on_it() {
    let mut o = board();
    let seen = face_at(&o, 0, [20., 3.8, 1.], WEST).unwrap();
    assert_eq!(seen.face, "0,0,1", "its front, before it was turned");
    assert_eq!(seen.half, [3., 2.]);
    assert_eq!(lay_image(&mut o, 0, "sign0001", &seen), Some(0));
    let d = &o["pieces"][0]["decals"][0];
    assert_eq!(d["size"], json!([3.2, 3.2]));
    assert_eq!(d["at"], json!([0.333, 0.6]), "down from the edge it would cross");
    let low = face_at(&o, 0, [20., 0.1, 0.], WEST).unwrap();
    move_laid(&mut o, 0, Laid::Image, 0, &low);
    assert_eq!(o["pieces"][0]["decals"][0]["at"], json!([0.5, 0.4]));
    assert!(on_a_face(&o, 0, &o["pieces"][0]["decals"][0]));
    o["pieces"][0]["type"] = json!("sphere");
    assert!(!on_a_face(&o, 0, &o["pieces"][0]["decals"][0]));
    take_off(&mut o, 0, Laid::Image, 0);
    assert!(o["pieces"][0].get("decals").is_none());
}

#[test]
fn the_nearest_face_is_met_and_holes_and_misses_meet_none() {
    let mut o = board();
    let top = face_at(&o, 0, [10., 20., 0.], [0., -1., 0.]).unwrap();
    assert_eq!((top.face.as_str(), top.half), ("0,1,0", [3., 0.5]));
    assert_eq!(face_at(&o, 0, [20., 9., 0.], WEST), None);
    assert_eq!(face_at(&o, 0, [20., 2., 0.], [1., 0., 0.]), None, "behind you");
    assert!(has_faces(&o["pieces"][0]));
    o["pieces"][0]["cut"] = json!(true);
    assert_eq!(face_at(&o, 0, [20., 2., 0.], WEST), None);
    assert!(!has_faces(&o["pieces"][0]));
}

#[test]
fn words_are_a_strip_across_the_face_each_with_a_name_of_its_own() {
    let mut o = board();
    let seen = face_at(&o, 0, [20., 2., 0.], WEST).unwrap();
    write_words(&mut o, 0, &seen).unwrap();
    assert_eq!(write_words(&mut o, 0, &seen), Some(1));
    let texts = &o["pieces"][0]["texts"];
    assert_eq!(texts[0]["size"], json!([5.4, 1.2]));
    assert_eq!(
        (&texts[0]["name"], &texts[1]["name"]),
        (&json!("text 1"), &json!("text 2"))
    );
    assert!(name_taken(&o, 0, 0, "text 2"));
    assert!(!name_taken(&o, 0, 1, "text 2"), "its own");
}
