//! What's left behind: bones and skeletons, giant remains, carcasses and trophies, nests and eggs,
//! webbed cocoons, ash, scorch and blood, and timber burnt to char. Each keeps its old size and
//! how it blocks, as worlds place them. Bone is pale and warm, char is dark but shows its unburnt
//! wood where it broke, and silk is a shade off bone.

use crate::kit::*;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "remains";

/// Fine ash blown pale round a heap of it.
const FINE_ASH: Paint = Paint::Fixed("#bdb8ae");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        antler_pile().varying([0.9, 1.1], 0.1).see_through(),
        beast_carcass().varying([0.9, 1.1], 0.1).see_through(),
        big_nest().varying([0.9, 1.1], 0.1),
        bone_pile().varying([0.9, 1.1], 0.1).walk_through(),
        charred_post().see_through(),
        collapsed_rafters().see_through(),
        drying_fish_rack().see_through(),
        egg_sac().varying([0.9, 1.1], 0.1).see_through(),
        giant_ribcage().varying([0.9, 1.1], 0.1),
        giant_skull().varying([0.9, 1.1], 0.1),
        mammoth_tusks().varying([0.9, 1.1], 0.1),
        mounted_antlers().walk_through().see_through(),
        scorch_mark().walk_through().see_through(),
        skeleton_in_armor().see_through(),
        spider_cocoon().varying([0.9, 1.1], 0.1).see_through(),
        trophy_pole().see_through(),
        wolf_trap().walk_through().see_through(),
    ];
    let mut sets = vec![];
    sets.extend(set(NAME, "ash piles", 3, |r, k| ash_piles(r, [5, 4, 3][k - 1])));
    sets.extend(set(NAME, "blood spatter", 3, |r, k| blood(r, [6, 10, 12][k - 1])));
    sets.extend(set(NAME, "loose bones", 5, |r, k| {
        loose_bones(r, [4, 9, 6, 5, 7][k - 1])
    }));
    sets.extend(set(NAME, "eggs", 4, |r, k| {
        let (n, high) = [(3, 1.17), (4, 1.05), (3, 1.26), (6, 1.37)][k - 1];
        eggs(r, n, high)
    }));
    sets.extend(set(NAME, "skeletons", 4, |r, _| skeleton(r)));
    sets.extend(set(NAME, "cocoon cluster", 3, |r, k| {
        cocoons(r, [5, 3, 5][k - 1])
    }));
    sets.extend(set(NAME, "charred beams", 3, |r, k| beams(r, [4, 3, 3][k - 1])));
    for m in sets {
        let flat = [
            "ash piles",
            "blood spatter",
            "loose bones",
            "skeletons",
            "charred beams",
        ]
        .iter()
        .any(|s| m.name.starts_with(s));
        let charred = m.name.starts_with("charred");
        let m = if charred { m } else { m.varying([0.9, 1.1], 0.1) };
        all.push(if flat {
            m.walk_through().see_through()
        } else {
            m.see_through()
        });
    }
    all
}

/// Where `[x, z]` goes when turned `yaw` degrees about up, as a piece's turn turns it.
fn yawed([x, z]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, -x * s + z * c]
}

/// A long bone `long` and `d` across lying at `at`, turned `yaw`: a shaft with a knob at each end.
pub(crate) fn bone(long: f64, d: f64, [x, y, z]: [f64; 3], yaw: f64) -> Vec<Piece> {
    let [ex, ez] = yawed([long / 2., 0.], yaw);
    let knob = [d * 2., d * 1.7, d * 2.];
    vec![
        rod(d, long, [x, y, z], Paint::Bone, yaw, 0.),
        sphere(knob, [x + ex, y, z + ez], Paint::Bone),
        sphere(knob, [x - ex, y, z - ez], Paint::Bone),
    ]
}

/// A spot within `reach` of the middle, more of them near it.
pub(crate) fn scatter(r: &mut Steady, reach: f64) -> [f64; 2] {
    let a = r.next(0., TAU);
    let out = reach * r.next(0.15, 1.).sqrt();
    [a.cos() * out, a.sin() * out]
}

/// Bones strewn on the ground, `n` of them, long and short.
fn loose_bones(r: &mut Steady, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    for _ in 0..n {
        let [x, z] = scatter(r, 1.4);
        pieces.extend(bone(r.next(0.8, 1.7), 0.14, [x, 0.08, z], r.next(0., 180.)));
    }
    pieces
}

/// A skull at `at` facing `yaw`: its dome, a jaw under its front and two dark sockets.
pub(crate) fn skull(s: f64, [x, y, z]: [f64; 3], yaw: f64) -> Vec<Piece> {
    let front = |f: f64, side: f64| {
        let [dx, dz] = yawed([side * s, f * s], yaw);
        [x + dx, z + dz]
    };
    let mut pieces = vec![
        sphere([s * 0.9, s * 0.85, s], [x, y, z], Paint::Bone).turned([yaw, 0., 0.]),
        {
            let [jx, jz] = front(0.3, 0.);
            cuboid([s * 0.6, s * 0.3, s * 0.45], [jx, y - s * 0.32, jz], Paint::Bone).turned([yaw, 0., 0.])
        },
    ];
    for side in [-0.2, 0.2] {
        let [ex, ez] = front(0.42, side);
        pieces.push(sphere(
            [s * 0.24, s * 0.22, (s * 0.16).max(0.1)],
            [ex, y + s * 0.05, ez],
            Paint::Stitching,
        ));
    }
    pieces
}

/// A skeleton on its back, its head at -z: skull, spine and ribs, pelvis, arms and legs flung a
/// little differently each time.
fn skeleton(r: &mut Steady) -> Vec<Piece> {
    let mut pieces = skull(0.75, [r.next(-0.15, 0.1), 0.32, -2.6], r.next(-25., 25.));
    let mut body = vec![tube(vec![
        [0., 0.14, -2.2, 0.08],
        [0., 0.14, -1.2, 0.08],
        [0., 0.12, -0.1, 0.07],
    ])];
    for k in 0..4 {
        let z = -1.9 + k as f64 * 0.45;
        let w = 0.75 - (k as f64 - 1.2).abs() * 0.1;
        for side in [-1., 1.] {
            body.push(tube(vec![
                [0., 0.18, z, 0.06],
                [side * w * 0.6, 0.4, z + 0.05, 0.06],
                [side * w, 0.12, z + 0.15, 0.055],
            ]));
        }
    }
    pieces.push(tubes(&body, Paint::Bone, Section::POLE));
    pieces.push(sphere([1.1, 0.4, 0.7], [0., 0.2, 0.3], Paint::Bone));
    let mut limbs = vec![];
    for side in [-1., 1.] {
        let elbow = [side * r.next(0.9, 1.3), 0.1, r.next(-1.3, -0.6), 0.07];
        let hand = [
            elbow[0] + side * r.next(-0.2, 0.5),
            0.08,
            elbow[2] + r.next(0.4, 1.1),
            0.06,
        ];
        limbs.push(tube(vec![[side * 0.55, 0.15, -1.9, 0.08], elbow, hand]));
        let knee = [side * r.next(0.3, 0.6), 0.12, r.next(1.3, 1.6), 0.09];
        let foot = [
            knee[0] + side * r.next(-0.1, 0.4),
            0.08,
            knee[2] + r.next(1.1, 1.4),
            0.07,
        ];
        limbs.push(tube(vec![[side * 0.3, 0.15, 0.4, 0.1], knee, foot]));
    }
    pieces.push(tubes(&limbs, Paint::Bone, Section::POLE));
    pieces
}

/// A heap of bones: long bones crossed over each other, two skulls and a few small ones.
fn bone_pile() -> Made {
    let mut pieces = vec![];
    for [long, x, y, z, yaw] in [
        [3., 0., 0.2, 0., 20.],
        [2.6, 0.4, 0.42, 0.3, 100.],
        [2., -0.6, 0.38, -0.4, -40.],
        [2.2, 0.2, 0.15, 0.9, 70.],
    ] {
        pieces.extend(bone(long, 0.26, [x, y, z], yaw));
    }
    pieces.extend(skull(1.05, [-0.9, 0.5, 0.6], 140.));
    pieces.extend(skull(0.95, [1., 0.45, -0.7], -60.));
    pieces.push(sphere([0.5, 0.4, 0.5], [-0.2, 0.2, -1.], Paint::Bone));
    made("bone pile", pieces)
}

/// A skeleton slumped against a wall at -z in its rusted armor: breastplate and helm, bony arms
/// and legs out in front, its sword across its lap.
fn skeleton_in_armor() -> Made {
    let mut pieces = vec![
        cuboid([1.6, 2., 0.85], [0., 1.7, -0.3], Paint::Rusty).turned([0., -12., 0.]),
        cuboid([1.7, 0.25, 0.95], [0., 2.65, -0.42], Paint::Worn).turned([0., -12., 0.]),
        cuboid([1.7, 0.3, 0.95], [0., 0.8, -0.1], Paint::Worn),
        post(1., 0.55, [0., 3.62, -0.5], Paint::Worn).tapered(0.8),
        post(1.15, 0.12, [0., 3.38, -0.5], Paint::Rusty),
    ];
    pieces.extend(skull(0.8, [0., 3.2, -0.45], 0.));
    let mut limbs = vec![];
    for side in [-1., 1.] {
        limbs.push(tube(vec![
            [side * 0.85, 2.5, -0.4, 0.09],
            [side * 1.1, 1.5, 0.1, 0.08],
            [side * 0.7, 1.05, 0.8, 0.07],
        ]));
        limbs.push(tube(vec![
            [side * 0.4, 0.75, 0.2, 0.1],
            [side * 0.55, 0.9, 1.3, 0.09],
            [side * 0.6, 0.12, 2.4, 0.08],
        ]));
    }
    pieces.push(tubes(&limbs, Paint::Bone, Section::POLE));
    for side in [-1., 1.] {
        pieces.push(cuboid([0.45, 0.35, 0.5], [side * 0.62, 0.2, 2.55], Paint::Rusty));
    }
    pieces.push(cuboid([3.2, 0.12, 0.3], [0.2, 1.1, 0.95], Paint::Steel).turned([-8., 0., 0.]));
    pieces.push(cuboid([0.2, 0.15, 0.9], [-1.45, 1.1, 0.75], Paint::Worn).turned([-8., 0., 0.]));
    pieces.push(rod(0.2, 0.6, [-1.8, 1.1, 0.7], Paint::Leather, -8., 0.));
    made("skeleton in armor", pieces).first(&[Paint::Rusty, Paint::Bone, Paint::Worn])
}

/// An antler at `[x, z]` lying turned `yaw`: a curved beam with tines off its outer side.
fn antler(at: [f64; 2], y: f64, yaw: f64, long: f64, tines: usize) -> Vec<Tube> {
    let point = |f: f64, side: f64, up: f64, r: f64| {
        let [dx, dz] = yawed([f * long - long / 2., side], yaw);
        [at[0] + dx, y + up, at[1] + dz, r]
    };
    let beam: Vec<[f64; 4]> = (0..5)
        .map(|k| {
            let f = k as f64 / 4.;
            point(f, (f * 3.).sin() * 0.35, f * 0.3, 0.11 - f * 0.06)
        })
        .collect();
    let mut all = vec![tube(beam)];
    for t in 0..tines {
        let f = 0.35 + t as f64 * 0.5 / tines as f64;
        let base = point(f, (f * 3.).sin() * 0.35, f * 0.3, 0.07);
        let tip = point(f + 0.08, (f * 3.).sin() * 0.35 + 0.55, f * 0.3 + 0.45, 0.025);
        all.push(tube(vec![base, tip]));
    }
    all
}

/// Shed antlers heaped up, one on another.
fn antler_pile() -> Made {
    let mut all = vec![];
    for (k, [x, z, yaw]) in [
        [0.5, 0., 0.],
        [-0.5, -0.15, 60.],
        [0.4, 0.3, 120.],
        [0.45, 0.15, 170.],
        [-0.4, -0.3, 230.],
        [0., -0.5, 300.],
    ]
    .into_iter()
    .enumerate()
    {
        all.extend(antler([x, z], 0.15 + (k % 3) as f64 * 0.2, yaw, 2.8, 2 + k % 2));
    }
    made("antler pile", vec![tubes(&all, Paint::Antler, Section::POLE)])
}

/// A pair of antlers mounted on a wall at -z: a red wood shield, a skull plate, and the antlers
/// spread up from it.
fn mounted_antlers() -> Made {
    let mut all = vec![];
    for side in [-1., 1.] {
        let mut beam = vec![];
        for k in 0..5 {
            let f = k as f64 / 4.;
            beam.push([
                side * (0.3 + f * 1.5),
                6.6 + f * 1.4 - f * f * 0.3,
                0.3 + f * 0.2,
                0.12 - f * 0.06,
            ]);
        }
        for f in [0.35, 0.7] {
            let x = side * (0.3 + f * 1.5);
            let y = 6.6 + f * 1.4 - f * f * 0.3;
            all.push(tube(vec![
                [x, y, 0.35, 0.06],
                [x - side * 0.15, y + 0.75, 0.45, 0.025],
            ]));
        }
        all.push(tube(beam));
    }
    let pieces = vec![
        post(1.6, 0.22, [0., 6., 0.], Paint::RedWood).turned([0., 90., 0.]),
        post(1.3, 0.12, [0., 6., 0.14], Paint::DarkWood).turned([0., 90., 0.]),
        sphere([0.7, 0.9, 0.5], [0., 6.15, 0.35], Paint::Bone),
        tubes(&all, Paint::Antler, Section::POLE),
    ];
    made("mounted antlers", pieces).first(&[Paint::Antler, Paint::RedWood, Paint::Bone])
}

/// A beast dead and part eaten: its hide over a heavy body, its head down, bared ribs and red
/// meat on its flank, two legs stuck out.
fn beast_carcass() -> Made {
    let mut ribs = vec![];
    for k in 0..5 {
        let x = -2. + k as f64;
        ribs.push(tube(vec![
            [x, 2.65, 0.1, 0.12],
            [x + 0.2, 2.3, 1.1, 0.11],
            [x + 0.35, 1.05, 1.5, 0.1],
        ]));
    }
    let pieces = vec![
        sphere([6., 2.3, 3.], [0., 1., 0.], Paint::Leather),
        sphere([5.2, 1.4, 2.4], [0., 1.55, -0.2], Paint::Fur),
        sphere([2., 1.4, 1.6], [3.8, 0.7, 0.], Paint::Leather),
        sphere([0.8, 0.6, 0.9], [4.7, 0.5, 0.], Paint::Fur),
        cone([0.3, 0.6, 0.3], [4.1, 1.5, 0.5], Paint::Bone).turned([0., 0., -30.]),
        cone([0.3, 0.6, 0.3], [4.1, 1.5, -0.5], Paint::Bone).turned([0., 0., -30.]),
        sphere([3.2, 0.7, 1.3], [0.2, 1.25, 0.95], Paint::Meat),
        tubes(&ribs, Paint::Bone, Section::POLE),
        rod(0.5, 3., [-1.6, 0.3, -2.], Paint::Leather, 30., 0.),
        rod(0.5, 3., [1.6, 0.3, -2.], Paint::Leather, -30., 0.),
        sphere([0.6, 0.5, 0.6], [-2.9, 0.25, -2.75], Paint::Bone),
        sphere([0.6, 0.5, 0.6], [2.9, 0.25, -2.75], Paint::Bone),
    ];
    made("beast carcass", pieces).first(&[Paint::Leather, Paint::Meat, Paint::Bone])
}

/// A ribcage longer than a house: a backbone along x with knobbed vertebrae, and six pairs of
/// ribs arching up and in.
fn giant_ribcage() -> Made {
    let mut ribs = vec![];
    for (k, high) in [5.5, 6.5, 7.3, 7.3, 6.5, 5.5].into_iter().enumerate() {
        let x = -8. + k as f64 * 3.;
        let w = high * 0.55;
        for side in [-1., 1.] {
            ribs.push(tube(vec![
                [x, 0.6, side * 0.5, 0.32],
                [x + 0.2, high * 0.35, side * w * 1.05, 0.3],
                [x + 0.4, high * 0.75, side * w * 0.95, 0.26],
                [x + 0.6, high - 0.22, side * w * 0.55, 0.2],
            ]));
        }
    }
    let mut pieces = vec![
        rod(0.9, 20., [0., 0.5, 0.], Paint::Bone, 0., 0.),
        tubes(&ribs, Paint::Bone, Section::POLE),
    ];
    for k in 0..7 {
        pieces.push(dodecahedron(
            [1.1, 1.2, 1.3],
            [-9. + k as f64 * 3., 0.6, 0.],
            Paint::Bone,
        ));
    }
    made("giant ribcage", pieces)
}

/// A skull as big as a hut, its face to +z: a dome, sockets, a long jaw with teeth, and two
/// horns sweeping back.
fn giant_skull() -> Made {
    let socket = Paint::Fixed("#3a2e26");
    let mut pieces = vec![
        sphere([8., 7., 10.], [0., 3., 0.], Paint::Bone),
        sphere([5., 3.5, 4.], [0., 1.6, 4.], Paint::Bone),
        sphere([2., 1.9, 0.9], [-2., 4.2, 4.4], socket),
        sphere([2., 1.9, 0.9], [2., 4.2, 4.4], socket),
        sphere([1.2, 0.8, 0.5], [0., 2.4, 6.], socket),
        cuboid([4.6, 1.2, 3.2], [0., 0.6, 5.], Paint::Bone),
    ];
    for x in [-1.8, -0.6, 0.6, 1.8] {
        pieces.push(cone([0.6, 1., 0.6], [x, 1.6, 6.4], Paint::Antler));
    }
    let mut horns = vec![];
    for side in [-1., 1.] {
        horns.push(tube(vec![
            [side * 3.4, 5.4, -1., 0.6],
            [side * 5.2, 6.6, -2., 0.45],
            [side * 5.5, 7.9, -3.4, 0.28],
            [side * 4.8, 8.1, -4.6, 0.1],
        ]));
    }
    pieces.push(tubes(&horns, Paint::Antler, Section::POLE));
    made("giant skull", pieces).first(&[Paint::Bone, Paint::Antler])
}

/// Two great tusks rising in curves from a half-sunk skull.
fn mammoth_tusks() -> Made {
    let mut tusks = vec![];
    for side in [-1., 1.] {
        tusks.push(tube(
            (0..6)
                .map(|k| {
                    let f = k as f64 / 5.;
                    let a = f * 1.9;
                    [
                        side * (1.2 + a.sin() * 4.9),
                        0.6 + (1. - a.cos()) * 3.6 + f * 5.4,
                        f * -0.5,
                        0.5 - f * 0.4,
                    ]
                })
                .collect(),
        ));
    }
    let pieces = vec![
        dodecahedron([4.2, 1.6, 3.], [0., 0.4, 0.], Paint::Bone).turned([10., 0., 0.]),
        sphere([1.2, 0.8, 0.6], [-0.8, 0.9, 1.2], Paint::Stitching),
        sphere([1.2, 0.8, 0.6], [0.8, 0.9, 1.2], Paint::Stitching),
        tubes(&tusks, Paint::Antler, Section::POLE),
    ];
    made("mammoth tusks", pieces).first(&[Paint::Antler, Paint::Bone])
}

/// A rack for drying fish: two crossed pairs of poles, a ridge pole across them, and fish hung
/// from it by their tails.
fn drying_fish_rack() -> Made {
    let mut pieces = vec![];
    for x in [-1.8, 1.8] {
        for side in [-1., 1.] {
            pieces.push(
                post(0.25, 6.6, [x - side * 0.6, 3.2, 0.], Paint::Weathered)
                    .wearing(Material::Grain, 2.)
                    .turned([0., 0., side * 12.]),
            );
        }
        pieces.push(tubes(
            &[tube(lashing([x, 0.], 0.15, [5.6, 6.], 2., 0.05))],
            Paint::Rope,
            Section::POLE,
        ));
    }
    pieces.push(rod(0.25, 6.2, [0., 5.85, 0.], Paint::Weathered, 0., 1.));
    for k in 0..5 {
        let x = -2. + k as f64;
        let y = 4.6 + (k % 2) as f64 * 0.15;
        pieces.push(sphere([0.5, 1.5, 0.22], [x, y, 0.], Paint::Fish));
        pieces.push(cuboid([0.45, 0.35, 0.12], [x, y + 0.85, 0.], Paint::Fish).turned([0., 0., 45.]));
    }
    made("drying fish rack", pieces).first(&[Paint::Weathered, Paint::Fish, Paint::Rope])
}

/// A goblin's trophy pole: a crooked post, a skull on top, a crossbar hung with another skull
/// and a strip of rag, a jaw tied on below.
fn trophy_pole() -> Made {
    let mut pieces = vec![
        tubes(
            &[tube(wavering([0., 0., 0.], [0.1, 9., 0.], 4, 0.15, 0.22, 3.))],
            Paint::Weathered,
            Section::POLE,
        ),
        rod(0.22, 3.2, [0., 7., 0.], Paint::Weathered, 0., 4.),
        tubes(
            &[tube(lashing([0., 0.], 0.2, [6.85, 7.2], 2., 0.05))],
            Paint::Rope,
            Section::POLE,
        ),
        cuboid([0.7, 3., 0.12], [1.35, 5.45, 0.], Paint::Fabric).turned([0., 0., 3.]),
        cuboid([0.5, 1.1, 0.12], [1.25, 4., 0.05], Paint::Patch).turned([0., 0., -6.]),
        rod(0.1, 0.8, [-1.5, 6.6, 0.], Paint::Rope, 0., 90.),
    ];
    pieces.extend(skull(1.1, [0., 9.4, 0.], 0.));
    pieces.extend(skull(0.75, [-1.5, 6.0, 0.], 20.));
    pieces.push(cuboid([0.6, 0.25, 0.5], [0., 5.6, 0.3], Paint::Bone));
    made("trophy pole", pieces).first(&[Paint::Weathered, Paint::Bone, Paint::Fabric])
}

/// A sprung trap set open: a worn iron ring of steel teeth round a plate, its chain to a stake.
fn wolf_trap() -> Made {
    let mut pieces = vec![
        post(2.4, 0.14, [0., 0.07, 0.], Paint::Worn),
        post(1.9, 0.16, [0., 0.08, 0.], Paint::Fixed("#6a6058")).hole(),
        post(0.8, 0.12, [0., 0.08, 0.], Paint::Worn),
    ];
    for k in 0..10 {
        let a = k as f64 * TAU / 10.;
        pieces.push(cone(
            [0.2, 0.45, 0.2],
            [a.cos() * 1.05, 0.35, a.sin() * 1.05],
            Paint::Steel,
        ));
    }
    let chain: Vec<[f64; 4]> = (0..6)
        .map(|k| {
            let f = k as f64 / 5.;
            [1.2 + f * 1., 0.08, 0.15 + f * 0.6 + (f * 9.).sin() * 0.08, 0.06]
        })
        .collect();
    pieces.push(tubes(&[tube(chain)], Paint::Iron, Section::POLE));
    pieces.push(post(0.25, 0.5, [2.25, 0.2, 0.8], Paint::Weathered).tapered(0.6));
    made("wolf trap", pieces).first(&[Paint::Worn, Paint::Steel])
}

/// A great nest of woven sticks round a hollow, three eggs in it.
fn big_nest() -> Made {
    let mut rings = vec![];
    for k in 0..7 {
        let rad = 2.6 + (k % 3) as f64 * 0.3;
        let y = 0.25 + (k as f64) * 0.15;
        let start = k as f64 * 0.9;
        rings.push(tube(
            (0..=10)
                .map(|i| {
                    let a = start + i as f64 * TAU / 10. * 0.75;
                    let wav = wob(k as f64 * 13. + i as f64) * 0.15;
                    [a.cos() * (rad + wav), y + wav, a.sin() * (rad + wav), 0.15]
                })
                .collect(),
        ));
    }
    let mut pieces = vec![
        post(5.4, 0.5, [0., 0.25, 0.], Paint::OldStraw),
        tubes(&rings[..4], Paint::Bark, Section::POLE),
        tubes(&rings[4..], Paint::PaleWood, Section::POLE),
    ];
    for [x, z] in [[0., 0.], [0.7, 0.4], [-0.6, 0.5]] {
        pieces.push(sphere([0.9, 1.2, 0.9], [x, 0.8, z], Paint::Shell));
    }
    made("big nest", pieces).first(&[Paint::Bark, Paint::Shell, Paint::PaleWood])
}

/// `n` big eggs in a clutch, each speckled, the first and biggest `high` tall.
fn eggs(r: &mut Steady, n: usize, high: f64) -> Vec<Piece> {
    let mut pieces = vec![];
    for k in 0..n {
        let [x, z] = scatter(r, 0.8);
        let s = if k == 0 {
            high / 1.3
        } else {
            high / 1.3 * r.next(0.7, 0.95)
        };
        let lean = r.next(-12., 12.);
        pieces.push(
            sphere([s * 0.78, s * 1.3, s * 0.78], [x, s * 0.6, z], Paint::Shell).turned([
                r.next(0., 360.),
                0.,
                lean,
            ]),
        );
        pieces.push(sphere(
            [0.2, 0.17, 0.12],
            [x + s * 0.3, s * 0.75, z + s * 0.2],
            Paint::Patch,
        ));
    }
    pieces
}

/// A sac of eggs on a mat of web: swollen lobes with dark veins over them.
fn egg_sac() -> Made {
    let veins: Vec<Tube> = (0..5)
        .map(|k| {
            let a = k as f64 * TAU / 5. + 0.3;
            tube(
                (0..5)
                    .map(|i| {
                        let f = i as f64 / 4.;
                        let up = f * 1.6;
                        let out = 1.42 * (1. - (up - 0.95).powi(2) / 1.3).max(0.2).sqrt();
                        [
                            (a + f * 0.4).cos() * out,
                            0.2 + up,
                            (a + f * 0.4).sin() * out,
                            0.06,
                        ]
                    })
                    .collect(),
            )
        })
        .collect();
    let pieces = vec![
        sphere([2.8, 2.1, 2.8], [0., 1., 0.], Paint::Sac),
        sphere([1.8, 1.4, 1.8], [1.6, 0.6, 0.6], Paint::Sac),
        sphere([1.4, 1.1, 1.4], [-1.4, 0.5, 0.8], Paint::Sac),
        tubes(&veins, Paint::Leaves, Section::POLE),
        cone([3.8, 0.4, 3.8], [0., 0.2, 0.], Paint::Silk),
    ];
    made("egg sac", pieces).first(&[Paint::Sac, Paint::Leaves, Paint::Silk])
}

/// A cocoon at `[x, z]` `high` tall: a silk spindle wound round with strands.
fn cocoon(at: [f64; 2], high: f64, y0: f64) -> (Piece, Tube) {
    let wide = high * 0.48;
    let body = sphere([wide, high, wide], [at[0], y0 + high / 2., at[1]], Paint::Silk);
    let n = 24;
    let wrap = (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            let a = f * 3.5 * TAU;
            let out = wide / 2. * (f * std::f64::consts::PI).sin() * 1.02 + 0.03;
            [
                at[0] + a.cos() * out,
                y0 + 0.15 + f * (high - 0.3),
                at[1] + a.sin() * out,
                0.04,
            ]
        })
        .collect();
    (body, tube(wrap))
}

/// Cocoons stood in a cluster, `n` of them, wrapped in strands.
fn cocoons(r: &mut Steady, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut wraps = vec![];
    for _ in 0..n {
        let at = scatter(r, 1.1);
        let (body, wrap) = cocoon(at, r.next(1.8, 3.2), 0.);
        pieces.push(body);
        wraps.push(wrap);
    }
    pieces.push(tubes(&wraps, Paint::Cloth, Section::POLE));
    pieces
}

/// A cocoon hung from a strand high above, tied down to the floor by two more.
fn spider_cocoon() -> Made {
    let (body, wrap) = cocoon([0., 0.], 3.4, 1.3);
    let strands = vec![
        tube(vec![[0., 4.6, 0., 0.05], [0., 8.6, 0., 0.05]]),
        tube(vec![[0.3, 1.5, 0., 0.05], [1.1, 0.05, 0.1, 0.05]]),
        tube(vec![[-0.3, 1.5, 0., 0.05], [-1.1, 0.05, -0.1, 0.05]]),
    ];
    let pieces = vec![
        body,
        tubes(&[wrap], Paint::Cloth, Section::POLE),
        tubes(&strands, Paint::Silk, Section::POLE),
    ];
    made("spider cocoon", pieces)
}

/// Ash left by a fire: `n` low drifts, grey with char among them.
fn ash_piles(r: &mut Steady, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    for k in 0..n {
        let [x, z] = scatter(r, 1.);
        let paint = if k % 2 == 1 { Paint::Char } else { Paint::Ash };
        pieces.push(
            sphere(
                [r.next(1., 1.8), r.next(0.25, 0.45), r.next(1., 1.8)],
                [x, 0.05, z],
                paint,
            )
            .turned([r.next(0., 180.), 0., 0.]),
        );
    }
    pieces
}

/// Blood spattered on the ground: `n` splashes, big near the middle, drops further out.
fn blood(r: &mut Steady, n: usize) -> Vec<Piece> {
    (0..n)
        .map(|_| {
            let [x, z] = scatter(r, 1.6);
            let d = 1.25 - (x.hypot(z) / 1.6) * 0.8 + r.next(-0.15, 0.15);
            post(d.max(0.25), 0.1, [x, 0.02, z], Paint::Blood)
        })
        .collect()
}

/// A blackened patch where a fire burnt, fading out ragged into the ground, ash in its middle,
/// all of it lying on whatever the ground is.
fn scorch_mark() -> Made {
    let r = &mut Steady::named("remains/scorch mark");
    let mut pieces = vec![
        post(6.5, 0.1, [0., 0., 0.], Paint::Char).mark(),
        post(4.4, 0.1, [0.2, 0., 0.1], Paint::Fixed("#3a302a")).mark(),
    ];
    for _ in 0..4 {
        let [x, z] = scatter(r, 1.4);
        pieces.push(sphere([r.next(0.8, 1.4), 0.1, r.next(0.8, 1.3)], [x, 0., z], Paint::Ash).mark());
    }
    made("scorch mark", pieces).first(&[Paint::Char, Paint::Ash])
}

/// A burnt beam lying `long` along `yaw`: charred all over, its broken end showing unburnt wood.
fn beam(long: f64, d: f64, [x, z]: [f64; 2], yaw: f64) -> Vec<Piece> {
    let [ex, ez] = yawed([long / 2. + 0.05, 0.], yaw);
    vec![
        cuboid([long, d * 0.9, d], [x, d * 0.45, z], Paint::Char)
            .turned([yaw, 0., 0.])
            .wearing(Material::Grain, 2.),
        cuboid([0.2, d * 0.75, d * 0.8], [x + ex, d * 0.42, z + ez], Paint::Wood).turned([yaw, 0., 0.]),
    ]
}

/// Beams fallen from a burnt building, `n` of them, crossed on ash lying on the ground.
fn beams(r: &mut Steady, n: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    for _ in 0..n {
        let [x, z] = scatter(r, 1.8);
        pieces.extend(beam(r.next(6., 9.), r.next(1.15, 1.4), [x, z], r.next(0., 180.)));
    }
    pieces.push(sphere([6.5, 0.1, 5.], [0., 0., 0.], Paint::Ash).mark());
    pieces
}

/// A post burnt down to a point, a broken brace still on it, ash lying on the ground round its
/// foot.
fn charred_post() -> Made {
    let pieces = vec![
        cuboid([1.1, 7.5, 1.1], [0., 3.75, 0.], Paint::Char).wearing(Material::Grain, 2.),
        wedge([1.1, 1.6, 1.1], [0., 8.3, 0.], Paint::Char),
        cuboid([0.9, 3.2, 0.9], [1.4, 6.6, 0.], Paint::Char).turned([0., 0., -55.]),
        cuboid([0.8, 0.25, 0.75], [2.7, 7.5, 0.], Paint::Wood).turned([0., 0., -55.]),
        cuboid([0.6, 0.6, 0.15], [0.3, 4.5, 0.56], Paint::Coals),
        sphere([3.2, 0.1, 2.8], [0., 0., 0.], Paint::Ash).mark(),
    ];
    made("charred post", pieces).first(&[Paint::Char, Paint::Ash, Paint::Wood])
}

/// A roof fallen in and burnt: rafters leant together along a broken ridge, beams down in a low
/// heap of ash, its foot fading into the paler ash dusting the ground round it.
fn collapsed_rafters() -> Made {
    let pieces = vec![
        rod(0.8, 11., [-2.6, 3.6, 0.], Paint::Char, 0., 42.).wearing(Material::Grain, 2.),
        rod(0.8, 11., [2.6, 3.6, -0.4], Paint::Char, 0., -40.).wearing(Material::Grain, 2.),
        rod(0.8, 10., [-2.2, 3.2, 3.], Paint::DarkWood, 0., 36.),
        rod(0.7, 9., [2.4, 2.8, 3.4], Paint::Char, 0., -32.),
        rod(0.9, 9., [0., 0.45, -3.], Paint::DarkWood, 10., 0.),
        rod(0.7, 7., [1., 0.35, 5.5], Paint::Char, -25., 0.),
        cuboid([0.3, 0.7, 0.7], [-6.2, 0.35, 0.], Paint::Wood),
        cuboid([0.3, 0.6, 0.6], [-4.6, 0.35, 3.], Paint::Wood),
        sphere([7.5, 0.1, 6.5], [0., 0., 1.], FINE_ASH).mark(),
        sphere([5., 1.6, 4.], [0., -0.25, 1.], Paint::Ash).blend(0.3),
    ];
    made("collapsed rafters", pieces).first(&[Paint::Char, Paint::DarkWood, Paint::Ash])
}
