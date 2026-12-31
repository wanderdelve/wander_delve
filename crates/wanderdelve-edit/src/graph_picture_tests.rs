use serde_json::Map;

use crate::graph::{Graph, Path, Route, Section, Space, SpaceKind};
use crate::graph_picture::{Spare, layers, layout, picture, spares};

fn space(id: &str, kind: SpaceKind) -> Space {
    Space {
        id: id.into(),
        name: id.to_uppercase(),
        kind,
        encounters: 2,
        note: None,
        rest: Map::new(),
    }
}

fn path(a: &str, b: &str, gate: bool) -> Path {
    Path {
        id: format!("{a}-{b}"),
        between: [a.into(), b.into()],
        gate,
        note: None,
        rest: Map::new(),
    }
}

fn section(id: &str, order: u32, spaces: &[&str]) -> Section {
    Section {
        id: id.into(),
        name: id.into(),
        order,
        spaces: spaces.iter().map(|s| s.to_string()).collect(),
        note: None,
        rest: Map::new(),
    }
}

/// Two sections: a hall that forks round a yard to a keep, and a tower above it.
fn castle() -> Graph {
    let plain = SpaceKind::Plain;
    Graph {
        sections: vec![
            section("floor", 1, &["gate", "yard", "barracks", "keep", "kitchen"]),
            section("tower", 2, &["library", "study"]),
        ],
        spaces: vec![
            space("gate", plain),
            space("yard", plain),
            space("barracks", plain),
            space("keep", SpaceKind::Boss),
            space("kitchen", SpaceKind::Rest),
            space("library", plain),
            space("study", SpaceKind::Boss),
        ],
        paths: vec![
            path("gate", "yard", true),
            path("gate", "barracks", false),
            path("barracks", "keep", false),
            path("yard", "keep", false),
            path("keep", "kitchen", false),
            path("keep", "library", false),
            path("library", "study", false),
        ],
        routes: vec![Route {
            id: "up".into(),
            name: "Up".into(),
            spaces: ["gate", "barracks", "keep", "library", "study"]
                .map(String::from)
                .to_vec(),
            note: None,
            rest: Map::new(),
        }],
    }
}

#[test]
fn spaces_go_in_rows_by_how_far_they_are_from_the_dungeons_first() {
    let g = castle();
    let (first, rows) = layers(&g, "floor");
    assert_eq!(first, 0);
    let rows: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], ["gate"]);
    assert_eq!(rows[1].len(), 2, "the fork sits side by side: {rows:?}");
    assert_eq!(
        (rows[2].as_slice(), rows[3].as_slice()),
        (&["keep"][..], &["kitchen"][..])
    );
    let tower = layers(&g, "tower");
    let below = (3, vec![vec!["library".to_string()], vec!["study".to_string()]]);
    assert_eq!(
        tower, below,
        "the tower starts a row below the keep it's reached from"
    );
    assert!(layers(&g, "attic").1.is_empty());
}

#[test]
fn a_space_joined_to_nothing_starts_from_its_sections_first_row() {
    let mut g = castle();
    g.sections[1].spaces.push("crypt".into());
    g.spaces.push(space("crypt", SpaceKind::Event));
    let (first, tower) = layers(&g, "tower");
    assert_eq!(
        (first, tower[0].as_slice()),
        (3, &["library".to_string(), "crypt".to_string()][..])
    );
}

#[test]
fn the_picture_has_a_box_for_each_space_coloured_by_its_kind() {
    let g = castle();
    let image = picture(&g, "The castle", &[]);
    assert!(
        image.width() > 600 && image.height() > 300,
        "{}x{}",
        image.width(),
        image.height()
    );
    let colours: std::collections::BTreeSet<[u8; 3]> =
        image.pixels().map(|p| [p.0[0], p.0[1], p.0[2]]).collect();
    for wanted in [[242, 196, 189], [201, 228, 197], [36, 110, 185]] {
        assert!(
            colours.contains(&wanted),
            "{wanted:?}: a boss, a rest and the route"
        );
    }
    assert!(!colours.contains(&[243, 223, 162]), "no event spaces");
    let empty = picture(&Graph::default(), "Nothing yet", &[]);
    assert!(empty.width() >= 320);
}

#[test]
fn the_layout_keeps_each_space_in_its_sections_box_and_none_overlap() {
    let g = castle();
    let laid = layout(&g);
    for (s, [l, t, r, b]) in g.sections.iter().zip(&laid.sections) {
        for id in &s.spaces {
            let [a, c, d, e] = laid.space_box(id).unwrap();
            assert!(a >= *l && c >= *t && d <= *r && e <= *b, "{id} in {}", s.id);
        }
    }
    let boxes: Vec<[f32; 4]> = g.spaces.iter().map(|s| laid.space_box(&s.id).unwrap()).collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            let apart = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
            assert!(apart, "{a:?} {b:?}");
        }
    }
    assert!(laid.space_box("attic").is_none());
    assert!(laid.width > 0 && laid.height > 0);
}

#[test]
fn spare_rooms_float_in_grey_joined_to_the_spaces_their_markings_reach() {
    let mass = |id: &str, space: Option<&str>| -> crate::masses::Mass {
        serde_json::from_value(
            serde_json::json!({"id": id, "name": id.to_uppercase(), "space": space,
            "at": [0, 0, 0], "size": [10, 10], "height": 10}),
        )
        .unwrap()
    };
    let mark = |a: &str, b: &str| -> crate::masses::Mark {
        serde_json::from_value(serde_json::json!({"id": format!("{a}-{b}"), "kind": "door",
            "from": {"mass": a, "at": [0, 0, 0]}, "to": {"mass": b, "at": [0, 0, 0]}}))
        .unwrap()
    };
    let masses = [
        mass("hall", Some("yard")),
        mass("pantry", None),
        mass("closet", None),
    ];
    let marks = [mark("hall", "pantry"), mark("pantry", "closet")];
    assert_eq!(
        spares(&masses, &marks),
        [
            Spare {
                name: "PANTRY".into(),
                joins: vec!["yard".into()]
            },
            Spare {
                name: "CLOSET".into(),
                joins: vec![]
            },
        ],
        "a spare room joins only spaces, not other spare rooms"
    );
    let g = castle();
    let bare = picture(&g, "The castle", &[]);
    let with = picture(&g, "The castle", &spares(&masses, &marks));
    assert!(
        with.height() > bare.height(),
        "room is made for the one that reaches no space"
    );
    let joined = picture(&g, "The castle", &spares(&masses, &marks)[..1]);
    assert_eq!(
        joined.height(),
        bare.height(),
        "one that reaches a space floats by it"
    );
    assert!(with.pixels().any(|p| p.0[..3] == [214, 214, 214]), "they're grey");
}

/// How many of the pixels along the middle of the line from space `a` to space `b` are `colour`,
/// of how many looked at.
fn along(image: &image::RgbaImage, g: &Graph, a: &str, b: &str, colour: [u8; 3]) -> (usize, usize) {
    let laid = layout(g);
    let (a, b) = (laid.spaces[a], laid.spaces[b]);
    let mut seen = (0, 0);
    for k in 30..=70 {
        let t = k as f32 / 100.0;
        let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        let p = image.get_pixel(x.round() as u32, y.round() as u32).0;
        seen.1 += 1;
        if [p[0], p[1], p[2]] == colour {
            seen.0 += 1;
        }
    }
    seen
}

#[test]
fn a_route_along_a_gated_path_is_dashed_as_the_path_is() {
    let mut g = castle();
    g.routes[0].spaces = ["gate", "yard", "keep"].map(String::from).to_vec();
    let image = picture(&g, "The castle", &[]);
    let blue = [36, 110, 185];
    let (on, of) = along(&image, &g, "yard", "keep", blue);
    assert_eq!(on, of, "solid along the open path from the yard to the keep");
    let (on, of) = along(&image, &g, "gate", "yard", blue);
    assert!(
        on > of / 4 && on < of * 3 / 4,
        "dashed along the gated one: {on} of {of}"
    );
}
