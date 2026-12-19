use std::sync::Arc;

use super::*;

/// A join of networks `a` and `b`, 32 ft along +x from (100, 0, 50), its floor rising `rise`.
fn join(style: Style, rise: f64) -> Join {
    let end = |net: &str, at| End {
        into: Into::Net(net.into()),
        at,
    };
    Join {
        id: "j1".into(),
        ends: [end("a", [100.0, 0.0, 50.0]), end("b", [132.0, rise, 50.0])],
        width: 12.0,
        height: 12.0,
        style,
        theme: None,
    }
}

const STYLES: [Style; 3] = [Style::Crack, Style::Arch, Style::Timbered];

#[test]
fn a_join_is_read_from_its_record_and_written_back() {
    let record = serde_json::json!({
        "id": "j1", "width": 10.0, "height": 8.0, "style": "timbered",
        "ends": [{"net": "mine", "at": [0.0, 4.0, 0.0]}, {"structure": "house", "at": [0.0, 8.0, 24.0]}]
    });
    let join: Join = serde_json::from_value(record.clone()).unwrap();
    assert_eq!(join.ends[1].into, Into::Structure("house".into()));
    assert_eq!(join.nets().collect::<Vec<_>>(), ["mine"]);
    assert_eq!(serde_json::to_value(&join).unwrap(), record);
}

#[test]
fn the_way_through_has_a_floor_and_a_roof_and_each_half_is_its_ends_networks() {
    for style in STYLES {
        let p = Piece::of(join(style, 8.0)).unwrap();
        for x in [101.0, 110.3, 120.0, 131.0] {
            let air = p.air_at(x, 50.0).unwrap_or_else(|| panic!("{style:?} at {x}"));
            let floor = (x - 100.0) / 4.0;
            assert!(
                (air.span.floor - floor).abs() < 1e-6,
                "{style:?} at {x}: {:?}",
                air.span
            );
            assert!(air.span.ceiling > floor + 7.0, "{style:?} at {x}: {:?}", air.span);
            assert_eq!(air.net, if x < 116.0 { "a" } else { "b" });
        }
        assert!(p.air_at(110.0, 57.5).is_none(), "in its side");
        assert!(p.block_at(110.0, 57.5).is_some());
        assert!(p.block_at(110.0, 60.0).is_none() && p.block_at(99.0, 50.0).is_none());
    }
}

#[test]
fn an_end_in_a_doorway_is_drawn_from_the_middle_of_its_wall() {
    let west = |p: &Piece| {
        let (corners, _) = p.drawn();
        corners.chunks(3).map(|c| c[0]).fold(f64::INFINITY, f64::min)
    };
    for style in STYLES {
        let mut j = join(style, 4.0);
        assert_eq!(west(&Piece::of(j.clone()).unwrap()), 100.0);
        j.ends[0].into = Into::Structure("house".into());
        let p = Piece::of(j).unwrap();
        assert_eq!(west(&p), 100.0 + INTO_DOOR_FT);
        assert!(p.air_at(100.2, 50.0).is_some(), "there's floor in the doorway");
    }
}

#[test]
fn its_faces_close_round_the_block() {
    // Each of a closed surface's edges is on as many faces one way as the other, and what's inside
    // is the sum of its faces' volumes: less than nothing where they face the air round the rock.
    for style in [Style::Arch, Style::Crack] {
        let p = Piece::of(join(style, 0.0)).unwrap();
        let faces = p.inner.iter().chain(&p.outer);
        let volume: f64 = faces
            .clone()
            .map(|t| {
                let c = t.map(|q| [q[0] - 116.0, q[1] - 6.0, q[2] - 50.0]);
                let n = cross(&c);
                (c[0][0] * n[0] + c[0][1] * n[1] + c[0][2] * n[2]) / 6.0
            })
            .sum();
        let block = 18.0 * 16.0 * 32.0;
        assert!(
            volume > block * 0.4 && volume < block * 0.75,
            "{style:?}: {volume} of {block}"
        );
    }
}

#[test]
fn rock_is_cut_at_the_blocks_faces() {
    let p = Piece::of(join(Style::Arch, 0.0)).unwrap();
    // A floor 100 ft square, all round the near end.
    let corners = [
        [50.0, 0.0, 0.0],
        [50.0, 0.0, 100.0],
        [150.0, 0.0, 100.0],
        [150.0, 0.0, 0.0],
    ];
    let (left, indices) = p
        .cut(&corners.concat(), &[0, 1, 2, 0, 2, 3])
        .expect("the block's in it");
    let at = |i: u32| std::array::from_fn::<f64, 3, _>(|k| left[i as usize * 3 + k]);
    let mut whole = 0.0;
    for t in indices.as_chunks::<3>().0 {
        let t = t.map(at);
        whole += area(&t);
        let middle = [0, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
        assert!(
            p.block_at(middle[0], middle[1]).is_none(),
            "{middle:?} is in the block"
        );
        assert!(cross(&t)[1] > 0.0, "still facing up");
    }
    assert!((whole - (10_000.0 - 32.0 * 18.0)).abs() < 1e-6, "{whole}");
    assert!(
        p.cut(&[0.0, 0.0, 0.0, 9.0, 0.0, 0.0, 0.0, 0.0, 9.0], &[0, 1, 2])
            .is_none()
    );
}

#[test]
fn a_block_fills_the_air_round_it_and_its_top_can_be_stood_on() {
    let p = [Arc::new(Piece::of(join(Style::Arch, 0.0)).unwrap())];
    let cave = || {
        let span = BakeSpan {
            floor: -8.0,
            ceiling: 40.0,
        };
        vec![NetSpan {
            net: "a".into(),
            span,
        }]
    };
    let shown = |x, z| {
        let (air, tops) = joined(cave(), &p, x, z);
        let spans: Vec<_> = air.iter().map(|s| [s.span.floor, s.span.ceiling]).collect();
        (spans, tops)
    };
    assert_eq!(shown(90.0, 50.0), (vec![[-8.0, 40.0]], vec![]));
    assert_eq!(shown(110.0, 58.0), (vec![[-8.0, -2.0], [14.0, 40.0]], vec![14.0]));
    let (spans, _) = shown(110.0, 50.0);
    assert_eq!(spans.len(), 3);
    assert_eq!(spans[2][0], 0.0);
}

#[test]
fn ends_in_one_place_make_no_piece() {
    let mut j = join(Style::Arch, 0.0);
    j.ends[1].at = j.ends[0].at;
    assert!(Piece::of(j).is_none());
}

#[test]
fn rock_hanging_over_an_opening_is_seen_from_behind() {
    let p = Piece::of(join(Style::Arch, 0.0)).unwrap();
    let wall = |x: f64, low: f64| {
        // A wall across the way, facing -x, from `low` up.
        [[x, low, 44.0], [x, low, 56.0], [x, 20.0, 50.0]].concat()
    };
    let backs = |corners: Vec<f64>, t: [u32; 3]| {
        let mut out = (Vec::new(), Vec::new());
        p.backs(&corners, &t, &mut out);
        out.1.len() / 3
    };
    assert_eq!(backs(wall(96.0, 10.0), [0, 1, 2]), 1);
    assert_eq!(
        backs(wall(96.0, 10.0), [0, 2, 1]),
        0,
        "its front's to the opening"
    );
    assert_eq!(backs(wall(96.0, 15.0), [0, 1, 2]), 0, "over it");
    assert_eq!(backs(wall(80.0, 10.0), [0, 1, 2]), 0, "too far off");
    assert_eq!(backs(wall(136.0, 10.0), [0, 2, 1]), 1, "at the other end");
}
