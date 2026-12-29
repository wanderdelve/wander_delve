use crate::{
    Editing,
    cave_dress::MADE_FOR_FT,
    cave_ops_tests::{dig, entrance, hill},
    templates::{Template, TemplateObject},
};
use serde_json::{Value, json};
use wanderdelve_source::placements::Placement;

fn stone(kind: &str, at: [f64; 2], y: Option<f64>) -> TemplateObject {
    TemplateObject {
        kind: kind.into(),
        at,
        y,
        scale: 1.,
        ..Default::default()
    }
}

/// Keeps a template tagged `tags`: a lintel, a portal and a post inside it, and a rock outside.
fn keep(e: &mut Editing, tags: &[&str]) -> String {
    let t = Template {
        name: tags.join(" "),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        objects: vec![
            stone("lintel", [0., 12.], Some(17.5)),
            stone("portal", [0., 12.], Some(0.)),
            stone("post", [0., 18.], Some(0.)),
            stone("rock", [9., -6.], None),
        ],
        ..Template::default()
    };
    e.save_template(t, None).unwrap()
}

/// The objects in network `net`, with where they are in the Land.
fn placed(e: &Editing, net: &str) -> Vec<(Placement, [f64; 3])> {
    let cave = e.package.lands["main"].caves.get(net).unwrap();
    let o = cave.voxels.origin.map(f64::from);
    cave.objects
        .iter()
        .map(|p| {
            let at = [p.x() + o[0], p.y().unwrap() + o[1], p.z() + o[2]];
            (p.clone(), at)
        })
        .collect()
}

fn of<'a>(all: &'a [(Placement, [f64; 3])], kind: &str) -> &'a (Placement, [f64; 3]) {
    all.iter().find(|(p, _)| p.kind == kind).unwrap()
}

fn dress(id: &str) -> Value {
    json!({"op":"caveDress","id":id})
}

#[test]
fn a_mouth_is_dressed_to_fit_by_its_style_and_slope() {
    for (style, width, slope) in [("natural", 16., "level"), ("mine", 24., "down")] {
        let (_dir, mut e) = hill();
        let mut made = entrance("den", "e1", 800.);
        made["style"] = json!(style);
        made["width"] = json!(width);
        made["slope"] = json!(slope);
        dig(&mut e, made);
        // the hill's west face is a cliff
        keep(&mut e, &["mouth", style, "gentle"]);
        let cliff = keep(&mut e, &["mouth", style, "cliff"]);
        keep(&mut e, &["mouth", "other", "cliff"]);
        let done = dig(&mut e, dress("e1"));
        assert_eq!(done["template"], cliff, "{done}");
        assert_eq!((&done["slope"], &done["objects"]), (&json!("cliff"), &json!(4)));
        let all = placed(&e, "den");
        let record = e.cave_networks()[0]["entrances"][0]["mouth"].clone();
        let [x, y, z]: [f64; 3] = serde_json::from_value(record).unwrap();
        let land = &e.package.lands["main"];
        let voxels = &land.caves.get("den").unwrap().voxels;
        let mouth = crate::cave_ground::mouths(land, "den", voxels).remove(0);
        // it runs in along +x, so the face is where the mouth reaches furthest east
        let far = mouth.points.iter().map(|p| p[0]).max().unwrap() as f64 * 4.;
        let (lintel, at) = of(&all, "lintel");
        assert!((at[0] - far).abs() <= 0.25 && (at[2] - z).abs() <= 0.25, "{at:?}");
        let rims: Vec<f64> = mouth
            .points
            .iter()
            .zip(&mouth.heights)
            .filter(|(p, _)| p[0] as f64 * 4. >= far - 4.)
            .map(|(_, h)| *h)
            .collect();
        let rim = rims.iter().sum::<f64>() / rims.len() as f64;
        assert!((at[1] - (rim - 0.5)).abs() <= 0.25, "{at:?} {rim}");
        assert!((lintel.scale - width / MADE_FOR_FT).abs() < 0.02 && lintel.by_hand);
        assert_eq!(lintel.turn, 90.);
        for (kind, past) in [("portal", 0.), ("post", 6.)] {
            let (_, at) = of(&all, kind);
            let inward = far - x + past * width / MADE_FOR_FT;
            let floor = if slope == "down" { y - inward / 5. } else { y };
            assert!((at[0] - x - inward).abs() <= 0.25, "{kind} {at:?}");
            assert!((at[1] - floor).abs() <= 0.25, "{kind} {at:?}");
        }
        // what has no height of its own stands on the ground
        let (_, at) = of(&all, "rock");
        assert_eq!(at[1], 10.);
        assert!(at[0] < x);
        e.undo();
        assert!(placed(&e, "den").is_empty());
    }
}

#[test]
fn dressing_again_replaces_what_was_there_and_it_moves_and_saves_with_the_cave() {
    let (dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    dig(&mut e, entrance("den", "e2", 880.));
    keep(&mut e, &["mouth", "natural", "cliff"]);
    let mine = keep(&mut e, &["mouth", "mine", "gentle"]);
    dig(&mut e, dress("e1"));
    dig(&mut e, dress("e2"));
    let mut named = dress("e1");
    named["template"] = json!(mine);
    let again = dig(&mut e, named);
    assert_eq!(
        (&again["replaced"], &again["template"]),
        (&json!(4), &json!(mine))
    );
    let was = placed(&e, "den");
    assert_eq!(was.len(), 8);
    let ids: std::collections::BTreeSet<_> = was.iter().map(|(p, _)| p.id.clone().unwrap()).collect();
    assert_eq!(ids.len(), 8);
    dig(&mut e, json!({"op":"caveMove","net":"den","by":[8,4,0]}));
    for ((_, a), (_, b)) in was.iter().zip(placed(&e, "den")) {
        assert_eq!([a[0] + 8., a[1] + 4., a[2]], b);
    }
    e.save().unwrap();
    let saved = Editing::open(dir.path(), None).unwrap();
    assert_eq!(placed(&saved, "den"), placed(&e, "den"));
}

#[test]
fn a_mouth_with_nothing_to_dress_it_is_refused() {
    let (_dir, mut e) = hill();
    dig(&mut e, entrance("den", "e1", 800.));
    let bench = keep(&mut e, &["bench"]);
    for (op, why) in [
        (dress("e1"), "tagged mouth, natural and cliff"),
        (dress("e7"), "no cave entrance"),
        (
            json!({"op":"caveDress","id":"e1","template":bench}),
            "tagged mouth",
        ),
        (json!({"op":"caveDress","id":"e1","template":4}), "template's id"),
        (json!({"op":"caveDress","id":"e1","net":"den"}), "has no net"),
    ] {
        let said = e.cave_op(&op).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    assert!(placed(&e, "den").is_empty());
}

#[test]
fn a_joins_open_end_is_dressed_as_a_mouth() {
    let (_dir, mut e) = crate::cave_joins::tests::two();
    dig(&mut e, crate::cave_joins::tests::open_join());
    keep(&mut e, &["mouth", "natural", "gentle"]);
    let cliff = keep(&mut e, &["mouth", "natural", "cliff"]);
    let done = dig(&mut e, json!({"op": "caveDress", "join": "j1"}));
    // The hill rises sheer from the open ground east of it.
    assert_eq!(
        (&done["template"], &done["slope"]),
        (&json!(cliff), &json!("cliff")),
        "{done}"
    );
    assert_eq!((&done["net"], &done["objects"]), (&json!("pit"), &json!(4)));
    let all = placed(&e, "pit");
    // It faces west, into the hill: the lintel lies on the hill where it covers the join, the
    // rock outside it east of the open end, on the ground.
    let (_, lintel) = of(&all, "lintel");
    assert!(lintel[0] < 1090.0 && lintel[0] > 1070.0, "{lintel:?}");
    assert!(
        (lintel[1] - 24.5).abs() < 1.0,
        "on the rim, over its 24 ft top: {lintel:?}"
    );
    let (_, rock) = of(&all, "rock");
    assert!(rock[0] > 1100.0, "{rock:?}");
    // Dressing it again replaces it; dressing a join with no open end is refused.
    dig(&mut e, json!({"op": "caveDress", "join": "j1"}));
    assert_eq!(placed(&e, "pit").len(), 4);
    let said = e.cave_op(&json!({"op": "caveDress", "join": "j9"})).unwrap_err();
    assert!(said.contains("no cave join j9"), "{said}");
}
