use serde_json::json;
use wanderdelve_edit::templates::{Template, TemplateObject, TemplateStructure};

use super::template_diff::{Change, changes, footprint};

fn object(kind: &str, x: f64, z: f64) -> TemplateObject {
    TemplateObject {
        kind: kind.into(),
        at: [x, z],
        scale: 1.0,
        ..TemplateObject::default()
    }
}

#[test]
fn a_footprint_counts_the_cells_its_parts_cover() {
    let t = Template {
        objects: vec![
            object("post", 0.0, 0.0),
            object("post", 20.0, 4.0),
            object("post", 0.0, 12.0),
        ],
        ..Template::default()
    };
    let f = footprint(&t);
    assert_eq!((f.across, f.deep), (24.0, 16.0));
    assert!(f.cells >= 3, "{f:?}");
    assert_eq!(footprint(&Template::default()).cells, 0);
    let line = Template {
        objects: vec![object("post", 0.0, 0.0), object("post", 20.0, 0.0)],
        ..Template::default()
    };
    let f = footprint(&line);
    assert_eq!((f.cells, f.across, f.deep), (2, 24.0, 8.0), "parts in a line");
}

#[test]
fn changes_count_what_was_added_and_taken_away_by_kind() {
    let before = Template {
        objects: vec![object("post", 0.0, 0.0), object("rock", 4.0, 0.0)],
        ..Template::default()
    };
    let after = Template {
        objects: vec![object("post", 8.0, 0.0), object("post", 12.0, 0.0)],
        structures: vec![TemplateStructure {
            structure: "cott0001".into(),
            at: [0.0; 3],
            turn: 0.0,
        }],
        slabs: vec![
            json!({"turn": [0, 90, 0], "surface": "stone"})
                .as_object()
                .unwrap()
                .clone(),
        ],
        ..Template::default()
    };
    let change = |label: &str, before, after| Change {
        label: label.into(),
        before,
        after,
    };
    assert_eq!(
        changes(&before, &after, |k| k.to_uppercase()),
        [
            change("POST", 1, 2),
            change("ROCK", 1, 0),
            change("wall (stone)", 0, 1),
            change("structure cott0001", 0, 1),
        ]
    );
    assert!(
        changes(&before, &before, str::to_string).is_empty(),
        "moving shows nothing"
    );
}
