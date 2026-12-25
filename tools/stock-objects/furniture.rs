//! Furniture: beds, seats, tables, chests and cupboards, shelves, rugs, doors, hearths and the
//! odd fine thing. Each keeps its old size, its front and how it blocks, as rooms place them: the
//! front faces +z, a bed's head and a seat's back are at -z, a hearth opens to -z, and a door
//! hangs from its +x edge. Fine furniture is red wood framed in dark wood with brass; plain and
//! camp things are honey wood.

use crate::kit::*;
use serde_json::json;

const NAME: &str = "furniture";

pub fn build() -> Vec<Made> {
    let mut all = vec![
        armchair(),
        bathtub(),
        birdcage(),
        chest("blanket box", [4., 1.55, 1.8], Lid::Flat, Paint::RedWood),
        bed("bunk bed", [3.2, 6.8], Bed::Bunk),
        coat_rack(),
        fireplace("cold fireplace", false),
        cot(),
        cradle(),
        cushion(),
        bed("double bed", [5.4, 7.], Bed::Plain),
        cupboard("dresser", [4., 3., 1.8], Front::Drawers(3)),
        shelves("empty shelves", 4., 6., 3, None).see_through(),
        chest("flat chest", [3.6, 1.5, 2.], Lid::Flat, Paint::DarkWood),
        rug("floor rug", [6., 4.], Paint::Fabric),
        folding_screen(),
        bed("four-poster bed", [5.6, 7.4], Bed::FourPoster),
        fur_rug(),
        grandfather_clock(),
        hat_stand(),
        iron_stove(),
        bed("king bed", [10.2, 10.5], Bed::Plain),
        table("long table", [12., 3.4], 2.8, Legs::Square(0.5)),
        table("low table", [4., 2.4], 1.3, Legs::Square(0.35)),
        cupboard("nightstand", [1.6, 2., 1.6], Front::Drawers(1)),
        door("open door", [4., 10.8, 0.3]),
        door("open inner door", [3., 8.8, 0.25]),
        bench("pew", 8., 3.7, 1.5),
        chest("plain chest", [3.4, 1.7, 2.2], Lid::Round, Paint::Wood),
        chair("rocking chair", 3.7, true).see_through(),
        roll_top_desk(),
        round_rug(),
        table("round table", [4.6, 4.6], 2.85, Legs::Pedestal),
        rug("runner rug", [3., 12.], Paint::Blue),
        bench("settle", 5., 4.2, 1.5),
        chair("side chair", 3.5, false).see_through(),
        cupboard("sideboard", [6., 3., 1.8], Front::Doors(3)),
        bed("single bed", [3.4, 7.], Bed::Plain),
        small_hearth(),
        table("small round table", [2.6, 2.6], 2.7, Legs::Pedestal).see_through(),
        spinning_stool(),
        standing_mirror(),
        fireplace("stone fireplace", true),
        straw_bed(),
        sword_stand(),
        three_legged_stool(),
        throne(),
        trestle_table(),
        umbrella_stand(),
        wall_mirror(),
        wall_shelf(),
        cupboard("wardrobe", [4.4, 7.3, 2.2], Front::Doors(2)),
        wash_stand(),
        writing_desk(),
    ];
    all.extend(set(NAME, "bookshelf", 4, |r, _| {
        shelves("", 4., 6., 3, Some(r)).pieces
    }));
    all.extend(set(NAME, "tall bookcase", 3, |r, _| {
        shelves("", 4.4, 8., 4, Some(r)).pieces
    }));
    for m in all.iter_mut().filter(|m| m.name.contains("book")) {
        m.first = vec![Paint::RedWood, Paint::Blue, Paint::Leaves];
    }
    all
}

/// Where `[x, z]` goes when turned `yaw` degrees about up, as a piece's turn turns it.
pub(crate) fn yawed([x, z]: [f64; 2], yaw: f64) -> [f64; 2] {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, -x * s + z * c]
}

/// A piece standing at bearing `a` degrees round the middle (0 along +x, 90 along +z), its top
/// leaning `t` degrees in toward the middle.
pub(crate) fn aimed(p: Piece, a: f64, t: f64) -> Piece {
    p.turned([-a, 0., t])
}

/// A leg of round timber `d` across, from `rb` out from the middle on the floor up to `rt` out at
/// height `h`, at bearing `a`.
pub(crate) fn splayed(d: f64, h: f64, [rb, rt]: [f64; 2], a: f64, paint: Paint) -> Piece {
    let lean = (rb - rt).atan2(h).to_degrees();
    let long = h.hypot(rb - rt);
    let mid = (rb + rt) / 2.;
    let (s, c) = a.to_radians().sin_cos();
    aimed(post(d, long, [c * mid, h / 2., s * mid], paint), a, lean)
}

/// Four square legs `t` thick under a `w` by `d` top, `h` tall, set in `inset` from its edges.
pub(crate) fn legs([w, d]: [f64; 2], h: f64, t: f64, inset: f64, paint: Paint) -> Vec<Piece> {
    let (x, z) = (w / 2. - inset - t / 2., d / 2. - inset - t / 2.);
    [[-x, -z], [x, -z], [-x, z], [x, z]]
        .map(|[x, z]| cuboid([t, h, t], [x, h / 2., z], paint))
        .to_vec()
}

/// A rocker or a curved runner along z: a pole low in the middle, rising at its ends.
fn rocker(x: f64, long: f64, rise: f64, paint: Paint) -> Piece {
    let points = (0..5)
        .map(|k| {
            let f = k as f64 / 2. - 1.;
            [x, 0.1 + rise * f * f, f * long / 2., 0.09]
        })
        .collect();
    tubes(&[tube(points)], paint, Section::POLE)
}

#[derive(Clone, Copy)]
pub(crate) enum Bed {
    Plain,
    FourPoster,
    Bunk,
}

/// A bed `w` wide and `l` long, its head at -z: a frame on corner posts, a mattress, a blanket over
/// its foot and pillows at its head. A four-poster's posts carry a canopy; a bunk is two beds on
/// tall posts with a ladder.
pub(crate) fn bed(name: &str, [w, l]: [f64; 2], kind: Bed) -> Made {
    let (frame, cover) = match kind {
        Bed::Plain => (Paint::RedWood, Paint::Fabric),
        Bed::FourPoster => (Paint::RedWood, Paint::Blue),
        Bed::Bunk => (Paint::Wood, Paint::Fabric),
    };
    let decks: &[f64] = match kind {
        Bed::Bunk => &[1.45, 4.85],
        Bed::Plain => &[1.75],
        Bed::FourPoster => &[1.95],
    };
    let (px, pz) = (w / 2. - 0.2, l / 2. - 0.2);
    let mut pieces = vec![];
    for &y in decks {
        pieces.push(cuboid([w - 0.2, 0.4, l - 0.3], [0., y, 0.], frame).wearing(Material::Planks, 3.));
        pieces.push(cuboid(
            [w - 0.45, 0.5, l - 0.8],
            [0., y + 0.45, 0.1],
            Paint::Cloth,
        ));
        let fold = (l - 0.8) * 0.55;
        pieces.push(cuboid(
            [w - 0.35, 0.22, fold],
            [0., y + 0.75, l / 2. - 0.4 - fold / 2.],
            cover,
        ));
        pieces.push(cuboid(
            [w - 0.3, 0.24, 0.45],
            [0., y + 0.77, l / 2. - 0.4 - fold],
            Paint::Cloth,
        ));
        let pillows = ((w - 0.6) / 2.4).round().max(1.);
        let each = (w - 0.6) / pillows;
        for k in 0..pillows as usize {
            let x = -w / 2. + 0.3 + each * (k as f64 + 0.5);
            pieces.push(sphere(
                [each * 0.9, 0.5, 1.2],
                [x, y + 0.82, -l / 2. + 1.],
                Paint::Cloth,
            ));
        }
    }
    let post_top = match kind {
        Bed::Plain => [3., 2.15],
        Bed::FourPoster => [8., 8.],
        Bed::Bunk => [6.6, 6.6],
    };
    for (z, high) in [(-pz, post_top[0]), (pz, post_top[1])] {
        let cap = if matches!(kind, Bed::FourPoster) { 0. } else { 0.3 };
        for x in [-px, px] {
            let top = high - cap;
            pieces.push(cuboid([0.4, top, 0.4], [x, top / 2., z], Paint::DarkWood));
            if cap > 0. {
                pieces.push(pyramid(
                    [0.48, cap, 0.48],
                    [x, top + cap / 2., z],
                    Paint::DarkWood,
                ));
            }
        }
    }
    match kind {
        Bed::Plain => {
            pieces.push(cuboid([w - 0.6, 1.6, 0.25], [0., 2.05, -pz], frame).wearing(Material::Boards, 2.));
            pieces.push(cuboid([w - 0.6, 0.7, 0.25], [0., 1.6, pz], frame));
        }
        Bed::FourPoster => {
            pieces.push(cuboid([w - 0.6, 2.4, 0.25], [0., 2.6, -pz], frame).wearing(Material::Boards, 2.));
            pieces.push(cuboid([w - 0.6, 0.7, 0.25], [0., 1.8, pz], frame));
            pieces.push(cuboid([w + 0.2, 0.3, l + 0.2], [0., 8.15, 0.], cover));
            for (size, at) in [
                ([w + 0.3, 0.7, 0.12], [0., 7.75, -l / 2. - 0.1]),
                ([w + 0.3, 0.7, 0.12], [0., 7.75, l / 2. + 0.1]),
                ([0.12, 0.7, l + 0.3], [-w / 2. - 0.1, 7.75, 0.]),
                ([0.12, 0.7, l + 0.3], [w / 2. + 0.1, 7.75, 0.]),
            ] {
                pieces.push(cuboid(size, at, Paint::Gold));
            }
        }
        Bed::Bunk => {
            for &y in decks {
                pieces.push(cuboid([w - 0.6, 0.6, 0.25], [0., y + 0.75, -pz], frame));
            }
            for z in [l / 2. - 0.6, l / 2. - 1.8] {
                pieces.push(cuboid([0.25, 5.3, 0.25], [px + 0.05, 2.65, z], frame).turned([0., 0., -3.]));
            }
            for k in 0..3 {
                pieces.push(cuboid(
                    [0.25, 0.2, 1.4],
                    [px + 0.08, 2.6 + k as f64 * 0.9, l / 2. - 1.2],
                    frame,
                ));
            }
        }
    }
    made(name, pieces).first(&[frame, Paint::Cloth, cover])
}

/// A camp cot: canvas slung between two poles, on crossed legs at each end.
fn cot() -> Made {
    let mut pieces = vec![cuboid([2.4, 0.15, 6.2], [0., 1.2, 0.], Paint::Canvas)];
    for x in [-1.25, 1.25] {
        pieces.push(zrod(0.22, 6.4, [x, 1.2, 0.], Paint::Wood));
    }
    for z in [-2.85, 2.85] {
        for side in [-1., 1.] {
            pieces.push(cuboid([0.18, 1.6, 0.18], [0., 0.62, z], Paint::Wood).turned([0., 0., side * 60.]));
        }
        pieces.push(rod(0.18, 2.7, [0., 0.1, z], Paint::Wood, 0., 0.));
    }
    made("cot", pieces).first(&[Paint::Wood, Paint::Canvas])
}

/// A heap of straw with a blanket thrown over half of it.
fn straw_bed() -> Made {
    let r = &mut Steady::named("furniture/straw bed");
    let mut pieces = vec![
        sphere([3.6, 0.8, 6.8], [0., 0.25, 0.], Paint::Straw),
        cuboid([2.9, 0.22, 3.3], [0.1, 0.62, 1.3], Paint::Patch).turned([4., 0., 0.]),
        cuboid([2.9, 0.24, 0.4], [0.05, 0.64, -0.4], Paint::Cloth).turned([4., 0., 0.]),
    ];
    for k in 0..5 {
        let z = -3. + k as f64 * 1.4 + r.next(-0.2, 0.2);
        let x = if k % 2 == 0 { -1.6 } else { 1.6 };
        pieces.push(
            sphere([0.9, 0.35, 0.8], [x * r.next(0.9, 1.), 0.15, z], Paint::OldStraw).turned([
                r.next(0., 90.),
                0.,
                0.,
            ]),
        );
    }
    made("straw bed", pieces).see_through()
}

/// A cradle on curved rockers: a box of boards, open on top to its linen.
fn cradle() -> Made {
    let mut pieces = vec![
        cuboid([1.8, 1.05, 3.], [0., 1.05, 0.], Paint::RedWood).wearing(Material::Boards, 1.),
        cuboid([1.5, 0.6, 2.6], [0., 1.75, 0.], Paint::Cloth).hole(),
    ];
    for z in [-1., 1.] {
        let points = (0..5)
            .map(|k| {
                let f = k as f64 / 2. - 1.;
                [f * 1.3, 0.12 + 0.3 * f * f, z, 0.12]
            })
            .collect();
        pieces.push(tubes(&[tube(points)], Paint::DarkWood, Section::POLE));
        pieces.push(cuboid([1.2, 0.5, 0.2], [0., 0.45, z], Paint::DarkWood));
    }
    made("cradle", pieces).first(&[Paint::RedWood, Paint::Cloth, Paint::DarkWood])
}

/// A plump floor cushion, tied in the middle, a tassel at each corner.
fn cushion() -> Made {
    let mut pieces = vec![
        sphere([2., 0.45, 2.], [0., 0.22, 0.], Paint::Fabric),
        post(0.3, 0.12, [0., 0.42, 0.], Paint::Gold),
    ];
    for [x, z] in [[0.72, 0.72], [-0.72, 0.72], [0.72, -0.72], [-0.72, -0.72]] {
        pieces.push(sphere([0.2, 0.2, 0.2], [x, 0.18, z], Paint::Gold));
    }
    made("cushion", pieces).walk_through().see_through()
}

/// A chair, its back at -z: a thick seat on square legs, back posts carrying a top rail and a
/// middle one. A rocking chair's legs stand on rockers.
pub(crate) fn chair(name: &str, high: f64, rocks: bool) -> Made {
    let seat = 1.55;
    let lift = if rocks { 0.25 } else { 0. };
    let mut pieces =
        vec![cuboid([1.5, 0.3, 1.5], [0., seat, 0.], Paint::RedWood).wearing(Material::Planks, 1.5)];
    for p in legs([1.4, 1.4], seat - 0.15 - lift, 0.28, 0., Paint::DarkWood) {
        pieces.push(Piece {
            at: [p.at[0], p.at[1] + lift, p.at[2]],
            ..p
        });
    }
    let back = high - seat;
    for x in [-0.56, 0.56] {
        pieces.push(
            cuboid([0.28, back, 0.28], [x, seat + back / 2., -0.56], Paint::DarkWood).turned([0., -4., 0.]),
        );
    }
    pieces.push(cuboid([1.5, 0.5, 0.22], [0., high - 0.3, -0.62], Paint::RedWood));
    pieces.push(cuboid(
        [1.2, 0.28, 0.18],
        [0., seat + back * 0.4, -0.6],
        Paint::RedWood,
    ));
    pieces.push(cuboid([1.2, 0.18, 0.18], [0., 0.55 + lift, 0.], Paint::DarkWood));
    if rocks {
        for x in [-0.56, 0.56] {
            pieces.push(rocker(x, 2.8, 0.35, Paint::DarkWood));
        }
    }
    made(name, pieces)
}

/// An armchair, its back at -z: a stuffed seat and back in a red wood frame, broad arms, short feet.
fn armchair() -> Made {
    let mut pieces = vec![
        cuboid([2.2, 1., 2.1], [0., 0.9, 0.], Paint::RedWood).wearing(Material::Boards, 1.5),
        cuboid([1.6, 0.45, 1.7], [0., 1.6, 0.15], Paint::Fabric),
        cuboid([2.2, 2.7, 0.45], [0., 2.75, -0.85], Paint::RedWood),
        cuboid([1.6, 2., 0.35], [0., 2.65, -0.5], Paint::Fabric),
        cuboid([2.35, 0.2, 0.55], [0., 4.0, -0.85], Paint::DarkWood),
    ];
    for x in [-1., 1.] {
        pieces.push(cuboid([0.35, 1., 1.9], [x * 0.95, 1.9, 0.1], Paint::RedWood));
        pieces.push(cuboid([0.5, 0.18, 2.05], [x * 0.95, 2.45, 0.12], Paint::DarkWood));
    }
    for p in legs([2.1, 2.], 0.4, 0.3, 0.05, Paint::DarkWood) {
        pieces.push(p);
    }
    made("armchair", pieces).first(&[Paint::RedWood, Paint::Fabric, Paint::DarkWood])
}

/// A bench with a back at -z and end boards: a pew low-backed, a settle backed to the head.
fn bench(name: &str, w: f64, high: f64, d: f64) -> Made {
    let settle = name == "settle";
    let seat = 1.55;
    let back_from = if settle { 0.15 } else { seat };
    let back = high - 0.25 - back_from;
    let mut pieces = vec![
        cuboid([w - 0.4, 0.3, d - 0.2], [0., seat, 0.05], Paint::RedWood).wearing(Material::Planks, 2.),
        cuboid(
            [w - 0.4, back, 0.22],
            [0., back_from + back / 2., -d / 2. + 0.15],
            Paint::RedWood,
        )
        .wearing(Material::Boards, 2.),
        cuboid(
            [w + 0.1, 0.25, 0.4],
            [0., high - 0.125, -d / 2. + 0.2],
            Paint::DarkWood,
        ),
        cuboid([w - 0.4, 0.3, 0.15], [0., 1.25, d / 2. - 0.15], Paint::DarkWood),
    ];
    let end = if settle { high - 0.3 } else { high - 0.1 };
    for x in [-1., 1.] {
        pieces.push(cuboid(
            [0.3, end, d],
            [x * (w / 2. - 0.15), end / 2., 0.],
            Paint::DarkWood,
        ));
        pieces.push(wedge(
            [0.36, 0.3, d * 0.7],
            [x * (w / 2. - 0.15), end + 0.15, 0.1],
            Paint::DarkWood,
        ));
    }
    made(name, pieces).first(&[Paint::RedWood, Paint::DarkWood])
}

/// A stool: a round seat on three splayed legs, a rung between them.
fn three_legged_stool() -> Made {
    let mut pieces = vec![post(1.2, 0.24, [0., 1.66, 0.], Paint::Wood).wearing(Material::Planks, 1.)];
    for a in [0f64, 120., 240.] {
        pieces.push(splayed(0.2, 1.56, [0.52, 0.32], a, Paint::LightWood));
    }
    pieces.push(rod(0.14, 0.75, [0.05, 0.6, 0.], Paint::LightWood, 90., 0.));
    made("three-legged stool", pieces).see_through()
}

/// A tall stool for spinning: a round seat on a turned post with three feet.
fn spinning_stool() -> Made {
    let mut pieces = vec![
        post(1.3, 0.25, [0., 2.07, 0.], Paint::RedWood).wearing(Material::Planks, 1.),
        post(0.42, 1.9, [0., 1., 0.], Paint::DarkWood).tapered(0.8),
        post(0.6, 0.25, [0., 0.2, 0.], Paint::DarkWood),
    ];
    for a in [0f64, 120., 240.] {
        let (s, c) = a.to_radians().sin_cos();
        pieces.push(aimed(
            post(0.22, 1.1, [c * 0.5, 0.12, s * 0.5], Paint::DarkWood),
            a,
            90.,
        ));
    }
    made("spinning stool", pieces).see_through()
}

/// A throne on a dais, its back at -z: a red wood seat and tall back framed in gold, a blue cushion
/// and hanging, gold finials.
fn throne() -> Made {
    let mut pieces = vec![
        cuboid([4., 0.5, 4.], [0., 0.25, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([3.4, 0.5, 3.4], [0., 0.75, -0.1], Paint::LightStone),
        cuboid([3., 1.8, 2.8], [0., 1.9, 0.], Paint::RedWood).wearing(Material::Boards, 1.5),
        cuboid([3.1, 0.2, 2.9], [0., 2.9, 0.], Paint::Gold),
        cuboid([2.5, 0.45, 2.4], [0., 3.2, 0.15], Paint::Blue),
        cuboid([3.2, 6., 0.45], [0., 5.8, -1.35], Paint::RedWood),
        cuboid([2.4, 4.4, 0.12], [0., 5.7, -1.08], Paint::Blue),
        cuboid([3.4, 0.4, 0.6], [0., 8.9, -1.35], Paint::Gold),
    ];
    for x in [-1., 1.] {
        pieces.push(cuboid([0.4, 1.2, 2.6], [x * 1.4, 3.6, 0.], Paint::RedWood));
        pieces.push(cuboid([0.5, 0.2, 2.7], [x * 1.4, 4.25, 0.], Paint::Gold));
        pieces.push(cuboid([0.3, 6., 0.3], [x * 1.45, 5.8, -1.1], Paint::Gold));
        pieces.push(cone([0.6, 0.9, 0.6], [x * 1.4, 9.55, -1.35], Paint::Gold));
    }
    pieces.push(cone([0.8, 1.2, 0.8], [0., 9.7, -1.35], Paint::Gold));
    made("throne", pieces).first(&[Paint::RedWood, Paint::Gold, Paint::Blue])
}

#[derive(Clone, Copy)]
pub(crate) enum Legs {
    Square(f64),
    Pedestal,
}

/// A table `w` by `d` and `high`: a planked top over an apron, on square legs joined by a stretcher,
/// or a round one on a pedestal with crossed feet.
pub(crate) fn table(name: &str, [w, d]: [f64; 2], high: f64, legs_of: Legs) -> Made {
    let top = 0.3;
    let mut pieces = vec![];
    match legs_of {
        Legs::Square(t) => {
            pieces.push(
                cuboid([w, top, d], [0., high - top / 2., 0.], Paint::Wood).wearing(Material::Planks, 3.),
            );
            let under = high - top;
            pieces.extend(legs([w - 0.3, d - 0.3], under, t, 0., Paint::DarkWood));
            let apron = (under * 0.25).min(0.5);
            for z in [-1., 1.] {
                pieces.push(cuboid(
                    [w - 0.6, apron, 0.18],
                    [0., under - apron / 2., z * (d / 2. - 0.25)],
                    Paint::RedWood,
                ));
            }
            if under > 1.5 {
                pieces.push(cuboid([w - 0.8, 0.25, 0.25], [0., 0.5, 0.], Paint::DarkWood));
                for x in [-1., 1.] {
                    pieces.push(cuboid(
                        [0.25, 0.25, d - 0.6],
                        [x * (w / 2. - 0.15 - t / 2.), 0.5, 0.],
                        Paint::DarkWood,
                    ));
                }
            }
        }
        Legs::Pedestal => {
            pieces.push(post(w, top, [0., high - top / 2., 0.], Paint::Wood).wearing(Material::Planks, 3.));
            pieces.push(post(w * 0.8, 0.25, [0., high - top - 0.12, 0.], Paint::RedWood));
            let stem = high - top - 0.25;
            pieces.push(post(w * 0.16, stem, [0., stem / 2., 0.], Paint::DarkWood).tapered(0.75));
            pieces.push(post(w * 0.26, 0.4, [0., 0.4, 0.], Paint::DarkWood));
            for yaw in [45., -45.] {
                pieces.push(
                    cuboid([w * 0.5, 0.28, 0.35], [0., 0.14, 0.], Paint::DarkWood).turned([yaw, 0., 0.]),
                );
            }
        }
    }
    made(name, pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::RedWood])
}

/// A hall's trestle table: a top of three boards, uneven, on two A-frame trestles with a peg-held
/// stretcher between them.
fn trestle_table() -> Made {
    let r = &mut Steady::named("furniture/trestle table");
    let mut pieces = vec![];
    let mut z = -1.5;
    for k in 0..3 {
        let wide = if k == 2 { 1.5 - z } else { 1. * r.next(0.85, 1.15) };
        pieces.push(
            cuboid(
                [10., 0.25, wide - 0.04],
                [r.next(-0.1, 0.1), 2.725 + r.next(-0.02, 0.02), z + wide / 2.],
                Paint::Wood,
            )
            .wearing(Material::Planks, 3.),
        );
        z += wide;
    }
    for x in [-3.6, 3.6] {
        for a in [90., 270.] {
            let mut leg = splayed(0.3, 2.6, [1.3, 0.25], a, Paint::Weathered);
            leg.at[0] += x;
            pieces.push(leg);
        }
        pieces.push(cuboid([0.4, 0.3, 2.9], [x, 0.15, 0.], Paint::Weathered));
        pieces.push(cuboid([0.4, 0.3, 2.8], [x, 2.45, 0.], Paint::Weathered));
        pieces.push(cuboid(
            [0.18, 0.5, 0.18],
            [x + 0.35 * x.signum(), 1.3, 0.],
            Paint::LightWood,
        ));
    }
    pieces.push(rod(0.32, 8.2, [0., 1.3, 0.], Paint::Weathered, 0., 0.).wearing(Material::Grain, 2.));
    made("trestle table", pieces).first(&[Paint::Wood, Paint::Weathered, Paint::LightWood])
}

/// A writing desk: a red wood top on square legs, a drawer under its front, a sheet of paper and
/// an ink pot on it.
fn writing_desk() -> Made {
    let mut pieces =
        vec![cuboid([4.6, 0.3, 2.4], [0., 2.65, 0.], Paint::RedWood).wearing(Material::Planks, 3.)];
    pieces.extend(legs([4.4, 2.2], 2.5, 0.32, 0., Paint::DarkWood));
    pieces.push(cuboid([3.8, 0.5, 1.9], [0., 2.25, 0.], Paint::RedWood));
    pieces.push(cuboid([1.6, 0.36, 0.1], [0., 2.25, 0.98], Paint::Wood));
    pieces.push(sphere([0.18, 0.18, 0.14], [0., 2.25, 1.06], Paint::Gold));
    pieces.push(cuboid([1.2, 0.1, 0.9], [0.3, 2.85, 0.1], Paint::Cloth).turned([8., 0., 0.]));
    pieces.push(post(0.3, 0.3, [-1.4, 2.95, -0.5], Paint::Glass));
    pieces.push(post(0.16, 0.12, [-1.4, 3.15, -0.5], Paint::Stitching));
    pieces.push(cuboid([0.1, 0.1, 0.9], [-0.9, 2.86, -0.4], Paint::Cloth).turned([30., 0., 0.]));
    made("writing desk", pieces).first(&[Paint::RedWood, Paint::DarkWood, Paint::Wood])
}

/// A roll-top desk: two pedestals of drawers, a top between, and a slatted roll over the back half.
fn roll_top_desk() -> Made {
    let mut pieces = vec![
        cuboid([5., 0.25, 2.5], [0., 2.72, 0.], Paint::DarkWood),
        rod(1.9, 4.8, [0., 3.05, -0.35], Paint::RedWood, 0., 0.).wearing(Material::Across, 1.),
        cuboid([5.1, 0.3, 1.3], [0., 3.85, -0.6], Paint::DarkWood),
    ];
    for x in [-1.8, 1.8] {
        pieces.push(cuboid([1.3, 2.6, 2.4], [x, 1.3, 0.], Paint::RedWood));
        for k in 0..3 {
            let y = 0.55 + k as f64 * 0.75;
            pieces.push(cuboid([1.05, 0.6, 0.1], [x, y, 1.22], Paint::Wood));
            pieces.push(sphere([0.16, 0.16, 0.14], [x, y, 1.3], Paint::Gold));
        }
    }
    made("roll-top desk", pieces).first(&[Paint::RedWood, Paint::DarkWood, Paint::Wood])
}

#[derive(Clone, Copy)]
pub(crate) enum Front {
    Drawers(usize),
    Doors(usize),
}

/// A cupboard `w` wide, `h` tall and `d` deep, its front at +z: a red wood body on a dark plinth
/// under a broader dark top, its front drawers or doors in honey wood with brass knobs.
pub(crate) fn cupboard(name: &str, [w, h, d]: [f64; 3], front: Front) -> Made {
    let plinth = (h * 0.08).clamp(0.2, 0.35);
    let cap = (h * 0.06).clamp(0.2, 0.35);
    let body = h - plinth - cap;
    let mut pieces = vec![
        cuboid([w - 0.1, plinth, d - 0.1], [0., plinth / 2., 0.], Paint::DarkWood),
        cuboid(
            [w - 0.2, body, d - 0.2],
            [0., plinth + body / 2., 0.],
            Paint::RedWood,
        )
        .wearing(Material::Boards, (w / 3.).clamp(1., 2.5)),
        cuboid([w + 0.1, cap, d + 0.1], [0., h - cap / 2., 0.], Paint::DarkWood),
    ];
    let face = d / 2. - 0.05;
    match front {
        Front::Drawers(n) => {
            let each = (body - 0.2) / n as f64;
            for k in 0..n {
                let y = plinth + 0.1 + each * (k as f64 + 0.5);
                pieces.push(cuboid([w - 0.5, each - 0.15, 0.12], [0., y, face], Paint::Wood));
                let knobs: &[f64] = if w > 2.5 { &[-0.25, 0.25] } else { &[0.] };
                for f in knobs {
                    pieces.push(sphere([0.2, 0.2, 0.16], [f * w, y, face + 0.1], Paint::Gold));
                }
            }
        }
        Front::Doors(n) => {
            let each = (w - 0.4) / n as f64;
            for k in 0..n {
                let x = -w / 2. + 0.2 + each * (k as f64 + 0.5);
                pieces.push(cuboid(
                    [each - 0.12, body - 0.3, 0.12],
                    [x, plinth + body / 2., face],
                    Paint::Wood,
                ));
                pieces.push(cuboid(
                    [each - 0.6, body - 0.9, 0.1],
                    [x, plinth + body / 2., face + 0.08],
                    Paint::RedWood,
                ));
                let side = if n == 2 { if k == 0 { 1. } else { -1. } } else { 1. };
                pieces.push(sphere(
                    [0.2, 0.2, 0.16],
                    [x + side * (each / 2. - 0.3), plinth + body * 0.5, face + 0.14],
                    Paint::Gold,
                ));
            }
        }
    }
    made(name, pieces).first(&[Paint::RedWood, Paint::Wood, Paint::DarkWood])
}

#[derive(Clone, Copy)]
pub(crate) enum Lid {
    Flat,
    Round,
}

/// A chest `w` wide, `h` to its lid, `d` deep: a body of boards, a lid a little broader, flat or
/// rounded, two worn iron bands over it, caps on its top corners and a lock at its front.
pub(crate) fn chest(name: &str, [w, h, d]: [f64; 3], lid: Lid, body: Paint) -> Made {
    let mut pieces = vec![cuboid([w, h, d], [0., h / 2., 0.], body).wearing(Material::Boards, 1.2)];
    pieces.push(match lid {
        Lid::Flat => cuboid([w + 0.1, 0.3, d + 0.1], [0., h + 0.15, 0.], body),
        Lid::Round => rod(d, w, [0., h, 0.], body, 0., 0.).wearing(Material::Across, 1.2),
    });
    for x in [-w * 0.3, w * 0.3] {
        pieces.push(cuboid([0.35, h, d + 0.08], [x, h / 2., 0.], Paint::Worn));
        match lid {
            Lid::Flat => pieces.push(cuboid([0.35, 0.36, d + 0.16], [x, h + 0.15, 0.], Paint::Worn)),
            Lid::Round => pieces.push(rod(d + 0.1, 0.35, [x, h, 0.], Paint::Worn, 0., 0.)),
        }
    }
    for x in [-w / 2., w / 2.] {
        for z in [-d / 2., d / 2.] {
            pieces.push(cuboid([0.4, 0.4, 0.4], [x, 0.18, z], Paint::Worn));
        }
    }
    pieces.push(cuboid(
        [0.5, 0.55, 0.1],
        [0., h - 0.1, d / 2. + 0.05],
        Paint::Gold,
    ));
    pieces.push(cuboid(
        [0.12, 0.18, 0.1],
        [0., h - 0.15, d / 2. + 0.1],
        Paint::Stitching,
    ));
    made(name, pieces).first(&[body, Paint::Worn, Paint::Gold])
}

/// Shelves `w` wide and `h` tall with `spaces` between their boards, their back at -z: red wood
/// sides and boards on a dark back, under a broader top. With a stream, its rows are filled with
/// books of a few cloths, the last one leaning; the top row stays bare on a tall one.
pub(crate) fn shelves(name: &str, w: f64, h: f64, spaces: usize, books: Option<&mut Steady>) -> Made {
    let mut pieces = vec![
        cuboid([w - 0.2, h - 0.2, 0.12], [0., h / 2., -0.55], Paint::DarkWood),
        cuboid(
            [0.25, h - 0.2, 1.25],
            [-w / 2. + 0.125, h / 2. - 0.1, 0.],
            Paint::RedWood,
        ),
        cuboid(
            [0.25, h - 0.2, 1.25],
            [w / 2. - 0.125, h / 2. - 0.1, 0.],
            Paint::RedWood,
        ),
        cuboid([w + 0.2, 0.25, 1.4], [0., h - 0.125, 0.], Paint::DarkWood),
    ];
    let room = (h - 0.45) / spaces as f64;
    for k in 0..spaces {
        pieces.push(cuboid(
            [w - 0.5, 0.18, 1.15],
            [0., 0.09 + room * k as f64, 0.],
            Paint::RedWood,
        ));
    }
    if let Some(r) = books {
        let rows = 3.min(spaces);
        let per = (MOST_PIECES - pieces.len()) / rows;
        let cloths = [Paint::Blue, Paint::Leaves, Paint::Red, Paint::Cloth];
        for row in 0..rows {
            let floor = 0.18 + room * row as f64;
            let mut x = -w / 2. + 0.3 + r.next(0., 0.3);
            for k in 0..per {
                let wide = r.next(0.24, 0.4);
                let tall = room * r.next(0.55, 0.75);
                let paint = cloths[(r.next(0., 3.999)) as usize];
                let last = k == per - 1;
                if last {
                    x += 0.25;
                }
                if x + wide > w / 2. - 0.3 {
                    break;
                }
                let book = cuboid(
                    [wide, tall, 0.8 + r.next(-0.06, 0.06)],
                    [x + wide / 2., floor + tall / 2., 0.],
                    paint,
                );
                pieces.push(if last {
                    book.tipped(14., [x + wide, floor])
                } else {
                    book
                });
                x += wide + 0.02;
            }
        }
    }
    made(name, pieces).first(&[Paint::RedWood, Paint::DarkWood])
}

/// A shelf on a wall at -z: a red wood board on two dark brackets.
fn wall_shelf() -> Made {
    let mut pieces =
        vec![cuboid([3.6, 0.2, 0.9], [0., 5.25, 0.], Paint::RedWood).wearing(Material::Planks, 1.5)];
    for x in [-1.3, 1.3] {
        pieces.push(cuboid([0.18, 0.7, 0.2], [x, 4.8, -0.35], Paint::DarkWood));
        pieces.push(cuboid([0.18, 0.75, 0.2], [x, 4.85, -0.1], Paint::DarkWood).turned([0., 45., 0.]));
    }
    made("wall shelf", pieces).walk_through().see_through()
}

/// A rug `w` by `d`: a field of one cloth in a rope border, a gold lozenge in its middle, corners
/// marked, and fringes at its short ends. A long one has a row of lozenges.
pub(crate) fn rug(name: &str, [w, d]: [f64; 2], field: Paint) -> Made {
    let long_z = d > w;
    let mut pieces = vec![
        cuboid([w, 0.1, d], [0., 0.03, 0.], Paint::Rope),
        cuboid([w - 0.6, 0.1, d - 0.6], [0., 0.04, 0.], field),
    ];
    let n = if long_z {
        ((d - 1.) / 2.6).floor() as usize
    } else {
        1
    };
    for k in 0..n {
        let z = if n == 1 {
            0.
        } else {
            (k as f64 - (n - 1) as f64 / 2.) * 2.6
        };
        let s = w.min(d) * 0.4;
        pieces.push(cuboid([s, 0.1, s], [0., 0.05, z], Paint::Gold).turned([45., 0., 0.]));
        pieces.push(cuboid([s * 0.45, 0.1, s * 0.45], [0., 0.06, z], field).turned([45., 0., 0.]));
    }
    if !long_z {
        for [x, z] in [[1., 1.], [1., -1.], [-1., 1.], [-1., -1.]] {
            pieces.push(
                cuboid(
                    [0.5, 0.1, 0.5],
                    [x * (w / 2. - 0.75), 0.05, z * (d / 2. - 0.75)],
                    Paint::Gold,
                )
                .turned([45., 0., 0.]),
            );
        }
    }
    let (fx, fz) = if long_z { (w - 0.2, 0.3) } else { (0.3, d - 0.2) };
    for side in [-1., 1.] {
        let at = if long_z {
            [0., 0.02, side * (d / 2. + 0.15)]
        } else {
            [side * (w / 2. + 0.15), 0.02, 0.]
        };
        pieces.push(cuboid([fx, 0.1, fz], at, Paint::Cloth));
    }
    made(name, pieces)
        .first(&[field, Paint::Rope, Paint::Gold])
        .walk_through()
        .see_through()
}

/// A round rug in rings: blue, a pale band, blue again and a gold middle.
fn round_rug() -> Made {
    let pieces = vec![
        post(6., 0.1, [0., 0.03, 0.], Paint::Blue),
        post(5.2, 0.1, [0., 0.04, 0.], Paint::Cloth),
        post(4.6, 0.1, [0., 0.05, 0.], Paint::Blue),
        post(1.8, 0.1, [0., 0.06, 0.], Paint::Gold),
        post(0.9, 0.1, [0., 0.07, 0.], Paint::Fabric),
    ];
    made("round rug", pieces).walk_through().see_through()
}

/// A hide laid flat: its body, four legs out at the corners, its head at +z.
fn fur_rug() -> Made {
    let mut pieces = vec![sphere([4.4, 0.18, 6.], [0., 0.06, 0.], Paint::Fur)];
    for [x, z, yaw] in [
        [-2.1, -2.4, 30.],
        [2.1, -2.4, -30.],
        [-2.1, 2., -30.],
        [2.1, 2., 30.],
    ] {
        pieces.push(sphere([1.6, 0.14, 0.8], [x, 0.05, z], Paint::Fur).turned([yaw, 0., 0.]));
    }
    pieces.push(sphere([2.2, 0.14, 2.], [0.2, 0.08, -0.5], Paint::Leather));
    pieces.push(sphere([1.2, 0.3, 1.4], [0., 0.14, 3.3], Paint::Fur));
    for x in [-0.45, 0.45] {
        pieces.push(sphere([0.35, 0.2, 0.25], [x, 0.2, 2.9], Paint::Leather));
    }
    pieces.push(sphere([0.4, 0.25, 0.3], [0., 0.2, 4.], Paint::Leather));
    made("fur rug", pieces)
        .first(&[Paint::Fur, Paint::Leather])
        .walk_through()
        .see_through()
}

/// A plank door stood open, hung from its +x edge: boards, ledges across its back with a brace,
/// two long worn iron straps over its front and a ring to pull it by.
fn door(name: &str, [w, h, t]: [f64; 3]) -> Made {
    let mut pieces = vec![cuboid([w, h, t], [0., h / 2., 0.], Paint::Wood).wearing(Material::Boards, w / 3.)];
    for y in [h * 0.15, h * 0.85] {
        pieces.push(cuboid(
            [w - 0.3, 0.45, 0.15],
            [0., y, -t / 2. - 0.07],
            Paint::DarkWood,
        ));
        pieces.push(cuboid(
            [w * 0.85, 0.3, 0.1],
            [w * 0.075, y, t / 2. + 0.05],
            Paint::Worn,
        ));
        pieces.push(post(0.25, 0.4, [w / 2., y, 0.], Paint::Iron));
    }
    let span = h * 0.7;
    let lean = (w - 0.6).atan2(span).to_degrees();
    pieces.push(
        cuboid(
            [0.35, span.hypot(w - 0.6), 0.14],
            [0., h / 2., -t / 2. - 0.07],
            Paint::DarkWood,
        )
        .turned([0., 0., -lean]),
    );
    pieces.push(cuboid(
        [0.3, 0.3, 0.1],
        [-w / 2. + 0.45, h * 0.48, t / 2. + 0.05],
        Paint::Worn,
    ));
    pieces.push(wheel(
        0.45,
        0.1,
        [-w / 2. + 0.45, h * 0.45, t / 2. + 0.12],
        Paint::Worn,
    ));
    made(name, pieces).first(&[Paint::Wood, Paint::Worn, Paint::DarkWood])
}

/// A folding screen of three panels set zigzag: canvas in red wood frames.
fn folding_screen() -> Made {
    let mut pieces = vec![];
    for (k, yaw) in [(-1., -20.), (0., 20.), (1., -20.)] {
        let centre = [k * 2., -0.25 * (if k == 0. { -1. } else { 1. })];
        let at = |dx: f64, y: f64| {
            let [x, z] = yawed([dx, 0.], yaw);
            [centre[0] + x, y, centre[1] + z]
        };
        pieces.push(cuboid([1.6, 4.9, 0.1], at(0., 3.), Paint::Canvas).turned([yaw, 0., 0.]));
        for side in [-1., 1.] {
            pieces.push(cuboid([0.2, 5.7, 0.2], at(side * 0.88, 2.95), Paint::RedWood).turned([yaw, 0., 0.]));
        }
        pieces.push(cuboid([1.96, 0.22, 0.2], at(0., 5.6), Paint::RedWood).turned([yaw, 0., 0.]));
        pieces.push(cuboid([1.96, 0.25, 0.2], at(0., 0.42), Paint::RedWood).turned([yaw, 0., 0.]));
        pieces.push(pyramid([0.3, 0.25, 0.3], at(0., 5.83), Paint::DarkWood).turned([yaw, 0., 0.]));
    }
    made("folding screen", pieces).first(&[Paint::RedWood, Paint::Canvas, Paint::DarkWood])
}

/// A tall clock, its face at +z: a plinth, a narrow waist with a window on its brass pendulum, a
/// hood round a pale face, and a pediment.
fn grandfather_clock() -> Made {
    let pieces = vec![
        cuboid([1.6, 1.5, 1.1], [0., 0.75, 0.], Paint::RedWood).wearing(Material::Boards, 1.),
        cuboid([1.2, 3.5, 0.85], [0., 3.25, 0.], Paint::RedWood),
        cuboid([1.6, 1.8, 1.1], [0., 5.9, 0.], Paint::RedWood),
        cuboid([1.75, 0.25, 1.2], [0., 1.6, 0.], Paint::DarkWood),
        cuboid([1.75, 0.25, 1.2], [0., 4.95, 0.], Paint::DarkWood),
        wedge([1.8, 0.5, 1.15], [0., 7.0, 0.], Paint::DarkWood),
        cuboid([0.65, 2.6, 0.1], [0., 3.25, 0.43], Paint::DarkWood),
        post(0.12, 1.6, [0., 3.4, 0.5], Paint::Gold),
        post(0.45, 0.1, [0., 2.55, 0.5], Paint::Gold).turned([0., 90., 0.]),
        post(1.2, 0.1, [0., 5.9, 0.56], Paint::Gold).turned([0., 90., 0.]),
        post(1.0, 0.1, [0., 5.9, 0.62], Paint::Cloth).turned([0., 90., 0.]),
        cuboid([0.1, 0.4, 0.1], [0., 6.08, 0.7], Paint::Stitching),
        cuboid([0.3, 0.1, 0.1], [0.12, 5.9, 0.7], Paint::Stitching),
    ];
    made("grandfather clock", pieces).first(&[Paint::RedWood, Paint::DarkWood, Paint::Gold])
}

/// A standing mirror on a cheval frame: two uprights on feet, a gold-framed glass between them.
fn standing_mirror() -> Made {
    let mut pieces = vec![
        cuboid([2., 5.2, 0.22], [0., 3.5, 0.], Paint::Gold),
        cuboid([1.6, 4.8, 0.1], [0., 3.5, 0.12], Paint::Glass),
        sphere([0.35, 0.35, 0.25], [0., 6.15, 0.], Paint::Gold),
    ];
    for x in [-1.1, 1.1] {
        pieces.push(cuboid([0.25, 5.2, 0.3], [x, 2.6, 0.], Paint::RedWood));
        pieces.push(cuboid([0.4, 0.35, 1.6], [x, 0.18, 0.], Paint::RedWood));
        pieces.push(pyramid([0.3, 0.25, 0.35], [x, 5.32, 0.], Paint::DarkWood));
    }
    pieces.push(cuboid([2.1, 0.25, 0.25], [0., 0.6, 0.], Paint::RedWood));
    made("standing mirror", pieces).first(&[Paint::Gold, Paint::Glass, Paint::RedWood])
}

/// A mirror on a wall at -z: glass in a gold frame, a crest on top.
fn wall_mirror() -> Made {
    let pieces = vec![
        cuboid([2.2, 3., 0.18], [0., 5.3, 0.], Paint::Gold),
        cuboid([1.8, 2.6, 0.1], [0., 5.3, 0.1], Paint::Glass),
        pyramid([0.8, 0.45, 0.18], [0., 6.65, 0.], Paint::Gold),
        sphere([0.3, 0.3, 0.2], [0., 3.75, 0.05], Paint::Gold),
    ];
    made("wall mirror", pieces).walk_through().see_through()
}

/// A coat rack: a turned pole on three splayed feet, four pegs up at its top, a knob over them.
fn coat_rack() -> Made {
    let mut pieces = vec![post(0.3, 5.4, [0., 2.75, 0.], Paint::Wood).wearing(Material::Grain, 2.)];
    for a in [0f64, 120., 240.] {
        pieces.push(splayed(0.2, 0.9, [0.62, 0.1], a, Paint::DarkWood));
    }
    for a in [45f64, 135., 225., 315.] {
        let (s, c) = a.to_radians().sin_cos();
        pieces.push(aimed(
            post(0.14, 0.8, [c * 0.3, 5.0, s * 0.3], Paint::DarkWood),
            a,
            120.,
        ));
    }
    pieces.push(sphere([0.42, 0.4, 0.42], [0., 5.45, 0.], Paint::DarkWood));
    made("coat rack", pieces).see_through()
}

/// A hat stand: a pole on a round foot, a hat on top.
fn hat_stand() -> Made {
    let pieces = vec![
        post(0.25, 4.8, [0., 2.4, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        post(1.1, 0.2, [0., 0.1, 0.], Paint::DarkWood),
        post(0.6, 0.25, [0., 0.3, 0.], Paint::DarkWood).tapered(0.6),
        post(1.25, 0.12, [0., 4.85, 0.], Paint::Leather),
        post(0.7, 0.65, [0., 5.2, 0.], Paint::Leather).tapered(0.85),
        post(0.74, 0.14, [0., 4.98, 0.], Paint::Fabric),
    ];
    made("hat stand", pieces)
        .first(&[Paint::Wood, Paint::Leather, Paint::Fabric])
        .see_through()
}

/// A pot of umbrellas and sticks: a clay pot banded at its rim, a furled umbrella and a walking
/// stick in it.
fn umbrella_stand() -> Made {
    let pieces = vec![
        post(1., 2., [0., 1., 0.], Paint::Clay).tapered(0.85),
        post(0.92, 0.2, [0., 1.95, 0.], Paint::Gourd),
        post(0.35, 2.8, [0.12, 2.1, 0.], Paint::Blue)
            .tapered(0.4)
            .turned([0., 0., -8.]),
        post(0.14, 0.6, [0.32, 3.6, 0.], Paint::DarkWood).turned([0., 0., -8.]),
        post(0.14, 3.0, [-0.2, 2.1, 0.12], Paint::Wood).turned([0., 0., 6.]),
        rod(0.14, 0.45, [-0.15, 3.6, 0.15], Paint::Wood, 0., 20.),
    ];
    made("umbrella stand", pieces).see_through()
}

/// A sword stood on a stand: a dark base, an upright post, and the sword upright beside it, its
/// point on the base.
fn sword_stand() -> Made {
    let pieces = vec![
        cuboid([1.4, 0.3, 1.], [0., 0.15, 0.], Paint::DarkWood),
        cuboid([0.3, 2.5, 0.3], [-0.15, 1.5, 0.], Paint::RedWood),
        cuboid([0.5, 0.25, 0.5], [-0.15, 2.85, 0.], Paint::DarkWood),
        cuboid([0.14, 2.4, 0.32], [0.35, 1.5, 0.], Paint::Steel),
        cuboid([0.14, 0.4, 0.2], [0.35, 0.45, 0.], Paint::Worn),
        cuboid([0.25, 0.2, 1.], [0.35, 2.8, 0.], Paint::Worn),
        post(0.2, 0.7, [0.35, 3.25, 0.], Paint::Leather),
        sphere([0.32, 0.3, 0.32], [0.35, 3.65, 0.], Paint::Worn),
    ];
    made("sword stand", pieces)
        .first(&[Paint::RedWood, Paint::Steel, Paint::DarkWood])
        .see_through()
}

/// A birdcage on a stand: a wrought iron pole on a foot, a bronze cage of bars under a dome, and a
/// yellow bird on its perch.
fn birdcage() -> Made {
    let mut pieces = vec![
        post(0.18, 4.2, [0., 2.1, 0.], Paint::Iron),
        post(1.1, 0.18, [0., 0.09, 0.], Paint::Iron),
        post(0.5, 0.2, [0., 0.27, 0.], Paint::Worn),
        post(1.35, 0.14, [0., 4.25, 0.], Paint::Bronze),
        post(1.3, 0.12, [0., 5.6, 0.], Paint::Bronze),
        cone([1.3, 0.5, 1.3], [0., 5.9, 0.], Paint::Bronze),
        sphere([0.22, 0.22, 0.22], [0., 6.15, 0.], Paint::Worn),
        rod(0.1, 1., [0., 4.75, 0.], Paint::Worn, 90., 0.),
        sphere([0.32, 0.3, 0.42], [0., 4.98, 0.], Paint::Gold),
        cone([0.12, 0.15, 0.12], [0., 5.0, 0.26], Paint::Gourd).turned([0., 90., 0.]),
    ];
    for k in 0..8 {
        let a = k as f64 * 45. + 22.5;
        let (s, c) = a.to_radians().sin_cos();
        pieces.push(post(0.1, 1.4, [c * 0.6, 4.95, s * 0.6], Paint::Bronze));
    }
    made("birdcage", pieces)
        .first(&[Paint::Bronze, Paint::Iron, Paint::Gold])
        .see_through()
}

/// A bath: a tub of red wood staves bound with two broad worn iron hoops, full of water, a towel
/// over its rim.
fn bathtub() -> Made {
    let pieces = vec![
        post(4., 2.4, [0., 1.2, 0.], Paint::RedWood).wearing(Material::Grain, 1.5),
        post(3.5, 0.6, [0., 2.3, 0.], Paint::ClearWater).hole(),
        post(4.1, 0.35, [0., 0.5, 0.], Paint::Worn),
        post(4.1, 0.35, [0., 1.95, 0.], Paint::Worn),
        cuboid([1.2, 0.8, 0.15], [0., 2.1, 2.02], Paint::Cloth),
        cuboid([1.2, 0.1, 0.3], [0., 2.45, 1.95], Paint::Cloth),
    ];
    made("bathtub", pieces).first(&[Paint::RedWood, Paint::ClearWater, Paint::Worn])
}

/// A wash stand: a red wood top on dark legs over a shelf, a pale basin of water and a jug on it.
fn wash_stand() -> Made {
    let mut pieces =
        vec![cuboid([2.2, 0.3, 1.8], [0., 2.65, 0.], Paint::RedWood).wearing(Material::Planks, 1.5)];
    pieces.extend(legs([2.1, 1.7], 2.5, 0.3, 0., Paint::DarkWood));
    pieces.push(cuboid([1.8, 0.2, 1.4], [0., 0.6, 0.], Paint::RedWood));
    pieces.push(post(1.3, 0.35, [0., 2.95, 0.], Paint::Cloth).tapered(1.2));
    pieces.push(post(1.1, 0.2, [0., 3.1, 0.], Paint::ClearWater).hole());
    pieces.push(post(0.5, 0.9, [0.7, 3.25, 0.45], Paint::Cloth).tapered(0.75));
    pieces.push(post(0.4, 0.15, [0.7, 3.72, 0.45], Paint::Blue));
    pieces.push(cuboid([0.8, 0.15, 0.6], [0., 0.78, 0.], Paint::Cloth));
    made("wash stand", pieces)
        .first(&[Paint::RedWood, Paint::Cloth, Paint::DarkWood])
        .see_through()
}

/// A cast iron stove, its door at +z: a rusty firebox on short legs between worn iron plates, a
/// stovepipe at its back up through the roof.
fn iron_stove() -> Made {
    let mut pieces = vec![
        cuboid([2.5, 2.4, 2.1], [0., 1.8, 0.], Paint::Rusty),
        cuboid([2.65, 0.25, 2.3], [0., 3.1, 0.], Paint::Worn),
        cuboid([2.6, 0.22, 2.2], [0., 0.65, 0.], Paint::Worn),
        cuboid([1.3, 1.1, 0.12], [0., 1.75, 1.08], Paint::Worn),
        cuboid([1., 0.8, 0.1], [0., 1.75, 1.14], Paint::Rusty),
        cuboid([0.3, 0.14, 0.12], [0.35, 1.75, 1.22], Paint::Iron),
        post(0.65, 4.85, [0., 5.65, -0.5], Paint::Rusty),
        post(0.8, 0.25, [0., 3.35, -0.5], Paint::Worn),
        post(0.78, 0.2, [0., 6.0, -0.5], Paint::Worn),
    ];
    for p in legs([2.5, 2.1], 0.55, 0.3, 0.05, Paint::Rusty) {
        pieces.push(p);
    }
    made("iron stove", pieces).first(&[Paint::Rusty, Paint::Worn])
}

/// Soot, inside a hearth.
const SOOT: Paint = Paint::Fixed("#3a302a");

/// A small hearth opening to -z: dressed stone jambs round a sooty firebox, a pale hearth stone and
/// lintel, logs laid ready on its floor.
fn small_hearth() -> Made {
    let pieces = vec![
        cuboid([0.8, 3.1, 2.4], [-1.6, 2.05, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([0.8, 3.1, 2.4], [1.6, 2.05, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([2.4, 3.1, 0.6], [0., 2.05, 0.9], SOOT),
        cuboid([4., 0.5, 3.], [0., 0.25, -0.1], Paint::LightStone),
        cuboid([2.6, 0.55, 2.4], [0., 3.6, 0.], Paint::Stone),
        cuboid([4.2, 0.4, 2.6], [0., 4.1, 0.], Paint::LightStone),
        rod(0.4, 1.8, [0., 0.7, -0.2], Paint::Bark, 20., 0.),
        rod(0.35, 1.6, [0.1, 0.95, -0.3], Paint::Bark, -25., 0.),
        sphere([1.6, 0.25, 1.], [0., 0.52, -0.2], Paint::Ash),
    ];
    made("small hearth", pieces).first(&[Paint::Stone, Paint::LightStone])
}

/// A fireplace opening to -z: broad jambs and a lintel of dressed stone round a sooty firebox, a pale mantel
/// shelf and lintel, a chimney stepping in to its cap. A lit one burns logs on glowing coals; a
/// cold one has charred logs in ash.
fn fireplace(name: &str, lit: bool) -> Made {
    let mut pieces = vec![
        cuboid([1.4, 5., 2.4], [-2.4, 2.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([1.4, 5., 2.4], [2.4, 2.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([3.4, 1.6, 2.4], [0., 4.2, 0.], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([3.4, 3.4, 0.8], [0., 1.7, 0.8], SOOT),
        cuboid([6.8, 0.35, 2.8], [0., 5.15, 0.], Paint::LightStone),
        cuboid([3.9, 0.5, 0.3], [0., 3.65, -1.25], Paint::LightStone),
        cuboid([4.2, 3., 2.], [0., 6.8, -0.2], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([3.4, 5.25, 1.8], [0., 10.925, -0.3], Paint::Stone).wearing(Material::Blocks, 2.5),
        cuboid([3.8, 0.45, 2.2], [0., 13.78, -0.3], Paint::LightStone),
        cuboid([3.6, 0.2, 1.4], [0., 0.1, -0.6], Paint::LightStone),
    ];
    let wood = if lit { Paint::Bark } else { Paint::DarkWood };
    pieces.push(rod(0.42, 2.2, [0., 0.4, -0.4], wood, 25., 0.));
    pieces.push(rod(0.42, 2.2, [0., 0.4, -0.4], wood, -25., 0.));
    if lit {
        pieces.push(sphere([2.4, 0.4, 1.4], [0., 0.25, -0.4], Paint::Coals));
        pieces.push(sphere([1.6, 0.2, 0.9], [0., 0.42, -0.4], Paint::Glow));
        pieces.push(flame(
            [1.7, 1.56, 1.71],
            [0., 0.9, -0.4],
            "#c22a08",
            3,
            0.11,
            1.42,
            &OUTER,
        ));
        pieces.push(flame(
            [1.28, 1.85, 1.24],
            [0., 1.1, -0.4],
            "#ff8a1e",
            5,
            0.11,
            1.42,
            &MIDDLE,
        ));
        pieces.push(flame(
            [0.72, 1.9, 0.72],
            [0., 1.2, -0.4],
            "#ffc23a",
            4,
            0.11,
            1.42,
            &CORE,
        ));
    } else {
        pieces.push(sphere([2.6, 0.35, 1.5], [0., 0.2, -0.4], Paint::Ash));
    }
    let mut m = made(name, pieces).first(&[Paint::Stone, Paint::LightStone]);
    if lit {
        m = m.with(
            "light",
            json!({"color": "#ff9a40", "motion": "flicker", "radius": 30, "strength": 1.2, "at": [0, 1, -0.4]}),
        );
    }
    m
}

const OUTER: [&str; 7] = [
    "AAgFf6gEAcgFf8gDAfgEf-gDAbgDgAgDARgDgCgCANgDgEgCAIgDgGgCAA",
    "AAgBf6gGAcgBf8gFAfgBf-gFAbgBgAgEARgBgDgEANgBgFgEAIgBgHgEAA",
    "AAf9f6gGAcf-f8gFAff-f9gEAbf-f_gEARf_gBgEANf_gDgEAIf_gEgEAA",
    "AAf6f6gCAcf7f8gCAff7f-gBAbf8f_gBARf8gBgAANf8gDgAAIf8gFgAAA",
    "AAf7f6f8Acf8f8f8Aff9f-f8Abf9gAf9ARf-gBf9ANf-gDf9AIf-gFf9AA",
    "AAgCf6f6AcgCf8f7AfgBf_f7AbgBgBf8ARgBgDf8ANgBgFf8AIgBgIf8AA",
    "AAgGf6f9AcgFf8f9AfgEf-f9AbgDgAf9ARgDgCf9ANgDgEf9AIgDgFf9AA",
];
const MIDDLE: [&str; 5] = [
    "AAgEf4gBAagDf6gAAegDf9gAAagDf_gAAQgCgCgAAMgDgEgAAIgDgHf_AA",
    "AAgBf4gEAagBf7gDAegBf-gDAagAgAgDAQgAgDgCAMgAgGgDAIgAgJgDAA",
    "AAf8f4gBAaf9f7gBAef9f9gBAaf-gAgBAQf-gCgBAMf-gFgBAIf9gHgCAA",
    "AAf9f4f-Aaf-f7f-Aef-f9f-Aaf-gAf-AQf-gDf-AMf-gFf-AIf-gIf9AA",
    "AAgCf4f9AagCf7f9AegBf9f-AagBgAf-AQgBgDf-AMgCgGf-AIgCgIf-AA",
];
const CORE: [&str; 3] = [
    "AAgBf3gAAXgBf6gAAagBf9gAAWgBgAgAAOgBgDgAALgCgGgAAHgDgJgAAA",
    "AAf_f3gBAXf_f6gBAaf_f9gBAWf_gAgBAOf_gDgBALf_gHgBAHf-gKgBAA",
    "AAgAf3f_AXgAf6f_AagAf9f_AWgAgAf_AOgAgDf_ALgAgFf-AHgAgIf9AA",
];
