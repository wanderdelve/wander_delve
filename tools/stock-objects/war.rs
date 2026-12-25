//! A war camp and its defences: tents, banners, fires, racks and targets, carts and siege
//! engines, palisades, spikes and barricades, and what's dropped on a battlefield. Each keeps its
//! old size and how it blocks.

use crate::furniture::yawed;
use crate::kit::*;
use crate::sacred::embers;
use crate::street::{crate_box, spoked_wheel};
use serde_json::json;
use std::f64::consts::TAU;

const NAME: &str = "war";

pub fn build() -> Vec<Made> {
    let mut all = vec![
        archery_target(),
        barricade_of_crates(),
        blood_banner().see_through(),
        bone_throne(),
        burnt_out_campfire().walk_through().see_through(),
        campfire().see_through(),
        catapult(),
        cheval_de_frise().see_through(),
        lean_to(),
        log_seat(),
        long_pennant().see_through(),
        mantlet(),
        palisade(),
        palisade_corner(),
        palisade_gate().see_through(),
        palisade_gateway().see_through(),
        quiver_stand().see_through(),
        ridge_tent().see_through(),
        round_command_tent(),
        sandbags(),
        sheaf_of_arrows().walk_through().see_through(),
        siege_ladder().see_through(),
        siege_ram(),
        skull_totem().see_through(),
        small_tent().see_through(),
        spear_rack().see_through(),
        supply_wagon(),
        training_dummy(),
        war_banner().see_through(),
        war_drum(),
        washing_line().see_through(),
        watch_platform(),
    ];
    for m in set(NAME, "dropped shields", 4, |_, k| {
        let mut pieces = vec![];
        for &[d, x, z, c] in SHIELDS[k - 1] {
            pieces.extend(shield(d, [x, z], if c > 1. { Paint::Blue } else { Paint::Red }));
        }
        pieces
    }) {
        all.push(
            m.first(&[Paint::Red, Paint::Steel, Paint::Blue])
                .walk_through()
                .see_through(),
        );
    }
    for m in set(NAME, "dropped swords", 3, |_, k| {
        let mut pieces = vec![];
        for &[bx, bz, gx, gz, yaw] in SWORDS[k - 1] {
            pieces.extend(sword([bx, bz], [gx, gz], yaw));
        }
        pieces
    }) {
        all.push(
            m.first(&[Paint::Steel, Paint::Leather, Paint::Iron])
                .walk_through()
                .see_through(),
        );
    }
    for m in set(NAME, "ground spikes", 3, |_, k| {
        let mut pieces = vec![];
        for &[long, x, z, yaw, roll] in SPIKES[k - 1] {
            pieces.push(
                post(0.3, long, [x, 0.9, z], Paint::Weathered)
                    .turned([yaw, 0., roll])
                    .tapered(0.1)
                    .wearing(Material::Grain, 0.6),
            );
        }
        pieces.push(sphere([3.8, 0.1, 3.8], [0., 0., 0.], Paint::Soil).mark());
        pieces
    }) {
        all.push(m.first(&[Paint::Weathered, Paint::Soil]).see_through());
    }
    for m in set(NAME, "palisade wall", 3, |r, k| {
        let [n, h] = [[10., 8.54], [11., 7.32], [12., 9.77]][k - 1];
        let n = n as usize;
        let x0 = -(n as f64 - 1.) * 0.95 / 2.;
        let mut pieces = vec![];
        for i in 0..n {
            pieces.extend(stake(0.9, h - r.next(0., 0.4), [x0 + i as f64 * 0.95, 0.], 0.9));
        }
        let long = (n as f64) * 0.95;
        pieces.push(cuboid([long, 0.4, 0.3], [0., h * 0.25, -0.55], Paint::DarkWood));
        pieces.push(cuboid([long, 0.4, 0.3], [0., h * 0.7, -0.55], Paint::DarkWood));
        pieces
    }) {
        all.push(m.first(&[Paint::Bark, Paint::PaleWood, Paint::DarkWood]));
    }
    all
}

/// A sharpened log `d` across, its shaft `h` tall, at `[x, z]`, its point `tip` tall.
fn stake(d: f64, h: f64, [x, z]: [f64; 2], tip: f64) -> Vec<Piece> {
    vec![
        post(d, h, [x, h / 2., z], Paint::Bark).wearing(Material::Grain, 1.5),
        cone([d, tip, d], [x, h + tip / 2., z], Paint::PaleWood),
    ]
}

/// A straw butt on a three-legged easel, painted with rings, two arrows in it.
fn archery_target() -> Made {
    let face = [0., 80., 0.];
    let n = [0., 10f64.to_radians().sin(), 10f64.to_radians().cos()];
    let at = |k: f64| [0., 3. + n[1] * k, n[2] * k];
    let mut pieces = vec![
        cuboid([0.3, 5., 0.3], [-1.3, 2.5, -0.4], Paint::DarkWood),
        cuboid([0.3, 5., 0.3], [1.3, 2.5, -0.4], Paint::DarkWood),
        cuboid([0.3, 5., 0.3], [0., 2.5, -1.6], Paint::DarkWood).turned([0., -18., 0.]),
        post(4., 0.5, at(0.), Paint::Straw)
            .turned(face)
            .wearing(Material::Thatch, 0.6),
    ];
    for (k, (d, paint)) in [
        (3.3, Paint::Cloth),
        (2.5, Paint::Red),
        (1.7, Paint::Cloth),
        (0.9, Paint::Red),
    ]
    .into_iter()
    .enumerate()
    {
        pieces.push(post(d, 0.5, at(0.02 + k as f64 * 0.01), paint).turned(face));
    }
    for (x, y, yaw) in [(0.6, 3.4, 20.), (-0.9, 2.5, -15.)] {
        pieces.push(rod(0.1, 1.6, [x, y, 0.95], Paint::Wood, 90. + yaw, 4.));
        pieces.push(cuboid(
            [0.1, 0.25, 0.3],
            [x + yaw.to_radians().sin() * 0.75, y + 0.05, 1.7],
            Paint::Cloth,
        ));
    }
    made("archery target", pieces).first(&[Paint::DarkWood, Paint::Cloth, Paint::Red])
}

/// Crates piled for a barricade, a plank and a stake braced across their front.
fn barricade_of_crates() -> Made {
    let mut pieces = crate_box([3., 3., 3.], [-2.4, 1.5, 0.], [15., 0., 0.]);
    pieces.extend(crate_box([3., 3., 3.], [1., 1.5, 0.5], [-10., 0., 0.]));
    pieces.extend(crate_box([2.4, 2.4, 2.4], [-0.8, 4.2, 0.2], [30., 0., 0.]));
    pieces.push(rod(0.5, 7., [0., 1.4, 2.], Paint::Bark, -15., 20.));
    pieces.push(cuboid([5., 0.3, 1.], [0.2, 0.9, 2.2], Paint::Weathered).turned([-8., 0., -6.]));
    made("barricade of crates", pieces).first(&[Paint::LightWood, Paint::DarkWood, Paint::Bark])
}

/// A blood-red banner on a spear: a long cloth cut to a point, a black mark, tassels.
fn blood_banner() -> Made {
    let pieces = vec![
        post(0.4, 14., [0., 7., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cone([0.5, 1.2, 0.5], [0., 14.6, 0.], Paint::Steel),
        post(0.55, 0.3, [0., 13.9, 0.], Paint::Iron),
        rod(0.2, 4.4, [0., 12.6, 0.], Paint::DarkWood, 0., 0.),
        cuboid([3.8, 7., 0.1], [0., 8.9, 0.], Paint::Blood),
        wedge([3.8, 1.2, 0.1], [0., 4.8, 0.], Paint::Blood).turned([180., 0., 0.]),
        cuboid([3.9, 0.3, 0.12], [0., 12.3, 0.], Paint::Char),
        cuboid([1.4, 1.6, 0.12], [0., 9.4, 0.], Paint::Char),
        cuboid([0.3, 3., 0.12], [0., 7.9, 0.], Paint::Char),
        post(0.2, 0.8, [-2.2, 12.2, 0.], Paint::Gold),
        post(0.2, 0.8, [2.2, 12.2, 0.], Paint::Gold),
    ];
    made("blood banner", pieces).first(&[Paint::DarkWood, Paint::Blood, Paint::Char])
}

/// A warlord's throne of rough timber: a hide on its seat and back, skulls on its posts, tusks
/// curving up at its sides, bones lashed across.
fn bone_throne() -> Made {
    let mut pieces = vec![
        cuboid([3.6, 1.6, 3.], [0., 0.8, 0.2], Paint::Bark).wearing(Material::Grain, 1.),
        cuboid([3.2, 0.15, 2.6], [0., 1.68, 0.3], Paint::Fur),
        cuboid([0.6, 1., 2.6], [-1.6, 2.1, 0.2], Paint::Bark),
        cuboid([0.6, 1., 2.6], [1.6, 2.1, 0.2], Paint::Bark),
        post(0.7, 7., [-1.5, 3.5, -1.2], Paint::Bark).wearing(Material::Grain, 1.5),
        post(0.7, 7., [1.5, 3.5, -1.2], Paint::Bark).wearing(Material::Grain, 1.5),
        cuboid([2.4, 4.6, 0.15], [0., 4.5, -1.2], Paint::Leather),
        cuboid([2.2, 0.15, 0.2], [0., 6.6, -1.1], Paint::Rope),
        cuboid([2.2, 0.15, 0.2], [0., 2.4, -1.1], Paint::Rope),
        post(0.45, 4., [-2.3, 3.4, -0.4], Paint::Bone)
            .turned([0., 0., 20.])
            .tapered(0.3),
        post(0.45, 4., [2.3, 3.4, -0.4], Paint::Bone)
            .turned([0., 0., -20.])
            .tapered(0.3),
        rod(0.3, 3.2, [0., 5.4, -1.05], Paint::Bone, 0., 25.),
        rod(0.3, 3.2, [0., 5.4, -1.05], Paint::Bone, 0., -25.),
    ];
    for x in [-1.5, 1.5] {
        pieces.push(sphere([0.9, 0.9, 1.], [x, 7.4, -1.2], Paint::Bone));
        pieces.push(sphere([0.22, 0.22, 0.1], [x - 0.18, 7.45, -0.72], Paint::Char));
        pieces.push(sphere([0.22, 0.22, 0.1], [x + 0.18, 7.45, -0.72], Paint::Char));
    }
    made("bone throne", pieces).first(&[Paint::Bark, Paint::Bone, Paint::Leather])
}

/// A ring of stones round a fire's ash, two charred logs across it, the ash and char lying on the
/// ground and fading into it.
fn burnt_out_campfire() -> Made {
    let mut pieces = vec![
        post(3.2, 0.1, [0., 0., 0.], Paint::Ash).mark(),
        sphere([2., 0.1, 2.], [0., 0., 0.], Paint::Char).mark(),
    ];
    for k in 0..7 {
        let a = k as f64 * TAU / 7.;
        pieces.push(
            dodecahedron(
                [0.7, 0.45, 0.6],
                [a.cos() * 1.5, 0.2, a.sin() * 1.5],
                Paint::Stone,
            )
            .turned([k as f64 * 40., 0., 0.]),
        );
    }
    pieces.push(rod(0.25, 1.8, [0.1, 0.15, 0.], Paint::Char, 30., 0.));
    pieces.push(rod(0.25, 1.8, [-0.1, 0.2, 0.1], Paint::Char, 120., 4.));
    made("burnt-out campfire", pieces).first(&[Paint::Ash, Paint::Stone, Paint::Char])
}

/// A campfire: a ring of stones on a sooty patch of ground, logs leaned together over glowing coals
/// heaped low in it and fading into the ground, flames and embers.
fn campfire() -> Made {
    let mut pieces = vec![
        post(3.8, 0.1, [0., 0., 0.], Paint::Char).mark(),
        sphere([1.8, 0.4, 1.8], [0., -0.08, 0.], Paint::Coals).blend(0.08),
    ];
    for k in 0..8 {
        let a = k as f64 * TAU / 8.;
        pieces.push(
            dodecahedron([0.8, 0.5, 0.7], [a.cos() * 1.5, 0.2, a.sin() * 1.5], Paint::Stone).turned([
                k as f64 * 37.,
                0.,
                0.,
            ]),
        );
    }
    for (k, at) in [[0.5, 0.4, 0.], [0., 0.4, 0.5], [-0.5, 0.4, 0.], [0., 0.4, -0.5]]
        .into_iter()
        .enumerate()
    {
        pieces.push(rod(0.3, 2.2, at, Paint::Bark, -(k as f64) * 90., 15.));
    }
    pieces.push(sphere([0.8, 0.3, 0.8], [0., 0.2, 0.], Paint::Glow));
    for (hex, size, at, ramp, tongues) in [
        ("#c22a08", [1.39, 1.63, 1.44], [0., 1.05, 0.], 3, &CAMPFIRE_0[..]),
        ("#ff8a1e", [1.04, 1.99, 1.04], [0., 1.25, 0.], 5, &CAMPFIRE_1[..]),
        ("#ffc23a", [0.62, 2.1, 0.62], [0., 1.35, 0.], 4, &CAMPFIRE_2[..]),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.11, 1.561, tongues));
    }
    pieces.push(embers([1.3, 3.52, 1.3], [0., 2.99, 0.]));
    made("campfire", pieces)
        .first(&[Paint::Bark, Paint::Stone, Paint::Coals])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 55, "strength": 1.5, "at": [0.15, 1.05, 0.1]}))
}

/// A catapult: a timber frame on four spoked wheels, two uprights with a crossbar, the throwing
/// arm with a bucket and a stone in it, rope wound on the winch.
fn catapult() -> Made {
    let mut pieces = vec![
        cuboid([8., 0.6, 0.6], [0., 1.3, -2.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([8., 0.6, 0.6], [0., 1.3, 2.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([0.6, 0.6, 4.6], [-3.4, 1.3, 0.], Paint::Wood),
        cuboid([0.6, 0.6, 4.6], [3.4, 1.3, 0.], Paint::Wood),
        cuboid([0.5, 5., 0.5], [0.5, 4.1, -2.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([0.5, 5., 0.5], [0.5, 4.1, 2.], Paint::Wood).wearing(Material::Grain, 2.),
        zrod(0.4, 4.6, [0.5, 6., 0.], Paint::Iron),
        rod(0.45, 9., [-1.6, 4.4, 0.], Paint::DarkWood, 0., -32.),
        post(1.6, 0.6, [-5.4, 2.1, 0.], Paint::DarkWood).tapered(1.2),
        sphere([1.1, 0.9, 1.1], [-5.4, 2.6, 0.], Paint::Stone),
        zrod(0.6, 3.4, [2.6, 1.9, 0.], Paint::Rope),
        cuboid([0.3, 1.2, 0.2], [3.8, 1.9, 1.8], Paint::DarkWood),
    ];
    for x in [-3., 3.] {
        for z in [-2.5, 2.5] {
            pieces.extend(spoked_wheel(2., 0.4, [x, 1., z], false, 4));
        }
    }
    made("catapult", pieces).first(&[Paint::Wood, Paint::Iron, Paint::DarkWood])
}

/// A cheval de frise: a log with sharpened stakes through it, crossing both ways.
fn cheval_de_frise() -> Made {
    let mut pieces = vec![rod(0.7, 10., [0., 1.6, 0.], Paint::Bark, 0., 0.).wearing(Material::Grain, 1.5)];
    for x in [-3.5, -1.2, 1.2, 3.5] {
        for pitch in [45f64, -45., 135., -135.] {
            let (sn, cs) = pitch.to_radians().sin_cos();
            pieces.push(
                post(0.25, 2.7, [x, 1.6 + 1.35 * cs, 1.35 * sn], Paint::PaleWood)
                    .turned([0., pitch, 0.])
                    .tapered(0.2),
            );
        }
    }
    made("cheval de frise", pieces).first(&[Paint::Bark, Paint::PaleWood])
}

/// A round shield `d` across lying at `[x, z]`: painted boards, a cross band, an iron rim and
/// a steel boss.
fn shield(d: f64, [x, z]: [f64; 2], face: Paint) -> Vec<Piece> {
    vec![
        post(d, 0.15, [x, 0.12, z], face).wearing(Material::Boards, 0.5),
        tubes(
            &[tube(
                (0..=16)
                    .map(|i| {
                        let a = i as f64 * TAU / 16.;
                        [
                            x + a.cos() * (d / 2. - 0.05),
                            0.16,
                            z + a.sin() * (d / 2. - 0.05),
                            0.06,
                        ]
                    })
                    .collect(),
            )],
            Paint::Iron,
            Section::POLE,
        ),
        cuboid([d * 0.9, 0.16, 0.3], [x, 0.13, z], Paint::Gold),
        sphere([0.5, 0.3, 0.5], [x, 0.2, z], Paint::Steel),
    ]
}

/// A sword lying with its blade at `[bx, bz]` and its guard at `[gx, gz]`: blade, crossguard,
/// a leather grip, a pommel.
fn sword([bx, bz]: [f64; 2], [gx, gz]: [f64; 2], yaw: f64) -> Vec<Piece> {
    let (dx, dz) = (gx - bx, gz - bz);
    let l = dx.hypot(dz);
    let [ux, uz] = [dx / l, dz / l];
    vec![
        cuboid([3., 0.1, 0.25], [bx, 0.06, bz], Paint::Steel).turned([yaw, 0., 0.]),
        cuboid([0.15, 0.12, 0.9], [gx, 0.08, gz], Paint::Iron).turned([yaw, 0., 0.]),
        rod(
            0.12,
            0.6,
            [gx + ux * 0.35, 0.07, gz + uz * 0.35],
            Paint::Leather,
            yaw,
            0.,
        ),
        sphere(
            [0.18, 0.14, 0.18],
            [gx + ux * 0.7, 0.07, gz + uz * 0.7],
            Paint::Gold,
        ),
    ]
}

/// A lean-to: two posts and a ridge pole, poles sloping to the ground, a thatch of boughs over
/// them.
fn lean_to() -> Made {
    let mut pieces = vec![
        post(0.4, 5.5, [-3., 2.75, 2.], Paint::Bark),
        post(0.4, 5.5, [3., 2.75, 2.], Paint::Bark),
        rod(0.3, 6.4, [0., 5.4, 2.], Paint::Bark, 0., 0.),
        cuboid([7., 0.3, 6.4], [0., 2.8, -0.5], Paint::Leaves)
            .turned([0., -44., 0.])
            .wearing(Material::Thatch, 1.),
        sphere([2., 0.6, 1.6], [-1.8, 3.6, 0.5], Paint::PaleLeaves).turned([0., -44., 0.]),
        sphere([2.2, 0.6, 1.6], [1.6, 2.4, -0.7], Paint::Leaves).turned([0., -44., 0.]),
    ];
    for x in [-2.8, 0., 2.8] {
        pieces.push(post(0.25, 7.6, [x, 2.65, -0.4], Paint::Weathered).turned([0., -46., 0.]));
    }
    made("lean-to", pieces).first(&[Paint::Bark, Paint::Leaves, Paint::PaleLeaves])
}

/// A log rolled up to sit on, its pale ends showing their rings, chocked at one side.
fn log_seat() -> Made {
    let pieces = vec![
        rod(1.2, 5., [0., 0.6, 0.], Paint::Bark, 0., 0.).wearing(Material::Grain, 1.),
        rod(1.1, 0.1, [-2.5, 0.6, 0.], Paint::PaleWood, 0., 0.),
        rod(1.1, 0.1, [2.5, 0.6, 0.], Paint::PaleWood, 0., 0.),
        rod(0.5, 0.11, [2.51, 0.6, 0.], Paint::LightWood, 0., 0.),
        wedge([0.5, 0.35, 0.6], [1.6, 0.17, 0.55], Paint::PaleWood).turned([90., 0., 0.]),
    ];
    made("log seat", pieces).first(&[Paint::Bark, Paint::PaleWood])
}

/// A long blue pennant on a tall pole with a gilt finial.
fn long_pennant() -> Made {
    let pieces = vec![
        post(0.25, 11.8, [0., 5.9, 0.], Paint::DarkWood),
        sphere([0.35, 0.35, 0.35], [0., 11.85, 0.], Paint::Gold),
        wedge([5., 1.8, 0.1], [2.6, 10.7, 0.], Paint::Blue),
        cuboid([0.3, 1.9, 0.12], [0.25, 10.75, 0.], Paint::Gold),
    ];
    made("long pennant", pieces).first(&[Paint::DarkWood, Paint::Blue, Paint::Gold])
}

/// A mantlet: a leaning screen of planks with a sight slit, iron bands across it, struts behind.
fn mantlet() -> Made {
    let mut pieces = vec![];
    for k in 0..6 {
        let x = -2.62 + k as f64 * 1.048;
        pieces.push(
            cuboid([1., 6., 0.3], [x, 3., 0.], Paint::Wood)
                .turned([0., -12., 0.])
                .wearing(Material::Grain, 1.5),
        );
    }
    pieces.extend([
        cuboid([6.4, 0.25, 0.1], [0., 1.5, 0.45], Paint::Iron).turned([0., -12., 0.]),
        cuboid([6.4, 0.25, 0.1], [0., 4.8, -0.25], Paint::Iron).turned([0., -12., 0.]),
        rod(0.3, 6.4, [0., 2., -0.4], Paint::DarkWood, 0., 0.),
        cuboid([0.3, 3., 2.4], [-2.6, 1.5, -1.], Paint::DarkWood),
        cuboid([0.3, 3., 2.4], [2.6, 1.5, -1.], Paint::DarkWood),
        cuboid([1.6, 0.35, 1.], [0.6, 4., 0.], Paint::Char)
            .turned([0., -12., 0.])
            .hole(),
    ]);
    made("mantlet", pieces).first(&[Paint::Wood, Paint::Iron, Paint::DarkWood])
}

/// A stretch of palisade: sharpened logs of three heights lashed to two rails.
fn palisade() -> Made {
    let mut pieces = vec![];
    for k in 0..8 {
        let h = [8., 8.6, 9.2][k % 3];
        pieces.extend(stake(1., h, [-3.5 + k as f64, 0.], 1.4));
    }
    pieces.push(cuboid([8.2, 0.4, 1.1], [0., 2., 0.], Paint::Rope));
    pieces.push(cuboid([8.2, 0.4, 1.1], [0., 6., 0.], Paint::Rope));
    made("palisade", pieces).first(&[Paint::Bark, Paint::PaleWood, Paint::Rope])
}

/// A palisade corner: two runs of sharpened logs meeting, a rail behind each.
fn palisade_corner() -> Made {
    let mut pieces = vec![];
    for k in 0..7 {
        pieces.extend(stake(0.9, 9., [-2.85 + k as f64 * 0.95, 0.], 0.9));
    }
    for k in 1..6 {
        pieces.extend(stake(0.9, 9., [2.9, k as f64 * 0.95], 0.9));
    }
    pieces.push(cuboid([6.6, 0.4, 0.3], [0., 5.5, -0.55], Paint::DarkWood));
    pieces.push(cuboid([0.3, 0.4, 5.6], [3.45, 5.5, 2.4], Paint::DarkWood));
    made("palisade corner", pieces).first(&[Paint::Bark, Paint::PaleWood, Paint::DarkWood])
}

/// A leaf of a palisade gate: pointed logs from `from` to `to`, two rails and a brace behind.
fn gate_leaf([x0, z0]: [f64; 2], [x1, z1]: [f64; 2]) -> Vec<Piece> {
    let logs: Vec<_> = (0..7)
        .map(|k| {
            let f = k as f64 / 6.;
            let [x, z] = [x0 + (x1 - x0) * f, z0 + (z1 - z0) * f];
            tube(vec![[x, 0., z, 0.45], [x, 8., z, 0.45], [x, 8.9, z, 0.05]])
        })
        .collect();
    let [mx, mz] = [(x0 + x1) / 2., (z0 + z1) / 2.];
    let yaw = -(z1 - z0).atan2(x1 - x0).to_degrees();
    let long = (x1 - x0).hypot(z1 - z0) + 0.9;
    let [ox, oz] = yawed([0., 0.55], yaw);
    let back = |sign: f64| [mx - ox * sign, mz - oz * sign];
    let [bx, bz] = back(if x0 < 0. { -1. } else { 1. });
    vec![
        tubes(&logs, Paint::Bark, Section::POLE),
        cuboid([long, 0.4, 0.3], [bx, 2., bz], Paint::DarkWood).turned([yaw, 0., 0.]),
        cuboid([long, 0.4, 0.3], [bx, 6., bz], Paint::DarkWood).turned([yaw, 0., 0.]),
        cuboid([long * 1.15, 0.35, 0.25], [bx, 4., bz], Paint::DarkWood).turned([yaw, 0., 42.]),
    ]
}

/// A palisade gate standing open: two great posts and a lintel, both leaves swung back.
fn palisade_gate() -> Made {
    let mut pieces = gateway_frame();
    pieces.extend(gate_leaf([-6.9, 0.99], [-5.91, 6.6]));
    pieces.extend(gate_leaf([6.9, 0.99], [5.91, 6.6]));
    made("palisade gate", pieces).first(&[Paint::Bark, Paint::DarkWood, Paint::Rope])
}

/// Two great posts with rope-lashed caps and a lintel between them.
fn gateway_frame() -> Vec<Piece> {
    let mut pieces =
        vec![rod(1., 16.8, [0., 11.6, 0.], Paint::DarkWood, 0., 0.).wearing(Material::Grain, 2.)];
    for x in [-7.7, 7.7] {
        pieces.push(post(1.4, 12., [x, 6., 0.], Paint::Bark).wearing(Material::Grain, 2.));
        pieces.push(post(1.5, 0.5, [x, 11.6, 0.], Paint::Rope));
        pieces.push(
            cuboid([1., 2.4, 0.5], [x * 0.88, 10.5, 0.], Paint::DarkWood).turned([0., 0., -x.signum() * 45.]),
        );
    }
    pieces
}

/// A palisade gateway: two great posts and a lintel under a little plank roof.
fn palisade_gateway() -> Made {
    let mut pieces = gateway_frame();
    pieces.extend([
        wedge([17., 3.4, 3.2], [0., 13.9, 1.6], Paint::DarkWood).wearing(Material::Planks, 1.),
        wedge([17., 3.4, 3.2], [0., 13.9, -1.6], Paint::DarkWood)
            .turned([180., 0., 0.])
            .wearing(Material::Planks, 1.),
        rod(0.4, 17.4, [0., 15.55, 0.], Paint::Bark, 0., 0.),
    ]);
    made("palisade gateway", pieces).first(&[Paint::Bark, Paint::DarkWood, Paint::Rope])
}

/// A quiver on a stand: a pole on a foot, a leather quiver with a gilt band, arrows standing
/// in it with their fletchings.
fn quiver_stand() -> Made {
    let mut pieces = vec![
        post(0.25, 3., [0., 1.5, 0.], Paint::Wood),
        post(1., 0.12, [0., 0.06, 0.], Paint::Wood),
        post(0.7, 2., [0., 3., 0.], Paint::Leather).tapered(1.1),
        post(0.78, 0.15, [0., 3.7, 0.], Paint::Gold),
        post(0.72, 0.12, [0., 2.1, 0.], Paint::DarkWood),
    ];
    for k in 0..5 {
        let a = k as f64 * TAU / 5.;
        let [x, z] = [a.cos() * 0.18, a.sin() * 0.18];
        pieces.push(post(0.1, 0.5, [x, 4.2, z], Paint::Wood));
        pieces.push(cuboid([0.22, 0.35, 0.1], [x, 4.32, z], Paint::Cloth).turned([k as f64 * 72., 0., 0.]));
    }
    made("quiver stand", pieces).first(&[Paint::Wood, Paint::Leather, Paint::Cloth])
}

/// A canvas tent `w` wide, `l` long and `h` high on two poles and a ridge pole, guy ropes to
/// stakes at its ends.
fn ridged(w: f64, l: f64, h: f64, pole: f64) -> Vec<Piece> {
    let half = w / 2.;
    let side = half.hypot(h);
    let lean = half.atan2(h).to_degrees();
    let mut pieces = vec![
        cuboid([0.1, side, l], [-half / 2., h / 2., 0.], Paint::Canvas)
            .turned([0., 0., -lean])
            .wearing(Material::Burlap, 1.),
        cuboid([0.1, side, l], [half / 2., h / 2., 0.], Paint::Canvas)
            .turned([0., 0., lean])
            .wearing(Material::Burlap, 1.),
        post(pole, h, [0., h / 2., -l / 2.], Paint::DarkWood),
        post(pole, h, [0., h / 2., l / 2.], Paint::DarkWood),
        zrod(pole, l, [0., h, 0.], Paint::DarkWood),
    ];
    let guys: Vec<_> = [-1., 1.]
        .into_iter()
        .map(|s| {
            tube(vec![
                [0., h, s * l / 2., 0.05],
                [0., 0.1, s * (l / 2. + h * 0.5), 0.05],
            ])
        })
        .collect();
    pieces.push(tubes(&guys, Paint::Rope, Section::POLE));
    for s in [-1., 1.] {
        pieces.push(post(
            0.12,
            0.5,
            [0., 0.2, s * (l / 2. + h * 0.5)],
            Paint::PaleWood,
        ));
    }
    pieces
}

fn ridge_tent() -> Made {
    made("ridge tent", ridged(6., 8., 5., 0.2)).first(&[Paint::Canvas, Paint::DarkWood, Paint::Rope])
}

fn small_tent() -> Made {
    let mut pieces = ridged(4.4, 6., 3.4, 0.15);
    pieces.push(cuboid([1.4, 0.1, 2.], [0.5, 0.05, 0.4], Paint::Fur));
    made("small tent", pieces)
        .first(&[Paint::Canvas, Paint::DarkWood, Paint::Rope])
        .recoloured(&[(Paint::Canvas, Paint::Weathered)])
}

/// A great round tent of red canvas: its wall, a peaked roof, a scalloped cream valance, the
/// door, a centre pole with a pennant.
fn round_command_tent() -> Made {
    let mut pieces = vec![
        post(14., 6., [0., 3., 0.], Paint::Red).wearing(Material::Burlap, 1.5),
        cone([15., 6., 15.], [0., 9., 0.], Paint::Red).wearing(Material::Burlap, 1.5),
        post(15.2, 0.6, [0., 5.9, 0.], Paint::Cloth),
        cuboid([2.8, 5., 0.6], [0., 2.5, 6.9], Paint::Char).hole(),
        rod(0.6, 3.2, [0., 5.1, 7.05], Paint::Cloth, 0., 0.),
        post(0.25, 3., [0., 13.5, 0.], Paint::DarkWood),
        sphere([0.4, 0.4, 0.4], [0., 15., 0.], Paint::Gold),
        wedge([1.8, 0.8, 0.1], [0.95, 14.4, 0.], Paint::Gold).turned([0., 0., -90.]),
    ];
    for k in 0..12 {
        let a = k as f64 * TAU / 12.;
        pieces.push(
            sphere(
                [1.8, 0.7, 0.3],
                [a.cos() * 7.55, 5.45, a.sin() * 7.55],
                Paint::Cloth,
            )
            .turned([-(a.to_degrees()) + 90., 0., 0.]),
        );
    }
    made("round command tent", pieces).first(&[Paint::Red, Paint::Cloth, Paint::DarkWood])
}

/// Sandbags stacked in a stepped wall, each tied at its neck.
fn sandbags() -> Made {
    let mut pieces = vec![];
    for (k, [x, y]) in [
        [-1.8, 0.4],
        [-0.6, 0.4],
        [0.6, 0.4],
        [1.8, 0.4],
        [-0.1, 1.1],
        [1.1, 1.1],
        [2.3, 1.1],
        [1.6, 1.8],
        [2.8, 1.8],
    ]
    .into_iter()
    .enumerate()
    {
        let paint = if k % 3 == 1 { Paint::Straw } else { Paint::Canvas };
        pieces.push(sphere([1.6, 0.8, 1.], [x, y, 0.], paint).wearing(Material::Burlap, 0.5));
    }
    pieces.push(cuboid([0.2, 0.2, 0.3], [-2.65, 0.45, 0.], Paint::Rope));
    pieces.push(cuboid([0.2, 0.2, 0.3], [3.65, 1.85, 0.], Paint::Rope));
    made("sandbags", pieces).first(&[Paint::Canvas, Paint::Straw, Paint::Rope])
}

/// A sheaf of arrows stood on end, bound twice, their fletchings flaring at the top.
fn sheaf_of_arrows() -> Made {
    let pieces = vec![
        post(0.6, 2.6, [0., 1.3, 0.], Paint::Wood).wearing(Material::Grain, 0.3),
        post(0.68, 0.15, [0., 1.27, 0.], Paint::Rope),
        post(0.66, 0.15, [0., 0.5, 0.], Paint::Rope),
        post(1.1, 0.5, [0., 2.85, 0.], Paint::Cloth).tapered(0.6),
        post(1.0, 0.12, [0., 2.75, 0.], Paint::Red),
        post(0.5, 0.15, [0., 0.08, 0.], Paint::Steel),
    ];
    made("sheaf of arrows", pieces).first(&[Paint::Wood, Paint::Cloth, Paint::Rope])
}

/// A long siege ladder leaned back: two rails, twelve rungs, iron hooks on its top.
fn siege_ladder() -> Made {
    let mut pieces = vec![
        cuboid([0.4, 22., 0.4], [-1.3, 10.5, 0.], Paint::Wood)
            .turned([0., 10., 0.])
            .wearing(Material::Grain, 2.),
        cuboid([0.4, 22., 0.4], [1.3, 10.5, 0.], Paint::Wood)
            .turned([0., 10., 0.])
            .wearing(Material::Grain, 2.),
    ];
    for k in 0..12 {
        pieces.push(rod(
            0.2,
            2.6,
            [0., 1.3 + k as f64 * 1.7, 1.7 - k as f64 * 0.3],
            Paint::DarkWood,
            0.,
            0.,
        ));
    }
    for x in [-1.3, 1.3] {
        pieces.push(cuboid([0.2, 0.2, 0.8], [x, 21.1, -1.9], Paint::Iron));
        pieces.push(cuboid([0.2, 0.6, 0.2], [x, 20.85, -2.25], Paint::Iron));
    }
    made("siege ladder", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Iron])
}

/// A siege ram: a great log with an iron head, hung on chains under a ridged roof of hides on a
/// frame of four posts, rolling on spoked wheels.
fn siege_ram() -> Made {
    let mut pieces = vec![
        rod(1.6, 16., [0., 3., 0.], Paint::Bark, 0., 0.).wearing(Material::Grain, 2.),
        cone([1.8, 2., 1.8], [8.8, 3., 0.], Paint::Iron).turned([0., 0., -90.]),
        rod(1.7, 0.4, [7.6, 3., 0.], Paint::Iron, 0., 0.),
        cuboid([0.1, 5., 14.], [-1.5, 7., 0.], Paint::Leather)
            .turned([90., 0., -36.87])
            .wearing(Material::Burlap, 1.),
        cuboid([0.1, 5., 14.], [1.5, 7., 0.], Paint::Leather)
            .turned([90., 0., 36.87])
            .wearing(Material::Burlap, 1.),
        rod(0.4, 14.2, [0., 8.95, 0.], Paint::DarkWood, 0., 0.),
        post(0.12, 5.4, [-3., 6., 0.], Paint::Iron),
        post(0.12, 5.4, [3., 6., 0.], Paint::Iron),
    ];
    for x in [-6., 6.] {
        for z in [-2.4, 2.4] {
            pieces.push(cuboid([0.5, 4.8, 0.5], [x, 3.8, z], Paint::DarkWood));
        }
    }
    for x in [-5., 5.] {
        for z in [-2.6, 2.6] {
            pieces.extend(spoked_wheel(2.6, 0.4, [x, 1.3, z], false, 4));
        }
    }
    made("siege ram", pieces).first(&[Paint::Bark, Paint::Iron, Paint::Leather])
}

/// A totem of skulls: a pole and crossbar, a horned skull on top, a smaller skull below, rags of
/// red cloth hanging.
fn skull_totem() -> Made {
    let pieces = vec![
        post(0.5, 10., [0., 5., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        rod(0.25, 3.6, [0., 8.4, 0.], Paint::DarkWood, 0., 0.),
        post(0.6, 0.4, [0., 8.4, 0.], Paint::Rope),
        sphere([1.3, 1.3, 1.5], [0., 10.4, 0.], Paint::Bone),
        cuboid([0.8, 0.4, 0.6], [0., 9.95, 0.5], Paint::Bone),
        sphere([0.3, 0.3, 0.12], [-0.25, 10.45, 0.72], Paint::Char),
        sphere([0.3, 0.3, 0.12], [0.25, 10.45, 0.72], Paint::Char),
        post(0.35, 2., [-1.2, 11.2, 0.], Paint::Antler)
            .turned([0., 0., 60.])
            .tapered(0.1),
        post(0.35, 2., [1.2, 11.2, 0.], Paint::Antler)
            .turned([0., 0., -60.])
            .tapered(0.1),
        cuboid([0.6, 3., 0.1], [-1.4, 6.9, 0.], Paint::Blood).turned([0., 0., 4.]),
        cuboid([0.5, 2.4, 0.1], [1.4, 7.2, 0.], Paint::Blood).turned([0., 0., -3.]),
        sphere([0.9, 0.9, 1.], [0., 7.4, 0.3], Paint::Bone),
        sphere([0.2, 0.2, 0.1], [-0.17, 7.45, 0.78], Paint::Char),
        sphere([0.2, 0.2, 0.1], [0.17, 7.45, 0.78], Paint::Char),
    ];
    made("skull totem", pieces).first(&[Paint::DarkWood, Paint::Bone, Paint::Blood])
}

/// A spear rack: two side boards, a bar with the spears leaned in it, steel heads up.
fn spear_rack() -> Made {
    let mut pieces = vec![
        cuboid([0.3, 4., 1.4], [-2.6, 2., 0.], Paint::Wood).wearing(Material::Grain, 1.),
        cuboid([0.3, 4., 1.4], [2.6, 2., 0.], Paint::Wood).wearing(Material::Grain, 1.),
        cuboid([5.4, 0.3, 0.3], [0., 3.55, 0.], Paint::DarkWood),
        cuboid([5.4, 0.3, 1.2], [0., 0.3, 0.], Paint::DarkWood),
    ];
    for k in 0..5 {
        let x = -1.8 + k as f64 * 0.9;
        pieces.push(post(0.13, 7., [x, 3.5, 0.], Paint::Wood));
        pieces.push(cone([0.3, 0.8, 0.3], [x, 7.4, 0.], Paint::Steel));
        pieces.push(post(0.18, 0.2, [x, 6.95, 0.], Paint::Leather));
    }
    made("spear rack", pieces).first(&[Paint::Wood, Paint::Steel, Paint::DarkWood])
}

/// A covered supply wagon: a board bed on four spoked wheels, a canvas tilt over three hoops, a
/// tongue out the front.
fn supply_wagon() -> Made {
    let mut pieces = vec![
        cuboid([9., 0.4, 4.4], [0., 2.2, 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        cuboid([9., 1.4, 0.2], [0., 3.1, -2.1], Paint::Wood).wearing(Material::Boards, 0.7),
        cuboid([9., 1.4, 0.2], [0., 3.1, 2.1], Paint::Wood).wearing(Material::Boards, 0.7),
        cuboid([0.2, 1.4, 4.4], [-4.4, 3.1, 0.], Paint::Wood),
        rod(4.2, 8.6, [0., 3.2, 0.], Paint::Canvas, 0., 0.).wearing(Material::Burlap, 1.),
        rod(0.25, 6., [7., 1.8, 0.], Paint::DarkWood, 0., -12.),
        rod(0.3, 5.2, [-3., 1.6, 0.], Paint::DarkWood, 90., 0.),
        rod(0.3, 5.2, [3., 1.6, 0.], Paint::DarkWood, 90., 0.),
    ];
    for x in [-3.2, 0., 3.2] {
        pieces.push(rod(4.3, 0.2, [x, 3.2, 0.], Paint::Weathered, 0., 0.));
    }
    for x in [-3., 3.] {
        for z in [-2.4, 2.4] {
            pieces.extend(spoked_wheel(3.2, 0.3, [x, 1.6, z], false, 4));
        }
    }
    made("supply wagon", pieces).first(&[Paint::Wood, Paint::Canvas, Paint::DarkWood])
}

/// A training dummy: a post and arm bar, a straw body bound at the waist with a red cross on its
/// chest, a sacking head.
fn training_dummy() -> Made {
    let pieces = vec![
        post(0.4, 6., [0., 3., 0.], Paint::Wood).wearing(Material::Grain, 1.5),
        cuboid([4., 0.3, 0.3], [0., 4.15, 0.], Paint::Wood),
        sphere([1.8, 2.8, 1.4], [0., 3.6, 0.], Paint::Straw).wearing(Material::Thatch, 0.6),
        post(1.6, 0.25, [0., 2.9, 0.], Paint::Rope),
        sphere([1., 1., 1.], [0., 5.8, 0.], Paint::Canvas).wearing(Material::Burlap, 0.5),
        post(0.5, 0.2, [0., 5.3, 0.], Paint::Rope),
        cuboid([0.25, 1.1, 0.1], [0., 3.9, 0.7], Paint::Red).turned([0., 0., 40.]),
        cuboid([0.25, 1.1, 0.1], [0., 3.9, 0.7], Paint::Red).turned([0., 0., -40.]),
        sphere([0.5, 0.5, 0.4], [-1.9, 4.15, 0.], Paint::Straw),
        sphere([0.5, 0.5, 0.4], [1.9, 4.15, 0.], Paint::Straw),
    ];
    made("training dummy", pieces).first(&[Paint::Wood, Paint::Straw, Paint::Red])
}

/// A war banner: a pole with a gilt finial, a crossbar with tassels, a red banner with a gold
/// fringe and a gold device on it.
fn war_banner() -> Made {
    let pieces = vec![
        post(0.3, 14., [0., 7., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cone([0.5, 0.8, 0.5], [0., 14.4, 0.], Paint::Gold),
        rod(0.15, 4., [2., 13., 0.], Paint::DarkWood, 0., 0.),
        cuboid([3.6, 7., 0.1], [2., 9.5, 0.], Paint::Red),
        cuboid([3.6, 0.3, 0.12], [2., 6.15, 0.], Paint::Gold),
        cuboid([0.2, 7., 0.12], [0.3, 9.5, 0.], Paint::Gold),
        cuboid([0.2, 7., 0.12], [3.7, 9.5, 0.], Paint::Gold),
        sphere([1.4, 1.4, 0.12], [2., 10.2, 0.], Paint::Gold),
        cuboid([0.3, 1.6, 0.13], [2., 8.6, 0.], Paint::Gold),
        post(0.2, 0.7, [4.05, 12.6, 0.], Paint::Gold),
    ];
    made("war banner", pieces).first(&[Paint::DarkWood, Paint::Red, Paint::Gold])
}

/// A war drum: a red wood shell, a hide head stretched by a zigzag of rope between two hoops,
/// two beaters laid on it.
fn war_drum() -> Made {
    let zig: Vec<[f64; 4]> = (0..=16)
        .map(|i| {
            let a = i as f64 * TAU / 16.;
            let y = if i % 2 == 0 { 0.35 } else { 2.15 };
            [a.cos() * 1.52, y, a.sin() * 1.52, 0.05]
        })
        .collect();
    let pieces = vec![
        post(3., 2.4, [0., 1.2, 0.], Paint::RedWood).wearing(Material::Grain, 0.8),
        post(3.1, 0.1, [0., 2.43, 0.], Paint::Bone),
        post(3.12, 0.2, [0., 2.3, 0.], Paint::DarkWood),
        post(3.12, 0.2, [0., 0.2, 0.], Paint::DarkWood),
        tubes(&[tube(zig)], Paint::Rope, Section::POLE),
        rod(0.12, 1.4, [0.3, 2.52, 0.2], Paint::PaleWood, 20., 0.),
        rod(0.12, 1.4, [-0.2, 2.52, -0.3], Paint::PaleWood, -30., 0.),
    ];
    made("war drum", pieces).first(&[Paint::RedWood, Paint::Bone, Paint::Rope])
}

/// A washing line between two posts, its rope sagging, shirts and cloths pegged on it.
fn washing_line() -> Made {
    let sag = |x: f64| 6.6 - (1. - (x / 5.).powi(2)) * 0.4;
    let line: Vec<[f64; 4]> = (0..=10)
        .map(|i| {
            let x = -5. + i as f64;
            [x, sag(x), 0., 0.05]
        })
        .collect();
    let mut pieces = vec![
        post(0.3, 7., [-5., 3.5, 0.], Paint::Weathered),
        post(0.3, 7., [5., 3.5, 0.], Paint::Weathered),
        tubes(&[tube(line)], Paint::Rope, Section::POLE),
    ];
    for (x, [w, h], paint) in [
        (-2.6, [1.6, 2.4], Paint::Cloth),
        (0., [2., 1.5], Paint::Plum),
        (2.6, [1.3, 2.], Paint::Cloth),
        (-0.9, [0.8, 1.1], Paint::Blue),
    ] {
        let top = sag(x);
        pieces.push(cuboid([w, h, 0.1], [x, top - h / 2., 0.], paint).turned([0., 0., x * 0.6]));
        pieces.push(cuboid(
            [0.1, 0.25, 0.14],
            [x - w * 0.35, top, 0.],
            Paint::PaleWood,
        ));
        pieces.push(cuboid(
            [0.1, 0.25, 0.14],
            [x + w * 0.35, top, 0.],
            Paint::PaleWood,
        ));
    }
    made("washing line", pieces).first(&[Paint::Weathered, Paint::Cloth, Paint::Plum])
}

/// A watch platform: four tall legs braced crosswise, a plank deck with a rail, a ladder up.
fn watch_platform() -> Made {
    let mut pieces = vec![];
    for [x, z] in [[-3., -3.], [3., -3.], [-3., 3.], [3., 3.]] {
        pieces.push(post(0.6, 15., [x, 7.5, z], Paint::Bark).wearing(Material::Grain, 2.));
    }
    pieces.push(cuboid([8., 0.4, 8.], [0., 12.2, 0.], Paint::Wood).wearing(Material::Planks, 1.5));
    for (size, at) in [
        ([8., 0.2, 0.2], [0., 15.1, -3.8]),
        ([8., 0.2, 0.2], [0., 13.7, -3.8]),
        ([8., 0.2, 0.2], [0., 15.1, 3.8]),
        ([8., 0.2, 0.2], [0., 13.7, 3.8]),
        ([0.2, 0.2, 8.], [-3.8, 15.1, 0.]),
        ([0.2, 0.2, 8.], [3.8, 15.1, 0.]),
    ] {
        pieces.push(cuboid(size, at, Paint::DarkWood));
    }
    for z in [-3., 3.] {
        for roll in [52., -52.] {
            pieces.push(cuboid([9.6, 0.3, 0.25], [0., 6., z], Paint::DarkWood).turned([0., 0., roll]));
        }
    }
    for x in [-0.8, 0.8] {
        pieces.push(cuboid([0.25, 13., 0.25], [x, 6.3, 4.6], Paint::Wood).turned([0., -7., 0.]));
    }
    for k in 0..6 {
        let y = 1.2 + k as f64 * 2.;
        pieces.push(rod(
            0.15,
            1.6,
            [0., y, 4.6 - (y - 6.3) * 0.123],
            Paint::Weathered,
            0.,
            0.,
        ));
    }
    made("watch platform", pieces).first(&[Paint::Bark, Paint::Wood, Paint::DarkWood])
}
const SHIELDS: [&[[f64; 4]]; 4] = [
    &[
        [2.54, -0.99, 0.55, 0.00],
        [2.48, 0.05, 0.42, 2.00],
        [2.66, -0.96, -0.82, 0.00],
    ],
    &[[2.99, -0.65, -0.42, 0.00]],
    &[
        [2.71, 0.94, -0.03, 0.00],
        [2.36, -0.23, -1.20, 2.00],
        [2.88, -0.69, 1.07, 0.00],
    ],
    &[[2.73, -1.06, 0.57, 0.00], [2.74, 0.86, 0.54, 2.00]],
];
const SWORDS: [&[[f64; 5]]; 3] = [
    &[[-1.26, -0.06, -0.92, 1.40, 103.09]],
    &[
        [-0.49, -1.09, -1.31, 0.16, 56.98],
        [0.48, 0.31, -0.33, 1.57, 57.42],
        [-0.19, 1.10, -1.48, 1.87, 30.81],
    ],
    &[
        [-1.11, -0.09, -2.45, 0.60, 27.06],
        [0.23, -0.66, 1.31, 0.37, 136.36],
    ],
];
const SPIKES: [&[[f64; 5]]; 3] = [
    &[
        [2.67, 0.41, 1.91, 232.59, 19.20],
        [2.38, -0.74, 1.58, 142.14, 15.91],
        [2.65, -1.20, 1.09, 117.34, 13.83],
        [3.26, -1.15, -0.23, 11.58, 20.17],
        [2.91, 0.63, 0.61, 241.44, 20.46],
        [2.58, 0.86, -1.51, 289.42, 23.77],
        [2.38, 0.79, 1.81, 103.76, 24.55],
    ],
    &[
        [2.97, 1.10, -0.77, 206.12, 22.26],
        [2.48, -1.38, -1.42, 185.19, 18.05],
        [2.20, -1.40, 1.28, 98.16, 12.91],
        [2.14, 0.08, -1.64, 115.80, 15.80],
        [2.48, -0.15, 0.21, 75.87, 25.91],
        [2.63, 0.58, -0.67, 55.93, 12.76],
        [3.35, 1.25, 1.04, 109.15, 20.32],
    ],
    &[
        [2.02, 1.17, 0.07, 9.88, 12.87],
        [2.54, -0.56, 1.82, 1.04, 8.53],
        [3.30, 0.91, 0.88, 143.04, 25.28],
        [2.69, 1.02, 1.10, 183.29, 23.17],
        [3.00, 0.78, -0.01, 40.26, 21.64],
        [2.30, -1.38, 0.37, 60.67, 16.85],
        [2.93, 1.17, 0.58, 112.14, 18.29],
        [2.05, -1.22, 0.13, 261.94, 18.12],
        [2.92, 0.13, -0.19, 306.99, 24.26],
    ],
];
const CAMPFIRE_0: [&str; 7] = [
    "AAgFf5gCAWgEf7gCAZgEf-gBAWgDgAgBAOgDgDgBAKgDgFgBAGgDgIgBAA",
    "AAgDf5gEAWgCf7gEAZgCf9gDAWgCf_gDAOgBgBgDAKgBgDgDAGgBgFgDAA",
    "AAf-f5gFAWf-f7gEAZf-f9gEAWf-f_gDAOf_gBgDAKf_gDgDAGf-gFgDAA",
    "AAf7f5gBAWf8f7gBAZf8f9gBAWf9gAgAAOf9gCgAAKf9gEgAAGf9gGgAAA",
    "AAf9f5f8AWf-f7f8AZf-f9f9AWf-f_f9AOf-gCf9AKf-gEf-AGf-gGf-AA",
    "AAgAf5f7AWgAf7f7AZgAf9f8AWgAf_f9AOgAgBf9AKgAgDf9AGgAgGf9AA",
    "AAgEf5f8AWgDf7f9AZgDf-f9AWgCgAf9AOgCgCf9AKgCgFf-AGgCgHf9AA",
];
const CAMPFIRE_1: [&str; 5] = [
    "AAgDf3gBAVgCf6gBAYgCf8gBAVgCf_gBANgCgCgBAKgCgEgBAGgCgHgBAA",
    "AAgAf3gDAVgAf6gDAYgAf9gCAVgAgAgCANgAgDgCAKgAgGgCAGgAgJgDAA",
    "AAf9f3gBAVf9f6gBAYf-f9gBAVf-gAgBANf-gDgBAKf-gGgBAGf-gJgBAA",
    "AAf_f3f9AVf_f6f-AYf_f8f-AVf_f_f-ANf_gCf-AKf_gEf-AGf-gHf-AA",
    "AAgCf3f9AVgBf6f-AYgBf9f-AVgBgAf-ANgBgDf-AKgBgHf-AGgBgKf-AA",
];
const CAMPFIRE_2: [&str; 3] = [
    "AAgBf2gAATgBf5gAAVgBf9gAASgBgAgAALgBgEgBAJgBgHgBAFgCgLgBAA",
    "AAf_f2gBATf_f6gBAVf_f9gBASf_gBgBALf_gEgBAJf_gIgBAFf-gLgBAA",
    "AAgAf2f_ATgAf5f_AVgAf9f_ASgAgAf_ALgAgEf_AJgAgHf_AFf_gLf-AA",
];
