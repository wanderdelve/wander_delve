//! Holy and burial places: temple columns, altars, statues, braziers, bells and banners, and a
//! graveyard's headstones, crosses, coffins, tombs, gates and fences. Each keeps its old size,
//! front (+z) and how it blocks, as scenes place them.

use crate::furniture::{splayed, yawed};
use crate::kit::*;
use crate::remains::{bone, skull};
use serde_json::json;

const NAME: &str = "sacred";

/// The dark inside a tomb's door or a grave.
const DARK: Paint = Paint::Fixed("#2a241e");
/// Earth spilled round a grave, darker than the soil heaped on it.
const SPILLED: Paint = Paint::Fixed("#5a4430");
/// Bone crumbled to a pale dust round a heap of it.
const BONE_DUST: Paint = Paint::Fixed("#bab2a2");

pub fn build() -> Vec<Made> {
    let mut all = vec![
        bell_frame().see_through(),
        blood_altar(),
        bone_pile().see_through(),
        brazier().see_through(),
        candle_rack().see_through(),
        censer().walk_through().see_through(),
        column_pair_and_lintel(),
        cross_gravestone(),
        crypt_stair(),
        effigy_tomb(),
        fluted_column(),
        giant_stone_head(),
        gong().see_through(),
        grave_mound().walk_through().see_through(),
        made("gravestone", headstone(1.8, 3.3, true, Paint::Stone)).first(&[Paint::Stone, Paint::Moss]),
        graveyard_gate().see_through(),
        hangmans_gallows(),
        holy_water_font(),
        idol(),
        leaning_gravestone(),
        lectern().see_through(),
        lychgate(),
        marble_altar(),
        mausoleum(),
        obelisk(),
        offering_bowl().see_through(),
        open_coffin(),
        open_grave().see_through(),
        pedestal(),
        prayer_mat().walk_through().see_through(),
        statue("praying statue", Hands::Praying),
        reaper_statue(),
        roadside_shrine(),
        statue("robed statue", Hands::Folded),
        sarcophagus(),
        small_shrine(),
        spiked_iron_fence().see_through(),
        stained_glass_panel(),
        standing_brazier().see_through(),
        stone_altar(),
        stone_tomb(),
        statue("sword statue", Hands::Sword),
        wall_banner().walk_through().see_through(),
        statue("winged statue", Hands::Wings),
        wooden_coffin(),
    ];
    let stones = [Paint::Stone, Paint::LightStone, Paint::Moss];
    for m in set(NAME, "broken headstones", 4, |r, k| {
        broken_headstone(r, [1.33, 1.12, 1.26, 1.26][k - 1])
    }) {
        all.push(m.first(&stones));
    }
    for m in set(NAME, "grave crosses", 4, |r, k| {
        let h = [3.25, 3.93, 4.15, 4.39][k - 1];
        let lean = r.next(-4., 4.);
        let mut pieces = leaned(cross(h, 0.5, Paint::Stone), lean);
        pieces.push(cuboid([1.4, 0.3, 1.], [0., 0.15, 0.], Paint::LightStone));
        pieces.push(sphere([1.2, 0.25, 0.7], [0.1, 0.05, 0.5], Paint::Moss));
        spun(pieces, r.next(-6., 6.))
    }) {
        all.push(m.first(&stones));
    }
    for m in set(NAME, "headstones", 6, |r, k| {
        let [w, h] = [
            [1.9, 2.58],
            [2.07, 3.75],
            [1.66, 2.52],
            [2.26, 3.65],
            [2.16, 3.15],
            [1.96, 2.64],
        ][k - 1];
        let mut pieces = leaned(
            headstone(w, h, [2, 4, 5].contains(&k), Paint::Stone),
            r.next(-5., 3.),
        );
        if k % 2 == 1 {
            pieces.push(sphere([w * 0.9, 0.1, 1.], [r.next(-0.3, 0.3), 0., 0.4], Paint::Moss).mark());
        }
        spun(pieces, r.next(-5., 5.))
    }) {
        all.push(m.first(&stones));
    }
    for m in set(NAME, "skull piles", 4, |r, _| skull_pile(r)) {
        all.push(m.first(&[Paint::Bone, Paint::Stitching]).see_through());
    }
    for m in set(NAME, "temple column", 3, |_, k| {
        column(2.3 + 0.3 * (k - 1) as f64, [14., 18., 22.][k - 1], false)
    }) {
        all.push(m.first(&[Paint::Marble, Paint::LightStone]));
    }
    for m in set(NAME, "wooden grave markers", 4, |r, _| {
        let mut pieces = leaned(cross(3.31, 0.3, Paint::Weathered), r.next(-7., 7.));
        pieces.push(sphere([1., 0.25, 0.6], [0., 0.05, 0.], Paint::Soil));
        spun(pieces, r.next(-8., 8.))
    }) {
        all.push(m.first(&[Paint::Weathered, Paint::Rope]).see_through());
    }
    all
}

/// Pieces tipped `deg` about the x axis through the ground's middle, the top toward +z.
fn leaned(pieces: Vec<Piece>, deg: f64) -> Vec<Piece> {
    let (s, c) = deg.to_radians().sin_cos();
    pieces
        .into_iter()
        .map(|mut p| {
            let [x, y, z] = p.at;
            p.at = [x, y * c - z * s, y * s + z * c];
            p.turn[1] += deg;
            p
        })
        .collect()
}

/// Pieces turned `yaw` about the up axis through the middle.
fn spun(pieces: Vec<Piece>, yaw: f64) -> Vec<Piece> {
    pieces
        .into_iter()
        .map(|mut p| {
            let [x, z] = yawed([p.at[0], p.at[2]], yaw);
            p.at = [x, p.at[1], z];
            p.turn[0] += yaw;
            p
        })
        .collect()
}

/// A disc `d` across and `t` thick facing +z.
pub(crate) fn disc(d: f64, t: f64, at: [f64; 3], paint: Paint) -> Piece {
    zrod(d, t, at, paint)
}

/// A headstone `w` wide and `h` tall: a slab, rounded on top or square with a cap, a sunk panel
/// on its face.
fn headstone(w: f64, h: f64, round: bool, paint: Paint) -> Vec<Piece> {
    let slab = if round { h - w / 2. } else { h - 0.15 };
    let mut pieces = vec![
        cuboid([w, slab, 0.4], [0., slab / 2., 0.], paint).wearing(Material::Stone, 1.5),
        cuboid(
            [w * 0.62, slab * 0.42, 0.1],
            [0., slab * 0.55, 0.19],
            Paint::LightStone,
        ),
    ];
    if round {
        pieces.push(disc(w, 0.4, [0., slab, 0.], paint));
    } else {
        pieces.push(cuboid([w + 0.15, 0.2, 0.5], [0., h - 0.1, 0.], Paint::LightStone));
    }
    pieces
}

/// A cross `h` tall, its timbers `t` thick.
fn cross(h: f64, t: f64, paint: Paint) -> Vec<Piece> {
    let arm = h * 0.55;
    let mut pieces = vec![
        cuboid([t, h, t * 0.8], [0., h / 2., 0.], paint),
        cuboid([arm, t, t * 0.8], [0., h * 0.7, 0.], paint),
    ];
    if paint == Paint::Weathered {
        pieces.push(cuboid([t * 1.2, t * 1.2, t], [0., h * 0.7, 0.], Paint::Rope));
    }
    pieces
}

/// A headstone snapped off: a stump with a jagged top, its top lying on the ground in front.
fn broken_headstone(r: &mut Steady, h: f64) -> Vec<Piece> {
    let stump = h - 0.3;
    let mut pieces = vec![
        cuboid([2., stump, 0.4], [0., stump / 2., 0.], Paint::Stone).wearing(Material::Stone, 1.5),
        wedge([1.1, 0.3, 0.4], [-0.45, stump + 0.15, 0.], Paint::Stone),
        cuboid([0.5, 0.15, 0.4], [0.6, stump + 0.07, 0.], Paint::Stone),
        sphere([1.4, 0.3, 0.6], [0., 0.05, -0.3], Paint::Moss),
    ];
    let yaw = r.next(-40., 40.);
    let [x, z] = yawed([r.next(-0.6, 0.6), 1.7], 0.);
    pieces.push(cuboid([1.8, 0.35, 1.2], [x, 0.18, z], Paint::Stone).turned([yaw, 0., r.next(-6., 6.)]));
    pieces.push(disc(1.6, 0.36, [x, 0.4, z + 0.2], Paint::LightStone).turned([yaw, 90., 0.]));
    pieces
}

/// A cross gravestone on a stepped base.
fn cross_gravestone() -> Made {
    let mut pieces = cross(3.6, 0.5, Paint::Stone);
    pieces.push(cuboid([1.1, 0.4, 0.8], [0., 0.2, 0.], Paint::LightStone));
    pieces.push(disc(0.8, 0.45, [0., 2.52, 0.], Paint::Stone));
    made("cross gravestone", pieces).first(&[Paint::Stone, Paint::LightStone])
}

/// A gravestone leaning back, moss growing at its foot.
fn leaning_gravestone() -> Made {
    let mut pieces = leaned(headstone(1.6, 2.65, true, Paint::Stone), -11.);
    pieces = spun(pieces, 8.);
    pieces.push(sphere([1.5, 0.4, 0.9], [0., 0.1, 0.25], Paint::Moss));
    made("leaning gravestone", pieces).first(&[Paint::Stone, Paint::Moss])
}

/// A low mound of turned earth over a fresh grave, a few stones on it. The mound is sunk so its
/// sides meet the ground shallow, its foot fading into the darker earth spilled round it.
fn grave_mound() -> Made {
    let pieces = vec![
        sphere([4., 0.1, 8.4], [0., 0., 0.], SPILLED).mark(),
        sphere([3., 1.4, 7.], [0., -0.3, 0.], Paint::Soil).blend(0.3),
        sphere([2.4, 1.2, 6.], [0.1, -0.22, 0.2], Paint::Soil).wearing(Material::Cobbles, 2.),
        dodecahedron([0.4, 0.25, 0.35], [0.5, 0.3, -1.2], Paint::LightStone),
        dodecahedron([0.35, 0.2, 0.3], [-0.6, 0.28, 1.4], Paint::Stone),
    ];
    made("grave mound", pieces).first(&[Paint::Soil, Paint::Stone])
}

/// An open grave: a rim of earth round a dark pit, the dug earth heaped beside it with a spade in.
fn open_grave() -> Made {
    let pieces = vec![
        cuboid([3.6, 0.2, 0.5], [0., 0.1, -3.55], Paint::Soil),
        cuboid([3.6, 0.2, 0.5], [0., 0.1, 3.55], Paint::Soil),
        cuboid([0.5, 0.2, 7.6], [-1.55, 0.1, 0.], Paint::Soil),
        cuboid([0.5, 0.2, 7.6], [1.55, 0.1, 0.], Paint::Soil),
        cuboid([2.6, 0.12, 6.6], [0., 0.06, 0.], DARK),
        sphere([2.2, 1.4, 3.], [3., 0.2, 0.5], Paint::Soil).wearing(Material::Cobbles, 2.),
        post(0.14, 3., [2.6, 2.5, -2.], Paint::Wood),
        cuboid([0.6, 0.12, 0.2], [2.6, 4., -2.], Paint::Wood),
        cuboid([0.55, 0.8, 0.1], [2.6, 0.9, -2.], Paint::Worn),
    ];
    made("open grave", pieces).first(&[Paint::Soil, Paint::Wood, Paint::Worn])
}

/// A coffin's box, `h` tall: dark boards, wider at the shoulders.
fn coffin_box(h: f64) -> Vec<Piece> {
    vec![
        cuboid([2.4, h, 4.6], [0., h / 2., 0.8], Paint::DarkWood).wearing(Material::Boards, 1.2),
        cuboid([1.9, h, 2.], [0., h / 2., -2.2], Paint::DarkWood).wearing(Material::Boards, 1.2),
    ]
}

/// A plain wooden coffin, its lid nailed down, a pale band where it's lifted.
fn wooden_coffin() -> Made {
    let mut pieces = coffin_box(1.2);
    pieces.push(cuboid([2.6, 0.15, 4.8], [0., 1.27, 0.8], Paint::Wood));
    pieces.push(cuboid([2.1, 0.15, 2.1], [0., 1.27, -2.25], Paint::Wood));
    pieces.push(cuboid([2.65, 0.2, 0.3], [0., 1.05, 2.5], Paint::LightWood));
    pieces.push(cuboid([2.65, 0.2, 0.3], [0., 1.05, -1.2], Paint::LightWood));
    made("wooden coffin", pieces).first(&[Paint::DarkWood, Paint::Wood, Paint::LightWood])
}

/// An open coffin: its walls round a skeleton laid out, the lid leaning off to one side.
fn open_coffin() -> Made {
    let mut pieces = vec![
        cuboid([2.4, 0.2, 6.4], [0., 0.1, 0.], Paint::DarkWood),
        cuboid([2.4, 1.2, 0.2], [0., 0.6, 3.1], Paint::DarkWood),
        cuboid([2.4, 1.2, 0.2], [0., 0.6, -3.1], Paint::DarkWood),
        cuboid([0.2, 1.2, 6.4], [-1.1, 0.6, 0.], Paint::DarkWood).wearing(Material::Boards, 1.2),
        cuboid([0.2, 1.2, 6.4], [1.1, 0.6, 0.], Paint::DarkWood).wearing(Material::Boards, 1.2),
        cuboid([2.6, 0.15, 6.6], [2.4, 0.95, 0.], Paint::Wood).turned([0., 0., 30.]),
    ];
    pieces.extend(skull(0.8, [0., 0.6, -2.3], 0.));
    pieces.push(sphere([1., 0.4, 1.8], [0., 0.45, -0.9], Paint::Bone));
    for z in [-1.3, -0.95, -0.6] {
        pieces.push(rod(0.12, 1.2, [0., 0.6, z], Paint::Bone, 0., 0.));
    }
    pieces.extend(bone(2., 0.14, [-0.3, 0.35, 1.3], 90.));
    pieces.extend(bone(2., 0.14, [0.3, 0.35, 1.3], 90.));
    made("open coffin", pieces).first(&[Paint::DarkWood, Paint::Bone, Paint::Wood])
}

/// A heap of bones: long bones crossed every way over a low drift of them, its foot fading into a
/// dusting of bone meal round it, two skulls on top.
fn bone_pile() -> Made {
    let r = &mut Steady::named("sacred/bone pile");
    let mut pieces = vec![
        sphere([3.9, 0.1, 3.5], [0., 0., 0.], BONE_DUST).mark(),
        sphere([3., 1.3, 2.6], [0., -0.1, 0.], Paint::Ash).blend(0.3),
    ];
    for k in 0..7 {
        let a = k as f64 * 0.9;
        let [x, z] = [a.cos() * r.next(0.1, 0.6), a.sin() * r.next(0.1, 0.5)];
        pieces.extend(bone(
            2.4,
            0.18,
            [x, 0.6 + (k % 3) as f64 * 0.12, z],
            k as f64 * 27. + r.next(-8., 8.),
        ));
    }
    pieces.extend(skull(0.6, [0.3, 1., 0.2], 30.));
    pieces.extend(skull(0.55, [-0.5, 0.85, -0.3], -40.));
    made("bone pile", pieces).first(&[Paint::Bone, Paint::Ash])
}

/// A heap of six skulls in three tiers.
fn skull_pile(r: &mut Steady) -> Vec<Piece> {
    let mut pieces = vec![];
    for (k, y) in [0.3, 0.3, 0.3, 0.75, 0.75, 1.2].into_iter().enumerate() {
        let a = k as f64 * 2.1 + r.next(0., 1.);
        let out = match k {
            0..=2 => r.next(0.45, 0.6),
            3 | 4 => r.next(0.15, 0.3),
            _ => r.next(0., 0.1),
        };
        pieces.extend(skull(0.66, [a.cos() * out, y, a.sin() * out], r.next(-40., 40.)));
    }
    pieces
}

/// A three-legged iron brazier: a bowl of coals on splayed legs, burning, embers rising.
fn brazier() -> Made {
    let mut pieces: Vec<Piece> = [90., 210., 330.]
        .into_iter()
        .map(|a| splayed(0.22, 3.1, [0.95, 0.6], a, Paint::Iron))
        .collect();
    pieces.push(post(2., 0.75, [0., 3.35, 0.], Paint::Iron).tapered(1.25));
    pieces.push(post(2.15, 0.15, [0., 3.7, 0.], Paint::Worn));
    pieces.push(post(1.6, 0.2, [0., 3.72, 0.], Paint::Coals));
    for (hex, size, at, ramp, tongues) in [
        (
            "#c22a08",
            [1.62, 1.65, 1.62],
            [0., 4.25, 0.],
            2,
            &BRAZIER_OUTER[..],
        ),
        (
            "#ff8a1e",
            [1.15, 1.98, 1.16],
            [0., 4.45, 0.],
            4,
            &BRAZIER_MIDDLE[..],
        ),
        ("#ffc23a", [0.68, 2.1, 0.68], [0., 4.55, 0.], 3, &BRAZIER_CORE[..]),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.12, 1.56, tongues));
    }
    pieces.push(embers([1.5, 3.52, 1.5], [0., 6.19, 0.]));
    made("brazier", pieces)
        .first(&[Paint::Iron, Paint::Worn, Paint::Coals])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 40, "strength": 1.3, "at": [0.1, 4.4, 0.1]}))
}

/// Embers rising from a fire.
pub(crate) fn embers(size: [f64; 3], at: [f64; 3]) -> Piece {
    Piece::new("cloud", size, at, Paint::Fixed("#ff8a1e"))
        .with("puff", json!("ember"))
        .with("count", json!(5))
        .with("cycle", json!(3))
        .with("motion", json!("rise"))
        .with("sizes", json!([0.15, 0.05]))
        .with("opacity", json!(1))
        .with("glow", json!(1))
}

/// A tall gold brazier: a round foot, a tapering stem with a knop, a wide bowl, burning.
fn standing_brazier() -> Made {
    let mut pieces = vec![
        post(1.6, 0.3, [0., 0.15, 0.], Paint::Gold).tapered(0.8),
        post(0.45, 4.9, [0., 2.75, 0.], Paint::Gold).tapered(0.6),
        sphere([0.7, 0.5, 0.7], [0., 2.4, 0.], Paint::Bronze),
        post(1.3, 0.25, [0., 4.95, 0.], Paint::Bronze),
        post(2.2, 0.8, [0., 5.4, 0.], Paint::Gold).tapered(1.4),
        post(1.9, 0.2, [0., 5.72, 0.], Paint::Coals),
    ];
    for (hex, size, at, ramp, tongues) in [
        (
            "#c22a08",
            [1.66, 1.56, 1.75],
            [0., 6.25, 0.],
            2,
            &STANDING_OUTER[..],
        ),
        (
            "#ff8a1e",
            [1.29, 1.81, 1.24],
            [0., 6.45, 0.],
            4,
            &STANDING_MIDDLE[..],
        ),
        (
            "#ffc23a",
            [0.72, 2.1, 0.72],
            [0., 6.75, 0.],
            3,
            &STANDING_CORE[..],
        ),
    ] {
        pieces.push(flame(size, at, hex, ramp, 0.12, 1.49, tongues));
    }
    pieces.push(embers([1.6, 3.36, 1.6], [0., 8.17, 0.]));
    made("standing brazier", pieces)
        .first(&[Paint::Gold, Paint::Bronze, Paint::Coals])
        .with("light", json!({"color": "#ff9447", "motion": "flicker", "radius": 40, "strength": 1.3, "at": [0, 6.5, 0]}))
}

/// An iron rack of candles in two rows, the back row higher, wax dripping on its trays.
fn candle_rack() -> Made {
    let mut pieces = vec![
        cuboid([0.2, 3.5, 0.2], [-2.4, 1.75, 0.], Paint::Iron),
        cuboid([0.2, 3.5, 0.2], [2.4, 1.75, 0.], Paint::Iron),
        cuboid([0.9, 0.15, 0.9], [-2.4, 0.07, 0.2], Paint::Iron),
        cuboid([0.9, 0.15, 0.9], [2.4, 0.07, 0.2], Paint::Iron),
        cuboid([5., 0.12, 0.5], [0., 3.55, 0.], Paint::Iron),
        cuboid([5., 0.12, 0.5], [0., 2.75, 0.4], Paint::Iron),
        cuboid([4.6, 0.1, 0.4], [0., 3.62, 0.], Paint::Cloth),
        cuboid([4.6, 0.1, 0.4], [0., 2.82, 0.4], Paint::Cloth),
    ];
    for (y, z) in [(3.85, 0.), (3.05, 0.4)] {
        for (k, x) in [-2., -1., 0., 1., 2.].into_iter().enumerate() {
            let h = 0.5 - (k % 2) as f64 * 0.12;
            pieces.push(post(0.16, h, [x, y - (0.5 - h) / 2., z], Paint::Cloth));
        }
    }
    pieces.push(flame(
        [4.14, 1.04, 0.54],
        [0., 3.8, 0.2],
        "#ffc23a",
        4,
        0.03,
        1.6,
        &CANDLES[..],
    ));
    made("candle rack", pieces)
        .first(&[Paint::Iron, Paint::Cloth])
        .with("light", json!({"color": "#ffad5c", "motion": "flicker", "radius": 16, "strength": 0.35, "at": [-1.5, 4.2, 0], "also": [[0, 4.2, 0], [1.5, 4.2, 0], [-1.5, 3.4, 0.4], [0, 3.4, 0.4], [1.5, 3.4, 0.4]]}))
}

/// A gold censer hung on a chain: a round bowl, a pierced band of glowing coals, a domed lid.
fn censer() -> Made {
    let pieces = vec![
        post(0.1, 3.5, [0., 8.75, 0.], Paint::Bronze),
        post(0.3, 0.12, [0., 7.45, 0.], Paint::Gold),
        sphere([1., 0.8, 1.], [0., 6.55, 0.], Paint::Gold),
        post(1.02, 0.15, [0., 6.9, 0.], Paint::Glow),
        cone([0.8, 0.5, 0.8], [0., 7.18, 0.], Paint::Gold),
        sphere([0.25, 0.25, 0.25], [0., 6.12, 0.], Paint::Bronze),
    ];
    made("censer", pieces).first(&[Paint::Gold, Paint::Bronze]).with(
        "light",
        json!({"color": "#ff9447", "motion": "flicker", "radius": 10, "strength": 0.6, "at": [0, 6.9, 0]}),
    )
}

/// A column `d` across and `h` tall: a square plinth, a round base, a tapering shaft, a capital
/// and its square abacus.
fn column(d: f64, h: f64, fluted: bool) -> Vec<Piece> {
    let shaft = h - 1.6;
    let mut pieces = vec![
        cuboid([d * 1.5, 0.5, d * 1.5], [0., 0.25, 0.], Paint::LightStone).wearing(Material::Blocks, 2.),
        post(d * 1.25, 0.4, [0., 0.7, 0.], Paint::Marble),
        post(d, shaft, [0., 0.9 + shaft / 2., 0.], Paint::Marble)
            .tapered(0.88)
            .wearing(Material::Stone, 3.),
        post(d * 1.05, 0.4, [0., h - 0.7, 0.], Paint::Marble).tapered(1.3),
        cuboid([d * 1.4, 0.5, d * 1.4], [0., h - 0.25, 0.], Paint::LightStone),
    ];
    if fluted {
        for k in 0..8 {
            let a = k as f64 * std::f64::consts::TAU / 8.;
            let r = d * 0.46;
            pieces.push(
                post(
                    0.3,
                    shaft - 0.6,
                    [a.cos() * r, 0.9 + shaft / 2. - 0.2, a.sin() * r],
                    Paint::LightStone,
                )
                .tapered(0.88),
            );
        }
    }
    pieces
}

fn fluted_column() -> Made {
    let mut pieces = column(2.8, 16., true);
    pieces.push(post(3.05, 0.3, [0., 14.75, 0.], Paint::Gold));
    made("fluted column", pieces).first(&[Paint::Marble, Paint::LightStone, Paint::Gold])
}

/// Two columns carrying a lintel, left standing.
fn column_pair_and_lintel() -> Made {
    let mut pieces = vec![];
    for x in [-5., 5.] {
        for p in column(2.2, 13., false) {
            pieces.push(Piece {
                at: [p.at[0] + x, p.at[1], p.at[2]],
                ..p
            });
        }
    }
    pieces.push(cuboid([14., 1.6, 3.], [0., 13.8, 0.], Paint::Marble).wearing(Material::Blocks, 3.));
    pieces.push(cuboid([14.3, 0.3, 3.2], [0., 14.45, 0.], Paint::LightStone));
    made("column pair and lintel", pieces).first(&[Paint::Marble, Paint::LightStone])
}

/// A stair down into a crypt: low walls on three sides, steps going down to a dark doorway.
fn crypt_stair() -> Made {
    let mut pieces = vec![
        cuboid([8., 2., 1.2], [0., 1., -3.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([1.2, 2., 7.], [-3.4, 1., 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([1.2, 2., 7.], [3.4, 1., 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([8.2, 0.2, 1.4], [0., 1.95, -3.], Paint::LightStone),
        cuboid([5.6, 0.1, 6.], [0., 0.05, 0.], DARK),
        cuboid([4., 1.7, 0.12], [0., 0.85, -2.37], DARK),
    ];
    for (y, z) in [(0.35, 2.5), (0.75, 1.5), (1.15, 0.5)] {
        pieces.push(cuboid([5.6, 0.2, 1.], [0., y, z], Paint::LightStone));
    }
    made("crypt stair", pieces).first(&[Paint::Stone, Paint::LightStone])
}

/// A marble tomb with an effigy lying on its lid, hands together, head on a cushion.
fn effigy_tomb() -> Made {
    let mut pieces = vec![
        cuboid([4.8, 0.4, 8.4], [0., 0.2, 0.], Paint::LightStone),
        cuboid([4.4, 2.2, 8.], [0., 1.5, 0.], Paint::Marble).wearing(Material::Blocks, 2.),
        cuboid([4.8, 0.3, 8.4], [0., 2.75, 0.], Paint::Marble),
        cuboid([4.82, 0.12, 8.42], [0., 2.55, 0.], Paint::Gold),
        cuboid([1.6, 0.35, 0.9], [0., 3.05, -3.], Paint::Plum),
        sphere([0.9, 0.85, 0.9], [0., 3.4, -2.9], Paint::Marble),
        sphere([1.6, 0.75, 5.], [0., 3.15, 0.4], Paint::Marble),
        sphere([0.45, 0.6, 0.4], [0., 3.6, -0.6], Paint::Marble),
        cuboid([0.9, 0.4, 0.5], [0., 3.15, 3.1], Paint::Marble),
    ];
    for z in [-2.4, 0., 2.4] {
        pieces.push(cuboid([0.1, 1.4, 1.6], [2.22, 1.5, z], Paint::LightStone));
        pieces.push(cuboid([0.1, 1.4, 1.6], [-2.22, 1.5, z], Paint::LightStone));
    }
    made("effigy tomb", pieces).first(&[Paint::Marble, Paint::LightStone, Paint::Gold])
}

/// An ancient stone head half sunk in the ground: brow, nose, lips and hollow eyes, moss on it.
fn giant_stone_head() -> Made {
    let pieces = vec![
        sphere([6., 8., 6.], [0., 3.6, 0.], Paint::Stone).wearing(Material::Rock, 3.),
        cuboid([4.2, 0.9, 1.], [0., 5.2, 2.55], Paint::Stone).wearing(Material::Rock, 3.),
        sphere([1.1, 0.7, 0.5], [-1.1, 4.55, 2.75], DARK),
        sphere([1.1, 0.7, 0.5], [1.1, 4.55, 2.75], DARK),
        wedge([1.2, 1.7, 1.4], [0., 3.8, 2.9], Paint::Stone).turned([0., -10., 0.]),
        cuboid([1.9, 0.35, 0.8], [0., 2.55, 2.75], Paint::LightStone),
        cuboid([1.6, 0.25, 0.7], [0., 2.2, 2.7], Paint::Stone),
        sphere([1.2, 3., 1.4], [-2.85, 3.8, 0.], Paint::Stone),
        sphere([1.2, 3., 1.4], [2.85, 3.8, 0.], Paint::Stone),
        sphere([4.5, 1.6, 4.], [0.5, 7.1, -0.5], Paint::Moss),
        sphere([2.5, 0.8, 1.6], [-1.6, 0.4, 2.3], Paint::Moss),
    ];
    made("giant stone head", pieces).first(&[Paint::Stone, Paint::Moss, Paint::LightStone])
}

/// A gong in a dark wood frame: a bronze disc in rings hung from cords, its striker on a peg.
fn gong() -> Made {
    let pieces = vec![
        cuboid([0.4, 6., 0.4], [-2.2, 3., 0.], Paint::DarkWood),
        cuboid([0.4, 6., 0.4], [2.2, 3., 0.], Paint::DarkWood),
        cuboid([0.8, 0.3, 1.2], [-2.2, 0.15, 0.], Paint::DarkWood),
        cuboid([0.8, 0.3, 1.2], [2.2, 0.15, 0.], Paint::DarkWood),
        cuboid([5.4, 0.4, 0.45], [0., 6.2, 0.], Paint::RedWood),
        cuboid([4.4, 0.25, 0.3], [0., 5.7, 0.], Paint::DarkWood),
        post(0.1, 0.5, [-0.7, 5.35, 0.], Paint::Rope),
        post(0.1, 0.5, [0.7, 5.35, 0.], Paint::Rope),
        disc(3.6, 0.15, [0., 3.4, 0.], Paint::Bronze),
        disc(3.1, 0.17, [0., 3.4, 0.], Paint::Gold),
        disc(2.4, 0.19, [0., 3.4, 0.], Paint::Bronze),
        disc(0.9, 0.3, [0., 3.4, 0.], Paint::Gold),
        rod(0.15, 1.4, [2.6, 3.4, 0.25], Paint::Wood, 0., -80.),
        sphere([0.45, 0.45, 0.45], [2.6, 2.7, 0.25], Paint::Leather),
    ];
    made("gong", pieces).first(&[Paint::Bronze, Paint::DarkWood, Paint::Gold])
}

/// A bell in a frame: two posts with a beam across, braced, the bronze bell hung from its middle.
fn bell_frame() -> Made {
    let pieces = vec![
        cuboid([0.5, 8., 0.5], [-2.2, 4., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([0.5, 8., 0.5], [2.2, 4., 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([5.2, 0.5, 0.6], [0., 8.25, 0.], Paint::RedWood),
        rod(0.25, 1.6, [-1.6, 7.4, 0.], Paint::DarkWood, 0., 45.),
        rod(0.25, 1.6, [1.6, 7.4, 0.], Paint::DarkWood, 0., -45.),
        cuboid([2.4, 0.8, 2.4], [0., 0.4, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        post(0.25, 0.5, [0., 7.8, 0.], Paint::Worn),
        post(1.2, 0.5, [0., 7.35, 0.], Paint::Bronze).tapered(0.8),
        post(2.2, 2.0, [0., 6.1, 0.], Paint::Bronze).tapered(0.55),
        post(2.4, 0.25, [0., 5.0, 0.], Paint::Gold),
        sphere([0.4, 0.4, 0.4], [0., 4.9, 0.], Paint::Worn),
    ];
    made("bell frame", pieces).first(&[Paint::Bronze, Paint::DarkWood, Paint::Gold])
}

/// A dark stone altar stained with blood, its top sloping to a channel down the front.
fn blood_altar() -> Made {
    let pieces = vec![
        cuboid([6., 0.4, 3.1], [0., 0.2, 0.], Paint::Rock),
        cuboid([5.6, 2.6, 2.8], [0., 1.7, 0.], Paint::Rock).wearing(Material::Blocks, 1.5),
        wedge([6., 0.5, 3.], [0., 3.25, 0.], Paint::Rock),
        cuboid([1.4, 0.12, 1.8], [0., 3.12, 0.1], Paint::Blood).turned([0., 5., 0.]),
        cuboid([0.4, 2.2, 0.12], [0.8, 1.9, 1.42], Paint::Blood),
        sphere([1.2, 0.15, 0.8], [0.8, 0.05, 1.8], Paint::Blood),
        post(0.4, 0.5, [-2.3, 3.25, -0.9], Paint::Cloth),
        post(0.4, 0.4, [2.3, 3.2, -0.9], Paint::Cloth),
    ];
    made("blood altar", pieces).first(&[Paint::Rock, Paint::Blood])
}

/// A railed gallows on a planked platform: an upright, an arm braced to it, a rope and noose.
fn hangmans_gallows() -> Made {
    let noose: Vec<[f64; 4]> = (0..=10)
        .map(|k| {
            let a = k as f64 / 10. * std::f64::consts::TAU;
            [1.8 + a.sin() * 0.35, 8.55 - (1. - a.cos()) * 0.4, 0., 0.06]
        })
        .collect();
    let pieces = vec![
        cuboid([6., 0.35, 6.], [0., 2.83, 0.], Paint::Weathered).wearing(Material::Planks, 3.),
        cuboid([5.6, 2.65, 5.6], [0., 1.33, 0.], Paint::DarkWood).wearing(Material::Boards, 2.),
        cuboid([0.6, 9., 0.6], [-2., 7.5, 0.], Paint::DarkWood).wearing(Material::Grain, 2.),
        cuboid([5., 0.5, 0.6], [0., 11.85, 0.], Paint::DarkWood),
        cuboid([0.3, 3., 0.3], [-1., 10.6, 0.], Paint::DarkWood).turned([0., 0., -45.]),
        post(0.1, 2.9, [1.8, 10.15, 0.], Paint::Rope),
        tubes(&[tube(noose)], Paint::Rope, Section::POLE),
        cuboid([1.6, 0.15, 1.6], [1.8, 3.08, 0.], Paint::DarkWood),
    ];
    made("hangman's gallows", pieces).first(&[Paint::DarkWood, Paint::Weathered, Paint::Rope])
}

/// A marble font: a stepped foot, a fluted stem, a broad bowl of clear water.
fn holy_water_font() -> Made {
    let pieces = vec![
        post(1.8, 0.2, [0., 0.1, 0.], Paint::LightStone),
        post(1.3, 0.25, [0., 0.32, 0.], Paint::Marble),
        post(1., 2.6, [0., 1.7, 0.], Paint::Marble).tapered(0.7),
        post(1.2, 0.2, [0., 2.95, 0.], Paint::Gold),
        post(3., 0.7, [0., 3.35, 0.], Paint::Marble).tapered(1.15),
        post(2.6, 0.1, [0., 3.72, 0.], Paint::ClearWater),
    ];
    made("holy water font", pieces).first(&[Paint::Marble, Paint::ClearWater, Paint::Gold])
}

/// A carved wooden idol: a tapering trunk in banded tiers, stubby arms, a big head with gold eyes
/// and a gold mouth.
fn idol() -> Made {
    let pieces = vec![
        post(1.6, 4., [0., 2., 0.], Paint::Wood)
            .tapered(0.8)
            .wearing(Material::Grain, 1.),
        post(1.66, 0.25, [0., 1.3, 0.], Paint::DarkWood),
        post(1.5, 0.25, [0., 2.6, 0.], Paint::DarkWood),
        cuboid([0.5, 1.3, 0.5], [-0.85, 3., 0.15], Paint::Wood),
        cuboid([0.5, 1.3, 0.5], [0.85, 3., 0.15], Paint::Wood),
        sphere([1.6, 1.8, 1.4], [0., 4.8, 0.], Paint::Wood),
        cuboid([1.8, 0.3, 0.3], [0., 5.45, 0.55], Paint::DarkWood),
        cuboid([1.1, 0.3, 0.12], [0., 4.4, 0.68], Paint::Gold),
        sphere([0.32, 0.32, 0.15], [-0.35, 5.15, 0.68], Paint::Gold),
        sphere([0.32, 0.32, 0.15], [0.35, 5.15, 0.68], Paint::Gold),
        wedge([0.35, 0.5, 0.3], [0., 4.8, 0.72], Paint::DarkWood),
    ];
    made("idol", pieces).first(&[Paint::Wood, Paint::Gold, Paint::DarkWood])
}

/// A lectern: a turned post on a round foot, a sloped desk with an open book and its ribbon.
fn lectern() -> Made {
    let pieces = vec![
        post(1.5, 0.15, [0., 0.07, 0.], Paint::DarkWood),
        post(0.4, 3.3, [0., 1.75, 0.], Paint::RedWood).tapered(0.8),
        sphere([0.6, 0.4, 0.6], [0., 1.2, 0.], Paint::RedWood),
        cuboid([1.8, 0.15, 1.4], [0., 3.55, 0.], Paint::RedWood).turned([0., 20., 0.]),
        cuboid([0.7, 0.12, 1.1], [-0.37, 3.7, 0.], Paint::Cloth).turned([0., 20., -5.]),
        cuboid([0.7, 0.12, 1.1], [0.37, 3.7, 0.], Paint::Cloth).turned([0., 20., 5.]),
        cuboid([0.12, 0.6, 0.1], [0., 3.35, 0.65], Paint::Red),
    ];
    made("lectern", pieces).first(&[Paint::RedWood, Paint::Cloth, Paint::Red])
}

/// A roofed gate into a churchyard: four posts on stone plinths, tie beams and a shingled roof.
fn lychgate() -> Made {
    let mut pieces = vec![];
    for x in [-4.6, 4.6] {
        for z in [-2., 2.] {
            pieces.push(cuboid([1.3, 1., 1.3], [x, 0.5, z], Paint::Stone).wearing(Material::Blocks, 1.));
            pieces.push(cuboid([0.8, 7.6, 0.8], [x, 4.8, z], Paint::DarkWood).wearing(Material::Grain, 2.));
        }
        pieces.push(cuboid([0.8, 0.6, 4.8], [x, 8.9, 0.], Paint::DarkWood));
        pieces.push(rod(0.3, 2., [x, 7.9, 0.], Paint::DarkWood, 90., 0.));
    }
    for z in [-2., 2.] {
        pieces.push(cuboid([10.6, 0.5, 0.6], [0., 9.45, z], Paint::DarkWood));
    }
    pieces.push(wedge([12., 2.8, 3.6], [0., 11.1, 1.8], Paint::Slate).wearing(Material::Shingles, 2.));
    pieces.push(
        wedge([12., 2.8, 3.6], [0., 11.1, -1.8], Paint::Slate)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 2.),
    );
    pieces.push(cuboid([12.4, 0.35, 0.4], [0., 12.62, 0.], Paint::DarkWood));
    made("lychgate", pieces).first(&[Paint::DarkWood, Paint::Stone, Paint::Slate])
}

/// A marble altar on a step: a panelled body under a broad top, a cloth on it, two candles.
fn marble_altar() -> Made {
    let pieces = vec![
        cuboid([7., 0.5, 4.], [0., 0.25, 0.], Paint::LightStone).wearing(Material::Blocks, 2.),
        cuboid([5.6, 3., 2.8], [0., 2., 0.], Paint::Marble).wearing(Material::Stone, 2.),
        cuboid([5.62, 0.2, 2.82], [0., 2.5, 0.], Paint::Gold),
        cuboid([1.4, 1.6, 0.1], [-1.7, 1.75, 1.42], Paint::LightStone),
        cuboid([1.4, 1.6, 0.1], [1.7, 1.75, 1.42], Paint::LightStone),
        cuboid([6.4, 0.4, 3.4], [0., 3.7, 0.], Paint::Marble),
        cuboid([2.2, 0.1, 3.5], [0., 3.92, 0.], Paint::Cloth),
        cuboid([2.2, 0.8, 0.1], [0., 3.5, 1.75], Paint::Cloth),
    ];
    made("marble altar", pieces).first(&[Paint::Marble, Paint::LightStone, Paint::Gold])
}

/// A stone mausoleum: a block hall under a gabled roof, a dark door in a frame, two columns
/// holding a porch beam at its front.
fn mausoleum() -> Made {
    let pieces = vec![
        cuboid([12.4, 0.5, 14.4], [0., 0.25, 0.], Paint::LightStone),
        cuboid([12., 8.6, 14.], [0., 4.7, 0.], Paint::Stone).wearing(Material::Blocks, 3.),
        cuboid([13., 0.6, 15.], [0., 9.3, 0.], Paint::LightStone),
        wedge([13., 3., 7.5], [0., 11.1, 3.75], Paint::Slate).wearing(Material::Shingles, 3.),
        wedge([13., 3., 7.5], [0., 11.1, -3.75], Paint::Slate)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 3.),
        cuboid([5., 7.4, 0.3], [0., 3.95, 7.02], Paint::LightStone),
        cuboid([4., 6.6, 0.3], [0., 3.55, 7.12], DARK),
        cuboid([4.2, 0.4, 0.3], [0., 3.6, 7.2], Paint::Iron),
        post(1., 7.6, [-3.6, 4.3, 8.], Paint::LightStone).tapered(0.9),
        post(1., 7.6, [3.6, 4.3, 8.], Paint::LightStone).tapered(0.9),
        cuboid([1.3, 0.5, 1.3], [-3.6, 0.25, 8.], Paint::LightStone),
        cuboid([1.3, 0.5, 1.3], [3.6, 0.25, 8.], Paint::LightStone),
        cuboid([10., 0.8, 2.6], [0., 8.5, 8.], Paint::LightStone),
    ];
    made("mausoleum", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Slate])
}

/// An obelisk on a stepped base, its tip gilded.
fn obelisk() -> Made {
    let pieces = vec![
        cuboid([5., 0.5, 5.], [0., 0.25, 0.], Paint::LightStone).wearing(Material::Blocks, 2.),
        cuboid([4., 0.4, 4.], [0., 0.7, 0.], Paint::Rock),
        cuboid([2.8, 15., 2.8], [0., 8.4, 0.], Paint::Rock).wearing(Material::Stone, 3.),
        cuboid([2.9, 0.2, 2.9], [0., 15.8, 0.], Paint::Gold),
        pyramid([2.8, 2., 2.8], [0., 16.8, 0.], Paint::Gold),
        cuboid([1.2, 4., 0.1], [0., 9., 1.42], Paint::Stone),
    ];
    made("obelisk", pieces).first(&[Paint::Rock, Paint::Gold, Paint::LightStone])
}

/// A gold offering bowl on a stand, fruit and a loaf left in it.
fn offering_bowl() -> Made {
    let pieces = vec![
        post(1.1, 0.15, [0., 0.07, 0.], Paint::Bronze),
        post(0.6, 0.65, [0., 0.45, 0.], Paint::Gold).tapered(0.7),
        post(2., 0.5, [0., 1.05, 0.], Paint::Gold).tapered(1.4),
        sphere([0.5, 0.45, 0.5], [-0.35, 1.12, 0.1], Paint::Red),
        sphere([0.45, 0.4, 0.45], [0.2, 1.12, -0.35], Paint::Gourd),
        sphere([0.8, 0.35, 0.5], [0.3, 1.12, 0.3], Paint::Food),
    ];
    made("offering bowl", pieces).first(&[Paint::Gold, Paint::Bronze, Paint::Red])
}

/// A marble pedestal: a moulded foot and cap round a square shaft with a sunk panel.
fn pedestal() -> Made {
    let pieces = vec![
        cuboid([3.2, 0.4, 3.2], [0., 0.2, 0.], Paint::LightStone),
        cuboid([2.8, 0.25, 2.8], [0., 0.52, 0.], Paint::Marble),
        cuboid([2.4, 2.75, 2.4], [0., 2.02, 0.], Paint::Marble).wearing(Material::Stone, 2.),
        cuboid([1.6, 1.8, 0.1], [0., 2., 1.21], Paint::LightStone),
        cuboid([2.8, 0.25, 2.8], [0., 3.5, 0.], Paint::Marble),
        cuboid([3., 0.25, 3.], [0., 3.68, 0.], Paint::LightStone),
    ];
    made("pedestal", pieces).first(&[Paint::Marble, Paint::LightStone])
}

/// A prayer mat: a plum field in a gold border, a niche at its head and a fringe at its foot.
fn prayer_mat() -> Made {
    let mut pieces = vec![
        cuboid([2.4, 0.1, 4.6], [0., 0.03, 0.], Paint::Plum),
        cuboid([2., 0.1, 4.2], [0., 0.04, 0.], Paint::Gold),
        cuboid([1.8, 0.1, 4.], [0., 0.05, 0.], Paint::Plum),
        pyramid([1.2, 0.1, 1.], [0., 0.06, -1.3], Paint::Gold),
        cuboid([0.4, 0.1, 0.4], [0., 0.07, 0.6], Paint::Gold).turned([45., 0., 0.]),
    ];
    for z in [-2.4, 2.4] {
        pieces.push(cuboid([2.3, 0.1, 0.25], [0., 0.02, z], Paint::Cloth));
    }
    made("prayer mat", pieces).first(&[Paint::Plum, Paint::Gold])
}

#[derive(Clone, Copy, PartialEq)]
enum Hands {
    Folded,
    Praying,
    Sword,
    Wings,
}

/// A robed figure on a plinth: a flaring robe, shoulders, a hooded head; its hands as `hands`.
fn statue(name: &str, hands: Hands) -> Made {
    let mut pieces = vec![
        cuboid([2.6, 1.2, 2.6], [0., 0.6, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([2.8, 0.2, 2.8], [0., 1.1, 0.], Paint::LightStone),
        post(1.7, 3.4, [0., 2.9, 0.], Paint::Marble).tapered(0.7),
        sphere([1.5, 2.2, 1.], [0., 5.3, 0.], Paint::Marble),
        sphere([0.85, 1., 0.85], [0., 6.95, 0.], Paint::Marble),
        sphere([1., 0.9, 1.], [0., 7.05, -0.12], Paint::LightStone),
        cuboid([0.5, 3., 0.2], [0., 2.9, 0.6], Paint::LightStone).turned([0., 10., 0.]),
    ];
    match hands {
        Hands::Folded => pieces.push(sphere([0.9, 0.45, 0.5], [0., 4.7, 0.45], Paint::Marble)),
        Hands::Praying => pieces.push(sphere([0.5, 1.4, 0.5], [0., 5.1, 0.6], Paint::Marble)),
        Hands::Sword => {
            pieces.push(sphere([0.6, 0.5, 0.5], [0.95, 5., 0.4], Paint::Marble));
            pieces.push(cuboid([0.3, 5.6, 0.12], [1.2, 3.4, 0.45], Paint::Steel));
            pieces.push(cuboid([1.3, 0.2, 0.2], [1.2, 5.6, 0.45], Paint::Worn));
            pieces.push(cuboid([0.2, 1.2, 0.2], [1.2, 6.3, 0.45], Paint::Leather));
            pieces.push(sphere([0.3, 0.3, 0.3], [1.2, 6.95, 0.45], Paint::Worn));
        }
        Hands::Wings => {
            pieces.push(sphere([0.9, 0.45, 0.5], [0., 4.7, 0.45], Paint::Marble));
            for side in [-1., 1.] {
                pieces.push(
                    sphere([3.2, 4.2, 0.4], [side * 1.85, 5.6, -0.55], Paint::Marble).turned([
                        side * -20.,
                        0.,
                        side * -15.,
                    ]),
                );
                pieces.push(
                    sphere([2.2, 3.2, 0.42], [side * 1.7, 5.3, -0.5], Paint::LightStone).turned([
                        side * -20.,
                        0.,
                        side * -15.,
                    ]),
                );
            }
        }
    }
    let first = if hands == Hands::Sword {
        [Paint::Marble, Paint::Stone, Paint::Steel]
    } else {
        [Paint::Marble, Paint::Stone, Paint::LightStone]
    };
    made(name, pieces).first(&first)
}

/// A dark stone reaper: a cloaked cone, a hood with a dark face, a scythe held up beside it.
fn reaper_statue() -> Made {
    let pieces = vec![
        cuboid([3., 1., 3.], [0., 0.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cone([3., 6., 3.], [0., 4., 0.], Paint::Rock),
        sphere([1.6, 1.9, 1.6], [0., 7.35, 0.], Paint::Rock),
        sphere([0.9, 1., 0.5], [0., 7.25, 0.62], DARK),
        sphere([0.9, 0.5, 0.6], [1., 5.4, 0.5], Paint::Rock),
        post(0.25, 9., [1.4, 5., 0.4], Paint::DarkWood).turned([0., 0., 4.]),
        cuboid([3., 0.6, 0.12], [0.2, 9.15, 0.4], Paint::Worn).turned([0., 0., -8.]),
        cuboid([0.8, 0.4, 0.12], [-1.55, 8.8, 0.4], Paint::Worn).turned([0., 0., -30.]),
    ];
    made("reaper statue", pieces).first(&[Paint::Rock, Paint::Stone, Paint::Worn])
}

/// A wayside shrine: a little roofed box on a post, a gold figure in its dark niche.
fn roadside_shrine() -> Made {
    let pieces = vec![
        post(0.5, 5., [0., 2.5, 0.], Paint::Weathered).wearing(Material::Grain, 1.5),
        cuboid([1.8, 1.8, 1.2], [0., 5.9, 0.], Paint::Wood).wearing(Material::Boards, 1.),
        cuboid([1.3, 1.3, 0.1], [0., 5.9, 0.56], DARK),
        cuboid([2., 0.2, 1.4], [0., 5., 0.], Paint::DarkWood),
        wedge([2.2, 0.7, 0.9], [0., 7.15, 0.45], Paint::RoofRed).wearing(Material::Shingles, 1.),
        wedge([2.2, 0.7, 0.9], [0., 7.15, -0.45], Paint::RoofRed)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 1.),
        sphere([0.45, 0.85, 0.35], [0., 5.75, 0.45], Paint::Gold),
        sphere([0.3, 0.3, 0.3], [0., 6.3, 0.45], Paint::Gold),
        cuboid([1.6, 0.3, 0.12], [0., 6.65, 0.62], Paint::DarkWood),
    ];
    made("roadside shrine", pieces).first(&[Paint::Wood, Paint::Gold, Paint::RoofRed])
}

/// An ancient sarcophagus in sandy stone: a painted band, a domed lid, a gold mask at its head.
fn sarcophagus() -> Made {
    let pieces = vec![
        cuboid([3.4, 0.3, 8.], [0., 0.15, 0.], Paint::Limestone),
        cuboid([3.2, 2.7, 7.8], [0., 1.65, 0.], Paint::Limestone).wearing(Material::Blocks, 2.),
        cuboid([3.45, 0.4, 8.05], [0., 1.55, 0.], Paint::Blue),
        cuboid([3.47, 0.12, 8.07], [0., 1.8, 0.], Paint::Gold),
        cuboid([3.4, 0.3, 8.], [0., 3.1, 0.], Paint::Limestone),
        sphere([2.4, 1., 6.], [0., 3.3, 0.], Paint::Limestone),
        sphere([1.5, 1.2, 1.4], [0., 3.5, -2.7], Paint::Gold),
        cuboid([1.6, 0.4, 0.4], [0., 3.6, -2.0], Paint::Blue),
    ];
    made("sarcophagus", pieces).first(&[Paint::Limestone, Paint::Gold, Paint::Blue])
}

/// A small shrine: a stone base, a wooden niche with a roof, a gold figure and two candles.
fn small_shrine() -> Made {
    let pieces = vec![
        cuboid([2.4, 3., 2.], [0., 1.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.),
        cuboid([2.6, 0.2, 2.2], [0., 3.05, 0.], Paint::LightStone),
        cuboid([2., 2.2, 0.15], [0., 4.25, -0.9], Paint::DarkWood),
        cuboid([0.2, 2.2, 1.8], [-1., 4.25, 0.], Paint::Wood),
        cuboid([0.2, 2.2, 1.8], [1., 4.25, 0.], Paint::Wood),
        wedge([3., 0.8, 1.3], [0., 5.6, 0.55], Paint::RoofRed).wearing(Material::Shingles, 1.),
        wedge([3., 0.8, 1.3], [0., 5.6, -0.55], Paint::RoofRed)
            .turned([180., 0., 0.])
            .wearing(Material::Shingles, 1.),
        sphere([0.6, 1., 0.5], [0., 3.65, -0.3], Paint::Gold),
        sphere([0.38, 0.38, 0.38], [0., 4.35, -0.3], Paint::Gold),
        post(0.16, 0.4, [-0.6, 3.35, 0.5], Paint::Cloth),
        post(0.16, 0.3, [0.6, 3.3, 0.5], Paint::Cloth),
    ];
    made("small shrine", pieces).first(&[Paint::Stone, Paint::Wood, Paint::Gold])
}

/// A spiked iron fence: two rails, bars between them, each topped with a spear point.
fn spiked_iron_fence() -> Made {
    let mut pieces = vec![
        rod(0.14, 10.2, [0., 1., 0.], Paint::Iron, 0., 0.),
        rod(0.14, 10.2, [0., 4., 0.], Paint::Iron, 0., 0.),
    ];
    for k in 0..11 {
        let x = -5. + k as f64;
        pieces.push(post(0.14, 4.6, [x, 2.3, 0.], Paint::Iron));
        pieces.push(cone([0.3, 0.6, 0.3], [x, 4.9, 0.], Paint::Worn));
    }
    made("spiked iron fence", pieces).first(&[Paint::Iron, Paint::Worn])
}

/// The gates of a graveyard: stone piers with ball caps, iron bars rising to the middle, spear
/// points and rails.
fn graveyard_gate() -> Made {
    let mut pieces = vec![];
    for x in [-4.4, 4.4] {
        pieces.push(cuboid([1.4, 7., 1.4], [x, 3.5, 0.], Paint::Stone).wearing(Material::Blocks, 1.5));
        pieces.push(cuboid([1.6, 0.3, 1.6], [x, 7.1, 0.], Paint::LightStone));
        pieces.push(sphere([1.1, 1.1, 1.1], [x, 7.65, 0.], Paint::LightStone));
    }
    for k in 0..7 {
        let x = -3. + k as f64;
        let h = 6.9 - (x.abs()) * 0.3;
        pieces.push(post(0.14, h, [x, h / 2., 0.], Paint::Iron));
        pieces.push(cone([0.28, 0.5, 0.28], [x, h + 0.2, 0.], Paint::Worn));
    }
    pieces.push(rod(0.15, 7.4, [0., 2.5, 0.], Paint::Iron, 0., 0.));
    pieces.push(rod(0.15, 7.4, [0., 5., 0.], Paint::Iron, 0., 0.));
    pieces.push(post(0.6, 0.15, [0., 3.75, 0.08], Paint::Worn).turned([0., 90., 0.]));
    made("graveyard gate", pieces).first(&[Paint::Stone, Paint::Iron, Paint::LightStone])
}

/// A stained glass window panel: a lead frame, panes in blue, red and gold, a pointed head.
fn stained_glass_panel() -> Made {
    let mut pieces = vec![cuboid([4., 7.2, 0.2], [0., 3.6, 0.], Paint::Iron)];
    let panes = [
        Paint::Blue,
        Paint::Red,
        Paint::Gold,
        Paint::Red,
        Paint::Blue,
        Paint::Leaves,
    ];
    for (k, paint) in panes.into_iter().enumerate() {
        let (col, row) = ((k % 2) as f64, (k / 2) as f64);
        pieces.push(cuboid(
            [1.6, 2.05, 0.24],
            [-0.85 + col * 1.7, 1.15 + row * 2.2, 0.],
            paint,
        ));
    }
    pieces.push(cuboid([2.1, 2.1, 0.2], [0., 7.15, 0.], Paint::Iron).turned([0., 0., 45.]));
    pieces.push(cuboid([1.6, 1.6, 0.24], [0., 7.05, 0.], Paint::Violet).turned([0., 0., 45.]));
    made("stained glass panel", pieces).first(&[Paint::Iron, Paint::Blue, Paint::Red])
}

/// A stone altar: a block body, a broad top, a white cloth laid over it.
fn stone_altar() -> Made {
    let pieces = vec![
        cuboid([6., 3.2, 3.], [0., 1.6, 0.], Paint::Stone).wearing(Material::Blocks, 1.5),
        cuboid([6.4, 0.3, 3.4], [0., 3.35, 0.], Paint::LightStone),
        cuboid([2., 0.1, 3.5], [0., 3.52, 0.], Paint::Cloth),
        cuboid([2., 1.2, 0.1], [0., 2.95, 1.73], Paint::Cloth),
        cuboid([1.4, 0.1, 0.12], [0., 2.6, 1.8], Paint::Gold),
    ];
    made("stone altar", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Cloth])
}

/// A stone tomb: a block chest under an overhanging lid, moss on it.
fn stone_tomb() -> Made {
    let pieces = vec![
        cuboid([4.2, 0.3, 8.2], [0., 0.15, 0.], Paint::LightStone),
        cuboid([4., 2.1, 8.], [0., 1.35, 0.], Paint::Stone).wearing(Material::Blocks, 2.),
        cuboid([4.5, 0.5, 8.5], [0., 2.65, 0.], Paint::LightStone),
        cuboid([2.4, 1.2, 0.1], [0., 1.4, 4.02], Paint::LightStone),
        sphere([1.6, 0.3, 3.], [-1., 2.85, 1.], Paint::Moss),
        sphere([1.2, 0.5, 1.2], [1.7, 0.2, -3.6], Paint::Moss),
    ];
    made("stone tomb", pieces).first(&[Paint::Stone, Paint::LightStone, Paint::Moss])
}

/// A temple's banner hung on a wall at -z: a pole with knobs, a plum cloth with a gold sun, a
/// gold fringe.
fn wall_banner() -> Made {
    let pieces = vec![
        rod(0.15, 4., [0., 9., 0.], Paint::DarkWood, 0., 0.),
        sphere([0.3, 0.3, 0.3], [-2.05, 9., 0.], Paint::Gold),
        sphere([0.3, 0.3, 0.3], [2.05, 9., 0.], Paint::Gold),
        cuboid([3.2, 6.3, 0.1], [0., 5.75, 0.], Paint::Plum),
        cuboid([3.2, 0.25, 0.12], [0., 2.55, 0.], Paint::Gold),
        disc(1.2, 0.12, [0., 6., 0.02], Paint::Gold),
        disc(0.6, 0.14, [0., 6., 0.03], Paint::Red),
        cuboid([3.2, 0.15, 0.12], [0., 8.55, 0.], Paint::Gold),
    ];
    made("wall banner", pieces).first(&[Paint::Plum, Paint::Gold, Paint::DarkWood])
}

const BRAZIER_OUTER: [&str; 7] = [
    "AAgFf5gDAagFf7gCAdgEf-gCAZgEgAgCAQgDgDgBAMgDgFgBAHgEgIgBAA",
    "AAgDf5gFAagCf7gFAdgCf-gEAZgCgAgDAQgCgDgDAMgCgFgDAHgCgIgDAA",
    "AAf9f5gFAaf-f7gFAdf-f9gEAZf-f_gEAQf-gCgDAMf-gEgDAHf-gGgDAA",
    "AAf6f5gCAaf7f7gBAdf8f9gBAZf8f_gBAQf8gAgAAMf9gCgAAHf8gEgAAA",
    "AAf7f5f8Aaf8f7f9Adf8f9f9AZf9f_f9AQf9gBf-AMf9gCf-AHf9gEf-AA",
    "AAgAf5f6AagAf7f7AdgAf9f7AZgAf_f8AQgAgAf8AMgAgCf9AHgAgEf8AA",
    "AAgFf5f8AagEf7f8AdgDf9f9AZgDf_f9AQgCgBf9AMgCgDf9AHgCgFf9AA",
];
const BRAZIER_MIDDLE: [&str; 5] = [
    "AAgDf3gCAZgDf6gCAcgCf8gCAYgCf_gBAPgCgCgBALgCgFgCAHgCgHgCAA",
    "AAgAf3gDAZgAf6gDAcgAf8gDAYgAf_gCAPgAgCgCALgAgFgDAHgAgHgDAA",
    "AAf9f3gBAZf9f6gBAcf-f9gBAYf-gAgBAPf-gDgBALf-gGgBAHf9gJgBAA",
    "AAf9f3f-AZf-f6f-Acf-f8f-AYf-f_f_APf-gCf_ALf-gFf_AHf-gHf-AA",
    "AAgBf3f9AZgBf6f9AcgBf9f9AYgBgBf-APgBgEf-ALgBgHf-AHgBgKf9AA",
];
const BRAZIER_CORE: [&str; 3] = [
    "AAgBf2gAAVgBf5gAAYgBf9gAAVgBgAgBANgBgEgBAKgBgHgBAGgCgLgBAA",
    "AAf_f2gBAVf_f5gBAYf_f9gBAVf_gAgBANf_gDgBAKf_gHgBAGf_gKgCAA",
    "AAgAf2f_AVgAf6f_AYgAf9f_AVgAgBf_ANgAgEf_AKf_gIf-AGf_gLf-AA",
];
const STANDING_OUTER: [&str; 7] = [
    "AAgFf6gDAcgFf8gDAfgEf-gDAbgDgBgDARgDgDgDANgDgFgDAIgDgHgDAA",
    "AAgCf6gGAcgCf8gFAfgCf_gFAbgCgBgEARgCgDgDANgCgFgDAIgCgIgDAA",
    "AAf8f6gFAcf8f8gEAff9f-gEAbf9gAgDARf9gCgDANf-gEgDAIf9gGgDAA",
    "AAf6f6gCAcf7f8gBAff7f-gBAbf8gBgBARf8gDgAANf8gFgAAIf8gHgAAA",
    "AAf9f6f7Acf9f8f7Aff9f-f8Abf9gAf9ARf-gCf9ANf-gDf9AIf9gFf9AA",
    "AAgBf6f6AcgBf8f6AfgBf-f7AbgBgAf8ARgBgCf8ANgBgEf8AIgBgGf8AA",
    "AAgFf6f8AcgFf8f9AfgEf_f9AbgEgBf-ARgDgDf-ANgDgFf-AIgDgIf-AA",
];
const STANDING_MIDDLE: [&str; 5] = [
    "AAgEf4gAAagDf7gAAegDf-gAAagDgBgAAQgDgEgAAMgDgGgAAIgDgJgAAA",
    "AAgAf4gEAaf_f7gDAef_f9gDAaf_gAgDAQf_gDgCAMf_gGgDAIf_gIgDAA",
    "AAf8f4gAAaf9f7gAAef9f-gAAaf9gAgAAQf-gDgAAMf9gGgAAIf9gJf_AA",
    "AAf9f4f-Aaf9f7f-Aef-f9f-Aaf-gAf_AQf-gDf_AMf-gFf_AIf9gIf_AA",
    "AAgCf4f9AagCf7f9AegCf9f-AagBgAf-AQgBgDf-AMgBgFf-AIgBgIf9AA",
];
const STANDING_CORE: [&str; 3] = [
    "AAgBf1gBAXgBf4gBAagBf8gAAWgBf_gAAOgBgDgAALgCgGgBAHgCgKgBAA",
    "AAf_f1gBAXf_f4gBAaf_f7gBAWf_f_gBAOf_gCgBALf_gFgBAHf-gIgCAA",
    "AAgAf1f_AXgAf4f_AagAf7f_AWgAf_f_AOgAgCf_ALgAgFf-AHgAgIf9AA",
];
const CANDLES: [&str; 30] = [
    "AAfsgDf-AGfsgEf-AHfsgEf-ADfsgFf-ACfsgFf-AA",
    "AAfsgDf-AEfsgDf-AFfsgEf-ADfsgEf-ACfsgFf-AA",
    "AAfsgDf-AEfsgDf-AEfsgEf-ACfsgEf-ABfsgFf-AA",
    "AAf2gDf-AGf2gEf-AHf2gEf-ADf2gFf-ACf2gFf-AA",
    "AAf2gDf-AEf2gDf-AFf2gEf-ADf2gEf-ACf2gFf-AA",
    "AAf2gDf-AEf2gDf-AEf2gEf-ACf2gEf-ABf2gFf-AA",
    "AAgAgDf-AGgAgEf-AHgAgEf-ADgAgFf-ACgAgFf-AA",
    "AAgAgDf-AEgAgDf-AFgAgEf-ADgAgEf-ACgAgFf-AA",
    "AAgAgDf-AEgAgDf-AEgAgEf-ACgAgEf-ABgAgFf-AA",
    "AAgKgDf-AGgKgEf-AHgKgEf-ADgKgFf-ACgKgFf-AA",
    "AAgKgDf-AEgKgDf-AFgKgEf-ADgKgEf-ACgKgFf-AA",
    "AAgKgDf-AEgKgDf-AEgKgEf-ACgKgEf-ABgKgFf-AA",
    "AAgUgDf-AGgUgEf-AHgUgEf-ADgUgFf-ACgUgFf-AA",
    "AAgUgDf-AEgUgDf-AFgUgEf-ADgUgEf-ACgUgFf-AA",
    "AAgUgDf-AEgUgDf-AEgUgEf-ACgUgEf-ABgUgFf-AA",
    "AAfsf7gCAGfsf8gCAHfsf8gCADfsf9gCACfsf9gCAA",
    "AAfsf7gCAEfsf7gCAFfsf8gCADfsf8gCACfsf9gCAA",
    "AAfsf7gCAEfsf7gCAEfsf8gCACfsf8gCABfsf9gCAA",
    "AAf2f7gCAGf2f8gCAHf2f8gCADf2f9gCACf2f9gCAA",
    "AAf2f7gCAEf2f7gCAFf2f8gCADf2f8gCACf2f9gCAA",
    "AAf2f7gCAEf2f7gCAEf2f8gCACf2f8gCABf2f9gCAA",
    "AAgAf7gCAGgAf8gCAHgAf8gCADgAf9gCACgAf9gCAA",
    "AAgAf7gCAEgAf7gCAFgAf8gCADgAf8gCACgAf9gCAA",
    "AAgAf7gCAEgAf7gCAEgAf8gCACgAf8gCABgAf9gCAA",
    "AAgKf7gCAGgKf8gCAHgKf8gCADgKf9gCACgKf9gCAA",
    "AAgKf7gCAEgKf7gCAFgKf8gCADgKf8gCACgKf9gCAA",
    "AAgKf7gCAEgKf7gCAEgKf8gCACgKf8gCABgKf9gCAA",
    "AAgUf7gCAGgUf8gCAHgUf8gCADgUf9gCACgUf9gCAA",
    "AAgUf7gCAEgUf7gCAFgUf8gCADgUf8gCACgUf9gCAA",
    "AAgUf7gCAEgUf7gCAEgUf8gCACgUf8gCABgUf9gCAA",
];
