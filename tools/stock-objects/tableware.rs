//! What's set out on tables and shelves: plates, bowls, cups and bottles, food, pots and pans,
//! candles and lanterns, books and scrolls, jugs, pots, urns and plants. Each keeps its old size
//! and how it blocks: most are walked through and seen past.

use crate::furniture::yawed;
use crate::kit::*;
use serde_json::json;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "tableware";

/// Inside a pot's mouth, unlit.
const DARK: Paint = Paint::Fixed("#2a2622");
/// A lantern's lit glass.
const LIT: Paint = Paint::Shining("#f0d890", 85);
/// Pink petals.
const PINK: Paint = Paint::Fixed("#c84a70");
/// Cheese where it's cut.
const CUT_CHEESE: Paint = Paint::Fixed("#f0d48a");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        cauldron(),
        candelabra().see_through(),
        cooking_tripod().see_through(),
        potted_plant(),
        window_box().see_through(),
    ];
    for m in [
        book(),
        bowl_of_stew(),
        bread_basket(),
        bread_loaf(),
        candle(),
        candle_dish(),
        chandelier(),
        clay_jug(),
        cooking_pot(),
        fish_on_a_plate(),
        fruit_bowl(),
        frying_pan(),
        goblet(),
        ham_hock(),
        hand_lantern(),
        hanging_lantern(),
        inkwell_and_quill(),
        oil_lamp(),
        open_book(),
        plate(),
        scroll(),
        tankard(),
        vase_of_flowers(),
        wheel_of_cheese(),
        wine_bottle(),
        wooden_bowl(),
        wooden_mug(),
    ] {
        all.push(m.walk_through().see_through());
    }
    for m in set(NAME, "book piles", 4, |_, k| {
        let mut pieces = vec![];
        for &[w, h, d, x, y, z, yaw, c] in BOOKS[k - 1] {
            pieces.extend(lying_book([w, h, d], [x, y, z], yaw, COVERS[c as usize]));
        }
        pieces
    }) {
        all.push(m.first(&COVERS).walk_through().see_through());
    }
    for m in set(NAME, "bottles", 4, |_, k| {
        let mut pieces = vec![];
        for &[h, x, z, c] in BOTTLES[k - 1] {
            pieces.extend(bottle(0.42, h + 0.45, [x, z], GLASSES[c as usize]));
        }
        pieces
    }) {
        all.push(m.first(&GLASSES).walk_through().see_through());
    }
    for m in set(NAME, "clay pots", 5, |_, k| {
        let mut pieces = vec![];
        for &[d, h, x, z, c] in POTS[k - 1] {
            pieces.extend(pot(d, h, [x, z], [Paint::Clay, Paint::Brick][c as usize]));
        }
        pieces
    }) {
        all.push(m.first(&[Paint::Clay, Paint::Brick]));
    }
    for m in set(NAME, "scroll piles", 3, |_, k| {
        let mut pieces = vec![];
        for &[long, x, y, z, yaw, c] in SCROLLS[k - 1] {
            pieces.extend(rolled(long, [x, y, z], yaw, c > 0.5));
        }
        pieces
    }) {
        all.push(
            m.first(&[Paint::Cloth, Paint::Canvas, Paint::Red])
                .walk_through()
                .see_through(),
        );
    }
    for m in set(NAME, "urns", 5, |_, k| {
        urn([1., 0.834, 0.877, 0.846, 0.985][k - 1], k == 2 || k == 5)
    }) {
        all.push(m.first(&[Paint::Leather, Paint::Char]));
    }
    all
}

/// Book covers, in order: red, blue, green.
const COVERS: [Paint; 3] = [Paint::Red, Paint::Blue, Paint::Moss];
/// Bottle glass: green, amber.
const GLASSES: [Paint; 2] = [Paint::Brew, Paint::Copper];

/// A closed book `[w, h, d]` lying at `at`, turned `yaw`: its cover, the page edges showing at
/// its fore-edge, a rounded spine.
fn lying_book([w, h, d]: [f64; 3], [x, y, z]: [f64; 3], yaw: f64, cover: Paint) -> Vec<Piece> {
    let [px, pz] = yawed([0.05, 0.], yaw);
    vec![
        cuboid([w, h, d], [x, y, z], cover).turned([yaw, 0., 0.]),
        cuboid(
            [w - 0.04, (h - 0.07).max(0.1), d - 0.08],
            [x + px, y, z + pz],
            Paint::Cloth,
        )
        .turned([yaw, 0., 0.]),
    ]
}

fn book() -> Made {
    let mut pieces = lying_book([0.9, 0.2, 1.2], [0., 0.1, 0.], 0., Paint::Red);
    pieces.push(zrod(0.21, 1.2, [-0.42, 0.105, 0.], Paint::Red));
    pieces.push(cuboid([0.92, 0.21, 0.12], [0., 0.1, 0.35], Paint::Gold));
    made("book", pieces).first(&[Paint::Red, Paint::Cloth, Paint::Gold])
}

/// A bottle `t` tall standing at `[x, z]`: its body, a sloped shoulder, a neck with a lip, a cork.
fn bottle(d: f64, t: f64, [x, z]: [f64; 2], glass: Paint) -> Vec<Piece> {
    vec![
        post(d, t * 0.56, [x, t * 0.28, z], glass),
        cone([d, t * 0.14, d], [x, t * 0.63, z], glass),
        post((d * 0.34).max(0.12), t * 0.24, [x, t * 0.8, z], glass),
        post((d * 0.3).max(0.1), 0.1, [x, t - 0.05, z], Paint::PaleWood),
    ]
}

fn wine_bottle() -> Made {
    let mut pieces = bottle(0.5, 1.7, [0., 0.], Paint::Brew);
    pieces.push(post(0.52, 0.36, [0., 0.5, 0.], Paint::Cloth));
    pieces.push(post(0.2, 0.14, [0., 1.5, 0.], Paint::Gold));
    made("wine bottle", pieces).first(&[Paint::Brew, Paint::Cloth, Paint::Gold])
}

/// A turned wooden bowl, 1 ft across its top, with its dark inside.
fn bowl() -> Vec<Piece> {
    vec![
        post(0.7, 0.36, [0., 0.18, 0.], Paint::Wood)
            .tapered(1.43)
            .wearing(Material::Grain, 0.4),
        post(1., 0.1, [0., 0.36, 0.], Paint::Wood),
        post(0.82, 0.1, [0., 0.37, 0.], Paint::DarkWood),
    ]
}

fn wooden_bowl() -> Made {
    made("wooden bowl", bowl()).first(&[Paint::Wood, Paint::DarkWood])
}

/// A bowl of stew with chunks of meat and carrot, a wooden spoon in it.
fn bowl_of_stew() -> Made {
    let mut pieces = bowl();
    pieces.pop();
    pieces.push(post(0.84, 0.1, [0., 0.37, 0.], Paint::Leather));
    for (k, paint) in [Paint::Meat, Paint::Gourd, Paint::Meat, Paint::Gourd]
        .into_iter()
        .enumerate()
    {
        let a = k as f64 * 1.6 + 0.4;
        pieces.push(sphere(
            [0.14, 0.1, 0.14],
            [a.cos() * 0.25, 0.42, a.sin() * 0.25],
            paint,
        ));
    }
    pieces.push(rod(0.1, 0.8, [0.25, 0.43, 0.08], Paint::PaleWood, 20., 6.));
    made("bowl of stew", pieces).first(&[Paint::Wood, Paint::Leather, Paint::Gourd])
}

/// A wicker basket of three loaves, a cloth tucked under them.
fn bread_basket() -> Made {
    let pieces = vec![
        post(1.4, 0.5, [0., 0.25, 0.], Paint::Straw)
            .tapered(1.25)
            .wearing(Material::Thatch, 0.4),
        post(1.85, 0.14, [0., 0.52, 0.], Paint::OldStraw),
        cuboid([1., 0.1, 1.], [0.2, 0.56, 0.1], Paint::Cloth).turned([30., 4., 6.]),
        loaf([0.8, 0.4, 0.4], [-0.4, 0.7, 0.2], -36.),
        loaf([0.8, 0.4, 0.4], [0.3, 0.7, -0.2], 27.),
        loaf([0.8, 0.4, 0.4], [0., 0.7, 0.4], 0.),
    ];
    made("bread basket", pieces).first(&[Paint::Straw, Paint::Food, Paint::Cloth])
}

fn loaf(size: [f64; 3], at: [f64; 3], yaw: f64) -> Piece {
    sphere(size, at, Paint::Food).turned([yaw, 0., 0.])
}

/// A loaf with three pale slashes across its crust.
fn bread_loaf() -> Made {
    let mut pieces = vec![loaf([1.2, 0.5, 0.6], [0., 0.22, 0.], 0.)];
    for x in [-0.3, 0., 0.3] {
        pieces.push(cuboid([0.1, 0.1, 0.36], [x, 0.43, 0.], Paint::Canvas).turned([30., 0., 0.]));
    }
    made("bread loaf", pieces).first(&[Paint::Food, Paint::Canvas])
}

/// A wax candle `h` tall standing at `at`: its wax, a drip, a wick.
fn wax(h: f64, [x, y, z]: [f64; 3]) -> Vec<Piece> {
    vec![
        post(0.2, h, [x, y + h / 2., z], Paint::Cloth),
        sphere([0.24, 0.12, 0.24], [x, y + h - 0.04, z], Paint::Cloth),
        post(0.1, 0.1, [x, y + h + 0.04, z], Paint::Char),
    ]
}

fn candle() -> Made {
    let mut pieces = vec![post(0.36, 0.1, [0., 0.05, 0.], Paint::Cloth)];
    pieces.extend(wax(0.8, [0., 0., 0.]));
    pieces.push(flame(
        [0.16, 0.3, 0.16],
        [0., 1., 0.],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &CANDLE,
    ));
    made("candle", pieces).first(&[Paint::Cloth, Paint::Char]).with(
        "light",
        json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0, 0.9, 0]}),
    )
}

/// A ring `d` across, of rod `t` thick, in the x-y plane (`upright`) or level.
fn ring(d: f64, t: f64, [x, y, z]: [f64; 3], upright: bool) -> Tube {
    tube(
        (0..=16)
            .map(|k| {
                let a = k as f64 * TAU / 16.;
                let [u, v] = [a.cos() * d / 2., a.sin() * d / 2.];
                if upright {
                    [x + u, y + v, z, t / 2.]
                } else {
                    [x + u, y, z + v, t / 2.]
                }
            })
            .collect(),
    )
}

/// A candle in a brass dish with a finger ring.
fn candle_dish() -> Made {
    let mut pieces = vec![
        post(0.7, 0.1, [0., 0.05, 0.], Paint::Bronze),
        tubes(
            &[
                ring(0.7, 0.1, [0., 0.1, 0.], false),
                ring(0.26, 0.1, [0.45, 0.17, 0.], true),
            ],
            Paint::Bronze,
            Section::POLE,
        ),
    ];
    pieces.extend(wax(0.5, [0., 0.1, 0.]));
    pieces.push(flame(
        [0.16, 0.3, 0.16],
        [0., 0.8, 0.],
        "#ffc23a",
        4,
        0.03,
        1.6,
        &CANDLE_DISH,
    ));
    made("candle dish", pieces)
        .first(&[Paint::Bronze, Paint::Cloth])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0, 0.7, 0]}))
}

/// A brass candelabra: a domed foot, a stem with a knop, an arm of three cups, three candles.
fn candelabra() -> Made {
    let mut pieces = vec![
        post(1., 0.12, [0., 0.06, 0.], Paint::Bronze),
        sphere([0.7, 0.4, 0.7], [0., 0.15, 0.], Paint::Bronze),
        post(0.15, 2.9, [0., 1.5, 0.], Paint::Bronze),
        sphere([0.32, 0.32, 0.32], [0., 1.6, 0.], Paint::Gold),
        tubes(
            &[tube(vec![
                [-1., 3.0, 0., 0.05],
                [-0.9, 2.85, 0., 0.05],
                [-0.5, 2.78, 0., 0.05],
                [0., 2.9, 0., 0.05],
                [0.5, 2.78, 0., 0.05],
                [0.9, 2.85, 0., 0.05],
                [1., 3.0, 0., 0.05],
            ])],
            Paint::Bronze,
            Section::POLE,
        ),
    ];
    for x in [-1., 0., 1.] {
        pieces.push(post(0.34, 0.12, [x, 3.0, 0.], Paint::Gold));
        pieces.extend(wax(0.55, [x, 3.0, 0.]));
    }
    pieces.push(flame(
        [2.16, 0.3, 0.16],
        [0., 3.8, 0.],
        "#ffc23a",
        4,
        0.03,
        1.6,
        &CANDELABRA,
    ));
    made("candelabra", pieces)
        .first(&[Paint::Bronze, Paint::Gold, Paint::Cloth])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 18, "strength": 0.45, "at": [-1, 3.75, 0], "also": [[0, 3.75, 0], [1, 3.75, 0]]}))
}

/// A cast iron cauldron on three feet: a bellied pot, a rolled rim, two lugs, green brew
/// bubbling in it.
fn cauldron() -> Made {
    let mut pieces = vec![
        sphere([3., 2.4, 3.], [0., 1.3, 0.], Paint::Iron),
        post(3.04, 0.14, [0., 1.5, 0.], Paint::Worn),
        post(2.4, 0.2, [0., 2.4, 0.], Paint::Iron),
        post(2.6, 0.14, [0., 2.48, 0.], Paint::Iron),
        post(2.1, 0.1, [0., 2.53, 0.], Paint::Brew),
        cuboid([0.3, 0.3, 0.5], [-1.3, 2.25, 0.], Paint::Iron),
        cuboid([0.3, 0.3, 0.5], [1.3, 2.25, 0.], Paint::Iron),
    ];
    for a in [0., 120., 240.] {
        let [x, z] = yawed([1., 0.], a);
        pieces.push(post(0.34, 0.5, [x, 0.25, z], Paint::Iron).tapered(0.7));
    }
    for (x, z, d) in [(0.3, 0.2, 0.3), (-0.4, -0.3, 0.22), (0.1, -0.5, 0.16)] {
        pieces.push(sphere(
            [d, (d * 0.6).max(0.1), d],
            [x, 2.56, z],
            Paint::PaleLeaves,
        ));
    }
    made("cauldron", pieces).first(&[Paint::Iron, Paint::Brew, Paint::Worn])
}

/// A brass chandelier: a chain, a hoop on three crossed bars, six cups and candles.
fn chandelier() -> Made {
    let mut pieces = vec![
        post(0.4, 0.1, [0., 11.35, 0.], Paint::Iron),
        post(0.1, 2.3, [0., 10.2, 0.], Paint::Iron),
        tubes(
            &[
                ring(0.3, 0.1, [0., 9.1, 0.], true),
                ring(3.1, 0.14, [0., 9.07, 0.], false),
            ],
            Paint::Bronze,
            Section::POLE,
        ),
        sphere([0.45, 0.4, 0.45], [0., 9.07, 0.], Paint::Gold),
    ];
    for yaw in [0., 60., 120.] {
        pieces.push(cuboid([3.1, 0.1, 0.1], [0., 9.07, 0.], Paint::Bronze).turned([yaw, 0., 0.]));
    }
    for k in 0..6 {
        let [x, z] = yawed([1.5, 0.], -(k as f64) * 60.);
        pieces.push(post(0.32, 0.12, [x, 9.17, z], Paint::Gold));
        pieces.push(post(0.2, 0.46, [x, 9.4, z], Paint::Cloth));
    }
    pieces.push(flame(
        [3.16, 0.37, 2.76],
        [0., 9.8, 0.],
        "#ffc23a",
        4,
        0.03,
        1.6,
        &CHANDELIER,
    ));
    made("chandelier", pieces)
        .first(&[Paint::Bronze, Paint::Gold, Paint::Cloth])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 26, "strength": 0.35, "at": [1.5, 9.8, 0], "also": [[0.75, 9.8, 1.3], [-0.75, 9.8, 1.3], [-1.5, 9.8, 0], [-0.75, 9.8, -1.3], [0.75, 9.8, -1.3]]}))
}

/// A clay jug: a round belly with a glazed band, a flared neck, a handle.
fn clay_jug() -> Made {
    let pieces = vec![
        post(0.7, 0.12, [0., 0.06, 0.], Paint::Clay),
        sphere([1.2, 1.2, 1.2], [0., 0.6, 0.], Paint::Clay),
        post(1.2, 0.16, [0., 0.7, 0.], Paint::Brick),
        post(0.42, 0.5, [0., 1.3, 0.], Paint::Clay).tapered(1.3),
        post(0.6, 0.1, [0., 1.55, 0.], Paint::Clay),
        cuboid([0.2, 0.1, 0.16], [-0.32, 1.55, 0.], Paint::Clay),
        tubes(
            &[tube(vec![
                [0.25, 1.42, 0., 0.06],
                [0.55, 1.38, 0., 0.06],
                [0.68, 1.1, 0., 0.06],
                [0.55, 0.8, 0., 0.06],
            ])],
            Paint::Clay,
            Section::POLE,
        ),
    ];
    made("clay jug", pieces).first(&[Paint::Clay, Paint::Brick])
}

/// A clay pot `d` across and `h` tall at `[x, z]`: a swelling belly, a shoulder, a neck, a lip,
/// its dark mouth.
fn pot(d: f64, h: f64, [x, z]: [f64; 2], paint: Paint) -> Vec<Piece> {
    vec![
        post(d * 0.7, h * 0.5, [x, h * 0.25, z], paint).tapered(1.43),
        post(d, h * 0.3, [x, h * 0.65, z], paint).tapered(0.62),
        post(d * 0.6, h * 0.14, [x, h * 0.86, z], paint),
        post(d * 0.72, 0.1, [x, h - 0.05, z], paint),
        post(d * 0.46, 0.1, [x, h - 0.04, z], DARK),
    ]
}

/// An iron cooking pot with a rim, two loop handles, a band round its foot.
fn cooking_pot() -> Made {
    let pieces = vec![
        post(1.6, 1.1, [0., 0.55, 0.], Paint::Iron),
        post(1.64, 0.12, [0., 0.3, 0.], Paint::Worn),
        post(1.72, 0.1, [0., 1.14, 0.], Paint::Iron),
        post(1.4, 0.1, [0., 1.16, 0.], Paint::Food),
        tubes(
            &[
                ring(0.4, 0.1, [-0.9, 0.95, 0.], true),
                ring(0.4, 0.1, [0.9, 0.95, 0.], true),
            ],
            Paint::Iron,
            Section::POLE,
        ),
    ];
    made("cooking pot", pieces).first(&[Paint::Iron, Paint::Worn, Paint::Food])
}

/// Three poles lashed at the top, a pot hung from them on a chain.
fn cooking_tripod() -> Made {
    let mut pieces = vec![
        post(0.14, 4.4, [0.55, 2., 0.], Paint::DarkWood).turned([180., 0., 14.]),
        post(0.14, 4.4, [-0.28, 2., 0.48], Paint::DarkWood).turned([60., 0., 14.]),
        post(0.14, 4.4, [-0.28, 2., -0.48], Paint::DarkWood).turned([-60., 0., 14.]),
        post(0.32, 0.3, [0., 3.95, 0.], Paint::Rope),
        post(0.1, 1.3, [0., 2.45, 0.], Paint::Worn),
        post(1.5, 0.9, [0., 1.3, 0.], Paint::Iron),
        post(1.6, 0.12, [0., 1.75, 0.], Paint::Iron),
        tubes(
            &[tube(vec![
                [-0.75, 1.75, 0., 0.05],
                [-0.4, 2.1, 0., 0.05],
                [0., 1.85 + 0.35, 0., 0.05],
                [0.4, 2.1, 0., 0.05],
                [0.75, 1.75, 0., 0.05],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
    ];
    pieces.push(post(1.3, 0.1, [0., 1.77, 0.], Paint::Food));
    made("cooking tripod", pieces).first(&[Paint::DarkWood, Paint::Iron, Paint::Rope])
}

/// A tin plate: its well and rolled rim.
fn dish(d: f64) -> Vec<Piece> {
    vec![
        post(d - 0.12, 0.1, [0., 0.05, 0.], Paint::Worn),
        tubes(
            &[ring(d - 0.1, 0.1, [0., 0.08, 0.], false)],
            Paint::Worn,
            Section::POLE,
        ),
    ]
}

fn plate() -> Made {
    made("plate", dish(1.)).first(&[Paint::Worn])
}

/// A fish on a tin plate: its body, a tail, an eye, a sprig and a slice of lemon.
fn fish_on_a_plate() -> Made {
    let mut pieces = dish(1.3);
    pieces.extend([
        sphere([1., 0.2, 0.34], [0., 0.14, 0.], Paint::Fish),
        wedge([0.3, 0.1, 0.34], [0.58, 0.13, 0.], Paint::Fish).turned([0., 0., -90.]),
        sphere([0.1, 0.1, 0.1], [-0.36, 0.18, 0.12], Paint::Char),
        sphere([0.24, 0.1, 0.18], [-0.35, 0.12, 0.38], Paint::Leaves),
        post(0.22, 0.1, [0.2, 0.12, 0.38], Paint::Gold),
    ]);
    made("fish on a plate", pieces).first(&[Paint::Worn, Paint::Fish, Paint::Leaves])
}

/// A wooden bowl on a foot, heaped with apples and pears, a stalk and leaf on top.
fn fruit_bowl() -> Made {
    let mut pieces = vec![
        post(0.6, 0.12, [0., 0.06, 0.], Paint::DarkWood),
        post(1., 0.32, [0., 0.27, 0.], Paint::Wood)
            .tapered(1.6)
            .wearing(Material::Grain, 0.4),
    ];
    for (x, z, pear) in [
        (0., 0., false),
        (0.35, 0.2, true),
        (-0.35, 0.15, false),
        (0.05, -0.4, true),
        (-0.3, -0.25, false),
    ] {
        let size = if pear { [0.4, 0.5, 0.4] } else { [0.45, 0.42, 0.45] };
        pieces.push(sphere(
            size,
            [x, 0.52, z],
            if pear { Paint::Gold } else { Paint::Red },
        ));
    }
    pieces.push(sphere([0.42, 0.5, 0.42], [0., 0.75, 0.], Paint::Gold));
    pieces.push(post(0.1, 0.12, [0., 1.0, 0.], Paint::DarkWood));
    pieces.push(sphere([0.2, 0.1, 0.12], [0.1, 1.0, 0.], Paint::Leaves));
    made("fruit bowl", pieces).first(&[Paint::Wood, Paint::Red, Paint::Gold])
}

/// An iron frying pan with a wooden grip on its handle.
fn frying_pan() -> Made {
    let pieces = vec![
        post(1.1, 0.1, [0., 0.05, 0.], Paint::Iron),
        tubes(
            &[ring(1.05, 0.1, [0., 0.1, 0.], false)],
            Paint::Iron,
            Section::POLE,
        ),
        rod(0.12, 0.8, [0.95, 0.1, 0.], Paint::Iron, 0., 0.),
        rod(0.16, 0.6, [1.6, 0.1, 0.], Paint::DarkWood, 0., 0.),
    ];
    made("frying pan", pieces).first(&[Paint::Iron, Paint::DarkWood])
}

/// A gilt goblet: a foot, a stem with a knop, a flared cup of wine, a red stone set in it.
fn goblet() -> Made {
    let pieces = vec![
        post(0.45, 0.1, [0., 0.05, 0.], Paint::Gold),
        post(0.12, 0.5, [0., 0.33, 0.], Paint::Gold),
        sphere([0.2, 0.16, 0.2], [0., 0.38, 0.], Paint::Gold),
        post(0.36, 0.5, [0., 0.85, 0.], Paint::Gold).tapered(1.6),
        post(0.62, 0.1, [0., 1.13, 0.], Paint::Gold),
        post(0.5, 0.1, [0., 1.14, 0.], Paint::Berry),
        sphere([0.14, 0.14, 0.1], [0., 0.85, 0.25], Paint::Red),
    ];
    made("goblet", pieces).first(&[Paint::Gold, Paint::Berry, Paint::Red])
}

/// A roast ham hock: its browned meat, a fat cap, the bone poking out with its knuckle.
fn ham_hock() -> Made {
    let pieces = vec![
        sphere([1.2, 0.78, 0.9], [0., 0.39, 0.], Paint::Meat),
        sphere([0.9, 0.4, 0.7], [-0.1, 0.62, 0.], Paint::Food),
        rod(0.2, 0.55, [0.65, 0.55, 0.], Paint::Bone, 0., 35.),
        sphere([0.3, 0.26, 0.3], [0.88, 0.75, 0.], Paint::Bone),
    ];
    made("ham hock", pieces).first(&[Paint::Meat, Paint::Food, Paint::Bone])
}

/// A hand lantern: a base, four bars round its lit glass, a cone cap with a ring on top.
fn hand_lantern() -> Made {
    let mut pieces = vec![
        post(0.8, 0.12, [0., 0.06, 0.], Paint::Iron),
        post(0.6, 0.9, [0., 0.6, 0.], LIT),
        post(0.74, 0.1, [0., 1.08, 0.], Paint::Iron),
        cone([0.9, 0.3, 0.9], [0., 1.25, 0.], Paint::Iron),
    ];
    for a in [0., 90., 180., 270.] {
        let [x, z] = yawed([0.35, 0.], a);
        pieces.push(post(0.1, 1., [x, 0.6, z], Paint::Iron));
    }
    pieces.push(flame(
        [0.18, 0.4, 0.18],
        [0., 0.4, 0.],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &HAND_LANTERN,
    ));
    made("hand lantern", pieces).first(&[Paint::Iron]).with(
        "light",
        json!({"color": "#ffb86b", "motion": "steady", "radius": 28, "strength": 1, "at": [0, 0.55, 0]}),
    )
}

/// A lantern hung on a chain from a ceiling plate: cap, bars, lit glass, a base with a drop.
fn hanging_lantern() -> Made {
    let mut pieces = vec![
        post(0.4, 0.1, [0., 9.55, 0.], Paint::Iron),
        post(0.1, 1.5, [0., 8.8, 0.], Paint::Iron),
        tubes(
            &[ring(0.24, 0.1, [0., 8.15, 0.], true)],
            Paint::Iron,
            Section::POLE,
        ),
        cone([1., 0.35, 1.], [0., 7.97, 0.], Paint::Iron),
        post(0.42, 0.9, [0., 7.3, 0.], LIT),
        post(0.9, 0.1, [0., 6.79, 0.], Paint::Iron),
        cone([0.3, 0.3, 0.3], [0., 6.6, 0.], Paint::Iron).turned([0., 180., 0.]),
    ];
    for [x, z] in [[0.18, 0.18], [-0.18, 0.18], [-0.18, -0.18], [0.18, -0.18]] {
        pieces.push(post(0.1, 1., [x, 7.3, z], Paint::Iron));
    }
    pieces.push(flame(
        [0.24, 0.4, 0.24],
        [0., 7.1, 0.],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &HANGING_LANTERN,
    ));
    made("hanging lantern", pieces).first(&[Paint::Iron]).with(
        "light",
        json!({"color": "#ffb86b", "motion": "steady", "radius": 28, "strength": 1, "at": [0, 7.3, 0]}),
    )
}

/// A squat inkwell with a quill leaning in it.
fn inkwell_and_quill() -> Made {
    let dir = [25f64.to_radians().sin(), 25f64.to_radians().cos()];
    let along = |t: f64| [dir[0] * t, 0.2 + dir[1] * t, 0.];
    let pieces = vec![
        post(0.42, 0.26, [0., 0.13, 0.], Paint::Slate).tapered(0.8),
        post(0.24, 0.1, [0., 0.29, 0.], Paint::Slate),
        post(0.16, 0.1, [0., 0.3, 0.], Paint::Fixed("#22221f")),
        post(0.1, 1.2, along(0.6), Paint::Bone).turned([0., 0., -25.]),
        cuboid([0.24, 0.7, 0.1], along(0.82), Paint::Silk).turned([0., 0., -25.]),
    ];
    made("inkwell and quill", pieces).first(&[Paint::Slate, Paint::Silk, Paint::Bone])
}

/// A clay oil lamp: a flat round body, a spout with its flame, a filling hole, a loop handle.
fn oil_lamp() -> Made {
    let pieces = vec![
        sphere([0.8, 0.3, 0.5], [0., 0.15, 0.], Paint::Clay),
        post(0.3, 0.1, [0., 0.04, 0.], Paint::Clay),
        rod(0.16, 0.3, [0.36, 0.2, 0.], Paint::Clay, 0., 15.),
        post(0.18, 0.1, [-0.05, 0.27, 0.], DARK),
        tubes(
            &[tube(vec![
                [-0.3, 0.2, 0., 0.05],
                [-0.5, 0.28, 0., 0.05],
                [-0.48, 0.12, 0., 0.05],
                [-0.36, 0.08, 0., 0.05],
            ])],
            Paint::Clay,
            Section::POLE,
        ),
        flame(
            [0.2, 0.4, 0.2],
            [0.4, 0.4, 0.],
            "#ffc23a",
            3,
            0.03,
            1.6,
            &OIL_LAMP,
        ),
    ];
    made("oil lamp", pieces).first(&[Paint::Clay]).with(
        "light",
        json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.9, "at": [0.4, 0.35, 0]}),
    )
}

/// A book lying open: its cover, a spine, two pages rising to the gutter with lines of text, a
/// ribbon marker.
fn open_book() -> Made {
    let mut pieces = vec![
        cuboid([1.8, 0.1, 1.2], [0., 0.03, 0.], Paint::Leather),
        zrod(0.12, 1.2, [0., 0.06, 0.], Paint::Leather),
        cuboid([0.85, 0.1, 1.1], [-0.44, 0.09, 0.], Paint::Cloth).turned([0., 0., -3.]),
        cuboid([0.85, 0.1, 1.1], [0.44, 0.09, 0.], Paint::Cloth).turned([0., 0., 3.]),
        cuboid([0.1, 0.1, 0.4], [0.1, 0.06, 0.72], Paint::Red),
    ];
    for side in [-1., 1.] {
        for z in [-0.3, 0., 0.3] {
            pieces.push(
                cuboid([0.55, 0.1, 0.1], [side * 0.45, 0.1, z], Paint::Ash).turned([0., 0., side * 3.]),
            );
        }
    }
    made("open book", pieces).first(&[Paint::Cloth, Paint::Leather, Paint::Red])
}

/// A clay pot of leaves, its rim and soil showing.
fn potted_plant() -> Made {
    let pieces = vec![
        post(0.9, 0.95, [0., 0.48, 0.], Paint::Clay).tapered(1.3),
        post(1.3, 0.2, [0., 1.0, 0.], Paint::Clay),
        post(1.1, 0.1, [0., 1.08, 0.], Paint::Soil),
        sphere([1.5, 1.3, 1.5], [0., 1.7, 0.], Paint::Leaves),
        sphere([0.9, 0.9, 0.9], [0.5, 2.3, 0.2], Paint::Leaves),
        sphere([0.8, 0.8, 0.8], [-0.45, 2.15, -0.3], Paint::PaleLeaves),
        sphere([0.7, 0.6, 0.7], [-0.2, 2.35, 0.45], Paint::Leaves),
        sphere([0.6, 0.5, 0.6], [0.55, 1.6, -0.5], Paint::PaleLeaves),
    ];
    made("potted plant", pieces).first(&[Paint::Clay, Paint::Leaves, Paint::PaleLeaves])
}

/// A rolled scroll `long` long at `at`, turned `yaw`: the paper, its roller ends, a tie. An old
/// one is darker parchment with a red tie.
fn rolled(long: f64, at: [f64; 3], yaw: f64, old: bool) -> Vec<Piece> {
    let paper = if old { Paint::Canvas } else { Paint::Cloth };
    let tie = if old { Paint::Red } else { Paint::Rope };
    vec![
        rod(0.28, long, at, paper, yaw, 0.),
        rod(0.12, long + 0.2, at, Paint::DarkWood, yaw, 0.),
        rod(0.3, 0.12, at, tie, yaw, 0.),
    ]
}

fn scroll() -> Made {
    made("scroll", rolled(1.6, [0., 0.15, 0.], 0., false)).first(&[
        Paint::Cloth,
        Paint::DarkWood,
        Paint::Rope,
    ])
}

/// A pewter tankard of ale: two bands, foam, a loop handle.
fn tankard() -> Made {
    let pieces = vec![
        post(0.6, 0.86, [0., 0.43, 0.], Paint::Worn).tapered(0.9),
        post(0.64, 0.1, [0., 0.12, 0.], Paint::Iron),
        post(0.6, 0.1, [0., 0.74, 0.], Paint::Iron),
        post(0.5, 0.1, [0., 0.85, 0.], Paint::Cloth),
        tubes(
            &[tube(vec![
                [0.27, 0.72, 0., 0.06],
                [0.48, 0.7, 0., 0.06],
                [0.52, 0.45, 0., 0.06],
                [0.45, 0.24, 0., 0.06],
                [0.27, 0.2, 0., 0.06],
            ])],
            Paint::Worn,
            Section::POLE,
        ),
    ];
    made("tankard", pieces).first(&[Paint::Worn, Paint::Iron, Paint::Cloth])
}

/// A tall clay urn scaled `s`: a foot, a round belly with dark bands, a neck, a lip, and two
/// loop handles when it has them.
fn urn(s: f64, handles: bool) -> Vec<Piece> {
    let mut pieces = vec![
        post(1.03 * s, 0.41 * s, [0., 0.2 * s, 0.], Paint::Leather).tapered(0.75),
        sphere([1.88 * s, 2.05 * s, 1.88 * s], [0., 1.44 * s, 0.], Paint::Leather),
        post(1.92 * s, 0.12, [0., 1.5 * s, 0.], Paint::Char),
        post(1.46 * s, 0.12, [0., 2.1 * s, 0.], Paint::Char),
        post(0.89 * s, 0.89 * s, [0., 2.77 * s, 0.], Paint::Leather).tapered(1.15),
        post(1.3 * s, 0.1, [0., 3.23 * s, 0.], Paint::Leather),
        post(0.8 * s, 0.1, [0., 3.24 * s, 0.], DARK),
    ];
    if handles {
        let loop_at = |side: f64| {
            tube(vec![
                [side * 0.45 * s, 2.7 * s, 0., 0.07 * s],
                [side * 0.85 * s, 2.65 * s, 0., 0.07 * s],
                [side * 0.92 * s, 2.25 * s, 0., 0.07 * s],
                [side * 0.75 * s, 1.95 * s, 0., 0.07 * s],
            ])
        };
        pieces.push(tubes(&[loop_at(-1.), loop_at(1.)], Paint::Leather, Section::POLE));
    }
    pieces
}

/// A glazed blue vase of yellow, pink and white flowers on curving stems, leaves at its neck.
fn vase_of_flowers() -> Made {
    let heads = [
        ([-0.32, 2.0, -0.1], Paint::Gold),
        ([0.08, 2.0, 0.], PINK),
        ([0.4, 2.0, 0.1], Paint::Cloth),
        ([-0.1, 1.85, 0.32], Paint::Gold),
        ([0.15, 1.8, -0.32], PINK),
    ];
    let stems: Vec<Tube> = heads
        .iter()
        .map(|&([x, y, z], _)| {
            tube(vec![
                [0., 1.0, 0., 0.04],
                [x * 0.4, 1.5, z * 0.4, 0.04],
                [x, y - 0.05, z, 0.04],
            ])
        })
        .collect();
    let mut pieces = vec![
        sphere([0.7, 0.75, 0.7], [0., 0.38, 0.], Paint::Blue),
        post(0.32, 0.36, [0., 0.86, 0.], Paint::Blue).tapered(1.4),
        post(0.5, 0.1, [0., 1.06, 0.], Paint::Blue),
        post(0.72, 0.12, [0., 0.4, 0.], Paint::Cloth),
        tubes(&stems, Paint::Leaves, Section::POLE),
        sphere([0.6, 0.25, 0.5], [0., 1.15, 0.], Paint::Leaves),
    ];
    for (at, paint) in heads {
        pieces.push(sphere([0.3, 0.25, 0.3], at, paint));
    }
    made("vase of flowers", pieces).first(&[Paint::Blue, Paint::Leaves, Paint::Gold])
}

/// A wheel of cheese with a wedge cut out of it.
fn wheel_of_cheese() -> Made {
    let pieces = vec![
        post(1.6, 0.46, [0., 0.23, 0.], Paint::Gold),
        post(1.64, 0.1, [0., 0.43, 0.], Paint::Gold),
        cuboid([1., 0.6, 1.], [0.71, 0.25, 0.], CUT_CHEESE)
            .turned([45., 0., 0.])
            .hole(),
    ];
    made("wheel of cheese", pieces).first(&[Paint::Gold])
}

/// A window box of boards, its soil planted with leaves and pink and yellow flowers.
fn window_box() -> Made {
    let mut pieces = vec![
        cuboid([4., 0.8, 1.], [0., 0.4, 0.], Paint::Wood).wearing(Material::Boards, 0.4),
        cuboid([4.1, 0.12, 1.1], [0., 0.8, 0.], Paint::DarkWood),
        cuboid([4.1, 0.12, 1.1], [0., 0.06, 0.], Paint::DarkWood),
        cuboid([3.8, 0.1, 0.8], [0., 0.82, 0.], Paint::Soil),
    ];
    for (x, flowers) in [
        (-1.4, &[[0.2, 1.3, 0.3], [-0.1, 1.25, -0.2]][..]),
        (-0.5, &[[0.2, 1.3, 0.3], [-0.2, 1.2, -0.2]][..]),
        (0.5, &[[0.2, 1.3, 0.3]][..]),
        (1.4, &[[0.2, 1.3, 0.3], [-0.2, 1.2, -0.2]][..]),
    ] {
        pieces.push(sphere([0.9, 0.7, 0.8], [x, 1.0, 0.], Paint::Leaves));
        for (k, &[dx, y, z]) in flowers.iter().enumerate() {
            pieces.push(sphere(
                [0.3, 0.25, 0.3],
                [x + dx, y, z],
                if (k + usize::from(x > 0.)).is_multiple_of(2) {
                    PINK
                } else {
                    Paint::Gold
                },
            ));
        }
    }
    made("window box", pieces).first(&[Paint::Wood, Paint::Leaves, PINK])
}

/// A wooden mug bound in two iron hoops, a handle.
fn wooden_mug() -> Made {
    let pieces = vec![
        post(0.6, 0.85, [0., 0.42, 0.], Paint::Wood).wearing(Material::Grain, 0.3),
        post(0.65, 0.1, [0., 0.14, 0.], Paint::Iron),
        post(0.65, 0.1, [0., 0.69, 0.], Paint::Iron),
        post(0.48, 0.1, [0., 0.81, 0.], Paint::DarkWood),
        tubes(
            &[tube(vec![
                [0.28, 0.68, 0., 0.06],
                [0.46, 0.64, 0., 0.06],
                [0.48, 0.42, 0., 0.06],
                [0.42, 0.24, 0., 0.06],
                [0.28, 0.22, 0., 0.06],
            ])],
            Paint::Wood,
            Section::POLE,
        ),
    ];
    made("wooden mug", pieces).first(&[Paint::Wood, Paint::Iron])
}
const BOOKS: [&[[f64; 8]]; 4] = [
    &[
        [1.05, 0.27, 1.46, 0.08, 0.13, -0.02, 16.57, 0.00],
        [0.84, 0.30, 1.41, -0.02, 0.42, -0.07, 1.49, 1.00],
        [0.95, 0.16, 1.24, 0.07, 0.65, 0.07, -7.69, 2.00],
    ],
    &[
        [0.98, 0.21, 1.25, -0.06, 0.10, 0.02, 21.18, 0.00],
        [0.89, 0.16, 1.47, 0.04, 0.29, 0.04, 15.71, 1.00],
        [1.15, 0.32, 1.44, 0.09, 0.53, 0.08, 2.52, 2.00],
        [0.89, 0.30, 1.49, 0.00, 0.83, -0.07, -21.19, 0.00],
    ],
    &[
        [0.81, 0.32, 1.07, 0.02, 0.16, 0.06, -23.27, 0.00],
        [0.84, 0.29, 1.03, -0.04, 0.47, 0.03, -7.21, 1.00],
        [1.12, 0.27, 1.16, 0.05, 0.75, -0.02, 13.03, 2.00],
        [1.03, 0.35, 1.33, -0.02, 1.06, -0.02, 16.12, 0.00],
        [0.96, 0.22, 1.17, -0.09, 1.34, -0.00, 20.45, 1.00],
        [0.82, 0.31, 1.38, 0.00, 1.61, 0.03, -0.31, 2.00],
    ],
    &[
        [0.83, 0.33, 1.02, -0.02, 0.16, -0.06, -6.13, 0.00],
        [1.02, 0.27, 1.17, -0.04, 0.47, 0.00, 12.73, 1.00],
        [1.02, 0.27, 1.14, 0.10, 0.73, -0.02, -6.16, 2.00],
        [1.19, 0.21, 1.26, 0.03, 0.97, -0.01, 7.14, 0.00],
        [1.12, 0.19, 1.07, -0.01, 1.18, -0.01, 12.96, 1.00],
        [0.93, 0.33, 1.07, -0.01, 1.44, -0.02, -15.88, 2.00],
        [1.07, 0.35, 1.35, -0.05, 1.77, -0.01, 22.59, 0.00],
    ],
];
const BOTTLES: [&[[f64; 4]]; 4] = [
    &[
        [1.07, 0.04, 0.51, 0.00],
        [0.74, 0.19, 0.55, 1.00],
        [1.15, 0.16, 0.42, 0.00],
        [1.12, 0.15, -0.26, 1.00],
        [1.07, -0.30, -0.20, 0.00],
    ],
    &[
        [1.00, 0.31, 0.04, 0.00],
        [0.87, 0.04, 0.08, 1.00],
        [0.85, -0.34, 0.47, 0.00],
        [1.16, -0.17, -0.03, 1.00],
        [0.75, 0.24, 0.05, 0.00],
    ],
    &[
        [0.75, 0.38, 0.25, 0.00],
        [0.93, 0.28, 0.37, 1.00],
        [1.10, 0.04, 0.06, 0.00],
    ],
    &[
        [0.71, 0.23, -0.40, 0.00],
        [0.88, 0.37, -0.33, 1.00],
        [1.16, -0.14, 0.23, 0.00],
        [0.94, -0.43, -0.09, 1.00],
    ],
];
const POTS: [&[[f64; 5]]; 5] = [
    &[
        [1.30, 1.85, 0.89, 0.04, 0.00],
        [0.72, 1.02, -0.34, 0.72, 1.00],
        [1.10, 1.57, 0.22, 0.73, 0.00],
        [1.02, 1.46, 0.27, 0.79, 1.00],
    ],
    &[[1.03, 1.48, -0.58, 0.09, 0.00], [1.21, 1.73, -0.64, 0.09, 1.00]],
    &[
        [1.25, 1.78, -0.78, -0.31, 0.00],
        [1.23, 1.75, -0.53, 0.50, 1.00],
        [1.23, 1.76, 0.34, -0.04, 0.00],
        [1.10, 1.58, -0.33, -0.39, 1.00],
    ],
    &[
        [1.25, 1.78, -0.71, 0.18, 0.00],
        [1.18, 1.69, -0.40, 0.26, 1.00],
        [0.93, 1.33, 0.77, 0.20, 0.00],
    ],
    &[
        [1.25, 1.78, 0.46, -0.06, 0.00],
        [0.68, 0.98, 0.44, 0.22, 1.00],
        [1.36, 1.95, 0.69, -0.06, 0.00],
        [1.36, 1.95, -0.28, 0.55, 1.00],
    ],
];
const SCROLLS: [&[[f64; 6]]; 3] = [
    &[
        [1.48, -0.06, 0.15, 0.07, 48.78, 1.00],
        [1.44, -0.02, 0.41, -0.04, 87.81, 0.00],
        [1.23, -0.12, 0.67, -0.35, 170.05, 0.00],
        [1.32, 0.25, 0.15, -0.23, 175.93, 0.00],
        [1.37, -0.03, 0.41, -0.24, 111.87, 0.00],
    ],
    &[
        [1.24, 0.16, 0.15, -0.06, 107.29, 1.00],
        [1.57, 0.37, 0.41, 0.13, 138.02, 0.00],
        [1.75, -0.20, 0.67, -0.24, 60.37, 0.00],
        [1.27, -0.56, 0.15, 0.38, 71.26, 0.00],
        [1.28, 0.28, 0.41, -0.08, 1.11, 0.00],
        [1.62, -0.31, 0.67, 0.59, 113.89, 1.00],
        [1.53, 0.00, 0.15, 0.59, 91.90, 0.00],
    ],
    &[
        [1.79, -0.30, 0.15, -0.51, 66.86, 1.00],
        [1.27, -0.15, 0.41, -0.05, 177.60, 0.00],
        [1.26, 0.60, 0.67, -0.29, 129.50, 0.00],
        [1.28, 0.14, 0.15, -0.10, 52.11, 0.00],
        [1.21, 0.03, 0.41, 0.06, 123.82, 0.00],
    ],
];
const CHANDELIER: [&str; 18] = [
    "AAgPf_gAAHgPf_gAAIgPgAgAAEgPgBgAADgPgCgAAA",
    "AAgPf_gAAFgPf_gAAGgPgAgAADgPgAgAACgPgBgAAA",
    "AAgPf_gAAFgPf_gAAFgPgAgAADgPgAgAACgPgAgAAA",
    "AAgIf_gNAHgHf_gNAIgHgAgNAEgHgBgNADgHgCgNAA",
    "AAgHf_gNAFgHf_gNAGgHgAgNADgHgAgNACgHgBgNAA",
    "AAgHf_gNAFgHf_gNAFgHgAgNADgHgAgNACgHgAgNAA",
    "AAf5f_gNAHf4f_gNAIf4gAgNAEf4gBgNADf4gCgNAA",
    "AAf4f_gNAFf4f_gNAGf4gAgNADf4gAgNACf4gBgNAA",
    "AAf5f_gNAFf5f_gNAFf5gAgNADf5gAgNACf5gAgNAA",
    "AAfxf_gAAHfxf_gAAIfxgAgAAEfxgBgAADfxgCgAAA",
    "AAfxf_gAAFfxf_gAAGfxgAgAADfxgAgAACfxgBgAAA",
    "AAfxf_gAAFfxf_gAAFfxgAgAADfxgAgAACfxgAgAAA",
    "AAf5f_fzAHf5f_fzAIf5gAfzAEf5gBfzADf5gCfzAA",
    "AAf4f_fzAFf4f_fzAGf4gAfzADf4gAfzACf4gBfzAA",
    "AAf5f_fzAFf5f_fzAFf5gAfzADf5gAfzACf5gAfzAA",
    "AAgIf_fzAHgIf_fzAIgIgAfzAEgIgBfzADgIgCfzAA",
    "AAgHf_fzAFgHf_fzAGgHgAfzADgHgAfzACgHgBfzAA",
    "AAgIf_fzAFgIf_fzAFgIgAfzADgIgAfzACgIgAfzAA",
];
const CANDLE_DISH: [&str; 3] = [
    "AAgAf-gAAHgAf_gAAIgAgAgAAEgAgAgAADgAgBgAAA",
    "AAgAf-gAAFgAf_gAAGgAf_gAADgAgAgAACgAgAgAAA",
    "AAgAf-gAAFgAf_gAAFgAf_gAADgAgAgAACgAgAgAAA",
];
const OIL_LAMP: [&str; 3] = [
    "AAgAf-gAAIgAf_gAAKgAgAgAAFgAgBgAADgAgCgAAA",
    "AAgAf-gAAGgAf_gAAHgAf_gAAEgAgAgAACgAgBgAAA",
    "AAgAf-gAAGgAf_gAAHgAf_gAAEgAgAgAACgAgAgAAA",
];
const CANDLE: [&str; 3] = [
    "AAgAf-gAAHgAf_gAAIgAgAgAAEgAgAgAADgAgBgAAA",
    "AAgAf-gAAFgAf_gAAGgAf_gAADgAgAgAACgAgAgAAA",
    "AAgAf-gAAFgAf_gAAFgAf_gAADgAgAgAACgAgAgAAA",
];
const HAND_LANTERN: [&str; 3] = [
    "AAgAf-gAAIgAf_gAAJgAgAgAAFgAgBgAADgAgCgAAA",
    "AAgAf-gAAGgAf_gAAHgAgAgAAEgAgAgAACgAgBgAAA",
    "AAgAf-gAAGgAf_gAAGgAgAgAADgAgAgAACgAgBgAAA",
];
const CANDELABRA: [&str; 9] = [
    "AAf2f-gAAHf2f_gAAIf2gAgAAEf2gAgAADf2gBgAAA",
    "AAf2f-gAAFf2f_gAAGf2f_gAADf2gAgAACf2gAgAAA",
    "AAf2f-gAAFf2f_gAAFf2f_gAADf2gAgAACf2gAgAAA",
    "AAgAf-gAAHgAf_gAAIgAgAgAAEgAgAgAADgAgBgAAA",
    "AAgAf-gAAFgAf_gAAGgAf_gAADgAgAgAACgAgAgAAA",
    "AAgAf-gAAFgAf_gAAFgAf_gAADgAgAgAACgAgAgAAA",
    "AAgKf-gAAHgKf_gAAIgKgAgAAEgKgAgAADgKgBgAAA",
    "AAgKf-gAAFgKf_gAAGgKf_gAADgKgAgAACgKgAgAAA",
    "AAgKf-gAAFgKf_gAAFgKf_gAADgKgAgAACgKgAgAAA",
];
const HANGING_LANTERN: [&str; 3] = [
    "AAgAf-gAAKgAf_gAAMgAgAgAAGgAgBgAAEgAgCgAAA",
    "AAgAf-gAAIgAf_gAAJgAgAgAAFgAgAgAADgAgBgAAA",
    "AAgAf-gAAHgAf_gAAIgAf_gAAEgAgAgAADgAgBgAAA",
];
