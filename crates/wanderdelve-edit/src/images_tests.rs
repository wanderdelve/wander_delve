use serde_json::{Value, json};
use wanderdelve_source::{Manifest, Package};

use crate::{
    catalog::Catalog,
    catalog_definitions::{Definition, Fields},
    images::{Pixel, Pixels, worn},
};

const RED: Option<Pixel> = Some(Pixel {
    ink: b'a',
    opacity: 4,
});

fn fields(v: Value) -> Fields {
    v.as_object().unwrap().clone()
}

fn count(p: &Pixels, pixel: Option<Pixel>) -> usize {
    let n = p.size();
    let all = (0..n * n).map(|k| p.get([k % n, k / n]));
    all.filter(|at| *at == pixel).count()
}

#[test]
fn pixels_are_painted_in_lines_and_filled_up_to_what_is_there() {
    let mut p = Pixels::clear(32);
    p.line([4, -3], [4, 40], RED);
    assert_eq!(count(&p, RED), 32, "off it's left out");
    p.line([0, 0], [3, 3], RED);
    assert_eq!(count(&p, RED), 36);
    let grey = Some(Pixel {
        ink: b'3',
        opacity: 2,
    });
    p.fill([0, 31], grey);
    assert_eq!(p.get([0, 1]), grey);
    assert_eq!(p.get([1, 0]), None, "past the slanting line");
    assert_eq!(p.get([5, 5]), None, "past the straight one");
    p.fill([0, 31], grey);
    assert_eq!(Pixels::of(&json!({"rows": p.rows()})), Some(p));
}

#[test]
fn it_doubles_and_halves_without_losing_what_was_painted() {
    let mut p = Pixels::clear(32);
    p.line([1, 2], [1, 2], RED);
    let big = p.resized(64);
    assert_eq!(count(&big, RED), 4);
    assert_eq!(big.get([3, 5]), RED);
    assert_eq!(big.resized(32), p);
}

#[test]
fn a_picture_comes_in_as_the_nearest_inks() {
    let rgba = [
        [250, 10, 0, 255],
        [255, 255, 250, 130],
        [0, 0, 0, 20],
        [5, 0, 0, 255],
    ];
    let p = Pixels::from_rgba(2, rgba.as_flattened(), &["#ff0000"]);
    assert_eq!(p.rows(), json!(["a402", "..74"]));
}

#[test]
fn rows_that_arent_pixels_are_refused() {
    for rows in [
        json!(["a4", "a4"]),
        json!(["a5"]),
        json!(["A4"]),
        json!(["é"]),
        json!([4]),
    ] {
        assert_eq!(Pixels::of(&json!({"rows": rows})), None, "{rows}");
    }
}

#[test]
fn an_image_is_added_worn_painted_undone_and_saved_as_play_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    Package::new(Manifest::new("workshop", "Workshop"))
        .write(dir.path())
        .unwrap();
    let mut c = Catalog::open(dir.path()).unwrap();
    let made = c
        .add_definition(Definition::Image, "Sign", &Fields::new())
        .unwrap();
    let id = made["id"].as_str().unwrap().to_owned();
    c.end_step();
    let mut p = Pixels::of(&json!(made)).unwrap();
    p.line([0, 0], [31, 0], RED);
    let painted = fields(json!({"rows": p.rows()}));
    c.change_definition(Definition::Image, &id, &painted).unwrap();
    c.end_step();
    let big = fields(json!({"rows": p.resized(64).rows()}));
    assert!(c.change_definition(Definition::Image, &id, &big).is_err());
    let box_wearing = json!({"pieces": [{"type": "box", "size": [1, 1, 1], "at": [0, 0.5, 0],
        "turn": [0, 0, 0], "color": 0, "tile": {"image": id, "every": 1, "jitter": 0}}]});
    assert_eq!(worn(&box_wearing).into_iter().collect::<Vec<_>>(), [id.as_str()]);
    let o = c
        .add_definition(Definition::Object, "Box", &fields(box_wearing))
        .unwrap();
    let o_id = o["id"].as_str().unwrap();
    let mut swatch = |index, value| c.edit_part(Definition::Object, o_id, "/palette", index, value);
    swatch(None, Some(json!({"color": "#112233"}))).unwrap();
    swatch(None, Some(json!({"color": "#445566"}))).unwrap();
    swatch(Some(2), None).unwrap();
    let mut blue = p.clone();
    blue.fill(
        [0, 5],
        Some(Pixel {
            ink: b'b',
            opacity: 1,
        }),
    );
    let blue = fields(json!({"rows": blue.rows()}));
    c.change_definition(Definition::Image, &id, &blue).unwrap();
    let held = c.edit_part(Definition::Object, o_id, "/palette", Some(1), None);
    assert!(held.unwrap_err().contains(&id), "the image's painted in it");
    c.change_definition(Definition::Image, &id, &painted).unwrap();
    let used = c.remove_definition(Definition::Image, &id, false).unwrap_err();
    assert!(used.contains(o["id"].as_str().unwrap()), "{used}");
    c.save().unwrap();

    let body = std::fs::read(dir.path().join(format!("assets/images/{id}.image.json"))).unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body, json!({"kind": "decal", "rows": p.rows()}));
    let package = Package::read(dir.path()).unwrap();
    let drawn = wanderdelve_render::objects::images::images(&package).unwrap();
    assert_eq!(drawn[&id].size(), 32);
    let mut c = Catalog::open(dir.path()).unwrap();
    let row = &c.definitions(Definition::Image).unwrap()[0];
    assert_eq!((&row.id, row.name.as_str()), (&id, "Sign"));
    c.change_definition(Definition::Image, &id, &fields(json!({"rows": made["rows"]})))
        .unwrap();
    assert!(c.undo());
    assert_eq!(c.definition(Definition::Image, &id).unwrap()["rows"], p.rows());
}
