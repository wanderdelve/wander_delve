use super::caves::{CaveGround, cave_mesh, theme_of};

/// Flat ground at height 0, a mouth west of x = 0, grass green.
struct Flat;

impl CaveGround for Flat {
    fn height_at(&self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }

    fn in_mouth(&self, x: f64, _z: f64) -> bool {
        x < 0.0
    }

    fn color_at(&self, _x: f64, _z: f64) -> [f32; 3] {
        [0.2, 0.6, 0.2]
    }
}

/// A floor facing up at height `y`, from x0 to x0 + 4, and a wall facing east beside it.
fn floor_and_wall(x0: f64, y: f64) -> (Vec<f64>, Vec<u32>) {
    let p = vec![
        x0,
        y,
        0.0,
        x0,
        y,
        4.0,
        x0 + 4.0,
        y,
        0.0, // floor, wound to face up
        x0,
        y,
        0.0,
        x0,
        y + 4.0,
        0.0,
        x0,
        y,
        4.0, // wall, facing +x
    ];
    (p, vec![0, 1, 2, 3, 4, 5])
}

#[test]
fn walkable_floors_are_lighter_than_walls() {
    let (p, i) = floor_and_wall(10.0, -40.0);
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        theme_of(false),
        &Flat,
    );
    assert_eq!(mesh.len(), 6);
    assert!(
        mesh[0].normal[1] > 0.99,
        "the floor faces up: {:?}",
        mesh[0].normal
    );
    assert!(
        mesh[0].color[0] > mesh[3].color[0],
        "floor {:?}, wall {:?}",
        mesh[0].color,
        mesh[3].color
    );
    assert!(mesh.iter().all(|v| v.ground == 0.0 && v.day == 0.0));
}

#[test]
fn deep_rock_gets_no_day_and_rock_near_the_ground_does() {
    let (deep, i) = floor_and_wall(10.0, -40.0);
    let (near, _) = floor_and_wall(10.0, -3.0);
    let mesh = cave_mesh(
        [(deep.as_slice(), i.as_slice()), (near.as_slice(), i.as_slice())].into_iter(),
        0,
        &Flat,
    );
    assert_eq!(mesh[0].day, 0.0);
    assert!((mesh[6].day - 0.75).abs() < 1e-6, "{}", mesh[6].day);
    assert_eq!(mesh[6].ground_color, [0.2, 0.6, 0.2]);
}

#[test]
fn in_a_mouth_what_lies_along_the_ground_is_drawn_as_the_ground() {
    let (p, i) = floor_and_wall(-10.0, -1.0);
    let mesh = cave_mesh(std::iter::once((p.as_slice(), i.as_slice())), 0, &Flat);
    assert!(
        mesh[..3].iter().all(|v| v.ground == 1.0),
        "the floor's the ground"
    );
    assert!(mesh[3..].iter().all(|v| v.ground == 0.0), "the wall's rock");
    assert!(
        mesh[0].color[1] < 0.6,
        "the ground's colour made linear: {:?}",
        mesh[0].color
    );
}

#[test]
fn hewn_networks_are_mined() {
    assert_eq!(super::caves::THEMES[theme_of(true)], "mined");
    assert_eq!(super::caves::THEMES[theme_of(false)], "jagged");
}
