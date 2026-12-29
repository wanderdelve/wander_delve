use super::caves::{CaveGround, CavesAs, cave_mesh, floors_only, variation_id, variation_row, variations};
use crate::looks::LOOKS;
use wanderdelve_ground::cave_regions::Themed;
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
        &Themed::plain(CaveTheme::plain(false)),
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
        &Themed::plain(CaveTheme::plain(false)),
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
        &Themed::plain(CaveTheme::plain(false)),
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
            &Themed::plain(CaveTheme::plain(hewn)),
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
        decals: Vec::new(),
        rock: [255, 0, 0],
        floor: [0, 0, 255],
        grain: "carved".into(),
        rock_texture: Some("ice".into()),
        floor_texture: Some("nothing-like-it".into()),
        atmosphere: None,
        variation: Default::default(),
        floors: None,
        walls: None,
        ceilings: None,
        scatters: Vec::new(),
        clutter: Vec::new(),
    };
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        &Themed::plain(theme.clone()),
        &Flat,
    );
    assert_eq!(mesh[0].theme, 2.0);
    assert_eq!(mesh[0].color, [0.0, 0.0, 1.0], "the floor");
    assert_eq!(mesh[3].color, [1.0, 0.0, 0.0], "the wall");
    let texture = |look: f32| LOOKS.textures[usize::from(LOOKS.texture[look as usize])].as_str();
    let [rock, floor, _] = mesh[0].looks;
    assert_eq!(texture(rock), "ice");
    assert_eq!(
        texture(floor),
        "soil",
        "its grain's, where there's none by its name"
    );
}

/// A slope rising `deg` degrees toward +x, 4 ft across, facing up.
fn slope(deg: f64) -> (Vec<f64>, Vec<u32>) {
    let rise = 4.0 * deg.to_radians().tan();
    let p = vec![0.0, -40.0, 0.0, 0.0, -40.0, 4.0, 4.0, -40.0 + rise, 0.0];
    (p, vec![0, 1, 2])
}

fn drawn(deg: f64, how: CavesAs) -> Vec<super::caves::CaveVertex> {
    let (p, i) = slope(deg);
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        &Themed::plain(CaveTheme::plain(false)),
        &Flat,
    );
    floors_only(mesh, how)
}

#[test]
fn floors_only_keeps_what_a_mob_stands_on_lit_as_the_ground() {
    let (p, i) = floor_and_wall(10.0, -40.0);
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        &Themed::plain(CaveTheme::plain(false)),
        &Flat,
    );
    assert_eq!(floors_only(mesh.clone(), CavesAs::Played), mesh);
    let floors = floors_only(mesh, CavesAs::Floors);
    assert_eq!(floors.len(), 3, "the wall's gone");
    assert!(
        floors
            .iter()
            .all(|v| v.ground == 1.0 && v.day == 1.0 && v.looks == [-1.0; 3])
    );
    assert_eq!(drawn(65.0, CavesAs::Floors).len(), 3, "a mob climbs 65°");
    assert!(drawn(75.0, CavesAs::Floors).is_empty(), "nobody stands on 75°");
}

#[test]
fn walkable_floors_are_green_where_a_character_walks_and_amber_where_only_a_mob_does() {
    let green = drawn(30.0, CavesAs::Walkable)[0].color;
    let amber = drawn(60.0, CavesAs::Walkable)[0].color;
    assert!(green[1] > green[0] && green[1] > green[2], "{green:?}");
    assert!(amber[0] > amber[1] && amber[1] > amber[2], "{amber:?}");
    assert_ne!(
        drawn(30.0, CavesAs::Floors)[0].color,
        green,
        "untinted keeps its own"
    );
}

#[test]
fn a_themes_rock_variation_gets_a_row_shared_by_every_theme_varied_alike() {
    use wanderdelve_ground::cave_themes::{Strata, Variation};
    let mut basalt = CaveTheme::plain(false);
    basalt.variation = Variation {
        strata: Some(Strata {
            color: [51, 0, 255],
            every: 3.0,
            strength: 0.25,
        }),
        contrast: Some(0.9),
        ..Default::default()
    };
    let row = variation_row(&basalt);
    assert_eq!(row[0], [0.2, 0.0, 1.0, 0.25]);
    assert_eq!(row[1][3], 0.0, "no streaks");
    assert_eq!(
        row[3],
        [3.0, 8.0, 0.9, 0.0],
        "spacing, patch size, contrast, sheen"
    );
    assert_eq!(row[4][0], 1.2, "the usual wear");
    assert_eq!(row[5][3], 0.0, "no veins");
    let mut lava = basalt.clone();
    lava.variation.veins = Some(wanderdelve_ground::cave_themes::Veins {
        color: [255, 0, 0],
        strength: 0.5,
        size: 20.0,
        width: 0.9,
        fine: 0.25,
        glow: Some(wanderdelve_ground::cave_themes::VeinGlow {
            color: [255, 0, 0],
            share: 0.75,
        }),
    });
    let lava = variation_row(&lava);
    assert_eq!(lava[5], [1.0, 0.0, 0.0, 0.5]);
    assert_eq!(
        lava[6],
        [20.0, 0.5, 0.25, 0.75],
        "size, width at most half a block, fine, glow"
    );
    assert_eq!(lava[7], [1.0, 0.0, 0.0, 0.0], "the glow's colour, linear");
    let mut smooth = CaveTheme::plain(false);
    smooth.grain = "smooth".into();
    assert_eq!(variation_row(&smooth)[3][3], 1.0, "smooth rock shines");
    let id = variation_id(&basalt);
    assert!(id >= 0.0);
    assert_eq!(variation_id(&basalt.clone()), id);
    assert_ne!(variation_id(&smooth), id);
    assert_eq!(variations()[id as usize], row);
    let (p, i) = floor_and_wall(10.0, -40.0);
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        &Themed::plain(basalt.clone()),
        &Flat,
    );
    assert!(mesh.iter().all(|v| v.vary == [id; 3]));
}

#[test]
fn a_theme_draws_its_floors_walls_and_ceilings_each_as_it_sets_them_apart() {
    use wanderdelve_ground::cave_themes::{Facing, Variation};
    let mut theme = CaveTheme::plain(false);
    theme.floors = Some(Facing {
        color: Some([0, 255, 0]),
        grain: Some("smooth".into()),
        texture: Some("ice".into()),
        variation: Variation {
            wear: Some(1.0),
            ..Default::default()
        },
    });
    theme.ceilings = Some(Facing {
        color: Some([255, 0, 255]),
        ..Default::default()
    });
    let (mut p, mut i) = floor_and_wall(10.0, -40.0);
    // And a ceiling facing down over them.
    p.extend([10.0, -30.0, 0.0, 14.0, -30.0, 0.0, 10.0, -30.0, 4.0]);
    i.extend([6, 7, 8]);
    let mesh = cave_mesh(
        std::iter::once((p.as_slice(), i.as_slice())),
        &Themed::plain(theme.clone()),
        &Flat,
    );
    assert!(mesh[6].normal[1] < -0.99, "the ceiling faces down");
    let colors: Vec<[f32; 3]> = [0, 3, 6].iter().map(|&k| mesh[k].color).collect();
    assert_eq!(colors, [[0.0, 1.0, 0.0], [110.0 / 255.0; 3], [1.0, 0.0, 1.0]]);
    assert_eq!(
        [0, 3, 6].map(|k| mesh[k].theme),
        [1.0, 0.0, 0.0],
        "the floor's own grain"
    );
    let texture = |look: f32| LOOKS.textures[usize::from(LOOKS.texture[look as usize])].as_str();
    let [wall, floor, ceiling] = mesh[0].looks;
    assert_eq!(
        [texture(wall), texture(floor), texture(ceiling)],
        ["slab", "ice", "slab"]
    );
    let [walls, floors, ceilings] = mesh[0].vary;
    assert_eq!(walls, variation_id(&CaveTheme::plain(false)));
    assert_eq!(ceilings, walls, "a ceiling varied as the rest");
    assert_ne!(floors, walls);
    assert_eq!(variations()[floors as usize][4][0], 1.0, "the floor's own wear");
    assert_eq!(variations()[floors as usize][3][3], 1.0, "smooth grain shines");
    assert!(
        mesh.iter()
            .all(|v| v.vary == mesh[0].vary && v.looks == mesh[0].looks)
    );
}

#[test]
fn a_region_draws_its_part_of_the_rock_in_its_theme_blending_out_over_its_edge() {
    use super::caves::{OTHER_STEP, other_of, variation_ids};
    use wanderdelve_ground::cave_regions::ThemedRegion;
    use wanderdelve_source::caves::{Region, Sphere};
    let hot = CaveTheme {
        rock: [255, 0, 0],
        floor: [255, 0, 0],
        grain: "smooth".into(),
        ..CaveTheme::plain(false)
    };
    let themed = Themed {
        theme: CaveTheme::plain(false),
        regions: vec![ThemedRegion {
            region: Region {
                id: "r1".into(),
                theme: "hot".into(),
                sphere: Some(Sphere {
                    at: [0.0, -40.0, 0.0],
                    radius: 20.0,
                }),
                prism: None,
            },
            theme: hot.clone(),
        }],
    };
    // A floor well in it, one at its edge, and one out of it.
    let (mut p, mut i) = (Vec::new(), Vec::new());
    for x0 in [0.0, 18.0, 60.0] {
        let (q, _) = floor_and_wall(x0, -40.0);
        let n = (p.len() / 3) as u32;
        p.extend(&q[..9]);
        i.extend([n, n + 1, n + 2]);
    }
    let mesh = cave_mesh(std::iter::once((p.as_slice(), i.as_slice())), &themed, &Flat);
    let (inside, edge, out) = (&mesh[0], &mesh[3..6], &mesh[6]);
    assert_eq!((inside.mix, inside.color), (1.0, [1.0, 0.0, 0.0]));
    assert_eq!(inside.theme, 1.0, "the region's grain");
    let ids = variation_ids(&hot);
    let looks = super::caves::looks_of(&hot);
    assert_eq!(inside.other, std::array::from_fn(|k| other_of(looks[k], ids[k])));
    assert_eq!(
        inside.vary,
        variation_ids(&CaveTheme::plain(false)),
        "over the network's own"
    );
    assert!(
        edge.iter().any(|v| v.mix > 0.0 && v.mix < 1.0),
        "blends over its edge"
    );
    assert_eq!((out.mix, out.theme), (0.0, 0.0));
    assert_eq!(
        out.color,
        CaveTheme::plain(false).floor.map(|v| f32::from(v) / 255.0)
    );
    assert!(
        OTHER_STEP > super::caves::VARIATIONS_MAX as f32,
        "a row fits under a look"
    );
}
