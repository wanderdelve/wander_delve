use super::cave_decals::{DECAL_LOOKS, DECAL_PX, Decal, clip_decals, decal_pictures};
use super::caves::CaveVertex;

/// A floor 20 ft square at y 0, facing up, two triangles wound to face the air, and a wall at x 10
/// facing west, each corner lit by its x.
fn rock() -> Vec<CaveVertex> {
    let v = |at: [f32; 3], normal: [f32; 3]| CaveVertex {
        at,
        normal,
        color: [at[0] / 20.0, 0.5, 0.5],
        theme: 2.0,
        ..Default::default()
    };
    let up = [0.0, 1.0, 0.0];
    let west = [-1.0, 0.0, 0.0];
    vec![
        v([-10.0, 0.0, -10.0], up),
        v([-10.0, 0.0, 10.0], up),
        v([10.0, 0.0, 10.0], up),
        v([-10.0, 0.0, -10.0], up),
        v([10.0, 0.0, 10.0], up),
        v([10.0, 0.0, -10.0], up),
        v([10.0, 0.0, -10.0], west),
        v([10.0, 0.0, 10.0], west),
        v([10.0, 10.0, 10.0], west),
    ]
}

fn on_floor(at: [f32; 3], size: [f32; 2]) -> Decal {
    Decal {
        at,
        facing: [0.0, -1.0, 0.0],
        up: [0.0, 0.0, -1.0],
        size,
        depth: 1.0,
        look: 0,
        glow: Some([1.0, 0.4, 0.1, 0.8]),
    }
}

#[test]
fn a_decal_lies_on_the_rock_in_its_box_lifted_off_it_and_lit_as_it_is() {
    let (corners, extra) = clip_decals(&rock(), &[on_floor([2.0, 0.0, 3.0], [4.0, 2.0])]);
    assert_eq!(corners.len(), extra.len());
    assert!(!corners.is_empty() && corners.len() % 3 == 0);
    let area: f32 = corners
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|v| glam::Vec3::from(v.at));
            (b - a).cross(c - a).length() / 2.0
        })
        .sum();
    assert!((area - 8.0).abs() < 1e-3, "its 4 by 2 ft on the floor: {area}");
    for (v, e) in corners.iter().zip(&extra) {
        assert!(
            (v.at[0] - 2.0).abs() <= 2.0 + 1e-4 && (v.at[2] - 3.0).abs() <= 1.0 + 1e-4,
            "{v:?}"
        );
        assert!((v.at[1] - 0.04).abs() < 1e-4, "lifted: {}", v.at[1]);
        assert!(
            (v.color[0] - v.at[0] / 20.0).abs() < 1e-4,
            "the rock's own, blended"
        );
        assert_eq!(v.theme, 2.0);
        let [u, t, look, share] = e.picture;
        assert!((-1e-4..=1.0001).contains(&u) && (-1e-4..=1.0001).contains(&t));
        assert_eq!((look, share), (0.0, 0.8));
        assert_eq!(e.glow, [1.0, 0.4, 0.1, 0.0]);
    }
    // Its picture's up is north, -z: its far edge north is the picture's top.
    let top = corners
        .iter()
        .zip(&extra)
        .find(|(v, _)| v.at[2] < 2.0 + 1e-3)
        .unwrap();
    assert!(top.1.picture[1] < 1e-3, "{:?}", top.1);
}

#[test]
fn a_decal_lies_only_on_rock_facing_back_at_it() {
    // Over the floor's edge by the wall, facing down: on the floor, never the wall.
    let (corners, _) = clip_decals(&rock(), &[on_floor([9.0, 1.0, 0.0], [4.0, 4.0])]);
    assert!(!corners.is_empty());
    assert!(
        corners.iter().all(|v| v.normal == [0.0, 1.0, 0.0]),
        "only the floor's"
    );
    // And one facing east, into the wall, lies on the wall alone.
    let on_wall = Decal {
        at: [10.0, 4.0, 0.0],
        facing: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        ..on_floor([0.0; 3], [4.0, 4.0])
    };
    let (corners, _) = clip_decals(&rock(), &[on_wall]);
    assert!(!corners.is_empty());
    assert!(corners.iter().all(|v| v.normal == [-1.0, 0.0, 0.0]));
    // One out in the air, past its depth from any rock, lies on nothing.
    let (corners, _) = clip_decals(&rock(), &[on_floor([0.0, 5.0, 0.0], [4.0, 4.0])]);
    assert!(corners.is_empty());
}

#[test]
fn every_decal_picture_is_drawn_and_none_is_blank() {
    let all = decal_pictures();
    let one = (DECAL_PX * DECAL_PX * 4) as usize;
    assert_eq!(all.len(), DECAL_LOOKS.len() * one);
    for (n, picture) in all.chunks(one).enumerate() {
        assert!(
            picture.chunks(4).any(|p| p[3] > 128),
            "{:?} is blank",
            DECAL_LOOKS[n]
        );
    }
}
