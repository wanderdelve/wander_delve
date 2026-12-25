//! A town's streets: lamps and torches, wells, pumps and fountains, market stalls and carts,
//! signs and notice boards, benches, fences, walls, bridges and gates. Each keeps its old size,
//! front (+z, a wall at -z) and how it blocks, as scenes place them.

use crate::furniture::{legs, yawed};
use crate::kit::*;
use crate::sacred::{disc, embers};
use serde_json::json;
use std::f64::consts::TAU;

const NAME: &str = "street";

/// Inside a well or a lantern's window, unlit.
const DARK: Paint = Paint::Fixed("#2a2622");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        barrel_fire(),
        cart_axle(),
        cart_of_produce(),
        chimney_pot(),
        cobbled_drain().walk_through().see_through(),
        covered_stall(),
        crossroads_sign().see_through(),
        double_lamp_post().see_through(),
        drinking_fountain(),
        empty_crates(),
        flower_cart(),
        fruit_stall(),
        garden_bench(),
        hay_bale(),
        horse_trough(),
        market_bell().see_through(),
        milestone(),
        notice_board(),
        pillory(),
        plank_footbridge(),
        push_cart(),
        raised_toll_bar().see_through(),
        road_marker().see_through(),
        shop_sign().walk_through().see_through(),
        standing_torch().see_through(),
        stocks(),
        stone_archway(),
        stone_bridge(),
        stone_lantern(),
        stone_well(),
        striped_awning().see_through(),
        town_fountain(),
        village_lamp().see_through(),
        wall_torch().walk_through().see_through(),
        wanted_poster().see_through(),
        water_pump(),
        wattle_fence().see_through(),
        well_curb(),
        wooden_park_bench(),
        wrought_iron_gate().see_through(),
    ];
    for m in set(NAME, "baskets", 4, |r, k| {
        let [d, h] = [[2.1, 1.46], [1.76, 1.72], [1.67, 1.25], [1.83, 1.51]][k - 1];
        basket(
            r,
            d,
            h,
            [Paint::Red, Paint::Leaves, Paint::Leaves, Paint::Red][k - 1],
        )
    }) {
        all.push(m.first(&[Paint::Straw, Paint::Red, Paint::Leaves]).see_through());
    }
    for m in set(NAME, "low stone wall", 4, |r, k| {
        stone_wall(r, [1.78, 1.72, 1.79, 1.76][k - 1])
    }) {
        all.push(m.first(&[Paint::Stone, Paint::LightStone, Paint::Moss]));
    }
    for m in set(NAME, "picket fence", 2, |r, k| picket_fence(r, k == 2)) {
        all.push(m.first(&[Paint::Cloth, Paint::Weathered]).see_through());
    }
    for m in set(NAME, "stepping logs", 3, |_, k| stepping_logs(LOGS[k - 1])) {
        all.push(m.first(&[Paint::Bark, Paint::PaleWood]).see_through());
    }
    all
}

/// A spoked wheel `d` across and `wide` thick at `at`, its axle along x or along z: an iron tyre
/// on a wooden rim, `spokes` spokes, a hub.
pub(crate) fn spoked_wheel(
    d: f64,
    wide: f64,
    [x, y, z]: [f64; 3],
    along_x: bool,
    spokes: usize,
) -> Vec<Piece> {
    let rim = d / 2. - 0.12;
    let ring: Vec<[f64; 4]> = (0..=16)
        .map(|k| {
            let a = k as f64 * TAU / 16.;
            if along_x {
                [x, y + a.cos() * rim, z + a.sin() * rim, 0.14]
            } else {
                [x + a.cos() * rim, y + a.sin() * rim, z, 0.14]
            }
        })
        .collect();
    let mut pieces = vec![tubes(&[tube(ring)], Paint::Wood, Section::POLE)];
    let hub = d * 0.22;
    pieces.push(if along_x {
        rod(hub, wide * 1.6, [x, y, z], Paint::Worn, 0., 0.)
    } else {
        zrod(hub, wide * 1.6, [x, y, z], Paint::Worn)
    });
    for k in 0..spokes / 2 {
        let a = k as f64 * 360. / spokes as f64;
        pieces.push(if along_x {
            cuboid([0.14, d - 0.3, 0.18], [x, y, z], Paint::Wood).turned([0., a, 0.])
        } else {
            cuboid([0.18, d - 0.3, 0.14], [x, y, z], Paint::Wood).turned([0., 0., a])
        });
    }
    pieces
}

/// A fire burning in a rusted barrel: holes glowing round its side, embers rising.
fn barrel_fire() -> Made {
    let mut pieces = vec![
        post(2.2, 3., [0., 1.5, 0.], Paint::Rusty),
        post(2.26, 0.2, [0., 0.6, 0.], Paint::Iron),
        post(2.26, 0.2, [0., 2.4, 0.], Paint::Iron),
        post(1.9, 0.2, [0., 3., 0.], Paint::Coals),
    ];
    for k in 0..4 {
        let [x, z] = yawed([1.08, 0.], k as f64 * 90. + 45.);
        pieces.push(sphere(
            [0.3, 0.3, 0.3],
            [x, 1.5 + (k % 2) as f64 * 0.4, z],
            Paint::Glow,
        ));
    }
    for (hex, size, at, ramp, tongues) in [
        ("#c22a08", [1.71, 1.66, 1.8], [0., 3.55, 0.], 2, &BARREL_OUTER[..]),
        (
            "#ff8a1e",
            [1.25, 2.01, 1.25],
            [0., 3.75, 0.],
            4,
            &BARREL_MIDDLE[..],
        ),
        ("#ffc23a", [0.72, 2.17, 0.72], [0., 3.85, 0.], 3, &BARREL_CORE[..]),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.12, 1.56, tongues));
    }
    pieces.push(embers([1.6, 3.52, 1.6], [0., 5.49, 0.]));
    made("barrel fire", pieces)
        .first(&[Paint::Rusty, Paint::Iron, Paint::Coals])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 40, "strength": 1.3, "at": [0, 3.7, 0]}))
}

/// A wicker basket `d` across and `h` tall with its rim, heaped with `fill`.
fn basket(r: &mut Steady, d: f64, h: f64, fill: Paint) -> Vec<Piece> {
    let body = h - 0.3;
    let mut pieces = vec![
        post(d, body, [0., body / 2., 0.], Paint::Straw)
            .tapered(1.15)
            .wearing(Material::Thatch, 0.6),
        post(d * 1.1, 0.18, [0., body, 0.], Paint::OldStraw),
        post(d * 0.9, 0.16, [0., 0.08, 0.], Paint::OldStraw),
    ];
    for k in 0..5 {
        let [x, z] = if k == 0 {
            [0., 0.]
        } else {
            yawed([d * 0.25, 0.], k as f64 * 90. + r.next(0., 30.))
        };
        pieces.push(sphere(
            [0.5, 0.45, 0.5],
            [x, body + if k == 0 { 0.07 } else { -0.02 }, z],
            fill,
        ));
    }
    pieces
}

/// A cart's axle and its two spoked wheels, left standing.
fn cart_axle() -> Made {
    let mut pieces = vec![rod(0.4, 7.6, [0., 1.8, 0.], Paint::DarkWood, 0., 0.)];
    pieces.extend(spoked_wheel(3.7, 0.4, [-3.5, 1.85, 0.], true, 8));
    pieces.extend(spoked_wheel(3.7, 0.4, [3.5, 1.85, 0.], true, 8));
    made("cart axle", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Worn])
}

/// Six baskets of produce set out in two rows: apples, pears, oranges, greens, carrots.
fn cart_of_produce() -> Made {
    let fills = [
        Paint::Red,
        Paint::Gold,
        Paint::Gourd,
        Paint::Leaves,
        Paint::Gourd,
        Paint::Red,
    ];
    let mut pieces = vec![];
    for (k, [x, z]) in [
        [-1.6, -3.6],
        [-1.6, 0.],
        [-1.6, 3.6],
        [1.6, -3.6],
        [1.6, 0.],
        [1.6, 3.6],
    ]
    .into_iter()
    .enumerate()
    {
        pieces.push(
            post(2.8, 1.2, [x, 0.6, z], Paint::Straw)
                .tapered(1.1)
                .wearing(Material::Thatch, 0.6),
        );
        pieces.push(post(3., 0.2, [x, 1.2, z], Paint::OldStraw));
        pieces.push(sphere([2.5, 1.2, 2.5], [x, 1.3, z], fills[k]));
    }
    made("cart of produce", pieces).first(&[Paint::Straw, Paint::Red, Paint::Gold])
}

/// A clay chimney pot: a tapering body, a band and a lip, its dark flue.
fn chimney_pot() -> Made {
    let pieces = vec![
        post(1.3, 2.2, [0., 1.1, 0.], Paint::Clay).tapered(0.75),
        post(1.12, 0.2, [0., 1.5, 0.], Paint::Brick),
        post(1.1, 0.25, [0., 2.33, 0.], Paint::Clay),
        post(0.8, 0.12, [0., 2.42, 0.], DARK),
    ];
    made("chimney pot", pieces).first(&[Paint::Clay, Paint::Brick])
}

/// A cobbled drain: a stone surround, a dark channel, an iron grate over it.
fn cobbled_drain() -> Made {
    let mut pieces = vec![
        cuboid([4., 0.1, 2.4], [0., 0.05, 0.], Paint::Stone).wearing(Material::Cobbles, 1.),
        cuboid([2.6, 0.12, 1.2], [0., 0.06, 0.], Paint::LightStone),
        cuboid([2.4, 0.13, 1.], [0., 0.065, 0.], DARK),
    ];
    for x in [-0.9, -0.3, 0.3, 0.9] {
        pieces.push(cuboid([0.14, 0.14, 1.], [x, 0.07, 0.], Paint::Iron));
    }
    made("cobbled drain", pieces).first(&[Paint::Stone, Paint::Iron])
}

/// A covered stall: a table with a cloth, four poles and a striped canopy sloping to the front,
/// goods laid out.
fn covered_stall() -> Made {
    let mut pieces = vec![
        cuboid([7., 0.25, 3.], [0., 2.67, 0.], Paint::Wood).wearing(Material::Planks, 2.),
        cuboid([7.1, 0.9, 0.1], [0., 2.3, 1.52], Paint::Blue),
        cuboid([7.1, 0.2, 0.12], [0., 1.85, 1.53], Paint::Gold),
    ];
    pieces.extend(legs([7., 3.], 2.55, 0.3, 0.1, Paint::DarkWood));
    for (x, z, h) in [
        (-3.4, -1.4, 7.4),
        (3.4, -1.4, 7.4),
        (-3.4, 1.4, 6.4),
        (3.4, 1.4, 6.4),
    ] {
        pieces.push(post(0.2, h, [x, h / 2., z], Paint::DarkWood));
    }
    for k in 0..4 {
        let paint = if k % 2 == 0 { Paint::Blue } else { Paint::Cloth };
        pieces.push(cuboid([2., 0.12, 4.], [-3. + k as f64 * 2., 6.9, 0.], paint).turned([0., 18., 0.]));
        pieces.push(cuboid([2., 0.5, 0.1], [-3. + k as f64 * 2., 6.05, 1.98], paint));
    }
    for (x, paint) in [
        (-2.4, Paint::Red),
        (-0.8, Paint::Gold),
        (0.8, Paint::Cloth),
        (2.4, Paint::Leaves),
    ] {
        pieces.push(sphere([1.2, 0.45, 1.], [x, 2.95, 0.], paint));
    }
    made("covered stall", pieces).first(&[Paint::Blue, Paint::Cloth, Paint::Wood])
}

/// A signpost at a crossroads: a post with a cap, three arrowed boards pointing three ways.
fn crossroads_sign() -> Made {
    let mut pieces = vec![
        post(0.4, 8.8, [0., 4.4, 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        cone([0.6, 0.4, 0.6], [0., 9.0, 0.], Paint::DarkWood),
    ];
    for (y, yaw, long) in [(8., 0., 3.6), (6.8, 200., 3.6), (5.6, -30., 3.)] {
        let [x, z] = yawed([long / 2. - 0.1, 0.], yaw);
        pieces.push(cuboid([long - 0.4, 0.8, 0.15], [x, y, z], Paint::Wood).turned([yaw, 0., 0.]));
        let [tx, tz] = yawed([long - 0.1, 0.], yaw);
        pieces.push(cuboid([0.57, 0.57, 0.15], [tx, y, tz], Paint::Wood).turned([yaw, 0., 45.]));
        let [lx, lz] = yawed([long / 2. - 0.2, 0.], yaw);
        pieces.push(cuboid([long - 1.2, 0.12, 0.17], [lx, y, lz], Paint::DarkWood).turned([yaw, 0., 0.]));
    }
    made("crossroads sign", pieces).first(&[Paint::Wood, Paint::Weathered, Paint::DarkWood])
}

/// An iron lantern hung at `at`: a cap, four corner bars round a glowing glass.
pub(crate) fn lantern(at: [f64; 3]) -> Vec<Piece> {
    let [x, y, z] = at;
    let mut pieces = vec![
        cone([1., 0.45, 1.], [x, y + 0.65, z], Paint::Iron),
        post(0.2, 0.2, [x, y + 0.95, z], Paint::Iron),
        cuboid([0.55, 0.75, 0.55], [x, y, z], Paint::Shining("#f0d890", 85)),
        cuboid([0.7, 0.12, 0.7], [x, y - 0.42, z], Paint::Iron),
    ];
    for [dx, dz] in [[-0.2, -0.2], [0.2, -0.2], [-0.2, 0.2], [0.2, 0.2]] {
        pieces.push(post(0.1, 0.9, [x + dx, y, z + dz], Paint::Iron));
    }
    pieces
}

/// A lamp post with an arm each way, a lantern hung from each.
fn double_lamp_post() -> Made {
    let mut pieces = vec![
        post(0.35, 9.6, [0., 5., 0.], Paint::Iron),
        post(1., 0.4, [0., 0.2, 0.], Paint::Iron).tapered(0.6),
        post(0.5, 0.3, [0., 1.5, 0.], Paint::Worn),
        cuboid([3.6, 0.15, 0.15], [0., 10.07, 0.], Paint::Iron),
        sphere([0.35, 0.35, 0.35], [0., 10.15, 0.], Paint::Worn),
    ];
    for x in [-1.6, 1.6] {
        pieces.extend(lantern([x, 9.15, 0.]));
    }
    pieces.push(flame(
        [3.42, 0.4, 0.22],
        [0., 9.1, 0.],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &DOUBLE_LAMP[..],
    ));
    made("double lamp post", pieces)
        .first(&[Paint::Iron, Paint::Worn])
        .with("light", json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 40, "strength": 1, "at": [-1.6, 9.45, 0], "also": [[1.6, 9.45, 0]]}))
}

/// A drinking fountain against a wall: a stone back with a cap, a brass spout over a basin.
fn drinking_fountain() -> Made {
    let pieces = vec![
        cuboid([2.4, 4.6, 0.8], [0., 2.3, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        pyramid([2.6, 0.4, 1.], [0., 4.8, 0.], Paint::LightStone),
        cuboid([2.8, 1., 1.8], [0., 0.5, 1.], Paint::Stone).wearing(Material::Blocks, 1.),
        cuboid([2.9, 0.15, 1.9], [0., 1.02, 1.], Paint::LightStone),
        cuboid([2.2, 0.1, 1.2], [0., 1.05, 1.], Paint::ClearWater),
        disc(0.8, 0.2, [0., 3.1, 0.45], Paint::Bronze),
        cuboid([0.2, 0.2, 0.7], [0., 2.9, 0.65], Paint::Bronze),
        post(0.12, 1.7, [0., 1.95, 0.95], Paint::Fixed("#a8c8d8")),
    ];
    made("drinking fountain", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Bronze])
}

/// A crate of slats `[w, h, d]` with dark battens on its corners.
pub(crate) fn crate_box(size: [f64; 3], at: [f64; 3], turn: [f64; 3]) -> Vec<Piece> {
    let [w, h, d] = size;
    vec![
        cuboid(size, at, Paint::LightWood)
            .turned(turn)
            .wearing(Material::Boards, 0.5),
        cuboid(
            [w + 0.06, 0.18, d + 0.06],
            [at[0], at[1] + h / 2. - 0.1, at[2]],
            Paint::DarkWood,
        )
        .turned(turn),
        cuboid(
            [w + 0.06, 0.18, d + 0.06],
            [at[0], at[1] - h / 2. + 0.1, at[2]],
            Paint::DarkWood,
        )
        .turned(turn),
    ]
}

/// Empty crates stacked anyhow.
fn empty_crates() -> Made {
    let mut pieces = crate_box([2., 1.4, 2.], [-1.2, 0.7, 0.], [12., 0., 0.]);
    pieces.extend(crate_box([1.8, 1.2, 1.8], [1.1, 0.6, 0.6], [-18., 0., 0.]));
    pieces.extend(crate_box([1.9, 1.3, 1.9], [-0.4, 2.05, 0.], [30., 8., 8.]));
    made("empty crates", pieces).first(&[Paint::LightWood, Paint::DarkWood])
}

/// A flower cart: a board bed on two spoked wheels, heaped with pink and yellow flowers in leaf,
/// its handles out to +x.
fn flower_cart() -> Made {
    let mut pieces = vec![
        cuboid([5., 1., 3.], [0., 2.1, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([5.1, 0.15, 3.1], [0., 2.6, 0.], Paint::DarkWood),
        rod(0.2, 3., [3.6, 2., -0.8], Paint::DarkWood, 0., -12.),
        rod(0.2, 3., [3.6, 2., 0.8], Paint::DarkWood, 0., -12.),
        cuboid([0.25, 1.5, 0.25], [-2.2, 0.8, 0.], Paint::DarkWood),
    ];
    pieces.extend(spoked_wheel(3., 0.2, [0.5, 1.5, -1.7], false, 6));
    pieces.extend(spoked_wheel(3., 0.2, [0.5, 1.5, 1.7], false, 6));
    for (k, x) in [-1.6, -0.5, 0.6, 1.7].into_iter().enumerate() {
        pieces.push(sphere([1.25, 0.6, 2.5], [x, 2.65, 0.], Paint::Leaves));
        pieces.push(sphere(
            [0.9, 0.55, 1.9],
            [x, 2.92, 0.],
            if k % 2 == 0 {
                Paint::Fixed("#c84a70")
            } else {
                Paint::Gold
            },
        ));
    }
    made("flower cart", pieces).first(&[Paint::Wood, Paint::Leaves, Paint::Gold])
}

/// A fruit stall: a board counter, a sloped tray of fruit, a striped cloth along its front.
fn fruit_stall() -> Made {
    let mut pieces = vec![
        cuboid([6., 2., 2.4], [0., 1., 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([6.2, 0.2, 2.5], [0., 2.3, 0.], Paint::DarkWood).turned([0., 18., 0.]),
        cuboid([6.05, 0.6, 0.1], [0., 1.5, 1.22], Paint::Red),
        cuboid([6.05, 0.2, 0.12], [0., 1.15, 1.23], Paint::Cloth),
    ];
    for (k, x) in [-2.2, -1.1, 0., 1.1, 2.2].into_iter().enumerate() {
        pieces.push(sphere(
            [1., 0.5, 1.2],
            [x, 2.55, 0.],
            if k % 2 == 0 { Paint::Red } else { Paint::Gold },
        ));
    }
    made("fruit stall", pieces).first(&[Paint::Wood, Paint::Red, Paint::Gold])
}

/// A stone garden bench: a moulded slab on two carved legs.
fn garden_bench() -> Made {
    let pieces = vec![
        cuboid([5.6, 0.35, 1.6], [0., 1.62, 0.], Paint::LightStone).wearing(Material::Stone, 2.),
        cuboid([5.4, 0.15, 1.5], [0., 1.4, 0.], Paint::Stone),
        cuboid([1., 1.3, 1.4], [-2., 0.65, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        cuboid([1., 1.3, 1.4], [2., 0.65, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        cuboid([1.2, 0.2, 1.5], [-2., 0.1, 0.], Paint::LightStone),
        cuboid([1.2, 0.2, 1.5], [2., 0.1, 0.], Paint::LightStone),
    ];
    made("garden bench", pieces).first(&[Paint::LightStone, Paint::Stone])
}

/// A bale of hay bound with two twines.
fn hay_bale() -> Made {
    let pieces = vec![
        cuboid([4., 2., 2.2], [0., 1., 0.], Paint::Straw).wearing(Material::Thatch, 1.),
        cuboid([0.15, 2.04, 2.24], [-1.1, 1., 0.], Paint::Rope),
        cuboid([0.15, 2.04, 2.24], [1.1, 1., 0.], Paint::Rope),
        sphere([1.2, 0.4, 0.8], [1.6, 0.15, 1.2], Paint::OldStraw),
    ];
    made("hay bale", pieces).first(&[Paint::Straw, Paint::Rope])
}

/// A horse trough of boards bound in iron, full of water.
fn horse_trough() -> Made {
    let pieces = vec![
        cuboid([7., 1.6, 2.4], [0., 0.95, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([6.6, 0.12, 2.], [0., 1.74, 0.], Paint::ClearWater),
        cuboid([0.2, 1.68, 2.48], [-2.5, 0.95, 0.], Paint::Iron),
        cuboid([0.2, 1.68, 2.48], [2.5, 0.95, 0.], Paint::Iron),
        cuboid([0.6, 0.15, 2.4], [-3., 0.07, 0.], Paint::DarkWood),
        cuboid([0.6, 0.15, 2.4], [3., 0.07, 0.], Paint::DarkWood),
    ];
    made("horse trough", pieces).first(&[Paint::Wood, Paint::ClearWater, Paint::Iron])
}

/// A dry stone wall `h` tall and twelve feet long: three courses of rough stones, capped.
fn stone_wall(r: &mut Steady, h: f64) -> Vec<Piece> {
    let mut pieces = vec![];
    for (course, y) in [(0, 0.35), (1, 0.85)] {
        let mut x = -5.6 + course as f64 * 0.5;
        while x < 5.4 {
            let w = r.next(1.3, 2.).min(5.9 - x);
            let paint = if r.next(0., 1.) < 0.3 {
                Paint::LightStone
            } else {
                Paint::Stone
            };
            pieces.push(
                dodecahedron(
                    [w, 0.6, r.next(1.5, 1.8)],
                    [x + w / 2., y, r.next(-0.08, 0.08)],
                    paint,
                )
                .turned([r.next(-8., 8.), r.next(-4., 4.), r.next(-4., 4.)]),
            );
            x += w * 0.92;
        }
    }
    let cap = h - 0.3;
    let mut x = -5.8;
    while x < 5.6 {
        let w = r.next(0.6, 0.9);
        pieces.push(
            cuboid([0.35, 0.6, 1.4], [x + w / 2., cap, 0.], Paint::LightStone).turned([
                r.next(-6., 6.),
                0.,
                r.next(-12., 12.),
            ]),
        );
        x += w;
    }
    pieces.push(sphere([2.4, 0.4, 1.9], [r.next(-3., 3.), 0.15, 0.3], Paint::Moss));
    pieces
}

/// A market bell on a post: an arm with its brace, a bronze bell, its pull rope.
fn market_bell() -> Made {
    let pieces = vec![
        post(0.5, 9., [0., 4.5, 0.], Paint::Weathered).wearing(Material::Grain, 2.),
        cuboid([2.4, 0.3, 0.3], [0.9, 8.95, 0.], Paint::DarkWood),
        rod(0.2, 1.4, [0.5, 8.3, 0.], Paint::DarkWood, 0., 45.),
        post(0.15, 0.25, [1.6, 8.7, 0.], Paint::Worn),
        post(0.7, 0.45, [1.6, 8.4, 0.], Paint::Bronze).tapered(0.7),
        post(1.4, 1.1, [1.6, 7.65, 0.], Paint::Bronze).tapered(0.55),
        post(1.55, 0.15, [1.6, 7.1, 0.], Paint::Gold),
        post(0.1, 2.4, [1.6, 5.9, 0.], Paint::Rope),
    ];
    made("market bell", pieces).first(&[Paint::Bronze, Paint::Weathered, Paint::DarkWood])
}

/// A roadside milestone: a rounded slab, a carved panel on its face, its foot in the ground.
fn milestone() -> Made {
    let pieces = vec![
        cuboid([1.6, 3., 1.], [0., 1.5, 0.], Paint::Stone).wearing(Material::Stone, 1.5),
        disc(1.6, 1., [0., 3., 0.], Paint::Stone),
        cuboid([1., 1., 0.1], [0., 2.2, 0.5], Paint::LightStone),
        cuboid([0.6, 0.12, 0.12], [0., 2.4, 0.56], Paint::Stone),
        cuboid([0.4, 0.12, 0.12], [0., 2.05, 0.56], Paint::Stone),
        sphere([1.6, 0.35, 1.2], [0., 0.08, 0.2], Paint::Moss),
    ];
    made("milestone", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// A notice board: two posts, a board under a little shingled roof, notices pinned to it.
fn notice_board() -> Made {
    let mut pieces = vec![
        cuboid([0.5, 8., 0.5], [-3., 4., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([0.5, 8., 0.5], [3., 4., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([5.6, 3.8, 0.2], [0., 5.4, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([6., 0.25, 0.3], [0., 3.4, 0.], Paint::DarkWood),
        wedge([7.4, 0.8, 1.], [0., 8., 0.5], Paint::RoofRed).wearing(Material::Shingles, 1.),
        wedge([7.4, 0.8, 1.], [0., 8., -0.5], Paint::RoofRed)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 1.),
    ];
    for (x, y, tilt) in [
        (-1.6, 5.45, 4.),
        (0.4, 4.65, -3.),
        (1.9, 5.65, 2.),
        (-0.4, 6.05, -5.),
    ] {
        pieces.push(cuboid([1.1, 1.3, 0.1], [x, y, 0.12], Paint::Cloth).turned([0., 0., tilt]));
        pieces.push(sphere([0.14, 0.14, 0.1], [x, y + 0.52, 0.18], Paint::Red));
    }
    made("notice board", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Cloth])
}

/// A white picket fence: two rails and nine pointed pickets; the second has one off askew.
fn picket_fence(r: &mut Steady, worn: bool) -> Vec<Piece> {
    let mut pieces = vec![
        cuboid([8., 0.22, 0.2], [0., 1.1, 0.], Paint::Weathered),
        cuboid([8., 0.22, 0.2], [0., 2.7, 0.], Paint::Weathered),
    ];
    let odd = if worn { (r.next(1., 8.)) as usize } else { 99 };
    for k in 0..9 {
        let x = -3.8 + k as f64 * 0.95;
        let roll = if k == odd { 7. } else { 0. };
        pieces.push(cuboid([0.5, 3.2, 0.12], [x, 1.6, 0.16], Paint::Cloth).turned([0., 0., roll]));
        pieces.push(
            pyramid(
                [0.5, 0.4, 0.12],
                [x - roll.to_radians().sin() * 1.8, 3.4, 0.16],
                Paint::Cloth,
            )
            .turned([0., 0., roll]),
        );
    }
    pieces
}

/// A pillory on a step: a post, a hinged yoke with holes for head and hands.
fn pillory() -> Made {
    let pieces = vec![
        cuboid([3., 0.5, 2.], [0., 0.25, 0.], Paint::Wood).wearing(Material::Planks, 1.5),
        post(0.6, 5.3, [0., 3.15, 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        cuboid([4., 0.5, 0.5], [0., 5.05, 0.], Paint::Wood),
        cuboid([4., 0.5, 0.5], [0., 5.55, 0.], Paint::Wood),
        disc(0.55, 0.52, [0., 5.3, 0.], DARK),
        disc(0.35, 0.52, [-1.3, 5.3, 0.], DARK),
        disc(0.35, 0.52, [1.3, 5.3, 0.], DARK),
        cuboid([0.2, 1.1, 0.55], [-1.95, 5.3, 0.], Paint::Iron),
    ];
    made("pillory", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Iron])
}

/// A plank footbridge: a deck of planks on two stringers, posts at its ends, sagging rope rails.
fn plank_footbridge() -> Made {
    let sag = |z: f64| -> Vec<[f64; 4]> {
        (0..=8)
            .map(|k| {
                let x = -6. + k as f64 * 1.5;
                [x, 3.75 - (1. - (x / 6.).powi(2)) * 0.45, z, 0.07]
            })
            .collect()
    };
    let mut pieces = vec![
        cuboid([14., 0.3, 3.6], [0., 1.45, 0.], Paint::Wood).wearing(Material::Planks, 1.),
        cuboid([14., 0.4, 0.3], [0., 1.15, -1.5], Paint::DarkWood),
        cuboid([14., 0.4, 0.3], [0., 1.15, 1.5], Paint::DarkWood),
        tubes(&[tube(sag(-1.8)), tube(sag(1.8))], Paint::Rope, Section::POLE),
    ];
    for x in [-6., 6.] {
        for z in [-1.8, 1.8] {
            pieces.push(post(0.4, 4., [x, 2., z], Paint::Weathered).wearing(Material::Grain, 1.));
        }
    }
    made("plank footbridge", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Rope])
}

/// A big push cart: a board bed on two spoked wheels, legs and handles, four posts carrying a
/// striped roof.
fn push_cart() -> Made {
    let mut pieces = vec![
        cuboid([7., 0.4, 12.], [0., 3.4, 0.], Paint::Wood).wearing(Material::Planks, 2.),
        cuboid([0.3, 2., 12.], [-3.35, 4.2, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([0.3, 2., 12.], [3.35, 4.2, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([6.4, 2., 0.3], [0., 4.2, -5.85], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([6.4, 2., 0.3], [0., 4.2, 5.85], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([0.3, 0.4, 5.], [-2.6, 3.2, -8.5], Paint::DarkWood),
        cuboid([0.3, 0.4, 5.], [2.6, 3.2, -8.5], Paint::DarkWood),
        cuboid([5.5, 0.4, 0.3], [0., 3.2, -11.], Paint::DarkWood),
        cuboid([0.4, 3.2, 0.4], [-3.1, 1.6, 5.2], Paint::DarkWood),
        cuboid([0.4, 3.2, 0.4], [3.1, 1.6, 5.2], Paint::DarkWood),
        rod(0.4, 8.2, [0., 1.8, 0.], Paint::DarkWood, 0., 0.),
    ];
    pieces.extend(spoked_wheel(3.6, 0.4, [-3.85, 1.8, 0.], true, 4));
    pieces.extend(spoked_wheel(3.6, 0.4, [3.85, 1.8, 0.], true, 4));
    for x in [-3.3, 3.3] {
        for z in [-5.8, 5.8] {
            pieces.push(cuboid([0.4, 6., 0.4], [x, 6.6, z], Paint::DarkWood));
        }
    }
    for k in 0..4 {
        let z = -4.5 + 3. * k as f64;
        let paint = if k % 2 == 0 { Paint::Red } else { Paint::Cloth };
        let other = if k % 2 == 0 { Paint::Cloth } else { Paint::Red };
        pieces.push(cuboid([0.2, 5.22, 3.1], [-2.5, 10.25, z], paint).turned([0., 0., -73.3]));
        pieces.push(cuboid([0.2, 5.22, 3.1], [2.5, 10.25, z], other).turned([0., 0., 73.3]));
    }
    made("push cart", pieces).first(&[Paint::Wood, Paint::Red, Paint::Cloth])
}

/// A toll bar raised up on its post: a striped bar swung high, its counterweight at the foot.
fn raised_toll_bar() -> Made {
    let mut pieces = vec![
        cuboid([1.2, 5., 1.2], [0., 2.5, 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        cuboid([1.6, 0.6, 1.6], [0., 5.3, 0.], Paint::Wood),
        zrod(0.5, 1.7, [0., 5.6, 0.], Paint::Iron),
        cuboid([1.4, 1.4, 1.4], [-0.6, 3.9, 0.], Paint::Stone).wearing(Material::Blocks, 0.7),
    ];
    for k in 0..6 {
        let paint = if k % 2 == 0 { Paint::Red } else { Paint::Cloth };
        pieces.push(
            post(
                0.5,
                3.,
                [0.39 + k as f64 * 0.776, 7.05 + k as f64 * 2.898, 0.],
                paint,
            )
            .turned([0., 0., -15.]),
        );
    }
    made("raised toll bar", pieces).first(&[Paint::Red, Paint::Cloth, Paint::DarkWood])
}

/// A wooden road marker: a post with a white band and a red tip.
fn road_marker() -> Made {
    let pieces = vec![
        post(0.4, 3.4, [0., 1.7, 0.], Paint::Weathered).wearing(Material::Grain, 1.),
        cuboid([0.45, 0.8, 0.45], [0., 3.3, 0.], Paint::Cloth),
        pyramid([0.45, 0.3, 0.45], [0., 3.85, 0.], Paint::Red),
    ];
    made("road marker", pieces).first(&[Paint::Weathered, Paint::Cloth, Paint::Red])
}

/// A shop sign hung on a wall at -z: an iron bracket with a scroll, chains, a framed board.
fn shop_sign() -> Made {
    let pieces = vec![
        cuboid([0.3, 1., 0.15], [0., 7.6, 0.], Paint::Iron),
        rod(0.12, 3., [1.4, 8., 0.], Paint::Iron, 0., 0.),
        rod(0.1, 1.3, [0.6, 7.6, 0.], Paint::Iron, 0., 40.),
        sphere([0.2, 0.2, 0.2], [2.9, 8., 0.], Paint::Worn),
        cuboid([0.1, 0.4, 0.1], [0.6, 7.8, 0.], Paint::Worn),
        cuboid([0.1, 0.4, 0.1], [2.4, 7.8, 0.], Paint::Worn),
        cuboid([2.4, 1.5, 0.14], [1.5, 6.95, 0.], Paint::DarkWood),
        cuboid([2., 1.1, 0.16], [1.5, 6.95, 0.], Paint::Gold),
        disc(0.6, 0.18, [1.5, 6.95, 0.], Paint::Red),
    ];
    made("shop sign", pieces).first(&[Paint::DarkWood, Paint::Gold, Paint::Iron])
}

/// A standing torch: a pole, an iron cup wrapped in pitch-soaked rags, burning.
fn standing_torch() -> Made {
    let mut pieces = vec![
        post(0.25, 5.4, [0., 2.7, 0.], Paint::Wood).wearing(Material::Grain, 1.),
        post(0.5, 0.8, [0., 5.6, 0.], Paint::Iron).tapered(1.3),
        post(0.45, 0.3, [0., 6.05, 0.], Paint::Coals),
        post(0.3, 0.12, [0., 5.1, 0.], Paint::Rope),
    ];
    for (hex, size, at, ramp, tongues) in [
        ("#c22a08", [0.77, 0.98, 0.77], [0., 6.35, 0.], 3, &TORCH_OUTER[..]),
        (
            "#ff8a1e",
            [0.61, 1.15, 0.54],
            [0., 6.45, 0.],
            5,
            &TORCH_MIDDLE[..],
        ),
        ("#ffc23a", [0.3, 1.44, 0.32], [0., 6.65, 0.], 4, &TORCH_CORE[..]),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.06, 0.99, tongues));
    }
    made("standing torch", pieces)
        .first(&[Paint::Wood, Paint::Iron])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 30, "strength": 1.1, "at": [0, 6.7, 0]}))
}

/// The old stepping logs' places and sizes.
const LOGS: [&[[f64; 3]]; 3] = [
    &[
        [-1.09, -1.28, 1.5],
        [-1.59, -0.64, 1.38],
        [0.89, 1.98, 1.37],
        [0.25, 1.15, 1.54],
    ],
    &[[1.55, -0.63, 1.93], [-1.69, -1.12, 1.37], [0.74, -0.23, 1.98]],
    &[
        [-0.24, 0.02, 1.51],
        [0.59, -1.22, 1.98],
        [1.68, -1.36, 1.61],
        [0.18, 1.33, 1.41],
        [1.56, -1.7, 1.39],
    ],
];

/// Rounds of log set in the ground to step on: bark sides, pale cut tops with a ring.
fn stepping_logs(logs: &[[f64; 3]]) -> Vec<Piece> {
    let mut pieces = vec![];
    for &[x, z, d] in logs {
        pieces.push(post(d, 0.4, [x, 0.2, z], Paint::Bark).wearing(Material::Grain, 0.8));
        pieces.push(post(d * 0.9, 0.1, [x, 0.41, z], Paint::PaleWood));
        if pieces.len() < 14 {
            pieces.push(post(d * 0.45, 0.11, [x, 0.42, z], Paint::LightWood));
        }
    }
    pieces
}

/// The stocks: two posts, a yoke of two boards with holes for the feet, iron straps.
fn stocks() -> Made {
    let mut pieces = vec![
        cuboid([0.5, 4., 0.5], [-2.4, 2., 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        cuboid([0.5, 4., 0.5], [2.4, 2., 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        cuboid([5.4, 0.5, 0.5], [0., 2.85, 0.], Paint::Wood),
        cuboid([5.4, 0.5, 0.5], [0., 3.35, 0.], Paint::Wood),
        cuboid([5.6, 0.2, 0.6], [0., 3.7, 0.], Paint::DarkWood),
    ];
    for x in [-1.3, 0., 1.3] {
        pieces.push(disc(0.5, 0.52, [x, 3.1, 0.], DARK));
    }
    for x in [-2., 2.] {
        pieces.push(cuboid([0.2, 1.1, 0.54], [x, 3.1, 0.], Paint::Iron));
    }
    made("stocks", pieces).first(&[Paint::Wood, Paint::DarkWood, Paint::Iron])
}

/// A stone archway: two block piers, an arch of voussoirs with its keystone, a lintel course.
fn stone_archway() -> Made {
    let pieces = vec![
        cuboid([2.4, 11., 3.], [-5., 5.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([2.4, 11., 3.], [5., 5.5, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([2.8, 0.6, 3.3], [-5., 0.3, 0.], Paint::LightStone),
        cuboid([2.8, 0.6, 3.3], [5., 0.3, 0.], Paint::LightStone),
        cuboid([12.4, 2.6, 3.], [0., 12.7, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([12.8, 0.4, 3.3], [0., 11.2, 0.], Paint::LightStone),
        cuboid([12.8, 0.3, 3.3], [0., 13.85, 0.], Paint::LightStone),
        wedge([2., 2., 3.], [-3., 10., 0.], Paint::Stone).turned([180., 0., 0.]),
        wedge([2., 2., 3.], [3., 10., 0.], Paint::Stone),
        cuboid([1.1, 1.6, 3.1], [-1.5, 10.5, 0.], Paint::LightStone).turned([0., 0., -20.]),
        cuboid([1.1, 1.6, 3.1], [1.5, 10.5, 0.], Paint::LightStone).turned([0., 0., 20.]),
        cuboid([1.2, 1.8, 3.2], [0., 10.7, 0.], Paint::LightStone),
    ];
    made("stone archway", pieces).first(&[Paint::Stone, Paint::LightStone])
}

/// A stone bridge: approaches on two abutments, a deck rising over its middle, low kerbs.
fn stone_bridge() -> Made {
    let pieces = vec![
        cuboid([9., 0.8, 7.], [-7., 3.2, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([9., 0.8, 7.], [7., 3.2, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([6., 0.8, 7.], [-2.6, 3.9, 0.], Paint::Stone)
            .turned([0., 0., 18.])
            .wearing(Material::Blocks, 2.),
        cuboid([6., 0.8, 7.], [2.6, 3.9, 0.], Paint::Stone)
            .turned([0., 0., -18.])
            .wearing(Material::Blocks, 2.),
        cuboid([2., 3., 7.], [-9.6, 1.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([2., 3., 7.], [9.6, 1.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([9., 0.15, 6.4], [-7., 3.65, 0.], Paint::LightStone).wearing(Material::Cobbles, 1.),
        cuboid([9., 0.15, 6.4], [7., 3.65, 0.], Paint::LightStone).wearing(Material::Cobbles, 1.),
        cuboid([2.2, 3.2, 1.], [0., 1.7, -3.], Paint::Stone).turned([0., 0., 45.]),
        cuboid([2.2, 3.2, 1.], [0., 1.7, 3.], Paint::Stone).turned([0., 0., 45.]),
    ];
    made("stone bridge", pieces).first(&[Paint::Stone, Paint::LightStone])
}

/// A stone lantern: a stepped foot, a round shaft, a firebox with a glowing window, a roof.
fn stone_lantern() -> Made {
    let pieces = vec![
        cuboid([1.8, 0.5, 1.8], [0., 0.25, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        post(1.1, 0.3, [0., 0.65, 0.], Paint::LightStone),
        post(0.7, 2.2, [0., 1.9, 0.], Paint::Stone),
        cuboid([1.6, 0.25, 1.6], [0., 3.07, 0.], Paint::LightStone),
        cuboid([1.4, 1.1, 1.4], [0., 3.55, 0.], Paint::Stone),
        cuboid([0.9, 0.7, 1.42], [0., 3.55, 0.], Paint::Fixed("#ffd27a")).hole(),
        pyramid([2., 1., 2.], [0., 4.6, 0.], Paint::LightStone),
        flame(
            [0.16, 0.35, 0.16],
            [0., 3.4, 0.],
            "#ffc23a",
            3,
            0.03,
            1.6,
            &LANTERN[..],
        ),
    ];
    made("stone lantern", pieces)
        .first(&[Paint::Stone, Paint::LightStone])
        .with("light", json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 45, "strength": 1.2, "at": [0, 3.55, 0]}))
}

/// A well's stone drum `d` across, its rim and the dark water down inside.
fn well_drum(d: f64) -> Vec<Piece> {
    vec![
        post(d, 2.6, [0., 1.3, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        post(d + 0.2, 0.25, [0., 2.67, 0.], Paint::LightStone),
        post(d - 1.1, 0.12, [0., 2.75, 0.], DARK),
    ]
}

/// A roofed stone well: its drum, two posts with a windlass, a shingled roof, a rope and bucket.
fn stone_well() -> Made {
    let mut pieces = well_drum(5.);
    pieces.extend([
        post(0.4, 6., [-2.4, 3., 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        post(0.4, 6., [2.4, 3., 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        rod(0.5, 5.2, [0., 5.6, 0.], Paint::Wood, 0., 0.),
        rod(0.14, 0.8, [2.9, 5.6, 0.], Paint::Iron, 0., 0.),
        cuboid([0.15, 0.7, 0.15], [3.3, 5.3, 0.], Paint::Iron),
        cuboid([6.2, 0.3, 0.4], [0., 6.15, 0.], Paint::DarkWood),
        wedge([6.4, 1.2, 2.2], [0., 6.8, 1.1], Paint::RoofRed).wearing(Material::Shingles, 1.),
        wedge([6.4, 1.2, 2.2], [0., 6.8, -1.1], Paint::RoofRed)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 1.),
        post(0.1, 1.4, [0., 4.65, 0.], Paint::Rope),
        post(0.8, 0.75, [0., 3.6, 0.], Paint::Wood).tapered(1.15),
        post(0.85, 0.12, [0., 3.75, 0.], Paint::Iron),
    ]);
    made("stone well", pieces).first(&[Paint::Stone, Paint::DarkWood, Paint::RoofRed])
}

/// A well curb: the drum, two posts carrying a windlass with its crank, a rope and bucket.
fn well_curb() -> Made {
    let mut pieces = well_drum(5.);
    pieces.extend([
        post(0.5, 5., [-2.4, 2.5, 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        post(0.5, 5., [2.4, 2.5, 0.], Paint::DarkWood).wearing(Material::Grain, 1.5),
        rod(0.6, 4.6, [0., 4.4, 0.], Paint::Wood, 0., 0.),
        rod(0.15, 1.2, [2.9, 4.4, 0.], Paint::Iron, 0., 0.),
        cuboid([0.2, 1., 0.2], [3.5, 4.4, 0.], Paint::Iron),
        rod(0.15, 0.5, [3.6, 3.95, 0.], Paint::Wood, 90., 0.),
        post(0.1, 1.4, [0., 3.7, 0.], Paint::Rope),
        post(0.9, 0.8, [0., 2.6, 0.], Paint::Wood).tapered(1.15),
        post(0.95, 0.12, [0., 2.75, 0.], Paint::Iron),
    ]);
    made("well curb", pieces).first(&[Paint::Stone, Paint::DarkWood, Paint::Wood])
}

/// A striped awning off a wall at -z: a batten, five stripes sloping out, a scalloped valance
/// and two poles at its front.
fn striped_awning() -> Made {
    let mut pieces = vec![cuboid([6.2, 0.3, 0.3], [0., 8.25, 0.1], Paint::DarkWood)];
    for k in 0..5 {
        let x = -2.4 + k as f64 * 1.2;
        let paint = if k % 2 == 0 { Paint::Red } else { Paint::Cloth };
        pieces.push(cuboid([1.2, 0.12, 4.2], [x, 7.5, 2.], paint).turned([0., 25., 0.]));
        pieces.push(sphere([1.15, 0.6, 0.14], [x, 6.6, 3.9], paint));
    }
    pieces.push(post(0.15, 7.6, [-3., 3.8, 3.6], Paint::Iron));
    pieces.push(post(0.15, 7.6, [3., 3.8, 3.6], Paint::Iron));
    pieces.push(sphere([0.3, 0.3, 0.3], [-3., 7.6, 3.6], Paint::Gold));
    pieces.push(sphere([0.3, 0.3, 0.3], [3., 7.6, 3.6], Paint::Gold));
    made("striped awning", pieces).first(&[Paint::Red, Paint::Cloth, Paint::Iron])
}

/// A town fountain: a broad basin with a rim, a column carrying a second basin, a spout on top
/// with water falling from it.
fn town_fountain() -> Made {
    let pieces = vec![
        post(12., 1.6, [0., 0.8, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        post(12.3, 0.3, [0., 1.65, 0.], Paint::LightStone),
        post(11., 0.1, [0., 1.75, 0.], Paint::ClearWater),
        post(2., 0.6, [0., 2., 0.], Paint::LightStone),
        post(1.6, 3.4, [0., 3.7, 0.], Paint::Stone).tapered(0.8),
        post(5., 0.6, [0., 5.6, 0.], Paint::LightStone).tapered(1.2),
        post(4.4, 0.1, [0., 5.92, 0.], Paint::ClearWater),
        post(0.7, 2., [0., 6.9, 0.], Paint::LightStone).tapered(0.7),
        sphere([1.2, 0.8, 1.2], [0., 8.2, 0.], Paint::LightStone),
        post(0.25, 0.4, [0., 8.5, 0.], Paint::Fixed("#a8c8d8")),
    ];
    made("town fountain", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::ClearWater])
}

/// A village lamp post: an iron post on a foot, an arm over, a lantern hung from it.
fn village_lamp() -> Made {
    let mut pieces = vec![
        post(0.3, 8.7, [0., 4.55, 0.], Paint::Iron),
        post(1., 0.4, [0., 0.2, 0.], Paint::Iron).tapered(0.6),
        post(0.45, 0.25, [0., 1.4, 0.], Paint::Worn),
        cuboid([1.5, 0.15, 0.15], [0.5, 9.07, 0.], Paint::Iron),
        rod(0.1, 0.9, [0.4, 8.75, 0.], Paint::Iron, 0., 45.),
        cuboid([0.1, 0.25, 0.1], [1.1, 8.95, 0.], Paint::Iron),
    ];
    pieces.extend(lantern([1.1, 7.95, 0.]));
    pieces.push(flame(
        [0.22, 0.4, 0.22],
        [1.1, 7.85, 0.],
        "#ffc23a",
        3,
        0.03,
        1.6,
        &LAMP[..],
    ));
    made("village lamp", pieces)
        .first(&[Paint::Iron, Paint::Worn])
        .with("light", json!({"color": "#ffb86b", "motion": "steady", "night": true, "radius": 45, "strength": 1.2, "at": [1.1, 8.05, 0]}))
}

/// A torch in an iron bracket on a wall at -z, burning.
fn wall_torch() -> Made {
    let mut pieces = vec![
        cuboid([0.35, 0.9, 0.12], [0., 4.8, 0.], Paint::Iron),
        rod(0.2, 1.8, [0., 5., 0.4], Paint::Wood, 90., 75.),
        post(0.4, 0.4, [0., 5.75, 0.6], Paint::Iron).tapered(1.3),
        post(0.32, 0.2, [0., 5.95, 0.62], Paint::Coals),
        rod(0.1, 0.5, [0., 4.9, 0.2], Paint::Iron, 90., 0.),
    ];
    for (hex, size, at, ramp, tongues) in [
        (
            "#c22a08",
            [0.64, 0.87, 0.64],
            [0., 6.15, 0.65],
            3,
            &WALL_TORCH_OUTER[..],
        ),
        (
            "#ff8a1e",
            [0.42, 1.07, 0.42],
            [0., 6.25, 0.65],
            5,
            &WALL_TORCH_MIDDLE[..],
        ),
        (
            "#ffc23a",
            [0.24, 1.2, 0.22],
            [0., 6.35, 0.65],
            4,
            &WALL_TORCH_CORE[..],
        ),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.05, 0.85, tongues));
    }
    made("wall torch", pieces)
        .first(&[Paint::Iron, Paint::Wood])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 30, "strength": 1.1, "at": [0, 6.3, 0.65]}))
}

/// A wanted poster nailed to a post: a board, the poster with its face and red seal.
fn wanted_poster() -> Made {
    let pieces = vec![
        post(0.4, 6., [0., 3., 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
        cuboid([1.8, 2.4, 0.2], [0., 4.6, 0.11], Paint::Wood),
        cuboid([1.5, 2.1, 0.1], [0., 4.6, 0.25], Paint::Cloth).turned([0., 0., 3.]),
        sphere([0.6, 0.7, 0.1], [0., 4.95, 0.3], Paint::Patch),
        cuboid([1., 0.12, 0.1], [0., 4.3, 0.3], Paint::Stitching),
        cuboid([0.8, 0.12, 0.1], [0., 4.05, 0.3], Paint::Stitching),
        disc(0.3, 0.12, [0.45, 3.75, 0.31], Paint::Red),
    ];
    made("wanted poster", pieces).first(&[Paint::Cloth, Paint::Wood, Paint::Weathered])
}

/// A cast iron water pump on a stone slab: a body with a cap, a long handle, a spout.
fn water_pump() -> Made {
    let pieces = vec![
        cuboid([1.8, 0.3, 1.8], [0., 0.15, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        post(0.8, 3.7, [0., 2.15, 0.], Paint::Iron).tapered(0.85),
        post(0.95, 0.25, [0., 0.45, 0.], Paint::Worn),
        post(0.9, 0.3, [0., 4.1, 0.], Paint::Worn),
        sphere([0.5, 0.4, 0.5], [0., 4.4, 0.], Paint::Iron),
        rod(0.2, 3., [0.8, 4.5, 0.], Paint::Iron, 0., 25.),
        sphere([0.3, 0.3, 0.3], [2.15, 5.1, 0.], Paint::Worn),
        rod(0.25, 0.7, [0., 3.3, 0.45], Paint::Iron, 90., -15.),
        cuboid([1.6, 0.6, 1.], [0., 0.3, 1.4], Paint::Wood).wearing(Material::Boards, 0.8),
    ];
    made("water pump", pieces).first(&[Paint::Iron, Paint::Worn, Paint::Stone])
}

/// A wattle fence: five stakes with withies woven in and out between them.
fn wattle_fence() -> Made {
    let mut pieces = vec![];
    for x in [-4., -2., 0., 2., 4.] {
        pieces.push(post(0.25, 4., [x, 2., 0.], Paint::Bark));
    }
    let weave: Vec<_> = (0..6)
        .map(|row| {
            let y = 0.6 + row as f64 * 0.6;
            tube(
                (0..=16)
                    .map(|k| {
                        let x = -4.2 + k as f64 * 0.525;
                        let side = if (k + row) % 4 < 2 { 1. } else { -1. };
                        [x, y + (k as f64 * 0.7).sin() * 0.05, side * 0.13, 0.08]
                    })
                    .collect(),
            )
        })
        .collect();
    pieces.push(tubes(&weave, Paint::Weathered, Section::POLE));
    made("wattle fence", pieces).first(&[Paint::Weathered, Paint::Bark])
}

/// A wooden park bench: three seat slats, three back slats, iron ends.
fn wooden_park_bench() -> Made {
    let mut pieces = vec![];
    for z in [-0.5, 0., 0.5] {
        pieces.push(cuboid([6., 0.15, 0.4], [0., 1.68, z], Paint::Wood));
    }
    for y in [2.08, 2.58, 3.08] {
        pieces.push(cuboid([6., 0.35, 0.12], [0., y, -0.7], Paint::Wood));
    }
    for x in [-2.6, 2.6] {
        pieces.push(cuboid([0.2, 1.6, 0.2], [x, 0.8, 0.7], Paint::Iron));
        pieces.push(cuboid([0.2, 3.4, 0.2], [x, 1.7, -0.75], Paint::Iron).turned([0., -6., 0.]));
        pieces.push(cuboid([0.2, 0.2, 1.7], [x, 1.55, 0.], Paint::Iron));
        pieces.push(cuboid([0.2, 0.15, 1.2], [x, 2.3, 0.2], Paint::Iron));
        pieces.push(post(0.2, 0.7, [x, 2.0, 0.75], Paint::Iron));
    }
    made("wooden park bench", pieces).first(&[Paint::Wood, Paint::Iron])
}

/// A wrought iron gate: two round piers with finials, bars rising to the middle with spear tips,
/// two rails and a scroll between them.
fn wrought_iron_gate() -> Made {
    let mut pieces = vec![
        post(0.5, 7.6, [-4.2, 3.8, 0.], Paint::Iron),
        post(0.5, 7.6, [4.2, 3.8, 0.], Paint::Iron),
        sphere([0.6, 0.6, 0.6], [-4.2, 7.7, 0.], Paint::Worn),
        sphere([0.6, 0.6, 0.6], [4.2, 7.7, 0.], Paint::Worn),
        rod(0.14, 8., [0., 1., 0.], Paint::Iron, 0., 0.),
        rod(0.14, 8., [0., 4., 0.], Paint::Iron, 0., 0.),
    ];
    for k in 0..7 {
        let x = -3. + k as f64;
        let h = 6.7 - x.abs() * 0.35;
        pieces.push(post(0.12, h, [x, h / 2., 0.], Paint::Iron));
        pieces.push(cone([0.26, 0.45, 0.26], [x, h + 0.15, 0.], Paint::Gold));
    }
    let scroll: Vec<[f64; 4]> = (0..=12)
        .map(|k| {
            let a = k as f64 / 12. * TAU * 1.2;
            let r = 0.9 - k as f64 * 0.06;
            [a.cos() * r, 2.5 + a.sin() * r, 0., 0.06]
        })
        .collect();
    pieces.push(tubes(&[tube(scroll)], Paint::Iron, Section::POLE));
    made("wrought iron gate", pieces).first(&[Paint::Iron, Paint::Gold, Paint::Worn])
}

// stone lantern: #ffc23a size [0.16, 0.35, 0.16] at [0, 3.4, 0] ramp 3 sway 0.03 speed 1.6
const LANTERN: [&str; 3] = [
    "AAgAf_gAAHgAgAgAAIgAgBgAAEgAgBgAADgAgCgAAA",
    "AAgAf_gAAFgAgAgAAGgAgAgAADgAgBgAACgAgBgAAA",
    "AAgAf_gAAFgAf_gAAGgAgAgAADgAgAgAACgAgBgAAA",
];
// standing torch: #c22a08 size [0.77, 0.98, 0.77] at [0, 6.35, 0] ramp 3 sway 0.06 speed 0.99
const TORCH_OUTER: [&str; 7] = [
    "AAgDf8gBAMgCf9gBAOgCf_gBAMgCgAgBAHgBgCgBAGgBgDgBADgBgEgBAA",
    "AAgBf8gDAMgBf9gCAOgBf-gCAMgAgAgCAHgAgBgCAGgAgCgCADgAgDgCAA",
    "AAf_f8gDAMf_f9gCAOf_f-gCAMf_f_gCAHf_gBgCAGf_gCgCADf_gDgCAA",
    "AAf9f8gBAMf-f9gBAOf-f_gAAMf-gAgAAHf-gCgAAGf-gDgAADf-gFgAAA",
    "AAf-f8f_AMf-f9f_AOf-f_f_AMf-gAf_AHf_gCf_AGf_gDf_ADf_gFf_AA",
    "AAf_f8f9AMf_f9f-AOgAf_f-AMgAgAf-AHgAgBf-AGgAgCf-ADf_gEf-AA",
    "AAgCf8f_AMgCf-f_AOgCf_f_AMgBgBf_AHgBgCf_AGgBgEf_ADgBgFf_AA",
];
// standing torch: #ff8a1e size [0.61, 1.15, 0.54] at [0, 6.45, 0] ramp 5 sway 0.06 speed 0.99
const TORCH_MIDDLE: [&str; 5] = [
    "AAgCf7gAAMgBf9gAANgBf-gAALgBgAgAAHgBgCgAAFgBgDgAADgBgFgAAA",
    "AAgAf7gCAMgAf9gBANgAf-gBALgAgAgBAHgAgCgBAFgAgDgBADgAgFgBAA",
    "AAf-f7gAAMf_f9gAANf_f_gAALf_gAgAAHf_gCgAAFf_gEgAADf_gGgAAA",
    "AAf_f7f_AMf_f9f_ANgAf_f_ALgAgAf_AHgAgCf_AFgAgEf_ADf_gGf_AA",
    "AAgBf7f_AMgBf9f_ANgBf_f_ALgBgBf_AHgBgCf_AFgBgEf_ADgBgGf_AA",
];
// standing torch: #ffc23a size [0.3, 1.44, 0.32] at [0, 6.65, 0] ramp 4 sway 0.06 speed 0.99
const TORCH_CORE: [&str; 3] = [
    "AAgBf5gAAKgAf7gAALgAf9gAAKgAf_gAAGgBgBgAAFgBgDgAADgBgFgAAA",
    "AAgAf5gAAKgAf7gAALgAf-gAAKgAgAgAAGgAgCgAAFgAgFgBADf_gHgBAA",
    "AAgAf5f_AKgAf7gAALgAf9gAAKgAf_gAAGgAgBf_AFgAgDf_ADgAgFf_AA",
];
// village lamp: #ffc23a size [0.22, 0.4, 0.22] at [1.1, 7.9, 0] ramp 3 sway 0.03 speed 1.6
const LAMP: [&str; 3] = [
    "AAgAf-gAAJgAf_gAALgAgAgAAGgAgBgAADgAgCgAAA",
    "AAgAf-gAAHgAf_gAAIgAf_gAAEgAgAgAADgAgBgAAA",
    "AAgAf-gAAGgAf_gAAHgAf_gAAEgAgAgAACgAgBgAAA",
];
// barrel fire: #c22a08 size [1.71, 1.66, 1.8] at [0, 3.55, 0] ramp 2 sway 0.12 speed 1.56
const BARREL_OUTER: [&str; 7] = [
    "AAgGf5gDAcgFf7gDAfgEf9gCAbgEf_gCARgDgBgCANgDgDgCAIgDgFgCAA",
    "AAgBf5gGAcgBf7gGAfgBf9gFAbgAf-gEARgAgAgEANgAgCgEAIgAgEgEAA",
    "AAf8f5gFAcf9f7gEAff9f-gEAbf-gAgEARf-gDgDANf-gFgDAIf-gIgDAA",
    "AAf6f5gCAcf7f7gBAff7f9gBAbf8f_gBARf8gBgAANf8gDgAAIf8gFgAAA",
    "AAf8f5f7Acf8f7f8Aff9f-f8Abf9gAf9ARf9gDf9ANf9gFf9AIf9gHf9AA",
    "AAgAf5f6AcgAf7f6AfgAf-f7Abf_gAf8ARf_gCf8ANf_gFf8AIf_gHf8AA",
    "AAgGf5f9AcgFf7f-AfgEf9f-AbgEgAf-ARgEgCf_ANgDgEf_AIgEgGf_AA",
];
// barrel fire: #ff8a1e size [1.25, 2.01, 1.25] at [0, 3.75, 0] ramp 4 sway 0.12 speed 1.56
const BARREL_MIDDLE: [&str; 5] = [
    "AAgEf3gBAagDf6gAAegDf9gAAagDgAgAAQgDgDgAAMgDgGgAAIgDgJgAAA",
    "AAgAf3gEAagAf6gDAegAf9gDAagBf_gDAQgBgCgCAMgBgFgDAIgBgIgDAA",
    "AAf9f3gBAaf9f6gBAef9f8gBAaf9f_gAAQf-gCgAAMf9gFgAAIf9gHgAAA",
    "AAf_f3f9Aaf_f6f9Aef_f9f9Aaf_gAf-AQf_gDf-AMf_gGf-AIf-gJf9AA",
    "AAgCf3f9AagBf6f9AegBf9f9AagBgAf-AQgBgEf-AMgBgHf9AIgBgKf9AA",
];
// barrel fire: #ffc23a size [0.72, 2.17, 0.72] at [0, 3.85, 0] ramp 3 sway 0.12 speed 1.56
const BARREL_CORE: [&str; 3] = [
    "AAgBf2gBAXgBf5gAAagBf9gAAWgBgAgAAOgBgEgAALgCgHgBAHgCgLgBAA",
    "AAf_f2gBAXf_f5gBAaf_f8gBAWf_f_gBAOf_gDgBALf_gGgBAHf-gJgCAA",
    "AAgAf2f_AXgAf6f_AagAf9f_AWgAgBf_AOgAgEf_ALgAgIf-AHgBgLf-AA",
];
// double lamp post: #ffc23a size [3.42, 0.4, 0.22] at [0, 9.3, 0] ramp 3 sway 0.03 speed 1.6
const DOUBLE_LAMP: [&str; 6] = [
    "AAfwf-gAAJfwf_gAALfwgAgAAGfwgBgAADfwgCgAAA",
    "AAfwf-gAAHfwf_gAAIfwf_gAAEfwgAgAADfwgBgAAA",
    "AAfwf-gAAGfwf_gAAHfwf_gAAEfwgAgAACfwgBgAAA",
    "AAgQf-gAAJgQf_gAALgQgAgAAGgQgBgAADgQgCgAAA",
    "AAgQf-gAAHgQf_gAAIgQf_gAAEgQgAgAADgQgBgAAA",
    "AAgQf-gAAGgQf_gAAHgQf_gAAEgQgAgAACgQgBgAAA",
];
// wall torch: #c22a08 size [0.64, 0.87, 0.64] at [0, 6.15, 0.65] ramp 3 sway 0.05 speed 0.85
const WALL_TORCH_OUTER: [&str; 7] = [
    "AAgCf8gBAKgCf9gBAMgCf_gBAKgCgAgAAGgBgBgAAFgBgCgAADgBgEgAAA",
    "AAgBf8gCAKgBf9gCAMgBf-gCAKgBf_gBAGgAgAgBAFgAgBgBADgAgCgBAA",
    "AAf_f8gCAKf_f9gCAMf_f-gBAKf_f_gBAGf_gAgBAFf_gBgBADf_gCgBAA",
    "AAf-f8gBAKf-f9gAAMf-f-gAAKf-f_gAAGf_gAgAAFf_gBgAADf_gCgAAA",
    "AAf-f8f-AKf_f9f-AMf_f-f_AKf_gAf_AGf_gBf_AFf_gCf_ADf_gDf_AA",
    "AAgBf8f-AKgAf9f-AMgAf_f-AKgAgAf-AGgAgBf_AFgAgDf_ADgAgEf_AA",
    "AAgCf8f_AKgCf9f_AMgBf-f_AKgBf_f_AGgBgAf_AFgBgCf_ADgBgDf_AA",
];
// wall torch: #ff8a1e size [0.42, 1.07, 0.42] at [0, 6.25, 0.65] ramp 5 sway 0.05 speed 0.85
const WALL_TORCH_MIDDLE: [&str; 5] = [
    "AAgBf7gBAKgBf9gBALgBf-gBAKgBgAgBAGgBgBgBAFgBgDgBADgBgFgBAA",
    "AAgAf7gBAKgAf9gBALgAf-gBAKgAgAgBAGgAgCgBAFgAgDgBADgAgFgBAA",
    "AAf_f7gBAKf_f9gBALf_f-gAAKf_gAgAAGf_gBgAAFf_gDgAADf_gFgAAA",
    "AAf_f7f_AKgAf8f_ALgAf-f_AKgAf_f_AGgAgBf_AFgAgCf_ADgAgEf_AA",
    "AAgAf7f_AKgAf8f_ALgAf-f_AKgAf_f_AGgAgBf_AFgAgCf_ADgBgEf_AA",
];
// wall torch: #ffc23a size [0.24, 1.2, 0.22] at [0, 6.35, 0.65] ramp 4 sway 0.05 speed 0.85
const WALL_TORCH_CORE: [&str; 3] = [
    "AAgAf6gAAJgAf8gAAKgAf-gAAIgAgAgAAFgAgCgAAEgBgEgAACgBgGgAAA",
    "AAgAf6gAAJgAf8gAAKgAf-gAAIgAgAgAAFgAgCgAAEf_gEgAACf_gGgAAA",
    "AAgAf6gAAJgAf8gAAKgAf-gAAIgAf_gAAFgAgBgAAEgAgDf_ACgAgFf_AA",
];
