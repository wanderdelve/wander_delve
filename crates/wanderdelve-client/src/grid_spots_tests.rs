use egui::Color32;
use wanderdelve_protocol::messages::{GridSpot, ShownStatus};
use wanderdelve_rules::combat::Class;

use crate::grid_spots::{SpotMark, parse_color, spot_statuses, spots_on, status_color, with_spot};

fn cleric() -> Class {
    serde_json::from_value(serde_json::json!({
        "id": "cleric",
        "abilities": [
            {"id": "mend", "target": "ally", "effects": [{"type": "status", "affects": "target", "status": "mending"}]},
            {"id": "ward", "target": "self", "effects": [{"type": "status", "affects": "allies", "status": "ward"}]},
            {"id": "focus", "target": "self", "effects": [{"type": "status", "affects": "target", "status": "focus"}]},
            {"id": "mark", "target": "ally", "effects": [{"type": "status", "affects": "target", "status": "marked"}]}
        ],
        "statuses": [
            {"id": "mending", "name": "Mending"},
            {"id": "ward", "name": "Ward of Light"},
            {"id": "focus", "name": "Focus"},
            {"id": "marked", "name": "Marked", "kind": "hidden"}
        ]
    }))
    .unwrap()
}

#[test]
fn a_status_takes_the_same_colour_by_its_name_as_the_old_client_gave_it() {
    let hex = |s| parse_color(s).unwrap();
    assert_eq!(status_color("Mending"), hex("#ffa8d9"));
    assert_eq!(status_color("Ward of Light"), hex("#63e6d0"));
    assert_eq!(parse_color("#12345"), None);
    assert_eq!(parse_color("red"), None);
}

#[test]
fn spots_offer_only_the_statuses_your_class_puts_on_others() {
    let shown = spot_statuses(&cleric());
    assert_eq!(
        shown,
        [
            ("mending".to_string(), "Mending".to_string()),
            ("ward".to_string(), "Ward of Light".to_string()),
        ],
        "not one on yourself, nor a hidden one"
    );
}

#[test]
fn a_cell_shows_your_statuses_on_them_at_their_spots() {
    let shown = spot_statuses(&cleric());
    let spot = |spot: &str, status: &str, color: &str, show: &str| GridSpot {
        spot: spot.into(),
        status: status.into(),
        color: color.into(),
        show: show.into(),
    };
    let spots = [
        spot("left", "mending", "", "number"),
        spot("top", "ward", "#ff0000", "dot"),
        spot("bottom", "focus", "", "dot"),
        spot("right", "ward", "", "number"),
    ];
    let held = |status: &str, from, lasts| ShownStatus {
        status: status.into(),
        from,
        lasts,
        ..Default::default()
    };
    // Mending from you with 4.2s left, a ward from someone else, and your ward that never ends.
    let on = [
        held("mending", 1, 4.2),
        held("ward", 2, 0.0),
        held("ward", 1, 0.0),
    ];
    let marks = spots_on(&on, &spots, &shown, 1, |s| (s.lasts > 0.0).then_some(s.lasts));
    assert_eq!(
        marks,
        [
            SpotMark {
                spot: "top",
                color: Color32::from_rgb(0xff, 0, 0),
                text: String::new(),
            },
            SpotMark {
                spot: "right",
                color: status_color("Ward of Light"),
                text: String::new(),
            },
            SpotMark {
                spot: "left",
                color: status_color("Mending"),
                text: "5".into(),
            },
        ],
        "a ward that never ends is a dot; focus isn't one a spot can show"
    );
}

#[test]
fn picking_a_spot_replaces_it_and_drops_a_colour_that_is_the_statuses_own() {
    let shown = spot_statuses(&cleric());
    let spots = with_spot(
        &[],
        "top",
        "mending",
        Some(status_color("Mending")),
        "number",
        &shown,
    );
    assert_eq!(spots.len(), 1);
    assert_eq!((spots[0].color.as_str(), spots[0].show.as_str()), ("", "number"));
    let spots = with_spot(
        &spots,
        "top",
        "ward",
        Some(Color32::from_rgb(0, 0x80, 0xff)),
        "dot",
        &shown,
    );
    assert_eq!(
        (spots[0].status.as_str(), spots[0].color.as_str()),
        ("ward", "#0080ff")
    );
    assert!(with_spot(&spots, "top", "", None, "dot", &shown).is_empty());
}
