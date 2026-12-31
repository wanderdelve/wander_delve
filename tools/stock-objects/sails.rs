//! Sails for any ship: square courses and topsails on their yards, lateens, jibs, and yards with
//! their sails furled, rigged as ships were: square sails across the fore and main masts, a lateen
//! on the mizzen, a jib on the forestay.
//!
//! A ship's bow is +x, as a hull's is. A square sail hangs across the ship below its yard and
//! fills toward the bow; a lateen and a jib lie along the ship and fill toward +z. A sail's
//! origin is where it's fastened: a yard's middle at the mast, or a jib's tack at the bowsprit's
//! end, so it's placed on a ship at that height. Its cloth, its band and its spars are the first
//! three paints, so a ship can colour them.
//!
//! The cloth is bands of thin, flat tube, each swept across the sail through its curve.

use crate::kit::*;
use std::f64::consts::PI;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "sails";

/// The sail, its band and its spars: a placement's to change.
const CLOTH: Paint = Paint::Cloth;
const BAND: Paint = Paint::Patch;
const SPAR: Paint = Paint::DarkWood;
/// How thick the cloth is for its band's height.
const THIN: f64 = 0.03;
/// How many bands a square sail is, and which of them is the coloured one, counted from its
/// head. A triangle's are twice as many and half as deep, so its slanting edges step less.
const BANDS: usize = 8;
const BAND_AT: usize = 5;
/// How far ahead of the mast a square sail's yard hangs, feet.
const YARD_AHEAD: f64 = 1.2;

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    // Courses k = 1 to 3 for small to large ships; topsail k sets over course k. A course is
    // shallow for its width, so set on its mast its foot clears the heads of those on deck.
    all.extend(sails("square course", 3, |k| {
        let w = [24., 32., 40.][k - 1];
        square(w / 2., w / 2. * 1.06, [14., 18., 22.][k - 1], w * 0.1)
    }));
    all.extend(sails("square topsail", 3, |k| {
        let w = [24., 32., 40.][k - 1];
        square(w / 2. * 0.62, w / 2. * 0.94, [14., 18., 22.][k - 1], w * 0.08)
    }));
    all.extend(sails("lateen sail", 2, |k| lateen([30., 42.][k - 1])));
    all.extend(sails("jib", 2, |k| jib([18., 26.][k - 1])));
    all.extend(sails("furled yard", 3, |k| furled([24., 32., 40.][k - 1])));
    all
}

/// A set of `count` sails, each made by `make` from its number.
fn sails(name: &str, count: usize, make: impl Fn(usize) -> Vec<Piece>) -> Vec<Made> {
    set(NAME, name, count, |_, k| make(k))
        .into_iter()
        .map(|m| {
            m.first(&[CLOTH, BAND, SPAR])
                .walk_through()
                .see_through()
                .tagged(&["ship", "sail", "rigging"])
        })
        .collect()
}

/// A sail's cloth over `at(u, v)`, u across from 0 to 1 and v down from its head at 0 to its foot
/// at 1: bands across it, the coloured one in the band's paint, and a bolt rope round its edges.
/// `corners` are the u, v round its edge, in order.
fn cloth(at: &dyn Fn(f64, f64) -> [f64; 3], corners: &[[f64; 2]]) -> Vec<Piece> {
    let [mut plain, mut band] = [vec![], vec![]];
    let fine = if corners.len() == 3 { 2 } else { 1 };
    let n = BANDS * fine;
    for i in 0..n {
        let (v0, v1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let v = (v0 + v1) / 2.;
        let points = (0..=12)
            .map(|j| {
                let u = j as f64 / 12.;
                let [x0, y0, z0] = at(u, v0);
                let [x1, y1, z1] = at(u, v1);
                let half = ((x1 - x0).powi(2) + (y1 - y0).powi(2) + (z1 - z0).powi(2)).sqrt() / 2.;
                let [x, y, z] = at(u, v);
                [x, y, z, (half * 1.06).max(0.05)]
            })
            .collect();
        if i / fine == BAND_AT {
            &mut band
        } else {
            &mut plain
        }
        .push(tube(points));
    }
    let rope: Vec<Tube> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(&[u0, v0], &[u1, v1])| {
            tube(
                (0..=10)
                    .map(|j| {
                        let f = j as f64 / 10.;
                        let [x, y, z] = at(u0 + (u1 - u0) * f, v0 + (v1 - v0) * f);
                        [x, y, z, 0.1]
                    })
                    .collect(),
            )
        })
        .collect();
    vec![
        tubes(&plain, CLOTH, Section::plank(THIN)),
        tubes(&band, BAND, Section::plank(THIN)),
        tubes(&rope, Paint::Rope, Section::POLE),
    ]
}

/// How far a sail's cloth stands out from its edges at v down it and u across it: most in the
/// middle, the foot held a little out by its sheets.
fn belly(u: f64, v: f64) -> f64 {
    let across = 1. - 0.6 * (2. * u - 1.).powi(2);
    (4. * v * (1. - v) * 0.85 + 0.15 * v) * across
}

/// A square sail `high` ft deep below its yard, `top` ft out each side at its head and `foot` at
/// its foot, filling `deep` ft toward the bow, its yard along z and the sheets down from its
/// clews.
fn square(top: f64, foot: f64, high: f64, deep: f64) -> Vec<Piece> {
    let at = move |u: f64, v: f64| {
        let half = top + (foot - top) * v;
        let roach = high * 0.06 * (PI * u).sin() * v;
        [
            YARD_AHEAD + 0.3 + deep * belly(u, v),
            -0.6 - high * v + roach,
            (2. * u - 1.) * half,
        ]
    };
    let mut pieces = cloth(&at, &[[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
    pieces.push(yard(top * 2. + 3., [YARD_AHEAD, 0., 0.]));
    // Slings to the mast, lifts to the yard's arms, and the sheets down from the clews.
    let mut lines = vec![
        tube(vec![[YARD_AHEAD, 0.2, 0., 0.12], [0.2, 2.2, 0., 0.12]]),
        tube(vec![
            [YARD_AHEAD, 0.2, top + 1., 0.07],
            [0.3, high * 0.5, 0., 0.07],
        ]),
        tube(vec![
            [YARD_AHEAD, 0.2, -top - 1., 0.07],
            [0.3, high * 0.5, 0., 0.07],
        ]),
    ];
    for side in [-1., 1.] {
        let [x, y, z] = at(if side < 0. { 0. } else { 1. }, 1.);
        lines.push(tube(vec![[x, y, z, 0.08], [x - 6., y - 4., z * 0.9, 0.08]]));
    }
    let lines = tubes(&lines, Paint::Rope, Section::POLE);
    pieces.push(lines);
    pieces.push(reef_points(&at, 0.12, 9));
    pieces
}

/// A lateen sail on a yard `long` ft, its middle a third along from the fore end where it hangs
/// at the mast, rising aft: a triangle from the yard's ends down to its clew aft, filling toward
/// +z.
fn lateen(long: f64) -> Vec<Piece> {
    let rise = 28_f64.to_radians();
    let (s, c) = rise.sin_cos();
    let fore = [long * 0.38 * c, -long * 0.38 * s];
    let aft = [-long * 0.62 * c, long * 0.62 * s];
    let clew = [fore[0] - long * 0.72, fore[1] - long * 0.06];
    let side = 1.0;
    let at = move |u: f64, v: f64| {
        let top = [fore[0] + (aft[0] - fore[0]) * u, fore[1] + (aft[1] - fore[1]) * u];
        let [x, y] = [
            top[0] + (clew[0] - top[0]) * v,
            top[1] + (clew[1] - top[1]) * v - 0.4,
        ];
        let deep = long * 0.07 * belly(u, v) * (1. - v * 0.5);
        [x, y, side + deep]
    };
    let mut pieces = cloth(&at, &[[0., 0.], [1., 0.], [0.5, 1.]]);
    let mid = [(fore[0] + aft[0]) / 2., (fore[1] + aft[1]) / 2.];
    pieces.push(
        rod(0.7, long, [mid[0], mid[1], side - 0.4], SPAR, 0., -28.)
            .tapered(0.55)
            .wearing(Material::Grain, 3.),
    );
    let [cx, cy, cz] = at(0.5, 1.);
    pieces.push(tubes(
        &[
            tube(vec![[0., 0., side - 0.4, 0.12], [0.2, 1.8, 0., 0.12]]),
            tube(vec![[cx, cy, cz, 0.08], [cx - 4., cy - 3., cz, 0.08]]),
            tube(vec![
                [fore[0], fore[1], side - 0.4, 0.08],
                [fore[0] + 2., fore[1] - 4., side - 0.4, 0.08],
            ]),
        ],
        Paint::Rope,
        Section::POLE,
    ));
    pieces
}

/// A jib `high` ft up its stay: a triangle from its tack, at the origin, up and aft to its head on
/// the stay, and back to its clew aft, filling toward +z, the stay running on past its head.
fn jib(high: f64) -> Vec<Piece> {
    let head = [-high * 0.42, high];
    let clew = [-high * 0.7, high * 0.1];
    let at = move |u: f64, v: f64| {
        let luff = [head[0] * (1. - u), head[1] * (1. - u)];
        let [x, y] = [
            luff[0] + (clew[0] - luff[0]) * v,
            luff[1] + (clew[1] - luff[1]) * v,
        ];
        [x, y, high * 0.08 * belly(u, v) * (1. - v * 0.4)]
    };
    let mut pieces = cloth(&at, &[[0., 0.], [1., 0.], [0.5, 1.]]);
    let [cx, cy, cz] = at(0.5, 1.);
    pieces.push(tubes(
        &[
            tube(vec![[0., 0., 0., 0.1], [head[0] * 1.3, head[1] * 1.3, 0., 0.1]]),
            tube(vec![[cx, cy, cz, 0.08], [cx - 5., cy - 2., cz - 1.5, 0.08]]),
        ],
        Paint::Rope,
        Section::POLE,
    ));
    pieces
}

/// A yard `long` ft with its sail furled along it: the yard, the sail rolled up on top of it
/// and tied round with gaskets, the slings to the mast.
fn furled(long: f64) -> Vec<Piece> {
    let half = long / 2.;
    let roll = tube(
        (0..=16)
            .map(|i| {
                let f = i as f64 / 16.;
                let z = (2. * f - 1.) * (half - 0.5);
                let fat = 0.75 * (1. - (2. * f - 1.).powi(4) * 0.6) * (1. + 0.12 * (f * 23.).sin());
                [YARD_AHEAD + 0.15, 0.55 + fat * 0.4, z, fat]
            })
            .collect(),
    );
    let gaskets: Vec<Tube> = (1..((long / 4.) as usize))
        .map(|k| {
            let z = -half + k as f64 * 4.;
            let r = 0.85 * (1. - (z / half).powi(4) * 0.6);
            tube(
                (0..=8)
                    .map(|i| {
                        let a = i as f64 / 8. * 2. * PI;
                        [YARD_AHEAD + 0.15 + a.cos() * r, 0.5 + a.sin() * r, z, 0.07]
                    })
                    .collect(),
            )
        })
        .collect();
    vec![
        tubes(&[roll], CLOTH, Section::POLE),
        tubes(&gaskets, Paint::Rope, Section::POLE),
        yard(long + 3., [YARD_AHEAD, 0., 0.]),
        tubes(
            &[tube(vec![[YARD_AHEAD, 0.2, 0., 0.12], [0.2, 2.2, 0., 0.12]])],
            Paint::Rope,
            Section::POLE,
        ),
    ]
}

/// A yard `long` ft along z, its middle at `at`, thinning to its arms.
fn yard(long: f64, at: [f64; 3]) -> Piece {
    rod(0.8, long, at, SPAR, 90., 0.).wearing(Material::Grain, 3.)
}

/// A row of short reef points across a sail `v` down it, `n` of them.
fn reef_points(at: &dyn Fn(f64, f64) -> [f64; 3], v: f64, n: usize) -> Piece {
    let points: Vec<Tube> = (1..n)
        .map(|i| {
            let u = i as f64 / n as f64;
            let [x, y, z] = at(u, v);
            tube(vec![[x + 0.1, y, z, 0.05], [x + 0.25, y - 0.6, z, 0.04]])
        })
        .collect();
    tubes(&points, Paint::Rope, Section::POLE)
}
