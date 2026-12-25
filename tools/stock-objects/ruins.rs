//! What's left of old buildings: broken pillars, statues and steps, fallen columns and
//! masonry, a ruined arch and wall, a sunken tomb and a grave, a rusted fence, a dead tree.
//! Each keeps its old size, how it blocks and the gaps sight passes through.

use crate::kit::*;
use serde_json::json;
use std::f64::consts::TAU;

/// A sunk panel in old stone.
const BROKEN: Paint = Paint::Fixed("#6a665e");
/// Dug soil dried pale where it's spread round a grave.
const DUG_SOIL: Paint = Paint::Fixed("#9a7c5a");

pub fn build() -> Vec<Made> {
    vec![
        broken_pillar(),
        broken_statue(),
        broken_steps(),
        dead_tree().low_blocking().varying([0.9, 1.1], 0.1),
        fallen_column(),
        fallen_masonry(),
        grave_mound(),
        iron_fence().see_through(),
        ruined_arch(),
        ruined_wall(),
        tomb(),
    ]
}

/// A stone block `size` at `at`, turned `turn`, laid in courses.
fn block(size: [f64; 3], at: [f64; 3], turn: [f64; 3]) -> Piece {
    cuboid(size, at, Paint::Stone)
        .turned(turn)
        .wearing(Material::Stone, 1.5)
}

/// A pillar snapped off askew on its plinth, fluted, a drum of it fallen beside, moss at its foot.
fn broken_pillar() -> Made {
    let mut pieces = vec![
        block([3., 1., 3.], [0., 0.5, 0.], [0.; 3]),
        post(2.6, 0.4, [0., 1.2, 0.], Paint::LightStone),
        post(2.2, 6., [0., 4., 0.], Paint::Stone).wearing(Material::Stone, 1.5),
        cuboid([3., 2., 3.], [0.4, 7.8, 0.], Paint::LightStone)
            .turned([0., 0., 30.])
            .hole(),
        rod(2.2, 3., [3.5, 1.1, 1.2], Paint::Stone, -30., 0.).wearing(Material::Stone, 1.5),
        rod(2.3, 0.25, [2.2, 1.1, 0.45], Paint::LightStone, -30., 0.),
        sphere([2.4, 0.5, 2.], [0.4, 1.1, 0.4], Paint::Moss),
        dodecahedron([0.6, 0.4, 0.5], [-1.9, 0.2, 1.4], Paint::Stone),
        dodecahedron([0.45, 0.3, 0.4], [1.7, 0.15, -1.6], Paint::LightStone),
    ];
    for k in 0..8 {
        let a = k as f64 * TAU / 8.;
        pieces.push(post(
            0.3,
            5.6,
            [a.cos() * 1.02, 4.1, a.sin() * 1.02],
            Paint::LightStone,
        ));
    }
    made("broken pillar", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// A marble statue broken at the shoulders on its pedestal: legs under a robe's hem, the torso
/// standing askew, an arm's stump, its head fallen to the ground.
fn broken_statue() -> Made {
    let pieces = vec![
        block([3.4, 2.4, 3.4], [0., 1.2, 0.], [0.; 3]),
        cuboid([3.8, 0.4, 3.8], [0., 2.6, 0.], Paint::LightStone),
        cuboid([3.6, 0.3, 3.6], [0., 0.15, 0.], Paint::LightStone),
        cuboid([0.7, 3., 0.8], [-0.5, 4.3, 0.], Paint::Marble),
        cuboid([0.7, 2.2, 0.8], [0.5, 3.9, 0.], Paint::Marble),
        cuboid([1.9, 0.9, 1.1], [0., 3.25, 0.], Paint::Marble).wearing(Material::Stone, 1.),
        cuboid([1.9, 1.4, 1.], [0., 6.3, 0.], Paint::Marble).turned([0., 0., 8.]),
        cuboid([1.7, 0.6, 0.9], [0., 5.45, 0.], Paint::Marble).turned([0., 0., 4.]),
        sphere([0.7, 0.7, 0.7], [-1.05, 6.75, 0.], Paint::Marble),
        post(0.5, 0.3, [-0.1, 7.0, 0.], Paint::Marble),
        sphere([1., 1.2, 1.], [2.6, 0.5, 1.6], Paint::Marble).turned([30., 0., 70.]),
        cuboid([0.2, 0.3, 0.3], [2.6, 0.45, 2.15], Paint::Marble),
        sphere([2., 0.4, 1.4], [-1.2, 2.6, 1.2], Paint::Moss),
        dodecahedron([0.6, 0.4, 0.5], [1.8, 0.2, -1.4], Paint::Marble),
    ];
    made("broken statue", pieces).first(&[Paint::Stone, Paint::Marble, Paint::Moss])
}

/// Three steps of block, the top one broken, a block fallen from it, moss and grass in the
/// joints.
fn broken_steps() -> Made {
    let pieces = vec![
        block([6., 1., 2.], [0., 0.5, 0.], [0.; 3]),
        block([6., 1., 2.], [0., 1.5, 2.], [0.; 3]),
        block([4., 1., 2.], [-1., 2.5, 4.], [0.; 3]),
        cuboid([6.1, 0.15, 0.3], [0., 1.0, -0.9], Paint::LightStone),
        cuboid([6.1, 0.15, 0.3], [0., 2.0, 1.1], Paint::LightStone),
        cuboid([4.1, 0.15, 0.3], [-1., 3.0, 3.1], Paint::LightStone),
        block([1.6, 0.8, 1.4], [2.2, 2.4, 4.4], [25., 10., 15.]),
        block([1.2, 0.6, 1.], [3.6, 0.3, 1.2], [40., 0., 5.]),
        sphere([2., 0.4, 1.4], [-1.6, 1.1, 1.6], Paint::Moss),
        sphere([1.4, 0.3, 0.6], [1.5, 2.05, 3.1], Paint::Leaves),
        sphere([1.2, 0.3, 0.5], [-2.2, 1.05, 0.9], Paint::Leaves),
    ];
    made("broken steps", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// A dead tree: a cracked grey trunk tapering from its roots, crooked bare limbs, twigs at
/// their ends.
fn dead_tree() -> Made {
    let limbs: [([f64; 3], [f64; 3], f64); 5] = [
        ([-0.1, 7.07, 0.], [4.5, 10.93, 0.], 0.3),
        ([0.12, 6.57, 1.3], [-3.72, 9.43, -0.1], 0.25),
        ([0.15, 9.59, -0.21], [0.65, 12.41, -2.99], 0.2),
        ([3.89, 9.79, 0.], [4.91, 12.61, 0.], 0.15),
        ([-2.99, 8.87, 0.98], [-4.21, 11.13, 1.42], 0.15),
    ];
    let mut branches: Vec<_> = limbs
        .iter()
        .enumerate()
        .map(|(k, &(from, to, r))| {
            let mut points = wavering(from, to, 4, 0.35, r, k as f64 * 7.);
            for (i, p) in points.iter_mut().enumerate() {
                p[3] = r * (1. - i as f64 * 0.15);
            }
            tube(points)
        })
        .collect();
    for (k, &(_, [x, y, z], _)) in limbs.iter().enumerate() {
        let a = k as f64 * 1.9;
        branches.push(tube(vec![
            [x, y, z, 0.08],
            [x + a.cos() * 0.8, y + 0.4, z + a.sin() * 0.8, 0.05],
        ]));
    }
    let roots: Vec<_> = (0..5)
        .map(|k| {
            let a = k as f64 * TAU / 5. + 0.3;
            tube(vec![
                [a.cos() * 0.6, 1.0, a.sin() * 0.6, 0.35],
                [a.cos() * 1.6, 0.2, a.sin() * 1.6, 0.2],
                [a.cos() * 2.2, 0.05, a.sin() * 2.2, 0.08],
            ])
        })
        .collect();
    let pieces = vec![
        post(1.8, 11.5, [0., 5.75, 0.], Paint::Ash)
            .tapered(0.4)
            .wearing(Material::Grain, 2.5),
        post(2.6, 1.2, [0., 0.6, 0.], Paint::Ash)
            .tapered(0.6)
            .wearing(Material::Grain, 1.5),
        tubes(&branches, Paint::Ash, Section::POLE),
        tubes(&roots, Paint::Ash, Section::POLE),
        cuboid([0.2, 3., 0.2], [0.6, 4., 0.55], Paint::Char).turned([0., 0., -4.]),
        sphere([0.6, 0.9, 0.3], [-0.3, 3.2, 0.62], Paint::Char),
    ];
    made("dead tree", pieces).first(&[Paint::Ash, Paint::Char])
}

/// A column fallen in three drums, its capital tumbled off the end.
fn fallen_column() -> Made {
    let mut pieces = vec![];
    for (long, at, yaw) in [
        (4., [-3., 1.1, 0.], -5.),
        (3., [0.6, 1.1, 0.4], 12.),
        (3.2, [4.2, 1.1, 0.2], -8.),
    ] {
        pieces.push(rod(2.2, long, at, Paint::Stone, yaw, 0.).wearing(Material::Stone, 1.5));
        pieces.push(rod(
            2.25,
            0.2,
            [at[0] + long / 2. - 0.15, at[1], at[2]],
            Paint::LightStone,
            yaw,
            0.,
        ));
    }
    pieces.extend([
        block([3., 1., 3.], [7., 0.5, -1.], [30., 0., 0.]),
        post(2.4, 0.4, [7., 1.2, -1.], Paint::LightStone).tapered(0.8),
        sphere([2.4, 0.4, 1.4], [-1.4, 0.1, 1.2], Paint::Moss),
        dodecahedron([0.6, 0.4, 0.5], [2.4, 0.2, 1.5], Paint::Stone),
    ]);
    made("fallen column", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// Masonry fallen in a heap: dressed blocks tumbled over each other, chips, moss.
fn fallen_masonry() -> Made {
    let pieces = vec![
        block([3., 1.6, 1.6], [0., 0.8, 0.], [15., 0., 0.]),
        block([2.6, 1.6, 1.6], [2.2, 0.7, 1.2], [-30., 0., 8.]),
        block([2.4, 1.6, 1.6], [0.8, 2.2, 0.4], [40., 10., -6.]),
        block([1.2, 0.8, 1.], [-2., 0.4, 1.], [60., 0., 20.]),
        block([0.9, 0.6, 0.8], [-1.4, 0.3, -1.4], [10., 30., 0.]),
        sphere([1.8, 0.4, 1.2], [1., 1.6, -0.6], Paint::Moss),
        dodecahedron([0.5, 0.35, 0.45], [-0.8, 0.18, 1.8], Paint::LightStone),
        dodecahedron([0.4, 0.3, 0.4], [3.4, 0.15, -0.4], Paint::Stone),
    ];
    made("fallen masonry", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// A sunken grave: a long mound of earth and grass, its foot fading into the ground through the
/// dug soil spread round it, a worn headstone at its head, moss staining the ground at its foot.
fn grave_mound() -> Made {
    let pieces = vec![
        sphere([4.2, 0.1, 7.6], [0., 0., 0.4], DUG_SOIL).mark(),
        sphere([3., 1.4, 6.4], [0., -0.1, 0.4], Paint::Soil).blend(0.3),
        sphere([2.4, 0.9, 5.2], [0.1, 0.2, 0.7], Paint::Leaves),
        cuboid([1.2, 1.0, 0.3], [0., 0.5, -3.], Paint::Stone)
            .turned([0., -6., 3.])
            .wearing(Material::Stone, 1.),
        zrod(1.2, 0.3, [0.03, 1.0, -3.05], Paint::Stone).turned([0., 84., 3.]),
        sphere([1.3, 0.1, 0.9], [0.2, 0., -2.8], Paint::Moss).mark(),
    ];
    made("grave mound", pieces).first(&[Paint::Soil, Paint::Stone, Paint::Leaves])
}

/// A rusted iron fence on a stone footing: eight spear-topped bars, two rails, one bar bent.
fn iron_fence() -> Made {
    let mut pieces = vec![
        block([8., 0.8, 1.], [0., 0.4, 0.], [0.; 3]),
        cuboid([8.1, 0.15, 1.1], [0., 0.85, 0.], Paint::LightStone),
        cuboid([8., 0.2, 0.2], [0., 1.6, 0.], Paint::Iron),
        cuboid([8., 0.2, 0.2], [0., 4.2, 0.], Paint::Iron),
        sphere([1.6, 0.35, 1.], [2.4, 0.85, 0.3], Paint::Moss),
    ];
    for k in 0..8 {
        let x = -3.5 + k as f64;
        let lean = if k == 5 { 6. } else { 0. };
        pieces.push(cuboid([0.16, 4., 0.16], [x, 2.8, 0.], Paint::Iron).turned([0., lean, 0.]));
        pieces.push(
            cone(
                [0.35, 0.6, 0.35],
                [x, 5.1, lean.to_radians().sin() * 2.3],
                Paint::Rusty,
            )
            .turned([0., lean, 0.]),
        );
    }
    made("iron fence", pieces).first(&[Paint::Iron, Paint::Stone, Paint::Rusty])
}

/// A ruined arch: two block piers with imposts, the arch's voussoirs and keystone, the lintel
/// broken away at one end, ivy hanging down, a fallen block.
fn ruined_arch() -> Made {
    let mut pieces = vec![
        block([2.4, 10., 2.4], [-4., 5., 0.], [0.; 3]),
        block([2.4, 10., 2.4], [4., 5., 0.], [0.; 3]),
        block([10.4, 3., 2.4], [0., 11.5, 0.], [0.; 3]),
        cuboid([2.8, 0.4, 2.7], [-4., 8.8, 0.], Paint::LightStone),
        cuboid([2.8, 0.4, 2.7], [4., 8.8, 0.], Paint::LightStone),
        cuboid([2.8, 0.5, 2.7], [-4., 0.25, 0.], Paint::LightStone),
        cuboid([2.8, 0.5, 2.7], [4., 0.25, 0.], Paint::LightStone),
    ];
    for a in [60., 90., 120., 150.] {
        let (s, c) = f64::to_radians(a).sin_cos();
        let size = if a == 90. { [1.2, 1.4, 2.6] } else { [1., 1.1, 2.5] };
        pieces.push(
            cuboid(
                size,
                [c * (2.85 + size[1] / 2.), 9. + s * (2.85 + size[1] / 2.), 0.],
                Paint::LightStone,
            )
            .turned([0., 0., a - 90.]),
        );
    }
    pieces.extend([
        zrod(5.6, 3., [0., 9., 0.], Paint::LightStone).hole(),
        cuboid([3., 4., 3.], [3.8, 13.4, 0.], Paint::LightStone)
            .turned([0., 0., -30.])
            .hole(),
        sphere([3., 0.6, 2.4], [-3.4, 13., 0.], Paint::Moss),
        block([1.4, 1., 1.2], [5.8, 0.5, 1.4], [20., 0., 0.]),
        tubes(
            &[
                tube(wavering([-4.8, 12.9, 1.25], [-4.6, 6., 1.3], 6, 0.3, 0.12, 3.)),
                tube(wavering([-3.6, 12.9, 1.25], [-3.3, 8.5, 1.3], 4, 0.3, 0.1, 9.)),
            ],
            Paint::Leaves,
            Section::POLE,
        ),
    ]);
    let cut =
        json!([{"along": [0, 0, 1], "outline": [[-2.8, -1, 0], [2.8, -1, 0], [2.8, 10, 0], [-2.8, 10, 0]]}]);
    made("ruined arch", pieces)
        .first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
        .with("sightCuts", cut)
}

/// A ruined wall: courses of block with a string course, a round-headed window, its top
/// broken away in steps, rubble and moss at its foot.
fn ruined_wall() -> Made {
    let pieces = vec![
        cuboid([12., 6., 2.], [0., 3., 0.], Paint::Stone).wearing(Material::Stone, 1.5),
        cuboid([12.2, 0.3, 2.2], [0., 1.0, 0.], Paint::LightStone),
        cuboid([12.2, 0.3, 2.2], [0., 5.9, 0.], Paint::LightStone),
        wedge([4., 2., 2.], [-4., 7., 0.], Paint::Stone)
            .turned([90., 0., 0.])
            .wearing(Material::Stone, 1.5),
        cuboid([3., 4., 3.], [-1.5, 2.4, 0.], Paint::LightStone).hole(),
        zrod(3., 3., [-1.5, 4.4, 0.], Paint::LightStone).hole(),
        cuboid([6., 4., 3.], [4.4, 6.6, 0.], Paint::LightStone)
            .turned([0., 0., 35.])
            .hole(),
        block([1.2, 0.8, 1.], [6.6, 0.4, 1.5], [20., 0., 10.]),
        block([1., 0.7, 0.9], [5.6, 0.35, 2.3], [-30., 0., 0.]),
        sphere([3., 0.5, 2.2], [-4.5, 6., 0.], Paint::Moss),
        sphere([3.4, 0.5, 1.2], [3., 0.1, 1.1], Paint::Moss),
        dodecahedron([0.5, 0.3, 0.4], [4.6, 0.15, 1.6], Paint::LightStone),
    ];
    made("ruined wall", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// An old stone tomb: a panelled chest on a plinth, its ridged lid shifted askew, moss on it.
fn tomb() -> Made {
    let mut pieces = vec![
        block([3.6, 2.6, 7.], [0., 1.3, 0.], [0.; 3]),
        cuboid([4., 0.4, 7.4], [0., 0.2, 0.], Paint::LightStone),
        cuboid([4., 0.5, 7.4], [0.15, 2.85, 0.2], Paint::LightStone)
            .turned([4., 0., 0.])
            .wearing(Material::Stone, 1.5),
        wedge([1.6, 0.4, 7.], [0.15, 3.3, 0.2], Paint::LightStone).turned([94., 0., 0.]),
        sphere([1.4, 0.3, 1.8], [-0.8, 3.1, -2.4], Paint::Moss),
    ];
    for z in [-2.3, 0., 2.3] {
        pieces.push(cuboid([3.7, 1.4, 1.6], [0., 1.4, z], BROKEN));
    }
    made("tomb", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}
