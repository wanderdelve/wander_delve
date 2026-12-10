use wanderdelve_source::caves::{Span, Voxels};

use crate::baking::Network;
use crate::entrance_mouths::{entrance_mouth, mouth_tiles};

/// A room whose floor is at -20 ft with columns [i0, i1) x [k0, k1) of it open up to 12 ft, its
/// rim at 8 ft.
fn shaft(open: [usize; 4]) -> Network {
    let mut v = Voxels::empty([0, 0, 0], [1000, -20, 1000], [1100, 12, 1100]);
    let (w, _) = v.size();
    for k in 5..20 {
        for i in 5..20 {
            let up = (open[0]..open[1]).contains(&i) && (open[2]..open[3]).contains(&k);
            v.columns[k * w + i] = vec![Span {
                floor: 0,
                height: if up { 8 } else { 4 },
                open: up,
            }];
        }
    }
    Network::of(&v)
}

#[test]
fn an_entrance_opens_a_mouth_round_its_open_columns() {
    let n = shaft([10, 13, 10, 13]);
    let m = entrance_mouth("e1", "pit", &n, [1046.0, 10.0, 1046.0], |_, _| {
        panic!("every point has a rim")
    })
    .expect("a mouth");
    assert_eq!(
        (m.net.as_str(), m.entrance.as_str(), m.locked),
        ("pit", "e1", false)
    );
    assert!(m.points.len() >= 8);
    assert!(m.heights.iter().all(|&h| h == 8.0), "at the rim: {:?}", m.heights);
    // Its points are on the columns' edge, 4 ft points from the origin: columns 260 to 263.
    for &[si, sj] in &m.points {
        assert!(
            (260..=263).contains(&si) && (260..=263).contains(&sj),
            "{si}, {sj}"
        );
    }
    assert!(m.inside(261.5, 261.5));
    assert!(!m.inside(259.5, 261.5));
    assert_eq!(mouth_tiles(&m), [(2, 2)]);
}

#[test]
fn an_entrance_with_no_air_open_near_it_makes_no_mouth() {
    let n = shaft([10, 13, 10, 13]);
    assert!(entrance_mouth("e1", "pit", &n, [1200.0, 10.0, 1200.0], |_, _| 0.0).is_none());
    let shut = shaft([0, 0, 0, 0]);
    assert!(entrance_mouth("e1", "pit", &shut, [1046.0, 10.0, 1046.0], |_, _| 0.0).is_none());
}

#[test]
fn columns_open_in_a_ring_make_one_mouth_round_what_they_close_in() {
    // A ring of open columns round a closed one.
    let mut v = Voxels::empty([0, 0, 0], [1000, -20, 1000], [1100, 12, 1100]);
    let (w, _) = v.size();
    for k in 10..13 {
        for i in 10..13 {
            let up = (i, k) != (11, 11);
            v.columns[k * w + i] = vec![Span {
                floor: 0,
                height: if up { 8 } else { 4 },
                open: up,
            }];
        }
    }
    let n = Network::of(&v);
    let m = entrance_mouth("e1", "pit", &n, [1044.0, 10.0, 1044.0], |_, _| 0.0).expect("a mouth");
    let mut seen = std::collections::HashSet::new();
    assert!(
        m.points.iter().all(|p| seen.insert(*p)),
        "its edge never comes back on itself"
    );
    assert!(m.inside(261.5, 261.5), "the closed column's taken in");
}
