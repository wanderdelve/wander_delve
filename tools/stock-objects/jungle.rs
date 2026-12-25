//! What dresses a jungle ruin or an overgrown temple: a stepped altar, pillars carved with great
//! faces, a coiled feathered serpent in stone and a balustrade carved as a serpent's body, curtains
//! of hanging vines, thick lianas, a root arching out of the ground, roots splitting a toppled
//! block, a rope bridge, an offering basin, huge flowers, a snapping plant and carved stelae.
//!
//! The stone is a weathered green-grey under moss, its carving picked out in red paint and gold.
//! Stone things put the stone first in their palette, so a placement can turn it pale or dark.

use crate::kit::*;
use glam::{DQuat, DVec3, EulerRot};
use serde_json::json;
use std::f64::consts::TAU;
use wanderdelve_render::objects::tubes::Tube;

const NAME: &str = "jungle";

pub fn build() -> Vec<Made> {
    let mut all = vec![
        stepped_altar()
            .first(&[Paint::MossyStone, Paint::Moss, Paint::Red])
            .tagged(&["altar", "stepped", "jungle", "temple", "built-in"]),
    ];
    for m in set(NAME, "carved face pillar", 2, face_pillar) {
        all.push(
            m.first(&[Paint::MossyStone, Paint::LightStone, Paint::Red])
                .tagged(&["pillar", "face", "carved", "jungle", "temple", "ruin"]),
        );
    }
    all.push(
        serpent_statue()
            .first(&[Paint::MossyStone, Paint::LightStone, Paint::Red])
            .tagged(&["statue", "serpent", "jungle", "temple"]),
    );
    all.push(
        serpent_rail()
            .first(&[Paint::MossyStone, Paint::Red, Paint::Gold])
            .repeating([RAIL_FT, 0., 0.])
            .tagged(&["rail", "balustrade", "serpent", "jungle", "temple", "built-in"]),
    );
    for m in set(NAME, "vine curtain", 3, vine_curtain) {
        all.push(
            m.first(&[Paint::Leaves, Paint::PaleLeaves, Paint::Moss])
                .walk_through()
                .see_through()
                .tagged(&["vines", "curtain", "hanging", "jungle", "plant"]),
        );
    }
    for m in set(NAME, "lianas", 2, lianas) {
        all.push(
            m.first(&[Paint::Bark, Paint::Leaves, Paint::PaleLeaves])
                .walk_through()
                .see_through()
                .tagged(&["lianas", "vines", "hanging", "jungle", "plant"]),
        );
    }
    all.push(
        root_arch()
            .first(&[Paint::Bark, Paint::Moss, Paint::Soil])
            .tagged(&["root", "arch", "tree", "jungle"]),
    );
    all.push(
        roots_through_stone()
            .first(&[Paint::MossyStone, Paint::Bark, Paint::Moss])
            .tagged(&["root", "ruin", "masonry", "jungle"]),
    );
    all.push(
        rope_bridge()
            .first(&[Paint::Weathered, Paint::Rope, Paint::PaleWood])
            .repeating([BRIDGE_FT, 0., 0.])
            .see_through()
            .tagged(&["bridge", "rope", "walkway", "jungle"]),
    );
    all.push(
        offering_basin()
            .first(&[Paint::MossyStone, Paint::Blood, Paint::Red])
            .tagged(&["basin", "offering", "blood", "jungle", "temple"]),
    );
    for m in set(NAME, "giant flower", 2, giant_flower) {
        all.push(
            m.first(&[Paint::Bloom, Paint::Gourd, Paint::Leaves])
                .see_through()
                .tagged(&["flower", "plant", "jungle"]),
        );
    }
    all.push(
        snapping_plant()
            .first(&[Paint::Leaves, Paint::Berry, Paint::Moss])
            .tagged(&["plant", "carnivorous", "jungle", "trap"]),
    );
    for m in set(NAME, "carved stela", 2, stela) {
        all.push(
            m.first(&[Paint::MossyStone, Paint::LightStone, Paint::Red])
                .tagged(&["stela", "carved", "glyphs", "jungle", "temple", "ruin"]),
        );
    }
    all
}

/// A point `r` from the middle at angle `a` degrees.
fn round(r: f64, a: f64) -> [f64; 2] {
    let a = a.to_radians();
    [r * a.cos(), r * a.sin()]
}

/// A turn of `deg` degrees about the z axis, tipping +x up toward +y.
fn about_z(deg: f64) -> DQuat {
    DQuat::from_rotation_z(deg.to_radians())
}

/// A turn of `deg` degrees about the x axis, tipping +y toward +z.
fn about_x(deg: f64) -> DQuat {
    DQuat::from_rotation_x(deg.to_radians())
}

/// The piece swung by `q` about `pivot`, on top of its own turn.
fn swing(mut p: Piece, q: DQuat, pivot: [f64; 3]) -> Piece {
    let pivot = DVec3::from_array(pivot);
    p.at = (q * (DVec3::from_array(p.at) - pivot) + pivot).to_array();
    let r = |d: f64| d.to_radians();
    let own = DQuat::from_euler(EulerRot::YXZ, r(p.turn[0]), r(p.turn[1]), r(p.turn[2]));
    let (yaw, pitch, roll) = (q * own).to_euler(EulerRot::YXZ);
    p.turn = [yaw.to_degrees(), pitch.to_degrees(), roll.to_degrees()];
    p
}

/// The piece moved by `by`.
fn shifted(mut p: Piece, by: [f64; 3]) -> Piece {
    for a in 0..3 {
        p.at[a] += by[a];
    }
    p
}

/// A leafset of flat strips, each its points [x, y, z, width, twist] in the object's feet.
fn leafset(strips: &[Vec<[f64; 5]>], paint: Paint) -> Piece {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for p in strips.iter().flatten() {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a] - p[3] / 2.);
            hi[a] = hi[a].max(p[a] + p[3] / 2.);
        }
    }
    let at = [0, 1, 2].map(|a| (lo[a] + hi[a]) / 2.);
    let size = [0, 1, 2].map(|a| (hi[a] - lo[a]).max(0.12));
    let t = |v: f64| (v * 1000.).round() / 1000.;
    let rel: Vec<Vec<[f64; 5]>> = strips
        .iter()
        .map(|s| {
            s.iter()
                .map(|p| {
                    [
                        t(p[0] - at[0]),
                        t(p[1] - at[1]),
                        t(p[2] - at[2]),
                        t(p[3]),
                        t(p[4]),
                    ]
                })
                .collect()
        })
        .collect();
    Piece::new("leafset", size, at, paint).with("strips", json!(rel))
}

/// A leaf from `base` along `dir`, `long` feet and `wide` at its widest, twisted `twist` degrees.
fn leaf(base: [f64; 3], dir: [f64; 3], long: f64, wide: f64, twist: f64) -> Vec<[f64; 5]> {
    let n = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2])
        .sqrt()
        .max(1e-6);
    let d = dir.map(|v| v / n);
    let at = |f: f64, lift: f64| {
        [
            base[0] + d[0] * long * f,
            base[1] + d[1] * long * f + lift,
            base[2] + d[2] * long * f,
        ]
    };
    let [a, b, c] = [at(0., 0.), at(0.5, long * 0.08), at(1., 0.)];
    vec![
        [a[0], a[1], a[2], wide * 0.25, twist],
        [b[0], b[1], b[2], wide, twist],
        [c[0], c[1], c[2], 0.04, twist],
    ]
}

/// A flattened lump of moss `size` lying at `at`.
fn moss(size: [f64; 3], at: [f64; 3]) -> Piece {
    sphere(size, at, Paint::Moss)
}

/// Fronds fanning up and out from the ground round (x, z), `n` of them, `long` feet.
fn fronds(s: &mut Steady, [x, z]: [f64; 2], n: usize, long: f64) -> Vec<Vec<[f64; 5]>> {
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * 360. + s.next(-20., 20.);
            let [dx, dz] = round(long * s.next(0.7, 1.0), a);
            vec![
                [x, 0.05, z, 0.1, 0.],
                [x + dx * 0.45, long * 0.45, z + dz * 0.45, long * 0.22, 0.],
                [x + dx, long * 0.2, z + dz, 0.04, 0.],
            ]
        })
        .collect()
}

/// A three-stepped platform of mossy stone with a stair up its south face and a carved altar block
/// on top, a gold frieze round the block and a red-painted panel on its front, about 8 ft tall.
fn stepped_altar() -> Made {
    let rise = 1.8;
    let mut pieces = vec![];
    for (i, w) in [12., 9., 6.].into_iter().enumerate() {
        let y0 = i as f64 * rise;
        pieces.push(
            cuboid([w, rise, w], [0., y0 + rise / 2., 0.], Paint::MossyStone).wearing(Material::Blocks, 3.),
        );
        pieces.push(cuboid(
            [w + 0.3, 0.3, w + 0.3],
            [0., y0 + rise - 0.15, 0.],
            Paint::LightStone,
        ));
    }
    let top = 3. * rise;
    // The stair: six steps up the south face, from the ground to the top tier.
    let (steps, tread) = (6, 0.8);
    let step_rise = top / steps as f64;
    let front = 3. + steps as f64 * tread;
    for j in 0..steps {
        let h = (j + 1) as f64 * step_rise;
        let depth = front - 3. - j as f64 * tread;
        pieces.push(cuboid(
            [3.2, h, depth],
            [0., h / 2., 3. + depth / 2.],
            Paint::MossyStone,
        ));
    }
    // Cheeks either side of the stair, sloping with it.
    let slope = (top / (front - 3.)).atan().to_degrees();
    let long = ((front - 3.).powi(2) + top * top).sqrt();
    for x in [-1.95, 1.95] {
        pieces.push(
            cuboid(
                [0.7, 0.8, long],
                [x, top / 2. + 0.4, 3. + (front - 3.) / 2.],
                Paint::LightStone,
            )
            .turned([0., slope, 0.]),
        );
    }
    pieces.extend([
        cuboid([3.6, 2.0, 2.6], [0., top + 1.0, 0.], Paint::MossyStone).wearing(Material::Blocks, 2.),
        cuboid([4.2, 0.4, 3.1], [0., top + 2.2, 0.], Paint::LightStone),
        cuboid([3.7, 0.35, 2.7], [0., top + 1.55, 0.], Paint::Gold),
        cuboid([2.2, 0.85, 0.12], [0., top + 0.75, 1.33], Paint::Red),
        cuboid([0.4, 0.4, 0.1], [-0.5, top + 0.75, 1.42], Paint::Gold),
        cuboid([0.4, 0.4, 0.1], [0.5, top + 0.75, 1.42], Paint::Gold),
        moss([2.6, 0.5, 1.6], [-4.6, rise, -4.4]),
        moss([2.0, 0.45, 2.4], [4.5, rise, 2.6]),
        moss([1.8, 0.4, 1.4], [-3.4, 2. * rise, 3.2]),
        moss([1.5, 0.35, 1.2], [1.2, top + 2.4, -0.8]),
    ]);
    made("stepped altar", pieces)
}

/// A square stone pillar on a plinth carved high up with a great stylised face: heavy brow,
/// sunken eyes, a broad nose, an open mouth painted red inside, gold ear spools and a red band
/// studded with gold above. One whole, 12 ft; one cracked across and leaning, its top tipped
/// further than its foot, chips fallen at its foot.
fn face_pillar(s: &mut Steady, k: usize) -> Vec<Piece> {
    let tall = [12., 10.4][k - 1];
    let crack = 4.1;
    let fy = tall - 4.2;
    let w = 2.8;
    let mut pieces =
        vec![cuboid([3.8, 1.0, 3.8], [0., 0.5, 0.], Paint::MossyStone).wearing(Material::Blocks, 2.)];
    if k == 1 {
        let h = tall - 2.2;
        pieces
            .push(cuboid([w, h, w], [0., 1. + h / 2., 0.], Paint::MossyStone).wearing(Material::Blocks, 2.5));
    } else {
        let low = crack - 0.5;
        let high = tall - 1.2 - crack - 0.1;
        pieces.push(
            cuboid([w, low, w], [0., 0.5 + low / 2., 0.], Paint::MossyStone).wearing(Material::Blocks, 2.5),
        );
        pieces.push(
            cuboid([w, high, w], [0., crack + 0.1 + high / 2., 0.], Paint::MossyStone)
                .wearing(Material::Blocks, 2.5),
        );
    }
    pieces.extend([
        cuboid([3.4, 0.6, 3.4], [0., tall - 0.9, 0.], Paint::LightStone),
        cuboid([3.0, 0.6, 3.0], [0., tall - 0.3, 0.], Paint::MossyStone),
    ]);
    // The face, on the south side, drawn at a scale over the pillar's front.
    let f = 1.45;
    let carve = |size: [f64; 3], [x, y, z]: [f64; 3], paint: Paint| {
        cuboid(
            [size[0] * f, size[1] * f, size[2]],
            [x * f, fy + y * f, z + 0.2],
            paint,
        )
    };
    pieces.extend([
        carve([1.9, 0.45, 0.5], [0., 1.1, 1.3], Paint::LightStone),
        carve([0.6, 0.4, 0.4], [-0.55, 0.6, 1.2], Paint::MossyStone).hole(),
        carve([0.6, 0.4, 0.4], [0.55, 0.6, 1.2], Paint::MossyStone).hole(),
        carve([0.3, 0.26, 0.1], [-0.55, 0.6, 0.95], Paint::Gold),
        carve([0.3, 0.26, 0.1], [0.55, 0.6, 0.95], Paint::Gold),
        carve([0.55, 0.75, 0.45], [0., 0.25, 1.4], Paint::LightStone),
        carve([0.85, 0.3, 0.5], [0., -0.12, 1.42], Paint::LightStone),
        carve([1.6, 0.6, 0.4], [0., -0.68, 1.38], Paint::LightStone),
        carve([1.0, 0.3, 0.4], [0., -0.68, 1.45], Paint::MossyStone).hole(),
        carve([0.95, 0.26, 0.1], [0., -0.68, 1.2], Paint::Red),
        rod(1.0, 0.4, [-w / 2. - 0.15, fy + 0.4, 0.8], Paint::Gold, 0., 0.),
        rod(1.0, 0.4, [w / 2. + 0.15, fy + 0.4, 0.8], Paint::Gold, 0., 0.),
        cuboid([2.9, 0.4, 0.3], [0., tall - 1.85, w / 2. + 0.1], Paint::Red),
    ]);
    for x in [-0.9, 0., 0.9] {
        pieces.push(cuboid(
            [0.36, 0.36, 0.14],
            [x, tall - 1.85, w / 2. + 0.3],
            Paint::Gold,
        ));
    }
    pieces.extend([
        moss(
            [2.4, 0.5, 2.0],
            [s.next(-0.5, 0.5), tall - 0.6, s.next(-0.6, 0.2)],
        ),
        moss([1.8, 0.5, 1.4], [-1.5, 1.0, s.next(-1., 1.)]),
        cuboid(
            [0.14, 3.0, 0.8],
            [w / 2. + 0.04, fy - 2.6, s.next(-0.6, 0.6)],
            Paint::Moss,
        ),
    ]);
    if k == 1 {
        return pieces;
    }
    // Cracked across low down, the top tipped further than the foot, chips fallen at its foot.
    let lean = 9.;
    let mut out: Vec<Piece> = pieces
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                return p;
            }
            let p = if p.at[1] > crack {
                swing(p, about_z(5.), [-w / 2., crack, 0.])
            } else {
                p
            };
            swing(p, about_z(lean), [-w / 2., 0.5, 0.])
        })
        .collect();
    for i in 0..3 {
        let w = s.next(0.5, 0.9);
        out.push(
            dodecahedron(
                [w, w * 0.7, w],
                [2.0 + i as f64 * 0.5, w * 0.3, s.next(-1.4, 1.6)],
                Paint::MossyStone,
            )
            .turned([s.next(0., 360.), 0., 0.]),
        );
    }
    out
}

/// A feathered serpent coiled on a stepped plinth, its body in a loop and a half, its neck rising
/// to a head with open jaws, gold eyes and fangs, a ruff of stone plumes painted red behind it.
fn serpent_statue() -> Made {
    let base = 1.3;
    let mut body = vec![];
    // The coil, from the tail's tip round to the neck's foot under the head.
    let (a0, a1) = (54., 630.);
    let n = 20;
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let a = (a0 + (a1 - a0) * f).to_radians();
        let r = 2.6 - 1.2 * f;
        let thick = (0.15 + f * 2.2).min(0.8);
        body.push([r * a.cos(), base + thick * 0.9 + f * 0.9, r * a.sin(), thick]);
    }
    body.extend([
        [0., 3.4, -1.1, 0.78],
        [0., 5.0, -1.0, 0.72],
        [0., 6.4, -0.5, 0.66],
        [0., 7.2, 0.3, 0.6],
    ]);
    let mut pieces = vec![
        cuboid([7., 0.8, 7.], [0., 0.4, 0.], Paint::MossyStone).wearing(Material::Blocks, 2.5),
        cuboid([6., 0.5, 6.], [0., 1.05, 0.], Paint::LightStone),
        tubes(&[tube(body)], Paint::MossyStone, Section::POLE).wearing(Material::Stone, 2.),
        // The head: skull, snout, the jaw hanging open, red inside, fangs, eyes and brows.
        cuboid([1.5, 0.9, 2.2], [0., 7.55, 1.0], Paint::MossyStone),
        cuboid([1.2, 0.6, 1.0], [0., 7.45, 2.4], Paint::MossyStone),
        cuboid([1.2, 0.4, 2.0], [0., 6.75, 1.3], Paint::MossyStone).turned([0., 22., 0.]),
        cuboid([1.0, 0.2, 1.7], [0., 7.02, 1.45], Paint::Red).turned([0., 10., 0.]),
        cone([0.22, 0.55, 0.22], [-0.42, 6.95, 2.6], Paint::LightStone).turned([0., 0., 180.]),
        cone([0.22, 0.55, 0.22], [0.42, 6.95, 2.6], Paint::LightStone).turned([0., 0., 180.]),
        cuboid([0.3, 0.3, 0.3], [-0.76, 7.75, 1.4], Paint::Gold),
        cuboid([0.3, 0.3, 0.3], [0.76, 7.75, 1.4], Paint::Gold),
        cuboid([1.7, 0.3, 0.7], [0., 8.1, 1.3], Paint::LightStone),
    ];
    // The ruff: plumes radiating round the neck behind the head, facing south.
    for i in 0..7 {
        let b = -105. + i as f64 * 35.;
        let (sb, cb) = b.to_radians().sin_cos();
        let out = 1.55;
        pieces.push(
            pyramid(
                [0.75, 1.6, 0.3],
                [-sb * out, 7.0 + cb * out, 0.1],
                if i % 2 == 0 { Paint::Red } else { Paint::LightStone },
            )
            .turned([0., 0., b]),
        );
    }
    pieces.extend([
        moss([2.0, 0.45, 1.4], [2.0, 1.3, 2.0]),
        moss([1.6, 0.4, 1.8], [-2.0, 1.3, -1.9]),
    ]);
    made("serpent statue", pieces)
}

/// How long each length of a serpent rail is.
const RAIL_FT: f64 = 6.;

/// A length of stone balustrade running east, a serpent's body lying along its top, banded red
/// and gold; the tail curls up at its west end and a great open-jawed head rests on a block at
/// its east end.
fn serpent_rail() -> Made {
    let y = 2.0;
    let body: Vec<[f64; 4]> = (0..=4)
        .map(|i| {
            let x = i as f64 * RAIL_FT / 4.;
            [x, y + (x / RAIL_FT * TAU).sin() * 0.15, 0., 0.55]
        })
        .collect();
    let half = RAIL_FT / 2.;
    let mut pieces = vec![
        cuboid([RAIL_FT, 1.6, 1.0], [half, 0.8, 0.], Paint::MossyStone)
            .wearing(Material::Blocks, 2.)
            .each(),
        tubes(&[tube(body)], Paint::MossyStone, Section::POLE).each(),
        rod(1.25, 0.3, [1.5, y + 0.15, 0.], Paint::Red, 0., 0.).each(),
        rod(1.25, 0.3, [3., y, 0.], Paint::Gold, 0., 0.).each(),
        rod(1.25, 0.3, [4.5, y - 0.15, 0.], Paint::Red, 0., 0.).each(),
        moss([1.4, 0.4, 1.1], [2.2, 1.6, 0.1]).each(),
        // The tail, curling up at the west end over an end block.
        cuboid([1.2, 1.6, 1.0], [-0.5, 0.8, 0.], Paint::MossyStone),
        tubes(
            &[tube(vec![
                [0., y, 0., 0.55],
                [-0.7, y + 0.3, 0., 0.42],
                [-1.1, y + 1.0, 0., 0.3],
                [-0.9, y + 1.6, 0., 0.18],
                [-0.5, y + 1.7, 0., 0.08],
            ])],
            Paint::MossyStone,
            Section::POLE,
        ),
    ];
    // The head, resting on its block past the last length.
    let x = RAIL_FT;
    for p in [
        cuboid([2.8, 1.0, 1.6], [x + 1.4, 0.5, 0.], Paint::MossyStone).wearing(Material::Blocks, 2.),
        cuboid([2.4, 1.4, 1.8], [x + 1.1, 2.1, 0.], Paint::MossyStone),
        cuboid([1.1, 0.8, 1.6], [x + 2.6, 2.3, 0.], Paint::MossyStone),
        cuboid([2.1, 0.5, 1.6], [x + 1.7, 1.25, 0.], Paint::MossyStone).turned([0., 0., -12.]),
        cuboid([2.0, 0.3, 1.4], [x + 1.8, 1.55, 0.], Paint::Red),
        cone([0.24, 0.55, 0.24], [x + 2.9, 1.7, -0.5], Paint::LightStone).turned([0., 0., 180.]),
        cone([0.24, 0.55, 0.24], [x + 2.9, 1.7, 0.5], Paint::LightStone).turned([0., 0., 180.]),
        cuboid([0.35, 0.35, 0.2], [x + 1.6, 2.55, -0.92], Paint::Gold),
        cuboid([0.35, 0.35, 0.2], [x + 1.6, 2.55, 0.92], Paint::Gold),
        cuboid([2.0, 0.3, 2.0], [x + 1.4, 2.9, 0.], Paint::LightStone),
        pyramid([0.4, 1.3, 1.6], [x + 0.2, 3.4, 0.], Paint::Red).turned([0., 0., 35.]),
    ] {
        pieces.push(p.at_end());
    }
    made("serpent rail", pieces)
}

/// The curtains' heights at their tops, in feet, and their widths.
const CURTAINS: [(f64, f64); 3] = [(10., 6.), (14., 8.), (20., 10.)];

/// A curtain of vines hanging from a tangle along its top, each stem a different length, leaves in
/// two greens down every stem, a few red-orange flowers.
fn vine_curtain(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (top, wide) = CURTAINS[k - 1];
    let n = [12, 15, 18][k - 1];
    let mut stems = vec![];
    let mut dark = vec![];
    let mut pale = vec![];
    let mut flowers = vec![];
    for i in 0..n {
        let x = -wide / 2. + wide * (i as f64 + 0.5) / n as f64 + s.next(-0.2, 0.2);
        let long = top * s.next(0.5, 0.92);
        let foot = [x + s.next(-0.6, 0.6), top - long, s.next(-0.3, 0.4)];
        let steps = (long / 1.1).round().max(4.) as usize;
        let line = wavering([x, top, 0.], foot, steps, 0.25, 0.06, i as f64 * 11. + k as f64);
        for (j, p) in line.iter().enumerate().skip(1) {
            let side = if (i + j) % 2 == 0 { 1. } else { -1. };
            let dir = [side * s.next(0.5, 0.9), -s.next(0.6, 1.0), s.next(0.1, 0.4)];
            let l = leaf([p[0], p[1], p[2]], dir, s.next(0.9, 1.3), s.next(0.55, 0.75), 90.);
            if (i * 3 + j) % 3 == 0 {
                pale.push(l)
            } else {
                dark.push(l)
            }
            if j % 2 == 0 {
                let back = [-dir[0], dir[1], dir[2]];
                dark.push(leaf([p[0], p[1] - 0.3, p[2]], back, s.next(0.8, 1.1), 0.6, 90.));
            }
        }
        if i % 4 == 1 {
            let p = line[line.len() / 2];
            flowers.push(sphere(
                [0.45, 0.35, 0.45],
                [p[0] + 0.15, p[1], p[2] + 0.15],
                Paint::Bloom,
            ));
        }
        stems.push(tube(line));
    }
    // A leafset holds at most 256 strips.
    let mut pieces: Vec<Piece> = dark
        .chunks(200)
        .map(|c| leafset(c, Paint::Leaves))
        .chain(pale.chunks(200).map(|c| leafset(c, Paint::PaleLeaves)))
        .collect();
    pieces.extend([
        tubes(&stems, Paint::Moss, Section::POLE),
        tubes(
            &[tube(wavering(
                [-wide / 2. - 0.4, top, 0.],
                [wide / 2. + 0.4, top, 0.],
                6,
                0.3,
                0.18,
                k as f64,
            ))],
            Paint::Moss,
            Section::POLE,
        ),
    ]);
    for i in 0..3 {
        let x = -wide / 3. + i as f64 * wide / 3. + s.next(-0.4, 0.4);
        pieces.push(sphere(
            [s.next(1.4, 2.0), 0.7, 1.0],
            [x, top - 0.05, s.next(-0.1, 0.2)],
            Paint::Leaves,
        ));
    }
    pieces.extend(flowers);
    pieces
}

/// The lianas' span between their ends, and how high their ends are.
const LIANA_SPAN: f64 = 16.;
const LIANA_HIGH: f64 = 16.;

/// Thick woody vines slung between two high points, twisting round each other as they sag, tufts
/// of leaves along them and aerial roots hanging from their low point. The second has a third
/// strand looping lower and a loose end dangling.
fn lianas(s: &mut Steady, k: usize) -> Vec<Piece> {
    let half = LIANA_SPAN / 2.;
    let strand = |sag: f64, r: f64, phase: f64, twist: f64| -> Vec<[f64; 4]> {
        (0..=16)
            .map(|i| {
                let x = -half + i as f64 * LIANA_SPAN / 16.;
                let f = 1. - (x / half).powi(2);
                let a = phase + x * 0.6;
                [
                    x,
                    LIANA_HIGH - sag * f + a.sin() * twist * f.sqrt(),
                    a.cos() * twist * f.sqrt(),
                    r,
                ]
            })
            .collect()
    };
    let mut lines = vec![strand(6.5, 0.3, 0., 0.35), strand(6.5, 0.22, 3.1, 0.35)];
    if k == 2 {
        lines.push(strand(10.5, 0.24, 1.5, 0.15));
        let p = lines[0][11];
        lines.push(vec![
            [p[0], p[1], p[2], 0.2],
            [p[0] + 0.4, p[1] - 2., p[2] + 0.2, 0.18],
            [p[0] + 0.2, p[1] - 4., p[2] + 0.1, 0.15],
            [p[0] + 0.8, p[1] - 5.2, p[2] - 0.2, 0.12],
            [p[0] + 1.3, p[1] - 5.0, p[2] - 0.3, 0.1],
        ]);
    }
    let mut dark = vec![];
    let mut pale = vec![];
    for (li, line) in lines.iter().enumerate() {
        for (j, p) in line.iter().enumerate() {
            if j % 3 != 1 {
                continue;
            }
            for t in 0..3 {
                let a = s.next(0., 360.);
                let [dx, dz] = round(1., a);
                let l = leaf(
                    [p[0], p[1], p[2]],
                    [dx, -s.next(0.3, 0.9), dz],
                    s.next(0.8, 1.2),
                    0.5,
                    90.,
                );
                if (li + j + t) % 3 == 0 {
                    pale.push(l)
                } else {
                    dark.push(l)
                }
            }
        }
    }
    let roots: Vec<Tube> = (0..3)
        .map(|i| {
            let x = -2. + i as f64 * 2. + s.next(-0.5, 0.5);
            let y = LIANA_HIGH - 6.5 * (1. - (x / half).powi(2));
            tube(wavering(
                [x, y, 0.],
                [x + s.next(-0.5, 0.5), y - s.next(2., 4.), 0.2],
                4,
                0.2,
                0.06,
                i as f64 * 5.,
            ))
        })
        .collect();
    let all: Vec<Tube> = lines.into_iter().map(tube).collect();
    vec![
        tubes(&all, Paint::Bark, Section::POLE).wearing(Material::Grain, 3.),
        leafset(&dark, Paint::Leaves),
        leafset(&pale, Paint::PaleLeaves),
        tubes(&roots, Paint::PaleWood, Section::POLE),
    ]
}

/// A great tree root arching out of the ground and back in, about 12 ft high and room to walk
/// under: thinner roots twined round each leg, flares spreading at its feet, moss along its top,
/// fine roots hanging from its crown, ferns at its feet.
fn root_arch() -> Made {
    let mut s = Steady::named("jungle/root arch");
    let legs = vec![
        tube(vec![
            [-7.5, 0.0, 0.8, 1.5],
            [-6.5, 2.5, 0.5, 1.3],
            [-5.0, 6.5, 0.2, 1.15],
            [-3.0, 9.8, 0.0, 1.05],
            [-0.5, 12.0, 0.0, 1.0],
            [0.8, 12.3, 0.0, 1.0],
        ]),
        tube(vec![
            [0.8, 12.3, 0.0, 1.0],
            [3.2, 11.0, -0.2, 1.05],
            [5.2, 8.0, -0.4, 1.15],
            [6.6, 4.0, -0.3, 1.3],
            [7.4, 0.8, 0.0, 1.45],
            [7.8, 0.0, 0.2, 1.55],
        ]),
    ];
    // Thinner roots twined round each leg, one leg each so the way under stays open.
    let mut twined = vec![];
    for (leg, side) in [(&legs[0], 1.), (&legs[1], -1.)] {
        for (t, phase) in [0., 3.].into_iter().enumerate() {
            let pts: Vec<[f64; 4]> = leg
                .points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let a = phase + i as f64 * 1.4 * side;
                    let out = p[3] + 0.15;
                    [
                        p[0] + a.sin() * 0.2,
                        p[1] + a.sin() * out * 0.7,
                        p[2] + a.cos() * out,
                        0.32 - t as f64 * 0.06,
                    ]
                })
                .collect();
            twined.push(tube(pts));
        }
    }
    let mut flares = vec![];
    for (fx, dir) in [(-7.5, -1.), (7.8, 1.)] {
        for i in 0..3 {
            let a = (dir * 30. - 50. + i as f64 * 50.) + if dir < 0. { 180. } else { 0. };
            let [dx, dz] = round(s.next(3., 4.5), a);
            flares.push(tube(vec![
                [fx, 0.6, 0.3, 0.7],
                [fx + dx * 0.5, 0.35, 0.3 + dz * 0.5, 0.45],
                [fx + dx, 0.0, 0.3 + dz, 0.15],
            ]));
        }
    }
    let hairs: Vec<Tube> = (0..4)
        .map(|i| {
            let x = -1.8 + i as f64 * 1.2;
            let y = 11.2 - x.abs() * 0.3;
            tube(wavering(
                [x, y, 0.],
                [x + s.next(-0.3, 0.3), y - s.next(1.4, 2.4), 0.2],
                3,
                0.15,
                0.06,
                i as f64 * 3.,
            ))
        })
        .collect();
    let mut ferns = fronds(&mut s, [-5.5, 2.5], 5, 2.2);
    ferns.extend(fronds(&mut s, [5.8, -2.4], 5, 2.0));
    made(
        "root arch",
        vec![
            tubes(&legs, Paint::Bark, Section::POLE).wearing(Material::Grain, 3.),
            tubes(&twined, Paint::Bark, Section::POLE),
            tubes(&flares, Paint::Bark, Section::POLE),
            tubes(&hairs, Paint::PaleWood, Section::POLE),
            sphere([4.4, 1.2, 3.8], [-7.6, 0.1, 0.6], Paint::Soil),
            sphere([4.4, 1.2, 3.8], [7.8, 0.1, 0.2], Paint::Soil),
            moss([3.0, 0.7, 1.6], [-1.0, 12.9, 0.]),
            moss([2.2, 0.6, 1.4], [2.4, 12.2, -0.1]),
            moss([2.0, 0.6, 1.4], [-3.6, 10.3, 0.]),
            leafset(&ferns, Paint::PaleLeaves),
        ],
    )
}

/// A toppled block of carved masonry split in two by thick roots: they climb out of the ground
/// behind it, over its top and down through the split, and over one half's shoulder; a red frieze
/// across its face, chips about it, moss on top and ferns at its foot.
fn roots_through_stone() -> Made {
    let mut s = Steady::named("jungle/roots through stone");
    let halves = [
        ([2.8, 3.2, 3.6], [-1.75, 1.45, 0.], [0., 0., 9.]),
        ([2.6, 3.0, 3.6], [1.9, 1.35, 0.3], [7., 0., -11.]),
    ];
    let mut pieces = vec![];
    for (size, at, turn) in halves {
        pieces.push(
            cuboid(size, at, Paint::MossyStone)
                .turned(turn)
                .wearing(Material::Blocks, 2.),
        );
    }
    for (size, at, turn) in halves {
        pieces.push(
            cuboid(
                [size[0] + 0.1, 0.55, 0.14],
                [at[0], at[1] + 0.3, at[2] + size[2] / 2. + 0.02],
                Paint::Red,
            )
            .turned(turn),
        );
        pieces.push(
            cuboid(
                [size[0] + 0.2, 0.3, size[2] + 0.2],
                [at[0], at[1] + size[1] / 2. - 0.1, at[2]],
                Paint::LightStone,
            )
            .turned(turn),
        );
    }
    let roots = vec![
        tube(vec![
            [0.3, 0.0, -5.5, 0.9],
            [0.2, 1.6, -3.6, 0.8],
            [0.1, 3.4, -1.6, 0.7],
            [0.15, 3.0, 0.2, 0.6],
            [0.3, 1.3, 1.6, 0.55],
            [0.5, 0.3, 3.0, 0.5],
            [0.9, 0.0, 4.4, 0.35],
        ]),
        tube(vec![
            [-2.2, 0.0, -4.6, 0.6],
            [-2.0, 2.4, -2.6, 0.5],
            [-2.1, 3.4, -0.6, 0.45],
            [-2.6, 2.8, 1.6, 0.4],
            [-3.0, 1.0, 2.6, 0.35],
            [-3.2, 0.0, 3.4, 0.25],
        ]),
        tube(vec![
            [2.8, 0.0, -4.0, 0.45],
            [2.6, 2.2, -2.2, 0.4],
            [3.2, 2.6, 0.4, 0.32],
            [3.8, 1.2, 1.6, 0.28],
            [4.4, 0.0, 2.4, 0.2],
        ]),
    ];
    pieces.push(tubes(&roots, Paint::Bark, Section::POLE).wearing(Material::Grain, 2.5));
    let fine: Vec<Tube> = (0..3)
        .map(|i| {
            let x = -1. + i as f64 * 1.4;
            tube(wavering(
                [x, 3.2, -0.6],
                [x + 0.4, 0., 2.2 + s.next(0., 0.8)],
                5,
                0.3,
                0.1,
                i as f64 * 4.,
            ))
        })
        .collect();
    pieces.push(tubes(&fine, Paint::Bark, Section::POLE));
    for i in 0..4 {
        let w = s.next(0.6, 1.1);
        let [x, z] = round(s.next(3.5, 4.5), i as f64 * 90. + s.next(10., 70.));
        pieces.push(
            dodecahedron([w, w * 0.7, w], [x, w * 0.3, z], Paint::MossyStone).turned([
                s.next(0., 360.),
                0.,
                0.,
            ]),
        );
    }
    pieces.push(moss([2.0, 0.5, 2.6], [-1.6, 3.1, -0.4]));
    pieces.push(moss([1.6, 0.4, 2.0], [2.0, 2.9, -0.6]));
    let ferns = fronds(&mut s, [-3.6, -2.0], 5, 1.8);
    pieces.push(leafset(&ferns, Paint::PaleLeaves));
    made("roots through stone", pieces)
}

/// How long each length of a rope bridge is.
const BRIDGE_FT: f64 = 8.;

/// A length of rope bridge running east: weathered planks lashed across two rope stringers, rope
/// hand rails either side, hangers between rail and deck; a pair of posts at each end.
fn rope_bridge() -> Made {
    let mut s = Steady::named("jungle/rope bridge");
    let deck = 0.45;
    let mut pieces = vec![];
    let mut x = 0.15;
    for _ in 0..6 {
        let w = s.next(0.95, 1.2);
        pieces.push(
            cuboid(
                [w, 0.3, 3.4],
                [x + w / 2., deck, s.next(-0.1, 0.1)],
                Paint::Weathered,
            )
            .turned([s.next(-3., 3.), 0., 0.])
            .wearing(Material::Grain, 2.)
            .each(),
        );
        x += w + (BRIDGE_FT - 0.3 - 6. * 1.075) / 6.;
    }
    let line = |y: f64, z: f64, dip: f64| -> Vec<[f64; 4]> {
        (0..=4)
            .map(|i| {
                let x = i as f64 * BRIDGE_FT / 4.;
                let f = (x / BRIDGE_FT * std::f64::consts::PI).sin();
                [x, y - dip * f, z, 0.1]
            })
            .collect()
    };
    pieces.push(
        tubes(
            &[
                tube(line(deck - 0.25, -1.4, 0.)),
                tube(line(deck - 0.25, 1.4, 0.)),
            ],
            Paint::Rope,
            Section::POLE,
        )
        .each(),
    );
    pieces.push(
        tubes(
            &[tube(line(3.7, -1.85, 0.15)), tube(line(3.7, 1.85, 0.15))],
            Paint::Rope,
            Section::POLE,
        )
        .each(),
    );
    let mut hangers = vec![];
    for i in 0..4 {
        let x = i as f64 * 2. + 1.;
        let dip = 0.15 * (x / BRIDGE_FT * std::f64::consts::PI).sin();
        for z in [-1., 1.] {
            hangers.push(tube(vec![
                [x, 3.7 - dip, z * 1.85, 0.06],
                [x, deck, z * 1.6, 0.06],
            ]));
        }
    }
    pieces.push(tubes(&hangers, Paint::Rope, Section::POLE).each());
    for (x, end) in [(0., false), (BRIDGE_FT, true)] {
        for z in [-2.05, 2.05] {
            let lean = wob(x + z) * 2.;
            let stake = post(0.6, 4.4, [x, 2.2, z], Paint::PaleWood)
                .turned([0., lean, 0.])
                .wearing(Material::Grain, 1.5);
            let cap = pyramid(
                [0.62, 0.5, 0.62],
                [x, 4.65, z + lean.to_radians() * 2.2],
                Paint::PaleWood,
            );
            if end {
                pieces.push(stake.at_end());
                pieces.push(cap.at_end());
            } else {
                pieces.push(stake);
                pieces.push(cap);
            }
        }
    }
    let ends: Vec<Tube> = [(0., -2.05), (0., 2.05)]
        .into_iter()
        .map(|(x, z)| tube(lashing([x, z], 0.3, [3.4, 3.9], 2., 0.07)))
        .collect();
    pieces.push(tubes(&ends, Paint::Rope, Section::POLE));
    made("rope bridge", pieces)
}

/// A carved stone basin on a pedestal over a two-stepped plinth, a gold band round its bowl, red
/// glyph panels on the plinth, dark red liquid standing in it and run down one side.
fn offering_basin() -> Made {
    let mut pieces = vec![
        cuboid([4.4, 0.8, 4.4], [0., 0.4, 0.], Paint::MossyStone).wearing(Material::Blocks, 2.),
        Piece::new("flowingSurface", [2.7, 0.1, 2.7], [0., 3.95, 0.], Paint::Blood)
            .with("surface", json!("water"))
            .with("patch", json!({"radius": 1.35, "out": 0.02, "swirl": 0.04})),
        cuboid([3.4, 0.7, 3.4], [0., 1.15, 0.], Paint::LightStone),
        post(1.8, 1.6, [0., 2.3, 0.], Paint::MossyStone).tapered(0.85),
        post(3.4, 1.0, [0., 3.6, 0.], Paint::MossyStone).wearing(Material::Stone, 2.),
        post(3.7, 0.3, [0., 4.15, 0.], Paint::LightStone),
        post(3.55, 0.3, [0., 3.4, 0.], Paint::Gold),
        post(2.8, 0.7, [0., 4.1, 0.], Paint::MossyStone).hole(),
        cuboid([0.3, 0.8, 0.12], [0.6, 3.5, 1.72], Paint::Blood),
    ];
    for (x, z, yaw) in [(0., 2.22, 0.), (0., -2.22, 0.), (2.22, 0., 90.), (-2.22, 0., 90.)] {
        pieces.push(cuboid([1.8, 0.4, 0.1], [x, 0.4, z], Paint::Red).turned([yaw, 0., 0.]));
    }
    pieces.extend([
        moss([1.8, 0.4, 1.2], [-1.6, 0.8, 1.4]),
        moss([1.2, 0.35, 1.0], [1.3, 1.5, -1.2]),
    ]);
    made("offering basin", pieces)
}

/// A huge jungle flower: broad red-orange petals round an orange inner ring and a gold heart,
/// broad leaves at its foot. The first is one open flower 5 ft tall; the second a cluster of
/// smaller ones on tall stems.
fn giant_flower(s: &mut Steady, k: usize) -> Vec<Piece> {
    let mut pieces = vec![];
    let leaves = if k == 1 { 4 } else { 3 };
    for i in 0..leaves {
        let a = i as f64 / leaves as f64 * 360. + s.next(-15., 15.);
        let [x, z] = round(1.5, a);
        pieces.push(sphere([3.2, 0.35, 1.3], [x, 0.45, z], Paint::Leaves).turned([
            -a,
            0.,
            if k == 1 { 14. } else { 18. },
        ]));
    }
    let heads: Vec<([f64; 3], f64)> = if k == 1 {
        vec![([0.4, 3.9, 0.3], 1.)]
    } else {
        (0..4)
            .map(|i| {
                let [x, z] = round(1.4, i as f64 * 90. + s.next(-20., 20.));
                ([x, [5.5, 7.2, 8.4, 6.4][i], z], 0.55)
            })
            .collect()
    };
    let mut stalks = vec![];
    for &(h, _) in &heads {
        stalks.push(tube(vec![
            [h[0] * 0.2, 0., h[2] * 0.2, 0.32],
            [h[0] * 0.5 + s.next(-0.3, 0.3), h[1] * 0.5, h[2] * 0.5, 0.26],
            [h[0], h[1] - 0.3, h[2], 0.22],
        ]));
    }
    pieces.push(tubes(&stalks, Paint::Leaves, Section::POLE));
    for &(h, scale) in &heads {
        // The head tips outward from the cluster's middle.
        let tilt = (-h[2]).atan2(h[0]).to_degrees();
        let lean = if k == 1 { 0. } else { 20. };
        let face = |p: Piece| swing(p, DQuat::from_rotation_y(tilt.to_radians()) * about_z(-lean), h);
        for i in 0..5 {
            let a = i as f64 * 72. + s.next(-6., 6.);
            let [x, z] = round(1.2 * scale, a);
            pieces.push(face(
                sphere(
                    [2.4 * scale, 0.35, 1.5 * scale],
                    [h[0] + x, h[1], h[2] + z],
                    Paint::Bloom,
                )
                .turned([-a, 0., 16.]),
            ));
            if k == 1 {
                let [x, z] = round(0.6, a + 36.);
                pieces.push(face(
                    sphere([1.3, 0.3, 0.9], [h[0] + x, h[1] + 0.2, h[2] + z], Paint::Gourd).turned([
                        -a - 36.,
                        0.,
                        35.,
                    ]),
                ));
            }
        }
        pieces.push(face(Piece::new(
            "dome",
            [1.0 * scale, 0.6 * scale, 1.0 * scale],
            [h[0], h[1] + 0.3 * scale, h[2]],
            Paint::Gold,
        )));
    }
    pieces
}

/// A big carnivorous plant: a thick bent stalk out of a rosette of leaves, its head two toothed
/// jaw leaves hinged at the back and gaping, red inside, pale spots on top.
fn snapping_plant() -> Made {
    let hinge = [0., 4.0, 0.];
    let mut pieces = vec![];
    for i in 0..4 {
        let a = i as f64 * 90. + 30.;
        let [x, z] = round(1.6, a);
        pieces.push(sphere([3.2, 0.4, 1.3], [x, 0.4, z], Paint::Leaves).turned([-a, 0., 16.]));
    }
    pieces.push(tubes(
        &[tube(vec![
            [0., 0., 0., 0.5],
            [0.35, 1.4, 0.1, 0.45],
            [-0.15, 2.8, 0., 0.42],
            [0.1, 3.7, 0., 0.4],
            [0.25, 4.0, 0., 0.36],
        ])],
        Paint::Moss,
        Section::POLE,
    ));
    for (jaw, open) in [(1., 24.), (-1., -24.)] {
        let at = |x: f64, y: f64, z: f64| [hinge[0] + x, hinge[1] + y, hinge[2] + z];
        let mut part = vec![
            Piece::new("dome", [2.8, 1.1, 2.3], at(1.4, jaw * 0.55, 0.), Paint::Leaves).turned([
                0.,
                0.,
                if jaw < 0. { 180. } else { 0. },
            ]),
            Piece::new(
                "cylinder",
                [2.6, 0.12, 2.1],
                at(1.4, jaw * 0.07, 0.),
                Paint::Berry,
            ),
        ];
        for t in 0..5 {
            let a = (-64. + t as f64 * 32.).to_radians();
            let (x, z) = (1.4 + a.cos() * 1.3, a.sin() * 1.08);
            part.push(
                cone([0.2, 0.5, 0.2], at(x, -jaw * 0.22, z), Paint::Antler).turned([
                    0.,
                    0.,
                    if jaw > 0. { 180. } else { 0. },
                ]),
            );
        }
        if jaw > 0. {
            part.push(sphere([0.5, 0.3, 0.45], at(1.0, 1.0, -0.5), Paint::PaleLeaves));
            part.push(sphere([0.4, 0.25, 0.35], at(1.8, 0.9, 0.45), Paint::PaleLeaves));
        }
        pieces.extend(part.into_iter().map(|p| swing(p, about_z(open), hinge)));
    }
    made("snapping plant", pieces)
}

/// An upright stone slab on a base, carved in a framed panel with a standing figure in a plumed
/// headdress holding a staff, columns of glyphs either side, red paint left in the carving, moss
/// creeping over it. One stands 9 ft; one is broken off above its base, the rest fallen on its
/// back in two pieces.
fn stela(s: &mut Steady, k: usize) -> Vec<Piece> {
    let (foot, top) = (0.9, 8.5);
    let face = 0.6;
    // Where it broke, if it did: the stub, then the two fallen pieces.
    let spans: Vec<[f64; 2]> = if k == 1 {
        vec![[foot, top]]
    } else {
        vec![[foot, 2.4], [2.5, 5.6], [5.7, top]]
    };
    let upright = |x: f64, w: f64, d: f64, z: f64, paint: Paint| -> Vec<Piece> {
        spans
            .iter()
            .map(|&[y0, y1]| cuboid([w, y1 - y0, d], [x, (y0 + y1) / 2., z], paint))
            .collect()
    };
    let mut pieces =
        vec![cuboid([4.6, foot, 2.4], [0., foot / 2., 0.], Paint::MossyStone).wearing(Material::Blocks, 2.)];
    pieces.extend(
        upright(0., 3.6, 1.1, 0., Paint::MossyStone)
            .into_iter()
            .map(|p| p.wearing(Material::Stone, 2.)),
    );
    pieces.push(cuboid([3.2, 0.5, 1.0], [0., top + 0.25, 0.], Paint::MossyStone));
    pieces.extend(upright(-1.6, 0.3, 0.15, face, Paint::LightStone));
    pieces.extend(upright(1.6, 0.3, 0.15, face, Paint::LightStone));
    let z = face + 0.02;
    pieces.extend([
        cuboid([3.4, 0.3, 0.15], [0., top - 0.25, face], Paint::LightStone),
        cuboid([3.4, 0.3, 0.15], [0., foot + 0.3, face], Paint::LightStone),
        cuboid([1.4, 0.9, 0.2], [0., 7.3, z], Paint::Red),
        cuboid([0.8, 0.8, 0.22], [0., 6.45, z], Paint::LightStone),
        cuboid([1.0, 1.9, 0.2], [0., 5.0, z], Paint::LightStone),
        cuboid([1.7, 0.35, 0.2], [0., 5.6, z + 0.02], Paint::LightStone),
        cuboid([0.25, 3.0, 0.24], [0.7, 4.6, z + 0.03], Paint::Gold),
        cuboid([1.2, 1.2, 0.2], [0., 3.5, z], Paint::Red),
        cuboid([1.3, 0.3, 0.2], [0., 2.75, z], Paint::LightStone),
    ]);
    for x in [-1.18, 1.18] {
        for (i, y) in [3.6, 4.7, 5.8, 6.9].into_iter().enumerate() {
            if k == 2 && i == 3 {
                continue;
            }
            pieces.push(cuboid([0.4, 0.5, 0.14], [x, y, z], Paint::LightStone));
        }
    }
    pieces.push(moss([1.3, 1.1, 0.4], [-1.2, 1.9, face + 0.05]));
    if k == 1 {
        pieces.push(moss([2.4, 0.5, 1.4], [0.3, top + 0.5, 0.]));
        pieces.push(moss([1.8, 0.5, 1.4], [1.4, foot, 0.9]));
        return pieces;
    }
    // Broken off above the base: the stub stands, the rest lies face up behind it in two pieces.
    let fall = about_x(-90.);
    let pivot = [0., 2.45, -0.55];
    let out: Vec<Piece> = pieces
        .into_iter()
        .map(|p| {
            let y = p.at[1];
            if y < 2.45 {
                return p;
            }
            let p = swing(p, fall, pivot);
            let p = shifted(p, [0., -2.45 + 0.02, -1.0]);
            if y > 5.65 {
                let q = DQuat::from_rotation_y(12f64.to_radians());
                shifted(swing(p, q, [0., 0., -4.7]), [0.4, 0., -0.6])
            } else {
                p
            }
        })
        .collect();
    let mut out = out;
    for i in 0..2 {
        let w = s.next(0.5, 0.8);
        out.push(
            dodecahedron(
                [w, w * 0.7, w],
                [s.next(-1.6, 1.6), w * 0.3, -0.9 - i as f64 * 0.4],
                Paint::MossyStone,
            )
            .turned([s.next(0., 360.), 0., 0.]),
        );
    }
    out.push(moss([2.4, 0.5, 1.8], [-0.8, 1.15, -4.5]));
    out
}
