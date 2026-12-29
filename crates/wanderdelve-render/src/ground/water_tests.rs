use wanderdelve_ground::{CELL_CORNERS, CELL_FT, DrawnTile, TILE_CELLS, TILE_FT};

use crate::ground::water::{look_of, water_surface};

const CELLS: usize = TILE_CELLS * TILE_CELLS;

/// A tile of ground at `ground` ft, with water at `level` over the cells `wet` picks, of `kind`.
fn tile(ground: f32, level: f32, kind: u8, wet: impl Fn(usize, usize) -> bool) -> DrawnTile {
    let mut levels = vec![f32::NAN; CELLS];
    for j in 0..TILE_CELLS {
        for i in 0..TILE_CELLS {
            if wet(i, j) {
                levels[j * TILE_CELLS + i] = level;
            }
        }
    }
    DrawnTile {
        biomes: wanderdelve_ground::Biomes::stock(),
        heights: vec![ground; CELL_CORNERS * CELL_CORNERS],
        terrain: vec![0; CELLS],
        level: Some(levels),
        kind: vec![kind; CELLS],
        flow: None,
        paint: None,
        mouth: None,
        road: None,
        ways: None,
    }
}

fn dry(ground: f32) -> DrawnTile {
    DrawnTile {
        biomes: wanderdelve_ground::Biomes::stock(),
        level: None,
        kind: Vec::new(),
        ..tile(ground, 0.0, 0, |_, _| false)
    }
}

#[test]
fn deep_still_water_is_drawn_a_quad_a_row_and_dry_tiles_have_none() {
    let lake = tile(-10.0, 0.0, 1, |_, _| true);
    let quads = water_surface((0, 0), |di, dj| (di == 0 && dj == 0).then_some(&lake)).unwrap();
    assert_eq!(quads.len(), TILE_CELLS * 6, "one quad a row");
    assert!(quads.iter().all(|v| v.at[1] == 0.0 && v.depth == 10.0));
    let right = quads.iter().map(|v| v.at[0]).fold(f32::MIN, f32::max);
    assert_eq!(right, TILE_FT as f32);
    let land = dry(5.0);
    assert!(water_surface((0, 0), |di, dj| (di == 0 && dj == 0).then_some(&land)).is_none());
}

#[test]
fn running_water_is_drawn_a_cell_at_a_time_eased_at_its_corners() {
    let mut river = tile(-10.0, 0.0, 4, |i, _| i < 4);
    let mut flow = vec![0.0; CELLS * 2];
    for j in 0..TILE_CELLS {
        for i in 0..4 {
            flow[2 * (j * TILE_CELLS + i) + 1] = 6.0;
        }
    }
    river.flow = Some(flow);
    let quads = water_surface((2, 3), |di, dj| (di == 0 && dj == 0).then_some(&river)).unwrap();
    assert_eq!(quads.len(), TILE_CELLS * 4 * 6);
    let x0 = 2.0 * TILE_FT as f32;
    // Inside it runs south at full speed; at its bank's corners, half of it, beside dry cells.
    let at = |x: f32, z: f32| quads.iter().find(|v| v.at[0] == x && v.at[2] == z).unwrap();
    let z = 3.0 * TILE_FT as f32 + 10.0 * CELL_FT as f32;
    assert_eq!(at(x0 + 2.0 * CELL_FT as f32, z).flow, [0.0, 6.0]);
    assert_eq!(
        at(x0 + 4.0 * CELL_FT as f32, z).flow,
        [0.0, 6.0],
        "dry cells don't count"
    );
}

#[test]
fn the_sea_reaches_a_cell_onto_ground_rising_out_of_it() {
    // Sea in the west tile; the east tile's dry, its ground rising over sea level.
    let sea = tile(-20.0, 0.0, 0, |_, _| true);
    let shore = dry(2.0);
    let quads = water_surface((1, 0), |di, dj| match (di, dj) {
        (0, 0) => Some(&shore),
        (-1, 0) => Some(&sea),
        _ => None,
    })
    .unwrap();
    let xs: Vec<f32> = quads.iter().map(|v| v.at[0]).collect();
    let east = xs.iter().copied().fold(f32::MIN, f32::max);
    assert_eq!(
        east,
        TILE_FT as f32 + CELL_FT as f32,
        "a cell into the shore tile"
    );
    assert!(quads.iter().all(|v| v.depth == -2.0), "under the ground, hidden");
    // Ground under the sea there: nothing to hide, so not drawn.
    let low = dry(-5.0);
    assert!(
        water_surface((1, 0), |di, dj| match (di, dj) {
            (0, 0) => Some(&low),
            (-1, 0) => Some(&sea),
            _ => None,
        })
        .is_none()
    );
}

#[test]
fn biomes_change_how_water_looks() {
    let lake = look_of(1, 0, &wanderdelve_ground::Biomes::stock());
    assert!(!lake.lava && lake.opacity == 0.85);
    let volcanic = look_of(
        1,
        wanderdelve_ground::Biomes::stock().first[26] as u16,
        &wanderdelve_ground::Biomes::stock(),
    );
    assert!(volcanic.lava && volcanic.opacity == 1.0);
    let snowy = look_of(
        1,
        wanderdelve_ground::Biomes::stock().first[9] as u16,
        &wanderdelve_ground::Biomes::stock(),
    );
    assert_eq!(snowy.still, 1.0);
}

#[test]
fn a_caves_water_is_a_quad_at_each_columns_top_marked_as_in_a_cave_and_a_sump_has_none() {
    use wanderdelve_ground::cave_pools::{Flow, Liquid, Wet};
    let wet = |level: f64, liquid: Liquid| Wet {
        bottom: -40.0,
        ceiling: -20.0,
        level,
        liquid,
        flow: Some(Flow { way: 0.0, speed: 2.0 }),
        pool: 0,
        light: Default::default(),
    };
    let columns = [
        ([100.0, 200.0], wet(-30.0, Liquid::Water)),
        ([104.0, 200.0], wet(-30.0, Liquid::Lava)),
        ([108.0, 200.0], wet(-10.0, Liquid::Water)),
    ];
    let mesh = super::water::cave_water_surface(&columns);
    let fall = wanderdelve_ground::cave_pools::Fall {
        at: [20.0, 4.0],
        across: [0.0, 1.0],
        width: 4.0,
        top: 6.0,
        bottom: -2.0,
        liquid: Liquid::Water,
        flow: wanderdelve_ground::cave_pools::Flow {
            way: 90.0,
            speed: 3.0,
        },
    };
    let sheet = super::water::cave_falls(&[fall]);
    assert_eq!(sheet.len(), 6);
    let (xs, ys, zs) = (
        sheet.iter().map(|v| v.at[0]).collect::<Vec<_>>(),
        sheet.iter().map(|v| v.at[1]).collect::<Vec<_>>(),
        sheet.iter().map(|v| v.at[2]).collect::<Vec<_>>(),
    );
    assert!(xs.iter().all(|&x| x == 20.0), "it stands on the line: {xs:?}");
    assert_eq!(
        (
            ys.iter().copied().fold(f32::MAX, f32::min),
            ys.iter().copied().fold(f32::MIN, f32::max)
        ),
        (-2.0, 6.0)
    );
    assert_eq!(
        (
            zs.iter().copied().fold(f32::MAX, f32::min),
            zs.iter().copied().fold(f32::MIN, f32::max)
        ),
        (2.0, 6.0)
    );
    assert!(
        sheet
            .iter()
            .all(|v| v.still == 0.0 && v.flow[0] > 7.0 && v.emissive[3] == 2.0),
        "rushing, a fall"
    );
    assert_eq!(mesh.len(), 12, "two quads, the sump's left out");
    assert!(
        mesh.iter()
            .all(|v| v.at[1] == -30.0 && v.emissive[3] == 1.0 && v.depth == 10.0)
    );
    assert!(
        mesh.iter()
            .all(|v| (v.flow[1] - 2.0).abs() < 1e-6 && v.still == 0.0),
        "it flows south"
    );
    assert_eq!(mesh.iter().filter(|v| v.lava == 1.0).count(), 6);
    let xs: Vec<f32> = mesh[..6].iter().map(|v| v.at[0]).collect();
    assert!(xs.iter().all(|x| (100.0..=104.0).contains(x)));
}
