//! What dresses an arcane library, an academy or a mage's tower: tall double-sided stacks crammed
//! with books, books and candles hanging lit in the air, a reading stand, a cart of books, a star
//! globe, racks of scrolls on a wall and standing free, a brass lamp holding a floating crystal,
//! lecture hall desks that run in rows, a shelf of specimen jars, a great tome chained shut, an
//! orrery and a slumped heap of books.
//!
//! The wood is red and honey, the books' spines in many leathers and cloths, the instruments brass
//! and gold, the magic a violet glow. Whatever floats hangs still in the air.

use crate::kit::*;
use serde_json::{Value, json};
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "library";

/// The violet of arcane light.
const ARCANE: Paint = Paint::Shining("#9060d8", 60);
/// A crystal's pale heart.
const LILAC: Paint = Paint::Shining("#e8d8ff", 70);
/// Pages glowing faintly.
const PAGES: Paint = Paint::Shining("#efe4ff", 30);
/// Drifting arcane motes.
const MOTE: Paint = Paint::Fixed("#c8a8ff");
/// Amber liquid in a specimen jar.
const AMBER: Paint = Paint::Fixed("#c89a3a");
/// A candle's flame.
const CANDLE_FIRE: &str = "#ffc23a";

/// Book spines and covers, in many leathers and cloths.
const SPINES: [Paint; 6] = [
    Paint::Red,
    Paint::Blue,
    Paint::Moss,
    Paint::Plum,
    Paint::Leather,
    Paint::Teal,
];

/// How thick each spine colour's standing books are for their depth, so the colours differ in
/// thickness too.
const STAND_ASPECT: [f64; 6] = [0.45, 0.6, 0.5, 0.72, 0.55, 0.4];

/// How wide a lying book is for its thickness.
const LYING_ASPECT: f64 = 2.8;

pub fn build() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "library stacks", 2, library_stacks) {
        all.push(m.first(&[Paint::RedWood, Paint::DarkWood, Paint::Wood]).tagged(&[
            "bookcase",
            "books",
            "library",
            "furniture",
        ]));
    }
    for (k, m) in set(NAME, "floating books", 3, floating_books)
        .into_iter()
        .enumerate()
    {
        all.push(
            m.first(&[Paint::Plum, Paint::Blue, Paint::Leather])
                .with(
                    "light",
                    glow_light(12. + 4. * k as f64, 0.6, [0., 6., 0.], "steady"),
                )
                .walk_through()
                .see_through()
                .tagged(&["books", "library", "arcane", "floating", "light"]),
        );
    }
    all.push(
        reading_stand()
            .first(&[Paint::RedWood, Paint::Leather, Paint::DarkWood])
            .with("light", candle_light(18., 0.9, [0.3, 4.4, 1.7]))
            .tagged(&["lectern", "books", "library", "candle", "light"]),
    );
    all.push(
        book_cart()
            .first(&[Paint::RedWood, Paint::DarkWood, Paint::Worn])
            .tagged(&["cart", "books", "library", "furniture"]),
    );
    all.push(
        star_globe()
            .first(&[Paint::Blue, Paint::Bronze, Paint::RedWood])
            .tagged(&["globe", "instrument", "library", "astronomy"]),
    );
    all.push(
        wall_scroll_rack()
            .first(&[Paint::RedWood, Paint::DarkWood, Paint::Cloth])
            .tagged(&["scrolls", "rack", "library", "wall", "built-in"]),
    );
    all.push(
        standing_scroll_rack()
            .first(&[Paint::RedWood, Paint::DarkWood, Paint::Cloth])
            .tagged(&["scrolls", "rack", "library", "furniture"]),
    );
    all.push(
        arcane_lamp()
            .first(&[Paint::Bronze, Paint::Gold, Paint::Stone])
            .with("light", glow_light(28., 1.3, [0., 7.4, 0.], "pulse"))
            .tagged(&["lamp", "crystal", "library", "arcane", "light"]),
    );
    all.push(
        classroom_desks()
            .first(&[Paint::Wood, Paint::RedWood, Paint::DarkWood])
            .repeating([DESK_FT, 0., 0.])
            .tagged(&["desk", "bench", "library", "academy", "furniture"]),
    );
    all.push(
        specimen_shelf()
            .first(&[Paint::RedWood, Paint::Brew, Paint::Glass])
            .tagged(&["shelf", "jars", "specimens", "library", "alchemy"]),
    );
    all.push(
        chained_tome()
            .first(&[Paint::Plum, Paint::Stone, Paint::Worn])
            .with("light", glow_light(14., 0.7, [0., 4.2, 0.], "pulse"))
            .tagged(&["book", "lectern", "chains", "library", "arcane", "light"]),
    );
    all.push(
        orrery()
            .first(&[Paint::Bronze, Paint::Gold, Paint::RedWood])
            .tagged(&["orrery", "instrument", "library", "astronomy"]),
    );
    all.push(
        book_heap()
            .first(&[Paint::Red, Paint::Blue, Paint::Leather])
            .low_blocking()
            .tagged(&["books", "heap", "library", "clutter"]),
    );
    all.push(
        floating_candles()
            .first(&[Paint::Cloth])
            .with("light", candle_light(32., 1.2, [0., 8.6, 0.]))
            .walk_through()
            .see_through()
            .tagged(&["candles", "library", "arcane", "floating", "light"]),
    );
    all.extend(small());
    all
}

fn glow_light(radius: f64, strength: f64, at: [f64; 3], motion: &str) -> Value {
    json!({"color": "#a880ff", "motion": motion, "radius": radius, "strength": strength, "at": at})
}

fn candle_light(radius: f64, strength: f64, at: [f64; 3]) -> Value {
    json!({"color": "#ffad5c", "motion": "flicker", "radius": radius, "strength": strength, "at": at})
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// Where `v` goes when turned `[yaw, pitch, roll]` degrees, as a piece's turn turns it: roll about
/// z, then pitch about x, then yaw about up.
fn turned_by([x, y, z]: [f64; 3], [yaw, pitch, roll]: [f64; 3]) -> [f64; 3] {
    let (s, c) = roll.to_radians().sin_cos();
    let [x, y] = [x * c - y * s, x * s + y * c];
    let (s, c) = pitch.to_radians().sin_cos();
    let [y, z] = [y * c - z * s, y * s + z * c];
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, y, -x * s + z * c]
}

/// `local`, turned by `turn`, from `at`.
fn from(at: [f64; 3], local: [f64; 3], turn: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = turned_by(local, turn);
    [at[0] + x, at[1] + y, at[2] + z]
}

/// A ring lying flat, `r` round and `t` thick.
fn ring([x, y, z]: [f64; 3], r: f64, t: f64) -> Tube {
    tube(
        (0..=24)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 24.).sin_cos();
                [x + c * r, y, z + s * r, t]
            })
            .collect(),
    )
}

/// The stock flames of candles, a tongue at each wick in `wicks`.
fn candle_flames(wicks: &[[f64; 3]]) -> Piece {
    let tongues: Vec<Tube> = wicks
        .iter()
        .enumerate()
        .map(|(i, &[x, y, z])| {
            tube(vec![
                [x, y, z, 0.08],
                [x, y + 0.14, z, 0.08],
                [x + wob(i as f64) * 0.03, y + 0.42, z, 0.02],
            ])
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&tongues, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(CANDLE_FIRE))
        .with("surface", json!("flame"))
        .with("ramp", json!(3))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": 0.03}))
        .with("speed", json!(1.6))
        .with("tubes", json!(packed))
}

/// Arcane motes drifting slowly through a box `size` at `at`.
fn motes(size: [f64; 3], at: [f64; 3], count: u32, motion: &str) -> Piece {
    Piece::new("cloud", size, at, MOTE)
        .with("puff", json!("mote"))
        .with("count", json!(count))
        .with("cycle", json!(8.0))
        .with("motion", json!(motion))
        .with("sizes", json!([0.16, 0.07]))
        .with("opacity", json!(0.8))
        .with("glow", json!(1.0))
}

/// Tube sets of books, one a spine colour, standing in `standing` and lying in `lying`.
struct Books {
    standing: Vec<Vec<Tube>>,
    lying: Vec<Vec<Tube>>,
}

impl Books {
    fn new() -> Books {
        Books {
            standing: vec![vec![]; SPINES.len()],
            lying: vec![vec![]; SPINES.len()],
        }
    }

    /// Its tube sets as pieces: standing books with each colour's own thickness, lying ones flat.
    fn pieces(self) -> Vec<Piece> {
        let mut out = vec![];
        for (k, all) in self.standing.iter().enumerate() {
            if !all.is_empty() {
                out.push(tubes(all, SPINES[k], Section::plank(STAND_ASPECT[k])));
            }
        }
        for (k, all) in self.lying.iter().enumerate() {
            if !all.is_empty() {
                out.push(tubes(all, SPINES[k], Section::plank(LYING_ASPECT)));
            }
        }
        out
    }
}

/// A shelf's row of books facing `side` (-1 or 1 along x), from z0 to z1 on a shelf at `floor`
/// with `room` under the next: books of many spines standing close, a few gaps, one leaning, a
/// short stack lying flat now and then.
fn shelf_row(
    s: &mut Steady,
    books: &mut Books,
    side: f64,
    front: f64,
    floor: f64,
    room: f64,
    [z0, z1]: [f64; 2],
) {
    let mut z = z0 + s.next(0., 0.1);
    while z < z1 - 0.35 {
        let roll = s.next(0., 1.);
        if roll < 0.05 {
            z += s.next(0.3, 0.6);
            continue;
        }
        if roll < 0.12 && z + 1.3 < z1 {
            let n = 2 + s.next(0., 2.99) as usize;
            let mut y = floor;
            for _ in 0..n {
                let t = s.next(0.13, 0.18);
                let c = s.next(0., 5.999) as usize;
                let x = side * (front - t * LYING_ASPECT - s.next(0., 0.08));
                books.lying[c].push(tube(vec![[x, y + t, z + 0.05, t], [x, y + t, z + 1.15, t]]));
                y += 2. * t + 0.01;
            }
            z += 1.3;
            continue;
        }
        let c = s.next(0., 5.999) as usize;
        let r = s.next(0.36, 0.46);
        let half = r * STAND_ASPECT[c];
        let tall = room * s.next(0.62, 0.85);
        let x = side * (front - r - s.next(0., 0.06));
        let lean = if roll > 0.96 { s.next(0.25, 0.4) } else { 0. };
        let zc = z + half;
        books.standing[c].push(tube(vec![[x, floor, zc, r], [x, floor + tall, zc + lean, r]]));
        z += 2. * half + 0.02 + lean;
    }
}

/// How tall the stacks stand, to the top of the cornice.
const STACKS_FT: f64 = 12.;

/// A tall double-sided bookcase crammed with books: a dark plinth and cornice, red wood ends, six
/// rows of honey shelves a side. The first has a rolling ladder against one face on an iron rail;
/// the second a gallery rail round its top.
fn library_stacks(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (half_w, front) = (3.55, 1.42);
    let base = 0.6;
    let room = (STACKS_FT - 0.5 - base) / 6.;
    let mut pieces = vec![
        cuboid([3.4, base, 8.6], [0., base / 2., 0.], Paint::DarkWood),
        cuboid([3.0, 10.9, 0.45], [0., base + 5.45, -3.78], Paint::RedWood).wearing(Material::Grain, 3.),
        cuboid([3.0, 10.9, 0.45], [0., base + 5.45, 3.78], Paint::RedWood).wearing(Material::Grain, 3.),
        cuboid([0.2, 10.9, 7.2], [0., base + 5.45, 0.], Paint::DarkWood),
        cuboid([3.7, 0.5, 9.1], [0., STACKS_FT - 0.25, 0.], Paint::DarkWood),
        cuboid([3.2, 0.3, 7.8], [0., STACKS_FT - 0.65, 0.], Paint::LightWood),
    ];
    let shelves: Vec<Tube> = (1..6)
        .map(|i| {
            let y = base + room * i as f64;
            tube(vec![[0., y, -half_w - 0.05, 0.1], [0., y, half_w + 0.05, 0.1]])
        })
        .collect();
    pieces.push(tubes(&shelves, Paint::Wood, Section::plank(14.)));
    let mut books = Books::new();
    for side in [-1., 1.] {
        for row in 0..6 {
            let floor = base + room * row as f64 + if row == 0 { 0. } else { 0.1 };
            let up = if row == 5 { room - 0.4 } else { room - 0.1 };
            shelf_row(s, &mut books, side, front, floor, up, [-half_w, half_w]);
        }
    }
    pieces.extend(books.pieces());
    if k == 1 {
        // A rolling ladder against the -x face, hooked over an iron rail under the cornice.
        let (foot, top) = (-4.4, -1.95);
        let rails: Vec<Tube> = [-0.75, 0.75]
            .iter()
            .map(|&z| {
                tube(vec![
                    [foot, 0.4, z + 1.2, 0.14],
                    [top, STACKS_FT - 0.9, z + 1.2, 0.14],
                ])
            })
            .collect();
        let mut rungs = vec![];
        for i in 1..11 {
            let f = i as f64 / 11.;
            let x = foot + (top - foot) * f;
            let y = 0.4 + (STACKS_FT - 1.3) * f;
            rungs.push(tube(vec![[x, y, 0.45, 0.09], [x, y, 1.95, 0.09]]));
        }
        pieces.push(tubes(&rails, Paint::LightWood, Section::plank(1.6)));
        pieces.push(tubes(&rungs, Paint::Wood, Section::POLE));
        pieces.push(tubes(
            &[tube(vec![
                [-1.8, STACKS_FT - 0.8, -half_w, 0.08],
                [-1.8, STACKS_FT - 0.8, half_w, 0.08],
            ])],
            Paint::Worn,
            Section::POLE,
        ));
        for z in [0.45, 1.95] {
            pieces.push(wheel(0.45, 0.16, [foot + 0.1, 0.23, z], Paint::Worn));
        }
    } else {
        // A gallery rail round the top: corner posts, turned balusters and a handrail.
        let (rx, rz) = (1.65, 4.35);
        let top = STACKS_FT + 2.8;
        let mut balusters = vec![];
        let corners: [[f64; 2]; 4] = [[-rx, -rz], [rx, -rz], [rx, rz], [-rx, rz]];
        for i in 0..4 {
            let [a, b] = [corners[i], corners[(i + 1) % 4]];
            let long = (b[0] - a[0]).hypot(b[1] - a[1]);
            let n = (long / 0.9).round() as usize;
            for j in 1..n {
                let f = j as f64 / n as f64;
                let [x, z] = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                balusters.push(tube(vec![
                    [x, STACKS_FT, z, 0.1],
                    [x, STACKS_FT + 0.5, z, 0.14],
                    [x, top - 0.6, z, 0.08],
                    [x, top - 0.1, z, 0.1],
                ]));
            }
        }
        pieces.push(tubes(&balusters, Paint::LightWood, Section::POLE));
        let posts: Vec<Tube> = corners
            .iter()
            .map(|&[x, z]| tube(vec![[x, STACKS_FT, z, 0.2], [x, top + 0.3, z, 0.2]]))
            .collect();
        pieces.push(tubes(&posts, Paint::DarkWood, Section::plank(1.)));
        let mut rail: Vec<[f64; 4]> = corners.iter().map(|&[x, z]| [x, top, z, 0.13]).collect();
        rail.push(rail[0]);
        pieces.push(tubes(&[tube(rail)], Paint::RedWood, Section::plank(1.5)));
    }
    pieces
}

/// The floating books: how many in each set.
const FLOATING: [usize; 3] = [3, 5, 8];

/// Books hanging still in the air 4 to 8 ft up, some open with their pages glowing faintly,
/// some shut and tilted as if caught mid-flight, a few motes drifting among them.
fn floating_books(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = FLOATING[k - 1];
    let spread = [2., 3.2, 4.6][k - 1];
    let mut pieces = vec![];
    for i in 0..n {
        let a = i as f64 / n as f64 * 360. + s.next(-20., 20.);
        let r = if i == 0 && n > 3 {
            0.3
        } else {
            spread * s.next(0.5, 1.)
        };
        let [x, z] = round(r, a);
        let y = 4. + 4. * (i as f64 + s.next(0., 1.)) / n as f64;
        let at = [x, y.min(8.), z];
        let cover = SPINES[(i + k) % SPINES.len()];
        let open = i % 3 != 2;
        let size = s.next(0.85, 1.2);
        if open {
            let turn = [s.next(0., 360.), s.next(-18., 18.), s.next(-18., 18.)];
            pieces.push(cuboid([1.9 * size, 0.1, 1.3 * size], at, cover).turned(turn));
            pieces.push(
                cuboid(
                    [1.75 * size, 0.14, 1.18 * size],
                    from(at, [0., 0.1, 0.], turn),
                    PAGES,
                )
                .turned(turn),
            );
            pieces.push(
                cuboid(
                    [0.12, 0.1, 1.2 * size],
                    from(at, [0., 0.2, 0.], turn),
                    Paint::Stitching,
                )
                .turned(turn),
            );
        } else {
            let turn = [s.next(0., 360.), s.next(-40., 40.), s.next(-35., 35.)];
            pieces.push(cuboid([0.95 * size, 0.24, 1.3 * size], at, cover).turned(turn));
            pieces.push(
                cuboid(
                    [0.9 * size, 0.16, 1.2 * size],
                    from(at, [0.06, 0., 0.], turn),
                    PAGES,
                )
                .turned(turn),
            );
        }
    }
    pieces.push(motes(
        [spread * 2. + 2., 5., spread * 2. + 2.],
        [0., 6., 0.],
        6 + n as u32 * 2,
        "wander",
    ));
    pieces
}

/// A reading stand: a slanted red wood desk on a turned post over a stepped foot, a lip at its
/// low edge, an open book on it, and a candle on a brass arm at its side.
fn reading_stand() -> Made {
    let slope = [0., 0., 22.];
    let top = [0., 3.75, 0.];
    let mut pieces = vec![
        post(2.2, 0.3, [0., 0.15, 0.], Paint::DarkWood),
        post(1.5, 0.35, [0., 0.47, 0.], Paint::RedWood).tapered(0.7),
        post(0.45, 2.8, [0., 2.0, 0.], Paint::RedWood).wearing(Material::Grain, 2.),
        sphere([0.75, 0.5, 0.75], [0., 1.3, 0.], Paint::DarkWood),
        sphere([0.65, 0.4, 0.65], [0., 2.8, 0.], Paint::DarkWood),
        cuboid([0.9, 0.35, 0.9], [0., 3.45, 0.], Paint::DarkWood),
        cuboid([2.1, 0.22, 2.5], top, Paint::RedWood).turned(slope),
        cuboid(
            [0.18, 0.28, 2.5],
            from(top, [-1.0, 0.2, 0.], slope),
            Paint::DarkWood,
        )
        .turned(slope),
        cuboid(
            [1.5, 0.1, 2.0],
            from(top, [0.05, 0.16, 0.], slope),
            Paint::Leather,
        )
        .turned(slope),
        cuboid(
            [1.4, 0.12, 0.92],
            from(top, [0.05, 0.25, -0.48], slope),
            Paint::Cloth,
        )
        .turned([0., 4., 22.]),
        cuboid(
            [1.4, 0.12, 0.92],
            from(top, [0.05, 0.25, 0.48], slope),
            Paint::Cloth,
        )
        .turned([0., -4., 22.]),
        cuboid([0.1, 0.8, 0.12], from(top, [-0.6, -0.2, 0.15], slope), Paint::Red),
    ];
    for z in [-0.55, -0.3, 0.3, 0.55] {
        pieces.push(cuboid([0.9, 0.1, 0.12], from(top, [0.1, 0.32, z], slope), Paint::Ash).turned(slope));
    }
    // The candle's arm, dish and candle at the +z side.
    pieces.push(tubes(
        &[tube(vec![
            [0., 3.1, 0.2, 0.07],
            [0.1, 3.2, 0.9, 0.07],
            [0.3, 3.6, 1.5, 0.07],
            [0.3, 3.75, 1.7, 0.07],
        ])],
        Paint::Bronze,
        Section::POLE,
    ));
    pieces.push(post(0.6, 0.12, [0.3, 3.8, 1.7], Paint::Bronze));
    pieces.push(post(0.24, 0.55, [0.3, 4.12, 1.7], Paint::Cloth));
    pieces.push(post(0.1, 0.12, [0.3, 4.44, 1.7], Paint::Char));
    pieces.push(candle_flames(&[[0.3, 4.44, 1.7]]));
    made("reading stand", pieces)
}

/// A book cart: a red wood cart of two shelves on four small iron-tyred wheels, dark corner posts,
/// honey end boards and an iron push handle, books standing in two rows on top and lying in
/// stacks below.
fn book_cart() -> Made {
    let mut s = Steady::named("library/book cart");
    let mut pieces = vec![
        cuboid([3.6, 0.25, 1.8], [0., 2.3, 0.], Paint::RedWood),
        cuboid([3.4, 0.25, 1.6], [0., 0.95, 0.], Paint::RedWood),
        cuboid([3.3, 0.5, 0.15], [0., 1.3, -0.75], Paint::RedWood),
    ];
    let posts: Vec<Tube> = [[-1.7, -0.8], [1.7, -0.8], [1.7, 0.8], [-1.7, 0.8]]
        .iter()
        .map(|&[x, z]| tube(vec![[x, 0.6, z, 0.13], [x, 2.6, z, 0.13]]))
        .collect();
    pieces.push(tubes(&posts, Paint::DarkWood, Section::plank(1.)));
    for x in [-1.72, 1.72] {
        pieces.push(cuboid([0.2, 0.9, 1.8], [x, 2.85, 0.], Paint::LightWood));
    }
    pieces.push(tubes(
        &[tube(vec![
            [1.8, 2.6, -0.7, 0.07],
            [2.3, 3.1, -0.7, 0.07],
            [2.4, 3.3, -0.4, 0.07],
            [2.4, 3.3, 0.4, 0.07],
            [2.3, 3.1, 0.7, 0.07],
            [1.8, 2.6, 0.7, 0.07],
        ])],
        Paint::Worn,
        Section::POLE,
    ));
    for [x, z] in [[-1.3, -0.95], [1.3, -0.95], [-1.3, 0.95], [1.3, 0.95]] {
        pieces.push(wheel(0.8, 0.2, [x, 0.4, z], Paint::Worn));
    }
    // Books standing on top, their spines out along z, a row each side.
    let colours = [0, 1, 4];
    let mut standing: Vec<Vec<Tube>> = vec![vec![]; 3];
    for side in [-1., 1.] {
        let mut x = -1.55;
        while x < 1.35 {
            let c = s.next(0., 2.999) as usize;
            let r = s.next(0.12, 0.19);
            let tall = s.next(0.75, 1.15);
            let z = side * (0.42 + s.next(-0.04, 0.04));
            let lean = if x > 1.0 { 0.25 } else { 0. };
            standing[c].push(tube(vec![[x + r, 2.43, z, r], [x + r + lean, 2.43 + tall, z, r]]));
            x += 2. * r + 0.02 + lean;
        }
    }
    for (c, all) in colours.iter().zip(&standing).filter(|(_, all)| !all.is_empty()) {
        pieces.push(tubes(all, SPINES[*c], Section::plank(2.3)));
    }
    // Books lying in stacks on the lower shelf, along x.
    let mut lying: Vec<Vec<Tube>> = vec![vec![]; 2];
    for x in [-1.0, 0.35] {
        let mut y = 1.08;
        for i in 0..(3 + s.next(0., 2.) as usize) {
            let t = s.next(0.12, 0.16);
            let dx = s.next(-0.12, 0.12);
            lying[i % 2].push(tube(vec![
                [x + dx - 0.6, y + t, 0., t],
                [x + dx + 0.6, y + t, 0., t],
            ]));
            y += 2. * t + 0.01;
        }
    }
    pieces.push(tubes(&lying[0], Paint::Plum, Section::plank(3.)));
    pieces.push(tubes(&lying[1], Paint::Moss, Section::plank(3.)));
    made("book cart", pieces)
}

/// A star globe: a great blue celestial sphere marked with gold stars and constellations, on a
/// tilted brass axis in a brass meridian ring, set in a broad horizon ring on four curved red
/// wood legs over a stepped foot.
fn star_globe() -> Made {
    let mut s = Steady::named("library/star globe");
    let c = [0., 4.2, 0.];
    let r = 1.7;
    let tilt = 23_f64;
    let mut pieces = vec![sphere([2. * r, 2. * r, 2. * r], c, Paint::Blue)];
    let meridian: Vec<[f64; 4]> = (0..=24)
        .map(|i| {
            let a = i as f64 * TAU / 24.;
            let [x, y] = [a.cos() * (r + 0.18), a.sin() * (r + 0.18)];
            [x, c[1] + y, 0., 0.08]
        })
        .collect();
    pieces.push(tubes(&[tube(meridian)], Paint::Bronze, Section::POLE));
    pieces.push(post(0.14, 2. * r + 0.7, c, Paint::Bronze).turned([0., 0., tilt]));
    let pole = from(c, [0., r + 0.35, 0.], [0., 0., tilt]);
    pieces.push(sphere([0.3, 0.3, 0.3], pole, Paint::Gold));
    pieces.push(tubes(
        &[ring([0., c[1], 0.], r + 0.45, 0.1)],
        Paint::Bronze,
        Section::plank(3.),
    ));
    let legs: Vec<Tube> = (0..4)
        .map(|i| {
            let a = 45. + i as f64 * 90.;
            let p = |rr: f64, y: f64| {
                let [x, z] = round(rr, a);
                [x, y, z, 0.17]
            };
            tube(vec![p(1.1, 0.6), p(1.8, 1.6), p(2.2, 2.9), p(2.15, c[1] - 0.1)])
        })
        .collect();
    pieces.push(tubes(&legs, Paint::RedWood, Section::POLE));
    pieces.push(post(3.2, 0.3, [0., 0.15, 0.], Paint::DarkWood));
    pieces.push(post(2.4, 0.35, [0., 0.47, 0.], Paint::RedWood).tapered(0.75));
    pieces.push(post(0.4, 1.8, [0., 1.4, 0.], Paint::RedWood));
    pieces.push(post(0.8, 0.3, [0., 2.3, 0.], Paint::Bronze).tapered(1.4));
    // Stars, studs of gold on the sphere, some joined by lines into constellations.
    let on = |lat: f64, lon: f64, out: f64| {
        let (la, lo) = (lat.to_radians(), lon.to_radians());
        [
            c[0] + (r + out) * la.cos() * lo.cos(),
            c[1] + (r + out) * la.sin(),
            c[2] + (r + out) * la.cos() * lo.sin(),
        ]
    };
    let mut stars = vec![];
    for _ in 0..22 {
        let (lat, lon) = (s.next(-70., 75.), s.next(0., 360.));
        let [a, b] = [on(lat, lon, -0.04), on(lat, lon, 0.07)];
        let w = s.next(0.06, 0.1);
        stars.push(tube(vec![[a[0], a[1], a[2], w], [b[0], b[1], b[2], w]]));
    }
    for k in 0..4 {
        let (mut lat, mut lon) = (s.next(-40., 50.), k as f64 * 90. + s.next(-30., 30.));
        let mut line = vec![];
        for _ in 0..4 {
            let [x, y, z] = on(lat, lon, 0.02);
            line.push([x, y, z, 0.05]);
            let [a, b] = [on(lat, lon, -0.04), on(lat, lon, 0.1)];
            stars.push(tube(vec![[a[0], a[1], a[2], 0.11], [b[0], b[1], b[2], 0.11]]));
            lat += s.next(-14., 14.);
            lon += s.next(10., 20.);
        }
        // Fill each line in along the sphere, so it hugs it.
        let mut hugging = vec![];
        for pair in line.windows(2) {
            for j in 0..4 {
                let f = j as f64 / 4.;
                let p: [f64; 3] = std::array::from_fn(|q| pair[0][q] + (pair[1][q] - pair[0][q]) * f - c[q]);
                let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                let out = (r + 0.02) / n;
                hugging.push([c[0] + p[0] * out, c[1] + p[1] * out, c[2] + p[2] * out, 0.05]);
            }
        }
        hugging.push(*line.last().unwrap());
        stars.push(tube(hugging));
    }
    pieces.push(tubes(&stars, Paint::Gold, Section::POLE));
    made("star globe", pieces)
}

/// The scroll rack on a wall: how wide and tall it is, and how high it hangs.
const RACK_W: f64 = 5.;
const RACK_H: f64 = 4.2;
const RACK_FOOT: f64 = 2.;

/// A scroll rack on a wall (at x = 0, out along +x): a red wood frame on a dark back board, a
/// lattice of diamond cubbies across it, each full of rolled scrolls poking out, their roller
/// ends dark.
fn wall_scroll_rack() -> Made {
    let mut s = Steady::named("library/scroll rack 1");
    let depth = 1.5;
    let (y0, y1) = (RACK_FOOT, RACK_FOOT + RACK_H);
    let (z0, z1) = (-RACK_W / 2., RACK_W / 2.);
    let mid = (y0 + y1) / 2.;
    let mut pieces = vec![
        cuboid(
            [0.25, RACK_H + 0.5, RACK_W + 0.5],
            [0.125, mid, 0.],
            Paint::DarkWood,
        ),
        cuboid(
            [depth, 0.25, RACK_W + 0.5],
            [depth / 2., y0 - 0.125, 0.],
            Paint::RedWood,
        ),
        cuboid(
            [depth + 0.2, 0.3, RACK_W + 0.7],
            [depth / 2. + 0.1, y1 + 0.15, 0.],
            Paint::RedWood,
        ),
        cuboid(
            [depth, RACK_H, 0.25],
            [depth / 2., mid, z0 - 0.125],
            Paint::RedWood,
        ),
        cuboid(
            [depth, RACK_H, 0.25],
            [depth / 2., mid, z1 + 0.125],
            Paint::RedWood,
        ),
    ];
    // Slats at ±45°, clipped to the frame: y = z + c and y = -z + c.
    let cell = 1.2;
    let x = 0.25 + (depth - 0.25) / 2.;
    let mut slats = vec![];
    for sign in [1., -1.] {
        let lo = y0 - z1.max(-z0);
        let hi = y1 + z1.max(-z0);
        let mut c = lo + (mid - lo) % cell;
        while c < hi {
            // Where the line y = sign * z + c lies in the frame.
            let (za, zb) = if sign > 0. {
                (y0 - c, y1 - c)
            } else {
                (c - y1, c - y0)
            };
            let (a, b) = (za.max(z0), zb.min(z1));
            if b - a > 0.2 {
                slats.push(tube(vec![[x, sign * a + c, a, 0.06], [x, sign * b + c, b, 0.06]]));
            }
            c += cell;
        }
    }
    pieces.push(tubes(
        &slats,
        Paint::RedWood,
        Section::plank((depth - 0.25) / 2. / 0.06),
    ));
    // Scrolls in each whole diamond, one to three, their rollers' ends.
    let mut new = vec![];
    let mut old = vec![];
    let mut ends = vec![];
    let start = (mid - y0) % cell;
    let mut cy = y0 + start;
    while cy < y1 {
        for j in -4..=4 {
            let cz = j as f64 * cell / 2.;
            let row = ((cy - mid) / (cell / 2.)).round() as i64;
            if (row + j as i64).rem_euclid(2) != 1 {
                continue;
            }
            let d = cell / 2.;
            if cy - d < y0 - 0.01 || cy + d > y1 + 0.01 || cz - d < z0 - 0.01 || cz + d > z1 + 0.01 {
                continue;
            }
            let n = 1 + s.next(0., 2.99) as usize;
            let spots: &[[f64; 2]] = match n {
                1 => &[[0., 0.]],
                2 => &[[-0.12, -0.1], [0.12, 0.08]],
                _ => &[[-0.15, -0.1], [0.15, -0.1], [0., 0.15]],
            };
            for (i, &[dz, dy]) in spots.iter().enumerate() {
                let r = if n == 1 { 0.2 } else { 0.13 };
                let out = depth + s.next(0.05, 0.3);
                let (py, pz) = (cy + dy, cz + dz);
                let scroll = tube(vec![[0.3, py, pz, r], [out, py, pz, r]]);
                if (i + n).is_multiple_of(3) {
                    old.push(scroll);
                } else {
                    new.push(scroll);
                }
                ends.push(tube(vec![[out - 0.05, py, pz, 0.07], [out + 0.12, py, pz, 0.07]]));
            }
        }
        cy += cell / 2.;
    }
    pieces.push(tubes(&new, Paint::Cloth, Section::POLE));
    pieces.push(tubes(&old, Paint::Canvas, Section::POLE));
    pieces.push(tubes(&ends, Paint::DarkWood, Section::POLE));
    made("scroll rack 1", pieces)
}

/// A standing scroll rack: a red wood case of square cubbies on a dark plinth under a broad top,
/// a dark back down its middle, each cubby holding a few scrolls stacked like logs with their
/// ends out the front (-x), a couple more lying on top.
fn standing_scroll_rack() -> Made {
    let mut s = Steady::named("library/scroll rack 2");
    let (w, h, d) = (4.8, 6., 1.6);
    let (cols, rows) = (5, 6);
    let base = 0.5;
    let (cw, ch) = ((w - 0.3) / cols as f64, (h - base - 0.3) / rows as f64);
    let mut pieces = vec![
        cuboid([d + 0.2, base, w + 0.2], [0., base / 2., 0.], Paint::DarkWood),
        cuboid(
            [0.15, h - base, w - 0.2],
            [0.4, base + (h - base) / 2., 0.],
            Paint::DarkWood,
        ),
        cuboid(
            [d, h - base, 0.2],
            [0., base + (h - base) / 2., -w / 2. + 0.1],
            Paint::RedWood,
        ),
        cuboid(
            [d, h - base, 0.2],
            [0., base + (h - base) / 2., w / 2. - 0.1],
            Paint::RedWood,
        ),
        cuboid([d + 0.4, 0.3, w + 0.4], [0., h + 0.15, 0.], Paint::RedWood),
        cuboid([d + 0.1, 0.2, w + 0.1], [0., h - 0.1, 0.], Paint::LightWood),
    ];
    let z0 = -w / 2. + 0.15;
    let verticals: Vec<Tube> = (1..cols)
        .map(|i| {
            let z = z0 + cw * i as f64;
            tube(vec![[0., base, z, d / 2.], [0., h - 0.2, z, d / 2.]])
        })
        .collect();
    pieces.push(tubes(&verticals, Paint::RedWood, Section::plank(0.12 / d)));
    let shelves: Vec<Tube> = (1..rows)
        .map(|i| {
            let y = base + ch * i as f64;
            tube(vec![[0., y, -w / 2. + 0.2, 0.06], [0., y, w / 2. - 0.2, 0.06]])
        })
        .collect();
    pieces.push(tubes(&shelves, Paint::Wood, Section::plank(d / 2. / 0.06)));
    let mut new = vec![];
    let mut old = vec![];
    let mut ends = vec![];
    for row in 0..rows {
        for col in 0..cols {
            if s.next(0., 1.) < 0.12 {
                continue;
            }
            let floor = base + ch * row as f64 + 0.06;
            let mid = z0 + cw * (col as f64 + 0.5);
            let r = 0.15;
            let mut spots = vec![[-0.17, r], [0.17, r], [0., r * 2.7]];
            if s.next(0., 1.) < 0.4 {
                spots.truncate(2);
            }
            for (i, [dz, dy]) in spots.into_iter().enumerate() {
                let out = -d / 2. - s.next(0.05, 0.35);
                let (y, z) = (floor + dy, mid + dz);
                let scroll = tube(vec![[0.3, y, z, r], [out, y, z, r]]);
                if (row + col + i).is_multiple_of(3) {
                    old.push(scroll);
                } else {
                    new.push(scroll);
                }
                ends.push(tube(vec![[out + 0.05, y, z, 0.07], [out - 0.12, y, z, 0.07]]));
            }
        }
    }
    for z in [-0.8, 0.6] {
        new.push(tube(vec![
            [-0.5, h + 0.45, z, 0.15],
            [0.6, h + 0.45, z + 0.2, 0.15],
        ]));
    }
    pieces.push(tubes(&new, Paint::Cloth, Section::POLE));
    pieces.push(tubes(&old, Paint::Canvas, Section::POLE));
    pieces.push(tubes(&ends, Paint::DarkWood, Section::POLE));
    made("scroll rack 2", pieces)
}

/// An arcane lamp: a tall brass post on a domed foot over a stone step, gold collars up it, a cup
/// at its head with three curling prongs, and over them a violet crystal floating free in a
/// glowing ring, motes swirling round it.
fn arcane_lamp() -> Made {
    let prongs: Vec<Tube> = (0..3)
        .map(|i| {
            let a = i as f64 * 120. + 30.;
            let p = |r: f64, y: f64, t: f64| {
                let [x, z] = round(r, a);
                [x, y, z, t]
            };
            tube(vec![
                p(0.3, 6.4, 0.09),
                p(0.6, 6.7, 0.08),
                p(0.75, 7.2, 0.07),
                p(0.6, 7.6, 0.06),
                p(0.45, 7.7, 0.05),
            ])
        })
        .collect();
    made(
        "arcane lamp",
        vec![
            post(2.8, 0.35, [0., 0.175, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
            Piece::new("dome", [2.1, 0.8, 2.1], [0., 0.75, 0.], Paint::Bronze),
            post(0.42, 5.6, [0., 3.6, 0.], Paint::Bronze).tapered(0.8),
            post(0.75, 0.3, [0., 1.3, 0.], Paint::Gold),
            post(0.6, 0.25, [0., 3.8, 0.], Paint::Gold),
            post(0.9, 0.35, [0., 6.35, 0.], Paint::Gold).tapered(1.5),
            tubes(&prongs, Paint::Bronze, Section::POLE),
            cone([1.0, 0.9, 1.0], [0., 7.15, 0.], ARCANE).turned([0., 0., 180.]),
            cone([1.0, 1.3, 1.0], [0., 8.25, 0.], ARCANE),
            sphere([0.55, 0.9, 0.55], [0., 7.75, 0.], LILAC),
            tubes(&[ring([0., 7.6, 0.], 1.05, 0.05)], ARCANE, Section::POLE).turned([0., 12., 8.]),
            motes([2.6, 2.6, 2.6], [0., 7.6, 0.], 10, "swirl"),
        ],
    )
}

/// How long each length of the lecture hall desks is.
const DESK_FT: f64 = 4.;

/// A length of lecture hall desk and bench running along x: a sloping honey desk top with a pen
/// rail, a red wood front board, a bench behind it at +z, and on each length an inkwell with its
/// quill and a closed book. Dark end frames stand between lengths and past the last.
fn classroom_desks() -> Made {
    let half = DESK_FT / 2.;
    let mut pieces = vec![
        cuboid([DESK_FT, 0.2, 1.4], [half, 2.72, 0.05], Paint::Wood)
            .turned([0., 6., 0.])
            .wearing(Material::Planks, 3.)
            .each(),
        cuboid([DESK_FT, 0.25, 0.45], [half, 2.88, -0.85], Paint::RedWood).each(),
        cuboid([DESK_FT, 1.9, 0.16], [half, 1.8, -0.95], Paint::RedWood)
            .wearing(Material::Boards, 2.)
            .each(),
        cuboid([DESK_FT, 0.12, 1.0], [half, 2.1, -0.35], Paint::Wood).each(),
        cuboid([DESK_FT, 0.25, 1.1], [half, 1.55, 1.85], Paint::Wood)
            .wearing(Material::Planks, 3.)
            .each(),
        post(0.38, 0.24, [3.2, 3.12, -0.85], Paint::Slate).each(),
        post(0.18, 0.1, [3.2, 3.24, -0.85], Paint::Stitching).each(),
        post(0.1, 0.9, [3.37, 3.5, -0.85], Paint::Bone)
            .turned([0., 0., -22.])
            .each(),
        cuboid([0.22, 0.6, 0.1], [3.5, 3.78, -0.85], Paint::Silk)
            .turned([0., 0., -22.])
            .each(),
        cuboid([0.9, 0.2, 1.2], [1.3, 2.95, 0.05], Paint::Red)
            .turned([12., 6., 0.])
            .each(),
        cuboid([0.84, 0.14, 1.12], [1.35, 2.95, 0.05], Paint::Cloth)
            .turned([12., 6., 0.])
            .each(),
    ];
    let frame = |x: f64| {
        vec![
            cuboid([0.3, 2.55, 1.5], [x, 1.35, -0.2], Paint::DarkWood),
            cuboid([0.3, 1.45, 1.0], [x, 0.72, 1.85], Paint::DarkWood),
            cuboid([0.3, 0.3, 3.4], [x, 0.15, 0.75], Paint::DarkWood),
        ]
    };
    pieces.extend(frame(0.15).into_iter().map(Piece::each));
    pieces.extend(frame(DESK_FT + 0.15).into_iter().map(Piece::at_end));
    made("classroom desks", pieces)
}

/// A specimen shelf: a red wood case of three shelves, its front at -x, each shelf crowded with
/// glass jars of green, violet and amber liquid under leather lids, the glass shown by its rim
/// and edges, the things kept in them, pale curling limbs and fleshy lumps, rising out of the
/// liquid.
fn specimen_shelf() -> Made {
    let mut s = Steady::named("library/specimen shelf");
    let (w, h) = (4.4, 5.6);
    let mut pieces = vec![
        cuboid([0.12, h - 0.2, w - 0.3], [0.6, h / 2., 0.], Paint::DarkWood),
        cuboid([1.4, h, 0.25], [0., h / 2., -w / 2. + 0.125], Paint::RedWood),
        cuboid([1.4, h, 0.25], [0., h / 2., w / 2. - 0.125], Paint::RedWood),
        cuboid([1.6, 0.3, w + 0.3], [0., h + 0.15, 0.], Paint::DarkWood),
    ];
    let levels = [0.3, 2.05, 3.8];
    let shelves: Vec<Tube> = levels
        .iter()
        .map(|&y| tube(vec![[0., y, -w / 2. + 0.2, 0.1], [0., y, w / 2. - 0.2, 0.1]]))
        .collect();
    pieces.push(tubes(&shelves, Paint::Wood, Section::plank(6.5)));
    let liquids = [Paint::Brew, Paint::Violet, AMBER];
    let mut filled: Vec<Vec<Tube>> = vec![vec![]; 3];
    let mut glass = vec![];
    let mut lids = vec![];
    let mut limbs = vec![];
    let mut lumps = vec![];
    let mut k = 0;
    for &floor in &levels {
        let floor = floor + 0.1;
        let mut z = -w / 2. + 0.35;
        loop {
            let r = s.next(0.24, 0.38);
            let tall = s.next(0.7, 1.3);
            if z + 2. * r > w / 2. - 0.3 {
                break;
            }
            let (x, zc) = (s.next(-0.15, 0.05), z + r);
            let wet = floor + tall * s.next(0.55, 0.7);
            filled[k % 3].push(tube(vec![[x, floor, zc, r], [x, wet, zc, r]]));
            glass.push(ring([x, floor + tall, zc], r, 0.05));
            for a in [150., 210., 270.] {
                let [dx, dz] = round(r - 0.02, a);
                glass.push(tube(vec![
                    [x + dx, wet, zc + dz, 0.05],
                    [x + dx, floor + tall, zc + dz, 0.05],
                ]));
            }
            lids.push(tube(vec![
                [x, floor + tall, zc, r + 0.05],
                [x, floor + tall + 0.16, zc, r + 0.05],
            ]));
            if k.is_multiple_of(2) {
                let up = (floor + tall - wet) * 0.75;
                limbs.push(tube(vec![
                    [x + 0.05, wet - 0.1, zc, 0.09],
                    [x - r * 0.3, wet + up * 0.5, zc + r * 0.3, 0.07],
                    [x - r * 0.1, wet + up, zc - r * 0.3, 0.05],
                ]));
            } else {
                let b = r * 0.6;
                lumps.push(tube(vec![
                    [x, wet - 0.1, zc, b * 0.8],
                    [x, wet + b * 0.6, zc, b],
                    [x, wet + b * 1.1, zc, b * 0.5],
                ]));
            }
            k += 1;
            z += 2. * r + s.next(0.08, 0.2);
        }
    }
    for (paint, all) in liquids.iter().zip(&filled) {
        pieces.push(tubes(all, *paint, Section::POLE));
    }
    pieces.push(tubes(&glass, Paint::Glass, Section::POLE));
    pieces.push(tubes(&lids, Paint::Leather, Section::POLE));
    pieces.push(tubes(&limbs, Paint::Bone, Section::POLE));
    pieces.push(tubes(&lumps, Paint::Meat, Section::POLE));
    made("specimen shelf", pieces)
}

/// A chain of links along `path`, each link `long` long, of rod `t` thick, every other one
/// turned across.
fn links(path: &[[f64; 3]], long: f64, t: f64) -> Vec<Tube> {
    let mut out = vec![];
    let mut k: usize = 0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d: [f64; 3] = std::array::from_fn(|q| b[q] - a[q]);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let u = d.map(|v| v / len);
        let up = if u[1].abs() < 0.9 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        };
        let cross = |p: [f64; 3], q: [f64; 3]| {
            [
                p[1] * q[2] - p[2] * q[1],
                p[2] * q[0] - p[0] * q[2],
                p[0] * q[1] - p[1] * q[0],
            ]
        };
        let p1 = cross(u, up);
        let n1 = (p1[0] * p1[0] + p1[1] * p1[1] + p1[2] * p1[2]).sqrt();
        let p1 = p1.map(|v| v / n1);
        let p2 = cross(u, p1);
        let n = (len / (long * 0.8)).round().max(1.) as usize;
        for i in 0..n {
            let f = (i as f64 + 0.5) / n as f64;
            let mid: [f64; 3] = std::array::from_fn(|q| a[q] + d[q] * f);
            let p = if k.is_multiple_of(2) { p1 } else { p2 };
            out.push(tube(
                (0..=10)
                    .map(|j| {
                        let (sn, cs) = (j as f64 * TAU / 10.).sin_cos();
                        let at: [f64; 3] =
                            std::array::from_fn(|q| mid[q] + u[q] * cs * long / 2. + p[q] * sn * long * 0.3);
                        [at[0], at[1], at[2], t]
                    })
                    .collect(),
            ));
            k += 1;
        }
    }
    out
}

/// A chained tome: a huge plum-bound book shut on a sloped stone lectern, gold caps on its
/// corners and a boss on its cover, its pages glowing faintly between the covers, two iron chains
/// wrapped round it and a third running down to a padlock on its cover, motes drifting round it.
fn chained_tome() -> Made {
    let slope = [0., 0., 20.];
    let top = [0., 3.4, 0.];
    let book = from(top, [0.1, 0.45, 0.], slope);
    let at = |local: [f64; 3]| from(book, local, slope);
    let mut pieces = vec![
        cuboid([2.8, 0.5, 3.2], [0., 0.25, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([1.5, 2.6, 1.7], [0., 1.8, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([2.6, 0.4, 3.3], top, Paint::LightStone).turned(slope),
        cuboid([2.2, 0.6, 3.0], book, Paint::Plum).turned(slope),
        cuboid([2.0, 0.42, 3.06], at([0.08, 0., 0.]), PAGES).turned(slope),
        cuboid([0.3, 0.66, 3.06], at([1.05, 0., 0.]), Paint::Plum).turned(slope),
        cuboid([0.7, 0.12, 0.7], at([0., 0.33, 0.]), Paint::Gold).turned(slope),
    ];
    for [x, z] in [[-0.95, -1.35], [-0.95, 1.35], [0.95, -1.35], [0.95, 1.35]] {
        pieces.push(cuboid([0.45, 0.68, 0.45], at([x, 0., z]), Paint::Gold).turned(slope));
    }
    let mut chain = vec![];
    for x in [-0.45, 0.5] {
        chain.extend(links(
            &[
                at([x, -0.35, -1.6]),
                at([x, 0.36, -1.58]),
                at([x, 0.36, 1.58]),
                at([x, -0.35, 1.6]),
            ],
            0.32,
            0.05,
        ));
    }
    // The third chain runs down the cover to a padlock lying on it at the front.
    chain.extend(links(&[at([0.95, 0.36, 0.]), at([-0.5, 0.36, 0.])], 0.32, 0.05));
    pieces.push(tubes(&chain, Paint::Worn, Section::POLE));
    pieces.push(cuboid([0.55, 0.2, 0.5], at([-0.75, 0.42, 0.]), Paint::Worn).turned(slope));
    pieces.push(cuboid([0.2, 0.1, 0.12], at([-0.8, 0.53, 0.]), Paint::Iron).turned(slope));
    pieces.push(motes([4.4, 3.5, 4.4], [0., 4.2, 0.], 14, "swirl"));
    made("chained tome", pieces)
}

/// An orrery: a brass sun on a spindle over a turned red wood pedestal, brass arms reaching out at
/// steps to four planets of different sizes and colours, gold rings tracing their orbits, a moon
/// on its own small arm and a ring round the largest.
fn orrery() -> Made {
    let mut pieces = vec![
        post(2.4, 0.3, [0., 0.15, 0.], Paint::DarkWood),
        post(1.7, 0.4, [0., 0.5, 0.], Paint::RedWood).tapered(0.65),
        post(0.5, 2.4, [0., 1.9, 0.], Paint::RedWood),
        sphere([0.8, 0.5, 0.8], [0., 1.6, 0.], Paint::DarkWood),
        post(1.1, 0.25, [0., 3.2, 0.], Paint::Bronze).tapered(1.3),
        post(0.16, 1.9, [0., 4.2, 0.], Paint::Bronze),
        sphere([0.9, 0.9, 0.9], [0., 4.4, 0.], Paint::Gold),
    ];
    let planets = [
        (0.9, 3.55, 30., 0.32, Paint::Red),
        (1.45, 3.8, 150., 0.45, Paint::Blue),
        (2.0, 4.05, 250., 0.34, Paint::Antler),
        (2.5, 3.45, 340., 0.6, Paint::Teal),
    ];
    let mut arms = vec![];
    let mut orbits = vec![];
    for &(r, y, a, d, paint) in &planets {
        let [x, z] = round(r, a);
        arms.push(tube(vec![
            [0., y - 0.3, 0., 0.06],
            [x, y - 0.3, z, 0.06],
            [x, y - d / 2., z, 0.05],
        ]));
        orbits.push(ring([0., y - 0.3, 0.], r, 0.04));
        pieces.push(sphere([d, d, d], [x, y, z], paint));
    }
    // A moon round the blue one, and a ring round the teal one.
    let [bx, bz] = round(1.45, 150.);
    arms.push(tube(vec![[bx, 3.8, bz, 0.05], [bx + 0.45, 3.95, bz, 0.04]]));
    pieces.push(sphere([0.18, 0.18, 0.18], [bx + 0.5, 3.98, bz], Paint::Bone));
    let [tx, tz] = round(2.5, 340.);
    pieces.push(tubes(&arms, Paint::Bronze, Section::POLE));
    pieces.push(tubes(&orbits, Paint::Gold, Section::POLE));
    pieces.push(
        tubes(
            &[ring([tx, 3.45, tz], 0.52, 0.05)],
            Paint::Gold,
            Section::plank(2.),
        )
        .turned([0., 0., 18.]),
    );
    pieces.push(sphere([0.2, 0.2, 0.2], [0., 5.2, 0.], Paint::Gold));
    made("orrery", pieces)
}

/// A toppled heap of books: dozens of books slumped across the floor in a low mound, lying every
/// way, one fallen open on top with a loose page beside it.
fn book_heap() -> Made {
    let mut s = Steady::named("library/toppled book heap");
    let reach = 2.6;
    let high = 1.4;
    let mut books = Books::new();
    for i in 0..34 {
        let d = reach * s.next(0., 1.).sqrt();
        let [x, z] = round(d, i as f64 * 137.5 + s.next(-10., 10.));
        let fall = 1. - (d / reach).powi(2);
        let t = s.next(0.12, 0.19);
        let y = t + high * fall * s.next(0.55, 1.);
        let yaw = s.next(0., 360.);
        let tip = s.next(-18., 18.) * (1. - fall * 0.5);
        let long = s.next(1.0, 1.4) / 2.;
        let (ty, tc) = tip.to_radians().sin_cos();
        let [ux, uz] = round(long * tc, yaw);
        let uy = long * ty;
        let c = (i * 5 + s.next(0., 3.) as usize) % SPINES.len();
        books.lying[c].push(tube(vec![
            [x - ux, y - uy, z - uz, t],
            [x + ux, y + uy, z + uz, t],
        ]));
    }
    let mut pieces = books.pieces();
    let top = [0.3, high + 0.35, -0.2];
    let turn = [35., 8., -10.];
    pieces.push(cuboid([1.8, 0.1, 1.2], top, Paint::Leather).turned(turn));
    pieces.push(cuboid([1.66, 0.14, 1.1], from(top, [0., 0.1, 0.], turn), Paint::Cloth).turned(turn));
    pieces.push(cuboid([0.1, 0.1, 1.1], from(top, [0., 0.18, 0.], turn), Paint::Stitching).turned(turn));
    pieces.push(cuboid([0.8, 0.1, 1.0], [reach + 0.4, 0.05, 0.8], Paint::Cloth).turned([20., 0., 0.]));
    made("toppled book heap", pieces)
}

/// A dozen candles hanging lit in the air 8 to 10 ft up, each a stub of pale wax with a drip
/// at its rim and its own small flame, spread over a room's middle.
fn floating_candles() -> Made {
    let mut s = Steady::named("library/floating candles");
    let mut wax = vec![];
    let mut drips = vec![];
    let mut wicks = vec![];
    let mut fire = vec![];
    for i in 0..12 {
        let d = 5.5 * s.next(0.15, 1.).sqrt();
        let [x, z] = round(d, i as f64 * 137.5 + s.next(-15., 15.));
        let foot = s.next(8., 9.4);
        let tall = s.next(0.5, 1.0);
        let top = foot + tall;
        wax.push(tube(vec![[x, foot, z, 0.13], [x, top, z, 0.13]]));
        let a = s.next(0., 360.);
        let [dx, dz] = round(0.12, a);
        drips.push(tube(vec![
            [x + dx, top - 0.02, z + dz, 0.06],
            [x + dx * 1.1, top - 0.25, z + dz * 1.1, 0.05],
        ]));
        wicks.push(tube(vec![[x, top - 0.02, z, 0.05], [x, top + 0.1, z, 0.05]]));
        fire.push([x, top + 0.08, z]);
    }
    let mut pieces = vec![
        tubes(&wax, Paint::Cloth, Section::POLE),
        tubes(&drips, Paint::Cloth, Section::POLE),
        tubes(&wicks, Paint::Char, Section::POLE),
    ];
    pieces.push(candle_flames(&fire));
    made("floating candles", pieces)
}

// The small dressing: pages and stubs on the floor, things left on desks and shelves, and dust.

/// Paper gone cream with age.
const OLD_PAPER: Paint = Paint::Fixed("#d4c8a0");
/// Paper browned at its edges, the oldest in the room.
const BROWN_PAPER: Paint = Paint::Fixed("#b09c70");
/// Ink, nearly black with a blue cast.
const INK: Paint = Paint::Fixed("#1e1c2c");
/// Candle wax yellowed with age.
const OLD_WAX: Paint = Paint::Fixed("#d8c896");
/// Sealing wax, a deep red.
const SEAL_WAX: Paint = Paint::Fixed("#8a1e22");
/// Chalk on a slate.
const CHALK: Paint = Paint::Fixed("#dcdad0");
/// A slate's half-wiped smudge of chalk.
const SMUDGE: Paint = Paint::Fixed("#6c7178");
/// Runes worn faint, a dull violet-grey.
const FADED_RUNE: Paint = Paint::Fixed("#857c9c");
/// The sand in an hourglass.
const SAND: Paint = Paint::Fixed("#d4b47a");
/// Daylight in a dusty beam.
const SUNLIGHT: Paint = Paint::Fixed("#f6e6b8");
/// Where a beam of daylight lands on the floor.
const SUNLIT: Paint = Paint::Fixed("#e4d2a0");
/// A feather's pale vane.
const FEATHER: Paint = Paint::Fixed("#e6e0d0");

fn small() -> Vec<Made> {
    let mut all = vec![];
    for m in set(NAME, "loose pages", 3, loose_pages) {
        all.push(
            m.first(&[OLD_PAPER, Paint::Cloth, BROWN_PAPER])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["pages", "paper", "library", "scatter"]),
        );
    }
    for (m, k) in set(NAME, "candle stubs", 2, candle_stubs).into_iter().zip(1..) {
        all.push(
            m.first(&[OLD_WAX, Paint::Cloth])
                .with("light", candle_light(6. + 2. * k as f64, 0.5, [0., 0.7, 0.]))
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["candle", "wax", "library", "light"]),
        );
    }
    for m in set(NAME, "dropped book", 2, dropped_book) {
        all.push(
            m.first(&[Paint::Plum, OLD_PAPER])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["book", "library", "scatter"]),
        );
    }
    for m in set(NAME, "scroll tubes", 2, scroll_tubes) {
        all.push(
            m.first(&[Paint::Leather, Paint::Bronze, OLD_PAPER])
                .walk_through()
                .see_through()
                .low_blocking()
                .tagged(&["scrolls", "case", "library", "scatter"]),
        );
    }
    for (m, k) in set(NAME, "rune slates", 2, rune_slates).into_iter().zip(1..) {
        let m = m
            .first(&[Paint::Slate, FADED_RUNE])
            .walk_through()
            .see_through()
            .low_blocking();
        all.push(if k == 2 {
            m.with("light", glow_light(5., 0.4, [0.2, 0.8, 0.], "pulse"))
                .tagged(&["runes", "slate", "library", "arcane", "light"])
        } else {
            m.tagged(&["runes", "slate", "library", "arcane"])
        });
    }
    all.push(
        ink_spill()
            .first(&[INK, Paint::Clay, FEATHER])
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["ink", "quill", "spill", "library", "desk"]),
    );
    all.push(
        sealed_letters()
            .first(&[OLD_PAPER, SEAL_WAX, Paint::Red])
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["letters", "paper", "seal", "library", "desk"]),
    );
    all.push(
        magnifier_and_spectacles()
            .first(&[Paint::Bronze, Paint::Glass, Paint::DarkWood])
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["magnifier", "spectacles", "instrument", "library", "desk"]),
    );
    all.push(
        notebook_stack()
            .first(&[Paint::Leather, OLD_PAPER, Paint::Moss])
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["books", "notebooks", "library", "desk"]),
    );
    all.push(
        hourglass()
            .first(&[Paint::RedWood, Paint::Glass, SAND])
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["hourglass", "instrument", "library", "desk"]),
    );
    all.push(
        sealing_wax_kit()
            .first(&[Paint::DarkWood, SEAL_WAX, Paint::Bronze])
            .walk_through()
            .see_through()
            .low_blocking()
            .tagged(&["seal", "wax", "library", "desk"]),
    );
    for (m, k) in set(NAME, "dust beam", 2, dust_beam).into_iter().zip(1..) {
        all.push(
            m.first(&[SUNLIT])
                .with(
                    "light",
                    json!({"color": "#ffe8b0", "motion": "steady", "radius": 8 + 4 * k, "strength": 0.5, "at": [0., 1.5, 0.]}),
                )
                .walk_through()
                .see_through()
                .tagged(&["dust", "motes", "daylight", "library", "light"]),
        );
    }
    all.push(
        chalk_slate()
            .first(&[Paint::Slate, Paint::RedWood, CHALK])
            .low_blocking()
            .tagged(&["slate", "chalk", "diagram", "library", "academy", "wall"]),
    );
    // Small bits are drawn no thinner than a piece may be.
    for m in &mut all {
        for p in &mut m.pieces {
            p.size = p.size.map(|v| v.max(THINNEST_FT));
        }
    }
    all
}

/// Where a bit of a clump lies, in a patch `w` by `d`: bunched toward its -x side when `side`,
/// or toward its middle, thinning out.
fn spot(s: &mut Steady, [w, d]: [f64; 2], side: bool) -> [f64; 2] {
    let u = s.next(0., 1.);
    if side {
        let x = (u.powf(1.8) - 0.5) * w;
        let z = s.next(-0.5, 0.5) * d * (1. - 0.5 * u);
        [x, z]
    } else {
        let [x, z] = round(u.powf(1.6) * 0.5, s.next(0., 360.));
        [x * w, z * d]
    }
}

/// A flat ragged patch `w` by `d` at `at`, lying just over the floor.
fn patch(s: &mut Steady, w: f64, d: f64, at: [f64; 3], paint: Paint) -> Piece {
    let n = 9;
    let outline: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64 * 360. + s.next(-12., 12.)).to_radians();
            let r = 0.5 * s.next(0.6, 1.0);
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    Piece::new("polygon", [w, 0.1, d], at, paint)
        .with("outline", json!(outline))
        .turned([s.next(0., 360.), 0., 0.])
}

/// A dome `size`, its flat floor at `foot`.
fn dome(size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint) -> Piece {
    Piece::new("dome", size, [x, y + size[1] / 2., z], paint)
}

/// A sheet of paper lying on the floor at (x, z), its curl a few degrees, `layer` lifting it over
/// the sheets under it.
fn sheet(s: &mut Steady, [x, z]: [f64; 2], layer: usize, scale: f64, paint: Paint) -> Piece {
    cuboid(
        [0.62 * scale, 0.1, 0.8 * scale],
        [x, 0.05 + layer as f64 * 0.006, z],
        paint,
    )
    .turned([s.next(0., 360.), s.next(-3., 3.), s.next(-3., 3.)])
}

/// Loose pages: sheets fallen from a binding or a desk, cream and fresh and browned among each
/// other, bunched where they slid (the third spread round its middle), a few crumpled into balls
/// in the larger two, and in the third one sheet singed black at a corner.
fn loose_pages(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [6, 10, 15][k - 1];
    let w = [1.8, 2.8, 3.8][k - 1];
    let papers = [OLD_PAPER, Paint::Cloth, OLD_PAPER, BROWN_PAPER, OLD_PAPER];
    let mut pieces = vec![];
    for i in 0..n {
        let at = spot(s, [w, w * 0.8], k < 3);
        if k > 1 && i % 5 == 4 {
            let c = s.next(0.2, 0.28);
            pieces.push(
                dodecahedron([c, c * 0.8, c], [at[0], c * 0.35, at[1]], OLD_PAPER).turned([
                    s.next(0., 360.),
                    s.next(-20., 20.),
                    0.,
                ]),
            );
        } else {
            let scale = s.next(0.85, 1.05);
            pieces.push(sheet(s, at, i, scale, papers[i % papers.len()]));
        }
    }
    if k == 3 {
        let at = [w * 0.3, 0., -w * 0.15];
        pieces.push(cuboid([0.62, 0.1, 0.8], [at[0], 0.06, at[2]], BROWN_PAPER).turned([25., 0., 0.]));
        pieces.push(patch(
            s,
            0.4,
            0.36,
            [at[0] + 0.24, 0.075, at[2] - 0.18],
            Paint::Char,
        ));
    }
    pieces
}

/// Candle stubs in a wax pool: short candles burned down and run together in a spreading pool of
/// yellowed wax, each with a melted collar and a drip down its side, all lit but one gone out, its
/// top black. The second has five, the first three.
fn candle_stubs(s: &mut Steady, k: usize) -> Vec<Piece> {
    let n = [3, 5][k - 1];
    let reach = [0.35, 0.55][k - 1];
    let mut pieces = vec![
        patch(s, reach * 3.2, reach * 2.6, [0., 0.02, 0.], OLD_WAX),
        patch(s, reach * 1.8, reach * 1.5, [0.1, 0.03, 0.05], Paint::Cloth),
    ];
    let mut drips = vec![];
    let mut wicks = vec![];
    let mut fire = vec![];
    for i in 0..n {
        let [x, z] = if i == 0 {
            [0., 0.]
        } else {
            round(
                reach * s.next(0.6, 1.),
                i as f64 / (n - 1) as f64 * 360. + s.next(-25., 25.),
            )
        };
        let d = s.next(0.15, 0.22);
        let h = s.next(0.12, 0.45);
        let wax = if i % 2 == 0 { Paint::Cloth } else { OLD_WAX };
        pieces.push(post(d, h, [x, h / 2., z], wax));
        pieces.push(dome([d * 1.7, 0.1, d * 1.7], [x, 0., z], wax));
        let [dx, dz] = round(d / 2., s.next(0., 360.));
        drips.push(tube(vec![
            [x + dx, h - 0.02, z + dz, 0.05],
            [x + dx * 1.15, h * 0.4, z + dz * 1.15, 0.05],
        ]));
        if i == n - 1 {
            pieces.push(post(d * 0.85, 0.1, [x, h + 0.01, z], Paint::Char));
        } else {
            wicks.push(tube(vec![[x, h - 0.02, z, 0.05], [x, h + 0.08, z, 0.05]]));
            fire.push([x, h + 0.06, z]);
        }
    }
    pieces.push(tubes(&drips, OLD_WAX, Section::POLE));
    pieces.push(tubes(&wicks, Paint::Char, Section::POLE));
    pieces.push(stub_flames(&fire));
    pieces
}

/// Small flames for burned-down stubs, a short tongue at each wick in `wicks`.
fn stub_flames(wicks: &[[f64; 3]]) -> Piece {
    let tongues: Vec<Tube> = wicks
        .iter()
        .enumerate()
        .map(|(i, &[x, y, z])| {
            tube(vec![
                [x, y, z, 0.05],
                [x, y + 0.08, z, 0.05],
                [x + wob(i as f64) * 0.02, y + 0.24, z, 0.015],
            ])
        })
        .collect();
    let (packed, size, at) = wanderdelve_edit::tube_set(&tongues, None, None);
    Piece::new("flowingSurface", size, at, Paint::Fixed(CANDLE_FIRE))
        .with("surface", json!("flame"))
        .with("ramp", json!(3))
        .with("dissolve", json!({"end": 0.55, "edges": 0.7}))
        .with("sway", json!({"reach": 0.02}))
        .with("speed", json!(1.6))
        .with("tubes", json!(packed))
}

/// A quill lying from its nib at `nib` to its tip at `tip`: the bare shaft by the nib, its point
/// stained `ink`, and the pale vane lying flat along the rest.
fn quill(nib: [f64; 3], tip: [f64; 3], ink: Paint) -> Vec<Piece> {
    let [dx, dy, dz] = [tip[0] - nib[0], tip[1] - nib[1], tip[2] - nib[2]];
    let long = (dx * dx + dz * dz).sqrt();
    let yaw = (-dz).atan2(dx).to_degrees();
    let tip_up = dy.atan2(long).to_degrees();
    let at = |f: f64| [nib[0] + dx * f, nib[1] + dy * f, nib[2] + dz * f];
    let shaft_end = at(0.3);
    vec![
        tubes(
            &[tube(vec![
                [nib[0], nib[1], nib[2], 0.05],
                [shaft_end[0], shaft_end[1], shaft_end[2], 0.05],
            ])],
            Paint::Bone,
            Section::POLE,
        ),
        sphere([0.12, 0.1, 0.1], nib, ink).turned([yaw, 0., 0.]),
        sphere([long * 0.72, 0.1, 0.17], at(0.64), FEATHER).turned([yaw, 0., tip_up]),
    ]
}

/// A dropped open book. The first fell face down, splayed like a tent over its bent pages, a page
/// slipped out beside it. The second lies face up with its spine cracked, its pages riffled up
/// in a fan and a torn-out page under its edge.
fn dropped_book(s: &mut Steady, k: usize) -> Vec<Piece> {
    let cover = [Paint::Plum, Paint::Blue][k - 1];
    let yaw = s.next(-30., 30.);
    let turn = |t: [f64; 3]| [t[0] + yaw, t[1], t[2]];
    let at = |p: [f64; 3]| turned_by(p, [yaw, 0., 0.]);
    let mut pieces = vec![];
    if k == 1 {
        let a: f64 = 28.;
        let (sa, ca) = a.to_radians().sin_cos();
        for side in [-1., 1.] {
            let roll = -side * a;
            let mid = [side * 0.3 * ca, 0.3 * sa + 0.05, 0.];
            pieces.push(cuboid([0.62, 0.1, 0.9], at(mid), cover).turned(turn([0., 0., roll])));
            let under = from(mid, [0., -0.1, 0.], [0., 0., roll]);
            pieces.push(cuboid([0.56, 0.12, 0.84], at(under), OLD_PAPER).turned(turn([0., 0., roll])));
        }
        pieces.push(
            Piece::new(
                "cylinder",
                [0.14, 0.9, 0.14],
                at([0., 0.34, 0.]),
                Paint::Stitching,
            )
            .turned(turn([0., 90., 0.])),
        );
        pieces.push(cuboid([0.62, 0.1, 0.8], at([0.95, 0.05, 0.3]), OLD_PAPER).turned(turn([40., 0., 2.])));
        pieces
            .push(cuboid([0.3, 0.1, 0.2], at([0.75, 0.05, -0.55]), BROWN_PAPER).turned(turn([70., 0., 0.])));
    } else {
        for side in [-1., 1.] {
            pieces.push(
                cuboid([0.62, 0.1, 0.9], at([side * 0.31, 0.05, 0.]), cover).turned(turn([
                    0.,
                    0.,
                    side * 4.,
                ])),
            );
            pieces.push(
                cuboid([0.54, 0.12, 0.84], at([side * 0.29, 0.14, 0.]), OLD_PAPER).turned(turn([
                    0.,
                    0.,
                    side * 7.,
                ])),
            );
        }
        // Pages fanned up off the right-hand block, turning over toward the left.
        for (i, a) in [24., 52., 80., 118.].into_iter().enumerate() {
            let (sa, ca) = f64::to_radians(a).sin_cos();
            let mid = [0.27 * ca, 0.2 + 0.27 * sa, 0.];
            let paper = if i == 2 { BROWN_PAPER } else { OLD_PAPER };
            pieces.push(cuboid([0.54, 0.1, 0.82], at(mid), paper).turned(turn([s.next(-3., 3.), 0., a])));
        }
        pieces.push(cuboid([0.1, 0.1, 0.9], at([0., 0.14, 0.]), Paint::Stitching).turned(turn([0., 0., 0.])));
        pieces.push(cuboid([0.12, 0.1, 0.5], at([-0.1, 0.11, 0.62]), Paint::Red).turned(turn([10., 0., 0.])));
        pieces
            .push(cuboid([0.6, 0.1, 0.78], at([-0.9, 0.05, -0.2]), BROWN_PAPER).turned(turn([-35., 0., 1.])));
        pieces.push(cuboid([0.12, 0.1, 0.5], at([-0.6, 0.05, -0.4]), OLD_PAPER).turned(turn([-50., 0., 0.])));
    }
    pieces
}

/// A scroll case `long` long and `d` across lying at `at` turned `yaw`, its cap on at each end
/// unless `open`, when a scroll pokes out of its east end, its loose end unrolled on the floor.
fn scroll_case(at: [f64; 3], yaw: f64, long: f64, d: f64, open: bool, leather: Paint) -> Vec<Piece> {
    let flat = [yaw, 0., 0.];
    let end = |x: f64| from(at, [x, 0., 0.], flat);
    let mut pieces = vec![rod(d, long, at, leather, yaw, 0.)];
    pieces.push(rod(d * 1.12, 0.14, end(-long / 2.), Paint::Bronze, yaw, 0.));
    if open {
        pieces.push(rod(
            d * 0.12_f64.max(0.7),
            0.5,
            end(long / 2. + 0.1),
            OLD_PAPER,
            yaw,
            0.,
        ));
        let sheet_at = end(long / 2. + 0.55);
        pieces.push(
            cuboid([0.5, 0.1, d * 2.], [sheet_at[0], 0.05, sheet_at[2]], OLD_PAPER).turned([
                yaw + 4.,
                0.,
                0.,
            ]),
        );
    } else {
        pieces.push(rod(d * 1.12, 0.14, end(long / 2.), Paint::Bronze, yaw, 0.));
    }
    pieces
}

/// Scroll tubes: leather scroll cases dropped on the floor. The first is two, one shut and one
/// with its cap off lying beside it and its scroll sliding out. The second is four, two side by
/// side and one lying in the groove on top, two open, and a loose scroll tied with a red ribbon.
fn scroll_tubes(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    if k == 1 {
        pieces.extend(scroll_case(
            [0., 0.13, -0.3],
            s.next(-10., 10.),
            1.3,
            0.26,
            false,
            Paint::Leather,
        ));
        let yaw = s.next(15., 35.);
        pieces.extend(scroll_case(
            [-0.2, 0.13, 0.25],
            yaw,
            1.2,
            0.24,
            true,
            Paint::DarkWood,
        ));
        pieces.push(post(0.28, 0.14, [-0.9, 0.07, 0.6], Paint::Bronze));
    } else {
        let yaw = s.next(-8., 8.);
        pieces.extend(scroll_case(
            [0., 0.13, -0.14],
            yaw,
            1.4,
            0.26,
            false,
            Paint::Leather,
        ));
        pieces.extend(scroll_case(
            [0., 0.13, 0.14],
            yaw + 2.,
            1.3,
            0.26,
            true,
            Paint::Red,
        ));
        pieces.extend(scroll_case(
            [0.05, 0.36, 0.],
            yaw - 3.,
            1.2,
            0.24,
            false,
            Paint::Bark,
        ));
        pieces.extend(scroll_case(
            [0.3, 0.12, 0.9],
            s.next(50., 70.),
            1.1,
            0.24,
            true,
            Paint::DarkWood,
        ));
        pieces.push(post(0.28, 0.14, [-1.0, 0.07, 0.7], Paint::Bronze));
        let at = [-0.7, 0.09, -0.75];
        pieces.push(rod(0.18, 0.9, at, OLD_PAPER, 20., 0.));
        pieces.push(rod(0.2, 0.1, at, Paint::Red, 20., 0.));
    }
    pieces
}

/// A rune stroked in a cell `c` across at (x, z) on a face at `y`: three or four strokes, as tube
/// points.
fn rune(s: &mut Steady, [x, y, z]: [f64; 3], c: f64) -> Tube {
    let n = if s.next(0., 1.) < 0.5 { 3 } else { 4 };
    tube(
        (0..n)
            .map(|_| [x + s.next(-0.5, 0.5) * c, y, z + s.next(-0.5, 0.5) * c, 0.05])
            .collect(),
    )
}

/// Rune slates: tablets of slate with runes cut in them. The first is one whole, its runes worn
/// faint, and one cracked in two, a chip broken off beside it. The second is three stacked askew
/// and a fourth fallen against them, the top one's runes still glowing violet.
fn rune_slates(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let mut faded = vec![];
    let mut lit = vec![];
    let slab = [0.9, 0.12, 0.62];
    if k == 1 {
        pieces.push(cuboid(slab, [0., 0.06, 0.], Paint::Slate).turned([10., 0., 0.]));
        for i in 0..4 {
            let local = [-0.3 + i as f64 * 0.2, 0.13, 0.];
            faded.push(rune(s, turned_by(local, [10., 0., 0.]), 0.15));
        }
        let at = [0.2, 0.06, 0.85];
        pieces.push(
            cuboid([0.46, 0.12, 0.6], [at[0] - 0.27, 0.06, at[2]], Paint::Slate).turned([-20., 0., 0.]),
        );
        pieces.push(
            cuboid([0.4, 0.12, 0.6], [at[0] + 0.25, 0.06, at[2] + 0.1], Paint::Slate).turned([-12., 0., 3.]),
        );
        faded.push(rune(s, [at[0] - 0.3, 0.13, at[2]], 0.16));
        faded.push(rune(s, [at[0] + 0.25, 0.14, at[2] + 0.1], 0.16));
        pieces.push(dodecahedron([0.14, 0.1, 0.12], [0.75, 0.05, 1.2], Paint::Slate));
        pieces.push(dodecahedron([0.1, 0.1, 0.1], [0.9, 0.05, 0.95], Paint::Slate));
    } else {
        for i in 0..3 {
            let y = 0.06 + i as f64 * 0.12;
            let yaw = s.next(-15., 15.);
            pieces.push(
                cuboid(slab, [s.next(-0.06, 0.06), y, s.next(-0.05, 0.05)], Paint::Slate)
                    .turned([yaw, 0., 0.]),
            );
            if i < 2 {
                faded.push(rune(
                    s,
                    [0.36 * if i == 0 { 1. } else { -1. }, y + 0.01, 0.2],
                    0.12,
                ));
            }
        }
        for i in 0..4 {
            lit.push(rune(s, [-0.3 + i as f64 * 0.2, 0.37, 0.], 0.15));
        }
        // The fallen one leans on the stack's east side.
        pieces.push(cuboid([0.12, 0.9, 0.62], [0.72, 0.4, 0.05], Paint::Slate).turned([0., 0., 30.]));
        faded.push(tube(vec![
            [0.84, 0.25, 0.1, 0.05],
            [0.68, 0.55, 0.0, 0.05],
            [0.66, 0.5, 0.2, 0.05],
        ]));
    }
    pieces.push(tubes(&faded, FADED_RUNE, Section::POLE));
    if !lit.is_empty() {
        pieces.push(tubes(&lit, ARCANE, Section::POLE));
        pieces.push(motes([0.9, 0.8, 0.7], [0., 0.75, 0.], 4, "rise"));
    }
    pieces
}

/// An ink spill: a clay inkwell knocked on its side, its ink run out over a page and on across the
/// floor in a glossy black pool with spatters round it, the quill dropped in it, its nib black.
fn ink_spill() -> Made {
    let mut s = Steady::named("library/ink spill");
    let mut pieces = vec![
        sheet(&mut s, [0.35, 0.05], 0, 1.05, OLD_PAPER),
        patch(&mut s, 0.9, 0.6, [0.4, 0.11, 0.0], INK),
        patch(&mut s, 0.7, 0.5, [0.95, 0.025, -0.1], INK),
        rod(0.32, 0.3, [-0.15, 0.16, 0.], Paint::Clay, 10., 0.),
        rod(0.16, 0.12, [0.05, 0.12, -0.03], Paint::Clay, 10., 0.),
    ];
    for _ in 0..4 {
        let [x, z] = round(s.next(0.55, 1.0), s.next(-70., 70.));
        pieces.push(post(s.next(0.1, 0.16), 0.1, [x + 0.4, 0.03, z * 0.8], INK));
    }
    pieces.extend(quill([0.25, 0.1, 0.25], [1.3, 0.08, 0.6], INK));
    made("ink spill with quill", pieces)
}

/// Sealed letters: a bundle of folded letters tied with a red ribbon, a seal on the top one, and
/// three more spilled from it, one opened flat, its seal cracked in two.
fn sealed_letters() -> Made {
    let mut s = Steady::named("library/sealed letters");
    let papers = [OLD_PAPER, Paint::Cloth, BROWN_PAPER, OLD_PAPER, OLD_PAPER];
    let mut pieces = vec![];
    let yaw = 12.;
    for (i, &paper) in papers.iter().enumerate() {
        let y = 0.05 + i as f64 * 0.1;
        pieces.push(
            cuboid(
                [0.55, 0.1, 0.36],
                [s.next(-0.03, 0.03), y, s.next(-0.03, 0.03)],
                paper,
            )
            .turned([yaw + s.next(-8., 8.), 0., 0.]),
        );
    }
    let top = 0.05 + 4. * 0.1 + 0.05;
    pieces.push(post(
        0.14,
        0.1,
        turned_by([0.1, top + 0.02, 0.], [yaw, 0., 0.]),
        SEAL_WAX,
    ));
    let flat = [yaw, 0., 0.];
    pieces.push(cuboid([0.12, 0.1, 0.46], turned_by([-0.12, top, 0.], flat), Paint::Red).turned(flat));
    for side in [-1., 1.] {
        let at = turned_by([-0.12, top / 2., side * 0.21], flat);
        pieces.push(cuboid([0.12, top, 0.1], at, Paint::Red).turned(flat));
    }
    for x in [-0.2, -0.04] {
        pieces.push(sphere(
            [0.14, 0.1, 0.12],
            turned_by([x, top + 0.04, 0.], flat),
            Paint::Red,
        ));
    }
    for (i, (x, z)) in [(0.75, 0.3), (0.55, -0.6), (-0.6, 0.55)].into_iter().enumerate() {
        let paper = papers[i + 1];
        let yaw = s.next(0., 360.);
        pieces.push(cuboid([0.55, 0.1, 0.36], [x, 0.05, z], paper).turned([yaw, 0., 0.]));
        if i < 2 {
            pieces.push(post(0.14, 0.1, [x, 0.12, z], SEAL_WAX));
        }
    }
    // The opened letter, unfolded flat with its creases standing a little.
    let at = [-0.15, 0.04, -0.85];
    pieces.push(cuboid([0.72, 0.1, 0.36], [at[0], 0.06, at[2] - 0.18], OLD_PAPER).turned([0., 4., 0.]));
    pieces.push(cuboid([0.72, 0.1, 0.36], [at[0], 0.06, at[2] + 0.18], OLD_PAPER).turned([0., -4., 0.]));
    pieces.push(post(0.1, 0.1, [at[0] + 0.05, 0.12, at[2] + 0.02], SEAL_WAX));
    pieces.push(post(0.1, 0.1, [at[0] + 0.2, 0.12, at[2] + 0.1], SEAL_WAX));
    made("sealed letters", pieces)
}

/// A magnifier and spectacles left on a page: a brass-rimmed reading glass with a turned dark
/// handle, and a pair of wire spectacles folded beside it, one lens cracked out and lying by it.
fn magnifier_and_spectacles() -> Made {
    let mut s = Steady::named("library/magnifier and spectacles");
    let lens = [-0.1, 0.07, 0.];
    let mut pieces = vec![
        sheet(&mut s, [0., 0.1], 0, 1.15, OLD_PAPER),
        post(0.48, 0.1, lens, Paint::Bronze),
        post(0.38, 0.1, [lens[0], lens[1] + 0.02, lens[2]], Paint::Glass),
        rod(0.1, 0.1, [0.17, 0.07, 0.], Paint::Bronze, 0., 0.),
        rod(0.11, 0.42, [0.42, 0.07, 0.], Paint::DarkWood, 0., 0.),
        sphere([0.14, 0.13, 0.14], [0.66, 0.07, 0.], Paint::DarkWood),
    ];
    // The spectacles, folded: two rims, a bridge and the arms folded back behind them.
    let (l, r) = ([-0.12, 0.12, 0.42], [0.12, 0.12, 0.42]);
    let wire = vec![
        tube(vec![
            [-0.03, 0.12, 0.42, 0.05],
            [0., 0.14, 0.42, 0.05],
            [0.03, 0.12, 0.42, 0.05],
        ]),
        tube(vec![
            [-0.21, 0.12, 0.42, 0.05],
            [-0.22, 0.12, 0.52, 0.05],
            [0.1, 0.12, 0.55, 0.05],
        ]),
        tube(vec![
            [0.21, 0.12, 0.42, 0.05],
            [0.22, 0.12, 0.5, 0.05],
            [-0.08, 0.12, 0.53, 0.05],
        ]),
    ];
    pieces.push(tubes(&wire, Paint::Bronze, Section::POLE));
    pieces.push(post(0.21, 0.1, l, Paint::Bronze));
    pieces.push(post(0.21, 0.1, r, Paint::Bronze));
    pieces.push(post(0.16, 0.1, [l[0], l[1] + 0.02, l[2]], Paint::Glass));
    pieces.push(post(
        0.16,
        0.1,
        [r[0], r[1] + 0.005, r[2]],
        Paint::Fixed("#2a2622"),
    ));
    pieces.push(wedge([0.12, 0.1, 0.1], [0.36, 0.05, 0.62], Paint::Glass).turned([35., 0., 0.]));
    pieces.push(wedge([0.1, 0.1, 0.1], [0.42, 0.05, 0.52], Paint::Glass).turned([-60., 0., 0.]));
    made("magnifier and spectacles", pieces)
}

/// A notebook stack: worn notebooks of a scholar's own, piled askew, slips of paper sticking out
/// to keep places, a ribbon hanging from one, and a quill laid across the top.
fn notebook_stack() -> Made {
    let mut s = Steady::named("library/notebook stack");
    let covers = [
        Paint::Leather,
        Paint::Moss,
        Paint::DarkWood,
        Paint::Plum,
        Paint::Leather,
        Paint::Teal,
    ];
    let mut pieces = vec![];
    let mut y = 0.;
    for (i, &cover) in covers.iter().enumerate() {
        let t = s.next(0.12, 0.2);
        let w = s.next(0.55, 0.75);
        let d = w * s.next(0.66, 0.78);
        let yaw = s.next(-14., 14.);
        let at = [s.next(-0.05, 0.05), y + t / 2., s.next(-0.04, 0.04)];
        pieces.push(cuboid([w, t, d], at, cover).turned([yaw, 0., 0.]));
        pieces.push(
            cuboid(
                [w - 0.06, (t - 0.04).max(0.1), d + 0.02],
                [at[0] + 0.03, at[1], at[2]],
                OLD_PAPER,
            )
            .turned([yaw, 0., 0.]),
        );
        if i % 2 == 1 {
            let slip = turned_by([s.next(-0.15, 0.15), 0., d / 2. + 0.08], [yaw, 0., 0.]);
            let paper = if i == 3 { BROWN_PAPER } else { Paint::Cloth };
            pieces.push(
                cuboid([0.14, 0.1, 0.3], [at[0] + slip[0], at[1], at[2] + slip[2]], paper)
                    .turned([yaw, 0., 0.]),
            );
        }
        y += t;
    }
    pieces.push(tubes(
        &[tube(vec![
            [0.2, 0.42, 0.24, 0.05],
            [0.22, 0.38, 0.32, 0.05],
            [0.24, 0.1, 0.36, 0.05],
        ])],
        Paint::Red,
        Section::plank(2.),
    ));
    pieces.extend(quill([-0.35, y + 0.05, -0.12], [0.45, y + 0.07, 0.2], INK));
    made("notebook stack", pieces)
}

/// An hourglass on a desk: red wood ends on three turned brass posts, two glass bulbs, the sand
/// nearly all run down into the lower bulb and a little left in the top, a chip out of its foot.
fn hourglass() -> Made {
    let mut pieces = vec![
        post(0.5, 0.1, [0., 0.05, 0.], Paint::RedWood),
        post(0.42, 0.1, [0., 0.13, 0.], Paint::DarkWood),
        post(0.5, 0.1, [0., 1.0, 0.], Paint::RedWood),
        post(0.42, 0.1, [0., 0.92, 0.], Paint::DarkWood),
        sphere([0.36, 0.4, 0.36], [0., 0.36, 0.], Paint::Glass),
        sphere([0.36, 0.4, 0.36], [0., 0.7, 0.], Paint::Glass),
        post(0.1, 0.12, [0., 0.53, 0.], Paint::Glass),
        // The sand fills the lower bulb's bottom and a little of the top bulb's.
        dome([0.39, 0.17, 0.39], [0., 0.17, 0.], SAND),
        cone([0.24, 0.12, 0.24], [0., 0.57, 0.], SAND).turned([0., 180., 0.]),
    ];
    for i in 0..3 {
        let [x, z] = round(0.21, i as f64 * 120. + 30.);
        pieces.push(post(0.1, 0.78, [x, 0.53, z], Paint::Bronze));
        pieces.push(sphere([0.1, 0.1, 0.1], [x, 0.53, z], Paint::Bronze));
    }
    pieces.push(wedge([0.12, 0.1, 0.1], [0.24, 0.05, 0.1], Paint::Fixed("#c47a4a")).turned([30., 0., 0.]));
    made("hourglass", pieces)
}

/// A sealing wax kit: a shallow dark wood tray holding sticks of red wax, one burned short with
/// a melted end, a brass seal stamp standing by, a burned-out candle stub for warming the wax, red
/// drips on the tray's rim, and a letter beside it with its seal still soft.
fn sealing_wax_kit() -> Made {
    let mut pieces = vec![
        cuboid([1.0, 0.1, 0.6], [0., 0.05, 0.], Paint::DarkWood),
        cuboid([1.0, 0.16, 0.1], [0., 0.13, -0.25], Paint::DarkWood),
        cuboid([1.0, 0.16, 0.1], [0., 0.13, 0.25], Paint::DarkWood),
        cuboid([0.1, 0.16, 0.4], [-0.45, 0.13, 0.], Paint::DarkWood),
        cuboid([0.1, 0.16, 0.4], [0.45, 0.13, 0.], Paint::DarkWood),
        cuboid([0.55, 0.1, 0.1], [-0.08, 0.15, -0.12], SEAL_WAX).turned([3., 0., 0.]),
        cuboid([0.5, 0.1, 0.1], [-0.1, 0.15, 0.], SEAL_WAX).turned([-4., 0., 0.]),
        cuboid([0.24, 0.1, 0.1], [-0.25, 0.15, 0.12], SEAL_WAX).turned([10., 0., 0.]),
        sphere([0.13, 0.12, 0.13], [-0.12, 0.15, 0.12], SEAL_WAX),
        // The seal stamp.
        post(0.2, 0.1, [0.25, 0.15, 0.06], Paint::Bronze),
        post(0.1, 0.3, [0.25, 0.33, 0.06], Paint::DarkWood).tapered(0.8),
        sphere([0.16, 0.14, 0.16], [0.25, 0.5, 0.06], Paint::DarkWood),
        // The candle stub, burned out, in its pool.
        dome([0.26, 0.1, 0.26], [0.7, 0., -0.15], OLD_WAX),
        post(0.16, 0.14, [0.7, 0.07, -0.15], OLD_WAX),
        post(0.13, 0.1, [0.7, 0.15, -0.15], Paint::Char),
        // Drips on the rim and the floor.
        post(0.1, 0.1, [0.1, 0.22, 0.27], SEAL_WAX),
        post(0.12, 0.1, [0.15, 0.03, 0.42], SEAL_WAX),
        // The letter with its fresh seal.
        cuboid([0.55, 0.1, 0.36], [0.35, 0.05, 0.7], OLD_PAPER).turned([-15., 0., 0.]),
        post(0.16, 0.1, [0.38, 0.12, 0.7], SEAL_WAX),
    ];
    pieces.push(cuboid(
        [0.1, 0.1, 0.1],
        [0.38, 0.14, 0.7],
        Paint::Fixed("#b03028"),
    ));
    made("sealing wax kit", pieces)
}

/// Dust motes in a beam: a shaft of daylight falling from a high window, slanting down toward
/// -x, faint and hazy, motes of dust turning slowly in it, and a pale patch where it lands on the
/// floor. The second is wider.
fn dust_beam(s: &mut Steady, k: usize) -> Vec<Piece> {
    let w = [1.6, 3.][k - 1];
    let lean = 0.35;
    let mut pieces = vec![patch(s, w * 1.3, w * 1.1, [0., 0.01, 0.], SUNLIT)];
    for i in 0..3 {
        let y = 1.7 + i as f64 * 3.3;
        pieces.push(
            Piece::new("cloud", [w, 3.4, w], [y * lean, y, 0.], SUNLIGHT)
                .with("puff", json!("soft"))
                .with("count", json!(6 + 2 * k))
                .with("cycle", json!(14.0))
                .with("motion", json!("wander"))
                .with("sizes", json!([w * 0.9, w * 1.1]))
                .with("opacity", json!(0.14))
                .with("glow", json!(0.5)),
        );
        pieces.push(
            Piece::new("cloud", [w * 0.9, 3.4, w * 0.9], [y * lean, y, 0.], SUNLIGHT)
                .with("puff", json!("mote"))
                .with("count", json!(10 + 8 * k))
                .with("cycle", json!(10.0))
                .with("motion", json!("wander"))
                .with("sizes", json!([0.06, 0.05]))
                .with("opacity", json!(0.9))
                .with("glow", json!(0.8)),
        );
    }
    pieces
}

/// Turned `deg` about z through `pivot` (x, y): a point of an upright slate as it leans.
fn leaned([x, y, z]: [f64; 3], deg: f64, [px, py]: [f64; 2]) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    let [dx, dy] = [x - px, y - py];
    [px + dx * c - dy * s, py + dx * s + dy * c, z]
}

/// A chalk slate with diagrams: a framed slate board leaning against a wall, the wall at x = 0
/// and the board's foot out along +x. On it in chalk: a circle with a figure inside, arrows and
/// lines of notes, one corner half wiped to a grey smudge. Chalk stubs on its ledge and chalk
/// dust on the floor under it.
fn chalk_slate() -> Made {
    let mut s = Steady::named("library/chalk slate");
    let lean = 14.;
    let foot = [0.55, 0.];
    let face = 0.62;
    let up = |p: Piece| p.tipped(lean, foot);
    let mut pieces = vec![
        up(cuboid([0.1, 1.5, 2.0], [0.55, 1.0, 0.], Paint::Slate)),
        up(cuboid([0.14, 0.14, 2.24], [0.56, 0.2, 0.], Paint::RedWood)),
        up(cuboid([0.14, 0.14, 2.24], [0.56, 1.8, 0.], Paint::RedWood)),
        up(cuboid([0.14, 1.74, 0.14], [0.56, 1.0, -1.07], Paint::RedWood)),
        up(cuboid([0.14, 1.74, 0.14], [0.56, 1.0, 1.07], Paint::RedWood)),
        up(cuboid([0.3, 0.1, 2.0], [0.7, 0.3, 0.], Paint::RedWood)),
        up(cuboid([0.1, 0.5, 0.6], [0.56, 1.45, 0.65], SMUDGE)),
    ];
    let on = |y: f64, z: f64| leaned([face, y, z], lean, foot);
    let mut chalk = vec![];
    // The circle and a triangle in it.
    let (cy, cz, r) = (1.1, -0.45, 0.42);
    chalk.push(tube(
        (0..=16)
            .map(|i| {
                let (sn, cs) = (i as f64 * TAU / 16.).sin_cos();
                let [x, y, z] = on(cy + sn * r, cz + cs * r);
                [x, y, z, 0.03]
            })
            .collect(),
    ));
    chalk.push(tube(
        [90., 210., 330., 90.]
            .iter()
            .map(|a: &f64| {
                let (sn, cs) = a.to_radians().sin_cos();
                let [x, y, z] = on(cy + sn * r, cz + cs * r);
                [x, y, z, 0.03]
            })
            .collect(),
    ));
    // An arrow out to the notes.
    for pts in [
        [(1.1, 0.0), (1.25, 0.3)],
        [(1.25, 0.3), (1.18, 0.22)],
        [(1.25, 0.3), (1.29, 0.2)],
    ] {
        chalk.push(tube(
            pts.iter()
                .map(|&(y, z)| {
                    let [x, y, z] = on(y, z);
                    [x, y, z, 0.03]
                })
                .collect(),
        ));
    }
    // Lines of notes, short wavering strokes.
    for row in 0..4 {
        let y = 1.55 - row as f64 * 0.17;
        let z0 = if row < 2 { 0.38 } else { 0.05 };
        let mut z = z0;
        while z < 0.9 {
            let long = s.next(0.08, 0.2);
            let [ax, ay, az] = on(y, z);
            let [bx, by, bz] = on(y + s.next(-0.02, 0.02), z + long);
            chalk.push(tube(vec![[ax, ay, az, 0.03], [bx, by, bz, 0.03]]));
            z += long + 0.06;
        }
    }
    pieces.push(tubes(&chalk, CHALK, Section::POLE));
    pieces.push(up(cuboid([0.1, 0.1, 0.24], [0.75, 0.38, -0.5], CHALK)));
    pieces.push(up(cuboid([0.1, 0.1, 0.12], [0.75, 0.38, 0.3], CHALK)));
    pieces.push(patch(&mut s, 0.8, 1.6, [1.0, 0.02, 0.], Paint::Fixed("#a8a8a2")));
    pieces.push(cuboid([0.1, 0.1, 0.18], [1.2, 0.05, -0.4], CHALK).turned([30., 0., 0.]));
    made("chalk slate", pieces)
}
