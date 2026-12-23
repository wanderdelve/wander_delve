//! A town's trades: the smith's forge and tools, the tavern's bar, barrels and games, the
//! workshops of carpenter, cobbler, tailor, potter, tanner, chandler and scribe, the apothecary's
//! bottles and the butcher's and baker's things. Each keeps its old size, front (+z, a wall at -z)
//! and how it blocks, as rooms place them.

use crate::furniture::{legs, yawed};
use crate::kit::*;
use serde_json::json;
use std::f64::consts::TAU;

const NAME: &str = "trades";

/// Soot-dark, for an oven's or forge's mouth.
const DARK: Paint = Paint::Fixed("#3a302a");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        anvil(),
        apothecary_shelf(),
        armor_stand(),
        bakery_oven(),
        bar_counter(),
        beehive_skep(),
        beer_barrels(),
        bellows(),
        bolts_of_cloth(),
        boots().walk_through().see_through(),
        bottle_shelf(),
        butchers_block(),
        game_table("card table", Paint::Blue, true),
        carpenters_bench(),
        cobblers_bench(),
        corner_bar(),
        dartboard().walk_through().see_through(),
        game_table("dice table", Paint::Leaves, false),
        distillery(),
        drying_herbs().walk_through().see_through(),
        drying_hides().see_through(),
        flour_sacks(),
        grindstone(),
        horseshoes().walk_through().see_through(),
        keg_on_a_stand(),
        keg_rack(),
        kiln(),
        lumber_stack(),
        market_scales().see_through(),
        meat_hooks(),
        menu_board().see_through(),
        mortar_and_pestle().walk_through().see_through(),
        nail_barrel(),
        ore_cart(),
        pie_on_a_sill().walk_through().see_through(),
        potters_wheel(),
        printing_press(),
        quench_tub(),
        scribes_desk(),
        sewing_table(),
        shield_on_the_wall().walk_through().see_through(),
        stone_forge(),
        sword_on_a_rack().walk_through().see_through(),
        tailors_dummy(),
        tanning_vat(),
        tongs_and_hammer().walk_through().see_through(),
        tool_rack().see_through(),
        wax_vats(),
        wood_shavings().walk_through().see_through(),
    ];
    for m in set(NAME, "iron ingots", 3, |r, k| ingots(r, [5, 5, 8][k - 1])) {
        all.push(m.first(&[Paint::Worn, Paint::Steel]).walk_through().see_through());
    }
    for m in set(NAME, "potion bottles", 5, |r, k| {
        potions(r, [5, 4, 3, 2, 5][k - 1])
    }) {
        all.push(
            m.first(&[Paint::Violet, Paint::Leaves, Paint::Red])
                .walk_through()
                .see_through(),
        );
    }
    all
}

/// A barrel `d` across and `long` long, upright or lying along z: a red wood body, a broad worn
/// iron hoop near each end, and pale heads.
fn barrel(d: f64, long: f64, [x, y, z]: [f64; 3], lying: bool) -> Vec<Piece> {
    let along = |off: f64| if lying { [x, y, z + off] } else { [x, y + off, z] };
    let piece = |dd: f64, l: f64, at: [f64; 3], paint: Paint| {
        let p = post(dd, l, at, paint);
        if lying { p.turned([0., 90., 0.]) } else { p }
    };
    vec![
        piece(d, long, along(0.), Paint::RedWood).wearing(Material::Grain, 1.5),
        piece(d * 1.06, long * 0.12, along(long * 0.3), Paint::Worn),
        piece(d * 1.06, long * 0.12, along(-long * 0.3), Paint::Worn),
        piece(d * 0.86, 0.1, along(long / 2. + 0.02), Paint::LightWood),
        piece(d * 0.86, 0.1, along(-long / 2. - 0.02), Paint::LightWood),
    ]
}

/// A smith's anvil on a stump: a waisted steel body, a broad face and a horn to +x.
fn anvil() -> Made {
    let pieces = vec![
        post(1.6, 1.5, [0., 0.75, 0.], Paint::Bark).wearing(Material::Grain, 1.),
        post(1.5, 0.12, [0., 1.52, 0.], Paint::PaleWood),
        cuboid([1.3, 0.3, 1.], [0., 1.73, 0.], Paint::Worn),
        cuboid([0.8, 0.45, 0.65], [0., 2.05, 0.], Paint::Worn),
        cuboid([2.2, 0.35, 0.9], [-0.1, 2.42, 0.], Paint::Worn),
        cuboid([2.1, 0.12, 0.8], [-0.1, 2.6, 0.], Paint::Steel),
        rod(0.6, 1.1, [1.5, 2.42, 0.], Paint::Worn, 0., 0.)
            .tapered(0.2)
            .turned([0., 0., -90.]),
    ];
    made("anvil", pieces).first(&[Paint::Worn, Paint::Bark, Paint::Steel])
}

/// A rack of shelves on a wall at -z: a dark back, red wood boards on two sides, a broader top.
fn wall_shelves(w: f64, h: f64, boards: &[f64]) -> Vec<Piece> {
    let mut pieces = vec![
        cuboid(
            [w - 0.2, h - 0.25, 0.15],
            [0., (h - 0.25) / 2., -0.5],
            Paint::DarkWood,
        ),
        cuboid(
            [0.22, h - 0.25, 1.1],
            [-w / 2. + 0.11, (h - 0.25) / 2., -0.05],
            Paint::RedWood,
        ),
        cuboid(
            [0.22, h - 0.25, 1.1],
            [w / 2. - 0.11, (h - 0.25) / 2., -0.05],
            Paint::RedWood,
        ),
        cuboid([w + 0.15, 0.25, 1.3], [0., h - 0.125, -0.05], Paint::DarkWood),
    ];
    for &y in boards {
        pieces.push(cuboid([w - 0.4, 0.18, 1.], [0., y, 0.], Paint::RedWood));
    }
    pieces
}

/// A bottle: a body of glass or crock, a neck, a cork.
fn bottle(d: f64, h: f64, [x, y, z]: [f64; 3], paint: Paint, round: bool) -> Vec<Piece> {
    let body = if round {
        sphere([d, d, d], [x, y + d / 2., z], paint)
    } else {
        post(d, h * 0.65, [x, y + h * 0.325, z], paint)
    };
    let top = if round { y + d } else { y + h * 0.65 };
    vec![
        body,
        post((d * 0.36).max(0.12), h * 0.25, [x, top + h * 0.1, z], paint),
        post((d * 0.3).max(0.1), 0.12, [x, top + h * 0.25, z], Paint::PaleWood),
    ]
}

/// An apothecary's shelves of jars and bottles in coloured glass.
fn apothecary_shelf() -> Made {
    let mut pieces = wall_shelves(5., 7., &[1.6, 3.4, 5.2]);
    let glass = [Paint::Leaves, Paint::Violet, Paint::Glass];
    for (row, y) in [1.69, 3.49, 5.29].into_iter().enumerate() {
        for k in 0..3 {
            let x = -1.6 + k as f64 * 1.5 + row as f64 * 0.2;
            let paint = glass[(k + row) % 3];
            if (k + row) % 2 == 0 {
                pieces.push(post(0.6, 0.75, [x, y + 0.375, 0.], paint));
                pieces.push(post(0.5, 0.15, [x, y + 0.82, 0.], Paint::Cloth));
            } else {
                pieces.extend(bottle(0.55, 1., [x, y, 0.], paint, true));
            }
        }
    }
    made("apothecary shelf", pieces).first(&[Paint::RedWood, Paint::Leaves, Paint::Violet])
}

/// A tavern's bottle shelves: rows of green and amber bottles.
fn bottle_shelf() -> Made {
    let mut pieces = wall_shelves(6., 7.2, &[2., 4., 6.]);
    for y in [2.09, 4.09] {
        for k in 0..4 {
            let x = -2. + k as f64 * 1.1;
            let paint = if k % 2 == 0 { Paint::Leaves } else { Paint::Copper };
            pieces.extend(bottle(0.42, 1.05, [x, y, 0.], paint, false));
        }
    }
    made("bottle shelf", pieces).first(&[Paint::RedWood, Paint::Leaves, Paint::Copper])
}

/// An armor stand: a post on a foot, a crossbar for shoulders, a breastplate, pauldrons and a
/// helm on it.
fn armor_stand() -> Made {
    let pieces = vec![
        cuboid([2., 0.3, 2.], [0., 0.15, 0.], Paint::DarkWood),
        post(0.3, 4.8, [0., 2.55, 0.], Paint::Wood),
        cuboid([2.3, 0.25, 0.3], [0., 4.5, 0.], Paint::Wood),
        cuboid([1.7, 2.2, 1.], [0., 3.6, 0.], Paint::Steel),
        cuboid([1.8, 0.3, 1.1], [0., 2.5, 0.], Paint::Leather),
        cuboid([1.2, 0.8, 0.12], [0., 3.8, 0.52], Paint::Worn),
        sphere([0.8, 0.55, 1.], [-1.05, 4.6, 0.], Paint::Worn),
        sphere([0.8, 0.55, 1.], [1.05, 4.6, 0.], Paint::Worn),
        sphere([1., 1., 1.05], [0., 5.45, 0.], Paint::Steel),
        cuboid([0.8, 0.12, 0.2], [0., 5.45, 0.5], Paint::Stitching),
    ];
    made("armor stand", pieces).first(&[Paint::Steel, Paint::Wood, Paint::Worn])
}

/// A baker's oven: a brick base, a brick dome over it with a dark mouth glowing inside at +z, a
/// flue at its back.
fn bakery_oven() -> Made {
    let pieces = vec![
        cuboid([6., 2., 5.], [0., 1., 0.], Paint::Brick).wearing(Material::Bricks, 2.),
        cuboid([6.2, 0.3, 5.2], [0., 2.05, 0.], Paint::LightStone),
        sphere([5.6, 4.4, 4.8], [0., 2.2, 0.], Paint::Brick),
        sphere([2., 1.6, 0.6], [0., 2.85, 2.25], DARK),
        cuboid([1.2, 0.3, 0.3], [0., 2.35, 2.45], Paint::Glow),
        cuboid([2.4, 0.3, 0.8], [0., 2.3, 2.6], Paint::LightStone),
        post(0.9, 2.6, [-1.8, 5.1, -1.6], Paint::Brick),
        post(1.05, 0.3, [-1.8, 6.4, -1.6], Paint::LightStone),
    ];
    made("bakery oven", pieces).first(&[Paint::Brick, Paint::LightStone])
}

/// A long bar counter, its customers' side at +z: a panelled front of boards, a broad top, a
/// foot rail.
fn bar(w: f64, d: f64, [x, z]: [f64; 2], yaw: f64) -> Vec<Piece> {
    let at = |dx: f64, y: f64, dz: f64| {
        let [ox, oz] = yawed([dx, dz], yaw);
        [x + ox, y, z + oz]
    };
    let mut pieces = vec![
        cuboid([w, 3.1, d], at(0., 1.55, 0.), Paint::RedWood)
            .turned([yaw, 0., 0.])
            .wearing(Material::Boards, 1.5),
        cuboid([w + 0.4, 0.25, d + 0.4], at(0., 3.27, 0.), Paint::Wood)
            .turned([yaw, 0., 0.])
            .wearing(Material::Planks, 3.),
        cuboid([w, 0.3, 0.3], at(0., 0.15, d / 2. + 0.1), Paint::DarkWood).turned([yaw, 0., 0.]),
    ];
    let panels = (w / 2.5).round().max(1.);
    for k in 0..panels as usize {
        let dx = -w / 2. + w / panels * (k as f64 + 0.5);
        pieces.push(
            cuboid(
                [w / panels - 0.4, 2., 0.1],
                at(dx, 1.65, d / 2. + 0.04),
                Paint::DarkWood,
            )
            .turned([yaw, 0., 0.]),
        );
    }
    pieces
}

fn bar_counter() -> Made {
    made("bar counter", bar(10., 2., [0., 0.], 0.)).first(&[Paint::RedWood, Paint::Wood, Paint::DarkWood])
}

fn corner_bar() -> Made {
    let mut pieces = bar(8., 2., [0., -3.], 0.);
    pieces.extend(bar(6., 2., [3., 1.], 90.));
    made("corner bar", pieces).first(&[Paint::RedWood, Paint::Wood, Paint::DarkWood])
}

/// A straw beehive skep on a stand: coiled straw in rings, a dark door at its foot.
fn beehive_skep() -> Made {
    let mut pieces = vec![cuboid([2., 0.2, 2.], [0., 1.65, 0.], Paint::Weathered)];
    pieces.extend(legs([2., 2.], 1.6, 0.25, 0.05, Paint::Weathered));
    for (k, [d, h]) in [[1.8, 0.5], [1.65, 0.5], [1.4, 0.5], [1., 0.45]]
        .into_iter()
        .enumerate()
    {
        pieces.push(post(d, h, [0., 2.0 + k as f64 * 0.45, 0.], Paint::Straw).tapered(0.88));
    }
    pieces.push(sphere([0.7, 0.55, 0.7], [0., 3.4, 0.], Paint::Straw));
    pieces.push(cuboid([0.4, 0.25, 0.1], [0., 1.9, 0.88], Paint::Stitching));
    made("beehive skep", pieces).first(&[Paint::Straw, Paint::Weathered])
}

/// Three barrels lying in a stack: two on the floor, one on top.
fn beer_barrels() -> Made {
    let mut pieces = barrel(1.5, 2.2, [-0.8, 0.75, 0.], true);
    pieces.extend(barrel(1.5, 2.2, [0.8, 0.75, 0.], true));
    pieces.extend(barrel(1.5, 2.2, [0., 2.05, 0.], true));
    made("beer barrels", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::LightWood])
}

/// A keg lying on a stand, a tap at its front.
fn keg_on_a_stand() -> Made {
    let mut pieces = vec![
        cuboid([0.25, 1., 2.2], [-0.6, 0.5, 0.], Paint::DarkWood),
        cuboid([0.25, 1., 2.2], [0.6, 0.5, 0.], Paint::DarkWood),
    ];
    pieces.extend(barrel(1.5, 2.2, [0., 1.6, 0.], true));
    pieces.push(post(0.12, 0.35, [0., 1.3, 1.25], Paint::Bronze));
    made("keg on a stand", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::DarkWood])
}

/// A rack of three kegs on a shelf between two end boards.
fn keg_rack() -> Made {
    let mut pieces = vec![
        cuboid([0.3, 4., 2.4], [-3., 2., 0.], Paint::DarkWood),
        cuboid([0.3, 4., 2.4], [3., 2., 0.], Paint::DarkWood),
        cuboid([6.2, 0.3, 2.4], [0., 1.05, 0.], Paint::Wood),
    ];
    for x in [-1.8, 0., 1.8] {
        pieces.extend(barrel(1.5, 2.2, [x, 2., 0.], true));
    }
    made("keg rack", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::DarkWood])
}

/// A nail barrel: an upright barrel full to the top with nails.
fn nail_barrel() -> Made {
    let mut pieces = barrel(1.8, 2.4, [0., 1.2, 0.], false);
    pieces.push(post(1.55, 0.12, [0., 2.36, 0.], Paint::Worn));
    pieces.push(sphere([1.2, 0.2, 1.2], [0.1, 2.42, 0.], Paint::Steel));
    made("nail barrel", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::LightWood])
}

/// A smith's bellows on a stand: two boards with leather between, a nozzle to -x.
fn bellows() -> Made {
    let pieces = vec![
        cuboid([3., 0.2, 1.4], [0., 1.3, 0.], Paint::Wood).turned([0., 0., 4.]),
        cuboid([2.6, 0.55, 1.25], [0.1, 0.95, 0.], Paint::Leather),
        cuboid([3., 0.2, 1.4], [0., 0.6, 0.], Paint::Wood),
        cuboid([0.3, 0.5, 0.3], [-1.1, 0.25, 0.], Paint::DarkWood),
        cuboid([0.3, 0.5, 0.3], [1.1, 0.25, 0.], Paint::DarkWood),
        rod(0.3, 0.8, [-1.8, 0.95, 0.], Paint::Worn, 0., 0.)
            .tapered(0.6)
            .turned([0., 0., 90.]),
        rod(0.2, 0.7, [1.75, 1.35, 0.], Paint::DarkWood, 0., 0.),
    ];
    made("bellows", pieces).first(&[Paint::Leather, Paint::Wood, Paint::Worn])
}

/// Bolts of cloth: three rolls, one on the other two, each with a pale end.
fn bolts_of_cloth() -> Made {
    let mut pieces = vec![];
    for ([x, y, z], yaw, paint) in [
        ([0., 0.45, -0.5], 10., Paint::Red),
        ([0., 0.45, 0.5], -5., Paint::Blue),
        ([0., 1.25, 0.], 0., Paint::Straw),
    ] {
        pieces.push(rod(0.9, 4., [x, y, z], paint, yaw, 0.));
        let [ex, ez] = yawed([2.02, 0.], yaw);
        pieces.push(rod(0.35, 0.1, [x + ex, y, z + ez], Paint::PaleWood, yaw, 0.));
    }
    made("bolts of cloth", pieces).first(&[Paint::Red, Paint::Blue, Paint::Straw])
}

/// A pair of leather boots, toes to +z, a pale welt round each sole.
fn boots() -> Made {
    let mut pieces = vec![];
    for x in [-0.35, 0.35] {
        pieces.push(post(0.6, 0.95, [x, 0.72, -0.05], Paint::Leather).tapered(1.1));
        pieces.push(cuboid([0.58, 0.4, 1.05], [x, 0.2, 0.22], Paint::Leather));
        pieces.push(cuboid([0.64, 0.12, 1.12], [x, 0.06, 0.24], Paint::PaleWood));
        pieces.push(post(0.66, 0.12, [x, 1.15, -0.05], Paint::Patch));
    }
    made("boots", pieces).first(&[Paint::Leather, Paint::PaleWood, Paint::Patch])
}

/// A butcher's block: a thick end-grain stump on short legs, a cleaver stuck in it, a joint of meat.
fn butchers_block() -> Made {
    let mut pieces = vec![
        cuboid([2.6, 2.2, 2.6], [0., 1.75, 0.], Paint::PaleWood).wearing(Material::Grain, 1.),
        cuboid([2.65, 0.2, 2.65], [0., 2.75, 0.], Paint::Wood),
        cuboid([1., 0.45, 0.12], [0.3, 2.95, 0.1], Paint::Steel).turned([30., 0., 0.]),
        rod(0.18, 0.6, [-0.42, 3.05, 0.52], Paint::DarkWood, 30., 0.),
        sphere([0.9, 0.35, 0.7], [-0.5, 3.0, -0.4], Paint::Meat),
    ];
    pieces.extend(legs([2.4, 2.4], 0.7, 0.4, 0., Paint::DarkWood));
    made("butcher's block", pieces).first(&[Paint::PaleWood, Paint::Steel, Paint::Meat])
}

/// A tavern's game table: a felt top in a wood border on square legs, cards and coins or dice on it.
fn game_table(name: &str, felt: Paint, cards: bool) -> Made {
    let mut pieces = vec![cuboid([3.6, 0.3, 3.6], [0., 2.65, 0.], Paint::RedWood)];
    pieces.extend(legs([3.4, 3.4], 2.5, 0.32, 0., Paint::DarkWood));
    pieces.push(cuboid([3., 0.1, 3.], [0., 2.83, 0.], felt));
    if cards {
        for [x, z, yaw] in [
            [-0.9, 0.7, 10.],
            [-0.6, 0.8, -15.],
            [0.8, -0.9, 80.],
            [0.5, -0.7, 95.],
            [0.1, 0.1, 40.],
        ] {
            pieces.push(cuboid([0.5, 0.1, 0.72], [x, 2.88, z], Paint::Cloth).turned([yaw, 0., 0.]));
        }
        pieces.push(post(0.3, 0.15, [0.9, 2.93, 0.8], Paint::Gold));
        pieces.push(post(0.3, 0.12, [-0.9, 2.92, -0.8], Paint::Gold));
    } else {
        pieces.push(cuboid([0.22, 0.22, 0.22], [0.3, 2.99, 0.1], Paint::Cloth).turned([20., 0., 0.]));
        pieces.push(cuboid([0.22, 0.22, 0.22], [-0.1, 2.99, -0.2], Paint::Cloth).turned([50., 0., 0.]));
        pieces.push(post(0.4, 0.5, [0.8, 3.1, 0.7], Paint::Leather).tapered(1.2));
    }
    made(name, pieces).first(&[Paint::RedWood, felt, Paint::DarkWood])
}

/// A carpenter's bench: a thick top on square legs, a vise at one end, a log and a saw on it.
fn carpenters_bench() -> Made {
    let mut pieces = vec![cuboid([7., 0.4, 2.4], [0., 2.8, 0.], Paint::Wood).wearing(Material::Planks, 3.)];
    pieces.extend(legs([6.8, 2.2], 2.6, 0.42, 0., Paint::DarkWood));
    pieces.push(cuboid([6., 0.3, 0.3], [0., 0.6, 0.], Paint::DarkWood));
    pieces.push(cuboid([0.8, 0.6, 0.5], [2.9, 3.2, 0.95], Paint::DarkWood));
    pieces.push(rod(0.15, 1., [2.9, 3.25, 1.4], Paint::Worn, 90., 0.));
    pieces.push(rod(0.45, 3., [-1., 3.22, 0.2], Paint::PaleWood, 0., 0.));
    pieces.push(cuboid([1.6, 0.1, 0.45], [0.9, 3.05, -0.4], Paint::Steel).turned([20., 0., 0.]));
    pieces.push(cuboid([0.5, 0.25, 0.2], [1.75, 3.1, -0.7], Paint::RedWood).turned([20., 0., 0.]));
    made("carpenter's bench", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::PaleWood])
}

/// A cobbler's bench: a low bench with a leather seat, a last standing at one end, a hide on it.
fn cobblers_bench() -> Made {
    let mut pieces = vec![cuboid([4., 0.3, 1.6], [0., 1.55, 0.], Paint::Wood).wearing(Material::Planks, 2.)];
    pieces.extend(legs([3.9, 1.5], 1.4, 0.28, 0., Paint::DarkWood));
    pieces.push(cuboid([1.4, 0.2, 1.3], [-1.1, 1.8, 0.], Paint::Leather));
    pieces.push(post(0.25, 1.1, [1.2, 2.25, 0.], Paint::DarkWood));
    pieces.push(cuboid([0.35, 0.3, 0.8], [1.2, 2.9, 0.1], Paint::Worn));
    pieces.push(sphere([0.9, 0.2, 0.7], [0.1, 1.78, 0.2], Paint::Fur));
    made("cobbler's bench", pieces).first(&[Paint::Wood, Paint::Leather, Paint::DarkWood])
}

/// A dartboard on a wall at -z: a ringed board in a dark rim, darts in it.
fn dartboard() -> Made {
    let face = |d: f64, z: f64, paint: Paint| post(d, 0.12, [0., 5., z], paint).turned([0., 90., 0.]);
    let mut pieces = vec![
        face(1.9, 0., Paint::DarkWood),
        face(1.6, 0.06, Paint::Straw),
        face(1.2, 0.08, Paint::Red),
        face(0.85, 0.1, Paint::Straw),
        face(0.45, 0.12, Paint::Leaves),
        face(0.2, 0.14, Paint::Red),
    ];
    for [x, y] in [[0.2, 5.25], [-0.35, 4.85], [0.1, 4.7]] {
        pieces.push(zrod(0.1, 0.5, [x, y, 0.4], Paint::Worn));
    }
    made("dartboard", pieces).first(&[Paint::Straw, Paint::Red, Paint::DarkWood])
}

/// A still: a copper pot on a fire box, its cap and a pipe down to a cooling tub.
fn distillery() -> Made {
    let pieces = vec![
        cuboid([2.2, 1., 2.2], [0., 0.5, 0.], Paint::Brick).wearing(Material::Bricks, 1.),
        sphere([2.8, 1.1, 0.3], [0., 0.45, 1.05], DARK),
        sphere([3., 2.8, 3.], [0., 2.2, 0.], Paint::Copper),
        post(2.6, 0.2, [0., 2.3, 0.], Paint::Worn),
        cone([1.4, 1.8, 1.4], [0., 4.3, 0.], Paint::Copper),
        rod(0.25, 3.4, [1.4, 4.6, 0.], Paint::Copper, 0., -30.),
        barrel(1.4, 2.4, [3., 1.2, 0.], false).swap_remove(0),
        post(1.5, 0.25, [3., 2.2, 0.], Paint::Worn),
        post(1.5, 0.25, [3., 0.5, 0.], Paint::Worn),
    ];
    made("distillery", pieces).first(&[Paint::Copper, Paint::Brick, Paint::RedWood])
}

/// Bunches of herbs hung upside down from a pole, tied at their stems.
fn drying_herbs() -> Made {
    let mut pieces = vec![rod(0.2, 5., [0., 7.05, 0.], Paint::Wood, 0., 0.)];
    for k in 0..5 {
        let x = -2. + k as f64;
        let paint = if k % 2 == 0 {
            Paint::Leaves
        } else {
            Paint::PaleLeaves
        };
        pieces.push(cone([0.7, 1.3, 0.7], [x, 6.15, 0.], paint).turned([k as f64 * 20., 0., 180.]));
        pieces.push(post(0.2, 0.35, [x, 6.85, 0.], Paint::Rope));
    }
    made("drying herbs", pieces).first(&[Paint::Leaves, Paint::Wood, Paint::PaleLeaves])
}

/// Hides stretched on a frame of two posts and a pole, laced to it.
fn drying_hides() -> Made {
    let mut pieces = vec![
        post(0.32, 7., [-3., 3.5, 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        post(0.32, 7., [3., 3.5, 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        rod(0.28, 6.6, [0., 6.75, 0.], Paint::Weathered, 0., 0.),
        cuboid([2.4, 4.4, 0.12], [-1.5, 4.25, 0.], Paint::Fur).turned([0., 0., 3.]),
        cuboid([2.2, 4., 0.12], [1.5, 4.55, 0.], Paint::Leather).turned([0., 0., -2.]),
    ];
    pieces.push(rod(0.1, 6.2, [0., 2.2, 0.], Paint::Rope, 0., 0.));
    made("drying hides", pieces).first(&[Paint::Fur, Paint::Leather, Paint::Weathered])
}

/// A sack of flour, tied at its neck, at `at`, leaning `lean`.
fn sack(at: [f64; 3], lean: f64) -> Vec<Piece> {
    let [x, y, z] = at;
    vec![
        sphere([1.9, 1.5, 1.4], [x, y, z], Paint::Cloth)
            .turned([lean, 0., 0.])
            .wearing(Material::Burlap, 1.),
        post(0.5, 0.35, [x, y + 0.8, z], Paint::Cloth).tapered(0.6),
        post(0.4, 0.12, [x, y + 0.78, z], Paint::Rope),
    ]
}

fn flour_sacks() -> Made {
    let mut pieces = sack([-1., 0.7, 0.5], -30.);
    pieces.extend(sack([1., 0.75, 0.3], 30.));
    pieces.extend(sack([0., 1.65, 0.5], 0.));
    made("flour sacks", pieces).first(&[Paint::Cloth, Paint::Rope])
}

/// A grindstone in a frame: a stone wheel on an axle, a crank, a water trough under it.
fn grindstone() -> Made {
    let pieces = vec![
        cuboid([0.3, 2.2, 1.8], [-1., 1.1, 0.], Paint::Wood),
        cuboid([0.3, 2.2, 1.8], [1., 1.1, 0.], Paint::Wood),
        cuboid([2.3, 0.25, 0.3], [0., 0.4, 0.75], Paint::DarkWood),
        rod(0.2, 3., [0., 2.2, 0.], Paint::Worn, 0., 0.),
        rod(2.4, 0.5, [0., 2.2, 0.], Paint::Stone, 0., 0.).wearing(Material::Stone, 1.),
        cuboid([0.15, 0.6, 0.15], [1.5, 1.95, 0.], Paint::Worn),
        rod(0.15, 0.4, [1.6, 1.7, 0.2], Paint::DarkWood, 90., 0.),
        cuboid([1., 0.5, 1.2], [0., 0.6, 0.], Paint::RedWood),
    ];
    made("grindstone", pieces).first(&[Paint::Stone, Paint::Wood, Paint::Worn])
}

/// Horseshoes lying in a ring on the floor.
fn horseshoes() -> Made {
    let mut pieces = vec![];
    for k in 0..4 {
        let a = k as f64 * 90.;
        let [x, z] = yawed([0.5, 0.], a);
        let arc: Vec<[f64; 4]> = (0..7)
            .map(|i| {
                let b = (i as f64 / 6. * 1.4 - 0.7) * std::f64::consts::PI;
                let [dx, dz] = yawed([b.cos() * 0.3, b.sin() * 0.3], a);
                [x + dx, 0.06, z + dz, 0.06]
            })
            .collect();
        pieces.push(tubes(&[tube(arc)], Paint::Worn, Section::POLE));
    }
    made("horseshoes", pieces)
}

/// Iron ingots stacked in crossed courses, `n` of them.
fn ingots(r: &mut Steady, n: usize) -> Vec<Piece> {
    (0..n)
        .map(|k| {
            let course = (k / 2 % 3) as f64;
            let yaw = if (course as usize).is_multiple_of(2) {
                0.
            } else {
                90.
            } + r.next(-12., 12.);
            let [x, z] = yawed([0., if k % 2 == 0 { -0.25 } else { 0.25 }], yaw);
            let p = cuboid(
                [1., 0.3, 0.42],
                [x + r.next(-0.1, 0.1), 0.15 + course * 0.3, z],
                Paint::Worn,
            )
            .turned([yaw, 0., 0.]);
            if course == (n as f64 / 2. - 0.5).floor().min(2.) {
                Piece {
                    paint: Paint::Steel,
                    ..p
                }
            } else {
                p
            }
        })
        .collect()
}

/// A potter's kiln: a tapering stone drum, a domed top with a flue, a glowing stoke hole at +z.
fn kiln() -> Made {
    let pieces = vec![
        post(5., 5., [0., 2.5, 0.], Paint::Stone)
            .tapered(0.8)
            .wearing(Material::Stone, 2.),
        post(4.2, 0.35, [0., 5.1, 0.], Paint::LightStone),
        cone([3.9, 1.5, 3.9], [0., 6., 0.], Paint::Clay),
        post(0.8, 0.5, [0., 6.55, 0.], Paint::LightStone),
        sphere([1.8, 2., 0.6], [0., 0.9, 2.3], DARK),
        cuboid([1.2, 0.4, 0.3], [0., 0.4, 2.5], Paint::Glow),
        cuboid([2.2, 0.35, 0.6], [0., 1.95, 2.35], Paint::LightStone),
    ];
    made("kiln", pieces).first(&[Paint::Stone, Paint::Clay, Paint::LightStone])
}

/// A stack of sawn lumber in three courses, each a little stepped, pale ends showing.
fn lumber_stack() -> Made {
    let r = &mut Steady::named("trades/lumber stack");
    let mut pieces = vec![];
    for (c, y) in [0.25, 0.8, 1.35].into_iter().enumerate() {
        for z in [-1.2, 0., 1.2] {
            let x = c as f64 * 0.2 + r.next(-0.1, 0.1);
            let paint = if (c + (z as i32 + 2) as usize).is_multiple_of(3) {
                Paint::LightWood
            } else {
                Paint::Wood
            };
            pieces.push(
                cuboid([9., 0.5, 1.1 * r.next(0.9, 1.)], [x, y, z], paint).wearing(Material::Grain, 3.),
            );
        }
    }
    for x in [-3., 3.] {
        pieces.push(cuboid([0.4, 0.2, 3.6], [x, 0.6, 0.], Paint::DarkWood));
    }
    made("lumber stack", pieces).first(&[Paint::Wood, Paint::LightWood, Paint::DarkWood])
}

/// A market's scales: a brass post on a foot, a beam across its top, a pan hung from each end.
fn market_scales() -> Made {
    let mut pieces = vec![
        post(1.2, 0.2, [0., 0.1, 0.], Paint::DarkWood),
        post(0.2, 2.9, [0., 1.6, 0.], Paint::Bronze),
        rod(0.14, 3., [0., 3., 0.], Paint::Bronze, 0., 0.),
        sphere([0.3, 0.3, 0.3], [0., 3.05, 0.], Paint::Gold),
    ];
    for x in [-1.4, 1.4] {
        pieces.push(post(0.1, 0.95, [x, 2.5, 0.], Paint::Bronze));
        pieces.push(post(0.95, 0.12, [x, 1.97, 0.], Paint::Gold).tapered(1.2));
    }
    made("market scales", pieces).first(&[Paint::Bronze, Paint::Gold, Paint::DarkWood])
}

/// A butcher's hooks: a beam on two posts, joints of meat hung from iron hooks.
fn meat_hooks() -> Made {
    let mut pieces = vec![
        cuboid([0.35, 7., 0.35], [-3., 3.5, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([0.35, 7., 0.35], [3., 3.5, 0.], Paint::Wood).wearing(Material::Grain, 2.),
        cuboid([6.5, 0.35, 0.35], [0., 7.12, 0.], Paint::DarkWood),
    ];
    for x in [-1.8, 0., 1.8] {
        pieces.push(cuboid([0.12, 0.7, 0.12], [x, 6.6, 0.], Paint::Iron));
        pieces.push(sphere([1., 2., 0.75], [x, 5.3, 0.], Paint::Meat));
        pieces.push(sphere([0.45, 0.45, 0.4], [x, 4.25, 0.], Paint::Bone));
    }
    made("meat hooks", pieces).first(&[Paint::Meat, Paint::Wood, Paint::DarkWood])
}

/// A tavern's menu board: a slate in a wood frame on two legs, lines chalked on it.
fn menu_board() -> Made {
    let mut pieces = vec![
        cuboid([3., 4., 0.18], [0., 5., 0.], Paint::Wood),
        cuboid([2.6, 3.6, 0.1], [0., 5., 0.07], Paint::Slate),
        cuboid([0.25, 3.2, 0.25], [-1.2, 1.6, 0.], Paint::Wood),
        cuboid([0.25, 3.2, 0.25], [1.2, 1.6, 0.], Paint::Wood),
        cuboid([3.2, 0.25, 0.3], [0., 7.05, 0.], Paint::DarkWood),
    ];
    for (k, w) in [1.8, 1.4, 1.7, 1.2].into_iter().enumerate() {
        pieces.push(cuboid(
            [w, 0.1, 0.1],
            [-0.1 + (1.8 - w) / 2. * -0.5, 6.05 - k as f64 * 0.6, 0.13],
            Paint::Cloth,
        ));
    }
    made("menu board", pieces).first(&[Paint::Wood, Paint::Slate, Paint::Cloth])
}

/// A stone mortar with its pestle leaning in it.
fn mortar_and_pestle() -> Made {
    let pieces = vec![
        post(1., 0.6, [0., 0.3, 0.], Paint::Stone).tapered(0.8),
        post(0.8, 0.3, [0., 0.5, 0.], Paint::Fixed("#5a5450")).hole(),
        post(1.05, 0.1, [0., 0.6, 0.], Paint::LightStone),
        post(0.2, 1., [0.1, 0.8, 0.], Paint::LightStone).turned([0., 0., 25.]),
    ];
    made("mortar and pestle", pieces).first(&[Paint::Stone, Paint::LightStone])
}

/// A small ore cart: a box of boards on four wheels, heaped with ore.
fn ore_cart() -> Made {
    let mut pieces = vec![
        cuboid([4., 1.5, 2.6], [0., 1.45, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([4.1, 0.25, 2.7], [0., 2.2, 0.], Paint::Worn),
        sphere([3.4, 0.9, 2.2], [0., 2.2, 0.], Paint::Ore),
        dodecahedron([0.6, 0.45, 0.5], [0.5, 2.6, 0.2], Paint::Gold).turned([20., 10., 0.]),
    ];
    for x in [-1.3, 1.3] {
        for z in [-1.4, 1.4] {
            pieces.push(wheel(1.2, 0.2, [x, 0.6, z], Paint::Worn));
        }
    }
    made("ore cart", pieces).first(&[Paint::Wood, Paint::Ore, Paint::Worn])
}

/// A pie cooling on a sill: a crust round berries, a lattice over them.
fn pie_on_a_sill() -> Made {
    let mut pieces = vec![
        post(1.3, 0.3, [0., 0.15, 0.], Paint::Food).tapered(1.1),
        post(1.05, 0.1, [0., 0.31, 0.], Paint::Berry),
    ];
    for yaw in [0., 90.] {
        for off in [-0.25, 0.25] {
            let [x, z] = yawed([0., off], yaw);
            pieces.push(cuboid([1.05, 0.1, 0.12], [x, 0.35, z], Paint::Food).turned([yaw, 0., 0.]));
        }
    }
    made("pie on a sill", pieces).first(&[Paint::Food, Paint::Berry])
}

/// A potter's wheel: a box frame, a turning wheel, a pot half thrown on it.
fn potters_wheel() -> Made {
    let pieces = vec![
        cuboid([2.4, 1.3, 2.], [0., 0.65, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([2.5, 0.15, 2.1], [0., 1.35, 0.], Paint::DarkWood),
        post(0.3, 0.2, [0., 1.5, 0.], Paint::Worn),
        post(1.6, 0.15, [0., 1.6, 0.], Paint::Wood),
        post(0.8, 0.65, [0., 2., 0.], Paint::Clay).tapered(0.7),
        post(0.55, 0.12, [0., 2.33, 0.], Paint::Gourd),
    ];
    made("potter's wheel", pieces).first(&[Paint::Wood, Paint::Clay, Paint::DarkWood])
}

/// A printing press: four square posts, a heavy head across them, the bed and platen, and a
/// screw turned by a bar.
fn printing_press() -> Made {
    let mut pieces = vec![
        cuboid([3.6, 0.6, 2.6], [0., 7.2, 0.], Paint::RedWood),
        cuboid([3.2, 0.4, 2.4], [0., 2.6, 0.], Paint::Wood),
        cuboid([2.4, 0.3, 1.8], [0., 3.95, 0.], Paint::Wood),
        cuboid([2.2, 0.12, 1.6], [0., 2.86, 0.], Paint::Cloth),
        post(0.55, 2.9, [0., 5.4, 0.], Paint::Worn),
        rod(0.2, 3., [0., 5., 0.], Paint::Worn, 40., 0.),
    ];
    for x in [-1.6, 1.6] {
        for z in [-1., 1.] {
            pieces.push(cuboid([0.5, 7., 0.5], [x, 3.5, z], Paint::RedWood).wearing(Material::Grain, 2.));
        }
    }
    made("printing press", pieces).first(&[Paint::RedWood, Paint::Wood, Paint::Worn])
}

/// A tub of water bound in two hoops, for a smith to quench in.
fn quench_tub() -> Made {
    let pieces = vec![
        post(2.6, 1.8, [0., 0.9, 0.], Paint::RedWood).wearing(Material::Grain, 1.5),
        post(2.2, 0.5, [0., 1.7, 0.], Paint::ClearWater).hole(),
        post(2.7, 0.2, [0., 0.38, 0.], Paint::Worn),
        post(2.7, 0.2, [0., 1.48, 0.], Paint::Worn),
    ];
    made("quench tub", pieces).first(&[Paint::RedWood, Paint::ClearWater, Paint::Worn])
}

/// A scribe's desk: a sloped writing top on square legs, a sheet and an ink pot on it.
fn scribes_desk() -> Made {
    let mut pieces = vec![
        cuboid([4., 0.2, 2.6], [0., 3.1, 0.], Paint::RedWood)
            .turned([0., 15., 0.])
            .wearing(Material::Planks, 2.),
        cuboid([4., 0.2, 0.6], [0., 3.32, -1.15], Paint::DarkWood),
        cuboid([1.1, 0.1, 1.4], [-0.5, 3.16, 0.], Paint::Cloth).turned([0., 15., 0.]),
        post(0.3, 0.3, [1.4, 3.53, -1.15], Paint::Glass),
        post(0.16, 0.12, [1.4, 3.72, -1.15], Paint::Stitching),
    ];
    pieces.extend(legs([3.6, 2.2], 2.9, 0.28, 0., Paint::DarkWood));
    made("scribe's desk", pieces).first(&[Paint::RedWood, Paint::DarkWood, Paint::Cloth])
}

/// A sewing table: cloth laid out on it, a pair of shears, a spool.
fn sewing_table() -> Made {
    let mut pieces = vec![cuboid([4., 0.3, 2.4], [0., 2.55, 0.], Paint::Wood).wearing(Material::Planks, 2.)];
    pieces.extend(legs([3.8, 2.2], 2.4, 0.3, 0., Paint::DarkWood));
    pieces.push(cuboid([2.2, 0.1, 1.6], [0., 2.75, 0.], Paint::Canvas).turned([15., 0., 0.]));
    pieces.push(cuboid([0.7, 0.1, 0.18], [1.2, 2.76, -0.6], Paint::Steel).turned([30., 0., 0.]));
    pieces.push(post(0.4, 0.45, [-1.4, 2.92, 0.7], Paint::Red));
    pieces.push(post(0.5, 0.1, [-1.4, 3.18, 0.7], Paint::PaleWood));
    made("sewing table", pieces).first(&[Paint::Wood, Paint::Canvas, Paint::DarkWood])
}

/// A round shield hung on a wall at -z: a painted face, a worn iron rim and boss.
fn shield_on_the_wall() -> Made {
    let face = |d: f64, t: f64, z: f64, paint: Paint| post(d, t, [0., 5., z], paint).turned([0., 90., 0.]);
    let pieces = vec![
        face(2.7, 0.15, 0., Paint::Worn),
        face(2.4, 0.15, 0.06, Paint::Red),
        cuboid([0.4, 2.3, 0.1], [0., 5., 0.14], Paint::Gold),
        sphere([0.7, 0.7, 0.4], [0., 5., 0.18], Paint::Steel),
    ];
    made("shield on the wall", pieces).first(&[Paint::Red, Paint::Worn, Paint::Gold])
}

/// A smith's forge: a stone hearth with coals burning on it, a hood and chimney rising at its
/// back, a quench of tools on its rail.
fn stone_forge() -> Made {
    let mut pieces = vec![
        cuboid([5., 2.8, 4.], [0., 1.4, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([5.2, 0.3, 4.2], [0., 2.85, 0.], Paint::LightStone),
        cuboid([3.4, 0.2, 2.6], [0., 3.02, 0.3], Paint::Coals),
        sphere([2.6, 0.35, 2.], [0., 3.12, 0.3], Paint::Glow),
        cuboid([3.4, 5., 0.8], [0., 5.3, -1.6], Paint::Stone).wearing(Material::Blocks, 2.),
        wedge([3.8, 2., 2.4], [0., 8., -0.8], Paint::Stone).turned([180., 0., 0.]),
        cuboid([0.15, 0.15, 3.], [-2.6, 2.48, 2.], Paint::Worn),
        rod(0.12, 1.4, [-2.6, 2.9, 1.2], Paint::Steel, 90., -60.),
    ];
    for (hex, size, at, ramp, tongues) in [
        ("#c22a08", [1.63, 1.13, 1.59], [0., 3.3, 0.3], 4, &FORGE_OUTER[..]),
        (
            "#ff8a1e",
            [1.23, 1.22, 1.22],
            [0., 3.5, 0.3],
            6,
            &FORGE_MIDDLE[..],
        ),
        ("#ffc23a", [0.72, 1.2, 0.72], [0., 3.6, 0.3], 5, &FORGE_CORE[..]),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.09, 0.92, tongues));
    }
    made("stone forge", pieces)
        .first(&[Paint::Stone, Paint::LightStone, Paint::Worn])
        .with("light", json!({"color": "#ff9a40", "motion": "flicker", "radius": 24, "strength": 1, "at": [0, 3.5, 0.3]}))
}

/// A sword laid on two pegs on a wall at -z.
fn sword_on_a_rack() -> Made {
    let pieces = vec![
        cuboid([4.6, 0.3, 0.25], [0., 4.05, 0.], Paint::DarkWood),
        cuboid([0.2, 0.3, 0.4], [-1.4, 4.35, 0.15], Paint::DarkWood),
        cuboid([0.2, 0.3, 0.4], [1.4, 4.35, 0.15], Paint::DarkWood),
        cuboid([3.4, 0.12, 0.3], [0.4, 4.52, 0.2], Paint::Steel),
        cuboid([0.15, 0.2, 0.9], [-1.35, 4.52, 0.2], Paint::Worn),
        rod(0.18, 0.7, [-1.8, 4.52, 0.2], Paint::Leather, 0., 0.),
        sphere([0.26, 0.26, 0.26], [-2.2, 4.52, 0.2], Paint::Worn),
    ];
    made("sword on a rack", pieces).first(&[Paint::Steel, Paint::DarkWood, Paint::Worn])
}

/// A tailor's dummy: a padded torso on a post, a round foot, a knob for a neck, a measure round it.
fn tailors_dummy() -> Made {
    let pieces = vec![
        post(1.4, 0.2, [0., 0.1, 0.], Paint::DarkWood),
        post(0.25, 3., [0., 1.6, 0.], Paint::Wood),
        sphere([1.5, 2.3, 1.05], [0., 4., 0.], Paint::Canvas).wearing(Material::Burlap, 1.),
        post(1.35, 0.15, [0., 3.75, 0.], Paint::Gold).tapered(1.05),
        post(0.35, 0.5, [0., 5.22, 0.], Paint::Wood),
        sphere([0.45, 0.3, 0.45], [0., 5.42, 0.], Paint::DarkWood),
    ];
    made("tailor's dummy", pieces).first(&[Paint::Canvas, Paint::Wood, Paint::DarkWood])
}

/// A tanner's vat of brown liquor, bound in hoops, a paddle in it.
fn tanning_vat() -> Made {
    let pieces = vec![
        post(4., 2.6, [0., 1.3, 0.], Paint::RedWood).wearing(Material::Grain, 1.5),
        post(3.6, 0.5, [0., 2.5, 0.], Paint::Fixed("#7a6438")).hole(),
        post(4.1, 0.25, [0., 0.5, 0.], Paint::Worn),
        post(4.1, 0.25, [0., 2.15, 0.], Paint::Worn),
        rod(0.15, 3.4, [0.8, 2.45, 0.3], Paint::Wood, 30., 12.),
    ];
    made("tanning vat", pieces).first(&[Paint::RedWood, Paint::Worn, Paint::Wood])
}

/// A smith's tongs and hammer lying on the floor.
fn tongs_and_hammer() -> Made {
    let pieces = vec![
        rod(0.12, 2.4, [0., 0.08, -0.2], Paint::Worn, 0., 0.),
        rod(0.12, 2.4, [0., 0.08, 0.1], Paint::Worn, 10., 0.),
        sphere([0.25, 0.2, 0.25], [0.05, 0.1, -0.05], Paint::Iron),
        rod(0.18, 1.8, [0., 0.1, 0.7], Paint::Wood, 0., 0.),
        cuboid([0.5, 0.32, 0.32], [0.9, 0.16, 0.7], Paint::Steel),
    ];
    made("tongs and hammer", pieces).first(&[Paint::Worn, Paint::Wood, Paint::Steel])
}

/// A rack of tools on a wall at -z: two rails, hammers and tongs hung between them.
fn tool_rack() -> Made {
    let mut pieces = vec![
        cuboid([5., 0.3, 0.22], [0., 5.75, 0.], Paint::DarkWood),
        cuboid([5., 0.3, 0.22], [0., 3.15, 0.], Paint::DarkWood),
    ];
    for k in 0..5 {
        let x = -2. + k as f64;
        pieces.push(cuboid([0.16, 2.4, 0.14], [x, 4.3, 0.18], Paint::Wood));
        pieces.push(if k % 2 == 0 {
            cuboid([0.32, 0.75, 0.16], [x, 3.45, 0.18], Paint::Steel)
        } else {
            cuboid([0.6, 0.35, 0.16], [x, 3.25, 0.18], Paint::Worn)
        });
    }
    made("tool rack", pieces).first(&[Paint::DarkWood, Paint::Wood, Paint::Steel])
}

/// A chandler's two vats of melted wax over a little fire, candles hung to dry.
fn wax_vats() -> Made {
    let pieces = vec![
        post(2., 1.4, [0., 0.7, 0.], Paint::Rusty),
        post(1.8, 0.3, [0., 1.3, 0.], Paint::Cloth).hole(),
        post(2.1, 0.15, [0., 1.38, 0.], Paint::Worn),
        post(1.6, 1.2, [2., 0.6, 0.3], Paint::Rusty),
        post(1.4, 0.3, [2., 1.1, 0.3], Paint::Cloth).hole(),
        post(1.7, 0.15, [2., 1.18, 0.3], Paint::Worn),
        cuboid([0.6, 0.25, 0.3], [1., 0.15, 0.15], Paint::Glow),
    ];
    made("wax vats", pieces)
        .first(&[Paint::Rusty, Paint::Cloth, Paint::Worn])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 10, "strength": 0.6, "at": [1, 1.3, 0.15]}))
}

/// Curls of wood shavings swept into a heap.
fn wood_shavings() -> Made {
    let mut pieces = vec![
        sphere([2.4, 0.3, 2.], [0., 0.05, 0.], Paint::PaleWood),
        sphere([1.2, 0.2, 1.], [0.8, 0.05, 0.6], Paint::LightWood),
    ];
    for k in 0..4 {
        let a = k as f64 * TAU / 4. + 0.4;
        pieces.push(rod(
            0.12,
            0.4,
            [a.cos() * 0.6, 0.17, a.sin() * 0.5],
            Paint::LightWood,
            k as f64 * 50.,
            0.,
        ));
    }
    made("wood shavings", pieces).first(&[Paint::PaleWood, Paint::LightWood])
}

/// `n` stoppered potion bottles huddled together, round-bodied, each a colour.
fn potions(r: &mut Steady, n: usize) -> Vec<Piece> {
    let paints = [Paint::Violet, Paint::Leaves, Paint::Red];
    let mut pieces = vec![];
    for k in 0..n {
        let a = r.next(0., TAU);
        let out = if k == 0 { 0. } else { r.next(0.25, 0.42) };
        let d = r.next(0.36, 0.6);
        pieces.extend(bottle(
            d,
            d * 1.45,
            [a.cos() * out, 0., a.sin() * out],
            paints[k % 3],
            true,
        ));
    }
    pieces
}

const FORGE_OUTER: [&str; 7] = [
    "AAgGf9gDAcgFf-gDAfgEf_gCAbgEgAgCARgEgBgCANgDgCgBAIgEgDgBAA",
    "AAgDf9gFAcgDf-gFAfgDgAgEAbgDgBgDARgDgDgDANgDgEgDAIgDgGgCAA",
    "AAf8f9gFAcf8f-gEAff8gAgDAbf9gBgDARf9gCgCANf9gEgCAIf9gFgCAA",
    "AAf6f9gCAcf7f-gBAff7gAgBAbf8gBgBARf8gCgAANf8gDgAAIf8gFgAAA",
    "AAf8f9f7Acf9f-f7Aff9f_f8Abf-gAf8ARf-gBf9ANf-gCf9AIf-gDf8AA",
    "AAgCf9f6AcgCf-f7AfgCgAf8AbgCgBf8ARgCgCf9ANgCgEf9AIgCgFf9AA",
    "AAgEf9f7AcgEf-f8AfgDgAf8AbgDgBf9ARgDgCf9ANgDgEf9AIgDgFf9AA",
];
const FORGE_MIDDLE: [&str; 5] = [
    "AAgDf7gBAagDf9gBAegDf_gBAagCgAgBAQgCgCgBAMgDgEgBAIgDgGgBAA",
    "AAgBf7gEAagBf9gDAegBf_gDAagBgBgCAQgBgCgCAMgBgEgDAIgBgGgDAA",
    "AAf8f7gBAaf9f9gBAef9f_gBAaf9gBgBAQf-gCgBAMf9gEgBAIf9gGgBAA",
    "AAf9f7f-Aaf9f9f-Aef-f_f-Aaf-gBf-AQf-gDf-AMf-gEf-AIf-gGf-AA",
    "AAgCf7f9AagCf9f9AegCf_f-AagCgAf-AQgCgCf-AMgCgEf-AIgCgGf-AA",
];
const FORGE_CORE: [&str; 3] = [
    "AAgBf6gAAXgBf8gAAagBf-gAAWgBgAgAAOgBgCgAALgCgEgBAHgCgFgBAA",
    "AAf_f6gBAXf_f8gBAaf_f-gBAWf_gAgBAOf_gCgBALf_gEgCAHf_gGgCAA",
    "AAgAf6f_AXgAf8f_AagAf-f_AWgAgAf_AOgAgBf_ALgAgDf-AHgAgFf9AA",
];
