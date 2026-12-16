use super::*;
use serde_json::{Value, json};

/// How many triangles an object of `pieces` is drawn with, from `catalogue`.
fn count(catalogue: &Catalogue, pieces: Value) -> usize {
    let recipe = json!({"palette": [{"color": "#ffffff"}], "pieces": pieces});
    catalogue.triangles(&Recipe::parse(recipe.to_string().as_bytes()).unwrap())
}

#[test]
fn every_piece_an_object_is_drawn_with_counts() {
    let mut c = Catalogue::default();
    let image = Image {
        kind: "decal".into(),
        rows: vec!["0".into()],
    };
    c.images.insert("crest".into(), Arc::new(image));
    let sheet = Picture {
        use_: pictures::Use::Sheet { columns: 1, rows: 1 },
        bytes: vec![],
    };
    c.pictures.insert("sheet:leaves".into(), Arc::new(sheet));
    let piece = |kind: &str, more: Value| {
        let mut p = json!({"type": kind, "size": [4, 4, 4], "at": [0, 2, 0], "turn": [0, 0, 0], "color": 0});
        p.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        p
    };
    let plain = piece("box", json!({}));
    assert_eq!(count(&c, json!([plain])), 12);
    let spot = |more: Value| {
        let mut s = json!({"face": "0,0,1", "at": [0.5, 0.5], "size": [2, 2]});
        s.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        s
    };
    let worn = |id: &str| piece("box", json!({"decals": [spot(json!({"image": id}))]}));
    assert_eq!(count(&c, json!([worn("crest")])), 14, "and the crest's two");
    assert_eq!(
        count(&c, json!([worn("gone")])),
        12,
        "an image it hasn't got isn't drawn"
    );
    let stream = piece(
        "flowingSurface",
        json!({"surface": "water", "speed": 2, "quicken": 3, "strips": [[[0, 0, 0, 4], [0, 0, 10, 4]]]}),
    );
    assert_eq!(count(&c, json!([stream])), 8);
    assert_eq!(count(&c, json!([plain, stream])), 20);
    let leaves = piece(
        "leafset",
        json!({"sheet": "leaves", "strips": [[[0, 0, 0, 1, 0], [0, 4, 0, 1, 0]]]}),
    );
    assert!(count(&c, json!([leaves])) > 0);
}
