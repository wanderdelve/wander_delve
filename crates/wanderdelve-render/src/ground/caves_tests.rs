use super::caves::{CaveGround, cave_mesh};
use crate::looks::LOOKS;
use wanderdelve_ground::cave_themes::CaveTheme;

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
        &CaveTheme::plain(false),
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
        &CaveTheme::plain(false),
        &Flat,
    );
    assert_eq!(mesh[0].day, 0.0);
    assert!((mesh[6].day - 0.75).abs() < 1e-6, "{}", mesh[6].day);
    assert_eq!(mesh[6].ground_color, [0.2, 0.6, 0.2]);
}

#[test]
fn in_a_mouth_what_lies_along_the_ground_is_drawn_as_the_ground() {
    let (p, i) = floor_and_wall(-10.0, -1.0);
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        &CaveTheme::plain(false),
        &Flat,
    );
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
fn a_plain_networks_grain_is_mined_where_its_hewn_else_jagged() {
    let (p, i) = floor_and_wall(10.0, -40.0);
    let grain = |hewn| {
        cave_mesh(
            std::iter::once((p.as_slice(), i.as_slice())),
            &CaveTheme::plain(hewn),
            &Flat,
        )[0]
        .theme
    };
    assert_eq!(grain(true), 3.0, "mined");
    assert_eq!(grain(false), 0.0, "jagged");
}

#[test]
fn a_themes_colours_and_grain_are_its_own() {
    let (p, i) = floor_and_wall(10.0, -40.0);
    let theme = CaveTheme {
        rock: [255, 0, 0],
        floor: [0, 0, 255],
        grain: "carved".into(),
        rock_texture: Some("ice".into()),
        floor_texture: Some("nothing-like-it".into()),
        atmosphere: None,
    };
    let mesh = cave_mesh(std::iter::once((p.as_slice(), i.as_slice())), &theme, &Flat);
    assert_eq!(mesh[0].theme, 2.0);
    assert_eq!(mesh[0].color, [0.0, 0.0, 1.0], "the floor");
    assert_eq!(mesh[3].color, [1.0, 0.0, 0.0], "the wall");
    let texture = |look: f32| LOOKS.textures[usize::from(LOOKS.texture[look as usize])].as_str();
    let [rock, floor] = mesh[0].looks;
    assert_eq!(texture(rock), "ice");
    assert_eq!(
        texture(floor),
        "soil",
        "its grain's, where there's none by its name"
    );
}
