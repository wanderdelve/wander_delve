use super::brush::Tool;
use super::cave_hands::*;
use wanderdelve_edit::cave_ops::Preview;
use wanderdelve_edit::drawn_caves::CaveHit;

/// Where a floor at 8 ft is met at (102, 8, 102).
fn floor() -> CaveHit {
    CaveHit {
        net: "den".into(),
        at: [102.0, 8.0, 102.0],
        rock: [100, 4, 100],
        air: [100, 8, 100],
        out: [0, 1, 0],
    }
}

#[test]
fn a_drag_works_every_half_its_reach_near_the_face_it_began_on() {
    let mut drag = Drag::new(&floor(), [0.0, -1.0, 0.0]);
    assert!(drag.floors && drag.works([102.0, 8.0, 102.0], 16.0));
    drag.last = Some([102.0, 8.0, 102.0]);
    assert!(!drag.works([109.0, 8.0, 102.0], 16.0), "not half of it yet");
    assert!(drag.works([110.0, 8.0, 102.0], 16.0));
    assert!(!drag.works([110.0, -9.0, 102.0], 16.0), "too far into the rock");
    assert!(!drag.works([105.0, 8.0, 102.0], 4.0) && drag.works([106.0, 8.0, 102.0], 4.0));
}

#[test]
fn touches_ask_for_what_their_tools_do() {
    let mut hands = Hands::default();
    let (hit, way) = (floor(), [0.6, -0.8, 0.0]);
    let block = hands.op(Tool::Blocks, &hit, way, None);
    assert_eq!(
        (block["work"].as_str(), &block["at"][1]),
        (Some("carve"), &6.0.into())
    );
    hands.fills = true;
    let block = hands.op(Tool::Blocks, &hit, way, None);
    assert_eq!(
        (block["work"].as_str(), &block["at"][1]),
        (Some("fill"), &10.0.into())
    );
    hands.resize(1);
    hands.tip = Tip::Cylinder;
    let sculpt = hands.op(Tool::Sculpt, &hit, way, None);
    assert_eq!(sculpt["radius"], 8.0);
    assert_eq!(
        (sculpt["shape"].as_str(), sculpt["work"].as_str()),
        (Some("cylinder"), Some("fill"))
    );
    let smooth = hands.op(Tool::SmoothRock, &hit, way, None);
    assert_eq!(
        (smooth["work"].as_str(), &smooth["at"][0]),
        (Some("smooth"), &102.0.into())
    );
    // A drag keeps the height and face it began with.
    let began = Drag {
        level: 20.0,
        ..Drag::new(&hit, [0.0, 1.0, 0.0])
    };
    let flat = hands.op(Tool::FlattenRock, &hit, way, Some(&began));
    assert_eq!(
        (&flat["level"], flat["face"].as_str()),
        (&20.0.into(), Some("ceiling"))
    );
    hands.resize(20);
    assert_eq!(hands.size, 16);
    hands.resize(-20);
    assert_eq!(hands.size, 1);
}

#[test]
fn a_stamp_faces_away_on_a_floor_and_out_of_or_into_a_wall() {
    let mut stamp = Stamp::default();
    let op = stamp.op(&floor(), [0.7, -0.6, 0.02]);
    assert_eq!(
        (op["yaw"].as_f64(), op["at"][1].as_f64()),
        (Some(90.0), Some(8.0))
    );
    let wall = CaveHit {
        out: [-1, 0, 0],
        at: [100.0, 13.0, 102.0],
        ..floor()
    };
    assert_eq!(stamp.op(&wall, [1.0, 0.0, 0.0])["yaw"], 270.0);
    assert_eq!(stamp.op(&wall, [1.0, 0.0, 0.0])["at"][1], 12.0);
    stamp.take_kind("alcove");
    stamp.turn = 15.0;
    assert_eq!(stamp.op(&wall, [1.0, 0.0, 0.0])["yaw"], 105.0);
    assert_eq!(stamp.size, [16.0, 10.0, 12.0], "its own size");
}

#[test]
fn a_box_spans_its_blocks_and_grows_by_its_side_facing_you() {
    let corners = Corners {
        net: "den".into(),
        a: [12, 4, 0],
        b: None,
    };
    let mut hands = Hands {
        corners: Some(corners),
        ..Hands::default()
    };
    assert_eq!(hands.box_op(), None);
    let corners = hands.corners.as_mut().unwrap();
    corners.b = Some([0, 8, 0]);
    assert_eq!(corners.span(), Some([[0.0, 4.0, 0.0], [16.0, 12.0, 4.0]]));
    corners.grow([0.9, 0.0, 0.1], 1);
    assert_eq!(corners.span().unwrap()[0][0], -4.0, "the low side, looking up x");
    corners.grow([-0.9, 0.0, 0.1], -1);
    assert_eq!(corners.span().unwrap()[1][0], 12.0);
    let op = hands.box_op().unwrap();
    assert_eq!(op["size"], serde_json::json!([16.0, 8.0, 4.0]));
    assert_eq!(op["at"], serde_json::json!([4.0, 8.0, 2.0]));
}

#[test]
fn outlines_go_round_blocks_together() {
    let of = |blocks: &[[i32; 3]]| {
        let preview = Preview {
            opened: blocks.to_vec(),
            filled: vec![],
        };
        Outlines::from(&preview).opened.len()
    };
    assert_eq!(of(&[[0, 0, 0]]), 12);
    // Two side by side: 8 round their ends, and 4 long sides in two pieces each.
    assert_eq!(of(&[[0, 0, 0], [4, 0, 0]]), 16);
    assert_eq!(box_lines([[0.0; 3], [4.0; 3]]).len(), 12);
    assert_eq!(face_lines(&floor())[2], [104.0, 8.0, 104.0]);
    for tip in Tip::ALL {
        assert!(tip_lines(tip, [0.0; 3], 8.0).len() >= 3);
    }
}

#[test]
fn a_turn_is_shown_clockwise_and_kept_the_other_way() {
    use crate::editor::placing::turn_shown;
    assert_eq!(
        [0.0, 90.0, 270.0, 345.0].map(turn_shown),
        [0.0, 270.0, 90.0, 15.0]
    );
    for kept in [0.0, 15.0, 180.0, 330.0] {
        assert_eq!(turn_shown(turn_shown(kept)), kept, "{kept}");
    }
}
